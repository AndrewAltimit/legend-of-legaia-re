//! The dialog domain of the lift: walking both discs' scene and stream MANs in
//! step, pairing their segments, and filling the pack's dialog section.

use super::super::export::SceneManText;
use super::super::pack::LanguagePack;
use super::super::stream_man::StreamManText;
use super::super::{markup, segments};
use super::chunk_align::framings;
use super::script_align::{Step, is_filler_row, pair_record};
use super::source_tables::MAX_STRLEN;
use super::{PairStats, key_entry_index, same_build};
use anyhow::Result;
use legaia_disc_patch::disc::DiscPatcher;
use legaia_scene_formats::field_disasm;
use legaia_scene_formats::man_section;
use std::collections::BTreeMap;

/// What a MAN's clean script walk reaches, record by record. Records are
/// enumerated the way the census does (partition-then-record), the same on
/// every build; the lines of a record pair by the instructions around them
/// ([`pair_record`]), because a localization can add or drop a line.
///
/// The pages of a narration **crawl** block (`CC F8 80 N` and the `N`
/// `0x1F`-framed pages after it - the opening's creation myth) are kept apart:
/// the page count `N` is part of the script, and the PAL builds reflow the
/// crawl into more pages, with blank `" "` pages between paragraphs. A crawl
/// page is keyed `(record, block, page)`, so a block that grew on the source
/// disc does not pair its own pages across a paragraph gap
/// ([`crawl_page_map`]).
pub(super) struct WalkTexts {
    /// The MAN's record shape - a lift only trusts the coordinates when both
    /// discs' MANs have the same one.
    shape: (usize, [i16; 3]),
    /// Every record's walk, crawl pages left out.
    steps: Vec<Vec<Step>>,
    /// Crawl page offset -> `(record, block ordinal, page ordinal)`.
    pages: BTreeMap<usize, (usize, usize, usize)>,
    /// `(record, block)` -> the block's page offsets, in order.
    crawls: BTreeMap<(usize, usize), Vec<usize>>,
}

/// Crawl-block opener `CC F8 80 N`: page count, or `None` for any other op.
pub(super) fn crawl_pages(man: &[u8], pc: usize) -> Option<usize> {
    match man.get(pc..pc + 4)? {
        [0xCC, 0xF8, 0x80, n] => Some(*n as usize),
        _ => None,
    }
}

/// Walk every record of `man` and collect its text leads. `None` when the
/// buffer is not a MAN.
pub(super) fn walk_texts(man: &[u8]) -> Option<WalkTexts> {
    let mf = man_section::parse(man).ok()?;
    let spans = field_disasm::man_script_spans(&mf, man);
    let mut w = WalkTexts {
        shape: (spans.len(), mf.header.partition_counts),
        steps: Vec::new(),
        pages: BTreeMap::new(),
        crawls: BTreeMap::new(),
    };
    for (rec, (_partition, _index, start, pc0, len)) in spans.into_iter().enumerate() {
        let end = start + len;
        let mut pc = start + pc0;
        let mut steps = Vec::new();
        let mut block = 0usize;
        // Pages still owed to the open crawl block.
        let mut owed = 0usize;
        while pc < end {
            let Ok(insn) = field_disasm::decode(man, pc) else {
                break;
            };
            if insn.size == 0 {
                break;
            }
            let lead = field_disasm::text_lead(man, &insn);
            if let Some(lead) = lead.filter(|_| owed > 0) {
                let pages = w.crawls.entry((rec, block - 1)).or_default();
                w.pages.insert(lead + 1, (rec, block - 1, pages.len()));
                pages.push(lead + 1);
                owed -= 1;
            } else if let Some(lead) = lead {
                steps.push(Step::Text {
                    off: lead + 1,
                    carrier: man[pc],
                    filler: is_filler_row(&man[lead + 1..]),
                });
            } else {
                // Anything else between the opener and its pages ends the block.
                owed = crawl_pages(man, pc).unwrap_or(0);
                block += usize::from(owed > 0);
                steps.push(Step::Op {
                    op: (insn.opcode, insn.extended),
                    bytes: man[pc..(pc + insn.size).min(man.len())].to_vec(),
                });
            }
            pc += insn.size;
        }
        w.steps.push(steps);
    }
    Some(w)
}

/// Every line pair of two walked MANs: target text offset -> source text
/// offset. `None` when the MANs have different records.
fn walk_pairs(
    (um, uw): (&[u8], &WalkTexts),
    (sm, sw): (&[u8], &WalkTexts),
) -> Option<BTreeMap<usize, usize>> {
    if uw.shape != sw.shape {
        return None;
    }
    let mut out: BTreeMap<usize, usize> = uw
        .steps
        .iter()
        .zip(&sw.steps)
        .flat_map(|(u, s)| pair_record(u, s))
        .collect();
    for (block, up) in &uw.crawls {
        let Some(sp) = sw.crawls.get(block) else {
            continue;
        };
        let texts = |man, offs: &[usize]| -> Option<Vec<Vec<u8>>> {
            let one = |&o: &usize| text_at(man, o).map(<[u8]>::to_vec);
            offs.iter().map(one).collect()
        };
        let (Some(ut), Some(st)) = (texts(um, up), texts(sm, sp)) else {
            continue;
        };
        let ur: Vec<&[u8]> = ut.iter().map(Vec::as_slice).collect();
        let sr: Vec<&[u8]> = st.iter().map(Vec::as_slice).collect();
        let map = crawl_page_map(&ur, &sr);
        out.extend(up.iter().zip(map).filter_map(|(&u, j)| Some((u, sp[j?]))));
    }
    Some(out)
}

/// Pair the pages of one crawl block across two builds: for each target page,
/// the source page it takes, if any. Equal page counts pair one for one. A
/// reflowed block pairs its **text** pages one for one when the two builds
/// carry the same number of them - the extra pages a localization adds are
/// the blank paragraph gaps - and a blank target page stays as it is. Any
/// other disagreement pairs nothing: a crawl read from the wrong page is worse
/// than an English one.
pub(super) fn crawl_page_map(target: &[&[u8]], source: &[&[u8]]) -> Vec<Option<usize>> {
    if target.len() == source.len() {
        return (0..target.len()).map(Some).collect();
    }
    let text = |p: &[u8]| p.iter().any(|b| b.is_ascii_alphabetic() || *b >= 0x80);
    let src_text: Vec<usize> = (0..source.len()).filter(|&j| text(source[j])).collect();
    let tgt_text = target.iter().filter(|p| text(p)).count();
    if tgt_text != src_text.len() {
        return vec![None; target.len()];
    }
    let mut next = src_text.into_iter();
    target
        .iter()
        .map(|p| if text(p) { next.next() } else { None })
        .collect()
}

/// The text bytes of the `0x1F`-framed line whose first glyph is at `off`:
/// up to (not including) its `0x00` terminator. `None` for an empty or
/// unterminated run.
fn text_at(man: &[u8], off: usize) -> Option<&[u8]> {
    // Token-walk, not a byte scan: a two-byte token such as `{c1:00}` carries
    // a `0x00` operand that is not the terminator.
    let term = segments::walk_to_terminator(man, off)?;
    (man[term] == 0x00 && term > off && term - off <= MAX_STRLEN).then(|| &man[off..term])
}

/// The MAN a dialog domain's keys index into: `(entry offset of the MAN's
/// byte 0, MAN bytes)`. `man:` keys are decompressed-MAN offsets (base 0);
/// `raw:` keys are entry offsets into a streaming scene whose MAN chunk sits
/// four bytes in.
type ManOf = fn(&[u8]) -> Option<(usize, Vec<u8>)>;

pub(super) fn man_of_scene(entry: &[u8]) -> Option<(usize, Vec<u8>)> {
    SceneManText::locate(entry).map(|m| (0, m.decoded))
}

pub(super) fn man_of_stream(entry: &[u8]) -> Option<(usize, Vec<u8>)> {
    // By structure alone: a translation can leave an entry too little prose
    // for the carrier gate (a scene whose only lines are two chests), and the target
    // side has already shown that this entry holds dialog.
    StreamManText::locate_structural(entry).map(|m| (m.man_range().start, m.man))
}

/// One dialog domain: how to reach its MAN and what its keys index.
pub(super) struct DialogDomain {
    pub(super) man_of: ManOf,
    /// The keyed offsets index the PROT entry itself (the `raw:` space), so
    /// the entry's own framing list can pair an entry with no script to walk.
    pub(super) keys_are_entry_offsets: bool,
}

/// Blank every `translation` in `pack` that the `baseline` pack also carries -
/// the same text at the same key, or anywhere in the same PROT entry (a patch
/// that adds or removes a line shifts the positional pairing of the rest of
/// that entry, so the same USA key can pair one retail line on the patched
/// disc and its neighbour on the retail one). This is what makes a lift off a
/// **fan-patched** disc distributable: with the retail disc it was built on as
/// the baseline, what survives is the translator's own text, and the lines the
/// patch left alone stay empty (vanilla on import) instead of carrying the
/// underlying build's official text. Returns the number of entries blanked.
///
/// A line with **no prose of its own** - nothing but control tokens and
/// punctuation, e.g. a chest line reduced to its item-name token - is kept
/// even when the baseline carries it: the retail disc has the same bytes
/// because the construction is the same in both languages, not because the
/// translator skipped the line, and blanking it leaves the English line
/// (`the <item>!`) in the middle of a translated sentence. It carries no
/// text of the underlying build either.
pub fn drop_baseline_text(pack: &mut LanguagePack, baseline: &LanguagePack) -> usize {
    use std::collections::{BTreeMap, BTreeSet};
    let group_of = |key: &str| -> String {
        match key_entry_index(key) {
            Some(idx) if key.starts_with("man:") => format!("man:{idx}"),
            Some(idx) if key.starts_with("raw:") => format!("raw:{idx}"),
            _ => key.to_string(),
        }
    };
    let mut blanked = 0usize;
    // Both walks are in serialization order, so the sections pair up.
    for (section, (_, base_entries)) in pack
        .sections
        .each_mut()
        .into_iter()
        .zip(baseline.sections.iter())
    {
        let mut groups: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
        for e in base_entries {
            if !e.translation.is_empty() {
                groups
                    .entry(group_of(&e.key))
                    .or_default()
                    .insert(e.translation.as_str());
            }
        }
        for e in section.iter_mut() {
            if e.translation.is_empty() || !has_prose(&e.translation) {
                continue;
            }
            let shared = groups
                .get(&group_of(&e.key))
                .is_some_and(|set| set.contains(e.translation.as_str()));
            if shared {
                e.translation.clear();
                blanked += 1;
            }
        }
    }
    blanked
}

/// `true` when a markup line carries at least one letter outside its
/// `{..}` control tokens - words of its own, as opposed to a line built only
/// from tokens and punctuation.
pub(super) fn has_prose(markup: &str) -> bool {
    let mut depth = 0usize;
    for c in markup.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            c if depth == 0 && c.is_alphabetic() => return true,
            _ => {}
        }
    }
    false
}

/// ASCII-fold every lifted `translation` in `pack`, in place.
///
/// The official PAL text uses accented glyph cells the NTSC font leaves empty,
/// so a lifted pack imported as-is renders blanks where the accents were unless
/// the font atlas is patched too (a separate deliverable - see
/// `docs/tooling/pal-localizations.md`). Folding trades the accents for text
/// that renders correctly on an unmodified USA disc: `{82}` (e-acute) becomes
/// `e`, and so on across the CP437-aligned accent block.
///
/// Returns counts only. `source` fields are untouched (they are USA text and
/// already plain ASCII).
pub fn fold_pack_accents(pack: &mut LanguagePack) -> markup::FoldStats {
    let mut stats = markup::FoldStats::default();
    for entries in pack.sections.each_mut() {
        for e in entries.iter_mut() {
            if e.translation.is_empty() {
                continue;
            }
            let (folded, s) = markup::fold_high_glyphs(&e.translation);
            e.translation = folded;
            stats.merge(s);
        }
    }
    stats
}

/// Where every text of `offs` starts at the same offset on both sides, which
/// is how a patch that writes its text over the original's leaves an entry.
fn same_offsets(source: &[u8], offs: &[usize]) -> bool {
    offs.iter().all(|&o| {
        o > 0 && source.get(o - 1) == Some(&0x1F) && source.get(o).is_some_and(|&b| b != 0)
    })
}

/// Fill a dialog section's translations.
///
/// A line pairs through the script walk: the records of an entry are the same
/// on every build, and inside a record the texts pair where the instructions
/// around them agree ([`pair_record`]). A line the walk cannot decide stays
/// empty, and its key goes to `undecided`: English is the safe failure, and
/// another line's text is not.
///
/// Two cases need no walk. When both discs are the USA build and every line of
/// the entry stands at its old offset, the offset pairs it. When the source entry has no script to walk, the lines pair by the
/// entry's `0x1F .. 0x00` framings, and only when both sides have the same
/// number of them and the script byte ahead of the line agrees.
pub(super) fn fill_dialog(
    target: &DiscPatcher,
    source: &DiscPatcher,
    entries: &mut [super::super::pack::Entry],
    domain: DialogDomain,
    undecided: &mut Vec<String>,
) -> Result<PairStats> {
    let mut stats = PairStats::default();
    let same_build = same_build(target, source)?;
    // Group entry-vec indices by PROT index.
    let mut groups: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    for (i, e) in entries.iter().enumerate() {
        let off = e.key.rsplit(":0x").next();
        let off = off.and_then(|h| usize::from_str_radix(h, 16).ok());
        if let (Some(idx), Some(off)) = (key_entry_index(&e.key), off) {
            groups.entry(idx).or_default().push((i, off));
        }
    }
    for (prot, members) in groups {
        let (Ok(usa_entry), Ok(src_entry)) = (target.read_entry(prot), source.read_entry(prot))
        else {
            undecided.extend(members.iter().map(|&(m, _)| entries[m].key.clone()));
            continue;
        };
        let mans = (domain.man_of)(&usa_entry).zip((domain.man_of)(&src_entry));
        // The pairs of the entry, in the keys' offset space, and the bytes
        // the source offsets index.
        let mut pairs: BTreeMap<usize, usize> = BTreeMap::new();
        let mut src_bytes: &[u8] = &src_entry;
        let mut walked = false;
        if let Some(((ub, um), (_, sm))) = &mans {
            src_bytes = sm;
            let offs: Vec<usize> = members
                .iter()
                .filter_map(|m| m.1.checked_sub(*ub))
                .collect();
            if same_build && offs.len() == members.len() && same_offsets(sm, &offs) {
                stats.by_offset += offs.len();
                pairs = offs.iter().map(|&o| (o + ub, o)).collect();
                walked = true;
            } else if let (Some(uw), Some(sw)) = (walk_texts(um), walk_texts(sm))
                && let Some(found) = walk_pairs((um, &uw), (sm, &sw))
            {
                pairs = found.into_iter().map(|(u, s)| (u + ub, s)).collect();
                walked = true;
            }
        }
        if !walked && domain.keys_are_entry_offsets {
            src_bytes = &src_entry;
            let (uf, sf) = (framings(&usa_entry), framings(&src_entry));
            if uf.len() == sf.len() {
                pairs = uf
                    .iter()
                    .zip(&sf)
                    .filter(|((u, _), (s, _))| {
                        *u >= 2 && *s >= 2 && usa_entry[u - 2] == src_entry[s - 2]
                    })
                    .map(|((u, _), (s, _))| (*u, *s))
                    .collect();
            }
        }
        for (m, off) in members {
            stats.total += 1;
            let text = pairs.get(&off).and_then(|&s| text_at(src_bytes, s));
            match text {
                Some(text) => {
                    entries[m].translation = markup::decode(text);
                    stats.paired += 1;
                }
                None => undecided.push(entries[m].key.clone()),
            }
        }
    }
    Ok(stats)
}

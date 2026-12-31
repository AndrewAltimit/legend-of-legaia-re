//! The **shipped** language packs (`site/lang/*.yaml`) - the distributable,
//! translation-only shape the site's ROM patcher offers.
//!
//! Two layers:
//!
//! - a **disc-free content gate** (always runs, including in CI): every shipped
//!   pack parses, carries no `source:` / `context:` field (the repo must never
//!   hold the game's own script), keys are well-formed and unique, every
//!   translation encodes under the pack's `accents:` header, and every name / label
//!   fits its byte budget (a dialog line may not: the importer relocates it
//!   inside its own scene, which the disc-gated layer proves). This is what
//!   keeps a bad pack from being committed.
//! - **disc-gated proofs** (skip + pass without `LEGAIA_DISC_BIN`): each pack
//!   applies to a real disc through the same code path the browser uses
//!   (and next to nothing of it is rolled back for want of room), the
//!   patched image still parses, its SCUS name table reads back the translated
//!   names, every touched sector stays EDC/ECC-valid, and a translated **and**
//!   randomized image composes (translate first, then randomize).

use std::path::{Path, PathBuf};

use legaia_disc_patch::disc::DiscPatcher;
use legaia_randomizer::drops::DropMode;
use legaia_translate::accents::{self, AccentMode};
use legaia_translate::markup::Target;
use legaia_translate::{LanguagePack, import_pack};
use psx_iso::raw::SECTOR_SIZE;

/// Every language pack the repo ships.
fn shipped_packs() -> Vec<(String, LanguagePack)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("site/lang");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("site/lang must exist") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("yaml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read pack");
        let pack = LanguagePack::from_yaml(&text)
            .unwrap_or_else(|e| panic!("{} is not a valid pack: {e}", path.display()));
        out.push((
            path.file_stem().unwrap().to_string_lossy().into_owned(),
            pack,
        ));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(!out.is_empty(), "no shipped packs found in site/lang");
    out
}

fn load_disc() -> Option<Vec<u8>> {
    let p = PathBuf::from(std::env::var_os("LEGAIA_DISC_BIN")?);
    p.is_file().then(|| std::fs::read(&p).ok()).flatten()
}

/// The speaker a dialog line opens with: a single capitalised word or a party
/// name token (with the box colour tokens before it) followed by a colon.
fn speaker(line: &str) -> Option<String> {
    let (head, _) = line.split_once(": ").or_else(|| line.split_once(':'))?;
    let mut rest = head.trim_end();
    let mut tokens = String::new();
    while let Some(end) = rest.strip_prefix('{').and_then(|r| r.find('}')) {
        tokens.push_str(&rest[..end + 2]);
        rest = rest[end + 2..].trim_start();
    }
    let word = rest.starts_with(|c: char| c.is_ascii_uppercase())
        && rest.len() > 1
        && rest[1..].chars().all(|c| c.is_ascii_lowercase());
    match (tokens.is_empty(), rest.is_empty()) {
        (true, _) if word => Some(rest.to_string()),
        (false, true) => Some(tokens),
        _ => None,
    }
}

/// The dialog lines of a pack by key.
fn dialog(pack: &LanguagePack) -> std::collections::BTreeMap<&str, &str> {
    let lines = pack
        .sections
        .scene_dialog
        .iter()
        .chain(&pack.sections.inline_text);
    lines
        .map(|e| (e.key.as_str(), e.translation.as_str()))
        .collect()
}

/// Share of the lines where either pack opens with a speaker known to both,
/// and the other does not open with the same one.
fn speaker_mismatch(a: &LanguagePack, b: &LanguagePack) -> (usize, usize) {
    let (a, b) = (dialog(a), dialog(b));
    let of = |d: &std::collections::BTreeMap<&str, &str>| -> std::collections::BTreeSet<String> {
        d.values().filter_map(|t| speaker(t)).collect()
    };
    let both: std::collections::BTreeSet<String> = of(&a).intersection(&of(&b)).cloned().collect();
    let (mut wrong, mut total) = (0, 0);
    for (key, line) in &b {
        let Some(other) = a.get(key) else { continue };
        let (x, y) = (speaker(other), speaker(line));
        if [&x, &y]
            .iter()
            .any(|s| s.as_ref().is_some_and(|s| both.contains(s)))
        {
            total += 1;
            wrong += usize::from(x != y);
        }
    }
    (wrong, total)
}

#[test]
fn speaker_reads_names_and_party_tokens() {
    assert_eq!(speaker("Abc: d").as_deref(), Some("Abc"));
    assert_eq!(speaker("{c1:01}: d").as_deref(), Some("{c1:01}"));
    assert_eq!(
        speaker("{cf:09}{c7:00}{cf:07}: d").as_deref(),
        Some("{cf:09}{c7:00}{cf:07}")
    );
    assert_eq!(speaker("two words: d"), None);
    assert_eq!(speaker("no speaker"), None);
}

/// Each line sits on its own row. A batch of lines that slid by one or more
/// rows still parses, encodes and fits, and shows one text box's words in
/// another; what gives it away is the speaker, whose name every language
/// keeps. The French pack is the reference.
#[test]
fn shipped_dialog_lines_sit_on_their_own_rows() {
    let packs = shipped_packs();
    let (_, reference) = packs
        .iter()
        .find(|(n, _)| n == "fr")
        .expect("the French pack ships");
    for (name, pack) in packs.iter().filter(|(n, _)| n != "fr") {
        let (wrong, total) = speaker_mismatch(reference, pack);
        assert!(total > 2000, "{name}.yaml: only {total} speaker lines");
        assert!(
            wrong * 100 <= total * 8,
            "{name}.yaml: {wrong} of {total} speaker lines are on another line's row"
        );
    }
}

/// A line the translation tool gave up on belongs out of the pack, so the
/// original shows.
#[test]
fn shipped_packs_hold_no_tool_placeholders() {
    for (name, pack) in shipped_packs() {
        for (section, entries) in pack.sections.iter() {
            for e in entries {
                let t = e.translation.to_ascii_lowercase();
                assert!(
                    ![
                        "(continued)",
                        "[untranslated]",
                        "(fragment",
                        "[powin zaznacz]",
                        "(break",
                        "(section incomplete)",
                    ]
                    .iter()
                    .any(|p| t.contains(p)),
                    "{name}.yaml [{section}] {}: placeholder {:?}",
                    e.key,
                    e.translation
                );
            }
        }
    }
}

/// A shipped pack is a `key -> our text` lookup table and nothing else: no
/// `source:`, no `context:`. Both fields quote the game's own script, so their
/// presence in a committed file is a licensing bug, not a style one.
#[test]
fn shipped_packs_carry_no_source_text() {
    for (name, pack) in shipped_packs() {
        for (section, entries) in pack.sections.iter() {
            for e in entries {
                assert!(
                    e.source.is_empty(),
                    "{name}.yaml [{section}] {}: shipped packs must not carry the \
                     original text (run `translate strip`)",
                    e.key
                );
                assert!(
                    e.context.is_empty(),
                    "{name}.yaml [{section}] {}: shipped packs must not carry context",
                    e.key
                );
                assert!(
                    e.is_filled(),
                    "{name}.yaml [{section}] {}: unfilled entry in a shipped pack",
                    e.key
                );
            }
        }
        // The file itself, too - the emitter must never print those keys.
        let yaml = pack.to_yaml().expect("emit");
        assert!(
            !yaml.contains("source:"),
            "{name}.yaml emits a source field"
        );
        assert!(
            !yaml.contains("context:"),
            "{name}.yaml emits a context field"
        );
    }
}

/// Labels a pack writes past the span of the English one, because no short form
/// of the word reads well: the importer moves each and rewrites what points at
/// it ([`shipped_packs_apply_to_a_real_disc`] proves they land).
const MOVED_LABELS: &[(&str, &str)] = &[
    ("pt-BR", "ui:899:0x801ce8cc"),   // Run (field movement)
    ("pt-BR", "ui:899:0x801ce948"),   // Far (battle camera)
    ("pt-BR", "ui:899:0x801cea00"),   // Load
    ("pt-BR", "ui:899:0x801cea8c"),   // No
    ("pt-BR", "scus:str:0x8007b684"), // Run (battle)
    ("es", "ui:899:0x801ce8cc"),      // Run (field movement)
    ("es", "ui:899:0x801ce948"),      // Far (battle camera)
    ("es", "scus:str:0x8007b684"),    // Run (battle)
    ("de", "ui:897:0x801cf110"),      // No (coin counter)
];

/// Every translation encodes under its pack's `accents:` header (plain ASCII
/// without one, the accent font's cells with `font`), and every name and
/// label fits the byte budget of the string it replaces, save the
/// [`MOVED_LABELS`]. A dialog line's
/// `budget` is the English line's length, not a bound: a longer (or shorter)
/// line is relocated inside its scene's MAN and the whole scene must fit its
/// compressed footprint - which only a disc can check
/// ([`shipped_packs_apply_to_a_real_disc`]).
#[test]
fn shipped_pack_translations_encode_within_budget() {
    for (name, pack) in shipped_packs() {
        let mode = AccentMode::of(&pack);
        let mut keys = std::collections::BTreeSet::new();
        let mut filled = 0usize;
        let mut moved = 0usize;
        for (section, entries) in pack.sections.iter() {
            for e in entries {
                assert!(
                    keys.insert(e.key.clone()),
                    "{name}.yaml: duplicate key {}",
                    e.key
                );
                // `scus:` name-table and `ui:` overlay strings are
                // NUL-terminated C strings (import encodes them with
                // `CString`); the dialog sections are `0x1F`-lead segments.
                let target = if e.key.starts_with("scus:") || e.key.starts_with("ui:") {
                    Target::CString
                } else {
                    Target::Segment
                };
                let dialog = e.key.starts_with("man:") || e.key.starts_with("raw:");
                let movable = MOVED_LABELS.contains(&(name.as_str(), e.key.as_str()));
                match accents::encode_as_imported(&e.translation, target, mode) {
                    Ok(bytes) if movable => moved += usize::from(bytes.len() > e.budget),
                    Ok(bytes) => assert!(
                        dialog || bytes.len() <= e.budget,
                        "{name}.yaml [{section}] {}: {} bytes over its {} byte budget",
                        e.key,
                        bytes.len(),
                        e.budget
                    ),
                    Err(issues) => panic!(
                        "{name}.yaml [{section}] {}: not encodable under its \
                         accents header - {} (fold it, or set `accents: font`)",
                        e.key, issues[0]
                    ),
                }
                filled += 1;
            }
        }
        let listed = MOVED_LABELS.iter().filter(|(n, _)| *n == name).count();
        assert_eq!(moved, listed, "{name}.yaml: a listed label fits its budget");
        assert!(
            filled > 500,
            "{name}.yaml has only {filled} entries - the name tables should all be filled"
        );
        assert!(
            !pack.notes.is_empty(),
            "{name}.yaml must document what is filled vs skeleton in `notes`"
        );
    }
}

/// Every shipped pack fills the overlay UI-menu corpus (`ui:` keys): the
/// pause-menu / options / shop / equip / status command labels and the
/// in-battle system messages. Locks the multi-language UI-menu fill in place so
/// a regression (a pack shipped without it) fails the build. Keyed by disc
/// coordinate, so this asserts nothing about the game's own text.
#[test]
fn shipped_packs_cover_ui_menu() {
    // A representative spread of menu (0899) + battle (0898) command labels
    // every pack must translate. Coordinates, not text.
    const REQUIRED: &[&str] = &[
        "ui:899:0x801ce9d0", // @Items
        "ui:899:0x801ce9d8", // @Magic
        "ui:899:0x801ce9e0", // @Equip
        "ui:899:0x801ce9e8", // @Status
        "ui:899:0x801cea08", // @Save
        "ui:899:0x801ceb94", // @Buy
        "ui:899:0x801ceb9c", // @Sell
        "ui:898:0x801f4d24", // Escape
    ];
    for (name, pack) in shipped_packs() {
        let keys: std::collections::BTreeSet<&str> = pack
            .sections
            .ui_menu
            .iter()
            .map(|e| e.key.as_str())
            .collect();
        assert!(
            pack.sections.ui_menu.len() >= 90,
            "{name}.yaml ships only {} ui_menu entries - the overlay UI corpus \
             should be filled",
            pack.sections.ui_menu.len()
        );
        for want in REQUIRED {
            assert!(
                keys.contains(want),
                "{name}.yaml is missing UI-menu key {want}"
            );
        }
    }
}

/// Key shapes are the disc coordinates the importer understands.
#[test]
fn shipped_pack_keys_are_disc_coordinates() {
    for (name, pack) in shipped_packs() {
        for (_, entries) in pack.sections.iter() {
            for e in entries {
                let parts: Vec<&str> = e.key.split(':').collect();
                let ok = match parts.as_slice() {
                    ["scus", "str", va] => va
                        .strip_prefix("0x")
                        .and_then(|h| u32::from_str_radix(h, 16).ok())
                        .is_some(),
                    ["scus", "party", n] => n.parse::<usize>().is_ok(),
                    // `mon:<id>` - a record of the monster archive.
                    ["mon", id] => id.parse::<u16>().is_ok_and(|id| id > 0),
                    // `scus:cell:0x<va>` - a fixed 0x20-byte SCUS cell (the
                    // world-map place names).
                    ["scus", "cell", va] => va
                        .strip_prefix("0x")
                        .and_then(|h| u32::from_str_radix(h, 16).ok())
                        .is_some(),
                    // `ui:<prot>:0x<va>` - overlay UI string at a virtual
                    // address inside PROT overlay entry `prot`.
                    ["ui", entry, va] => {
                        entry.parse::<usize>().is_ok()
                            && va
                                .strip_prefix("0x")
                                .and_then(|h| u32::from_str_radix(h, 16).ok())
                                .is_some()
                    }
                    [kind @ ("man" | "raw"), entry, off] => {
                        let _ = kind;
                        entry.parse::<usize>().is_ok()
                            && off
                                .strip_prefix("0x")
                                .and_then(|h| usize::from_str_radix(h, 16).ok())
                                .is_some()
                    }
                    _ => false,
                };
                assert!(ok, "{name}.yaml: malformed key {}", e.key);
            }
        }
    }
}

/// Each shipped pack applies to a real disc: the image stays the same size and
/// still parses, the SCUS item table reads back translated names, and every
/// sector the import touched is still EDC/ECC-valid.
#[test]
fn shipped_packs_apply_to_a_real_disc() {
    let Some(original) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    for (name, pack) in shipped_packs() {
        let mut patcher = DiscPatcher::open(original.clone()).expect("open disc");
        let report = import_pack(&mut patcher, &pack).expect("import");
        assert!(
            report.applied > 500,
            "{name}: only {} entries applied",
            report.applied
        );
        // A scene whose padded same-size write no longer recompresses is fitted
        // by the relocator at exact line lengths before any line is rolled
        // back, so a shipped pack loses next to nothing for want of room. The
        // padded-only importer rolled back a third of one pack's dialog here.
        let dialog = pack.sections.scene_dialog.len() + pack.sections.inline_text.len();
        let rolled_back = report
            .issues
            .iter()
            .filter(|(_, m)| m.contains("rolled back"))
            .count();
        assert!(
            rolled_back * 100 <= dialog,
            "{name}: {rolled_back} of {dialog} dialog lines rolled back for want of room"
        );
        // The Brazilian Portuguese pack is generated from what the same-size
        // import writes, so every line of it lands.
        if name == "pt-BR" {
            assert!(
                report.issues.is_empty(),
                "{name}: {} entries skipped, e.g. {:?}",
                report.issues.len(),
                report.issues.first()
            );
        }
        let patched = patcher.into_image();
        assert_eq!(patched.len(), original.len(), "{name}: same-size image");

        let mut touched = 0usize;
        for (i, (a, b)) in original
            .chunks(SECTOR_SIZE)
            .zip(patched.chunks(SECTOR_SIZE))
            .enumerate()
        {
            if a != b && a.len() == SECTOR_SIZE {
                touched += 1;
                assert!(
                    psx_iso::write::mode2_form1_sector_is_valid(b),
                    "{name}: sector {i} invalid after import"
                );
            }
        }
        assert!(touched > 0, "{name}: nothing was written");

        // The engine-facing parser sees the translated names: at least one item
        // name on the patched disc must equal a `scus:str` translation, and none
        // may be empty (an over-long write would have eaten a neighbour).
        let scus = psx_iso::iso9660::read_file_in_image(&patched, "SCUS_942.54").expect("scus");
        let items = legaia_game_tables::item_names::ItemNameTable::from_scus(&scus)
            .expect("item name table");
        let translated: std::collections::BTreeSet<&str> = pack
            .sections
            .items
            .iter()
            .map(|e| e.translation.as_str())
            .collect();
        let hits = (0..=255u8)
            .filter_map(|id| items.name(id))
            .filter(|n| translated.contains(n))
            .count();
        assert!(
            hits > 100,
            "{name}: only {hits} translated item names visible through ItemNameTable"
        );

        // `{c1:00} Fist` keeps its second word: the token's `0x00` argument is
        // not the end of the name, and a moved name is copied whole.
        let fist = items.name(0x1A).expect("the first weapon is named");
        assert!(
            fist.split_whitespace().count() > 1,
            "{name}: item 0x1a reads {fist:?}"
        );

        // Idempotent: re-importing writes nothing.
        let mut again = DiscPatcher::open(patched.clone()).expect("reopen");
        let r2 = import_pack(&mut again, &pack).expect("re-import");
        assert_eq!(
            r2.applied, 0,
            "{name}: re-import wrote {} entries",
            r2.applied
        );
        assert_eq!(
            again.into_image(),
            patched,
            "{name}: re-import changed bytes"
        );
    }
}

/// Translation and randomization compose, in that order.
///
/// Translate first: the randomizer's door / starting-bag passes *relocate* MAN
/// records, which would move the byte offsets the dialog keys address. The
/// reverse (translate onto an already-randomized image) is safe but lossy - the
/// moved scenes' lines are skipped. The randomizer itself only reads structure,
/// never text, so it is unbothered by translated strings.
#[test]
fn translated_then_randomized_composes_and_stays_valid() {
    let Some(original) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let (_, pack) = shipped_packs()
        .into_iter()
        .find(|(n, _)| n == "es")
        .expect("the Spanish pack ships");

    let mut patcher = DiscPatcher::open(original.clone()).expect("open disc");
    // 1. Language first.
    let report = import_pack(&mut patcher, &pack).expect("import");
    assert!(report.applied > 500);

    // 2. Then the randomizer, over the translated image.
    let scus = psx_iso::iso9660::read_file_in_image(patcher.image(), "SCUS_942.54").expect("scus");
    let pool = legaia_patcher::items::valid_item_pool(&scus).expect("item pool");
    // The name-keyed passes only ask whether an item is *named*, which a
    // translation preserves - so the pool is still the full one.
    assert!(
        pool.len() > 100,
        "translated names must still resolve as named items ({} in pool)",
        pool.len()
    );
    let seed = 0xC0FFEEu64;
    legaia_patcher::apply::randomize_drops(&mut patcher, &pool, seed, DropMode::Shuffle)
        .expect("drops");
    legaia_patcher::apply::randomize_encounters(&mut patcher, seed, DropMode::Shuffle, &[])
        .expect("encounters");
    let both = patcher.into_image();
    assert_eq!(both.len(), original.len());

    // The composed image still parses as a disc, and the translation survived
    // the randomizer's writes.
    let check = DiscPatcher::open(both.clone()).expect("re-parse composed image");
    let _ = legaia_patcher::apply::current_drops(&check).expect("drops still readable");
    let scus2 = psx_iso::iso9660::read_file_in_image(&both, "SCUS_942.54").expect("scus");
    let items =
        legaia_game_tables::item_names::ItemNameTable::from_scus(&scus2).expect("item table");
    let translated: std::collections::BTreeSet<&str> = pack
        .sections
        .items
        .iter()
        .map(|e| e.translation.as_str())
        .collect();
    let hits = (0..=255u8)
        .filter_map(|id| items.name(id))
        .filter(|n| translated.contains(n))
        .count();
    assert!(
        hits > 100,
        "translation survived randomization ({hits} names)"
    );

    // Every sector either side touched is still EDC/ECC-valid.
    for (i, (a, b)) in original
        .chunks(SECTOR_SIZE)
        .zip(both.chunks(SECTOR_SIZE))
        .enumerate()
    {
        if a != b && a.len() == SECTOR_SIZE {
            assert!(
                psx_iso::write::mode2_form1_sector_is_valid(b),
                "sector {i} invalid after translate+randomize"
            );
        }
    }
}

/// The resume path: a shipped (source-less) pack merges back onto a fresh
/// working pack exported from the user's own disc, so a translator can keep
/// editing without anyone ever redistributing the source text.
#[test]
fn shipped_pack_resumes_into_a_working_pack() {
    let Some(original) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let (_, shipped) = shipped_packs()
        .into_iter()
        .find(|(n, _)| n == "fr")
        .expect("the French pack ships");
    let patcher = DiscPatcher::open(original).expect("open disc");
    let base = legaia_translate::export_pack(&patcher).expect("export");

    let mut working = base.into_skeleton("fr", vec!["someone".into()]);
    let merged = working.merge_translations(&shipped);
    assert_eq!(
        merged,
        shipped.sections.total(),
        "every shipped translation must land on a key of a fresh export"
    );
    // ... and the working pack now carries both the source (for the translator)
    // and the shipped translation (to keep editing).
    let filled: Vec<_> = working
        .sections
        .items
        .iter()
        .filter(|e| e.is_filled())
        .collect();
    assert!(!filled.is_empty());
    assert!(
        filled.iter().all(|e| !e.source.is_empty()),
        "a working pack keeps the source text (locally, never committed)"
    );
}

/// The words of a pack string, for comparing a translation against the line
/// it replaces: ASCII letter runs (apostrophes kept), lower-cased, with the
/// `{..}` markup tokens dropped.
fn text_words(s: &str) -> Vec<String> {
    let mut plain = String::with_capacity(s.len());
    let mut in_token = false;
    for c in s.chars() {
        match c {
            '{' => in_token = true,
            '}' => {
                in_token = false;
                plain.push(' ');
            }
            _ if in_token => {}
            _ => plain.push(c),
        }
    }
    plain
        .split(|c: char| !(c.is_ascii_alphabetic() || c == '\''))
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// `needle` occurs in `hay` in order (not necessarily contiguously).
fn is_subsequence(needle: &[String], hay: &[String]) -> bool {
    let mut it = hay.iter();
    needle.iter().all(|w| it.any(|h| h == w))
}

/// A shipped translation is never the line's own English with the words in
/// reverse order. A bulk fill has produced exactly that (the source sentence
/// read back to front, whole or with words dropped), which is both unreadable
/// in game and the game's own text in a pack whose point is to carry none.
/// The disc-free gate cannot see it - a shipped pack has no `source:` to
/// compare against - so this reads the source off the user's disc.
///
/// Only the key is reported on failure: the offending text is the game's.
#[test]
fn shipped_translations_are_not_the_source_reversed() {
    let Some(original) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let patcher = DiscPatcher::open(original).expect("open disc");
    let base = legaia_translate::export_pack(&patcher).expect("export");
    let mut source = std::collections::HashMap::new();
    for (_, entries) in base.sections.iter() {
        for e in entries {
            source.insert(e.key.clone(), text_words(&e.source));
        }
    }

    let mut compared = 0usize;
    for (name, pack) in shipped_packs() {
        for (section, entries) in pack.sections.iter() {
            for e in entries {
                let Some(src) = source.get(&e.key) else {
                    continue;
                };
                compared += 1;
                let got = text_words(&e.translation);
                let mut reversed = src.clone();
                reversed.reverse();
                // A palindromic word list ("Ha, ha, ha!") reads the same both
                // ways, and a line left in English is not this defect.
                if got.len() < 3 || got == *src || *src == reversed {
                    continue;
                }
                let whole = got == reversed;
                let partial =
                    got.len() >= 4 && is_subsequence(&got, &reversed) && !is_subsequence(&got, src);
                assert!(
                    !(whole || partial),
                    "{name}.yaml [{section}] {}: the translation is the source line's \
                     words in reverse order - translate it or drop the entry",
                    e.key
                );
            }
        }
    }
    assert!(
        compared > 10_000,
        "only {compared} shipped entries matched a key of a fresh export"
    );
}

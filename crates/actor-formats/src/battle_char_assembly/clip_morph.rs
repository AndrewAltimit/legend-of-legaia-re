//! The party's **clip morphs**: the per-vertex delta records an equipment
//! section carries behind its `+0x10` count, and the load-time scan that
//! links each one into the action entries that play it.
//!
//! A decoded section's head (`FUN_80052FA0`, the words past the loader-frame
//! offset and the swing offsets):
//!
//! ```text
//! +0x10  i16     morph_count           (lh 0x10 at 0x80053394)
//! +0x14  u32[morph_count]              self-relative record offsets
//! ```
//!
//! Each record is a [`crate::monster_archive::ClipMorph`] - the same bytes
//! the monster archive's entries name by index - with one byte the monster
//! side leaves unread:
//!
//! ```text
//! +0x00  u8      unread
//! +0x01  u8[4]   k1..k4 envelope keys
//! +0x05  u8[2]   unread
//! +0x07  u8      key                   matched against an entry's +0x77
//! +0x08  u32     record_count
//! +0x0C  record[record_count]          (object, first_vertex, count, deltas)
//! ```
//!
//! The scan, per section in file order and per record in table order
//! (`0x800533A4..0x80053528`): every action-table slot below
//! `section + 0xD` whose entry carries the record's key at `+0x77` takes a
//! **copy** of the record (`FUN_80055854`) in its `+0x04` lane, or in `+0x08`
//! when `+0x04` is already linked. Only a record no slot took is offered to
//! the art bank, by the same rule over each bank record's embedded entry
//! (key at record `+0x9B`, lanes at `+0x28` / `+0x2C`). The per-actor draw
//! `FUN_80048A08` then blends and restores the lanes of whichever entry is
//! committed (`FUN_800495C8` / `FUN_80049858`), party seat or monster alike.

use anyhow::{Context, Result};

use crate::battle_data_pack::{BattleDataPack, decode_record};
use crate::monster_archive::{ATTACH_KEY_OFFSET, ClipMorph, parse_clip_morph};

use super::animation::decode_record0;
use super::art::{ART_ENTRY_OFFSET, ART_RECORD_STRIDE};
use super::assembly::select_sections;
use super::{SECTION_COUNT, read_u32};

/// Section-head offset of the signed morph-record count.
pub const SECTION_MORPH_COUNT_OFFSET: usize = 0x10;
/// Section-head offset of the first self-relative morph-record offset.
pub const SECTION_MORPH_TABLE_OFFSET: usize = 0x14;
/// Record offset of the key byte the scan matches against entry `+0x77`.
pub const MORPH_KEY_OFFSET: usize = 7;
/// Runtime action-table slots the scan can reach (`section + 0xD` with
/// `section = 4`): the twelve `record[0]` entries, the four spliced swings
/// and the first dynamic slot, which is empty at load.
pub const SCAN_SLOT_COUNT: usize = 0x11;

/// Action-table words the loader rebases out of `record[0]`
/// (`slti v0,s4,0xc` at `0x80053298`).
const RECORD0_SLOT_COUNT: usize = 12;

/// One morph record of an equipment section, with the head bytes the
/// [`ClipMorph`] view drops, so it re-encodes byte for byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionClipMorph {
    /// Equipment section the record came from (`0..=4`).
    pub section: usize,
    /// The record's eight head bytes (`+0x01..=+0x04` the envelope keys,
    /// `+0x07` the match key).
    pub head: [u8; 8],
    /// The envelope and delta runs.
    pub morph: ClipMorph,
}

impl SectionClipMorph {
    /// The key the load scan matches against an entry's `+0x77`.
    pub fn key(&self) -> u8 {
        self.head[MORPH_KEY_OFFSET]
    }

    /// The record's on-disc bytes: the head, the run count, then each run's
    /// `(object, first_vertex, count)` words and 8-byte deltas - the extent
    /// the copy helper `FUN_80055854` walks.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = self.head.to_vec();
        out.extend((self.morph.records.len() as u32).to_le_bytes());
        for r in &self.morph.records {
            out.extend(r.object.to_le_bytes());
            out.extend(r.first_vertex.to_le_bytes());
            out.extend((r.deltas.len() as u32).to_le_bytes());
            for d in &r.deltas {
                for c in d {
                    out.extend(c.to_le_bytes());
                }
            }
        }
        out
    }

    /// Vertices the record's runs cover.
    pub fn vertex_count(&self) -> usize {
        self.morph.records.iter().map(|r| r.deltas.len()).sum()
    }
}

/// Parse the morph records of one decoded equipment section, in table
/// order. A negative or zero count is an empty list.
pub fn section_clip_morphs(section: usize, decoded: &[u8]) -> Result<Vec<SectionClipMorph>> {
    let count = decoded
        .get(SECTION_MORPH_COUNT_OFFSET..SECTION_MORPH_COUNT_OFFSET + 2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .context("section head ends before the morph count")?;
    let mut out = Vec::new();
    for i in 0..usize::try_from(count).unwrap_or(0) {
        let off = read_u32(decoded, SECTION_MORPH_TABLE_OFFSET + i * 4)?;
        let head: [u8; 8] = decoded
            .get(off as usize..off as usize + 8)
            .and_then(|b| b.try_into().ok())
            .with_context(|| format!("section {section} morph {i} head at {off:#x} past end"))?;
        let morph = parse_clip_morph(decoded, off)
            .with_context(|| format!("section {section} morph {i} at {off:#x} runs past end"))?;
        out.push(SectionClipMorph {
            section,
            head,
            morph,
        });
    }
    Ok(out)
}

/// What the load scan links for one character and equipped set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartyClipMorphs {
    /// Every linked copy, in link order: lane index `n` (1-based, as the
    /// monster archive's entries carry it) is `table[n - 1]`.
    pub table: Vec<Option<ClipMorph>>,
    /// Per runtime action-table slot, the entry's `+0x04` / `+0x08` lanes
    /// (`0` = none).
    pub slot_lanes: [[u32; 2]; SCAN_SLOT_COUNT],
    /// Per art-bank record, the embedded entry's `+0x04` / `+0x08` lanes.
    pub art_lanes: Vec<[u32; 2]>,
    /// The section records the scan walked, linked or not.
    pub records: Vec<SectionClipMorph>,
}

impl PartyClipMorphs {
    /// Write `lanes` into an entry head's `+0x04` / `+0x08` words, as the
    /// scan's two stores do (`0x80053424` / `0x80053430`). A head too short
    /// to hold them is left alone.
    pub fn stamp(head: &mut [u8], lanes: [u32; 2]) {
        for (i, lane) in lanes.into_iter().enumerate() {
            if let Some(w) = head.get_mut(4 + i * 4..8 + i * 4) {
                w.copy_from_slice(&lane.to_le_bytes());
            }
        }
    }
}

/// The scan's store: the first link of an entry lands in `+0x04`, every
/// later one in `+0x08` (`lw v0,0x4(a1); bne v0,zero` at `0x8005340C`).
fn link(lanes: &mut [u32; 2], lane: u32) {
    if lanes[0] == 0 {
        lanes[0] = lane;
    } else {
        lanes[1] = lane;
    }
}

/// Run the load scan for the player file `buf` and the equipped set
/// `equipped` (the char record's `+0x196..+0x19A` bytes).
///
/// A slot the table does not hold yet when its section is scanned (a swing
/// a later section splices, the dynamic slot) is a null pointer in retail
/// and matches nothing here.
// PORT: FUN_80052FA0 (morph-link half) - `0x80053394..0x80053528`: the
// per-record slot scan over `section + 0xD` slots with its `+0x77` compare,
// the `+0x04`-then-`+0x08` stores, the `FUN_80055854` copy per match, and
// the art-bank scan a record with no slot match falls to.
pub fn party_clip_morphs(
    buf: &[u8],
    pack: &BattleDataPack,
    equipped: &[u8; SECTION_COUNT],
) -> Result<PartyClipMorphs> {
    let record0 = decode_record0(buf)?;
    let mut slot_keys: [Option<u8>; SCAN_SLOT_COUNT] = [None; SCAN_SLOT_COUNT];
    for (slot, key) in slot_keys.iter_mut().enumerate().take(RECORD0_SLOT_COUNT) {
        let off = read_u32(&record0, slot * 4)? as usize;
        if off != 0 {
            *key = record0.get(off + ATTACH_KEY_OFFSET).copied();
        }
    }
    let bank = read_u32(&record0, 0x58)? as usize;
    let art_count = record0.get(bank).copied().map_or(0, usize::from);
    let art_keys: Vec<Option<u8>> = (0..art_count)
        .map(|k| {
            record0
                .get(bank + 4 + k * ART_RECORD_STRIDE + ART_ENTRY_OFFSET + ATTACH_KEY_OFFSET)
                .copied()
        })
        .collect();

    let mut out = PartyClipMorphs {
        art_lanes: vec![[0; 2]; art_count],
        ..Default::default()
    };
    let selected = select_sections(pack, equipped)?;
    for (section, rec) in selected.iter().enumerate() {
        let decoded = decode_record(buf, pack, rec.index)
            .with_context(|| format!("decode section {section} (id {:#x})", rec.id))?
            .bytes;
        // The swing splice runs ahead of the section's scan.
        let mut swings = Vec::new();
        if section >= 2 {
            swings.push((0xC + section - 2, read_u32(&decoded, 4)? as usize));
        }
        if section == 4 {
            swings.push((0xF, read_u32(&decoded, 8)? as usize));
        }
        for (slot, off) in swings {
            slot_keys[slot] = decoded.get(off + ATTACH_KEY_OFFSET).copied();
        }
        for m in section_clip_morphs(section, &decoded)? {
            let key = Some(m.key());
            let mut taken = false;
            let scanned = (section + 0xD).min(SCAN_SLOT_COUNT);
            for (slot, slot_key) in slot_keys.iter().enumerate().take(scanned) {
                if *slot_key == key {
                    out.table.push(Some(m.morph.clone()));
                    link(&mut out.slot_lanes[slot], out.table.len() as u32);
                    taken = true;
                }
            }
            if !taken {
                for (k, art_key) in art_keys.iter().enumerate() {
                    if *art_key == key {
                        out.table.push(Some(m.morph.clone()));
                        link(&mut out.art_lanes[k], out.table.len() as u32);
                    }
                }
            }
            out.records.push(m);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monster_archive::ClipMorphRecord;

    fn sample() -> SectionClipMorph {
        SectionClipMorph {
            section: 3,
            head: [0, 2, 4, 9, 12, 0, 0, 0x2A],
            morph: ClipMorph {
                keys: [2, 4, 9, 12],
                records: vec![
                    ClipMorphRecord {
                        object: 15,
                        first_vertex: 3,
                        deltas: vec![[1, -2, 3, 0], [-40, 50, -60, 0]],
                    },
                    ClipMorphRecord {
                        object: 16,
                        first_vertex: 0,
                        deltas: vec![[7, 8, 9, 0]],
                    },
                ],
            },
        }
    }

    /// A section head with one morph record parses back to the record it
    /// was encoded from, and the record re-encodes to the same bytes.
    #[test]
    fn a_section_record_round_trips() {
        let m = sample();
        let body = m.encode();
        let mut section = vec![0u8; 0x18];
        section[0x10..0x12].copy_from_slice(&1i16.to_le_bytes());
        section[0x14..0x18].copy_from_slice(&0x18u32.to_le_bytes());
        section.extend(&body);
        let got = section_clip_morphs(3, &section).unwrap();
        assert_eq!(got, vec![m]);
        assert_eq!(got[0].encode(), body);
        assert_eq!(got[0].key(), 0x2A);
        assert_eq!(got[0].vertex_count(), 3);
    }

    /// A negative count is an empty list, as the scan's `blez` reads it.
    #[test]
    fn a_negative_count_links_nothing() {
        let mut section = vec![0u8; 0x18];
        section[0x10..0x12].copy_from_slice(&(-1i16).to_le_bytes());
        assert!(section_clip_morphs(0, &section).unwrap().is_empty());
    }

    /// The first link takes `+0x04` and every later one `+0x08`.
    #[test]
    fn the_second_link_takes_the_second_lane() {
        let mut lanes = [0; 2];
        link(&mut lanes, 1);
        link(&mut lanes, 2);
        link(&mut lanes, 3);
        assert_eq!(lanes, [1, 3]);
        let mut head = vec![0u8; 0x54];
        PartyClipMorphs::stamp(&mut head, lanes);
        assert_eq!(&head[4..12], &[1, 0, 0, 0, 3, 0, 0, 0]);
    }
}

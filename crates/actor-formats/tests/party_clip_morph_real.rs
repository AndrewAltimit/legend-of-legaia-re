//! Disc-gated census of the party's clip morphs (see
//! `docs/formats/battle-data-pack.md` § Clip morphs): every equipment
//! section's morph records parse and re-encode byte for byte, every record
//! addresses vertices the assembled mesh holds, and the load scan links
//! the lanes the retail draw runs on the arts films' loadouts.
//!
//! Skips silently when `LEGAIA_DISC_BIN` is unset.

use std::path::PathBuf;

use legaia_actor_formats::{battle_char_assembly as bca, battle_data_pack};

fn prot_dir() -> Option<PathBuf> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return None;
    }
    let cands = [
        PathBuf::from("extracted/PROT"),
        PathBuf::from("../../extracted/PROT"),
    ];
    let dir = cands.into_iter().find(|p| p.is_dir());
    if dir.is_none() {
        eprintln!("[skip] extracted/PROT missing");
    }
    dir
}

const PLAYER_FILES: [(&str, &str); 4] = [
    ("Vahn", "0863_edstati3.BIN"),
    ("Noa", "0864_edstati3.BIN"),
    ("Gala", "0865_battle_data.BIN"),
    ("Terra", "0866_battle_data.BIN"),
];

/// Every descriptor entry's morph records round-trip, and their extent is
/// what the section's offsets say (each record ends where the next starts
/// or inside the section).
#[test]
fn every_section_morph_record_round_trips() {
    let Some(dir) = prot_dir() else { return };
    let mut total = 0usize;
    for (name, file) in PLAYER_FILES {
        let raw = std::fs::read(dir.join(file)).expect("read player file");
        let pack = battle_data_pack::parse(&raw).expect("descriptor table");
        let mut section = 0usize;
        for rec in &pack.records {
            if section >= bca::SECTION_COUNT {
                break;
            }
            let d = battle_data_pack::decode_record(&raw, &pack, rec.index)
                .expect("decode slot")
                .bytes;
            let morphs = bca::section_clip_morphs(section, &d)
                .unwrap_or_else(|e| panic!("{name} section {section} id {:#x}: {e:#}", rec.id));
            for (i, m) in morphs.iter().enumerate() {
                let off = u32::from_le_bytes(
                    d[bca::SECTION_MORPH_TABLE_OFFSET + i * 4..][..4]
                        .try_into()
                        .unwrap(),
                ) as usize;
                let enc = m.encode();
                assert_eq!(
                    &d[off..off + enc.len()],
                    &enc[..],
                    "{name} section {section} id {:#x} morph {i}",
                    rec.id
                );
                assert_ne!(m.key(), 0, "{name} section {section}: a zero key");
                eprintln!(
                    "{name} section {section} id {:#04x} morph {i}: key {:#04x} keys {:?} runs {} verts {}",
                    rec.id,
                    m.key(),
                    m.morph.keys,
                    m.morph.records.len(),
                    m.vertex_count()
                );
                total += 1;
            }
            if rec.id == 0 {
                section += 1;
            }
        }
    }
    assert!(total > 0, "the player files carry morph records");
    eprintln!("{total} section morph records");
}

/// The default loadout's scan: every linked run addresses vertices the
/// assembled mesh holds, and each character's links are printed for the
/// census.
#[test]
fn the_default_loadout_links_lanes_inside_the_assembled_mesh() {
    let Some(dir) = prot_dir() else { return };
    for (name, file) in PLAYER_FILES {
        let raw = std::fs::read(dir.join(file)).expect("read player file");
        let pack = battle_data_pack::parse(&raw).expect("descriptor table");
        let equipped = [0u8; bca::SECTION_COUNT];
        let links = bca::party_clip_morphs(&raw, &pack, &equipped).expect("scan");
        let asm = bca::assemble_character(&raw, &pack, &equipped).expect("assemble");
        let tmd = legaia_tmd::parse(&asm.tmd).expect("assembled tmd");
        for m in links.table.iter().flatten() {
            for r in &m.records {
                let o = tmd
                    .objects
                    .get(r.object as usize)
                    .unwrap_or_else(|| panic!("{name}: morph object {} past the mesh", r.object));
                assert!(
                    r.first_vertex as usize + r.deltas.len() <= o.vertices.len(),
                    "{name}: run {}+{} past object {}'s {} vertices",
                    r.first_vertex,
                    r.deltas.len(),
                    r.object,
                    o.vertices.len()
                );
            }
        }
        for (slot, lanes) in links.slot_lanes.iter().enumerate() {
            if lanes != &[0, 0] {
                eprintln!("{name} slot {slot:#x}: lanes {lanes:?}");
            }
        }
        for (k, lanes) in links.art_lanes.iter().enumerate() {
            if lanes != &[0, 0] {
                let v: usize = lanes
                    .iter()
                    .filter(|&&l| l != 0)
                    .map(|&l| {
                        links.table[l as usize - 1]
                            .as_ref()
                            .map_or(0, |m| m.records.iter().map(|r| r.deltas.len()).sum())
                    })
                    .sum();
                eprintln!(
                    "{name} art record {k} (id {:#x}): lanes {lanes:?}, {v} vertices",
                    k + 0x10
                );
            }
        }
    }
}

/// The lanes retail's draw runs on the arts films' loadouts
/// (`retail-exec battle-cost --mode drawctx`): Noa's weapon `0x11` links two
/// lanes of 65 vertices into her left swing, and Gala's footwear `0x69` one
/// of 38 into his down swing and one of 39 into his up swing.
#[test]
fn the_filmed_loadouts_link_the_lanes_retail_draws() {
    let Some(dir) = prot_dir() else { return };
    let verts = |links: &bca::PartyClipMorphs, slot: usize| -> Vec<usize> {
        links.slot_lanes[slot]
            .iter()
            .filter(|&&l| l != 0)
            .map(|&l| {
                links.table[l as usize - 1]
                    .as_ref()
                    .map_or(0, |m| m.records.iter().map(|r| r.deltas.len()).sum())
            })
            .collect()
    };
    let raw = std::fs::read(dir.join(PLAYER_FILES[1].1)).expect("Noa's file");
    let pack = battle_data_pack::parse(&raw).expect("descriptor table");
    let noa = bca::party_clip_morphs(&raw, &pack, &[0, 0, 0x11, 0, 0]).expect("scan");
    assert_eq!(verts(&noa, 0xC), vec![65, 65]);
    let raw = std::fs::read(dir.join(PLAYER_FILES[2].1)).expect("Gala's file");
    let pack = battle_data_pack::parse(&raw).expect("descriptor table");
    let gala = bca::party_clip_morphs(&raw, &pack, &[0, 0, 0, 0, 0x69]).expect("scan");
    assert_eq!(verts(&gala, 0xE), vec![38]);
    assert_eq!(verts(&gala, 0xF), vec![39]);
}

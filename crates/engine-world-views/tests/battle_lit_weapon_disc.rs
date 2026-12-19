//! Disc-gated: the one battle model with light-source rows, Gala's weapon
//! `0x19`, shades under the mode initialiser's light.
//!
//! Of every equipment record in the four player battle files and every monster
//! archive mesh, that weapon alone carries group flags `0x10..=0x17` (two
//! objects of `0x11`). Retail's body draw loads no light matrix, so the faces
//! take the light the switch into the battle set
//! (`battle_draws::shade_battle_lit_rows`): one shade a face, whatever the
//! pose. Skip-passes without `LEGAIA_DISC_BIN` or the extracted tree.

use std::path::PathBuf;

use legaia_actor_formats::{battle_data_pack, monster_archive};
use legaia_engine_core::world::World;
use legaia_engine_scene::scene::ProtIndex;
use legaia_engine_world_views::battle_draws::shade_battle_lit_rows;
use legaia_tmd::mesh::{has_lit_rows, tmd_to_vram_mesh};

/// Extraction entries of Vahn's, Noa's, Gala's and Terra's battle files.
const PLAYER_FILES: [u32; 4] = [863, 864, 865, 866];

fn extracted() -> Option<PathBuf> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return None;
    }
    let d = ["../../extracted", "extracted"]
        .map(PathBuf::from)
        .into_iter()
        .find(|d| d.join("PROT.DAT").is_file());
    if d.is_none() {
        eprintln!("[skip] extracted tree missing");
    }
    d
}

#[test]
fn galas_weapon_alone_is_lit_and_keeps_one_shade_a_face() {
    let Some(dir) = extracted() else {
        return;
    };
    let index = ProtIndex::open_extracted(&dir).expect("open extracted tree");
    let mut lit_models = Vec::new();
    for entry in PLAYER_FILES {
        let file = index.entry_bytes(entry).expect("player battle file");
        let pack = battle_data_pack::parse(&file).expect("descriptor table");
        for (i, d) in pack.records.iter().enumerate() {
            let Ok(decoded) = battle_data_pack::decode_record(&file, &pack, i) else {
                continue;
            };
            let magic = 0x8000_0002u32.to_le_bytes();
            let Some(at) = decoded.bytes.windows(4).position(|w| w == magic) else {
                continue;
            };
            let raw = decoded.bytes[at..].to_vec();
            let Ok(tmd) = legaia_tmd::parse(&raw) else {
                continue;
            };
            if has_lit_rows(&tmd, &raw) {
                lit_models.push((entry, d.id, tmd, raw));
            }
        }
    }
    let [(entry, id, tmd, raw)] = lit_models.as_slice() else {
        panic!("one lit equipment record, got {}", lit_models.len());
    };
    assert_eq!((*entry, *id), (865, 0x19));

    let rest = tmd_to_vram_mesh(tmd, raw);
    let mut colors = rest.colors.clone();
    let world = World::default();
    let lit = shade_battle_lit_rows(&world, 2, tmd, raw, [0x80; 3], &mut colors).expect("lit rows");
    assert_eq!(lit.iter().filter(|l| **l).count(), 72 * 3);
    // The back colour's eighth is the floor; every face is grey (one light).
    let shades: Vec<u8> = (0..colors.len())
        .filter(|&i| lit[i])
        .map(|i| {
            assert!(colors[i][0] == colors[i][1] && colors[i][1] == colors[i][2]);
            colors[i][0]
        })
        .collect();
    assert_eq!(shades.iter().min(), Some(&0x10));
    assert!(shades.iter().any(|&s| s > 0x70), "a face toward the light");
    // A baked corner keeps its word and draws on the body's cue.
    assert!((0..colors.len()).any(|i| !lit[i]));
    assert!((0..colors.len()).all(|i| lit[i] || colors[i] == rest.colors[i]));

    let archive = index.entry_bytes(867).expect("monster archive");
    let mut meshes = 0;
    for id in 1..=monster_archive::slot_count(&archive) as u16 {
        let Ok(Some(m)) = monster_archive::mesh(&archive, id) else {
            continue;
        };
        meshes += 1;
        let raw = m.tmd_bytes();
        let tmd = legaia_tmd::parse(raw).expect("monster TMD");
        assert!(!has_lit_rows(&tmd, raw), "monster {id:#x}");
    }
    assert!(meshes > 100, "{meshes} monster meshes");
}

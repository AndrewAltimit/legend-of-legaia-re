//! Disc-gated: a party member's swing blends the clip-morph lanes the load
//! scan links out of the equipment sections (`FUN_80052FA0`), through the
//! same path a monster's clip takes (`World::battle_morphed_tmd`, the port
//! of `FUN_800495C8` / `FUN_80049858`).
//!
//! Noa's weapon `0x11` carries two morph records of 65 vertices keyed to its
//! left swing (action slot `0xC`); retail's draw walks two lanes and 130
//! vertices on her seat while that swing plays (`retail-exec battle-cost
//! --mode drawctx` on `battle_jou_party_noa_chain_mid`). Skip-passes without
//! `LEGAIA_DISC_BIN` or the extracted tree.

use std::path::PathBuf;

use legaia_engine_battle::battle_anim::MonsterAnimPlayer;
use legaia_engine_core::battle_party_form::install_party_battle_forms;
use legaia_engine_core::world::World;
use legaia_engine_scene::scene::ProtIndex;

const NOA: usize = 1;
const LEFT_SWING: u8 = 0xC;
/// The char record's equipped-weapon byte (`+0x196 + 2`, section 2).
const WEAPON_OFFSET: usize = 0x198;

fn extracted() -> Option<PathBuf> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return None;
    }
    let mut dirs = Vec::new();
    if let Some(d) = std::env::var_os("LEGAIA_EXTRACTED_DIR") {
        dirs.push(PathBuf::from(d));
    }
    dirs.push(PathBuf::from("../../extracted"));
    dirs.push(PathBuf::from("extracted"));
    let d = dirs.into_iter().find(|d| d.join("PROT.DAT").is_file());
    if d.is_none() {
        eprintln!("[skip] extracted tree missing");
    }
    d
}

fn verts(t: &legaia_tmd::Tmd) -> Vec<Vec<[i16; 3]>> {
    t.objects
        .iter()
        .map(|o| o.vertices.iter().map(|v| [v.x, v.y, v.z]).collect())
        .collect()
}

#[test]
fn noa_left_swing_blends_her_weapons_two_lanes() {
    let Some(dir) = extracted() else {
        return;
    };
    let index = ProtIndex::open_extracted(&dir).expect("open extracted tree");
    let mut world = World::default();
    let blank = vec![0u8; 0x414];
    let mut noa = blank.clone();
    noa[WEAPON_OFFSET] = 0x11;
    world.party.roster.members = (0..4)
        .map(|i| {
            legaia_save::CharacterRecord::parse(if i == NOA { &noa } else { &blank })
                .expect("record")
        })
        .collect();
    world.party.party_count = 3;
    world.enter_battle(3, 1);
    let forms = install_party_battle_forms(&index, &mut world);
    let form = forms
        .forms
        .iter()
        .find(|f| f.member == NOA)
        .expect("Noa's form");
    assert!(form.assembled, "Noa assembles");
    // Her head section's record (linked into art record 0), then the
    // weapon's two.
    assert_eq!(form.clip_morphs.len(), 3);

    let clips = world.actors[NOA]
        .battle_action_clips
        .clone()
        .expect("action clips");
    let swing = clips[usize::from(LEFT_SWING)].clone().expect("left swing");
    let seat = |world: &mut World, frame: i32| {
        let player = MonsterAnimPlayer::new(&swing).expect("player");
        world.set_actor_battle_animation(NOA, player);
        world.actors[NOA].battle.current_anim = LEFT_SWING;
        assert!(world.seat_battle_clip_cursor(NOA, LEFT_SWING, frame * 16));
    };

    // The walk is the lanes' own, whatever the weights: two lanes, a record
    // each, 65 vertices each.
    seat(&mut world, 0);
    assert_eq!(world.battle_clip_morph_walk(NOA), (2, 2, 130));
    // Both envelopes open past frame 0, so the rest mesh stands there.
    assert!(world.battle_morphed_tmd(NOA, &form.tmd).is_none());

    // Frame 8: the first lane at full weight (keys 6, 8, 8, 15), the second
    // still shut (keys 9, 13, 13, 15).
    seat(&mut world, 8);
    let lanes = world.battle_clip_morph_lanes(NOA);
    assert_eq!(lanes.len(), 1);
    assert_eq!(lanes[0].1, 0x1000);
    let record = lanes[0].0.records[0].clone();
    let morphed = world
        .battle_morphed_tmd(NOA, &form.tmd)
        .expect("a blended mesh");
    let (rest, blended) = (verts(&form.tmd), verts(&morphed));
    let (object, first) = (record.object as usize, record.first_vertex as usize);
    let mut moved = 0;
    for (o, (a, b)) in rest.iter().zip(&blended).enumerate() {
        for (v, (va, vb)) in a.iter().zip(b).enumerate() {
            if va != vb {
                assert_eq!(o, object, "only the lane's object moves");
                assert!((first..first + record.deltas.len()).contains(&v));
                moved += 1;
            }
        }
    }
    assert!(moved > 0, "the lane moves its run");

    // Frame 11: both lanes blend.
    seat(&mut world, 11);
    assert_eq!(world.battle_clip_morph_lanes(NOA).len(), 2);

    // The idle loop names no lane.
    let idle = clips[0].clone().expect("idle clip");
    let player = MonsterAnimPlayer::new(&idle).expect("player");
    world.set_actor_battle_animation(NOA, player);
    assert_eq!(world.battle_clip_morph_walk(NOA), (0, 0, 0));
}

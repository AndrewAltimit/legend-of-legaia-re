//! The placement spawner's clip-phase `rand()` draw (`FUN_8003A1E4`,
//! `0x8003A410`): one draw per placement with a move, in spawn order, before
//! the record's prologue slice.

use crate::world::World;
use legaia_scene_formats::man_section::{ManFile, ManHeader, SectionRef};

/// A MAN whose partition-1 records carry `anims` as their header anim byte
/// (`[n = 0][model][anim][tile x][tile z]`, then an idle `21`).
fn man_with_placements(anims: &[u8]) -> (ManFile, Vec<u8>) {
    let data_region_offset = 0x40usize;
    let mut man = vec![0u8; data_region_offset];
    let mut offsets = Vec::new();
    for &anim in anims {
        offsets.push((man.len() - data_region_offset) as u32);
        man.extend_from_slice(&[0x00, 0x01, anim, 0x05, 0x05, 0x21]);
    }
    let man_file = ManFile {
        header: ManHeader {
            status_flags: 0,
            low_flag: false,
            depth_lut: [0; 16],
            partition_counts: [0, anims.len() as i16, 0],
            u24_at_28: 0,
        },
        partitions: [vec![], offsets, vec![]],
        data_region_offset,
        sections: std::array::from_fn(|_| SectionRef {
            offset: man.len(),
            length: 0,
        }),
    };
    (man_file, man)
}

fn step(seed: u32) -> u32 {
    legaia_engine_system::rand::world_lcg_step(seed)
}

#[test]
fn each_placement_with_a_move_draws_once_in_spawn_order() {
    // Record 0 is the scene controller (the spawn loop runs `1..N1`); the
    // second and fourth placements carry a move.
    let (man_file, man) = man_with_placements(&[9, 3, 0, 7]);
    let mut w = World::new();
    w.rng_state = 0x0ABC_1234;
    w.draw_placement_spawn_phases(&man_file, &man);
    let s1 = step(0x0ABC_1234);
    let s2 = step(s1);
    assert_eq!(w.rng_state, s2, "one draw per placement with a move");
    let shape = legaia_engine_system::rand::bios_rand_shape;
    assert_eq!(w.npcs.phase_draws.get(&1), Some(&(shape(s1), 3)));
    assert_eq!(w.npcs.phase_draws.get(&3), Some(&(shape(s2), 7)));
    assert!(!w.npcs.phase_draws.contains_key(&2), "no move, no draw");
    assert!(
        !w.npcs.phase_draws.contains_key(&0),
        "the controller is not spawned"
    );
}

/// A prologue's `4C 51 <x> <z> <depth> 00` stops the clip the spawner bound:
/// `+0x5C = 0` returns the consumer at `0x8002052C`, so the actor stands on
/// the header clip at the frame the spawn draw picked until a script names a
/// move.
#[test]
fn a_seat_on_move_zero_stands_on_the_spawn_frame() {
    use legaia_engine_field::field_anim::{FieldClipPlayer, synth_anm_bundle};
    use legaia_engine_mode::mode::SceneMode;
    let (man_file, mut man) = man_with_placements(&[9, 3]);
    man.truncate(man.len() - 1);
    man.extend_from_slice(&[0x25, 0x4C, 0x51, 0x07, 0x08, 0x00, 0x00, 0x21]);
    let mut w = World::new();
    w.mode = SceneMode::Field;
    w.seed_field_channels(&man_file, &man);
    w.draw_placement_spawn_phases(&man_file, &man);
    let (draw, _) = w.npcs.phase_draws[&1];
    w.pre_run_field_channel_prologues();
    assert!(w.npcs.clip_held.contains(&1));
    assert_eq!(w.npcs.positions.get(&1), Some(&(0x3C0, 0x440)));

    let bundle = synth_anm_bundle(&[(10, 2), (10, 2), (10, 7)]);
    let player = FieldClipPlayer::from_record(&bundle, 2).unwrap();
    w.bind_npc_clip_cursor(1, 3, &player);
    let c = w.npcs.clip_cursors[&1];
    let at = ((draw % u32::from(c.frames)) << 4) as i16;
    assert_eq!(c.cursor, at, "the spawn draw's frame survives the seat");
    for _ in 0..5 {
        w.tick_npc_clips();
    }
    assert_eq!(w.npcs.clip_cursors[&1].cursor, at, "and stands there");

    w.seat_npc_run_anim(1, 3);
    w.drain_field_anim_cues(Some(&bundle), None, |_| Some(false));
    w.tick_npc_clips();
    assert_ne!(w.npcs.clip_cursors[&1].cursor, at, "a move releases it");
}

/// A record installed over live placements leaves the moves they were given
/// this frame waiting for their bind. Retail's dispatch (`FUN_8003BDE0`)
/// allocates one context and touches no other actor, so `town01` `P2[20]`,
/// which starts on the frame `P2[6]` re-seats its cast, does not freeze them
/// in the clips they walked in with.
#[test]
fn a_record_installed_over_live_placements_keeps_their_waiting_moves() {
    use legaia_engine_field::field_anim::{FieldClipPlayer, synth_anm_bundle};
    use legaia_engine_mode::mode::SceneMode;
    let (man_file, man) = man_with_placements(&[9, 3]);
    let bundle = synth_anm_bundle(&[(10, 2), (10, 5), (10, 7)]);
    let drawn = |w: &World| w.npcs.clip_players[&1].frame_count();
    let mut w = World::new();
    w.mode = SceneMode::Field;
    w.seed_field_channels(&man_file, &man);
    let walk = FieldClipPlayer::from_record(&bundle, 2).unwrap();
    w.bind_npc_clip_cursor(1, 3, &walk);
    w.set_npc_clip_players([(1, walk)].into());
    assert_eq!(drawn(&w), 7);

    w.seat_npc_run_anim(1, 2);
    assert!(w.install_cutscene_timeline_record(&man_file, &man, 1, 0, false));
    w.run_field_npc_clips(Some(&bundle), None, |_| Some(false));
    assert_eq!(w.npcs.clip_cursors[&1].anim_id, 2);
    assert_eq!(drawn(&w), 5, "the drawn clip follows the script's move");
}

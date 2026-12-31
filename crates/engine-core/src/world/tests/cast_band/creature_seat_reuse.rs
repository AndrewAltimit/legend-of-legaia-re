//! A summon creature seated on a seat the previous cast's creature left in
//! its defeat fade.
//!
//! The defect: a second Seru cast in one battle reuses the creature seat, and
//! the first creature can leave it with tint state `+0x21C = 2` and a
//! draining colour word. The engine's installer kept both, so the new
//! creature faded out, and the tint pass - which took any seat with no
//! monster record for a party seat - ran the party fade-done reset on it,
//! zeroing the clip PROT 0907's arm 7 had staged. Arm 8's bump then staged
//! clip `1` instead of `2`, and arm 10, which waits for clip `2`, held the
//! summon band's `0x36` for good (the full-game ladder's Rogue Tower boss,
//! Gala's Nighto after an earlier Puera).
//!
//! Retail's installer `FUN_801F19EC` resets the seat's presentation words,
//! and its tint pass `FUN_80050120` tests party by seat index (`< 3`), so
//! the creature's seat 7 never takes the party reset.

use super::*;
use legaia_engine_battle_vm::battle_action::ActorFlags;
use legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE;

/// A creature seat left mid defeat fade by an earlier cast's creature.
fn dirty_seat(world: &mut World, slot: usize) {
    let b = &mut world.actors[slot].battle;
    b.render_flag = STATE_DEFEAT_FADE;
    b.render_color = 688;
    b.flag_word = 0x8100_0000;
    b.impact_state = 3;
    // A shattering creature's word, and an after-image history whose
    // frames clear the ring-id gate.
    b.shatter = 0x800;
    let frame = crate::world::BattleGhostFrame {
        last_key: None,
        ring_cursor: None,
        morphs: Vec::new(),
        pose: legaia_anm::player::PoseFrame {
            bone_outputs: Vec::new(),
            factor: 0,
            finished: false,
        },
        pos: [1, 2, 3],
        ghost_eligible: true,
        clip_key: 4,
        variant_track: Default::default(),
        frame: 5,
    };
    world.actors[slot].battle_pose_history = std::iter::repeat_n(frame, 32).collect();
}

#[test]
fn the_installer_resets_a_reused_seats_presentation_words() {
    let mut world = module_code_world();
    world.arm_summon_stager(0, 0x85);
    dirty_seat(&mut world, 9);
    world.seat_summon_actor(9);
    let b = &world.actors[9].battle;
    // `0x801F1D5C`, `0x801F1D68`, `0x801F1E7C`, `0x801F1E88`.
    assert_eq!(b.render_color, u32::MAX, "+0x04 = -1");
    assert_eq!(b.flag_word, 0, "+0x08 = 0");
    assert_eq!(
        b.render_flag, 0,
        "+0x21C = 0: the stale defeat fade is gone"
    );
    assert_eq!(b.impact_state, 0, "+0x21F = 0");
    assert_eq!(b.shatter, 0, "+0x1BA = 0 (`0x801F1E94`)");
    // `+0x1FB..+0x21A` zeroed (`0x801F1E98..0x801F1EB0`): no frame of the
    // ring is a ghost, and the rings it does not touch keep their bytes.
    let hist = &world.actors[9].battle_pose_history;
    assert_eq!(hist.len(), 32);
    assert!(hist.iter().all(|f| !f.ghost_eligible));
    assert!(hist.iter().all(|f| f.pos == [1, 2, 3] && f.clip_key == 4));
}

/// A creature no cast owns (a debug spawn's, or one whose cast was cut short)
/// is off the seat when the next cast arms. Left there it took Gola Gola's
/// first staged clip ahead of the installer's resets, and PROT 0914's arm 7
/// waited for that clip's end for good.
#[test]
fn arming_a_cast_clears_a_creature_left_on_the_seat() {
    let mut world = module_code_world();
    world.seat_summon_actor(9);
    assert!(world.actors[9].active);
    world.stage_spell_anim_trigger(0, 0x8C);
    assert_eq!(world.casting.summon_actor_slot, None);
    assert!(!world.actors[9].active);
}

/// A module held ahead of its hit by a poll that never answers lands its
/// outcome in the end and lets the band go.
#[test]
fn a_module_held_ahead_of_its_hit_lets_go() {
    let mut world = module_code_world();
    world.arm_summon_stager(0, 0x8C);
    let ticks = (0..60_000u32)
        .find(|_| {
            if world.take_pending_summon_spawn().is_some() {
                world.seat_summon_actor(9);
                world.actors[9].battle_action_clips = Some(Default::default());
            }
            // The creature never leaves this clip.
            world.actors[9].battle.current_anim = 1;
            !world.summon_stager_tick()
        })
        .expect("the band never let go");
    assert!(ticks > 0);
}

#[test]
fn the_creature_seats_fade_end_keeps_its_staged_clip() {
    let mut world = module_code_world();
    world.arm_summon_stager(0, 0x85);
    world.casting.summon_actor_slot = Some(9);
    world.actors[9].active = true;
    // A fade one step from its end, with a clip staged behind it.
    world.actors[9].battle.render_flag = STATE_DEFEAT_FADE;
    world.actors[9].battle.render_color = 8;
    world.actors[9].battle.queued_anim = 1;
    world.tick_battle_impact_fx();
    let b = &world.actors[9].battle;
    assert_eq!(b.render_color, 0, "the fade ran out");
    assert_eq!(
        b.queued_anim, 1,
        "seat 7 is not a party seat: no `+0x1DA = 0` reset"
    );
    assert_eq!(b.render_flag, STATE_DEFEAT_FADE, "no `+0x21C = 0` reset");
    assert!(!b.flag_bits.has(ActorFlags::WINDUP_DONE), "no `+0x1DC = 1`");

    // A party seat takes the reset (`0x80050344..0x80050354`).
    world.actors[0].battle.render_flag = STATE_DEFEAT_FADE;
    world.actors[0].battle.render_color = 8;
    world.actors[0].battle.queued_anim = 1;
    world.tick_battle_impact_fx();
    let b = &world.actors[0].battle;
    assert_eq!(b.queued_anim, 0);
    assert_eq!(b.render_flag, 0);
    assert!(b.flag_bits.has(ActorFlags::WINDUP_DONE));
}

/// PROT 0903's arm 11 pass stores `+0x21C = 2` and `+0x225 = 2` on the
/// creature (`0x801F75E4..0x801F75E8`), which opens the tint pass's fade gate
/// on its walking clip, and the drained word stops the node ticking.
#[test]
fn gimards_creature_fades_on_its_walking_clip() {
    let mut world = module_code_world();
    world.arm_summon_stager(0, 0x81);
    world.seat_summon_actor(9);
    {
        let b = &mut world.actors[9].battle;
        b.current_anim = 1;
        b.render_flag = STATE_DEFEAT_FADE;
        b.render_color = 0x0802_0080;
    }
    for _ in 0..0x100 {
        world.tick_battle_impact_fx();
        if world.actors[9].battle.render_color == 0 {
            break;
        }
    }
    assert_eq!(world.actors[9].battle.render_color, 0);
    assert!(world.battle_node_colour_is_zero(9));
}

/// The seat pass's presentation SM (`FUN_80050120`, called by the frame
/// driver after the action SM whose module ran the installer) eases the new
/// creature's `-1` colour word before its first draw: Mule's arm 5 seats it,
/// and retail draws it on that pass on the grass stage, where an un-eased
/// white word inverts to the zero word the draw tick skips.
#[test]
fn the_seat_pass_eases_the_new_creatures_colour_word() {
    let mut world = module_code_world();
    world.toggles.battle_sm_frame_cadence = true;
    world.battle.anim_pass_vsyncs = 4;
    world.battle.anim_pass_frame = Some(world.battle_frame_id());
    world.arm_summon_stager(0, 0x9B);
    world.seat_summon_actor(9);
    let b = &world.actors[9].battle;
    assert_eq!(b.render_flag, 0, "the installer's `+0x21C = 0`");
    assert_ne!(b.render_color, u32::MAX, "the seat pass eased `+0x04`");
    let lane = b.render_color & 0x3FF;
    assert!(
        lane < 0x3FF && lane > 0x200,
        "lane {lane:#x} eases toward 0x200"
    );
    // Outside the seat pass (a direct seat, no pass running) the word stays
    // the installer's.
    let mut world = module_code_world();
    world.arm_summon_stager(0, 0x9B);
    world.seat_summon_actor(9);
    assert_eq!(world.actors[9].battle.render_color, u32::MAX);
}

/// The seat a body-paced director frames on the pass that seats the creature
/// (`World::body_paced_pass_now`) is the one the host then makes: the
/// installer's seat on the caster with the seat arm's stores over it
/// (PROT 0911's arm 3 frames Orb there).
#[test]
fn the_predicted_seat_is_the_seat_the_host_makes() {
    for spell in [0x88u8, 0x89, 0x8A, 0x8B, 0x9B] {
        let mut world = module_code_world();
        world.actors[0].move_state.world_x = 300;
        world.actors[0].move_state.world_z = -500;
        world.actors[0].battle.facing_angle = 0x123;
        world.arm_summon_stager(0, spell);
        let spawn = world.casting.summon_stager.as_ref().expect("armed").spawn;
        let want = world.predicted_summon_seat(0, spell, spawn);
        world.seat_summon_actor(9);
        let a = &world.actors[9];
        assert_eq!(
            (want.x, want.y, want.z, want.facing),
            (
                a.move_state.world_x,
                a.move_state.world_y,
                a.move_state.world_z,
                a.battle.facing_angle & 0xFFF
            ),
            "spell {spell:#04x}"
        );
    }
}

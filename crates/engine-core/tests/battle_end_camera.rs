//! The battle camera through the end-of-battle sequence.
//!
//! Retail's results sequencer `FUN_8004E568` frames its pose actor on every
//! frame it runs: case 8 with `ctx[+0xD] = 1` through the load window - every
//! monster down and its node gone, so the stand-off arm - and case 6 from the
//! results frame on, which with the battle-end signal up is the battle-over
//! arm's close-up behind the posing character. The port used to leave the
//! camera on the far framing with the idle orbit for the whole sequence.
//!
//! Disc-free: synthetic party + the vanilla monster/formation tables.

use legaia_engine_battle::monster_catalog::{vanilla_formation_table, vanilla_monster_catalog};
use legaia_engine_battle::victory::VictoryPhase;
use legaia_engine_battle_vm::battle_cam_script::{
    BattleCamPhase, PARTY_BODY_RADIUS, prescale_tr_z,
};
use legaia_engine_core::battle_cam_inputs::battle_cam_inputs;
use legaia_engine_core::world::{Actor, World};
use legaia_engine_mode::mode::SceneMode;

fn world_in_a_battle() -> World {
    let mut w = World::new();
    while w.actors.len() < 8 {
        w.actors.push(Actor::default());
    }
    w.party.party_count = 3;
    for i in 0..3 {
        w.actors[i].active = true;
        w.actors[i].battle.hp = 100;
        w.actors[i].battle.max_hp = 100;
        w.actors[i].battle.liveness = 1;
        w.battle.set_battle_attack(i as u8, 60);
    }
    w.load_party(legaia_save::Party::zeroed(3));
    let mut party = w.party.roster.clone();
    for rec in party.members.iter_mut() {
        let mut h = rec.hp_mp_sp();
        h.hp_cur = 100;
        h.hp_max = 100;
        rec.set_hp_mp_sp(h);
    }
    w.load_party(party);
    w.set_formation_table(vanilla_formation_table(), vanilla_monster_catalog());
    // A win-pose table in the SCUS shape: every id in the `0x11..=0x18` band.
    w.tables.victory_pose_table = Some([[0x14; 6]; 4]);
    w.mode = SceneMode::Field;
    w
}

#[test]
fn the_victory_frames_the_pose_actor_not_the_far_orbit() {
    let mut w = world_in_a_battle();
    assert!(w.trigger_scripted_battle(0) || w.trigger_scripted_battle(1));
    for _ in 0..200 {
        if w.mode == SceneMode::Battle {
            break;
        }
        w.tick();
    }
    assert_eq!(w.mode, SceneMode::Battle);
    let (mut saw_load, mut saw_results) = (false, false);
    let mut results_yaw = None;
    for _ in 0..20_000 {
        w.tick();
        if w.mode != SceneMode::Battle {
            break;
        }
        let Some(seq) = w.battle.victory else {
            continue;
        };
        let phase = battle_cam_inputs(&w).phase;
        let pose = w.battle_cam_pose();
        let leader = w.battle_display_trio(seq.pose_actor).unwrap();
        match seq.phase {
            VictoryPhase::Loading { frames_left } => {
                assert_eq!(phase, BattleCamPhase::ActionEnd, "case 8 in the load");
                if frames_left < 4 {
                    // Closing on the stand-off arm: level, `0x400` up,
                    // `radius * 5 / 2` back, on the leader. Case 8 is
                    // re-armed every pass, an ease-out over `a3 = 0xC`
                    // that is still closing the last few units by the end
                    // of the 80-frame load, so the pose is near, not on, it.
                    let near = |a: f32, b: f32| (a - b).abs() <= 24.0;
                    assert!(near(pose.pitch, 0.0), "{pose:?}");
                    assert!(near(pose.tr[1], 1024.0), "{pose:?}");
                    assert!(
                        near(pose.tr[2], prescale_tr_z(PARTY_BODY_RADIUS * 5 / 2)),
                        "{pose:?}"
                    );
                    assert!(near(pose.focus[0], leader[0]), "{pose:?}");
                    assert!(near(pose.focus[2], leader[2]), "{pose:?}");
                    saw_load = true;
                }
            }
            VictoryPhase::Results { hold } => {
                assert_eq!(phase, BattleCamPhase::Action, "case 6 from the results");
                // The script indexes the latched byte `+0x1DB`
                // (`0x801D5DAC`): no pose until the pose clip's commit, the
                // staged pose from then on.
                let anim = battle_cam_inputs(&w).action.anim_id;
                let latched = w.actors[seq.pose_actor].battle.latched_anim;
                assert_eq!(anim, latched, "hold {hold}");
                if hold == 1 {
                    assert_eq!(anim, 0, "the results pass frames the bare base");
                }
                if hold > 40 {
                    assert_eq!(anim, 0x14, "hold {hold}: the committed pose");
                }
                if hold > 40 {
                    // The battle-over close-up: 0x500 back at most, on the
                    // leader, and the idle orbit no longer turns it.
                    assert!(pose.tr[2] <= prescale_tr_z(0x500), "{pose:?}");
                    assert_eq!(pose.focus, [leader[0], 0.0, leader[2]]);
                    let yaw = *results_yaw.get_or_insert(pose.yaw);
                    // The re-armed tween's tail may still close a unit or
                    // two; the orbit would turn it `4` a step, every step.
                    assert!(
                        (pose.yaw - yaw).abs() <= 8.0,
                        "no orbit through the hold: {} / {yaw}",
                        pose.yaw
                    );
                    saw_results = true;
                }
            }
            VictoryPhase::Exit { .. } => {
                assert_eq!(phase, BattleCamPhase::Action, "case 6 through the fade");
            }
        }
    }
    assert!(saw_load && saw_results, "the sequence ran both framings");
}

/// The battle-over close-up sits right behind the pose actor, so the
/// near-camera ghost pass (`FUN_8004DC68`) reaches it - and retail spares it
/// because the pass's acting slot `ctx[+0x13]` **is** the pose actor
/// (`noa_levelup_banner`: `ctx[+0x13] == 0`, seat 0's `+0x8` clear, seat 0
/// filling the foreground opaque). The engine's acting mirror keeps the last
/// actor of the fight, so a win landed by another seat used to fade the
/// framed leader to a giant `B + F/4` ghost.
#[test]
fn the_pose_actor_stays_solid_under_its_own_close_up() {
    const GHOST: u32 = 0x8300_0000;
    let mut w = world_in_a_battle();
    assert!(w.trigger_scripted_battle(0) || w.trigger_scripted_battle(1));
    for _ in 0..200 {
        if w.mode == SceneMode::Battle {
            break;
        }
        w.tick();
    }
    assert_eq!(w.mode, SceneMode::Battle);
    let mut checked = 0;
    for _ in 0..20_000 {
        if w.battle.victory.is_some() {
            // The killing blow came from the last seat.
            w.battle_ctx.active_actor = 2;
        }
        w.tick();
        if w.mode != SceneMode::Battle {
            break;
        }
        let Some(seq) = w.battle.victory else {
            continue;
        };
        if matches!(seq.phase, VictoryPhase::Results { hold } if hold > 40) {
            let word = w.actors[seq.pose_actor].battle.flag_word;
            assert_eq!(word & GHOST, 0, "pose actor ghosted: {word:#010x}");
            checked += 1;
        }
    }
    assert!(checked > 0, "the results hold ran");
}

/// The results sequencer's passes are priced into the frame cost ring like
/// any other battle frame (`FUN_80016B6C` measures every frame), so the
/// win pose's commit - its bank record's `"ME"` decode on its pass - runs
/// the pass after it at step `4` and the next fifteen at `3` while the
/// clamped entry stays in the ring, as every PCSX-Redux end film reads.
#[test]
fn a_dear_results_pass_raises_the_step_through_the_ring() {
    let mut w = world_in_a_battle();
    assert!(w.trigger_scripted_battle(0) || w.trigger_scripted_battle(1));
    for _ in 0..200 {
        if w.mode == SceneMode::Battle {
            break;
        }
        w.tick();
    }
    let mut seeded = false;
    let mut steps = Vec::new();
    for _ in 0..20_000 {
        let in_results = matches!(
            w.battle.victory.map(|s| s.phase),
            Some(VictoryPhase::Results { .. })
        );
        if in_results && !seeded {
            // A commit's decode, which the next priced pass takes.
            w.battle.me_decode_work = 700;
            seeded = true;
        }
        w.tick();
        if w.mode != SceneMode::Battle || (seeded && w.battle.victory.is_none()) {
            break;
        }
        if seeded && w.battle.pass_step() != 0 {
            steps.push(w.battle.pass_step());
        }
    }
    assert!(seeded, "the results hold ran");
    // The dear pass's own frame, then four, then the clamp's fifteen threes.
    let after: Vec<u8> = steps.iter().copied().skip(1).take(17).collect();
    assert_eq!(after[0], 4, "{steps:?}");
    assert!(after[1..16].iter().all(|&s| s == 3), "{steps:?}");
    assert_eq!(after[16], 2, "{steps:?}");
}

/// A wipe's pose seat is the monster that landed the blow, and case 6 with
/// a monster seat takes the in-fight arm even under the battle-end signal
/// (the fork at `0x801D5CFC` wants a party seat): that arm frames the live
/// pair `+0x34 / +0x38` (`0x801D64F0` / `0x801D6500`), not the display pair
/// the battle-over arm reads (`0x801D5D30` / `0x801D5D40`). Framed on the
/// display pair, the loss window's camera swayed with the taunt's centroid
/// (`battle_jou_party_wipe_hold_retail`: retail's focus is Jou's live
/// `(-870, 850)`).
#[test]
fn a_wipe_frames_the_monster_on_its_live_pair() {
    let mut w = world_in_a_battle();
    assert!(w.trigger_scripted_battle(0) || w.trigger_scripted_battle(1));
    for _ in 0..20_000 {
        w.tick();
        if matches!(
            w.battle.victory.map(|s| s.phase),
            Some(VictoryPhase::Results { .. })
        ) {
            break;
        }
    }
    let mut seq = w.battle.victory.expect("the fight reached its results");
    let party = usize::from(w.party.party_count);
    // The party pose seat frames its display pair.
    let pose = seq.pose_actor;
    w.actors[pose].battle.seat = Some((
        w.actors[pose].move_state.world_x + 40,
        w.actors[pose].move_state.world_z - 30,
    ));
    let acting = battle_cam_inputs(&w).acting.unwrap();
    let d = w.battle_display_trio(pose).unwrap();
    assert_eq!([acting.world[0], acting.world[2]], [d[0], d[2]]);
    // A monster pose seat on a wipe frames its live pair.
    let m = party;
    w.actors[m].move_state.world_x = -870;
    w.actors[m].move_state.world_z = 850;
    w.actors[m].battle.seat = Some((-883, 861));
    seq.cause = legaia_engine_battle_vm::battle_action::BattleEndCause::PartyWipe;
    seq.pose_actor = m;
    w.battle.victory = Some(seq);
    let acting = battle_cam_inputs(&w).acting.unwrap();
    assert_eq!([acting.world[0], acting.world[2]], [-870.0, 850.0]);
}

//! Who poses at a win: retail's results sequencer reads the acting slot
//! `ctx[+0x13]` (`FUN_8004E568`, `0x8004E5A4`), which the action SM's victory
//! arm leaves on the member who finished the fight, re-picks when that member
//! is down, and forces to seat 2 / seat 1 for the Songi formations
//! (`FUN_801E295C`, `0x801E6688..0x801E6760`).

use super::*;
use legaia_engine_battle::monster_catalog::{FormationDef, FormationSlot};
use legaia_engine_battle_vm::battle_action::{ActionState, BattleEndCause};
use legaia_engine_mode::mode::SceneMode;

/// Three party members (slots 0..=2) against one monster (slot 3), the
/// monster already down and `acting` holding the action at its end.
fn world_won_by(acting: u8) -> World {
    let mut world = World::new();
    world.party.party_count = 3;
    world.battle.player_driven = true;
    world.toggles.live_gameplay_loop = true;
    world.mode = SceneMode::Battle;
    for i in 0..4 {
        let a = &mut world.actors[i];
        a.active = true;
        a.battle.liveness = 1;
        a.battle.hp = 100;
        a.battle.max_hp = 100;
    }
    world.actors.truncate(4);
    world.actors[3].battle.hp = 0;
    world.actors[3].battle.liveness = 0;
    world.battle_ctx.active_actor = acting;
    world.battle_ctx.action_state = ActionState::EndOfAction.as_byte();
    world
}

/// [`pose_seat`], then on through the side-band stream hold at the
/// sequencer's head to the pass that runs phase 0 (the pose pick).
fn pose_picked(world: &mut World) -> usize {
    let seat = pose_seat(world);
    for _ in 0..200 {
        if world.battle.victory.is_some_and(|s| s.phase_zero_ran) {
            return seat;
        }
        world.live_battle_tick();
    }
    panic!("phase 0 never ran");
}

/// The pick waits out the stream hold: the sequencer returns from its head
/// while the request is up (`0x8004E5C0..0x8004E638`), so no pose is chosen
/// and none of the pick's `rand()` words is drawn until it lands.
#[test]
fn the_pose_pick_waits_out_the_stream_hold() {
    let mut world = world_won_by(0);
    world.tables.victory_pose_table = Some([[0x14; 6]; 4]);
    world.battle.active_formation = Some(FormationDef::new(1, vec![FormationSlot::new(0x10)]));
    pose_seat(&mut world);
    let mut held = 0;
    while world
        .battle
        .victory
        .is_some_and(|s| s.side_band_request_up())
    {
        let seq = world.battle.victory.unwrap();
        assert!(
            !seq.phase_zero_ran && seq.pose_id.is_none(),
            "picked {held} ticks in"
        );
        world.live_battle_tick();
        held += 1;
        assert!(held < 200);
    }
    assert!(held >= 20, "the hold ran {held} ticks");
    pose_picked(&mut world);
    assert_eq!(world.battle.victory.and_then(|s| s.pose_id), Some(0x14));
}

fn pose_seat(world: &mut World) -> usize {
    for _ in 0..64 {
        world.live_battle_tick();
        if let Some(seq) = world.battle.victory {
            assert_eq!(seq.cause, BattleEndCause::MonsterWipe);
            return seq.pose_actor;
        }
    }
    panic!("the wiped monster side never raised the victory");
}

#[test]
fn the_member_who_finished_the_fight_poses() {
    let mut world = world_won_by(1);
    assert_eq!(pose_seat(&mut world), 1, "Noa's finishing blow, Noa's pose");
    let mut world = world_won_by(0);
    assert_eq!(pose_seat(&mut world), 0);
}

#[test]
fn a_downed_finisher_hands_the_pose_to_a_standing_member() {
    let mut world = world_won_by(2);
    world.actors[2].battle.hp = 0;
    world.actors[2].battle.liveness = 0;
    let seat = pose_seat(&mut world);
    assert!(
        seat < 2,
        "the re-pick lands on a standing member, got {seat}"
    );
}

#[test]
fn the_songi_formations_force_their_seat() {
    for (songi, seat) in [(0xB3u16, 2usize), (0xB4, 1)] {
        let mut world = world_won_by(0);
        world.battle.active_formation = Some(FormationDef::new(1, vec![FormationSlot::new(songi)]));
        assert_eq!(pose_seat(&mut world), seat, "formation {songi:#04x}");
    }
}

/// A party wipe stores no seat (`FUN_801E295C`'s wipe arm has no
/// `ctx[+0x13]` store), so the sequencer's shared tail frames whoever acted
/// last - here the monster that landed the wiping blow.
#[test]
fn a_party_wipe_frames_the_monster_that_landed_the_blow() {
    let mut world = world_won_by(3);
    world.actors[3].battle.hp = 100;
    world.actors[3].battle.liveness = 1;
    for i in 0..3 {
        world.actors[i].battle.hp = 0;
        world.actors[i].battle.liveness = 0;
    }
    for _ in 0..64 {
        world.live_battle_tick();
        if world.battle.victory.is_some() {
            break;
        }
    }
    let seq = world
        .battle
        .victory
        .expect("the wiped party raised the loss");
    assert_eq!(seq.cause, BattleEndCause::PartyWipe);
    assert_eq!(seq.pose_actor, 3, "the killing monster is framed");
    assert_eq!(seq.pose_id, None, "a wipe picks no win pose");
    assert_eq!(seq.voice_bank, None, "and streams no victory voice");
    assert_eq!(world.retail_acting_slot(), 3);
}

/// The win pose streams its voice over the formation's slot-7 bank: the
/// SCUS voice table's byte for (character, pose), less one.
#[test]
fn the_win_pose_stages_its_voice_bank_in_slot_7() {
    let mut world = world_won_by(0);
    world.tables.victory_pose_table = Some([[0x14; 6]; 4]);
    let mut voice = [[0u8; 8]; 4];
    for (r, row) in voice.iter_mut().enumerate() {
        for (c, b) in row.iter_mut().enumerate() {
            *b = 0xB0 + (r * 8 + c) as u8;
        }
    }
    world.tables.victory_voice_table = Some(voice);
    world.battle.active_formation = Some(FormationDef::new(1, vec![FormationSlot::new(0x10)]));
    pose_picked(&mut world);
    let seq = world.battle.victory.expect("armed");
    assert_eq!(seq.pose_id, Some(0x14));
    let char_id = world.party_roster_slot(0) as u8 + 1;
    let want = u16::from(voice[usize::from(char_id - 1)][3]) - 1;
    assert_eq!(seq.voice_bank, Some(want));
    let banks = world.battle_monster_sound_banks();
    assert_eq!(
        banks.iter().find(|(slot, _)| *slot == 7).map(|b| b.1),
        Some(want),
        "slot 7 answers the voice bank: {banks:?}"
    );
}

/// Songi's formations force win pose `0x17` (`0x8004EB90..0x8004EBAC`).
#[test]
fn a_songi_win_forces_pose_0x17() {
    let mut world = world_won_by(0);
    world.tables.victory_pose_table = Some([[0x14; 6]; 4]);
    world.battle.active_formation = Some(FormationDef::new(1, vec![FormationSlot::new(0xB3)]));
    pose_picked(&mut world);
    assert_eq!(world.battle.victory.and_then(|s| s.pose_id), Some(0x17));
}

/// The retail-compare seed's pose seat (`BattleState::forced_victory_seat`)
/// stands the pose on the capture's acting slot whoever closed the replay's
/// fight; a party wipe ignores it.
#[test]
fn a_seeded_victory_seat_poses_whoever_closed_the_fight() {
    let mut world = world_won_by(2);
    world.battle.forced_victory_seat = Some(0);
    assert_eq!(pose_seat(&mut world), 0, "the capture's seat, not Gala");
    assert_eq!(world.retail_acting_slot(), 0);
}

/// The retail-compare seed's win pose (`BattleState::forced_victory_pose`)
/// stands over the table's pick, as retail's held-button select does, and
/// the pick still draws its two words.
#[test]
fn a_seeded_win_pose_stands_over_the_pick() {
    let build = || {
        let mut w = world_won_by(0);
        w.tables.victory_pose_table = Some([[0x12; 6]; 4]);
        w.battle.active_formation = Some(FormationDef::new(1, vec![FormationSlot::new(0x10)]));
        w
    };
    let mut drawn = build();
    let mut seeded = build();
    seeded.battle.forced_victory_pose = Some(0x14);
    pose_picked(&mut drawn);
    pose_picked(&mut seeded);
    assert_eq!(drawn.battle.victory.and_then(|s| s.pose_id), Some(0x12));
    assert_eq!(seeded.battle.victory.and_then(|s| s.pose_id), Some(0x14));
    assert_eq!(
        drawn.next_rand(),
        seeded.next_rand(),
        "the same draws either way"
    );
}

/// The held-button pose select (`0x8004EAF4..0x8004EB8C`) reads the packed
/// held word `_DAT_8007B850`: Start arms it (`0x0800`) and Up picks pose
/// `0x11`. The engine's pump holds the raw layout, so it is packed before
/// the select reads it; read raw, R1 armed it and Up was never seen.
#[test]
fn start_and_up_held_at_the_win_pick_pose_0x11() {
    use legaia_engine_system::input::PadButton;
    let pose = |held: u16| {
        let mut world = world_won_by(0);
        world.tables.victory_pose_table = Some([[0x05; _]; _]);
        world.input.set_pad(held);
        for _ in 0..64 {
            world.live_battle_tick();
            if let Some(seq) = world.battle.victory
                && seq.pose_id.is_some()
            {
                return seq.pose_id;
            }
        }
        panic!("no pose picked");
    };
    assert_eq!(pose(0), Some(0x05), "the table's pick");
    assert_eq!(
        pose(PadButton::Start.mask() | PadButton::Up.mask()),
        Some(0x11)
    );
    assert_eq!(
        pose(PadButton::R1.mask() | PadButton::Up.mask()),
        Some(0x05),
        "R1 does not arm the select"
    );
}

/// A monster Stoned on its own turn is the acting slot at the monster wipe
/// with its HP standing. Retail's keep test reads HP alone (`lhu a0,0x14c(s3)`
/// / `bne a0,zero,0x801E6728`), so it keeps the monster seat and reads its
/// character id past the three-byte roster `DAT_8007BD10` (`0x801E6770`): the
/// charm softlock's garbage win-pose request. The port re-picks a standing
/// member instead (`victory_pose_fixup`), a deliberate deviation.
#[test]
fn a_monster_stoned_on_its_own_turn_hands_the_pose_to_a_member() {
    let mut world = world_won_by(3);
    world.actors[3].battle.hp = 100;
    world.actors[3].battle.liveness = 1;
    world.actors[3].battle.field_flags = 4;
    let seat = pose_seat(&mut world);
    assert!(seat < 3, "a standing member poses, got seat {seat}");
    assert_eq!(usize::from(world.battle_ctx.active_actor), seat);
}

/// The sequencer's bank install is phase 2's work (`0x8004ED68`): where the
/// voice clip's read and the second read are timed apart it falls on the pass
/// that starts the second, and a one-span hold keeps it on the pick's.
#[test]
fn the_voice_banks_install_is_charged_to_the_pass_that_makes_it() {
    use legaia_engine_battle::victory::{VictoryPhase, VictorySequence};
    use legaia_engine_battle_loop::frame_clock::VICTORY_BANK_PASS_WORK;
    let mut world = world_won_by(0);
    world.toggles.battle_sm_frame_cadence = true;
    pose_picked(&mut world);
    let held = |reward_wait| {
        let mut w = world_won_by(0);
        w.toggles.battle_sm_frame_cadence = true;
        w.battle.victory = Some(VictorySequence {
            phase: VictoryPhase::Loading { frames_left: 1 },
            reward_wait,
            ..world.battle.victory.unwrap()
        });
        for _ in 0..8 {
            if w.battle.pass_step() != 0 {
                break;
            }
            w.tick();
        }
        w.battle.sequencer_work = 0;
        let step = w.battle.pass_step();
        w.tick_battle_end_sequence();
        (
            w.battle.sequencer_work,
            w.battle.victory.unwrap().phase,
            step,
        )
    };
    let (work, phase, step) = held(33);
    assert_eq!(work, VICTORY_BANK_PASS_WORK);
    let VictoryPhase::Loading { frames_left } = phase else {
        panic!("the second read is out, got {phase:?}");
    };
    assert_eq!(frames_left, 33 + u16::from(step), "33 and the pass's step");
}

/// The faces' victory counter `gp+0x9EA`: closed while the sequence loads,
/// `0` on the results frame (`0x8004EF18`), then the frame step a pass
/// (`0x80046A58..0x80046A7C`) through the hold and the exit fade.
#[test]
fn the_win_poses_face_clocks_from_the_results_frame() {
    use legaia_engine_battle::victory::VictoryPhase;
    let mut w = world_won_by(0);
    pose_picked(&mut w);
    for _ in 0..600 {
        let v = w.battle.victory.expect("the sequence runs");
        if !matches!(v.phase, VictoryPhase::Loading { .. }) {
            break;
        }
        assert_eq!(v.face_window(), None, "no window under the load");
        w.live_battle_tick();
    }
    let window = |w: &World| w.battle.victory.and_then(|v| v.face_window());
    assert_eq!(window(&w), Some(0));
    let (mut last, mut steps) = (0, 0);
    while let Some(v) = w.battle.victory {
        let hold = |p| match p {
            VictoryPhase::Results { hold } => hold,
            _ => 0,
        };
        let before = hold(v.phase);
        w.live_battle_tick();
        let Some(now) = window(&w) else { break };
        let after = hold(w.battle.victory.unwrap().phase);
        if after > before {
            assert_eq!(now - last, after - before, "one step a pass");
            steps += 1;
        }
        last = now;
    }
    assert!(steps > 50 && last >= 0x100, "{steps} passes to {last}");
}

/// The second read is timed from poll to poll, a pass's own length into it:
/// started at two vsyncs a pass and polled at three, the results open on the
/// pass `32` vsyncs past the one that started it.
#[test]
fn a_pass_that_lengthens_under_the_reward_read_does_not_wait_one_more() {
    use legaia_engine_battle::victory::{VictoryPhase, victory_wait_from_pass};
    let opened_after = |from: u8, first: u16, step: u8| {
        let mut w = world_won_by(0);
        w.toggles.battle_sm_frame_cadence = true;
        pose_picked(&mut w);
        let mut seq = w.battle.victory.unwrap();
        seq.phase = VictoryPhase::Loading {
            frames_left: victory_wait_from_pass(33, from),
        };
        seq.reward_wait = 0;
        w.battle.victory = Some(seq);
        for t in 1..60u16 {
            let pass = t >= first && (t - first).is_multiple_of(u16::from(step));
            w.battle.anim_pass_vsyncs = if pass { step } else { 0 };
            w.tick_battle_end_sequence();
            let phase = w.battle.victory.unwrap().phase;
            if !matches!(phase, VictoryPhase::Loading { .. }) {
                return t;
            }
        }
        panic!("the results never opened");
    };
    assert_eq!(opened_after(2, 2, 2), 34);
    assert_eq!(opened_after(3, 3, 3), 33);
    assert_eq!(opened_after(2, 2, 3), 32);
}

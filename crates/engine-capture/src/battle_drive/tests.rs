//! Unit tests for the battle drive.

use super::*;

#[test]
fn the_battle_drive_round_trips_through_its_env_form() {
    for d in [
        BattleDrive::Opening {
            swept: true,
            entry: 0xAF,
        },
        BattleDrive::Menu {
            flow: BattleFlowState::ArtsCommandEntry,
            seat: 2,
            spirit: 0,
            pick: 0,
        },
        BattleDrive::Menu {
            flow: BattleFlowState::CommitBegin,
            seat: 1,
            spirit: 0,
            pick: 0,
        },
        BattleDrive::Menu {
            flow: BattleFlowState::SpellEnemyTarget,
            seat: 0,
            spirit: 0,
            pick: 0x5E,
        },
        BattleDrive::Menu {
            flow: BattleFlowState::CategoryMenu,
            seat: 2,
            spirit: 0b11,
            pick: 0,
        },
        BattleDrive::Action {
            seat: 3,
            state: 0x6F,
            category: 2,
            queued: 0x7A,
            spare: false,
            absorbed: 0,
            end: SpanGate::Exit { phase: 3 },
            style: None,
            steer: ActionSteer::default(),
        },
        BattleDrive::Action {
            seat: 0,
            state: 0x52,
            category: 3,
            queued: 0x0F,
            spare: true,
            absorbed: 1,
            end: SpanGate::DoneHold { timer: -1 },
            style: None,
            steer: ActionSteer::default(),
        },
        BattleDrive::Action {
            seat: 0,
            state: 0x5A,
            category: 3,
            queued: 0x0D,
            spare: true,
            absorbed: 0,
            end: SpanGate::Results { hold: 80 },
            style: None,
            steer: ActionSteer::default(),
        },
        BattleDrive::Action {
            seat: 3,
            state: 0x6F,
            category: 2,
            queued: 0xAD,
            spare: false,
            absorbed: 0,
            end: SpanGate::CaptureFade {
                height: 0xFF40,
                accum: 344,
                arm: Some((1, 496)),
                yaw: Some(0x83C),
            },
            style: None,
            steer: ActionSteer::default(),
        },
        BattleDrive::Action {
            seat: 3,
            state: 0x19,
            category: 3,
            queued: 0x08,
            spare: false,
            absorbed: 0,
            end: SpanGate::Age { accum: 552 },
            style: Some(3),
            steer: ActionSteer {
                target: Some(4),
                yaw: Some(0xA98),
                message: Some((0x801C_ED18, 25)),
                plate_cleared: true,
                walk_clock: true,
                arrival: true,
                strike_aim: true,
                idle_bystanders: 0x18,
                tough: true,
                rung: Some(0x200),
                round: Some(2),
                ..ActionSteer::default()
            },
        },
        BattleDrive::Action {
            seat: 0,
            state: 0x20,
            category: 3,
            queued: 0x0F,
            spare: false,
            absorbed: 0,
            end: SpanGate::Age { accum: 176 },
            style: Some(0),
            steer: ActionSteer {
                yaw: Some(0x280),
                arts: true,
                gauge: Some(153),
                clip: Some(0x11),
                aim: Some(1),
                queue: Some([
                    0x0D, 0x0F, 0x0E, 0x19, 0x27, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                ]),
                cursor: Some(5),
                played: Some([6, 6, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
                latched: Some(0x27),
                fading: Some((3, 0xF0)),
                spoils: true,
                loot: Some(0x1D),
                park: true,
                harvest_pacing: true,
                win_pose: Some(0x14),
                approach_idle: Some((3, 208)),
                ..ActionSteer::default()
            },
        },
        BattleDrive::Action {
            seat: 0,
            state: 0x20,
            category: 3,
            queued: 0x0F,
            spare: false,
            absorbed: 0,
            end: SpanGate::Age { accum: 144 },
            style: Some(0),
            steer: ActionSteer {
                fading: Some((3, 0x200)),
                fading_clip: Some((4, 224)),
                ..ActionSteer::default()
            },
        },
    ] {
        assert_eq!(BattleDrive::from_env(&d.to_env()), Some(d));
    }
    assert_eq!(BattleDrive::from_env("menu,40"), None);
}

/// A committed arts queue reads back as the arrows that were entered:
/// swings as they stand, each starter + art pair as its art's last arrow.
/// `battle_melee_hit_spark`'s `0D 0F 0E 19 27` is Right Up Down Up when
/// art `0x27` is Up Down Up; a constant with no known combo (a Super
/// tail) or a stray byte leaves it unrecoverable.
#[test]
fn entered_arrows_undo_the_queue_builder() {
    use legaia_art::Command::{Down, Up};
    let combo = |a: u8| (a == 0x27).then(|| vec![Up, Down, Up]);
    let mut q = [0u8; 16];
    q[..5].copy_from_slice(&[0x0D, 0x0F, 0x0E, 0x19, 0x27]);
    let mut want = [0u8; 16];
    want[..4].copy_from_slice(&[0x0D, 0x0F, 0x0E, 0x0F]);
    assert_eq!(
        entered_arrows(legaia_art::Character::Vahn, &q, &[], combo),
        Some(want)
    );
    q[3] = 0x1A; // a newly-learned starter reads the same
    assert_eq!(
        entered_arrows(legaia_art::Character::Vahn, &q, &[], combo),
        Some(want)
    );
    q[4] = 0x2B;
    assert_eq!(
        entered_arrows(legaia_art::Character::Vahn, &q, &[], combo),
        None,
        "unknown art"
    );
    assert_eq!(
        entered_arrows(legaia_art::Character::Vahn, &[0u8; 16], &[], combo),
        None,
        "empty queue"
    );
    let mut stray = [0u8; 16];
    stray[0] = 0x2B;
    assert_eq!(
        entered_arrows(legaia_art::Character::Vahn, &stray, &[], combo),
        None,
        "bare constant"
    );
}

/// A Hyper Art's collapsed pair reads back as its whole arrow string:
/// `koru_pre_*`'s Gala holds `1A 1D`, Lightning Storm entered as
/// Right Right Up Left; the chained constants behind a collapsed pair
/// (Noa's Hurricane Kick `1A 1D 1E`) stand for no arrows of their own.
#[test]
fn entered_arrows_expand_a_collapsed_hyper_art() {
    use legaia_art::Command::{Down, Left, Right, Up};
    let combo = |a: u8| match a {
        0x1D => Some(vec![Right, Right, Up, Left]),
        0x1E => Some(vec![Left, Up, Down]),
        _ => None,
    };
    let mut q = [0u8; 16];
    q[..2].copy_from_slice(&[0x1A, 0x1D]);
    let mut want = [0u8; 16];
    want[..4].copy_from_slice(&[0x0D, 0x0D, 0x0F, 0x0C]);
    assert_eq!(
        entered_arrows(legaia_art::Character::Vahn, &q, &[0x1D], combo),
        Some(want)
    );
    q[2] = 0x1E;
    assert_eq!(
        entered_arrows(legaia_art::Character::Vahn, &q, &[0x1D, 0x1E], combo),
        Some(want)
    );
    // Uncollapsed, the same pair is the art's last arrow.
    q[2] = 0;
    let mut last = [0u8; 16];
    last[0] = 0x0C;
    assert_eq!(
        entered_arrows(legaia_art::Character::Vahn, &q, &[], combo),
        Some(last)
    );
}

/// A Super Art's tail goes back to the arts it was matched on, and a Miracle
/// Art to its command string. Power Slash (`1A 2E`) is Down Right Up Down Up
/// Down Left; its finisher record carries a command byte of its own, which
/// is no arrow of the entry.
#[test]
fn entered_arrows_put_a_super_or_miracle_entry_back() {
    use legaia_art::Command::{Down, Left, Right, Up};
    let combo = |a: u8| match a {
        0x28 => Some(vec![Down, Right, Up]),
        0x27 => Some(vec![Up, Down, Up]),
        0x26 => Some(vec![Up, Down, Left]),
        0x2E => Some(vec![Down]),
        _ => None,
    };
    let vahn = legaia_art::Character::Vahn;
    let mut q = [0u8; 16];
    q[..10].copy_from_slice(&[0x0E, 0x0D, 0x19, 0x28, 0x0E, 0x19, 0x27, 0x0E, 0x1A, 0x2E]);
    let mut want = [0u8; 16];
    want[..7].copy_from_slice(&[0x0E, 0x0D, 0x0F, 0x0E, 0x0F, 0x0E, 0x0C]);
    assert_eq!(entered_arrows(vahn, &q, &[], combo), Some(want));

    let mut q = [0u8; 16];
    q[..11].copy_from_slice(&[
        0x0C, 0x0D, 0x0E, 0x0F, 0x1A, 0x22, 0x28, 0x23, 0x27, 0x20, 0x2A,
    ]);
    let mut want = [0u8; 16];
    want[..9].copy_from_slice(&[0x0D, 0x0E, 0x0C, 0x0F, 0x0C, 0x0F, 0x0D, 0x0E, 0x0C]);
    assert_eq!(entered_arrows(vahn, &q, &[], combo), Some(want));
}

/// Taking an absorbed Seru back off a list undoes the Done band's
/// prepend exactly - ids, levels and the XP words - and leaves a list
/// without it alone.
#[test]
fn unlearning_undoes_the_absorb_grant() {
    use legaia_engine_battle::magic_xp::learn_spell_prepend;
    let mut rec = legaia_save::CharacterRecord::zeroed();
    learn_spell_prepend(&mut rec, 0x83);
    learn_spell_prepend(&mut rec, 0x85);
    rec.raw[0x8..0xC].copy_from_slice(&7u32.to_le_bytes());
    rec.raw[0xC..0x10].copy_from_slice(&9u32.to_le_bytes());
    let before = rec.raw.clone();
    learn_spell_prepend(&mut rec, 0x81);
    unlearn_spell(&mut rec, 0x81);
    assert_eq!(rec.raw, before);
    unlearn_spell(&mut rec, 0x8A);
    assert_eq!(rec.raw, before);
}

#[test]
fn a_monster_pool_slot_maps_onto_the_engine_seating() {
    assert_eq!(engine_seat(1, 2), 1);
    assert_eq!(engine_seat(3, 1), 1);
    assert_eq!(engine_seat(4, 2), 3);
    assert_eq!(engine_seat(3, 3), 3);
}

/// A parked-approach capture ([`ActionSteer::park`]) holds the acting
/// monster's walk from the Attack arm to the poll and, in the poll, stages
/// idle over the walk - the dead Move clip retail parks on. Without the
/// flag neither happens.
#[test]
fn a_park_steer_holds_the_walk_and_stages_idle_in_the_poll() {
    let run = |park: bool, state: u8| {
        let mut w = legaia_engine_core::world::World::new();
        w.enter_battle(1, 1);
        let monster = usize::from(engine_seat(3, 1));
        w.battle_ctx.active_actor = monster as u8;
        w.battle_ctx.action_state = state;
        w.actors[monster].battle.queued_anim = 1;
        let drive = BattleDrive::Action {
            seat: 3,
            state: 0x19,
            category: 3,
            queued: 0x08,
            spare: false,
            absorbed: 0,
            end: SpanGate::Age { accum: 552 },
            style: None,
            steer: ActionSteer {
                park,
                ..ActionSteer::default()
            },
        };
        drive.steer(&mut w);
        (
            w.battle.approach_hold,
            w.actors[monster].battle.queued_anim,
            monster as u8,
        )
    };
    let (hold, queued, monster) = run(true, 0x19);
    assert_eq!(hold, Some(monster));
    assert_eq!(queued, 0, "the poll shows the dead clip's idle");
    let (hold, queued, monster) = run(true, 0x14);
    assert_eq!(hold, Some(monster), "the Attack arm already holds the walk");
    assert_eq!(queued, 1, "the walk is staged ahead of the poll");
    let (hold, queued, _) = run(false, 0x19);
    assert_eq!(hold, None);
    assert_eq!(queued, 1);
}

/// A capture's style byte is pinned through the seed only when the capture
/// stands past that seed. One that stands ahead of it (the Rage capture,
/// `0x0A`) holds the previous action's byte, so its seed keeps its own roll;
/// a capture in its Attack poll `0x19` holds the roll its seed made.
#[test]
fn a_capture_ahead_of_its_seed_pins_no_style() {
    let pin = |want: u8, state: u8| {
        let mut w = legaia_engine_core::world::World::new();
        w.enter_battle(1, 1);
        w.battle_ctx.active_actor = 0;
        w.battle_ctx.action_state = state;
        let drive = BattleDrive::Action {
            seat: 0,
            state: want,
            category: 3,
            queued: 0x22,
            spare: false,
            absorbed: 0,
            end: SpanGate::Landed,
            style: Some(1),
            steer: ActionSteer::default(),
        };
        drive.steer(&mut w);
        w.battle_ctx.camera_variant_pin
    };
    assert_eq!(
        pin(0x0A, 0x0A),
        None,
        "the gate's byte is the last action's"
    );
    assert_eq!(pin(0x0C, 0x0A), None, "the seed pass has not rolled yet");
    assert_eq!(pin(0x19, 0x0A), Some(1), "the poll holds its seed's roll");
    assert_eq!(pin(0x19, 0x0C), Some(1));
}

/// The yaw counter's drift rescaled to a steady retail step: `koru_pre_*`'s
/// engine counter `874` (rung `0x200`, `362` units drifted at step `2`)
/// reads `994` at retail's step `3`, beside the capture's `997`; the rung
/// itself is not scaled, and equal steps leave the counter alone.
#[test]
fn the_yaw_counter_drift_rescales_to_retails_step() {
    assert_eq!(rescaled_yaw_counter(874, 362, 2, 3), 994);
    assert_eq!(rescaled_yaw_counter(874, 362, 2, 2), 874);
    assert_eq!(rescaled_yaw_counter(0x200, 0, 2, 3), 0x200);
    let d = BattleDrive::from_env("action,0,81,3,26,0,0,4,60,0,y997,r3").unwrap();
    assert_eq!(d.steering().and_then(|s| s.drift_step), Some(3));
    assert_eq!(BattleDrive::from_env(&d.to_env()), Some(d));
}

#[test]
fn an_accumulator_older_than_the_seed_does_not_place_the_band() {
    // The Void Accessories capture: 48 frames of accumulator against 32
    // counter units past the seed's 0x800.
    assert!(accum_predates_seed(384, Some(0x820)));
    // An accumulator inside the counter's run is the band's own clock.
    assert!(!accum_predates_seed(256, Some(0x820)));
    assert!(!accum_predates_seed(384, Some(0x848)));
    // Far stops the counter; a counter under the seed's rung is no rung of it.
    assert!(!accum_predates_seed(384, None));
    assert!(!accum_predates_seed(384, Some(0x200)));
}

/// A capture's round pin rides the drive as `R<round>` and gives the drive a
/// round's ticks more per round it must play through first
/// (`battle_deene_lapis_strike`: Lapis strikes Noa in round `1`).
#[test]
fn a_round_pin_reads_back_and_widens_the_budget() {
    let d = BattleDrive::from_env("action,3,30,3,7,1,0,6,0,3,t1,R1").unwrap();
    assert_eq!(d.steering().and_then(|s| s.round), Some(1));
    assert_eq!(BattleDrive::from_env(&d.to_env()), Some(d));
    let unpinned = BattleDrive::from_env("action,3,30,3,7,1,0,6,0,3,t1").unwrap();
    assert_eq!(d.budget(), unpinned.budget() + ROUND_DRIVE_EXTRA_TICKS);
    // A first-round capture's pin rides as `R0`, on no wider budget.
    let first = BattleDrive::from_env("action,3,30,3,7,1,0,6,0,3,t1,R0").unwrap();
    assert_eq!(first.steering().and_then(|s| s.round), Some(0));
    assert_eq!(BattleDrive::from_env(&first.to_env()), Some(first));
    assert_eq!(first.budget(), unpinned.budget());
}

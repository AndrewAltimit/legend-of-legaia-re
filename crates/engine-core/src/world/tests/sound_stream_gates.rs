//! Field-VM op `0x36`'s two stream gates (`0x801E030C..0x801E0444`).
//!
//! The op's bit-15-set sub-switch and its bit-15-clear XA arm both consult
//! the side-band bank request/acknowledge pair `_DAT_8007BABC` /
//! `_DAT_8007BAA0`, and the dev/dual-mode word `_DAT_8007B868` moves that
//! gate in opposite directions on the two halves. Every case here is a
//! whole-VM run: the bytecode carries a real `36` instruction and the
//! assertion is on the resulting PC, so a halt is retail's "re-run this
//! instruction next frame".

use super::*;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_system::scus_leaf_kernels::SoundStreamRequest;

/// One `36` instruction followed by a `00` HALT, run once from a fresh
/// world seeded with `pair` / `dual_mode`. Returns the PC afterwards; `0`
/// means the op halted at its own address.
fn run_op36(sel: u16, arg: u16, pair: SoundStreamRequest, dual_mode: i32) -> (World, usize) {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.audio.sound_stream = pair;
    world.audio.dual_mode_gate = dual_mode;
    let s = sel.to_le_bytes();
    let a = arg.to_le_bytes();
    world.load_field_script(vec![0x36, s[0], s[1], a[0], a[1], 0x00]);
    let _ = world.tick();
    let pc = world.field_pc;
    (world, pc)
}

/// Sub-`2` is the barrier: `beq a0,v0` at `0x801E03A8` advances past the
/// 5-byte op, and the fallthrough `j 0x801DEE50` / `move fp,s4` restores
/// the op's own PC.
#[test]
fn sub2_barrier_halts_until_the_pair_settles() {
    let unsettled = SoundStreamRequest {
        requested: 12,
        acked: 7,
    };
    let (_, pc) = run_op36(0x8002, 0, unsettled, 0);
    assert_eq!(pc, 0, "an unsettled pair re-runs the barrier at its own PC");

    let settled = SoundStreamRequest {
        requested: 12,
        acked: 12,
    };
    let (_, pc) = run_op36(0x8002, 0, settled, 0);
    assert_eq!(pc, 5, "a settled pair advances past the 5-byte op");
}

/// Sub-`1` is not the unconditional store the earlier reading had: the
/// arm at `0x801E0360` takes the store only when the pair is settled **or**
/// the acknowledge cell is the `-1` idle sentinel, and halts otherwise.
#[test]
fn sub1_request_is_guarded_and_the_idle_sentinel_is_the_escape() {
    let settled = SoundStreamRequest {
        requested: 12,
        acked: 12,
    };
    let (world, pc) = run_op36(0x8001, 0x0022, settled, 0);
    assert_eq!(pc, 5);
    assert_eq!(world.audio.sound_stream.requested, 0x22);
    assert!(
        !world.audio.sound_stream.is_settled() && world.audio.side_band_load.in_flight(),
        "the acknowledge is the poller's, a read later"
    );

    // Idle acknowledge: the store is taken even though the pair is not
    // settled (`bne a0,-1` at `0x801E037C` is the escape).
    let idle = SoundStreamRequest {
        requested: 12,
        acked: SoundStreamRequest::IDLE,
    };
    let (world, pc) = run_op36(0x8001, 0x0033, idle, 0);
    assert_eq!(pc, 5);
    assert_eq!(world.audio.sound_stream.requested, 0x33);

    // Neither settled nor idle: retail parks on the instruction.
    let busy = SoundStreamRequest {
        requested: 12,
        acked: 7,
    };
    let (world, pc) = run_op36(0x8001, 0x0044, busy, 0);
    assert_eq!(pc, 0);
    assert_eq!(
        world.audio.sound_stream.requested, 12,
        "a refused request leaves the cell alone"
    );
}

/// Subs `3` and `4` carry no gate at all - the earlier reading put sub `3`
/// under the barrier and left sub `1` out.
#[test]
fn subs_3_and_4_are_ungated() {
    let busy = SoundStreamRequest {
        requested: 12,
        acked: 7,
    };
    let (_, pc) = run_op36(0x8003, 0, busy, 0);
    assert_eq!(pc, 5, "sub 3 advances with the pair unsettled");

    let (mut world, pc) = run_op36(0x8004, 0x0030, busy, 0);
    assert_eq!(pc, 5, "sub 4 advances with the pair unsettled");
    assert_eq!(world.audio.sfx_cue_delays.delay(0), Some(0x30));
    assert_eq!(
        world.take_sfx_ring_ops(),
        vec![
            legaia_engine_system::sound_state::SfxRingOp::SetLastDelay(0x30),
            // The pair is apart: the frame's drain walks no slot.
            legaia_engine_system::sound_state::SfxRingOp::HoldDrain,
        ]
    );
}

/// Sub-`0`, the SFX enqueue, is gated: `bne a0,v0,0x801DEE4C` at
/// `0x801E0340` restores the PC before `FUN_80035B50` is reached.
#[test]
fn sub0_enqueue_waits_for_the_pair() {
    let busy = SoundStreamRequest {
        requested: 12,
        acked: 7,
    };
    let (world, pc) = run_op36(0x8000, 0x0011, busy, 0);
    assert_eq!(pc, 0);
    assert_eq!(world.audio.sfx_cue_cursor, 0, "the enqueue never ran");

    let settled = SoundStreamRequest::IDLE_PAIR;
    let (mut world, pc) = run_op36(0x8000, 0x0011, settled, 0);
    assert_eq!(pc, 5);
    assert_eq!(world.audio.sfx_cue_cursor, 1);
    // `a0 = (s16)word1` into `FUN_80035B50`: the id crosses to the host ring.
    assert_eq!(
        world.take_sfx_ring_ops(),
        vec![legaia_engine_system::sound_state::SfxRingOp::Push(0x11)]
    );
}

/// The bit-15-**clear** arm carries the same barrier, which is the half
/// the earlier reading missed entirely.
#[test]
fn the_xa_arm_waits_for_the_pair_too() {
    let busy = SoundStreamRequest {
        requested: 12,
        acked: 7,
    };
    let (_, pc) = run_op36(0x0001, 0x0010, busy, 0);
    assert_eq!(pc, 0, "an XA clip start parks while a bank load is pending");

    let (_, pc) = run_op36(0x0001, 0x0010, SoundStreamRequest::IDLE_PAIR, 0);
    assert_eq!(pc, 5);
}

/// The XA arm plays: `FUN_8003D53C(arg >> 3, arg & 7, sel)` lands on the
/// field XA queue both hosts drain. `sel == 0` is the seek-ahead
/// `FUN_80019794`, which reads nothing and so queues nothing (and holds the
/// op while it steps - `the_seek_ahead_holds_the_script_four_passes`), and
/// a parked arm queues nothing either.
#[test]
fn the_xa_arm_queues_the_clip_it_starts() {
    let (mut w, pc) = run_op36(0x0135, (0x10 << 3) | 7, SoundStreamRequest::IDLE_PAIR, 0);
    assert_eq!(pc, 5);
    assert_eq!(
        w.drain_field_xa_cues(),
        vec![legaia_engine_system::sound_state::XaVoiceClip {
            clip: 0x10,
            channel: 7,
            duration_sectors: 0x135,
        }]
    );
    assert!(w.field_xa_busy(), "the drive is busy for the read span");

    let (mut w, pc) = run_op36(0x0000, 0x10 << 3, SoundStreamRequest::IDLE_PAIR, 0);
    assert_eq!(pc, 0, "the seek-ahead holds while its starter steps");
    assert!(
        w.drain_field_xa_cues().is_empty(),
        "the seek-ahead plays nothing"
    );

    let busy = SoundStreamRequest {
        requested: 12,
        acked: 7,
    };
    let (mut w, pc) = run_op36(0x0135, 0x10 << 3, busy, 0);
    assert_eq!(pc, 0);
    assert!(
        w.drain_field_xa_cues().is_empty(),
        "a parked arm starts nothing"
    );
}

/// The seek-ahead `FUN_80019794` answers `1` on its four stepping passes
/// (stages `0..=3`) and `0` from stage `4`, so op `0x36` with `sel == 0`
/// holds its script four frames and runs on with the fifth; a second seek
/// with no clip start between runs straight through, and a clip start
/// (`0x8003D5C0`) or a field entry restarts the starter. A console's CD
/// timing settles the seek on arrival; PCSX-Redux's holds stage `3` for the
/// seek (`World::field_xa_seek_ahead`).
#[test]
fn the_seek_ahead_holds_the_script_four_passes() {
    let mut w = World::new();
    w.toggles.field_cd_timing = legaia_engine_battle_loop::frame_clock::CdTiming::Console;
    w.mode = SceneMode::Field;
    w.audio.sound_stream = SoundStreamRequest::IDLE_PAIR;
    let seek = [0x36, 0x00, 0x00, 0x80, 0x00];
    let mut script = seek.to_vec();
    script.extend_from_slice(&seek);
    script.extend_from_slice(&[0x36, 0x35, 0x01, 0x87, 0x00]);
    script.extend_from_slice(&seek);
    script.push(0x00);
    w.load_field_script(script);
    let mut pcs = Vec::new();
    for _ in 0..13 {
        let _ = w.step_field();
        pcs.push(w.field_pc);
    }
    assert_eq!(pcs, [0, 0, 0, 0, 5, 10, 15, 15, 15, 15, 15, 20, 20]);
    w.reset_field_xa_seek();
    assert!(
        w.field_xa_seek_ahead(7),
        "a field entry restarts the starter"
    );
}

/// `_DAT_8007B868` moves in opposite directions on the two halves: it
/// *skips* the whole bit-15-set arm and *bypasses* the bit-15-clear
/// barrier. Retail boots it `0`, so neither fires in play - the engine
/// keeps `World::audio.dual_mode_gate` at `0` for that reason.
#[test]
fn the_dual_mode_gate_skips_one_arm_and_opens_the_other() {
    let busy = SoundStreamRequest {
        requested: 12,
        acked: 7,
    };
    // Bit-15 set: the sub-switch never runs, so a barrier that would halt
    // advances instead - and so does an enqueue, without enqueuing.
    let (world, pc) = run_op36(0x8002, 0, busy, 1);
    assert_eq!(pc, 5);
    let (world0, pc0) = run_op36(0x8000, 0x0011, busy, 1);
    assert_eq!(pc0, 5);
    assert_eq!(
        world0.audio.sfx_cue_cursor, 0,
        "the skipped arm enqueues nothing"
    );
    assert_eq!(world.audio.sound_stream, busy, "and writes no cell");

    // Bit-15 clear: the same word lets the XA arm through.
    let (_, pc) = run_op36(0x0001, 0x0010, busy, 1);
    assert_eq!(pc, 5);
}

/// The engine boots the pair settled. Retail's own field init writes
/// `(8, -1)` and lets `FUN_800243F0` latch it; the port has no in-flight
/// window, so a script's first op-`0x36` must not park.
#[test]
fn a_fresh_world_boots_with_the_pair_settled() {
    let world = World::new();
    assert!(world.audio.sound_stream.is_settled());
    assert_eq!(world.audio.dual_mode_gate, 0);
    assert_eq!(
        SoundStreamRequest::FIELD_INIT,
        SoundStreamRequest {
            requested: 8,
            acked: -1
        }
    );
}

/// BGM sub-op 5's timed release, on expiry, detaches the field BGM - the
/// expiry arm of `FUN_800267FC` is `FUN_800266E0`'s body on the BGM slot
/// `0x8007052C`, sub-op 2's primitive - so the port surfaces it as that pause
/// on the field-event stream both hosts' BGM routing drains. Before, the
/// expiry only set a flag no host read, and the voice played on.
#[test]
fn the_timed_release_expiry_reaches_the_hosts_as_a_bgm_pause() {
    let mut w = World::default();
    w.arm_sound_release(2);
    let mut pauses = 0;
    for _ in 0..40 {
        w.tick();
        pauses += w
            .drain_field_events()
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    legaia_engine_field::field_events::FieldEvent::Bgm { sub_op: 2, .. }
                )
            })
            .count();
    }
    assert_eq!(pauses, 1, "one pause, on the expiry frame");
}

/// The release's elapsed count is vsyncs, whatever the frame step: retail's
/// frame-begin driver services it once a game frame and credits that frame's
/// step (`FUN_800267FC`, `0x8002687C`), so `opstati`'s `5 (90)` counts `2` a
/// frame. Outside the field's master driver the game frame is the vsync, so
/// the count is one a tick; crediting the step on every tick expired a field
/// release at half its deadline and an overworld one at a third.
#[test]
fn the_timed_release_expires_on_its_deadline_in_vsyncs_at_any_frame_step() {
    for step in [1u8, 2, 3] {
        let mut w = World::default();
        w.clock.frame_step = step;
        w.clock.frame_step_floor = step;
        w.arm_sound_release(90);
        let mut fired_at = None;
        for vsync in 1..=200u32 {
            w.tick();
            let paused = w.drain_field_events().iter().any(|e| {
                matches!(
                    e,
                    legaia_engine_field::field_events::FieldEvent::Bgm { sub_op: 2, .. }
                )
            });
            if paused && fired_at.is_none() {
                fired_at = Some(vsync);
            }
        }
        assert_eq!(fired_at, Some(92), "step {step}");
    }
}

/// A request outside the field init is not acknowledged by its own store:
/// the swap poller's second slot walks three game frames to its 56-vsync
/// read and three past it (PCSX-Redux: 66 vsyncs from a script's store at
/// frames of 2, 70 where `nivora`'s opening frames run 4, 3 and 3). Until
/// then the pair is apart,
/// the sub-`2` barrier behind the request holds, and every frame's ring ops
/// end on the drainer's stream gate.
#[test]
fn a_request_is_acknowledged_a_read_later_and_the_drain_holds_meanwhile() {
    use legaia_engine_system::sound_state::SfxRingOp;
    let mut w = World::new();
    w.mode = SceneMode::Field;
    w.clock.frame_step = 2;
    // `36 01 80` request 2018, then `36 02 80` barrier, then HALT.
    w.load_field_script(vec![
        0x36, 0x01, 0x80, 0xE2, 0x07, 0x36, 0x02, 0x80, 0x00, 0x00, 0x00,
    ]);
    let mut landed = None;
    for v in 0..200u32 {
        let _ = w.tick();
        let held = w.take_sfx_ring_ops().contains(&SfxRingOp::HoldDrain);
        assert_eq!(held, !w.audio.sound_stream.is_settled(), "vsync {v}");
        if w.audio.sound_stream.is_settled() && w.audio.sound_stream.acked == 2018 {
            landed = Some(v);
            break;
        }
        assert_eq!(w.field_pc, 5, "vsync {v}: the barrier holds its PC");
    }
    let landed = landed.expect("the load lands");
    assert!((62..=70).contains(&landed), "landed after {landed} vsyncs");
    assert_eq!(w.side_band_bank().map(|b| b.request), Some(2018));
}

/// Inside the field init the poller is looped to completion with no vsync
/// wait (`0x801D72D4..0x801D7320`), under the slot-6 latch a request loads
/// nothing, and the park word copies itself onto the acknowledge: all three
/// are level on the store.
#[test]
fn the_init_window_the_latch_and_the_park_word_acknowledge_at_once() {
    let mut w = World::new();
    w.mode = SceneMode::Field;
    w.audio.bgm_field_init_open = true;
    assert!(w.request_side_band(2018));
    assert!(w.audio.sound_stream.is_settled());

    w.audio.bgm_field_init_open = false;
    assert!(w.request_side_band(crate::world::SIDE_BAND_PARK));
    assert!(w.audio.sound_stream.is_settled());

    // A slot-6 load raises the latch as it lands, not as it is asked for.
    assert!(w.request_side_band(3002));
    assert!(!w.audio.sound_stream.is_settled());
    assert!(w.audio.sfx_forced_bank.is_none());
    // Its two reads and the stages around them.
    for _ in 0..100 {
        w.tick_side_band_load(1);
    }
    assert!(w.audio.sound_stream.is_settled());
    assert_eq!(w.audio.sfx_forced_bank.map(|b| b.slot), Some(6));
    assert!(w.request_side_band(2020));
    assert!(w.audio.sound_stream.is_settled(), "under the latch");
}

/// The second slot's walk stands while the BGM slot is in flight and opens
/// a frame after it settles.
#[test]
fn the_side_band_walk_waits_behind_a_bgm_swap() {
    let mut w = World::new();
    w.mode = SceneMode::Field;
    w.clock.frame_step = 2;
    w.audio.bgm_swap.start(10);
    assert!(w.request_side_band(2018));
    let mut bgm_done = None;
    let mut landed = None;
    for v in 0..300u32 {
        w.step_bgm_swap_vsync();
        w.tick_side_band_load(1);
        if bgm_done.is_none() && !w.audio.bgm_swap.in_flight() {
            bgm_done = Some(v);
        }
        if w.audio.sound_stream.is_settled() {
            landed = Some(v);
            break;
        }
    }
    let (b, l) = (bgm_done.unwrap(), landed.unwrap());
    // No frame clock is live here, so every tick is a pass: three to the
    // kick from the one behind the BGM's re-attach, the read and three past
    // it, the first of them on the read's last vsync (`docs/subsystems/audio.md`:
    // attached at +68, kicked at +74, acknowledged at +134 at step 2).
    assert_eq!(l - b, 3 + 56 + 2, "the walk opens behind the BGM's");
}

/// In the field the release is serviced on a game frame's begin only, with
/// that frame's step (`FUN_800267FC` at `0x800169FC`, its expiry test at
/// `0x8002681C`): a deadline of `60` at frames of 4 fires on the 17th frame
/// begin after the arm, 68 vsyncs on (`kor5` `P2[5]`'s closing fade opens on
/// vsync 2307 and its source stops on 2375). Counted one a vsync it fired 62
/// on, six vsyncs ahead of retail's stop.
#[test]
fn a_field_release_fires_on_a_game_frame_begin_with_the_frames_step() {
    for (step, want) in [(2u8, 64u32), (4, 68)] {
        let mut w = World {
            mode: SceneMode::Field,
            ..Default::default()
        };
        w.clock.frame_step = step;
        w.clock.frame_step_floor = step;
        // Stand the world on a frame begin, then arm inside that frame.
        let mut begin = None;
        for vsync in 1..=40u32 {
            w.tick();
            if w.clock.game_tick_fired {
                begin = Some(vsync);
                break;
            }
        }
        let begin = begin.expect("a game frame begins");
        w.arm_sound_release(60);
        let mut fired_at = None;
        for vsync in begin + 1..=begin + 200 {
            w.tick();
            let paused = w.drain_field_events().iter().any(|e| {
                matches!(
                    e,
                    legaia_engine_field::field_events::FieldEvent::Bgm { sub_op: 2, .. }
                )
            });
            if paused && fired_at.is_none() {
                fired_at = Some(vsync - begin);
                assert!(
                    w.clock.game_tick_fired,
                    "step {step}: fired off a frame begin"
                );
            }
        }
        assert_eq!(fired_at, Some(want), "step {step}");
    }
}

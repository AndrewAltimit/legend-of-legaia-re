//! The battle action SM `FUN_801E295C`'s setup states against
//! `setup_state_yaw_step` and `action_yaw_pass_increment`: the prologue's step
//! of the yaw counter `ctx[+0x6DA]` and its orbit of the camera yaw
//! `0x8007B792` in states `0x00` / `0x0B`, both skipped under the Battle Camera
//! option's Far, and the wait arm `0x0A`'s turn - the orbit on a round's first
//! turn, the counter's drift behind an earlier one, nothing once its poll
//! reads zero and the state moves to the seed `0x0C`.
//!
//! The prologue is run from the routine's entry to its first call
//! (`0x801E2A70`); the wait arm runs the whole pass, its poll
//! `func_0x8003F2B8` and the per-pass leaf `FUN_801E805C` hooked.

use crate::common::{Rng, disc, scus_cpu};
use legaia_engine_battle_vm::battle_cam_script::{
    CAMERA_OPTION_FAR, WAIT_ARM_STATE, action_yaw_pass_increment, setup_state_yaw_step,
};
use psx_retail_exec::{RA, RETURN_SENTINEL, Stop, V0};
use std::cell::Cell;
use std::rc::Rc;

const ACTION_SM: u32 = 0x801E_295C;
/// The prologue's end: `jal 0x801E805C`.
const PROLOGUE_END: u32 = 0x801E_2A70;
const PASS_LEAF: u32 = 0x801E_805C;
const WAIT_POLL: u32 = 0x8003_F2B8;
const OVERLAY_BASE: u32 = 0x801C_E818;
const CTX_PTR: u32 = 0x8007_BD24;
const CTX: u32 = 0x8012_0000;
const ACTORS: u32 = 0x801C_9370;
const ACTOR: u32 = 0x8013_0000;
const CAMERA_OPTION: u32 = 0x8008_46C0;
const CAMERA_YAW: u32 = 0x8007_B792;
const TURNS_BEGUN: u32 = 0x801F_69D0;
const FRAME_STEP: u32 = 0x1F80_0393;

#[test]
fn the_setup_states_turn_the_yaw_as_retail_does() {
    differential!(prot(898, ACTION_SM));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let image = disc.read_entry(898).expect("PROT 0898");
    cpu.mem.load(OVERLAY_BASE, &image);
    cpu.mem.wr32(CTX_PTR, CTX);
    for seat in 0..8 {
        cpu.mem.wr32(ACTORS + seat * 4, ACTOR);
    }
    let whole_pass = Rc::new(Cell::new(false));
    let poll = Rc::new(Cell::new(0u32));
    {
        let whole_pass = whole_pass.clone();
        cpu.hook(PROLOGUE_END, move |r, _| {
            if whole_pass.get() {
                // Run the call the hook stands on (`FUN_801E805C`, hooked to
                // nothing below) and go on into the state switch.
                r.r[RA] = PROLOGUE_END + 8;
            } else {
                r.r[RA] = RETURN_SENTINEL;
            }
        });
    }
    cpu.hook(PASS_LEAF, |_, _| {});
    {
        let poll = poll.clone();
        cpu.hook(WAIT_POLL, move |r, _| r.r[V0] = poll.get());
    }
    let mut rng = Rng(0x5345_5455);
    // orbit, Far's skip, the wait's orbit, the wait's drift, the wait's exit
    let mut reached = [0u32; 5];
    for round in 0..4000 {
        let state = [0x00u8, 0x0B, WAIT_ARM_STATE][rng.below(3) as usize];
        let option = rng.below(3) as u8;
        let step = rng.below(5) as u8;
        let yaw = rng.below(0x1000) as u16;
        let counter = rng.next() as u16;
        let turns = rng.below(2);
        poll.set(rng.below(2));
        whole_pass.set(state == WAIT_ARM_STATE);

        cpu.mem.wr8(CTX + 7, state);
        cpu.mem.wr8(CTX + 0x13, 0);
        cpu.mem.wr8(ACTOR + 0x1DD, 1);
        cpu.mem.wr16(CTX + 0x6D6, 0);
        cpu.mem.wr16(CTX + 0x6DA, counter);
        cpu.mem.wr32(CAMERA_OPTION, u32::from(option));
        cpu.mem.wr16(CAMERA_YAW, yaw);
        cpu.mem.wr32(TURNS_BEGUN, turns);
        cpu.mem.wr8(FRAME_STEP, step);
        assert_eq!(cpu.call(ACTION_SM, &[]), Stop::Returned, "round {round}");

        let far = option == CAMERA_OPTION_FAR;
        let want_counter = if far {
            counter
        } else {
            counter.wrapping_add(action_yaw_pass_increment(step))
        };
        let waited = state == WAIT_ARM_STATE && poll.get() != 0;
        let turn = if state == WAIT_ARM_STATE && !waited {
            0
        } else {
            setup_state_yaw_step(state, far, turns != 0, step)
        };
        let want_yaw = (i32::from(yaw) + i32::from(turn)).rem_euclid(0x1000) as u16;
        let tag = format!(
            "round {round}: state {state:#x} option {option} step {step} turns {turns} poll {}",
            poll.get()
        );
        assert_eq!(cpu.mem.rd16(CTX + 0x6DA), want_counter, "{tag}: counter");
        assert_eq!(cpu.mem.rd16(CAMERA_YAW), want_yaw, "{tag}: yaw");
        if state == WAIT_ARM_STATE {
            let next = if waited { WAIT_ARM_STATE } else { 0x0C };
            assert_eq!(cpu.mem.rd8(CTX + 7), next, "{tag}: state");
        }
        let arm = match (state, far, waited, turns != 0) {
            (WAIT_ARM_STATE, _, false, _) => 4,
            (WAIT_ARM_STATE, _, true, true) => 3,
            (WAIT_ARM_STATE, _, true, false) => 2,
            (_, true, ..) => 1,
            _ => 0,
        };
        reached[arm] += 1;
    }
    assert!(reached.iter().all(|&n| n > 0), "arms reached {reached:?}");
}

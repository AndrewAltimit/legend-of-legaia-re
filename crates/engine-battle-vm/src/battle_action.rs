//! Battle action state machine, ported from `FUN_801E295C` (battle
//! overlay `0898`). Drives the per-actor execution of a chosen battle action -
//! the layer between "the player picked Attack" and "the actor's body has
//! finished swinging the sword and HP has been deducted."
//!
//! PORT: FUN_801E295C, FUN_8004E2F0, FUN_801D8DE8
//! REF: FUN_8003F2B8 (the `CdSync(1)` wrapper the cast arms poll: mode `0`
//! spins on `VSync` until the drive reports complete, mode `1` answers busy.
//! The port has no drive to poll; `battle_cd_drive::CdDrive::ready` stands
//! where the answer is read)
//! REF: FUN_801D5854 (the battle camera's framing builder; its arms carry their
//! own tags in `battle_cam_script` and `battle_chrome`)
//! PORT: FUN_801DABA4, FUN_801DBF9C, FUN_801DC0A0, FUN_801E7320, FUN_801EED1C, FUN_801EFE44 (PROT 0898)
//!
//! See [`docs/subsystems/battle-action.md`](../../../docs/subsystems/battle-action.md)
//! for the byte-level reference. This is **not** a bytecode VM. It's a
//! per-frame edge-triggered state machine: each `case ctx.action_state` body
//! waits on a per-actor condition (animation matched, timer expired, distance
//! check passed) and writes the next `action_state` value when ready. Actions
//! that need multiple frames (most) do nothing on the frames where their
//! condition isn't met yet.
//!
//! ## Three nested keys
//!
//! 1. **Action category** - `actor.action_category` (was `actor[+0x1DE]`):
//!    0=Tactical Arts, 1=Item, 2=Magic, 3=Attack, 4=Spirit, 5=Run/Defend.
//! 2. **Execution phase** - `ctx.action_state` (was `ctx[7]`).
//! 3. **Per-actor sub-state** - `actor.flag_bits` and the per-action parameter
//!    byte stream `actor.params[..]`.
//!
//! ## Port boundary
//!
//! No bytes from `SCUS_942.54` or any overlay live here. The Ghidra
//! decompilation at `ghidra/scripts/funcs/overlay_battle_action_801e295c.txt`
//! is the *spec*, not source. The [`BattleActionHost`] trait abstracts every
//! call the original made into the engine layer. Tests use synthetic ctx /
//! actor state.
#![allow(clippy::too_many_arguments)]

mod types;
pub use types::*;

mod host;
pub use host::*;

mod dispatch;
pub use dispatch::*;

mod attack;
use attack::*;

mod make_way;
pub use make_way::*;

mod action_tags;
pub use action_tags::*;

pub mod motion;

mod magic;
use magic::*;
pub use magic::{
    CAPTURE_CAMERA_VARIANT, CAPTURE_SETTLE_DOWN_CLIP, CAPTURE_SETTLE_PASS_LIMIT, CaptureSettleSeat,
    capture_finalize_settled,
};

mod summon;
use summon::*;
pub use summon::{
    SIDEBAND_FIRST_SLOT_SEEK_VSYNCS, SIDEBAND_SLOT_READ_VSYNCS, SIDEBAND_SLOT_SECTORS,
    SPELL_TRIGGER_SUMMON_MIN_ID, SUMMON_CAST_EFFECT_ID, SUMMON_FADE_ID, SUMMON_FLASH_CUE,
    SUMMON_FLASH_IN, SUMMON_FLASH_OUT, SUMMON_INVOKE_DRIVE_VSYNCS,
    SUMMON_INVOKE_SHORT_READ_SECTORS, SUMMON_INVOKE_SHORT_READ_VSYNCS, SummonFadeTemplate,
    sideband_slot_count, sideband_slot_lba, sideband_slot_read_milli, sideband_token_vsyncs,
    sideband_token_vsyncs_on, sideband_turn_seed_vsyncs, sideband_turn_slot_landed,
    summon_fade_template, summon_invoke_drive_vsyncs,
};

mod spirit;
use spirit::*;
pub use spirit::{
    POINT_CARD_ID, SPIRIT_AP_BAR_ELEMENT, SPIRIT_AP_PLATE_ELEMENT, SPIRIT_AP_RETAIL,
    SPIRIT_BAR_WIDTH_BIAS, SPIRIT_CAMERA_DEPTH, SPIRIT_TURN_GAIN, expand_cue_group_on,
    extended_gauge, spirit_turn_gains,
};

mod done;
pub use crate::battle_slot::retail_pool_slot;
use done::*;
pub use done::{hp_bar_drain_pending, restore_action_anim_rates, tick_cast_census, tick_hp_bars};

mod run;
use run::*;
pub use run::{
    ESCAPE_EYE_Z_PULL_PER_VSYNC, RUN_MESSAGE_ELEMENT, capture_takedown, escape_exit_eye_z_pull,
    run_band_eye_z_pull,
};

mod enemy_budget;
pub use enemy_budget::*;

mod validator;
pub use validator::*;

mod overlay_rng;
pub use overlay_rng::*;

mod pool_ops;
pub use pool_ops::*;

mod camera_ghost;
pub use camera_ghost::{GHOST_BITS, GhostInputs, GhostSlot, camera_ghost_pass};

mod queue_applier;
pub use queue_applier::*;

mod apply_mode;
pub use apply_mode::*;

mod flash_ramp;
pub use flash_ramp::*;

mod hit_event;
pub use hit_event::*;

mod target_cursor;
pub use target_cursor::*;

mod effect_selector;
pub use effect_selector::*;

mod ai_companion;
pub use ai_companion::*;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod queue_live_tests;

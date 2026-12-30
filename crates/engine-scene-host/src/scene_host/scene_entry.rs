//! `SceneHost` field/world-map scene entry, shop population, archive/move-power seeding, and per-frame tick.
//!
//! Each child is one `impl SceneHost` block: `field_scene` and `world_map_scene` enter a
//! scene, `battle_inputs` seeds what a battle needs, `entry_seat` places the player,
//! `walk_on_triggers` dispatches tile triggers, `tick` is the per-frame step and
//! `fmv_handoff` the post-movie control transfer.

use super::*;

use legaia_engine_system::movie::cutscene::FmvHandoff;

mod battle_inputs;
mod door_replay;
mod entry_beats;
mod entry_seat;
mod field_scene;
mod fmv_handoff;
mod tick;
pub(crate) use tick::{BattleReturnBgm, DoorBgmClose, DoorBgmCloseStep, DoorSeekPoll};
mod walk_on_triggers;
mod world_map_scene;

pub use door_replay::DoorTaken;
pub use entry_beats::{
    BeatTrigger, HeldReason, PICKER_BEATS_THAT_LEAVE, PICKER_ENTRY_BEATS, PICKER_ENTRY_BEATS_HELD,
    PickerEntryBeat, PickerEntryBeatHeld, picker_entry_beat,
};
pub(crate) use entry_seat::PickerOverrideSeat;
pub use entry_seat::{PICKER_SEAT_OVERRIDES, PickerSeat, PickerSeatRule, picker_seat_override};
pub use field_scene::{
    field_cost_table, field_scene_build, main_entry_decode_steps, streamed_pack_read_vsyncs,
    streamed_pack_walk_cycles,
};
pub use fmv_handoff::*;

/// Extraction index of `bse.dat`, the battle runtime SFX descriptor bank (raw
/// TOC `0x37A`, `docs/formats/bse-dat.md`).
const BSE_BANK_PROT_ENTRY: u32 = 888;

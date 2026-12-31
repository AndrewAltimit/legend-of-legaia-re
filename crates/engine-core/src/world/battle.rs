//! Battle command flow, submenu ticks, monster AI, initiative, capture
//! resolution, and battle teardown.

use super::*;

use legaia_engine_battle::battle_events::{BattleEvent, BattleHitFx};
use legaia_engine_battle_vm::battle_action::{BattleEndCause, StepOutcome};
use legaia_engine_vm as vm;

mod actor_draw;
mod arts_voice;
mod auto_combo;
mod auto_command;
mod camera_ghost;
mod capture;
mod cast_band;
mod cast_pace;
mod casting;
pub(in crate::world) use casting::seru_module_heal;
#[cfg(feature = "test-drivers")]
pub use casting::summon_roll_override;
pub(in crate::world) mod clip_ladder;
mod command_flow;
mod commit_log_launch;
mod counterattack;
mod effect_route;
mod effect_teardown;
mod fatal_decision;
mod formation_span;
mod frame_clock;
mod homing;
mod initiative;
pub use initiative::ParkedTurn;
mod intro_names;
#[cfg(test)]
pub(in crate::world) use intro_names::INTRO_LEAD_PASSES;
mod locomotion;
pub(in crate::world) use locomotion::stream_pose;
mod loop_driver;
#[cfg(feature = "test-drivers")]
pub use loop_driver::MeleeApply;
mod member_step;
mod message_banner;
mod monster_ai;
mod monster_names;
mod present;
pub(in crate::world) use present::carry_pose_back;
mod record_status;
mod selectable;
mod seru_absorb;
mod sideband;
mod stage;
mod stats;
mod steal_attack;
mod summon_seat;
mod teardown;
mod tutorial;
mod validator_host;
mod victory;
mod voice_seek;
pub mod weapon_trail;

pub use actor_draw::{
    BATTLE_BODY_NCLIP, BattleActorDrawPlan, PARTY_BODY_RADIUS, battle_shadow_offset,
};
pub use cast_band::{CASTER_STAGE_TICK_LIMIT, SUMMON_SPAWN_BEHIND, SUMMON_STRIKE_BEHIND};
pub use effect_route::RoutedEffectSpawn;
pub(in crate::world) use legaia_engine_battle_loop::hud_glides::BATTLE_PASS_STEP_PER_TICK;
pub use present::{BattlePresent, fx_walk_rank};
pub(crate) use present::{FX_SCENE_MYSTIC, FX_SCENE_STAGE, FX_SCENE_SUMMON, fx_node};
pub use sideband::{ARRIVAL_MODULE_PROT, TRANSITION_MODULE_PROT};

/// The staged command id a generic physical swing runs as.
///
/// Retail has no "generic attack": every melee hit is one of the four
/// direction commands `0x0C..=0x0F` the Arts input queued, and both the
/// per-command power scalar (`0x801F64EC[(id - 0x0C) % 5]`) and the
/// UDF-vs-LDF defence pick (`(id - 0x0C) % 10 < 5`) are keyed on that id.
/// The engine's [`World::apply_basic_attack`] is one un-chained swing, so it
/// runs as the **arm** command `0x0C` - the cheapest of the four and the one
/// the gauge deals first.
pub(in crate::world) const BASIC_ATTACK_COMMAND: u8 = 0x0C;

/// The sound cue a landed melee swing submits - `li a0,0x10c` at
/// `0x801EEBD8`, the one `jal 0x8004fe5c` in the melee kernel
/// `FUN_801EC3E4`. See `World::land_melee_hit`'s cue arm for what each of
/// the funnel's two legs does with it.
pub(in crate::world) const MELEE_IMPACT_CUE: u32 = 0x10C;

/// Clip slot of the per-character melee grunt bank - `XA30.XA` (`li a0,0x1d`
/// at `0x801EEB18` / `0x801EEB28` / `0x801EEB38` of `FUN_801EC3E4`).
pub(in crate::world) const GRUNT_CLIP_SLOT: u32 = 0x1D;

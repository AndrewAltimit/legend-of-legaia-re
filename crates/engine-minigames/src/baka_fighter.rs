//! From-scratch **Baka Fighter duel minigame** rules engine.
//!
//! A faithful port of the fight logic in the Baka Fighter overlay (PROT 0976):
//! the rock-paper-scissors exchange resolver, the HP-tiered damage kernel, the
//! comeback-critical roll, the scripted-pattern CPU move picker, and the
//! best-of-3 round/match bookkeeping - driven by the already-parsed roster +
//! action tables ([`legaia_minigame_formats::baka_opponents`]). This is the *rules*
//! layer: it consumes chosen attack types (pad presses on the player side)
//! and produces resolved exchanges, damage, round wins and the gold prize,
//! exactly as the retail overlay does. The duel's 3D presentation (fighter
//! meshes, clips, banners, HUD) is a host concern and is not covered here.
//!
//! Every formula and constant is the reading from
//! [`docs/subsystems/minigame-baka-fighter.md`](../../../docs/subsystems/minigame-baka-fighter.md),
//! re-derived from the overlay dumps cited on each item.
//!
//! **Exchange timing.** A fight built from the disc tables
//! ([`BakaFight::from_tables`]) carries each fighter's action-record speed and
//! strike-frame column ([`StrikeTable`]) and runs retail's combat tick and
//! round SM in the pool walk's order, over the clip each seat stands in. The
//! opponent picks only in answer to the player's commit, the exchange is
//! booked on the tick the winner's strike keyframe is crossed, the types stand
//! until a clip ends or someone commits again, and a clip's end clears its
//! seat's type, lock and streak. The special (type 4) is no player choice: it
//! is retail's auto-finisher, thrown by whoever just put the foe at 0 HP, and
//! the round is won by its *last* strike landing. A fight built from bare
//! configs ([`BakaFight::new`]) has no strike data and resolves the tick both
//! sides have chosen, on a cooldown of its own; with no special clip to play,
//! its knockout ends the round on the spot.
//!
//! Chain: retail `FUN_801d3468` (match resolution SM) → `FUN_801d3a14`
//! (exchange win-condition) → `FUN_801d3b18` (damage) → `FUN_801d6660`
//! (comeback-crit roll); CPU picks via `FUN_801d487c`.

mod cabinet_flow;
mod digit_cells;
mod exchange_rules;
pub use exchange_rules::{
    ExchangeSeat, ROUND_SETUP_FACING, RoundSmHead, facing_flags, round_clock_steps, round_sm_head,
};
mod fight;
mod fighter;
mod fighter_pack;
mod frame_tick;
mod hud_widgets;
pub mod pacing;
mod score;
mod strike_clock;
mod tally;

pub use cabinet_flow::*;
pub use digit_cells::*;
pub use fight::*;
pub use fighter::*;
pub use fighter_pack::*;
pub use hud_widgets::*;
pub use score::*;
pub use strike_clock::*;
pub use tally::*;

/// The frame-step floor the secret opponent's tally arm (`0x6D`) stores on
/// every frame it runs (`li v0,0x4` / `sw v0,-0x4628(v1)` at
/// `0x801D0FA8..0x801D0FAC`), with the rate divisor `DAT_1F80037D` back at
/// `8`: the challenger's announcement runs a game tick every four vsyncs,
/// drawn at fifteen frames a second, until the opponent install `0x1E` puts
/// the floor back at `1` (`0x801CFCB8..0x801CFCC4`).
pub const SECRET_TALLY_FRAME_STEP: i32 = 4;

/// Vsyncs the opponent install `0x1E` holds the cabinet on its CD load when
/// the host runs retail's load holds ([`BakaFight::set_install_load_hold`]).
/// The arm loads the rung's fighter (PROT `char_index + 0x4B6` through
/// `FUN_801D4C50`) synchronously, so the state word stands at `0x1E` until
/// the read is done: a PCSX-Redux film from `minigame_baka_fighter_retail_attract`
/// reads `0x1E` for `26` vsyncs on the first rung (`autorun_minigame_film.lua`,
/// capture). The port's load is instant by default.
pub const OPPONENT_INSTALL_LOAD_VSYNCS: i32 = 26;

/// [`OPPONENT_INSTALL_LOAD_VSYNCS`] on a drive that takes a console's time to
/// seek ([`pacing::CdPollTiming::Console`]): Mednafen, stepped a vsync at a
/// time from `minigame_baka_fighter`, reads `0x1E` for `51` vsyncs on the
/// first rung (capture). No later rung is recorded on such a drive.
pub const CONSOLE_OPPONENT_INSTALL_LOAD_VSYNCS: i32 = 51;

/// [`OPPONENT_INSTALL_LOAD_VSYNCS`] on a later rung: the same film reads
/// `0x1E` for `30` vsyncs on its second and third rungs, the read starting
/// from wherever the tally's announcer line left the head (capture).
pub const NEXT_OPPONENT_INSTALL_LOAD_VSYNCS: i32 = 30;

/// Vsyncs the all-clear's `0xFB -> 0xFC` edge holds the cabinet on its CD
/// load when the host runs retail's load holds. The edge loads roster `4`'s
/// fighter (`FUN_801D4C50(6)`, `0x801D1A84..0x801D1B3C`) synchronously inside
/// the frame that moves to `0xFC`, so the next frame opens late: a PCSX-Redux
/// capture across the all-clear (`autorun_baka_flash_xa.lua`,
/// `captures/w53-E/baka_clear`) has the cabinet's frame counter `DAT_801DC130`
/// stand still `34` vsyncs after that frame on a step-`2` cadence, `32` past
/// its span. Without the hold the closing line `0x0C` came `35` vsyncs early.
pub const CLEAR_FIGHTER_LOAD_VSYNCS: i32 = 32;

/// Starting HP each round (`FUN_801d1744` round seed: `DAT_801dbfc4 = 0xc80`).
pub const HP_START: i32 = 0xC80;

/// HP at/above this uses stat tier `[0]` (the `0x8c1` threshold).
pub const HP_TIER_HIGH: i32 = 0x8C1;

/// HP at/above this (but below [`HP_TIER_HIGH`]) uses tier `[1]` (`0x3c1`).
pub const HP_TIER_MID: i32 = 0x3C1;

/// The comeback-crit roll only fires while `0 < HP < 0x280` (`FUN_801d6660`).
pub const CRIT_HP_BAND: i32 = 0x280;

/// Per-consecutive-hit damage bonus step (`(combo - 1) * 0x40`).
pub const COMBO_DAMAGE_STEP: i32 = 0x40;

/// A game frame a harness opens ([`BakaFight::seat_frame`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatedFrame {
    /// The step it runs on (`DAT_1F800393`), and the vsyncs it spans.
    pub step: i32,
    pub span: i32,
    /// Its packed pad words (`_DAT_8007B850`, `_DAT_8007B874`).
    pub held: u16,
    pub edge: u16,
}

/// The clip a host that staged no clip bank plays: nothing else ends a clip.
pub(crate) const FALLBACK_CLIP: ClipHeader = ClipHeader {
    frames: 32,
    double_step: false,
    n: 1,
};

/// The level a hit stores in the rumble words (`FUN_801d3468` writes 200); the
/// bare-config fight's pacing uses the same figure.
pub const COOLDOWN_RESET: i32 = 200;

/// That level's decay per frame step (`level -= frame_step * 0x10`).
pub const COOLDOWN_DECAY: i32 = 0x10;

#[cfg(test)]
mod tests;

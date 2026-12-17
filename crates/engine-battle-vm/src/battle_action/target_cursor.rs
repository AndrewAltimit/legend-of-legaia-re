//! Target-select cursor highlight over the monster actor slots.
//!
//! The retail kernel's anchor sits on [`stamp_target_cursor`], not on this
//! module: the module is live through the cursor constants and [`cursor_cue`],
//! which both battle hosts use, and none of that is the ported routine.
//!
//! While the player is choosing which monster an Attack / Art / spell should
//! hit, the battle overlay tints the pointed-at monster bright and dims the
//! rest. `FUN_801da6b4` is the one-shot that stamps that render state across
//! the four monster slots the cursor can land on; it is called with the
//! highlight either **on** (retail `param_1 == 0`) or **off** (any non-zero
//! `param_1`, which clears the tint back to neutral).
//!
//! Retail (`ghidra/scripts/funcs/overlay_battle_action_801da6b4.txt`) walks a
//! **fixed** slot window - actor-pointer-table entries `3..=6` (`&DAT_801C937C`
//! = `&DAT_801C9370 + 3` up to index `6`) - regardless of how many monsters
//! are actually seated, and touches only the *alive* ones (`+0x14C != 0`). The
//! "which slot is pointed at" test compares the loop's slot index against the
//! **acting actor's** current target byte (`+0x1DD`), resolved through
//! `(&DAT_801C9370)[ctx[+0x13]]`. Three render words move per slot:
//!
//! | field | pointed-at (on) | other (on) | off |
//! |---|---|---|---|
//! | `+0x21C` render flag | `5` | `200` | `0` |
//! | `+0x4` colour word | `0x20080200` | `0x00401004` | `0x20080200` |
//! | `+0xC` tint-blend word | `0x1000` | `0x1000` | `0` |
//!
//! Note the off path and the pointed-at path share the same `+0x4` write
//! (`0x20080200`) - retail falls through to it - while the dimmed path takes a
//! different colour and skips that shared store. This module reproduces that
//! exactly.
//!
//! The engine runs the same walk, [`stamp_target_cursor`], from
//! `engine_core::world::battle::command_flow::World::apply_target_cursor_tint`
//! every command tick of the battle loop both hosts drive. The one thing it
//! changes is the window's base: retail seats monsters at actor-table entries
//! `3..=6` whatever the party size, while the engine seats them from
//! `party_count..`, so the engine passes its own base where retail's call
//! ([`target_cursor_highlight`]) passes `3`. Run at retail's base against the
//! engine's seating, the walk would tint empty slots with fewer than three
//! party members.

use super::*;

/// First monster slot the target cursor scans (retail `&DAT_801C937C`).
pub const TARGET_CURSOR_FIRST_SLOT: u8 = 3;
/// Last monster slot the target cursor scans (inclusive; retail loop bound
/// `uVar4 <= 6`). The window is fixed at four slots independent of party size.
pub const TARGET_CURSOR_LAST_SLOT: u8 = 6;

/// Render-flag brightness stamped on the pointed-at monster.
pub const CURSOR_FLAG_SELECTED: u8 = 5;
/// Render-flag brightness stamped on the non-pointed-at monsters.
pub const CURSOR_FLAG_DIMMED: u8 = 200;
/// Colour word for a bright (pointed-at or cleared) actor.
pub const CURSOR_COLOR_BRIGHT: u32 = 0x2008_0200;
/// Colour word for a dimmed actor.
pub const CURSOR_COLOR_DIM: u32 = 0x0040_1004;
/// Full q12 tint-blend weight applied while the cursor is up (the actor
/// `+0xC` word `FUN_8004A908` copies into the render packet's `+0x78`
/// blend - not a mesh scale).
pub const CURSOR_BLEND_ON: u32 = 0x1000;

/// The depth-cue a cursor-stamped body draws with when no tint word stands
/// behind it: the rest sit dimmed toward black, and the pointed-at monster
/// takes no cue. `(far colour, max IR0)`, or `None`.
///
/// The pointed-at monster does not pulse. The tint state machine
/// `FUN_80050120` has no arm for flag `5` (its jump table sends it to the
/// default store, which writes the colour word back unchanged), so the body
/// keeps the stamped `0x20080200` - neutral lanes - and the tint pass
/// `FUN_8004A908` draws it on that word at the stamped weight `0x1000`
/// like any other body. A body with a tint word takes that word
/// (`BattleActorDrawPlan::body_cue`); this is the fallback for one without.
pub fn cursor_cue(render_flag: u8) -> Option<([f32; 3], f32)> {
    match render_flag {
        CURSOR_FLAG_DIMMED => Some(([0.0, 0.0, 0.0], 0.55)),
        _ => None,
    }
}

/// The monster seats a cursor stamp walks, as a window of four consecutive
/// actor slots.
///
/// Retail's window is fixed at [`TARGET_CURSOR_FIRST_SLOT`]..=
/// [`TARGET_CURSOR_LAST_SLOT`] because its monsters always seat at actor-table
/// entries `3..=6`; the engine seats them from `party_count..`, so its window
/// starts there. The routine is the same walk either way - only the base of
/// the four slots moves.
pub trait CursorWindow {
    /// The battle state of actor `slot`, or `None` for an empty seat.
    fn cursor_actor_mut(&mut self, slot: u8) -> Option<&mut BattleActor>;
}

/// Stamp (or clear) the target-select cursor tint across the four monster
/// slots from `first_slot`.
///
/// PORT: FUN_801da6b4
///
/// The loop of `0x801DA6B4` with its window base as a parameter. Retail calls
/// it through [`target_cursor_highlight`] at base `3`; the engine's battle
/// command tick (`World::apply_target_cursor_tint`, both hosts) calls it at
/// its compacted monster base `party_count`.
///
/// `active_target` is the acting actor's `+0x1DD`; `enable` is retail's
/// highlight-on case (`param_1 == 0`), and `false` clears the tint on every
/// live monster slot. Dead slots (`liveness == 0`) are skipped, matching
/// retail's `+0x14C != 0` gate.
pub fn stamp_target_cursor<W: CursorWindow + ?Sized>(
    window: &mut W,
    first_slot: u8,
    active_target: u8,
    enable: bool,
) {
    let last = first_slot.saturating_add(TARGET_CURSOR_LAST_SLOT - TARGET_CURSOR_FIRST_SLOT);
    for slot in first_slot..=last {
        // Skip missing / dead slots.
        let Some(actor) = window.cursor_actor_mut(slot) else {
            continue;
        };
        if actor.liveness == 0 {
            continue;
        }
        if !enable {
            actor.render_flag = 0;
            actor.render_blend = 0;
            actor.render_color = CURSOR_COLOR_BRIGHT;
        } else if slot == active_target {
            actor.render_blend = CURSOR_BLEND_ON;
            actor.render_flag = CURSOR_FLAG_SELECTED;
            actor.render_color = CURSOR_COLOR_BRIGHT;
        } else {
            actor.render_blend = CURSOR_BLEND_ON;
            actor.render_flag = CURSOR_FLAG_DIMMED;
            actor.render_color = CURSOR_COLOR_DIM;
        }
    }
}

/// A [`BattleActionHost`] seen as a cursor window.
struct HostWindow<'a, H: ?Sized>(&'a mut H);

impl<H: BattleActionHost + ?Sized> CursorWindow for HostWindow<'_, H> {
    fn cursor_actor_mut(&mut self, slot: u8) -> Option<&mut BattleActor> {
        self.0.actor_mut(slot)
    }
}

/// `FUN_801DA6B4` at retail's own seating: the acting actor's `+0x1DD` read
/// through the host, and the fixed window `3..=6`.
///
/// REF: FUN_801da6b4 - [`stamp_target_cursor`] is the port; this is its
/// retail call shape, which the retail-exec differential drives.
pub fn target_cursor_highlight<H: BattleActionHost + ?Sized>(
    host: &mut H,
    ctx: &BattleActionCtx,
    enable: bool,
) {
    // The pointed-at slot is the acting actor's current target (`+0x1DD`).
    let active_target = host
        .actor(ctx.active_actor)
        .map(|a| a.active_target)
        .unwrap_or(0);
    stamp_target_cursor(
        &mut HostWindow(host),
        TARGET_CURSOR_FIRST_SLOT,
        active_target,
        enable,
    );
}

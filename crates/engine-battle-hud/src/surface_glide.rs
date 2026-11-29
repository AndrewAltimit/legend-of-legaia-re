//! The command surfaces' sub-draw glides, read off the step table.
//!
//! Every `ctx[+0x06]` edge runs one step of `PTR_DAT_801F4D34`
//! (`FUN_801D388C`), and each of the step's `(record, mode)` pairs raises a
//! text actor on one of the record's two seats and glides it to the other
//! over `ctx[+0x1C] = 0x10` frames (`FUN_801D8DE8`, stepped by
//! `FUN_801D9BBC`). The battle state keeps the step and the glide's clock
//! ([`legaia_engine_battle_loop::battle_state::BattleState::surface_step`],
//! `surface_hold_glide`); this module answers, for one record, where it
//! stands this frame - one mechanism every surface's draw reads, instead of
//! one glide per surface.
//!
//! Which seat is on screen is per record - the ring's arms wait off the
//! right edge on seat A, the confirm chips' exit twins on seat B - so the
//! read keys on where a glide goes: toward an off-screen seat the element
//! leaves, otherwise it lands. A draw that knows where an element rests asks
//! for its offset from that rest seat ([`surface_record_offset`]); a record
//! the port seats itself (a chip widened by its cost, a breadcrumb after the
//! plaque's name) passes its own rest ([`surface_record_offset_from`]).

use legaia_engine_battle::battle_hud_state::{RecordMotion, record_motion};

/// The record's motion on the surface glide in flight, with the glide's
/// `(elapsed, total)`, or `None` when no surface glide runs, the step does
/// not name the record, or names it without a glide (mode bit 1).
pub fn surface_record_motion(
    world: &legaia_engine_core::world::World,
    record: u8,
) -> Option<(RecordMotion, u8, u8)> {
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle
        || world.battle.battle_entry_sweeping()
    {
        return None;
    }
    let (step, elapsed, total) = world.battle.surface_glide()?;
    let m = record_motion(usize::from(step), record)?;
    m.glides().then_some((m, elapsed, total))
}

/// Whether a seat is off the screen: past the 320-wide display on either
/// side, above the top edge or under the 228-line display window. Every
/// battle-HUD record has at most one such seat - where it waits - and a
/// glide toward it takes the element off.
pub fn seat_off_screen((x, y): (i32, i32)) -> bool {
    !(-32..320).contains(&x) || !(-16..228).contains(&y)
}

/// The record's offset this frame from `rest`, its on-screen seat as the
/// draw places it. A glide toward an off-screen seat runs from `rest` to
/// that seat (the element leaving); any other runs from where it was
/// raised to `rest`, which stands in for the static target (a record the
/// port re-seats). `None` while the record is not gliding.
pub fn surface_record_offset_from(
    world: &legaia_engine_core::world::World,
    record: u8,
    rest: (i32, i32),
) -> Option<(i32, i32)> {
    let (m, elapsed, total) = surface_record_motion(world, record)?;
    let path = if seat_off_screen(m.to) {
        RecordMotion { from: rest, ..m }
    } else {
        RecordMotion { to: rest, ..m }
    };
    let (x, y) = path.at(elapsed, total);
    Some((x - rest.0, y - rest.1))
}

/// The record's offset this frame from the on-screen end of its static
/// glide ([`surface_record_offset_from`]).
pub fn surface_record_offset(
    world: &legaia_engine_core::world::World,
    record: u8,
) -> Option<(i32, i32)> {
    let (m, _, _) = surface_record_motion(world, record)?;
    let rest = if seat_off_screen(m.to) { m.from } else { m.to };
    surface_record_offset_from(world, record, rest)
}

/// Whether the record is on its way off the screen this frame: the step
/// re-raised it where it stood and sends it to its off-screen seat, so it
/// still draws until it lands there, though the surface that owned it is
/// gone.
pub fn surface_record_leaving(world: &legaia_engine_core::world::World, record: u8) -> bool {
    surface_record_motion(world, record).is_some_and(|(m, _, _)| seat_off_screen(m.to))
}

/// The third breadcrumb tab's glide onto the trail: the chosen arm's chip
/// record (`0x0C` Item, `0x0D` Attack, `0x0E` the magic arm) rising on the
/// arm's own seat and gliding to the trail (mode `0` in steps 5, 7, 9,
/// `0x2A`, `0x30`), as `(seat it rose on, elapsed, total)`. The trail seat
/// itself is written at run time (`width(name) + 0x54`), so the draw lands
/// it where it rests the tab.
pub fn battle_third_tab_glide(
    world: &legaia_engine_core::world::World,
) -> Option<((i32, i32), u8, u8)> {
    [0x0C, 0x0D, 0x0E].into_iter().find_map(|r| {
        let (m, e, t) = surface_record_motion(world, r)?;
        (!m.leaves).then_some((m.from, e, t))
    })
}

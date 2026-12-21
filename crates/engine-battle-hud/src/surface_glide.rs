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

use legaia_engine_battle::battle_hud_state::{RecordKeys, RecordMotion, record_motion};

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

/// The list keys the HUD's records were last raised on
/// ([`RecordKeys`]: the lower key stands on top where two cross): the mode
/// each has in the sub-draw step in flight, the round prompt's, the ring's,
/// the flee confirm's and the commit's exit among them.
pub fn battle_record_keys(world: &legaia_engine_core::world::World) -> RecordKeys {
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle {
        return RecordKeys::default();
    }
    let step = world
        .battle
        .surface_glide()
        .map(|(step, _, _)| step)
        .or_else(|| crate::plaques::ring_open_glide(world).map(|_| 1))
        .or_else(|| crate::plaques::run_confirm_glide(world).map(|_| 3))
        .or_else(|| crate::plaques::commit_exit(world).map(|_| 0x24));
    RecordKeys { step }
}

/// How far the record's off-screen seat stands from its on-screen one,
/// `(0, 0)` where both seats are on the screen. `None` while the record is
/// not gliding.
pub fn surface_record_off_seat(
    world: &legaia_engine_core::world::World,
    record: u8,
) -> Option<(i32, i32)> {
    let (m, _, _) = surface_record_motion(world, record)?;
    Some(match (seat_off_screen(m.from), seat_off_screen(m.to)) {
        (false, true) => (m.to.0 - m.from.0, m.to.1 - m.from.1),
        (true, false) => (m.from.0 - m.to.0, m.from.1 - m.to.1),
        _ => (0, 0),
    })
}

/// Whether the record is on its way off the screen this frame: the step
/// re-raised it where it stood and sends it to its off-screen seat, so it
/// still draws until it lands there, though the surface that owned it is
/// gone.
pub fn surface_record_leaving(world: &legaia_engine_core::world::World, record: u8) -> bool {
    surface_record_motion(world, record).is_some_and(|(m, _, _)| seat_off_screen(m.to))
}

/// The trail's third tab on its step's glide: the label the tab shows this
/// frame rising on `from` (record coordinates) and gliding onto its rest,
/// and the tab the step sends off the top beside it, as `(label, dy)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThirdTabGlide {
    pub from: (i32, i32),
    pub elapsed: u8,
    pub total: u8,
    pub outgoing: Option<(String, i32)>,
}

/// The item / magic window's hand row in record coordinates: the list
/// kernel's cursor seat `*(0x8007BB64)` / `*(0x8007BB68)`, which the target
/// steps' case code seats record `0x3B` on (`lhu a2,-0x4498(a2)` /
/// `sh a2,0x58c(s0)` at `0x801D4190`, `0x801D4374`). Both window states
/// read `(174, 45)` on row 0; a row is `14` lower
/// (`legaia_engine_ui::battle_item_ui::ROW_PITCH`), a page `8` rows.
fn window_hand_seat(page_row: usize) -> (i32, i32) {
    const HAND_ROW_0: (i32, i32) = (188, 45);
    (HAND_ROW_0.0, HAND_ROW_0.1 + 14 * (page_row % 8) as i32)
}

/// The third breadcrumb tab's glide: `None` at rest.
///
/// - The chosen arm's chip record (`0x0C` Item, `0x0D` Attack, `0x0E` the
///   magic arm) rises on the arm's own seat and glides onto the trail (mode
///   `0` in steps 5, 7, 9, `0x2A`, `0x30`).
/// - A target step's open (`0x12`, `0x16`, `0x1D`; `0x19`, `0x1B`, `0x1F`)
///   raises the chosen item's or spell's name (record `0x3B`, mode `0`) on
///   the window's hand row and glides it onto the trail, while the arm's tab
///   (`0x33` / `0x32`, landed on the trail and sent to `y = -24`) leaves off
///   the top (`0x801D4138..0x801D41B8`, `0x801D42F0..0x801D4390`).
/// - Its cancel (`0x13`, `0x17`, `0x1E`; `0x1A`, `0x1C`) brings the arm's tab
///   back down (`33/1` / `32/1`) and sends the name off the top (record
///   `0x3C`, `3C/0`).
///
/// The trail seat is the plaque name's measure past
/// [`TRAIL_TAB_X_PAST_NAME`], the seat the steps that leave the ring wrote.
///
/// REF: FUN_801D388C, FUN_801D8DE8
pub fn battle_third_tab_glide(
    world: &legaia_engine_core::world::World,
    font: &legaia_font::Font,
) -> Option<ThirdTabGlide> {
    if let Some((m, e, t)) = [0x0C, 0x0D, 0x0E]
        .into_iter()
        .find_map(|r| surface_record_motion(world, r))
        .filter(|(m, _, _)| !m.leaves)
    {
        return Some(ThirdTabGlide {
            from: m.from,
            elapsed: e,
            total: t,
            outgoing: None,
        });
    }
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle
        || world.battle.battle_entry_sweeping()
    {
        return None;
    }
    let (step, e, t) = world.battle.surface_glide()?;
    let (_, name) = crate::battle_active_actor(world)?;
    let trail = (
        font.layout_ascii(&name).advance_x as i32 + TRAIL_TAB_X_PAST_NAME,
        14,
    );
    let above = (trail.0, -24);
    let off_top = |e: u8| {
        RecordMotion {
            from: trail,
            to: above,
            leaves: true,
        }
        .at(e, t)
        .1 - trail.1
    };
    let item_tab = || {
        legaia_engine_battle_menus::battle_input::BattleCommand::Item
            .label()
            .to_string()
    };
    let magic_tab =
        || crate::command_entry_actor(world).map(|slot| crate::battle_magic_chip(world, slot).0);
    let pick_label = || -> Option<String> {
        use legaia_engine_battle_loop::battle_state::TargetStepPick;
        match world.battle.target_step_pick? {
            TargetStepPick::Item(id) => world.battle.item_menu.as_ref().map(|m| m.item_label(id)),
            TargetStepPick::Spell(id) => crate::chrome::spell_tab_label(world, id),
        }
    };
    let (from, outgoing) = match step {
        0x12 | 0x16 | 0x1D => {
            let row = crate::battle_item_menu_model(world)?
                .view
                .cursor_row
                .unwrap_or(0);
            (window_hand_seat(row), (item_tab(), off_top(e)))
        }
        0x19 | 0x1B | 0x1F => {
            let row = crate::battle_spell_menu_model(world)
                .and_then(|m| m.cursor)
                .unwrap_or(0);
            (window_hand_seat(row), (magic_tab()?, off_top(e)))
        }
        0x13 | 0x17 | 0x1E | 0x1A | 0x1C => (above, (pick_label()?, off_top(e))),
        _ => return None,
    };
    Some(ThirdTabGlide {
        from,
        elapsed: e,
        total: t,
        outgoing: Some(outgoing),
    })
}

/// The trail tab's record `x`: steps 5 and 7 write `width(name) + 0x54`
/// into seat B of records `0x0C` and `0x0E`, steps 9, `0x2A` and `0x2C` into
/// record `0x0D`'s (`0x801D3948..0x801D3A0C`), the name the acting member's
/// (`actor[+0x1BC]` through `FUN_80035F04`). No later step rewrites it, so a
/// step that sends the chip back raises it there.
///
/// PORT: FUN_801D388C (`0x801D3948..0x801D3A0C`)
pub const TRAIL_TAB_X_PAST_NAME: i32 = 0x54;

/// An offset from a seat, stage pixels.
type SeatOffset = (i32, i32);

/// The chosen arm's chip on its way back from the breadcrumb trail onto its
/// ring seat: steps 6, 8, `0xA`, `0x2B` and `0x31` raise record `0x0C` /
/// `0x0D` / `0x0E` in mode `1` - on seat B, the trail, gliding to seat A,
/// the arm's own ring seat - and leave the arm's ring record out, so the
/// chip that lands is the arm. As `(ring chip index, offset from the arm's
/// seat this frame, the trail seat's offset from it)`; the trail seat is the
/// plaque name's measure past [`TRAIL_TAB_X_PAST_NAME`].
///
/// REF: FUN_801D388C, FUN_801D8DE8
pub fn battle_trail_return_offset(
    world: &legaia_engine_core::world::World,
    font: &legaia_font::Font,
) -> Option<(usize, SeatOffset, SeatOffset)> {
    let (chip, (m, e, t)) = [0x0C, 0x0D, 0x0E]
        .into_iter()
        .enumerate()
        .find_map(|(i, r)| Some((i, surface_record_motion(world, r)?)))?;
    if !m.leaves {
        return None;
    }
    let (_, name) = crate::battle_active_actor(world)?;
    let trail_x = font.layout_ascii(&name).advance_x as i32 + TRAIL_TAB_X_PAST_NAME;
    let path = RecordMotion {
        from: (trail_x, m.from.1),
        ..m
    };
    let (x, y) = path.at(e, t);
    let off = |(x, y): (i32, i32)| (x - m.to.0, y - m.to.1);
    Some((chip, off((x, y)), off(path.from)))
}

//! The pause menu's window-slide input lock
//! ([`legaia_engine_menus::menu_slide_lock`]) over the port's screens: which
//! retail sub-screen the root list and the open sub-session stand on, and the
//! one per-frame gate every host's pause-menu step calls before it routes the
//! pad.

use super::FieldMenuSubsession;
use legaia_engine_core::world::World;
use legaia_engine_menus::equip_session::{EquipSession, EquipState};
use legaia_engine_menus::field_menu::{FieldMenuOutcome, FieldMenuPhase, FieldMenuSession};
use legaia_engine_menus::list_frame::ListView;
use legaia_engine_menus::menu_slide_lock::{
    MenuScreen, STEP_ARRANGE, STEP_NOTICE, STEP_POPUP, SUBSCREEN_EXIT,
};
use legaia_engine_menus::pause_screens::{
    PauseItemsFocus, PauseItemsSession, SpecialUsePhase, UseRoute,
};
use legaia_engine_menus::save_select::SaveSelectMode;
use legaia_engine_menus::spell_menu::{SpellMenuPhase, SpellMenuSession};
use legaia_engine_system::input::PadButton;

/// A port-only screen (the Arts editor, the expansion Journal): no retail
/// sub-screen, no program, no lock.
pub const PORT_ONLY_SUBSCREEN: u8 = 0xFF;

/// The retail sub-screen (`DAT_801E46A4`) the pause menu stands on: the exit
/// once the player backed out of the root, `None` once a sub-screen ended the
/// menu.
pub fn pause_screen(
    menu: &FieldMenuSession,
    sub: Option<&FieldMenuSubsession>,
) -> Option<MenuScreen> {
    match menu.phase() {
        FieldMenuPhase::Browsing { .. } => Some(MenuScreen::at(0x01)),
        FieldMenuPhase::ReadyConfirm { .. } => Some(MenuScreen::at(0x03)),
        FieldMenuPhase::Notice => Some(MenuScreen::at(0x04)),
        FieldMenuPhase::Suspended { row } => Some(
            sub.map(subsession_screen)
                .unwrap_or_else(|| MenuScreen::at(row.retail_subscreen())),
        ),
        FieldMenuPhase::Done(FieldMenuOutcome::Closed) => Some(MenuScreen::at(SUBSCREEN_EXIT)),
        FieldMenuPhase::Done(_) => None,
    }
}

/// The retail sub-screen an open sub-session stands on.
pub fn subsession_screen(sub: &FieldMenuSubsession) -> MenuScreen {
    match sub {
        FieldMenuSubsession::Items(s) => items_screen(s),
        FieldMenuSubsession::Equip { picking: true, .. } => MenuScreen::at(0x12),
        FieldMenuSubsession::Equip { session, .. } => equip_screen(session),
        FieldMenuSubsession::Spells(s) => spells_screen(s),
        FieldMenuSubsession::ListOrder(_) | FieldMenuSubsession::Status(_) => MenuScreen::at(0x15),
        FieldMenuSubsession::Config(s) if s.popup().is_some() => MenuScreen::step(0x17, STEP_POPUP),
        FieldMenuSubsession::Config(_) => MenuScreen::at(0x17),
        FieldMenuSubsession::Save(s) => MenuScreen::at(match s.mode() {
            SaveSelectMode::Load => 0x18,
            SaveSelectMode::Save => 0x19,
        }),
        FieldMenuSubsession::Arts(_) | FieldMenuSubsession::Journal { .. } => {
            MenuScreen::at(PORT_ONLY_SUBSCREEN)
        }
    }
}

fn items_screen(s: &PauseItemsSession) -> MenuScreen {
    match s.focus {
        PauseItemsFocus::Command if s.arranging() => MenuScreen::step(0x05, STEP_ARRANGE),
        PauseItemsFocus::Command => MenuScreen::at(0x05),
        // The target pick is the apply screen (`0x09` all-party and
        // `0x0A` single-target run the same program).
        PauseItemsFocus::List if s.target_select() => MenuScreen::at(0x0A),
        PauseItemsFocus::List => MenuScreen::at(0x06),
        PauseItemsFocus::ThrowOutList => MenuScreen::at(0x07),
        PauseItemsFocus::ThrowOutConfirm => MenuScreen::step(0x07, 1),
        PauseItemsFocus::SpecialRoute => match s.special_use().map(|u| u.route) {
            Some(UseRoute::DoorOfLight) => MenuScreen::at(0x0B),
            Some(UseRoute::DoorOfWind) => MenuScreen::at(0x0C),
            Some(UseRoute::Incense) => MenuScreen::at(0x0D),
            _ => MenuScreen::at(0x06),
        },
    }
}

fn equip_screen(s: &EquipSession) -> MenuScreen {
    match s.state() {
        EquipState::ItemPicker { .. } => MenuScreen::at(0x14),
        _ => MenuScreen::at(0x13),
    }
}

fn spells_screen(s: &SpellMenuSession) -> MenuScreen {
    MenuScreen::at(match s.phase() {
        SpellMenuPhase::CharSelect { .. } | SpellMenuPhase::Done(_) => 0x0E,
        SpellMenuPhase::SpellSelect { .. } => 0x0F,
        // The step back has stored the list's id (`0x801D9564`).
        _ if s.leaving_cast() => 0x0F,
        SpellMenuPhase::GroupConfirm { .. } => 0x10,
        SpellMenuPhase::TargetSelect { .. } => 0x11,
    })
}

/// [`pause_screen`] with the notice step: while the notice an apply screen
/// raised is up ([`World::menu`]`.apply_notice`), the screen stands on
/// [`STEP_NOTICE`], whose programs open and close the notice's window.
fn lock_screen(
    world: &World,
    menu: &FieldMenuSession,
    sub: Option<&FieldMenuSubsession>,
) -> Option<MenuScreen> {
    Some(with_notice_step(world, pause_screen(menu, sub)?))
}

fn with_notice_step(world: &World, screen: MenuScreen) -> MenuScreen {
    if world.menu.apply_notice && matches!(screen.subscreen, 0x0A | 0x10 | 0x11) {
        MenuScreen::step(screen.subscreen, STEP_NOTICE)
    } else {
        screen
    }
}

/// The frame of a press that moved a sub-screen to another step of itself,
/// once the screen has ticked: retail's handler runs the step's program there
/// and the frame's walker pass follows, so that frame already draws the
/// window on its way.
pub(super) fn take_step_inside(world: &mut World, sub: &FieldMenuSubsession) {
    if sub.is_done() {
        return;
    }
    let now = with_notice_step(world, subsession_screen(sub));
    let state = &mut world.menu;
    let Some(scripts) = state.widget_scripts.as_ref() else {
        return;
    };
    if !state.pause_slide_lock.steps_inside(now) {
        return;
    }
    let (widgets, lock) = (&mut state.widgets, &mut state.pause_slide_lock);
    stamp_popup(widgets, Some(sub));
    lock.step_inside(
        widgets,
        scripts,
        now,
        legaia_engine_menus::menu_slide_lock::MENU_FRAME_DELTA,
    );
}

/// Stamp the Options value popup's y and height off the row it hangs on, as
/// the confirm that opens it does.
fn stamp_popup(
    widgets: &mut legaia_engine_menus::menu_widget::MenuWidgetState,
    sub: Option<&FieldMenuSubsession>,
) {
    if let Some(FieldMenuSubsession::Config(s)) = sub
        && let Some(popup) = s.popup()
        && let Some(settings_y) = widgets
            .home(legaia_game_tables::menu_windows::window_ids::OPTIONS_MAIN as u8)
            .map(|p| i32::from(p.y))
    {
        let (_, y, _, h) = legaia_engine_menus::options::options_popup_content_rect(
            settings_y,
            0,
            0,
            popup.row,
            popup.choices.len(),
        );
        widgets.stamp_options_popup(y, h);
    }
}

/// A Door use closes every window on its own press
/// ([`legaia_engine_menus::menu_slide_lock::MenuSlideLock::exit_on_press`]).
pub(super) fn close_on_press(world: &mut World) {
    let state = &mut world.menu;
    if let Some(scripts) = state.widget_scripts.as_ref() {
        state.pause_slide_lock.exit_on_press(
            &mut state.widgets,
            scripts,
            legaia_engine_menus::menu_slide_lock::MENU_FRAME_DELTA,
        );
    }
}

/// The frame of a press that used an Incense: its confirm closes on the press
/// ([`legaia_engine_menus::menu_slide_lock::MenuSlideLock::use_on_press`]).
pub(super) fn use_on_press(world: &mut World, sub: &FieldMenuSubsession) {
    let state = &mut world.menu;
    if let Some(scripts) = state.widget_scripts.as_ref() {
        state.pause_slide_lock.use_on_press(
            &mut state.widgets,
            scripts,
            subsession_screen(sub),
            legaia_engine_menus::menu_slide_lock::MENU_FRAME_DELTA,
        );
    }
}

/// Whether the menu's draws are to leave the text under a confirm window
/// whole and cut it once every window has its place
/// (`pause_menu::MenuRects::with_layout_placed`,
/// `pause_menu::PauseScreenCarry::set_defer_occlusion`), whatever the UI
/// layout: on the Items screen, whose confirms leave together with the list
/// under them when a Door is used, and while a closed menu slides off. Cut
/// at rest, the list slid out with the confirm's shape missing from it.
pub fn pause_overlap_cut_late(
    menu: Option<&FieldMenuSession>,
    sub: Option<&FieldMenuSubsession>,
) -> bool {
    matches!(sub, Some(FieldMenuSubsession::Items(_)))
        || menu.and_then(|m| m.outcome()) == Some(FieldMenuOutcome::Closed)
}

/// One pause-menu frame of the window-slide input lock: call once per menu
/// frame, before the root list or the sub-session ticks, and route the pad
/// only when it answers `true` (every host's pause-menu step does). Retail's
/// sub-screens read `_DAT_8007BB80` ahead of the pad and take nothing while
/// a window is sliding ([`legaia_engine_menus::menu_slide_lock`]).
///
/// `menu` `None` (no pause menu) drops the lock's window list.
///
/// REF: FUN_801D6B20 (`0x801D6B90`, the root picker's latch read)
pub fn pause_slide_gate(
    world: &mut World,
    menu: Option<&FieldMenuSession>,
    sub: Option<&FieldMenuSubsession>,
) -> bool {
    let screen = menu.and_then(|m| lock_screen(world, m, sub));
    let delta = legaia_engine_menus::menu_slide_lock::MENU_FRAME_DELTA;
    let coin_row =
        world.system_flag_test(legaia_engine_menus::field_menu::SYSTEM_FLAG_CASINO_COIN_ROW);
    let state = &mut world.menu;
    state.widgets.rewrite_money_box(coin_row);
    stamp_popup(&mut state.widgets, sub);
    let open = state.pause_slide_lock.frame(
        &mut state.widgets,
        state.widget_scripts.as_ref(),
        screen,
        delta,
    );
    if state.widget_scripts.is_some() {
        state
            .pause_list_frame
            .step(screen, sub.and_then(kernel_list_row), open);
    }
    open
}

/// The selected row of the list window the open sub-session hands to the
/// kind-4 list kernel (`FUN_80032A44`), `None` on a screen a picker drives
/// ([`legaia_engine_menus::list_frame`]). Such a list steps its cursor on the
/// frame's own edge word, a frame ahead of the pickers.
pub fn kernel_list_row(sub: &FieldMenuSubsession) -> Option<usize> {
    match sub {
        FieldMenuSubsession::Items(s) => match s.focus {
            PauseItemsFocus::List if s.target_select() => None,
            PauseItemsFocus::List | PauseItemsFocus::ThrowOutList => Some(s.list_cursor()),
            // The destination list keeps the item it was opened from staged.
            PauseItemsFocus::SpecialRoute => s
                .special_use()
                .is_some_and(|u| u.phase == SpecialUsePhase::PickDestination)
                .then(|| s.list_cursor()),
            _ => None,
        },
        FieldMenuSubsession::Spells(s) => match s.phase() {
            SpellMenuPhase::SpellSelect { cursor, .. } => Some(usize::from(*cursor)),
            _ => None,
        },
        FieldMenuSubsession::Equip {
            session,
            picking: false,
            ..
        } => match session.state() {
            EquipState::ItemPicker { cursor, .. } => Some(usize::from(cursor)),
            _ => None,
        },
        _ => None,
    }
}

/// The edge an open sub-session reads this frame: on a kernel list in the
/// retail-faithful pad mode, a confirm or cancel waits for the next frame's
/// handler ([`legaia_engine_menus::list_frame::ListFrame::take_edge`]).
pub(super) fn list_edge(sub: &FieldMenuSubsession, edge: u16, world: &mut World) -> u16 {
    if world.toggles.immediate_pad
        || world.input.screen_immediate()
        || world.menu.widget_scripts.is_none()
        || kernel_list_row(sub).is_none()
    {
        return edge;
    }
    let decide = PadButton::Cross.mask() | PadButton::Circle.mask();
    world.menu.pause_list_frame.take_edge(edge, decide)
}

/// How the Items screen's list window draws this frame.
pub fn items_list_view(world: Option<&World>, s: &PauseItemsSession) -> ListView {
    match s.focus {
        PauseItemsFocus::List if s.target_select() => ListView::default(),
        // The command window's hand stands still while Arrange has the list
        // away (`ori 0x1000` at `0x801D7DBC`).
        PauseItemsFocus::Command if s.arranging() => ListView {
            live: false,
            ..ListView::default()
        },
        PauseItemsFocus::Command | PauseItemsFocus::ThrowOutConfirm => ListView::default(),
        _ => list_view(world, items_screen(s)),
    }
}

/// How the Magic screen's spell list draws this frame.
pub fn spells_list_view(world: Option<&World>, s: &SpellMenuSession) -> ListView {
    match s.phase() {
        SpellMenuPhase::SpellSelect { .. } => list_view(world, spells_screen(s)),
        _ => ListView::default(),
    }
}

/// How the Equip screen's candidate list draws this frame. On the slot browse
/// `live` is whether window 22 draws its second pass: `FUN_801D21C0` skips it
/// while the walker's pass of this frame left a window moving
/// (`0x801D23E0..0x801D23E8`).
pub fn equip_list_view(world: Option<&World>, s: &EquipSession) -> ListView {
    match s.state() {
        EquipState::Done => ListView::default(),
        EquipState::SlotPicker { .. } => ListView {
            live: s.slot_cursor_hidden() || world.is_none_or(|w| w.menu.widgets.slide_latch() == 0),
            ..ListView::default()
        },
        EquipState::ItemPicker { .. } => list_view(world, equip_screen(s)),
    }
}

fn list_view(world: Option<&World>, screen: MenuScreen) -> ListView {
    world.map_or_else(ListView::default, |w| w.menu.pause_list_frame.view(screen))
}

/// Whether the next [`pause_slide_gate`] lets the pad through: the lock has
/// seen the screen the menu stands on, with no window moving or still to open. A driver that
/// presses into the menu (a test, a scripted hand) waits on this rather than
/// on a frame count. Always `true` without the overlay's programs, where the
/// lock is open.
pub fn pause_slide_settled(
    world: &World,
    menu: Option<&FieldMenuSession>,
    sub: Option<&FieldMenuSubsession>,
) -> bool {
    if world.menu.widget_scripts.is_none() {
        return true;
    }
    let screen = menu.and_then(|m| lock_screen(world, m, sub));
    let lock = &world.menu.pause_slide_lock;
    lock.screen() == screen && !lock.opening_later() && world.menu.widgets.slide_latch() == 0
}

/// Whether a host drops the pause menu now: its session has an outcome, and
/// a menu the player backed out of has slid its windows off. Retail's cancel
/// requests sub-screen `0x00`, which closes every window and writes the exit
/// code once the slide latch is back at zero. Without the overlay's programs
/// there is no slide and the outcome is the close.
///
/// REF: FUN_801DD12C (`0x801DD15C..0x801DD19C`)
pub fn pause_menu_finished(world: &World, menu: Option<&FieldMenuSession>) -> bool {
    match menu.and_then(|m| m.outcome()) {
        None => false,
        Some(FieldMenuOutcome::Closed) => pause_slide_settled(world, menu, None),
        Some(_) => true,
    }
}

/// Where the pause menu's draw places each window this frame
/// (`MenuWidgetState::live_origins`): the walker's live origin for a window on
/// the list, the park for a window the screen programs create on the frame
/// the press requests the screen, before its phase 0 has spawned it. `None` - every window on its descriptor rect -
/// with no menu, without the overlay's programs, or on a port-only screen,
/// which runs no program and whose windows are never on the list.
pub fn pause_window_origins<const N: usize>(
    world: &World,
    menu: Option<&FieldMenuSession>,
    sub: Option<&FieldMenuSubsession>,
) -> Option<[Option<(i32, i32)>; N]> {
    let scripts = world.menu.widget_scripts.as_ref()?;
    let screen = lock_screen(world, menu?, sub)?;
    if screen.subscreen == PORT_ONLY_SUBSCREEN {
        return None;
    }
    let lock = &world.menu.pause_slide_lock;
    let pending = lock.screen() != Some(screen);
    let managed = scripts.lock_window_ids::<N>();
    let mut origins = world.menu.widgets.live_origins(&managed, pending)?;
    // A window the screen has yet to open draws nothing. Out of reach of its
    // park, where the window leaving for the same park would lie over it.
    let arranging = screen == MenuScreen::step(0x05, STEP_ARRANGE);
    if !pending && (lock.opening_later() || arranging) {
        for (o, managed) in origins.iter_mut().zip(managed) {
            if managed && o.is_none() {
                *o = Some((NOT_OPENED, NOT_OPENED));
            }
        }
    }
    Some(origins)
}

/// Whether [`pause_window_origins`] stands windows that are not on the list
/// on their parks this frame (`pause_menu::MenuRects::pause_windows_closing`'s
/// `pending`): the press frame, and a screen that waits for the windows it
/// closed before it opens its own (the Door of Wind's list).
pub fn pause_windows_parked(
    world: &World,
    menu: Option<&FieldMenuSession>,
    sub: Option<&FieldMenuSubsession>,
) -> bool {
    world.menu.pause_slide_lock.opening_later()
        || pause_screen_carry(world, menu, sub).is_some_and(|(pending, _)| pending)
}

/// Where a window stands that its screen has not opened yet.
const NOT_OPENED: i32 = -4096;

/// Each closing window's id and live origin.
pub type ClosingWindows = Vec<(usize, (i32, i32))>;

/// What the pause menu's draw carries over from the screen it is leaving
/// (`legaia_engine_ui::pause_menu::PauseScreenCarry`): whether a press has
/// requested a screen whose phase 0 has not run (retail still draws the old
/// screen on that frame - the master tick `FUN_801DC6B4` dispatches a request
/// the frame after it), and each window the list is closing with the live
/// origin the walker has carried it to, as `(pending, closing)`. `None`
/// with no menu or without the overlay's programs.
pub fn pause_screen_carry(
    world: &World,
    menu: Option<&FieldMenuSession>,
    sub: Option<&FieldMenuSubsession>,
) -> Option<(bool, ClosingWindows)> {
    world.menu.widget_scripts.as_ref()?;
    let screen = lock_screen(world, menu?, sub)?;
    if screen.subscreen == PORT_ONLY_SUBSCREEN {
        return None;
    }
    Some((
        world.menu.pause_slide_lock.screen() != Some(screen),
        world.menu.widgets.closing_origins(),
    ))
}

/// Whether the screen `sub` stands on (`None`: the root list) was requested
/// by this frame's press and has not run its phase 0. Retail still draws the
/// screen the press left, with its hand held still, so the new screen's
/// cursors have made no call yet.
pub fn pause_screen_requested(world: &World, sub: Option<&FieldMenuSubsession>) -> bool {
    let screen = sub.map_or(MenuScreen::at(0x01), subsession_screen);
    world.menu.widget_scripts.is_some()
        && screen.subscreen != PORT_ONLY_SUBSCREEN
        && world
            .menu
            .pause_slide_lock
            .screen()
            .is_some_and(|seen| seen.subscreen != screen.subscreen)
}

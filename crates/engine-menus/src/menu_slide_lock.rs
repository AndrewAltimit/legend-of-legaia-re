//! The menu's **window-slide input lock**: every menu-overlay sub-screen
//! reads `_DAT_8007BB80` before it reads the pad, and takes no input while
//! it is non-zero.
//!
//! The protocol, from the sub-screen drivers in PROT 0899:
//!
//! - A handler requests a screen by writing the sub-screen word
//!   `DAT_801E46A4`. The master tick (`FUN_801DC6B4`, `0x801DC950..0x801DC994`)
//!   compares it with the settled copy on the **next** frame, zeroes the
//!   phase word `DAT_801E46AC` and calls the new handler.
//! - Phase 0 of every handler runs its window program through the
//!   window-script VM `FUN_801D6628` and steps to phase 1; it reads no pad.
//!   The root picker `FUN_801D6B20` is the shape: `0x801D6B54..0x801D6B8C`.
//! - Phase 1 loads `_DAT_8007BB80` and skips its input while it is non-zero
//!   (`0x801D6B90..0x801D6B98` in the root picker; `0x801DC334` /
//!   `0x801DC438` in the prize counter; the same load heads every other
//!   handler's input phase).
//! - Every handler ends in the window walker `FUN_80031D00`, whose motion
//!   pass `FUN_80031AE4` rewrites the latch with the number of windows it
//!   moved ([`MenuWidgetState::step_motion`]).
//!
//! A program that creates or closes a window starts a twelve-frame motion,
//! so the latch the next eleven frames read is up and the pad is first read
//! twelve frames after the program ran. Every phase-0 program in the table
//! below closes the open set or creates a window, so after a press that
//! changes the screen the pad is next read thirteen frames on (the request
//! frame, the phase-0 frame, eleven held); a step inside a screen that runs
//! its program on the press itself (the prize counter's Yes / No window) is
//! read twelve frames on.
//!
//! [`MenuSlideLock`] is that rule over the port's screens: the caller names
//! the screen the menu is on ([`MenuScreen`]) once per frame, before the
//! screen ticks; the lock runs the program retail runs on that change
//! against the window list, steps the walker, and answers whether the pad
//! reaches the screen this frame. Without the overlay's programs
//! ([`MenuWidgetScripts`] unresolved) there is no window list and the lock
//! is open.

use crate::menu_widget::{MenuWidgetScripts, MenuWidgetState};
use legaia_engine_vm as vm;

/// The walker's frame delta (`DAT_1F800393`) while the menu runs: the menu
/// family installs a per-mode floor of `1` (`FUN_801DC6B4` among the
/// installers of `DAT_8007B9D8`, docs/subsystems/actor-vm.md), and on
/// hardware that keeps up the adaptive term is `1` too. The field's own
/// cadence (`2` in towns, `3` on the overworld) does not reach the menu.
pub const MENU_FRAME_DELTA: u8 = 1;

/// Where the menu stands, as the lock keys it: the retail sub-screen id
/// (`DAT_801E46A4`) and a step inside it that ran a program of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MenuScreen {
    /// Retail sub-screen id.
    pub subscreen: u8,
    /// `0` for the screen's base step; a non-zero step names one of
    /// [`SUBSCREEN_STEP_PROGRAMS`].
    pub step: u8,
}

impl MenuScreen {
    /// The base step of sub-screen `subscreen`.
    pub const fn at(subscreen: u8) -> Self {
        Self { subscreen, step: 0 }
    }

    /// Step `step` of sub-screen `subscreen`.
    pub const fn step(subscreen: u8, step: u8) -> Self {
        Self { subscreen, step }
    }
}

/// The sub-screen the root picker's cancel (`0x801D6D04`) and the ready
/// check's Yes request: the menu's exit.
pub const SUBSCREEN_EXIT: u8 = 0x00;

/// The programs each sub-screen's phase 0 hands `FUN_801D6628`, in call
/// order, by sub-screen id. Read off each handler's phase-0 arm (the `a0`
/// materialised ahead of the `jal 0x801D6628`).
pub const SUBSCREEN_ENTRY_PROGRAMS: &[(u8, &[u32])] = &[
    // FUN_801DD12C final exit, 0x801DD15C..0x801DD164: phase 0 closes every
    // window and phase 1 waits the latch out (0x801DD17C..0x801DD184) before
    // it writes the exit code.
    (SUBSCREEN_EXIT, &[0x801E_4A78]),
    // FUN_801D6B20 root picker, 0x801D6B54.
    (0x01, &[0x801E_4BC0]),
    // FUN_801D6D38 ready check, 0x801D6D7C.
    (0x03, &[0x801E_4BD4]),
    // FUN_801DD1B8 briefing notice, 0x801DD1F0.
    (0x04, &[0x801E_4BE0]),
    // FUN_801D7C00 Items command, 0x801D7C4C..0x801D7C78.
    (0x05, &[0x801E_4BEC]),
    // FUN_801D7E50 Use list, 0x801D7EC0.
    (0x06, &[0x801E_4C14]),
    // FUN_801D8734 Throw Out list, 0x801D87C0.
    (0x07, &[0x801E_4C70]),
    // FUN_801D7FF8 all-party apply, 0x801D8078.
    (0x09, &[0x801E_4C30]),
    // FUN_801D8308 single-target apply, 0x801D8380.
    (0x0A, &[0x801E_4C48]),
    // FUN_801D8A58 Door of Light, 0x801D8AB0.
    (0x0B, &[0x801E_4CBC]),
    // FUN_801D8B90 Door of Wind, 0x801D8BC8 (`[05][06 13][06 17]`): the tab
    // and the list go first (SUBSCREEN_FOLLOW_PROGRAMS).
    (0x0C, &[0x801E_4CC4]),
    // FUN_801D8D94 Incense, 0x801D8DE4 (the call at 0x801D8EBC).
    (0x0D, &[0x801E_4CE4]),
    // FUN_801D8F10 Magic caster, 0x801D8F44..0x801D8FB4: two programs.
    (0x0E, &[0x801E_4D10, 0x801E_4CF4]),
    // FUN_801D9110 spell list, 0x801D91A0.
    (0x0F, &[0x801E_4D18]),
    // FUN_801D9280 group cast, 0x801D92FC.
    (0x10, &[0x801E_4D38]),
    // FUN_801D9594 single-target cast, 0x801D960C.
    (0x11, &[0x801E_4D60]),
    // FUN_801D98F0 Equip character picker, 0x801D9924..0x801D995C.
    (0x12, &[0x801E_4D88]),
    // FUN_801D99F0 Equip slot browse, 0x801D9ACC.
    (0x13, &[0x801E_4DA0]),
    // FUN_801D9C14 Equip candidate list, 0x801D9D00..0x801D9D3C.
    (0x14, &[0x801E_4DC8]),
    // FUN_801DA2A0 Status, 0x801DA31C..0x801DA360.
    (0x15, &[0x801E_4DEC]),
    // FUN_801DD330 Options = FUN_801DA9F8(0, 9, 0x30, 1), 0x801DAA84.
    (0x17, &[0x801E_4E08]),
    // FUN_801DAE24 card load / FUN_801DAEF4 card save: phase 0 closes every
    // window (0x801DAE74..0x801DAE84 / 0x801DAF54) and phase 1 waits the
    // latch out before the card screen starts.
    (0x18, &[0x801E_4E28]),
    (0x19, &[0x801E_4E30]),
    // FUN_801DC1CC casino prize counter, 0x801DC320..0x801DC674.
    (0x20, &[0x801E_4F18]),
];

/// The program a sub-screen's phase 1 runs once the latch its phase 0 raised
/// is back at zero, ahead of its input phase.
pub const SUBSCREEN_FOLLOW_PROGRAMS: &[(u8, u32)] = &[
    // FUN_801D8B90 phase 1 (0x801D8BFC..0x801D8C24): the destination list,
    // window 11, slides in after the item list has slid out.
    (0x0C, 0x801E_4CD4),
];

/// The program the press that cancels a sub-screen runs, whose motion the
/// sub-screen waits out before it requests the next one.
pub const SUBSCREEN_CANCEL_PROGRAMS: &[(u8, u32)] = &[
    // FUN_801D8B90 (0x801D8CF4..0x801D8D0C `[04 11]`, then phase 5 reads the
    // latch at 0x801D8D44 ahead of the request at 0x801D8D58).
    (0x0C, 0x801E_4CDC),
];

/// The programs the press that uses an item on its confirm screen runs, with
/// the wait of [`SUBSCREEN_CANCEL_PROGRAMS`] behind them.
pub const SUBSCREEN_USE_PROGRAMS: &[(u8, &[u32])] = &[
    // FUN_801D8D94's Yes (0x801D8E58..0x801D8E60, 0x801D8EB4..0x801D8EBC),
    // whose phase 2 reads the latch at 0x801D8ED8. Its No requests the list
    // on the press (0x801D8EE8) and runs nothing.
    (0x0D, &[0x801E_4CEC, 0x801E_4A80]),
];

/// Steps inside a sub-screen that run a program on the press that enters
/// them, and the program the press that leaves them back to the base step
/// runs: `(sub-screen, step, enter, leave)`.
pub const SUBSCREEN_STEP_PROGRAMS: &[(u8, u8, u32, u32)] = &[
    // FUN_801D7C00's Arrange: the list slides out on the confirm
    // (0x801D7DC0) and back in over the sorted bag (0x801D7E10).
    (0x05, STEP_ARRANGE, 0x801E_4C04, 0x801E_4C0C),
    // FUN_801D8734's Yes / No: window 9 slides in over the list
    // (0x801D8878, `[04 13][01 9]`) and back out (0x801D8978 / 0x801D8A24,
    // `[0A 16][01 13][04 9]`).
    (0x07, 1, 0x801E_4C88, 0x801E_4C94),
    // FUN_801D8308's art-learned notice: window 8 (0x801D8560 `[01 8]`,
    // 0x801D85B8 `[04 8]`).
    (0x0A, STEP_NOTICE, 0x801E_4C60, 0x801E_4C68),
    // FUN_801D9280 / FUN_801D9594's spell level notice: window 7
    // (0x801D9460 / 0x801D97CC `[01 7]`, 0x801D94AC / 0x801D9818 `[04 7]`).
    (0x10, STEP_NOTICE, 0x801E_4D50, 0x801E_4D58),
    (0x11, STEP_NOTICE, 0x801E_4D78, 0x801E_4D80),
    // FUN_801DC1CC's Yes / No: window 46 slides in on an affordable row
    // (0x801DC408..0x801DC41C, `[01 46]`) and out on No, cancel or the
    // commit (0x801DC4A0..0x801DC4B0 / 0x801DC66C, `[0A 44][04 46]`).
    (0x20, 1, 0x801E_4F2C, 0x801E_4F34),
    // FUN_801DA9F8's value popup: window 47 slides in on the confirm
    // (0x801DAC04 `[01 47]`). Both ways out set phase 1 (0x801DACE4,
    // 0x801DAD30), which runs the settings screen's program again the frame
    // after: it closes every window but the settings and the tab.
    (0x17, STEP_POPUP, 0x801E_4E20, 0x801E_4E08),
];

/// The step the Items command window stands on while Arrange has its list
/// slid out.
pub const STEP_ARRANGE: u8 = 1;

/// The step an apply screen (`0x0A`, `0x10`, `0x11`) stands on while the
/// notice its use raised is up.
pub const STEP_NOTICE: u8 = 1;

/// The step the Options screen stands on while a row's value popup is up.
pub const STEP_POPUP: u8 = 1;

/// Whether the press that leaves `screen` for its base step runs the leave
/// program a frame late, on a phase of its own that reads no pad.
fn leaves_late(screen: MenuScreen) -> bool {
    screen == MenuScreen::step(0x17, STEP_POPUP)
}

/// The sub-screen program addresses [`MenuWidgetScripts`] resolves for the
/// lock: every program above.
pub fn lock_program_vas() -> impl Iterator<Item = u32> {
    SUBSCREEN_ENTRY_PROGRAMS
        .iter()
        .flat_map(|(_, vas)| vas.iter().copied())
        .chain(
            SUBSCREEN_STEP_PROGRAMS
                .iter()
                .flat_map(|&(_, _, a, b)| [a, b]),
        )
        .chain(SUBSCREEN_FOLLOW_PROGRAMS.iter().map(|&(_, va)| va))
        .chain(SUBSCREEN_CANCEL_PROGRAMS.iter().map(|&(_, va)| va))
        .chain(
            SUBSCREEN_USE_PROGRAMS
                .iter()
                .flat_map(|(_, vas)| vas.iter().copied()),
        )
}

/// The window-slide input lock over one menu front end (module docs).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuSlideLock {
    seen: Option<MenuScreen>,
    /// What the sub-screen runs once the latch is back at zero.
    next: Option<Queued>,
    /// Frames the lock has taken on [`Self::screen`].
    frames: u16,
}

/// A wait on the latch [`MenuSlideLock`] stands in, and what ends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Queued {
    /// [`SUBSCREEN_FOLLOW_PROGRAMS`]: the program, on the frame that reads
    /// the latch clear.
    Follow(u32),
    /// [`SUBSCREEN_CANCEL_PROGRAMS`] and [`SUBSCREEN_USE_PROGRAMS`]: the
    /// request, which the master tick
    /// dispatches the frame after.
    Request,
    /// The requested screen's phase 0.
    Enter,
}

impl MenuSlideLock {
    /// The screen the lock last saw.
    pub fn screen(&self) -> Option<MenuScreen> {
        self.seen
    }

    /// Frames the lock has taken on the screen it last saw, the one that
    /// ran its phase 0 included.
    pub fn frames(&self) -> u16 {
        self.frames
    }

    /// Forget the screen (the menu closed); the next screen named is a
    /// fresh open.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Whether the screen has windows still to open: none of them is on the
    /// window list yet.
    pub fn opening_later(&self) -> bool {
        self.next.is_some()
    }

    /// One menu frame, called before the screen ticks with the screen the
    /// menu is on. Returns whether the pad reaches the screen this frame.
    ///
    /// - A new sub-screen is its phase-0 frame: its entry programs run, the
    ///   pad is withheld, and the walker takes its first pass.
    /// - A new step inside the same sub-screen belongs to the previous
    ///   frame's press ([`Self::step_inside`]): one a driver did not hand over
    ///   there is caught up first, then this frame reads the latch as usual.
    /// - Otherwise the pad reaches the screen when the latch the previous
    ///   pass left is zero; the walker then takes this frame's pass.
    ///
    /// `screen` `None` (no menu) drops the window list on the way out.
    pub fn frame(
        &mut self,
        widgets: &mut MenuWidgetState,
        scripts: Option<&MenuWidgetScripts>,
        screen: Option<MenuScreen>,
        frame_delta: u8,
    ) -> bool {
        let Some(scripts) = scripts else {
            self.seen = screen;
            return true;
        };
        let Some(now) = screen else {
            self.next = None;
            if self.seen.take().is_some() {
                widgets.reset();
            }
            return true;
        };
        let before = self.seen.replace(now);
        self.frames = match before {
            Some(b) if b == now => self.frames.saturating_add(1),
            _ => 1,
        };
        if before == Some(now) {
            let mut open = widgets.slide_latch() == 0;
            if open && let Some(next) = self.next.take() {
                open = false;
                match next {
                    Queued::Follow(va) => run(widgets, scripts, va),
                    Queued::Request => self.next = Some(Queued::Enter),
                    Queued::Enter => self.enter(widgets, scripts, now.subscreen),
                }
            }
            widgets.step_motion(frame_delta);
            return open;
        }
        self.next = None;
        match before {
            Some(b) if b.subscreen == now.subscreen => {
                // A step a driver did not hand over on its press's frame
                // ([`Self::step_inside`]): catch that frame up first.
                self.seen = Some(b);
                self.step_inside(widgets, scripts, now, frame_delta);
                self.frame(widgets, Some(scripts), Some(now), frame_delta)
            }
            _ => {
                if before.is_none() {
                    widgets.reset();
                }
                // A cancel's own program ran on the press, last frame.
                if now.subscreen == CANCEL_TO
                    && let Some(va) =
                        before.and_then(|b| by_screen(SUBSCREEN_CANCEL_PROGRAMS, b.subscreen))
                {
                    run(widgets, scripts, va);
                    widgets.step_motion(frame_delta);
                    self.next = Some(Queued::Request);
                    widgets.step_motion(frame_delta);
                    return false;
                }
                if entry_programs(now.subscreen).is_empty() {
                    // A screen with no retail program (a port-only screen)
                    // has no phase 0 to wait out.
                    let open = widgets.slide_latch() == 0;
                    widgets.step_motion(frame_delta);
                    return open;
                }
                self.enter(widgets, scripts, now.subscreen);
                widgets.step_motion(frame_delta);
                false
            }
        }
    }

    /// Whether `now` is another step of the sub-screen the lock stands on.
    pub fn steps_inside(&self, now: MenuScreen) -> bool {
        self.seen
            .is_some_and(|b| b.subscreen == now.subscreen && b != now)
    }

    /// The rest of a press's frame that moved the sub-screen to the step
    /// `now`: the step's program and the walker's pass over it. A step left
    /// late ([`leaves_late`]) queues its program for the next frame, so its
    /// window still stands on this one.
    pub fn step_inside(
        &mut self,
        widgets: &mut MenuWidgetState,
        scripts: &MenuWidgetScripts,
        now: MenuScreen,
        frame_delta: u8,
    ) {
        let Some(b) = self.seen.replace(now) else {
            return;
        };
        self.frames = 0;
        let va = if now.step == 0 {
            step_program(b, false)
        } else {
            step_program(now, true)
        };
        if now.step == 0 && leaves_late(b) {
            self.next = va.map(Queued::Follow);
        } else if let Some(va) = va {
            run(widgets, scripts, va);
            widgets.step_motion(frame_delta);
        }
    }

    /// The rest of the frame whose press used a Door: its handler runs the
    /// exit's program itself, on the press, and waits the latch out in its
    /// own next phase, where a cancel on the root list requests the exit
    /// screen and closes the windows a frame later.
    ///
    /// REF: FUN_801D8A58 (`0x801D8B14..0x801D8B3C`), FUN_801D8B90
    /// (`0x801D8CD8..0x801D8CF0`)
    pub fn exit_on_press(
        &mut self,
        widgets: &mut MenuWidgetState,
        scripts: &MenuWidgetScripts,
        frame_delta: u8,
    ) {
        self.seen = Some(MenuScreen::at(SUBSCREEN_EXIT));
        self.frames = 0;
        self.enter(widgets, scripts, SUBSCREEN_EXIT);
        widgets.step_motion(frame_delta);
    }

    /// The rest of the frame whose press used an item on its confirm screen
    /// and went on to `now`: the confirm's own programs run on the press
    /// ([`SUBSCREEN_USE_PROGRAMS`]), and `now` opens once they have landed. A
    /// confirm with none changes nothing here.
    ///
    /// REF: FUN_801D8D94
    pub fn use_on_press(
        &mut self,
        widgets: &mut MenuWidgetState,
        scripts: &MenuWidgetScripts,
        now: MenuScreen,
        frame_delta: u8,
    ) {
        let programs = self.seen.and_then(|b| {
            let mut table = SUBSCREEN_USE_PROGRAMS.iter();
            table.find(|(id, _)| *id == b.subscreen)
        });
        let Some((_, programs)) = programs else {
            return;
        };
        self.seen = Some(now);
        self.frames = 0;
        for &va in *programs {
            run(widgets, scripts, va);
        }
        self.next = Some(Queued::Request);
        widgets.step_motion(frame_delta);
    }

    /// `subscreen`'s phase 0.
    fn enter(&mut self, widgets: &mut MenuWidgetState, scripts: &MenuWidgetScripts, subscreen: u8) {
        // The Throw Out list is the Use list's window under its own id: phase
        // 0 of FUN_801D8734 renames 15 to 16 (0x801D8794..0x801D87AC) ahead of
        // its program, whose `[0A 16]` then finds it in place, and the cancel
        // renames it back (0x801D8844..0x801D885C). Neither list slides.
        match subscreen {
            0x07 => widgets.rename(USE_LIST_WINDOW, THROW_OUT_LIST_WINDOW),
            0x05 => widgets.rename(THROW_OUT_LIST_WINDOW, USE_LIST_WINDOW),
            _ => {}
        }
        for &va in entry_programs(subscreen) {
            run(widgets, scripts, va);
        }
        self.next = by_screen(SUBSCREEN_FOLLOW_PROGRAMS, subscreen).map(Queued::Follow);
    }
}

/// The bag list's window on the Use list and the command window, and on the
/// Throw Out list.
const USE_LIST_WINDOW: u8 = 15;
const THROW_OUT_LIST_WINDOW: u8 = 16;

/// The sub-screen every [`SUBSCREEN_CANCEL_PROGRAMS`] cancel requests: the
/// Use list.
const CANCEL_TO: u8 = 0x06;

fn by_screen(table: &[(u8, u32)], subscreen: u8) -> Option<u32> {
    table
        .iter()
        .find(|(id, _)| *id == subscreen)
        .map(|&(_, va)| va)
}

fn entry_programs(subscreen: u8) -> &'static [u32] {
    SUBSCREEN_ENTRY_PROGRAMS
        .iter()
        .find(|(id, _)| *id == subscreen)
        .map(|(_, vas)| *vas)
        .unwrap_or(&[])
}

fn step_program(screen: MenuScreen, enter: bool) -> Option<u32> {
    SUBSCREEN_STEP_PROGRAMS
        .iter()
        .find(|&&(id, step, _, _)| id == screen.subscreen && step == screen.step)
        .map(|&(_, _, a, b)| if enter { a } else { b })
}

fn run(widgets: &mut MenuWidgetState, scripts: &MenuWidgetScripts, va: u32) {
    if let Some(bytes) = scripts.program(va) {
        let _ = vm::run(widgets, bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_widget::WidgetDescriptor;

    /// Hand-authored programs (not disc bytes) at the root picker's and the
    /// prize counter's addresses: close all, then open one window.
    fn scripts() -> MenuWidgetScripts {
        let open = |id: u8| vec![0x05, 0, 0, 0, 0x01, id, 0, 0, 0, 0, 0, 0];
        MenuWidgetScripts {
            shop_open: Vec::new(),
            shop_sell_away: Vec::new(),
            programs: Vec::new(),
            lock_programs: vec![
                (0x801E_4A78, vec![0x05, 0, 0, 0, 0, 0, 0, 0]),
                (0x801E_4BC0, open(50)),
                (0x801E_4F18, open(43)),
                (0x801E_4F2C, vec![0x01, 46, 0, 0, 0, 0, 0, 0]),
                (0x801E_4F34, vec![0x04, 46, 0, 0, 0, 0, 0, 0]),
                (0x801E_4C14, open(15)),
                (0x801E_4CC4, vec![0x05, 0, 0, 0, 0, 0, 0, 0]),
                (0x801E_4CEC, vec![0x05, 0, 0, 0, 0, 0, 0, 0]),
                (0x801E_4A80, vec![0x05, 0, 0, 0, 0, 0, 0, 0]),
                (0x801E_4CD4, vec![0x01, 11, 0, 0, 0, 0, 0, 0]),
                (0x801E_4CDC, vec![0x04, 11, 0, 0, 0, 0, 0, 0]),
            ],
        }
    }

    fn widgets() -> MenuWidgetState {
        let mut w = MenuWidgetState::default();
        w.set_descriptors(
            (0..52)
                .map(|i| WidgetDescriptor {
                    home: vm::Position::new(40, 40 + i),
                    size: (64, 32),
                    park_edge: (i % 8) as u8,
                    kind: 0,
                })
                .collect(),
        );
        w
    }

    fn frames(
        lock: &mut MenuSlideLock,
        w: &mut MenuWidgetState,
        s: &MenuWidgetScripts,
        screen: MenuScreen,
        n: usize,
    ) -> Vec<bool> {
        (0..n)
            .map(|_| lock.frame(w, Some(s), Some(screen), 1))
            .collect()
    }

    #[test]
    fn a_new_screen_takes_the_pad_twelve_frames_after_its_first() {
        let (mut lock, mut w, s) = (MenuSlideLock::default(), widgets(), scripts());
        let open = frames(&mut lock, &mut w, &s, MenuScreen::at(0x01), 14);
        // Phase 0, then eleven frames reading a raised latch.
        assert_eq!(open.iter().position(|&o| o), Some(12), "{open:?}");
        assert!(open[12..].iter().all(|&o| o));
    }

    /// The exit closes every window and has the last one off the list twelve
    /// frames on.
    #[test]
    fn the_exit_slides_the_windows_out() {
        let (mut lock, mut w, mut s) = (MenuSlideLock::default(), widgets(), scripts());
        s.lock_programs
            .push((0x801E_4A78, vec![0x05, 0, 0, 0, 0, 0, 0, 0]));
        frames(&mut lock, &mut w, &s, MenuScreen::at(0x01), 20);
        let exit = MenuScreen::at(SUBSCREEN_EXIT);
        assert!(!lock.frame(&mut w, Some(&s), Some(exit), 1));
        assert_eq!(w.closing_origins().len(), 1);
        let mut n = 1;
        while w.slide_latch() != 0 {
            assert!(!lock.frame(&mut w, Some(&s), Some(exit), 1));
            n += 1;
        }
        assert_eq!((n, lock.frames()), (12, 12));
        assert!(w.closing_origins().is_empty());
    }

    #[test]
    fn a_step_inside_a_screen_reads_the_pad_twelve_frames_after_its_press() {
        let (mut lock, mut w, s) = (MenuSlideLock::default(), widgets(), scripts());
        frames(&mut lock, &mut w, &s, MenuScreen::at(0x20), 20);
        let open = frames(&mut lock, &mut w, &s, MenuScreen::step(0x20, 1), 13);
        assert_eq!(open.iter().position(|&o| o), Some(11), "{open:?}");
        // Leaving the step closes window 46: the same wait.
        let open = frames(&mut lock, &mut w, &s, MenuScreen::at(0x20), 13);
        assert_eq!(open.iter().position(|&o| o), Some(11), "{open:?}");
    }

    /// An Incense's confirm starts to close on the frame of its press; another
    /// screen's press is left to the next frame.
    #[test]
    fn a_used_incense_closes_its_confirm_on_the_press() {
        let (mut lock, mut w, s) = (MenuSlideLock::default(), widgets(), scripts());
        frames(&mut lock, &mut w, &s, MenuScreen::at(0x20), 20);
        lock.use_on_press(&mut w, &s, MenuScreen::at(SUBSCREEN_EXIT), 1);
        assert_eq!(w.slide_latch(), 0, "no use program");

        let (mut lock, mut w) = (MenuSlideLock::default(), widgets());
        frames(&mut lock, &mut w, &s, MenuScreen::at(0x01), 20);
        lock.seen = Some(MenuScreen::at(0x0D));
        lock.use_on_press(&mut w, &s, MenuScreen::at(SUBSCREEN_EXIT), 1);
        assert_ne!(w.slide_latch(), 0, "on its way out");
    }

    /// The press's own frame already draws the step's window one pass on its
    /// way, and the pad comes back on the same frame as before.
    #[test]
    fn a_step_handed_over_on_its_press_moves_that_frame() {
        let (mut lock, mut w, s) = (MenuSlideLock::default(), widgets(), scripts());
        frames(&mut lock, &mut w, &s, MenuScreen::at(0x20), 20);
        let now = MenuScreen::step(0x20, 1);
        assert!(lock.steps_inside(now));
        lock.step_inside(&mut w, &s, now, 1);
        assert!(!lock.steps_inside(now), "taken once");
        assert_ne!(w.slide_latch(), 0, "on its way");
        let open = frames(&mut lock, &mut w, &s, now, 13);
        assert_eq!(open.iter().position(|&o| o), Some(11), "{open:?}");
    }

    /// The notice a cast raises slides in over the target screen and out
    /// again, and the screen reads no pad meanwhile.
    #[test]
    fn a_notice_slides_in_and_out_over_its_apply_screen() {
        let (mut lock, mut w, mut s) = (MenuSlideLock::default(), widgets(), scripts());
        s.lock_programs.extend([
            (0x801E_4D60, vec![0x05, 0, 0, 0, 0x01, 13, 0, 0, 0, 0, 0, 0]),
            (0x801E_4D78, vec![0x01, 7, 0, 0, 0, 0, 0, 0]),
            (0x801E_4D80, vec![0x04, 7, 0, 0, 0, 0, 0, 0]),
        ]);
        frames(&mut lock, &mut w, &s, MenuScreen::at(0x11), 20);
        let up = MenuScreen::step(0x11, STEP_NOTICE);
        let open = frames(&mut lock, &mut w, &s, up, 13);
        assert_eq!(open.iter().position(|&o| o), Some(11), "{open:?}");
        assert!(w.closing_origins().is_empty());
        let open = frames(&mut lock, &mut w, &s, MenuScreen::at(0x11), 4);
        assert!(open.iter().all(|&o| !o));
        assert_eq!(
            w.closing_origins().iter().map(|c| c.0).collect::<Vec<_>>(),
            [7]
        );
        frames(&mut lock, &mut w, &s, MenuScreen::at(0x11), 9);
        assert!(w.closing_origins().is_empty());
    }

    /// The Door of Wind's list slides in once the item list has slid out, and
    /// the item list comes back once it has.
    #[test]
    fn the_destination_list_waits_for_the_item_list_to_leave() {
        let (mut lock, mut w, s) = (MenuSlideLock::default(), widgets(), scripts());
        frames(&mut lock, &mut w, &s, MenuScreen::at(0x06), 20);
        let mut run = |sub: u8, n: usize| -> Vec<(bool, bool, bool)> {
            (0..n)
                .map(|_| {
                    let pad = lock.frame(&mut w, Some(&s), Some(MenuScreen::at(sub)), 1);
                    let o = w.live_origins(&[false; 64], false).expect("descriptors");
                    (pad, o[15].is_some(), o[11].is_some())
                })
                .collect()
        };
        for (sub, leaving) in [(0x0C, 15), (0x06, 11)] {
            let f = run(sub, 40);
            let opened = f
                .iter()
                .position(|&(_, items, wind)| if leaving == 15 { wind } else { items })
                .expect("the new list opens");
            let pad = f.iter().position(|&(p, _, _)| p).expect("the pad returns");
            assert!((12..=14).contains(&opened), "{leaving}: {f:?}");
            assert_eq!(pad, opened + 12, "{f:?}");
            assert!(f.iter().all(|&(_, items, wind)| !(items && wind)));
        }
    }

    /// A used Door closes the windows on its own press, a frame ahead of a
    /// cancel, which asks for the exit screen and closes them on the next.
    #[test]
    fn a_used_door_starts_the_close_on_its_press() {
        let (mut lock, mut w, s) = (MenuSlideLock::default(), widgets(), scripts());
        frames(&mut lock, &mut w, &s, MenuScreen::at(0x06), 20);
        assert!(w.closing_origins().is_empty());
        lock.exit_on_press(&mut w, &s, 1);
        assert_eq!(lock.screen(), Some(MenuScreen::at(SUBSCREEN_EXIT)));
        let leaving: Vec<_> = w.closing_origins().iter().map(|c| c.0).collect();
        assert_eq!(leaving, [15], "on its way already");
        // The exit screen that follows is the one already running.
        let mut n = 0;
        while !lock.frame(&mut w, Some(&s), Some(MenuScreen::at(SUBSCREEN_EXIT)), 1) {
            n += 1;
            assert!(n < 40);
        }
        assert!(
            w.closing_origins().is_empty(),
            "all off when the pad returns"
        );
    }

    #[test]
    fn without_the_overlay_the_lock_is_open() {
        let (mut lock, mut w) = (MenuSlideLock::default(), widgets());
        assert!(lock.frame(&mut w, None, Some(MenuScreen::at(0x01)), 1));
        assert!(lock.frame(&mut w, None, Some(MenuScreen::at(0x05)), 1));
    }

    #[test]
    fn closing_the_menu_drops_the_window_list() {
        let (mut lock, mut w, s) = (MenuSlideLock::default(), widgets(), scripts());
        frames(&mut lock, &mut w, &s, MenuScreen::at(0x01), 3);
        assert!(w.any_open());
        assert!(lock.frame(&mut w, Some(&s), None, 1));
        assert!(!w.any_open());
        assert_eq!(lock.screen(), None);
    }
}

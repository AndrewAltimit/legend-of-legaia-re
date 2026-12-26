//! The window-slide input lock over the pause menu's screens (PROT 0899),
//! live: every handler the master tick's table (`0x801E4F40`) holds for a
//! screen `MenuSlideLock` knows runs with the real window VM `FUN_801D6628`
//! and the real motion pass `FUN_80031AE4` beneath it, one call a frame, the
//! cancel button pressed on every frame.
//!
//! A frame on which retail takes the press shows as a cue, a new screen id or
//! a new outer state. The port's lock must answer "the pad reaches the screen"
//! on exactly that frame. The cancel is then followed from screen to screen
//! until the menu ends, so the way out is compared as well as the way in, and
//! so is the latch every frame leaves.
//!
//! The draw half of the window walker is not run (its cost and output have
//! their own differentials); a node whose close completed is destroyed after
//! the motion pass, as the draw walker does. The list kernel `FUN_80032A44` is
//! part of that draw. What it does with a cancel is stood in for: while the
//! result word `0x8007BB94` is `1` (the list is live) it writes `3` and
//! enqueues the cue (`0x80032D5C..0x80032DD0`), and the next frame's handler
//! acts on it.

use crate::common::{disc, scus_cpu};
use legaia_engine_menus::menu_slide_lock::{
    MENU_FRAME_DELTA, MenuScreen, MenuSlideLock, SUBSCREEN_ENTRY_PROGRAMS,
};
use legaia_engine_menus::menu_widget::{MenuWidgetScripts, MenuWidgetState, ScreenBox};
use psx_retail_exec::{A1, Cpu, Stop, V0};
use std::cell::Cell;
use std::rc::Rc;

const OVERLAY_BASE: u32 = 0x801C_E818;
const HANDLERS: u32 = 0x801E_4F40;
const MOTION: u32 = 0x8003_1AE4;
const DESTROY: u32 = 0x8003_19A8;
const WINDOW_TICK: u32 = 0x8003_1D00;
const ALLOC: u32 = 0x8001_7888;
const FREE: u32 = 0x8001_7B94;
const CONTENT: u32 = 0x8003_0628;
const PEN: u32 = 0x8003_C110;
const CUE: u32 = 0x8003_5BD0;
const CUE_88: u32 = 0x8004_2310;
const NAV_CUE: u32 = 0x8003_5B50;
const CARD: u32 = 0x801D_D35C;

const HEAP: u32 = 0x8015_0000;
const HEAD: u32 = 0x8007_B460;
const LATCH: u32 = 0x8007_BB80;
const FRAME_DELTA: u32 = 0x1F80_0393;
const SCREEN_BOX: u32 = 0x1F80_0388;
const SCREEN: u32 = 0x801E_46A4;
const STEP: u32 = 0x801E_46AC;
const OUTER: u32 = 0x8007_B43C;
const EDGE: u32 = 0x8007_B874;
const LIST_RESULT: u32 = 0x8007_BB94;
const CONFIRM_MASK: u32 = 0x8008_46D0;
const CANCEL_MASK: u32 = 0x8008_46D4;
const LIST_CONFIRM_MASK: u32 = 0x801E_F0F0;
const LIST_CANCEL_MASK: u32 = 0x801E_F0F4;
const PARTY_COUNT: u32 = 0x8008_4594;

const STAGED_ID: u32 = 0x801E_46B0;
/// The staged item id or bag slot, `0x8007BB88`.
const STAGED: u32 = 0x8007_BB88;
/// First and past-the-last bag slot the bag helpers walk.
const BAG_WINDOW: u32 = 0x8007_B5EA;
const BAG: u32 = 0x8008_5958;
const GOLD: u32 = 0x8008_459C;

const CANCEL: u32 = 0x20;
const WEAPON: u32 = 0x22;
const USE_LIST: u8 = 0x06;
const DOOR_OF_WIND: u8 = 0x0C;
/// The card load and card save screens read no pad: past the latch they step
/// on by themselves (phase `1` to `2`).
const CARD_SCREENS: [u8; 2] = [0x18, 0x19];

struct Rig {
    cpu: Cpu,
    /// Calls that answer a press: the cues, and the card op the two card
    /// screens start in place of one.
    answers: Rc<Cell<u32>>,
    port: MenuWidgetState,
    lock: MenuSlideLock,
    scripts: MenuWidgetScripts,
}

/// What a handler's frame left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Frame {
    latch: u32,
    took_pad: bool,
    screen: u32,
}

fn rig() -> Option<Rig> {
    let (mut cpu, d) = (scus_cpu()?, disc()?);
    let overlay = d.read_entry_footprint(899).expect("PROT 0899");
    cpu.mem.load(OVERLAY_BASE, &overlay);
    let next = Cell::new(HEAP);
    cpu.hook(ALLOC, move |r, m| {
        let size = (r.r[A1] + 3) & !3;
        let at = next.get();
        for i in (0..size).step_by(4) {
            m.wr32(at + i, 0);
        }
        next.set(at + size);
        r.r[V0] = at;
    });
    for va in [FREE, CONTENT, PEN, WINDOW_TICK] {
        cpu.stub(va, 0);
    }
    let answers = Rc::new(Cell::new(0));
    for va in [CUE, CUE_88, NAV_CUE, CARD] {
        let a = answers.clone();
        cpu.hook(va, move |r, _| {
            a.set(a.get() + 1);
            r.r[V0] = 0;
        });
    }
    for (a, v) in [
        (CONFIRM_MASK, 0x40),
        (CANCEL_MASK, CANCEL),
        (LIST_CONFIRM_MASK, 0x40),
        (LIST_CANCEL_MASK, CANCEL),
        (PARTY_COUNT, 3),
    ] {
        cpu.mem.wr32(a, v);
    }
    for i in 0..3 {
        cpu.mem.wr8(PARTY_COUNT + 4 + i, i as u8);
    }
    let b = ScreenBox::default();
    for (i, v) in [b.left, b.top, b.right, b.bottom].into_iter().enumerate() {
        cpu.mem.wr16(SCREEN_BOX + 2 * i as u32, v);
    }
    cpu.mem.wr8(FRAME_DELTA, MENU_FRAME_DELTA);
    let mut port = MenuWidgetState::default();
    port.set_defaults_from_table(
        &legaia_game_tables::menu_windows::parse(&overlay).expect("window table"),
    );
    port.screen = b;
    let scripts = MenuWidgetScripts::resolve_from_overlay(&overlay).expect("programs");
    Some(Rig {
        cpu,
        answers,
        port,
        lock: MenuSlideLock::default(),
        scripts,
    })
}

impl Rig {
    /// The master tick's dispatch (`0x801DC958..0x801DC994`) and the walker's
    /// motion pass, with `edge` on the pad.
    fn retail(&mut self, screen: u8, edge: u32) -> Frame {
        let m = &mut self.cpu.mem;
        m.wr32(EDGE, edge);
        let handler = m.rd32(HANDLERS + 4 * u32::from(screen));
        let outer = m.rd32(OUTER);
        self.answers.set(0);
        assert_eq!(
            self.cpu.call(handler, &[edge]),
            Stop::Returned,
            "{screen:#x}"
        );
        assert_eq!(self.cpu.call(MOTION, &[]), Stop::Returned);
        let m = &mut self.cpu.mem;
        if edge != 0 && m.rd32(LIST_RESULT) == 1 {
            m.wr32(LIST_RESULT, 3);
            self.answers.set(self.answers.get() + 1);
        }
        let head = m.rd32(HEAD);
        let mut gone = Vec::new();
        if head != 0 {
            let mut n = m.rd32(head);
            while n != head {
                if m.rd16(n + 0x20) as i16 == -2 {
                    gone.push(u32::from(m.rd16(n + 8)));
                }
                n = m.rd32(n);
            }
        }
        for id in gone {
            assert_eq!(self.cpu.call(DESTROY, &[id]), Stop::Returned);
        }
        let m = &mut self.cpu.mem;
        let now = m.rd32(SCREEN);
        Frame {
            latch: m.rd32(LATCH),
            took_pad: self.answers.get() > 0
                || now != u32::from(screen)
                || m.rd32(OUTER) != outer
                || (CARD_SCREENS.contains(&screen) && m.rd32(STEP) >= 2),
            screen: now,
        }
    }

    fn request(&mut self, screen: u8) {
        self.cpu.mem.wr32(SCREEN, u32::from(screen));
        self.cpu.mem.wr32(STEP, 0);
    }

    fn port(&mut self, screen: u8) -> bool {
        self.lock.frame(
            &mut self.port,
            Some(&self.scripts),
            Some(MenuScreen::at(screen)),
            MENU_FRAME_DELTA,
        )
    }
}

#[test]
fn every_pause_screen_takes_the_pad_on_the_frame_retail_takes_it() {
    // The routines whose busy arm this test takes; the walker and the VM have
    // `window_vm`.
    differential!(
        prot(899, 0x801D_6B20),
        prot(899, 0x801D_7C00),
        prot(899, 0x801D_7E50),
        prot(899, 0x801D_7FF8),
        prot(899, 0x801D_8308),
        prot(899, 0x801D_8734),
        prot(899, 0x801D_8A58),
        prot(899, 0x801D_8B90),
        prot(899, 0x801D_8D94),
        prot(899, 0x801D_8F10),
        prot(899, 0x801D_9110),
        prot(899, 0x801D_9280),
        prot(899, 0x801D_9594),
        prot(899, 0x801D_99F0),
        prot(899, 0x801D_9C14),
        prot(899, 0x801D_A2A0),
        prot(899, 0x801D_D330),
        prot(899, 0x801D_C1CC)
    );
    if rig().is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    }
    let (mut takes, mut ends) = (0u32, 0u32);
    for &(first, _) in SUBSCREEN_ENTRY_PROGRAMS {
        let mut r = rig().expect("disc");
        let mut current = first;
        if first != 0x01 {
            // The root picker's windows home, the pad quiet: where a press
            // that opens a screen finds the menu.
            r.request(0x01);
            for f in 0..16 {
                let retail = r.retail(0x01, 0);
                r.port(0x01);
                assert_eq!(retail.latch, r.port.slide_latch(), "root frame {f}");
            }
        }
        r.request(first);
        // Set from the press a screen takes to the screen that follows it: a
        // kernel list's handler acts on it a frame late, and Door of Wind
        // slides its list out first.
        let mut leaving = false;
        for f in 0..200 {
            let what = format!("from {first:#04x}, frame {f} on {current:#04x}");
            let sliding_out = current == DOOR_OF_WIND && r.cpu.mem.rd32(STEP) == 5;
            let retail = r.retail(current, CANCEL);
            let open = r.port(if sliding_out { USE_LIST } else { current });
            if !leaving {
                assert_eq!(retail.took_pad, open, "{what}: the pad");
                takes += u32::from(open);
                leaving = open;
            }
            // The port runs Door of Wind's closing program with the frame
            // after the one retail runs it on, and catches the pass up there.
            let caught_up_next =
                current == DOOR_OF_WIND && !sliding_out && r.cpu.mem.rd32(STEP) == 5;
            if !caught_up_next {
                assert_eq!(retail.latch, r.port.slide_latch(), "{what}: the latch");
            }
            if retail.screen != u32::from(current) {
                current = retail.screen as u8;
                r.request(current);
                leaving = false;
            } else if leaving && (current == 0 || CARD_SCREENS.contains(&current)) {
                ends += 1;
                break;
            }
        }
    }
    assert_eq!(ends as usize, SUBSCREEN_ENTRY_PROGRAMS.len());
    assert!(takes > 60, "{takes}");
}

/// The shop's six screens from the screen a press opens each from: the frame
/// `ShopSlides` lets the pad through is the one retail's handler takes it on,
/// and the latch stands exactly while a window of the port's set moves.
#[test]
fn every_shop_screen_takes_the_pad_on_the_frame_retail_takes_it() {
    use legaia_engine_menus::shop::{ShopScreenPhase as P, ShopSlides, shop_screen_windows};
    differential!(
        prot(899, 0x801D_AFD4),
        prot(899, 0x801D_B21C),
        prot(899, 0x801D_B380),
        prot(899, 0x801D_B7F4),
        prot(899, 0x801D_BC5C),
        prot(899, 0x801D_BD94)
    );
    if rig().is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    }
    const ROOT: (u8, P) = (0x1A, P::Root);
    const BUY: (u8, P) = (0x1B, P::BuyList);
    const SELL: (u8, P) = (0x1E, P::SellList);
    let paths: [&[(u8, P)]; 6] = [
        &[ROOT],
        &[ROOT, BUY],
        &[ROOT, BUY, (0x1C, P::BuyRecipient)],
        &[ROOT, BUY, (0x1D, P::BuyQuantity)],
        &[ROOT, SELL],
        &[ROOT, SELL, (0x1F, P::SellQuantity)],
    ];
    for path in paths {
        let mut r = rig().expect("disc");
        let mut port = ShopSlides::default();
        for (i, &(screen, phase)) in path.iter().enumerate() {
            let last = i + 1 == path.len();
            let edge = if last { CANCEL } else { 0 };
            let windows = shop_screen_windows(phase, false);
            r.request(screen);
            // What the list ahead of a stepper stages: a priced weapon, one
            // stack of it in the bag's first slot, and gold to buy it with.
            // The buy screens hold the item, the sell stepper the bag slot.
            r.cpu.mem.wr32(STAGED_ID, WEAPON);
            r.cpu
                .mem
                .wr32(STAGED, if screen < 0x1E { WEAPON } else { 0 });
            r.cpu.mem.wr16(BAG_WINDOW, 0);
            r.cpu.mem.wr16(BAG_WINDOW + 2, 0x100);
            r.cpu.mem.wr16(BAG, 0x0500 | WEAPON as u16);
            r.cpu.mem.wr32(GOLD, 100_000);
            let mut took = None;
            for f in 0..20 {
                let what = format!("{path:x?}: frame {f} on {screen:#04x}");
                // The gate reads what the last frame's pass left.
                let open = f > 0 && port.home_ticks() >= 1;
                port.tick(&windows);
                let retail = r.retail(screen, edge);
                if last {
                    assert_eq!(retail.took_pad, open, "{what}: the pad");
                }
                if retail.took_pad {
                    took = Some(f);
                    break;
                }
                assert_eq!(retail.latch == 0, port.settled(), "{what}: the latch");
            }
            assert_eq!(took, last.then_some(12), "{path:x?}: {screen:#04x}");
        }
    }
}

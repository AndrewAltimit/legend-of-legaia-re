//! Disc-gated: rebound keys and controller buttons work on every screen that
//! reads the pad, and the ones they replaced no longer do.
//!
//! One journey each through the title into Continue, the naming grid, a shop
//! and the casino's coin counter, pressed on the default keys, on a table
//! with every button on another key, and on a controller with its face
//! buttons turned round. All go through the window's own handlers
//! (`handle_key`, the controller poll), and the screens must step alike.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::gamepad::ButtonSpace;
use legaia_engine_system::input::PadButton::{self, *};
use std::time::Duration;

/// The buttons the journeys press: the default key, the rebound key (as the
/// binding table and as `KeyboardEvent.code` spell it), the controller button
/// that drives it after the rebind.
const CONTROLS: [(PadButton, &str, &str, usize); 7] = [
    (Up, "Up", "O", 12),
    (Down, "Down", "L", 13),
    (Left, "Left", "K", 14),
    (Right, "Right", "U", 15),
    (Cross, "Z", "G", 1),
    (Circle, "S", "H", 0),
    (Start, "Enter", "P", 8),
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hands {
    /// The default keys on the default table.
    Default,
    /// The new keys on the rebound table.
    Rebound,
    /// The default keys on the rebound table: nobody presses anything.
    Replaced,
    /// The turned-round controller on its rebound table.
    Controller,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Journey {
    TitleAndContinue,
    Naming,
    Shop,
    CoinCounter,
}

/// What is pressed when, 5 ticks a press.
fn script(j: Journey) -> Vec<(u32, PadButton)> {
    let presses: &[PadButton] = match j {
        // The card, Continue, over the ports, out, New Game, its rules
        // screen, back.
        Journey::TitleAndContinue => &[
            Start, Down, Cross, Down, Up, Circle, Up, Cross, Down, Right, Left, Circle,
        ],
        // Off End, a letter, a step, another, one taken back, End.
        Journey::Naming => &[
            Up, Left, Cross, Right, Down, Cross, Circle, Start, Left, Cross,
        ],
        // Buy, a row, its count, taken back, out.
        Journey::Shop => &[
            Cross, Down, Cross, Up, Down, Circle, Circle, Down, Up, Circle,
        ],
        // The count's digits, then the question and back.
        Journey::CoinCounter => &[Up, Up, Left, Up, Right, Down, Cross, Left, Circle, Circle],
    };
    (0..)
        .map(|i| 70 + i * 40)
        .zip(presses.iter().copied())
        .collect()
}

fn state(w: &HeadlessPlayWindow) -> String {
    let world = &w.session().host.world;
    let trace =
        legaia_engine_session::host_trace::sample_with_overlay(w.session(), w.menu_runtime());
    let title = w.front_end().and_then(|f| f.title_session());
    format!(
        "{:?} {:?} {} {:?} {:?} {:?} {:?}",
        title.map(|t| t.phase()),
        w.continue_screen().map(|c| c.session().phase()),
        w.run_rules_up(),
        world
            .party
            .name_entry
            .as_ref()
            .map(|n| (&n.name, n.char_index, n.cursor, n.confirm_yes)),
        trace.shop,
        trace.overlay.map(|o| (o.open, o.phase, o.cursor)),
        (world.field_vm.submode_screen.open).then(|| {
            let s = &world.field_vm.submode_screen;
            (s.actor.sub, s.counter.digits, s.counter.cursor)
        }),
    )
}

/// The screens' states tick by tick.
fn run(disc: &std::path::Path, j: Journey, hands: Hands) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!(
        "legaia-rebound-{j:?}-{hands:?}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("scratch");
    let mut w = match j {
        Journey::TitleAndContinue => {
            HeadlessPlayWindow::open_boot_ui_in(disc, "town01", None, &dir)
        }
        Journey::Shop => HeadlessPlayWindow::open_in(disc, "bylon", &dir),
        Journey::CoinCounter => HeadlessPlayWindow::open_in(disc, "koin1", &dir),
        Journey::Naming => HeadlessPlayWindow::open_in(disc, "town01", &dir),
    }
    .expect("open");
    if hands != Hands::Default {
        let m = w.mapping_mut();
        m.bindings.clear();
        for (button, _, key, index) in CONTROLS {
            m.bindings.insert(key.into(), format!("{button:?}"));
            m.gamepad.bind(ButtonSpace::Standard, index, button);
        }
    }
    let script = script(j);
    let end = script.last().expect("presses").0 + 120;
    let mut out = Vec::new();
    for t in 0..end {
        if t == 40 {
            let world = &mut w.session_mut().host.world;
            match j {
                Journey::TitleAndContinue => {}
                Journey::Naming => world.open_name_entry(0),
                Journey::Shop => assert!(world.debug_arm_scene_shop(0)),
                Journey::CoinCounter => {
                    world.party.money = 5_000;
                    world.open_coin_counter();
                }
            }
        }
        for &(at, button) in &script {
            let edge = match t.checked_sub(at) {
                Some(0) => true,
                Some(5) => false,
                _ => continue,
            };
            let c = CONTROLS.iter().find(|c| c.0 == button).expect("a control");
            match hands {
                Hands::Default | Hands::Replaced => assert!(w.key(c.1, edge)),
                Hands::Rebound => assert!(w.key(c.2, edge)),
                Hands::Controller => {
                    w.set_controller_buttons(if edge { 1 << c.3 } else { 0 }, (0.0, 0.0))
                }
            }
        }
        w.frame_after(Duration::from_secs_f64(1.0 / 60.0));
        out.push(state(&w));
    }
    let _ = std::fs::remove_dir_all(&dir);
    out
}

#[test]
fn rebound_controls_work_on_every_screen() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN")
        .map(std::path::PathBuf::from)
        .filter(|d| d.is_file())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    for j in [
        Journey::TitleAndContinue,
        Journey::Naming,
        Journey::Shop,
        Journey::CoinCounter,
    ] {
        let by_default = run(&disc, j, Hands::Default);
        let mut screens = by_default.clone();
        screens.dedup();
        println!("{j:?}:\n  {}", screens.join("\n  "));
        // The journey reached what it is about.
        let reached: &[&str] = match j {
            Journey::TitleAndContinue => &["MainMenu { cursor: 1 }", "Browsing { cursor: 1 }"],
            Journey::Naming => &["\"Vahn;\""],
            Journey::Shop => &["BuyList"],
            Journey::CoinCounter => &["(1, [1, 1,", "(2, [1, 1,"],
        };
        for r in reached {
            assert!(screens.iter().any(|s| s.contains(r)), "{j:?}: no {r}");
        }
        let idle = run(&disc, j, Hands::Replaced);
        assert_ne!(by_default, idle, "{j:?}: the presses do nothing");
        for hands in [Hands::Rebound, Hands::Controller] {
            let got = run(&disc, j, hands);
            if let Some(t) = (0..got.len()).find(|&t| got[t] != by_default[t]) {
                panic!(
                    "{j:?} {hands:?} parts at tick {t}:\n{}\n{}",
                    by_default[t], got[t]
                );
            }
        }
    }
}

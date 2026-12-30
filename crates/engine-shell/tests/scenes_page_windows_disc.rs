//! A scene picked on the window's Scenes page while a window of the scene
//! being left is up: the window is gone in the new scene and the pad is free.
//! The play page's scene list has the same test over more windows
//! (`legaia-web-play`'s `scene_list_windows`); both enter through
//! `SceneHost::load_scene`, which drops them.
//!
//! Skips and passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_core::world::World;
use legaia_engine_shell::window::HeadlessPlayWindow;

fn up(w: &HeadlessPlayWindow) -> Vec<&'static str> {
    let world = &w.session().host.world;
    [
        ("shop or prize counter", w.menu_runtime().is_open()),
        ("shop gate", world.shops.shop_open || world.shops.shop_armed),
        (
            "prize gate",
            world.shops.prize_exchange_open || world.shops.prize_exchange_armed,
        ),
        ("submode panel", world.field_vm.submode_screen.is_open()),
        ("naming prompt", world.name_entry_active()),
        (
            "tile board",
            world.board.grid.is_some() || world.board.armed,
        ),
    ]
    .into_iter()
    .filter_map(|(n, on)| on.then_some(n))
    .collect()
}

type Opener = (&'static str, fn(&mut World) -> bool);

const OPENERS: &[Opener] = &[
    ("shop", |w| w.debug_arm_scene_shop(0)),
    ("prize counter", |w| {
        w.try_arm_prize_exchange(&[0x49, 0x07, 0])
    }),
    ("coin counter", |w| {
        w.open_coin_counter();
        true
    }),
    ("tile board", World::install_demo_tile_board),
    ("naming prompt", |w| {
        w.open_name_entry(0);
        true
    }),
];

#[test]
fn a_scene_picked_on_the_scenes_page_drops_every_window() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut w = HeadlessPlayWindow::open(disc.as_ref(), "retock").expect("window");
    for (name, open) in OPENERS {
        for _ in 0..200 {
            w.display_frame(0, 1);
        }
        assert_eq!(up(&w), [""; 0], "{name}: the scene is clean before it");
        assert!(
            open(&mut w.session_mut().host.world),
            "{name}: did not open"
        );
        for _ in 0..90 {
            w.display_frame(0, 1);
        }
        assert!(!up(&w).is_empty(), "{name}: nothing came up");
        assert!(w.scenes_go_to("dolk2"), "{name}: the page has the scene");
        assert_eq!(w.session().host.world.active_scene_label, "dolk2");
        w.display_frame(0, 1);
        assert_eq!(up(&w), [""; 0], "{name}: still up in the picked scene");
        assert!(w.scenes_go_to("retock"));
    }
}

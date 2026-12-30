//! A scene picked from the play page's list while a window of the scene being
//! left is up: whatever the window, it must be gone, with the pad free and
//! nothing of it left for a script that no longer runs.
//!
//! One row per window a player can have open when they reach for the list.
//! The desktop's Scenes page enters through the same scene load
//! (`SceneHost::load_scene`), and its own test is `legaia-engine-shell`'s
//! `scenes_page_windows_disc`.
//!
//! Skips and passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_field::submode_hub_actors::slot;
use legaia_web_play::runtime::LegaiaRuntime;

/// Everything that can still be up, by name. Empty on a clean scene.
fn up(rt: &LegaiaRuntime) -> Vec<&'static str> {
    let session = rt.debug_session().expect("session");
    let w = &session.host.world;
    [
        ("shop or prize counter", rt.play_shop_is_open()),
        ("shop gate", w.shops.shop_open || w.shops.shop_armed),
        (
            "prize gate",
            w.shops.prize_exchange_open || w.shops.prize_exchange_armed,
        ),
        ("pause menu", rt.play_menu_is_open()),
        ("submode panel", w.field_vm.submode_screen.is_open()),
        (
            "panel lines",
            !session.host.submode_panel_lines().is_empty(),
        ),
        (
            "talk",
            w.dialog.inline.is_some() || w.dialog.current.is_some(),
        ),
        ("naming prompt", w.name_entry_active()),
        ("tile board", w.board.grid.is_some() || w.board.armed),
        (
            "minigame or fight",
            w.mode != legaia_engine_mode::mode::SceneMode::Field,
        ),
        ("minigame return", w.minigames.scene_backup.is_some()),
        ("sparring menu", w.carriers.menu.is_some()),
    ]
    .into_iter()
    .filter_map(|(n, on)| on.then_some(n))
    .collect()
}

/// Run the page's frame body: the shop's step while it owns the pad, else
/// the field's.
fn frames(rt: &mut LegaiaRuntime, n: usize) {
    for _ in 0..n {
        rt.frame_ticks(1, 0, 0).expect("frame_ticks");
    }
}

type Opener = (&'static str, fn(&mut LegaiaRuntime) -> bool);

const OPENERS: &[Opener] = &[
    ("shop", |rt| rt.debug_open_test_shop()),
    ("prize counter", |rt| rt.debug_arm_prize_exchange(0)),
    ("coin counter", |rt| {
        world(rt).open_coin_counter();
        true
    }),
    ("inn or prompt panel", |rt| {
        world(rt).open_field_submode_screen(slot::PROMPT, None);
        true
    }),
    ("tile board", |rt| world(rt).install_demo_tile_board()),
    ("naming prompt", |rt| {
        world(rt).open_name_entry(0);
        true
    }),
    ("talk", |rt| {
        (0..64).any(|s| {
            rt.debug_talk_to_placement(s) && {
                frames(rt, 4);
                let d = &world(rt).dialog;
                d.inline.is_some() || d.current.is_some()
            }
        })
    }),
    ("pause menu", |rt| {
        rt.play_menu_open();
        rt.play_menu_is_open()
    }),
    ("fight", |rt| rt.debug_force_battle(-1)),
    ("fishing", |rt| rt.play_mg_debug_warp(0)),
    ("slot machine", |rt| rt.play_mg_debug_warp(3)),
    ("baka fighter", |rt| rt.play_mg_debug_warp(4)),
    ("dance", |rt| rt.play_mg_debug_warp(6)),
    ("muscle dome", |rt| rt.play_mg_debug_warp(5)),
];

fn world(rt: &mut LegaiaRuntime) -> &mut legaia_engine_core::world::World {
    &mut rt.debug_session_mut().expect("session").host.world
}

/// The scene picked, and the frames its own entry gets to settle in.
const PICKED: &str = "retock";
const SETTLE: usize = 8;

#[test]
fn a_picked_scene_drops_every_window_of_the_one_left() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(std::fs::read(disc).expect("disc"), String::new())
        .expect("load_disc");
    // What the picked scene shows by itself (its arrival may talk).
    rt.enter_field(PICKED).expect("enter");
    frames(&mut rt, SETTLE);
    let clean = up(&rt);
    let mut left = Vec::new();
    for (name, open) in OPENERS {
        rt.enter_field("town01").expect("enter");
        frames(&mut rt, 200);
        let before = up(&rt);
        assert!(open(&mut rt), "{name}: did not open");
        // A fight and a game fade in first.
        let came = (0..20).any(|_| {
            frames(&mut rt, 45);
            up(&rt) != before
        });
        assert!(came, "{name}: nothing came up");
        rt.enter_field(PICKED).expect("enter");
        // Two frames: the page draws after its first.
        frames(&mut rt, SETTLE);
        let now = up(&rt);
        eprintln!("[scene list] over {name}: {now:?}");
        if now != clean {
            left.push((*name, now));
        }
    }
    assert!(
        left.is_empty(),
        "clean is {clean:?}, left standing: {left:?}"
    );
}

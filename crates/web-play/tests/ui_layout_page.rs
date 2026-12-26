//! Disc-gated oracle for the browser play page's **widescreen UI layout**
//! (`LegaiaRuntime::set_ui_layout` / `set_ui_layout_session`, placed by
//! `legaia_engine_ui::ui_layout` in `play_overlay_draws_json`).
//!
//! What is pinned, on a live battle's round prompt over a 16:9 canvas:
//!
//! 1. **Original is the page's draw list untouched**, whether stored or set
//!    for the session, and every preset is the original on a 4:3 canvas.
//! 2. **Wide reaches the wide frame.** The outer roster panels leave the
//!    centred 4:3 column for the canvas's corners; the quads keep their
//!    sizes.
//! 3. **Wide Large draws an eighth larger** (stage scale 4 to 4.5), inside
//!    the canvas by the safe margin.
//!
//! No Sony bytes are asserted, only structural facts. Skips + passes when
//! `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_web_play::runtime::LegaiaRuntime;

/// 16:9 at stage scale 4: the stage is 1280 wide at x 214.
const WIDE: (u32, u32) = (1708, 960);
const NARROW: (u32, u32) = (1280, 960);

fn battle_on_round_prompt() -> Option<LegaiaRuntime> {
    let disc = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| !d.is_empty())?;
    let bytes = std::fs::read(&disc).ok()?;
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).ok()?;
    rt.enter_field("town01").ok()?;
    for _ in 0..5 {
        rt.tick_frame().ok()?;
    }
    if !rt.debug_start_test_battle() {
        return None;
    }
    for _ in 0..600 {
        let sweeping = rt
            .scene_host
            .host()
            .is_some_and(|h| h.world.battle.battle_command_pad_held());
        if !sweeping {
            break;
        }
        rt.tick_frame().ok()?;
    }
    for _ in 0..24 {
        rt.tick_frame().ok()?;
    }
    Some(rt)
}

fn sprites(rt: &mut LegaiaRuntime, (w, h): (u32, u32)) -> Vec<[f64; 4]> {
    let v: serde_json::Value =
        serde_json::from_str(&rt.play_overlay_draws_json(w, h)).expect("overlay json");
    v["sprites"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|t| {
                    let d = &t["dst"];
                    [0, 1, 2, 3].map(|i| d[i].as_f64().unwrap_or(0.0))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn presets_place_the_battle_hud_on_the_wide_canvas() {
    let Some(mut rt) = battle_on_round_prompt() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or no scripted battle (disc-gated)");
        return;
    };
    rt.set_ui_layout_session("original");
    let original = sprites(&mut rt, WIDE);
    let original_narrow = sprites(&mut rt, NARROW);
    assert!(!original.is_empty(), "the battle HUD draws chrome");
    let stage_x0 = f64::from((WIDE.0 - 1280) / 2);
    assert!(
        original
            .iter()
            .all(|r| r[0] >= stage_x0 - 4.0 * 16.0 && r[0] + r[2] <= stage_x0 + 1280.0 + 64.0),
        "Original keeps the HUD in the 4:3 column"
    );

    rt.set_ui_layout_session("wide");
    let wide = sprites(&mut rt, WIDE);
    assert_eq!(
        wide.len(),
        original.len(),
        "a preset moves quads, never adds any"
    );
    assert!(
        wide.iter()
            .zip(&original)
            .all(|(a, b)| a[2] == b[2] && a[3] == b[3]),
        "Wide keeps every quad's size"
    );
    let left = |l: &[[f64; 4]]| l.iter().map(|r| r[0]).fold(f64::MAX, f64::min);
    let right = |l: &[[f64; 4]]| l.iter().map(|r| r[0] + r[2]).fold(f64::MIN, f64::max);
    assert!(left(&wide) < left(&original), "the left panel parts left");
    assert!(
        right(&wide) > right(&original),
        "the right panel parts right"
    );
    assert!(left(&wide) >= 0.0 && right(&wide) <= f64::from(WIDE.0));

    rt.set_ui_layout_session("wide-large");
    let large = sprites(&mut rt, WIDE);
    let area = |l: &[[f64; 4]]| l.iter().map(|r| r[2] * r[3]).sum::<f64>();
    let ratio = area(&large) / area(&original);
    assert!(
        ratio > 1.2 && ratio < 1.35,
        "Wide Large draws the chrome an eighth larger each way ({ratio})"
    );
    let margin = f64::from(legaia_engine_ui::ui_layout::SAFE_MARGIN) * 4.0;
    assert!(left(&large) >= margin && right(&large) <= f64::from(WIDE.0) - margin);

    // On a 4:3 canvas every preset is the original.
    assert_eq!(sprites(&mut rt, NARROW), original_narrow);

    // The stored preset under no session override, and Original stored.
    rt.set_ui_layout_session("");
    rt.set_ui_layout("original");
    assert_eq!(sprites(&mut rt, WIDE), original);
    rt.set_ui_layout("wide");
    assert_eq!(sprites(&mut rt, WIDE), wide);

    // Auto, the window's touch-aware row: the default preset with the
    // on-screen controls away, Original with them up, read once per screen.
    rt.set_touch_controls_shown(false);
    rt.set_ui_layout("auto");
    assert_eq!(rt.ui_layout(), "auto");
    assert_eq!(sprites(&mut rt, WIDE), large);
    rt.set_touch_controls_shown(true);
    assert_eq!(
        sprites(&mut rt, WIDE).len(),
        large.len(),
        "the same screen keeps the layout it took"
    );
    assert!(
        left(&sprites(&mut rt, WIDE)) < left(&original),
        "the pad coming up does not move the HUD under the player's eyes"
    );
    rt.set_ui_layout("wide");
    rt.set_ui_layout("auto");
    assert!(
        left(&sprites(&mut rt, WIDE)) >= left(&original),
        "Auto keeps the HUD in the 4:3 column while the controls are up"
    );
    // A preset leaves Auto, whatever the pad does.
    rt.set_ui_layout("wide-large");
    assert_eq!(rt.ui_layout(), "wide-large");
    assert!(left(&sprites(&mut rt, WIDE)) < left(&original));
}

/// The row's *Auto* is a stored choice of its own and needs no disc: a
/// preset clears it, and it reads back as `auto` only while the preset
/// under it is the default one.
#[test]
fn auto_is_stored_beside_the_preset() {
    let mut rt = LegaiaRuntime::new();
    assert_ne!(rt.ui_layout(), "auto", "a desktop page starts on a preset");
    rt.set_ui_layout("auto");
    assert_eq!(rt.ui_layout(), "auto");
    rt.set_ui_layout("nonsense");
    assert_eq!(rt.ui_layout(), "auto");
    rt.set_ui_layout("wide");
    assert_eq!(rt.ui_layout(), "wide");
}

/// The screens before a game starts take the wide canvas too: PROKION's exit
/// wash fills it edge to edge (the stage's own rect at 4:3), and the title's
/// Continue screen is placed by the Save group's rule, an eighth larger about
/// the centre under Wide Large where the surface has the rows for it.
#[test]
fn the_front_end_takes_the_wide_canvas_or_skip() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| !d.is_empty())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(std::fs::read(&disc).expect("read disc"), String::new())
        .expect("load disc");
    rt.boot_title_start();
    assert!(rt.boot_logos_start(), "the logos open");
    let wash = |rt: &LegaiaRuntime, w: u32, h: u32| -> Option<Vec<i64>> {
        let v: serde_json::Value =
            serde_json::from_str(&rt.boot_logos_draws_json(w, h)).expect("logos json");
        let dst = v["wash"]["dst"].as_array()?;
        Some(dst.iter().map(|n| n.as_i64().unwrap()).collect())
    };
    let mut washed = 0;
    while !rt.boot_logos_step(0) {
        rt.set_view_widen(1.0);
        let Some(narrow) = wash(&rt, 960, 720) else {
            continue;
        };
        assert_eq!((narrow[0], narrow[2]), (160, 640), "the stage at 4:3");
        rt.set_view_widen(4.0 / 3.0);
        assert_eq!(wash(&rt, 1280, 720).unwrap(), [0, 0, 1280, 720]);
        washed += 1;
    }
    assert!(washed > 0, "PROKION washes out");

    assert!(rt.open_boot_continue());
    let quads = |rt: &LegaiaRuntime, w: u32, h: u32| -> Vec<Vec<f64>> {
        let v: serde_json::Value =
            serde_json::from_str(&rt.boot_continue_draws_json(w, h)).expect("continue json");
        v["sprites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| {
                let d = q["dst"].as_array().unwrap();
                d.iter().map(|n| n.as_f64().unwrap()).collect()
            })
            .collect()
    };
    for _ in 0..30 {
        rt.boot_continue_step(0, 0);
    }
    rt.set_ui_layout_session("original");
    let original = quads(&rt, 1920, 1080);
    assert!(!original.is_empty(), "the Continue screen draws");
    rt.set_ui_layout_session("wide-large");
    let large = quads(&rt, 1920, 1080);
    let span = |q: &[Vec<f64>]| {
        let x0 = q.iter().map(|d| d[0]).fold(f64::MAX, f64::min);
        let x1 = q.iter().map(|d| d[0] + d[2]).fold(f64::MIN, f64::max);
        x1 - x0
    };
    let k = span(&large) / span(&original);
    assert!((k - 1.125).abs() < 0.02, "an eighth larger: {k}");
    // No room on the page's 720 lines, and no widening at 4:3.
    let stage = quads(&rt, 1280, 720);
    rt.set_view_widen(1.0);
    let narrow = quads(&rt, 960, 720);
    for (a, b) in stage.iter().zip(&narrow) {
        assert_eq!(a[0] - 160.0, b[0], "the stage, centred in the wide canvas");
        assert_eq!(a[1..], b[1..]);
    }
}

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
}

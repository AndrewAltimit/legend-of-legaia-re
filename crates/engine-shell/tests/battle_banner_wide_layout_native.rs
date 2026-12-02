//! Disc-gated: the battle's message banner stays one frame, its text on it,
//! under the widescreen UI layout in the native window.
//!
//! The banner (`0x59` a Seru absorbed, `0x65` a magic level up) is one
//! class-0 frame across the top row. Joined from its draws it fell apart
//! into runs, and the battle HUD's top-left and top-right rules took its
//! halves to the frame's two sides. What is pinned, under Wide and Wide
//! Large at 1280x720, 1920x1080 and 2560x1080, on every frame of the
//! banner's slide in from above the stage: its chrome spans one unbroken
//! run, and every glyph of its line (the text layer,
//! `HeadlessPlayWindow::overlay_text_quads`) stands inside that run.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_battle_loop::message_banner::BattleMessageBanner;
use legaia_engine_camera::widescreen::{UiLayoutPreset, ViewAspect};
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_shell::window::HeadlessPlayWindow;

const LINE: &str = "Meta acquired the power of Gimard.";

#[test]
fn native_wide_layout_battle_banner_stays_one_frame_or_skip() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| std::path::Path::new(d).is_file())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut w = HeadlessPlayWindow::open(std::path::Path::new(&disc), "town01").expect("open");
    let world = &mut w.session_mut().host.world;
    let row = world
        .first_rollable_formation_id()
        .expect("town01 rolls a fight");
    assert!(world.force_encounter(row), "the fight arms");
    for _ in 0..600 {
        w.display_frame(0, 1);
        if w.session_mut().host.world.mode == SceneMode::Battle {
            break;
        }
    }
    for _ in 0..120 {
        w.display_frame(0, 1);
    }
    assert_eq!(
        w.session_mut().host.world.mode,
        SceneMode::Battle,
        "in battle"
    );
    let mut failures = Vec::new();
    let mut checked = 0;
    for preset in [UiLayoutPreset::Wide, UiLayoutPreset::WideLarge] {
        w.set_widescreen(ViewAspect::MatchWindow, preset);
        w.session_mut().host.world.battle.message_banner =
            Some(BattleMessageBanner::raised(0x59, LINE.to_string(), 600));
        for f in 0..40 {
            w.display_frame(0, 1);
            for (sw, sh) in [(1280, 720), (1920, 1080), (2560, 1080)] {
                // The banner's chrome: every quad of the top band at least
                // as tall as a border run's corner.
                let (_, scale) = legaia_engine_ui::pause_menu::stage_transform(sw, sh);
                let top_band = (sh as i32 - 240 * scale as i32) / 2 + 60 * scale as i32;
                let chrome: Vec<[i32; 4]> = w
                    .overlay_chrome_quads(sw, sh)
                    .into_iter()
                    .map(|(d, _)| d)
                    .filter(|d| d[2] > 0 && d[3] > 0 && d[1] + d[3] <= top_band)
                    .collect();
                let text: Vec<[i32; 4]> = w
                    .overlay_text_quads(sw, sh)
                    .into_iter()
                    .map(|(d, _)| d)
                    .filter(|d| d[2] > 0 && d[3] > 0 && d[1] + d[3] <= top_band)
                    .collect();
                if chrome.is_empty() || text.is_empty() {
                    continue;
                }
                checked += 1;
                let mut runs: Vec<(i32, i32)> =
                    chrome.iter().map(|d| (d[0], d[0] + d[2])).collect();
                runs.sort();
                let (x0, mut x1) = runs[0];
                let mut gap = 0;
                for &(a, b) in &runs[1..] {
                    gap = gap.max(a - x1);
                    x1 = x1.max(b);
                }
                let outside = text
                    .iter()
                    .filter(|t| t[0] < x0 || t[0] + t[2] > x1)
                    .count();
                if gap > 0 || outside > 0 {
                    failures.push(format!(
                        "{preset:?} {sw}x{sh} frame {f}: chrome {x0}..{x1}, widest gap {gap}, {outside} glyphs off it"
                    ));
                }
            }
        }
    }
    assert!(checked > 0, "the banner draws");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

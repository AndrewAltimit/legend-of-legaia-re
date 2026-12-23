//! The cast speed controls' on-screen hint: one small line at the foot of the
//! picture as a cast opens, naming the two buttons on the device the player
//! pressed last, and the line that stays while the cast runs doubled.
//!
//! A port enhancement with no retail counterpart
//! (`legaia_engine_battle_loop::cast_pace`); nothing is drawn with the
//! controls off.

use legaia_engine_battle_loop::cast_pace::CastPaceHint;
use legaia_engine_core::world::World;
use legaia_engine_ui::{TextDraw, pause_menu::stage_transform, text_draws_for};

/// The line's baseline box on the 240-line stage: under the party panels,
/// whose foot is row 212.
const HINT_Y: i32 = 222;

/// The line's text. A button nothing is bound to is left out.
pub fn cast_pace_hint_text(hint: &CastPaceHint, speed: Option<&str>, skip: Option<&str>) -> String {
    let mut parts = Vec::new();
    if hint.double {
        parts.push("2x speed".to_string());
    }
    if let Some(b) = speed {
        let what = if hint.double { "normal" } else { "2x speed" };
        parts.push(format!("{b}: {what}"));
    }
    if let Some(b) = skip.filter(|_| hint.skip) {
        parts.push(format!("{b}: skip"));
    }
    parts.join("   ")
}

/// The hint in surface pixels, centred at two thirds of the stage's text
/// size, for the host to place by its UI layout's dialogue group. Empty while
/// the battle's message bar is up: the bar stands on the line's rows, and the
/// two printed over each other.
pub fn cast_pace_hint_draws(
    font: &legaia_font::Font,
    world: &World,
    hint: &CastPaceHint,
    speed: Option<&str>,
    skip: Option<&str>,
    surface_w: u32,
    surface_h: u32,
) -> Vec<TextDraw> {
    if legaia_engine_battle_hud::battle_message_bar(world).is_some() {
        return Vec::new();
    }
    let text = cast_pace_hint_text(hint, speed, skip);
    let layout = font.layout_ascii(&text);
    let (origin, stage) = stage_transform(surface_w, surface_h);
    let k = (stage * 2).div_ceil(3).max(1);
    let x = origin.0 + (320 * stage as i32 - (layout.advance_x * k) as i32) / 2;
    let y = origin.1 + HINT_Y * stage as i32;
    let mut out = text_draws_for(&layout, (1, 1), [0.0, 0.0, 0.0, 0.85 * hint.alpha]);
    out.extend(text_draws_for(
        &layout,
        (0, 0),
        [0.92, 0.92, 0.92, 0.9 * hint.alpha],
    ));
    legaia_engine_ui::scale_stage_text_draws(&mut out, (x, y), k);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: CastPaceHint = CastPaceHint {
        alpha: 1.0,
        skip: true,
        double: false,
    };

    #[test]
    fn the_line_names_what_each_button_does_now() {
        let t = |h: CastPaceHint| cast_pace_hint_text(&h, Some("Z"), Some("A"));
        assert_eq!(t(START), "Z: 2x speed   A: skip");
        let double = CastPaceHint {
            double: true,
            ..START
        };
        assert_eq!(t(double), "2x speed   Z: normal   A: skip");
        let landed = CastPaceHint {
            skip: false,
            ..double
        };
        assert_eq!(t(landed), "2x speed   Z: normal");
        assert_eq!(cast_pace_hint_text(&START, None, Some("A")), "A: skip");
    }

    #[test]
    fn the_line_stays_on_the_stage_at_every_scale() {
        let font = legaia_font::Font::placeholder();
        for (w, h) in [(320, 240), (640, 480), (960, 720), (1920, 1080)] {
            let (o, s) = stage_transform(w, h);
            let draws = cast_pace_hint_draws(
                &font,
                &World::new(),
                &START,
                Some("Cross"),
                Some("Triangle"),
                w,
                h,
            );
            assert!(!draws.is_empty());
            for d in draws {
                assert!(d.dst.0 >= o.0 && d.dst.1 >= o.1);
                assert!(d.dst.0 + d.dst.2 as i32 <= o.0 + 320 * s as i32);
                assert!(d.dst.1 + d.dst.3 as i32 <= o.1 + 240 * s as i32, "{w}x{h}");
            }
        }
    }

    /// The message bar stands where the line does, so the line waits for it.
    #[test]
    fn the_line_gives_way_to_the_message_bar() {
        let font = legaia_font::Font::placeholder();
        let mut world = World::new();
        world.mode = legaia_engine_mode::mode::SceneMode::Battle;
        let drawn = |w: &World| {
            !cast_pace_hint_draws(&font, w, &START, Some("Z"), Some("A"), 1280, 720).is_empty()
        };
        assert!(drawn(&world));
        world.battle.steal_caption = Some(legaia_engine_battle::battle_steal::StealCaption {
            text: "stolen".into(),
            owner: 0,
            subject: None,
        });
        assert!(!drawn(&world));
        world.battle.steal_caption = None;
        assert!(drawn(&world));
    }

    /// Placed by a wide layout, the line is whole, centred and in the frame.
    #[test]
    fn the_wide_layouts_keep_the_line_in_the_frame() {
        use legaia_engine_camera::widescreen::UiLayoutPreset;
        use legaia_engine_ui::ui_layout::{LayoutFrame, UiGroup, apply};
        let font = legaia_font::Font::placeholder();
        for preset in [UiLayoutPreset::Wide, UiLayoutPreset::WideLarge] {
            for (w, h) in [(1280, 720), (1920, 1080), (2560, 1080)] {
                let mut d = cast_pace_hint_draws(
                    &font,
                    &World::new(),
                    &START,
                    Some("Cross"),
                    Some("Triangle"),
                    w,
                    h,
                );
                let frame = LayoutFrame::new(w, h, w);
                apply(preset, UiGroup::Dialogue, &frame, &mut [&mut d]);
                let x0 = d.iter().map(|d| d.dst.0).min().unwrap();
                let x1 = d.iter().map(|d| d.dst.0 + d.dst.2 as i32).max().unwrap();
                let y1 = d.iter().map(|d| d.dst.1 + d.dst.3 as i32).max().unwrap();
                assert!(y1 <= h as i32, "{preset:?} {w}x{h}: foot {y1}");
                assert!(
                    ((x0 + x1) / 2 - w as i32 / 2).abs() < 24,
                    "{preset:?} {w}x{h}"
                );
            }
        }
    }
}

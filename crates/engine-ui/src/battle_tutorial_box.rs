//! The **sparring-tutorial prompt box** - the in-battle "how to fight"
//! window of the scripted Tetsu fight, shared by both hosts.
//!
//! The placement law lives in `engine-core`
//! (`battle_tutorial::BoxStyle`, ported from the emitter `FUN_801F747C`);
//! this module is the draw half: measure the prompt in the host's font, ask
//! the engine for the box rect, then emit the window skin and the text rows.
//!
//! ## Why it is a framed window
//!
//! `FUN_801F747C` does not print loose text. It measures the prompt
//! (`FUN_8003CBA8` = line count, `FUN_80035F04` = pixel width) and registers a
//! **text actor** with an explicit rect:
//! `FUN_8003541C(1 + waits, 0xD, str, x, y, width, lines*14 - 4, 0x44 - waits)`
//! (`a3 = x`, `sp+0x10 = y`, `sp+0x14 = w`, `sp+0x18 = h`). A rect the emitter
//! goes out of its way to measure is a window, and the retail frame is the
//! class-0 frame the battle message banner wears - the opaque blue marble
//! fill and the gold tile-set-0 border - around the centre rect inflated by
//! 8 px on every side ([`crate::battle_hud_chrome::text_actor_frame_draws_for`], which carries
//! the display-list evidence).
//!
//! That skin/rect pairing is what a retail capture of the drill prompt shows:
//! style `0` puts the centre rect at `(0x10, 0x0E, w, 2*14 - 4)`, so the drawn
//! footprint is `x 8 .. 24 + w`, `40` tall, with the text rows at the centre
//! rect's origin on the 14-px pitch. All four of those hold in the capture.
//!
//! A waiting prompt is the same frame from another tile-set: retail draws
//! the bottom explainer of `v0_1_battle_command_menu` with its fill tiles
//! from texel `(128, 32)` and every sprite under CLUT `(48, 511)` - the
//! whole set one skin row down, a near-black marble - where the intro above
//! it samples `(128, 0)` under `(32, 511)`. The style byte (`0x44 - waits`)
//! is what parts them: it indexes the widget table, and record `0x43` is
//! tile-set 1 on sub-palette 3 where `0x44` is tile-set 0 on sub-palette 2.
//! Both hosts draw a waiting box in that dark skin
//! ([`crate::SaveMenuAtlasRects::class0_dark`]).
//!
//! ## Coordinates
//!
//! Everything here is **320x240 stage pixels**, the space the retail
//! constants are written in. Both hosts run the result through their stage
//! transform (`scale_stage_text_draws` / the chrome builders' `stage_origin` +
//! `stage_scale` arguments), so the box keeps its retail position at any
//! surface size. Emitting these at raw surface coordinates puts the box in the
//! screen's top-left corner at anything but a 1x 320x240 window.
//!
//! REF: FUN_801F747C, FUN_8003541C, FUN_8003CBA8, FUN_80035F04

use crate::*;

/// Row pitch of the prompt's text lines, in stage pixels. The emitter's own
/// height arithmetic (`lines * 14 - 4`) is built on it.
pub const TUTORIAL_ROW_PITCH: i32 = 14;

/// Measure a prompt's pixel width the way `FUN_80035F04` does for the
/// emitter: the widest rendered line, in the host's dialog font.
pub fn battle_tutorial_text_width(font: &legaia_font::Font, text: &str) -> i16 {
    text.lines()
        .map(|l| font.layout_ascii(l).advance_x as i16)
        .max()
        .unwrap_or(0)
}

/// Text rows of a tutorial prompt, in **stage pixels**.
///
/// Retail draws each line at the box rect's origin on the
/// [`TUTORIAL_ROW_PITCH`] - the same "pen = box origin" relation the dialog
/// reading box uses - in the staged CLUT-7 menu white.
pub fn battle_tutorial_text_draws_for(
    font: &legaia_font::Font,
    text: &str,
    rect: (i32, i32, i32, i32),
) -> Vec<TextDraw> {
    let (x, y, _, _) = rect;
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let layout = font.layout_ascii(line);
        out.extend(text_draws_for(
            &layout,
            (x, y + i as i32 * TUTORIAL_ROW_PITCH),
            MENU_TEXT_WHITE,
        ));
    }
    out
}

/// Window chrome for a tutorial prompt: the class-0 frame (marble fill +
/// gold border) around the engine's centre `rect`, in the skin its style
/// byte names - the blue one for a self-dismissing prompt (`0x44`), the
/// dark one for a prompt that waits for acknowledgement (`0x43`).
///
/// `rect` is in stage pixels; `stage_origin` / `stage_scale` are the host's
/// stage transform, as for every other chrome builder.
///
/// Retail adds no marker sprite for the wait: the waiting styles register a
/// different text actor (slot `2`, style byte `0x43`), and that actor's skin
/// is the signal (see the module header). Only an atlas built without the
/// dark skin falls back to the blue frame with the dialog pager's advance
/// hand, a port affordance standing in for it.
pub fn battle_tutorial_chrome_draws_for(
    rects: &SaveMenuAtlasRects,
    rect: (i32, i32, i32, i32),
    waits_for_input: bool,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    if let (true, Some(dark)) = (waits_for_input, rects.class0_dark.as_ref()) {
        return crate::battle_hud_chrome::text_actor_dark_frame_draws_for(
            dark,
            rect,
            stage_origin,
            stage_scale,
        );
    }
    let mut out = crate::battle_hud_chrome::text_actor_frame_draws_for(
        rects,
        rect,
        stage_origin,
        stage_scale,
    );
    if waits_for_input {
        // A `FUN_8002B994` draw: the 15-texel quad
        // ([`crate::cursor_prim_texel_span`]).
        let (body, edge) = crate::cursor_prim_texel_span(dialog_advance_hand_sprite(
            rects,
            rect,
            stage_origin,
            stage_scale,
        ));
        out.push(body);
        out.extend(edge);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Retail draws each prompt row at the box rect's origin on the 14-px
    /// pitch - the pen is the rect corner exactly, no interior inset.
    #[test]
    fn rows_start_at_the_rect_origin_on_the_retail_pitch() {
        let font = legaia_font::Font::placeholder();
        let rect = (0x10, 0x0E, 177, 24);
        let draws = battle_tutorial_text_draws_for(&font, "ab\ncd", rect);
        assert!(!draws.is_empty());
        let row0 = draws.iter().map(|d| d.dst.1).min().unwrap();
        let row1 = draws.iter().map(|d| d.dst.1).max().unwrap();
        // Both rows are inside their cell, and the second sits one pitch down.
        assert!((rect.1..rect.1 + 14).contains(&row0), "row 0 at {row0}");
        assert!(
            (rect.1 + TUTORIAL_ROW_PITCH..rect.1 + 2 * TUTORIAL_ROW_PITCH).contains(&row1),
            "row 1 at {row1}"
        );
        assert!(draws.iter().all(|d| d.dst.0 >= rect.0));
    }

    /// Regression: the rows are stage pixels and MUST be run through the
    /// stage transform. Emitted raw they land in the surface's top-left
    /// corner at anything but a 1x 320x240 window - which is how they shipped
    /// before this module existed.
    #[test]
    fn rows_ride_the_stage_transform_on_a_non_320x240_surface() {
        let font = legaia_font::Font::placeholder();
        let rect = (0x10, 0x0E, 177, 24);
        let mut draws = battle_tutorial_text_draws_for(&font, "ab", rect);
        let raw_x = draws.iter().map(|d| d.dst.0).min().unwrap();
        let raw_y = draws.iter().map(|d| d.dst.1).min().unwrap();
        // A 960x720 surface: scale 3, stage exactly fills, origin (0, 0).
        scale_stage_text_draws(&mut draws, (0, 0), 3);
        assert_eq!(draws.iter().map(|d| d.dst.0).min().unwrap(), raw_x * 3);
        assert_eq!(draws.iter().map(|d| d.dst.1).min().unwrap(), raw_y * 3);
        assert!(draws.iter().all(|d| d.dst.2 % 3 == 0 && d.dst.3 % 3 == 0));

        // An 862x646 surface: scale 2, stage 640x480 centred at (111, 83).
        let mut draws = battle_tutorial_text_draws_for(&font, "ab", rect);
        scale_stage_text_draws(&mut draws, (111, 83), 2);
        assert_eq!(
            draws.iter().map(|d| d.dst.0).min().unwrap(),
            111 + raw_x * 2
        );
        assert_eq!(draws.iter().map(|d| d.dst.1).min().unwrap(), 83 + raw_y * 2);
    }

    /// The measured width is the widest line, which is what the emitter's
    /// centring arms divide in half.
    #[test]
    fn width_is_the_widest_line() {
        let font = legaia_font::Font::placeholder();
        let wide = battle_tutorial_text_width(&font, "aaaaaaaa");
        let mixed = battle_tutorial_text_width(&font, "a\naaaaaaaa\naa");
        assert_eq!(wide, mixed);
        assert!(wide > 0);
    }
}

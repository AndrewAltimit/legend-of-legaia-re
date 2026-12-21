//! The scripted countdown's on-screen clock, `M'SS"hh` on a blue plate at the
//! top right of the stage: the draw tail of the field overlay's countdown
//! actor `FUN_801D2EBC` (`0x801D30B4..0x801D3190`).
//!
//! The actor's tick (`legaia_engine_field::escape_timer`) decides the digits,
//! the ink and whether the pass draws at all; this module seats the cells and
//! the plate. Every `x` hangs off the actor's `+0x14` plus `0x18`.
//!
//! PORT: FUN_801D2EBC (the readout draw)
//! REF: FUN_801D596C (seeds the actor's position)
//! REF: FUN_80034B6C, FUN_8002C69C (the plate: style `1` round the `0x50` x
//! `0xC` rect)

use crate::menu::decimal_field::decimal_field_draws;
use crate::menu::window_painters::{
    SEPARATOR_GLYPH_MINUTE, SEPARATOR_GLYPH_SECOND, separator_glyph_draws,
};
use crate::{BattleHudDraws, SaveMenuAtlasRects, SpriteDraw};

/// The actor's `+0x14` to the plate rect's left edge.
const BASE_X: i32 = 0x18;
/// The plate rect's width (`li a2,0x50`); its caps stand outside it.
const PLATE_W: i32 = 0x50;
/// The plate art's rows above the rect's own `y`.
const PLATE_LIFT: i32 = 4;

/// One number of the clock: pen offset from [`BASE_X`], and whether the
/// writer zero-pads (`FUN_80034E4C`) or blanks (`FUN_80034B78`).
const MINUTES: (i32, bool) = (0x08, false);
const SECONDS: (i32, bool) = (0x20, true);
const HUNDREDTHS: (i32, bool) = (0x38, true);
/// Pen offsets of the two separator glyphs.
const MINUTE_MARK_X: i32 = 0x18;
const SECOND_MARK_X: i32 = 0x30;

/// The clock in surface pixels: `digits` as `(minutes, seconds, hundredths)`,
/// the actor's stage position `(x, y)`, the ink-staging id the tick stored in
/// `_DAT_8007B454`, and the stage transform. The plate needs the system-UI
/// atlas; without `chrome` the figures draw alone.
pub fn countdown_clock_draws_for(
    font: &legaia_font::Font,
    chrome: Option<&SaveMenuAtlasRects>,
    digits: (i32, i32, i32),
    (x, y): (i32, i32),
    ink: u8,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> BattleHudDraws {
    let x = x + BASE_X;
    let color = crate::menu_ink_color(ink);
    let mut text = Vec::new();
    for (value, (dx, zero_pad)) in [
        (digits.0, MINUTES),
        (digits.1, SECONDS),
        (digits.2, HUNDREDTHS),
    ] {
        text.extend(decimal_field_draws(
            font,
            i64::from(value),
            (x + dx, y),
            2,
            zero_pad,
            color,
        ));
    }
    for (glyph, dx) in [
        (SEPARATOR_GLYPH_MINUTE, MINUTE_MARK_X),
        (SEPARATOR_GLYPH_SECOND, SECOND_MARK_X),
    ] {
        text.extend(separator_glyph_draws(font, glyph, (x + dx, y), color));
    }
    crate::scale_stage_text_draws(&mut text, stage_origin, stage_scale);

    let mut sprites = Vec::new();
    if let Some(b) = chrome.and_then(|c| c.battle) {
        let scale = stage_scale as i32;
        let mut blit = |src: (u32, u32, u32, u32), sx: i32| {
            sprites.push(SpriteDraw {
                dst: (
                    stage_origin.0 + sx * scale,
                    stage_origin.1 + (y - PLATE_LIFT) * scale,
                    src.2 * stage_scale,
                    src.3 * stage_scale,
                ),
                src,
                color: [1.0; 4],
            });
        };
        blit(b.plate_cap_l, x - b.plate_cap_l.2 as i32);
        for dx in (0..PLATE_W).step_by(b.plate_body.2.max(1) as usize) {
            blit(b.plate_body, x + dx);
        }
        blit(b.plate_cap_r, x + PLATE_W);
    }
    BattleHudDraws {
        text,
        sprites,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_blanks_the_minutes_and_pads_the_rest() {
        let font = legaia_font::Font::placeholder();
        let draw = |digits, ink| {
            countdown_clock_draws_for(&font, None, digits, (0xC0, 0x10), ink, (0, 0), 1)
        };
        // One minute digit, two of seconds, two of hundredths, two marks.
        let d = draw((0, 5, 7), 6);
        assert_eq!(d.text.len(), 7);
        assert!(d.text.iter().all(|t| t.color == crate::MENU_TEXT_GOLD));
        assert!(d.sprites.is_empty());
        let expired = draw((0, 0, 0), 2);
        assert_eq!(expired.text.len(), 7);
        assert!(expired.text.iter().all(|t| t.color == crate::MENU_TEXT_RED));
    }
}

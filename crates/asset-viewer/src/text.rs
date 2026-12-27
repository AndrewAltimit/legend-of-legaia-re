//! The size of the text the views draw over their scene.

use legaia_app_theme::{DARK, Rgb};
use legaia_engine_ui::TextDraw;

const fn tint(c: Rgb) -> [f32; 4] {
    [
        c.0 as f32 / 255.0,
        c.1 as f32 / 255.0,
        c.2 as f32 / 255.0,
        1.0,
    ]
}

/// The overlays' colours: the desktop programs' dark theme, since what they
/// lie over (a picture's surround, a scene) is dark in both themes.
pub(crate) const INK: [f32; 4] = tint(DARK.ink);
pub(crate) const DIM: [f32; 4] = tint(DARK.ink_dim);
pub(crate) const ACCENT: [f32; 4] = tint(DARK.accent);
pub(crate) const WARN: [f32; 4] = tint(DARK.warn);

/// The room the overlays are laid out in, in glyph pixels: a window this
/// size draws the dialog font at its own size, and one twice as large (a
/// large window, or the same window on a desktop scaled to 200%) draws it
/// twice as large. Wide enough for the overlays' longest lines.
const ROOM: (u32, u32) = (460, 300);

/// How many times larger than its own size the font is drawn on `surface`
/// (physical pixels).
pub(crate) fn scale(surface: (u32, u32)) -> i32 {
    (surface.0 / ROOM.0).min(surface.1 / ROOM.1).max(1) as i32
}

/// `draws`, laid out at the font's own size, `k` times larger.
pub(crate) fn enlarge(mut draws: Vec<TextDraw>, k: i32) -> Vec<TextDraw> {
    for d in &mut draws {
        d.dst = (
            d.dst.0 * k,
            d.dst.1 * k,
            d.dst.2 * k as u32,
            d.dst.3 * k as u32,
        );
    }
    draws
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_grows_with_the_window_and_stays_within_it() {
        assert_eq!(scale((640, 480)), 1);
        assert_eq!(scale((320, 240)), 1);
        assert_eq!(scale((1024, 640)), 2);
        assert_eq!(scale((1920, 1080)), 3);
        assert_eq!(scale((2048, 1536)), 4);
        for s in [(1024, 640), (1280, 720), (1920, 1080), (3840, 2160)] {
            let k = scale(s) as u32;
            assert!(ROOM.0 * k <= s.0 && ROOM.1 * k <= s.1, "{s:?}");
        }
    }
}

//! The buttons drawn inside the disc's own text, in the player's controls.

use legaia_engine_system::gamepad::{ButtonSpace, GlyphSet, PadStyle};
use legaia_engine_system::input::{Mapping, PadButton};
use legaia_font::button_pictures::{BUTTON_ESCAPE_NAMES, BUTTON_ESCAPES, ButtonPicture};

/// The picture each button escape of the disc's text draws
/// (`legaia_font::button_pictures`) while `pad` was pressed last: the button
/// of that pad `mapping` binds to it, in the set the words name
/// (`Mapping::prompt_label`), so a drawn button and a written one agree. The
/// disc's own on a keyboard, the on-screen controls, and a pad whose buttons
/// arrive in its driver's order. A retail-faithful session passes `None`.
pub fn button_pictures(
    mapping: &Mapping,
    pad: Option<PadStyle>,
) -> [ButtonPicture; BUTTON_ESCAPES] {
    let Some(style) = pad.filter(|p| p.space == ButtonSpace::Standard) else {
        return Default::default();
    };
    BUTTON_ESCAPE_NAMES.map(|name| {
        let index = PadButton::from_name(name)
            .and_then(|b| mapping.gamepad.indices_for(style.space, b).first().copied())
            .and_then(|i| u8::try_from(i).ok())
            .filter(|i| usize::from(*i) < BUTTON_ESCAPES);
        match (index, style.glyphs) {
            (None, _) | (_, GlyphSet::Touch) => ButtonPicture::Disc,
            (Some(i), GlyphSet::Retail | GlyphSet::PlayStation) => ButtonPicture::DiscAt(i),
            (Some(i), GlyphSet::Xbox) => ButtonPicture::Xbox(i),
            (Some(i), GlyphSet::Nintendo) => ButtonPicture::Nintendo(i),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The drawn button and the word name the same button of the pad, on
    /// every set and after a rebind.
    #[test]
    fn a_drawn_button_agrees_with_the_word() {
        let mut m = Mapping::default();
        for rebound in [false, true] {
            if rebound {
                m.gamepad
                    .bind(ButtonSpace::Standard, 1, PadButton::Triangle);
            }
            for glyphs in [
                GlyphSet::Retail,
                GlyphSet::PlayStation,
                GlyphSet::Xbox,
                GlyphSet::Nintendo,
            ] {
                let pad = Some(PadStyle {
                    glyphs,
                    space: ButtonSpace::Standard,
                });
                for (name, picture) in BUTTON_ESCAPE_NAMES.iter().zip(button_pictures(&m, pad)) {
                    let set = match picture {
                        ButtonPicture::Xbox(i) => (GlyphSet::Xbox, i),
                        ButtonPicture::Nintendo(i) => (GlyphSet::Nintendo, i),
                        ButtonPicture::DiscAt(i) => (GlyphSet::Retail, i),
                        ButtonPicture::Disc => panic!("{name} has a picture"),
                    };
                    assert_eq!(
                        m.prompt_label(name, pad).as_deref(),
                        Some(set.0.standard_label(usize::from(set.1))),
                        "{glyphs:?} {name}"
                    );
                }
            }
        }
        let disc = [ButtonPicture::Disc; BUTTON_ESCAPES];
        assert_eq!(button_pictures(&m, None), disc, "a keyboard");
        let raw = PadStyle {
            glyphs: GlyphSet::Xbox,
            space: ButtonSpace::Raw,
        };
        assert_eq!(button_pictures(&m, Some(raw)), disc);
        assert_eq!(m.prompt_label("Cross", Some(raw)).as_deref(), Some("Cross"));
    }
}

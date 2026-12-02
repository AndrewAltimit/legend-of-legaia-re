//! The display filter choice: the last pass over the whole presented frame
//! (the 3D, the HUD and the text alike), which magnifies the finished
//! picture onto the window - sharp-bilinear, scanlines, a consumer-TV CRT
//! or a handheld LCD grid.
//!
//! An enhancement, not retail: the PlayStation's own output is the
//! unfiltered frame, which [`DisplayFilter::Off`] presents unchanged and
//! which `--retail` and every comparison child pin. The shading law each
//! filter carries is `legaia_render_kernels::display_filter`'s; this is only
//! the choice, so the options crate can persist it (as
//! [`crate::widescreen::UiLayoutPreset`] is).

use serde::{Deserialize, Serialize};

/// The display filter (the launcher's and the `F12` panel's *Display
/// filter* row, `--display-filter`, the play page's selector; persisted
/// `OptionsState::display_filter`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DisplayFilter {
    /// The frame as drawn: the native target's nearest-neighbour whole-step
    /// magnify, or the full-resolution frame straight onto the window.
    #[default]
    #[serde(rename = "off")]
    Off,
    /// Sharp-bilinear magnify: every stage pixel a crisp block, with a
    /// one-window-pixel blend at the block edges, so a non-integer scale
    /// neither shimmers nor leaves uneven blocks.
    #[serde(rename = "sharp-bilinear")]
    SharpBilinear,
    /// Clean horizontal scanlines on the display's 240 lines,
    /// brightness-compensated.
    #[serde(rename = "scanlines")]
    Scanlines,
    /// A consumer television: a scanline beam whose width follows the
    /// brightness, an aperture-grille mask, a slight barrel curvature with
    /// rounded corners and a vignette, and a mild glow.
    #[serde(rename = "crt")]
    Crt,
    /// A handheld LCD: the stage pixel grid drawn as thin dark gaps.
    #[serde(rename = "lcd")]
    Lcd,
}

impl DisplayFilter {
    /// Every value, in the order a settings row steps through them.
    pub const ALL: [DisplayFilter; 5] = [
        Self::Off,
        Self::SharpBilinear,
        Self::Scanlines,
        Self::Crt,
        Self::Lcd,
    ];

    /// The `--display-filter` / persisted spelling.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::SharpBilinear => "sharp-bilinear",
            Self::Scanlines => "scanlines",
            Self::Crt => "crt",
            Self::Lcd => "lcd",
        }
    }

    /// The name a settings row shows.
    pub fn title(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::SharpBilinear => "Sharp bilinear",
            Self::Scanlines => "Scanlines",
            Self::Crt => "CRT",
            Self::Lcd => "LCD",
        }
    }

    /// Parse a [`Self::label`] or [`Self::title`] (also `none`, `sharp`,
    /// `tv`).
    pub fn from_label(s: &str) -> Option<Self> {
        Some(
            match s
                .trim()
                .to_ascii_lowercase()
                .replace([' ', '_'], "-")
                .as_str()
            {
                "off" | "none" | "retail" => Self::Off,
                "sharp-bilinear" | "sharp" | "sharpbilinear" => Self::SharpBilinear,
                "scanlines" | "scanline" => Self::Scanlines,
                "crt" | "tv" => Self::Crt,
                "lcd" | "handheld" => Self::Lcd,
                _ => return None,
            },
        )
    }

    /// The next value in [`Self::ALL`] (`dir < 0` steps back), wrapping.
    pub fn stepped(self, dir: i8) -> Self {
        let n = Self::ALL.len();
        let i = Self::ALL.iter().position(|&a| a == self).unwrap_or(0);
        Self::ALL[if dir < 0 {
            (i + n - 1) % n
        } else {
            (i + 1) % n
        }]
    }

    /// The shader's mode index (`0` off ... `4` LCD), the value both hosts'
    /// filter passes branch on.
    pub fn mode_index(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::SharpBilinear => 1,
            Self::Scanlines => 2,
            Self::Crt => 3,
            Self::Lcd => 4,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_round_trip_and_steps_wrap() {
        for f in DisplayFilter::ALL {
            assert_eq!(DisplayFilter::from_label(f.label()), Some(f));
            assert_eq!(DisplayFilter::from_label(f.title()), Some(f));
            assert_eq!(f.stepped(1).stepped(-1), f);
        }
        assert_eq!(DisplayFilter::default(), DisplayFilter::Off);
        assert_eq!(DisplayFilter::Lcd.stepped(1), DisplayFilter::Off);
        assert_eq!(DisplayFilter::from_label("bogus"), None);
    }
}

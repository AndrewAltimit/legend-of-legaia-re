//! The spatial post-processing knobs (engine-only, not retail): spatial
//! anti-aliasing, contrast-adaptive sharpening and the colour-grade presets
//! the hosts run over the finished 3D frame. These are the persisted option
//! values (`OptionsState::spatial_aa`, `sharpen`, `color_grade`); the
//! response each one draws with is `legaia_render_kernels::post_fx`, and the
//! passes are host code (`renderer/post_fx.rs`, `site/js/webgl-post-fx.js`).
//!
//! They live beside the widescreen presets because both the options file
//! and the render kernels already read this crate.

use serde::{Deserialize, Serialize};

/// Spatial anti-aliasing over the resolved 3D frame (the *Anti-aliasing*
/// row, `--spatial-aa`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SpatialAa {
    /// No pass: the frame as drawn.
    #[default]
    #[serde(rename = "off")]
    Off,
    /// FXAA (the 3.11 "quality" variant): one pass, luma-edge search and
    /// sub-pixel blend.
    #[serde(rename = "fxaa")]
    Fxaa,
    /// SMAA 1x: edge detection, blend-weight calculation against the area
    /// and search lookup tables, neighbourhood blending.
    #[serde(rename = "smaa")]
    Smaa,
}

impl SpatialAa {
    /// Every value, in the order a settings row steps through them.
    pub const ALL: [SpatialAa; 3] = [Self::Off, Self::Fxaa, Self::Smaa];

    /// The `--spatial-aa` spelling and the persisted name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Fxaa => "fxaa",
            Self::Smaa => "smaa",
        }
    }

    /// The settings row's word.
    pub fn title(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Fxaa => "FXAA",
            Self::Smaa => "SMAA",
        }
    }

    /// Parse a [`Self::label`] (any case; `none` reads as off).
    pub fn from_label(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "off" | "none" => Self::Off,
            "fxaa" => Self::Fxaa,
            "smaa" => Self::Smaa,
            _ => return None,
        })
    }

    /// The next value in [`Self::ALL`] (`dir < 0` steps back), wrapping.
    pub fn stepped(self, dir: i8) -> Self {
        step_in(&Self::ALL, self, dir)
    }
}

/// The colour-grade preset laid over the resolved 3D frame (the *Colour
/// grade* row, `--color-grade`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ColorGrade {
    /// No pass: the frame's own colours.
    #[default]
    #[serde(rename = "off")]
    Off,
    /// Vibrance (muted colours lifted more than saturated ones) and a mild
    /// contrast S.
    #[serde(rename = "vivid")]
    Vivid,
    /// A warm white balance.
    #[serde(rename = "warm")]
    Warm,
    /// A cool white balance.
    #[serde(rename = "cool")]
    Cool,
    /// A CRT television's response: the 2.5 display gamma the game was
    /// graded on, shown through a 2.2 monitor.
    #[serde(rename = "crt")]
    CrtGamma,
}

impl ColorGrade {
    /// Every value, in the order a settings row steps through them.
    pub const ALL: [ColorGrade; 5] = [
        Self::Off,
        Self::Vivid,
        Self::Warm,
        Self::Cool,
        Self::CrtGamma,
    ];

    /// The `--color-grade` spelling and the persisted name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Vivid => "vivid",
            Self::Warm => "warm",
            Self::Cool => "cool",
            Self::CrtGamma => "crt",
        }
    }

    /// The settings row's word.
    pub fn title(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Vivid => "Vivid",
            Self::Warm => "Warm",
            Self::Cool => "Cool",
            Self::CrtGamma => "CRT gamma",
        }
    }

    /// Parse a [`Self::label`] (any case; also `crt-gamma`, `none`).
    pub fn from_label(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "off" | "none" => Self::Off,
            "vivid" => Self::Vivid,
            "warm" => Self::Warm,
            "cool" => Self::Cool,
            "crt" | "crt-gamma" | "crt_gamma" => Self::CrtGamma,
            _ => return None,
        })
    }

    /// The next value in [`Self::ALL`] (`dir < 0` steps back), wrapping.
    pub fn stepped(self, dir: i8) -> Self {
        step_in(&Self::ALL, self, dir)
    }
}

/// The sharpening strength's top (`OptionsState::sharpen`, percent).
pub const SHARPEN_MAX: u8 = 100;

/// The strengths a settings row steps through, in percent (`0` = no pass).
pub const SHARPEN_STEPS: [u8; 6] = [0, 20, 40, 60, 80, 100];

/// Step a sharpening strength one notch along [`SHARPEN_STEPS`] (`dir < 0`
/// weaker), clamped at the ends. A value between notches moves to the next
/// notch in `dir`'s direction.
pub fn step_sharpen(cur: u8, dir: i8) -> u8 {
    let cur = cur.min(SHARPEN_MAX);
    if dir < 0 {
        SHARPEN_STEPS
            .iter()
            .rev()
            .copied()
            .find(|&s| s < cur)
            .unwrap_or(0)
    } else {
        SHARPEN_STEPS
            .iter()
            .copied()
            .find(|&s| s > cur)
            .unwrap_or(SHARPEN_MAX)
    }
}

fn step_in<T: Copy + PartialEq>(all: &[T], cur: T, dir: i8) -> T {
    let n = all.len();
    let i = all.iter().position(|&a| a == cur).unwrap_or(0);
    all[if dir < 0 {
        (i + n - 1) % n
    } else {
        (i + 1) % n
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_round_trip_and_steps_wrap() {
        for a in SpatialAa::ALL {
            assert_eq!(SpatialAa::from_label(a.label()), Some(a));
        }
        for g in ColorGrade::ALL {
            assert_eq!(ColorGrade::from_label(g.label()), Some(g));
        }
        assert_eq!(SpatialAa::Smaa.stepped(1), SpatialAa::Off);
        assert_eq!(SpatialAa::Off.stepped(-1), SpatialAa::Smaa);
        assert_eq!(ColorGrade::CrtGamma.stepped(1), ColorGrade::Off);
        assert_eq!(SpatialAa::from_label("msaa"), None);
    }

    #[test]
    fn sharpen_steps_clamp_and_snap() {
        assert_eq!(step_sharpen(0, 1), 20);
        assert_eq!(step_sharpen(0, -1), 0);
        assert_eq!(step_sharpen(100, 1), 100);
        assert_eq!(step_sharpen(50, 1), 60);
        assert_eq!(step_sharpen(50, -1), 40);
        assert_eq!(step_sharpen(250, -1), 80);
    }
}

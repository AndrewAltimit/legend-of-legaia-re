//! Temporal anti-aliasing and upscaling: the knob, its quality ladder, the
//! sub-pixel jitter sequence and the internal-resolution law both play hosts
//! draw the 3D pass with.
//!
//! An enhancement, not retail. With [`TemporalAa::Taa`] (or
//! [`TemporalAa::Dlss`] on a build and a machine that carry it) the 3D half
//! of a frame is drawn with its projection nudged by a different sub-pixel
//! offset every frame ([`jitter`]), at [`internal_size`] of the rect it is
//! shown in, and a resolve pass accumulates those frames into a history at
//! the shown size: edges and thin geometry (foliage, fences, railings) settle
//! to a stable, anti-aliased picture, and a quality below
//! [`UpscaleQuality::Native`] draws fewer pixels and upsamples (TAAU).
//!
//! The shown size is the frame target the existing resolution machinery
//! picks ([`super::widescreen::RenderScale`], the native target): the
//! temporal pass never changes what the HUD or the window draw at, only how
//! many pixels the 3D half is drawn with inside it.
//!
//! [`TemporalAa::Off`] is what `--retail` and every comparison child pin.

use serde::{Deserialize, Serialize};

/// The temporal anti-aliasing backend (the *Temporal AA* row, `Insert`,
/// `--temporal-aa`; persisted `OptionsState::temporal_aa`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TemporalAa {
    /// No temporal pass: the frame is drawn as it always was.
    #[default]
    #[serde(rename = "off")]
    Off,
    /// The engine's own temporal resolve (both hosts).
    #[serde(rename = "taa")]
    Taa,
    /// NVIDIA DLSS Super Resolution: native window only, on a build with the
    /// `dlss` feature, a Vulkan device and an RTX adapter. Anywhere else it
    /// falls back to [`Self::Taa`].
    #[serde(rename = "dlss")]
    Dlss,
}

impl TemporalAa {
    /// Every value, in the order the row and `Insert` step through them.
    pub const ALL: [TemporalAa; 3] = [Self::Off, Self::Taa, Self::Dlss];

    /// The `--temporal-aa` spelling.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Taa => "taa",
            Self::Dlss => "dlss",
        }
    }

    /// The settings row's wording.
    pub fn display(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Taa => "TAA",
            Self::Dlss => "DLSS",
        }
    }

    /// Parse a [`Self::label`].
    pub fn from_label(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "off" | "none" => Self::Off,
            "taa" | "on" => Self::Taa,
            "dlss" => Self::Dlss,
            _ => return None,
        })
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

    /// Whether a temporal pass runs at all.
    pub fn is_on(self) -> bool {
        self != Self::Off
    }
}

/// How many pixels the 3D half is drawn with, against the rect it is shown
/// in (the *Upscale quality* row, `--temporal-aa-quality`; persisted
/// `OptionsState::temporal_aa_quality`). The ladder is DLSS's own, so the
/// engine's TAA upsamples by the same factors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UpscaleQuality {
    /// Draw at the shown size: anti-aliasing only (DLSS calls it DLAA).
    #[default]
    #[serde(rename = "native")]
    Native,
    /// `1 / 1.5` per axis.
    #[serde(rename = "quality")]
    Quality,
    /// `1 / 1.72` per axis.
    #[serde(rename = "balanced")]
    Balanced,
    /// `1 / 2` per axis.
    #[serde(rename = "performance")]
    Performance,
    /// `1 / 3` per axis.
    #[serde(rename = "ultra-performance")]
    UltraPerformance,
}

impl UpscaleQuality {
    /// Every value, in the order a settings row steps through them.
    pub const ALL: [UpscaleQuality; 5] = [
        Self::Native,
        Self::Quality,
        Self::Balanced,
        Self::Performance,
        Self::UltraPerformance,
    ];

    /// The `--temporal-aa-quality` spelling.
    pub fn label(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Quality => "quality",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
            Self::UltraPerformance => "ultra-performance",
        }
    }

    /// The settings row's wording.
    pub fn display(self) -> &'static str {
        match self {
            Self::Native => "Native (DLAA)",
            Self::Quality => "Quality",
            Self::Balanced => "Balanced",
            Self::Performance => "Performance",
            Self::UltraPerformance => "Ultra Performance",
        }
    }

    /// Parse a [`Self::label`] (also `dlaa`, `ultra`).
    pub fn from_label(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "native" | "dlaa" => Self::Native,
            "quality" => Self::Quality,
            "balanced" => Self::Balanced,
            "performance" => Self::Performance,
            "ultra-performance" | "ultra" | "ultraperformance" => Self::UltraPerformance,
            _ => return None,
        })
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

    /// The per-axis share of the shown size the 3D half is drawn at.
    pub fn ratio(self) -> f32 {
        match self {
            Self::Native => 1.0,
            Self::Quality => 1.0 / 1.5,
            Self::Balanced => 1.0 / 1.72,
            Self::Performance => 0.5,
            Self::UltraPerformance => 1.0 / 3.0,
        }
    }
}

/// The internal size for a `shown` rect at `ratio`: each axis scaled and
/// rounded, never below one pixel nor above the shown size.
pub fn internal_size(shown: (u32, u32), ratio: f32) -> (u32, u32) {
    let r = ratio.clamp(0.05, 1.0);
    let f = |v: u32| (((v as f32) * r).round() as u32).clamp(1, v.max(1));
    (f(shown.0), f(shown.1))
}

/// The radical inverse of `index` in `base` (the Halton sequence).
pub fn halton(mut index: u32, base: u32) -> f32 {
    let mut f = 1.0;
    let mut r = 0.0;
    while index > 0 {
        f /= base as f32;
        r += f * (index % base) as f32;
        index /= base;
    }
    r
}

/// How many distinct jitter offsets the sequence cycles through: eight at
/// the shown size, more as the upscale widens (`8 * scale^2`, the count
/// DLSS suggests), so each output pixel still sees a spread of samples.
pub fn jitter_phases(ratio: f32) -> u32 {
    let up = 1.0 / ratio.clamp(0.05, 1.0);
    ((8.0 * up * up).round() as u32).clamp(8, 128)
}

/// Frame `frame`'s sub-pixel jitter, in internal pixels on `(-0.5, 0.5)`:
/// `+x` right, `+y` down. The projection moves the geometry by this much, so
/// the scene point a pixel centre `c` shows is `c - jitter`. Halton (2, 3)
/// from index 1, so no offset sits on the pixel corner.
pub fn jitter(frame: u64, ratio: f32) -> [f32; 2] {
    let i = (frame % jitter_phases(ratio) as u64) as u32 + 1;
    [halton(i, 2) - 0.5, halton(i, 3) - 0.5]
}

/// The jitter as an NDC offset for an internal `(w, h)` viewport: `+y` is
/// up in NDC, so the pixel-space `y` flips.
pub fn jitter_ndc(j: [f32; 2], internal: (u32, u32)) -> [f32; 2] {
    [
        2.0 * j[0] / internal.0.max(1) as f32,
        -2.0 * j[1] / internal.1.max(1) as f32,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_round_trip_and_rows_wrap() {
        for t in TemporalAa::ALL {
            assert_eq!(TemporalAa::from_label(t.label()), Some(t));
        }
        for q in UpscaleQuality::ALL {
            assert_eq!(UpscaleQuality::from_label(q.label()), Some(q));
        }
        assert_eq!(TemporalAa::Dlss.stepped(1), TemporalAa::Off);
        assert_eq!(TemporalAa::Off.stepped(-1), TemporalAa::Dlss);
        assert_eq!(
            UpscaleQuality::Native.stepped(-1),
            UpscaleQuality::UltraPerformance
        );
        assert!(!TemporalAa::Off.is_on() && TemporalAa::Taa.is_on());
    }

    #[test]
    fn the_internal_size_follows_the_ladder() {
        assert_eq!(internal_size((1920, 1080), 1.0), (1920, 1080));
        assert_eq!(
            internal_size((1920, 1080), UpscaleQuality::Quality.ratio()),
            (1280, 720)
        );
        assert_eq!(
            internal_size((1920, 1080), UpscaleQuality::Performance.ratio()),
            (960, 540)
        );
        assert_eq!(internal_size((1, 1), 0.33), (1, 1));
    }

    #[test]
    fn the_jitter_is_halton_and_centred() {
        assert_eq!(halton(1, 2), 0.5);
        assert_eq!(halton(2, 3), 2.0 / 3.0);
        assert_eq!(jitter_phases(1.0), 8);
        assert_eq!(jitter_phases(0.5), 32);
        let mut sum = [0.0f32; 2];
        for f in 0..8 {
            let j = jitter(f, 1.0);
            assert!(j[0].abs() < 0.5 && j[1].abs() < 0.5, "{j:?}");
            sum[0] += j[0];
            sum[1] += j[1];
        }
        // The eight offsets spread around the pixel centre.
        assert!(sum[0].abs() < 0.5 && sum[1].abs() < 0.8, "{sum:?}");
        assert_eq!(jitter(0, 1.0), jitter(8, 1.0));
        let n = jitter_ndc([0.25, 0.25], (320, 240));
        assert!(n[0] > 0.0 && n[1] < 0.0);
    }
}

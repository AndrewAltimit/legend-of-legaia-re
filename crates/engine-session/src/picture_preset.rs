//! The *Picture* preset both play hosts offer: one switch over the
//! picture-filter rows - texture filter, temporal AA, anti-aliasing,
//! sharpening, colour grade and display filter - read back as one of a few
//! named looks, or **Custom** for any other mix.
//!
//! The native launcher's and `play-window`'s `F12` panel *Picture* row and
//! the play page's *Picture* selector both answer through this module, so the
//! two hosts cannot disagree on what a look sets. It sits under the *Look and
//! feel* preset ([`crate::look_and_feel`]) rather than beside it: every row it
//! sets is one Look and feel speaks for, and **Crisp**, the first-start
//! picture, is the one Enhanced resets to.
//!
//! Lighting, ambient occlusion, the window and the PlayStation pixel look stay
//! out: they are their own rows, and the pixel look is a rasteriser, not a
//! filter. The temporal-AA upscale quality stays out too - it is the
//! player's machine (how many pixels the GPU can afford), not a look.

use legaia_engine_camera::display_filter::DisplayFilter;
use legaia_engine_camera::post_fx::{ColorGrade, SpatialAa};
use legaia_engine_camera::temporal_aa::TemporalAa;
use legaia_engine_camera::texture_filter::TextureFilter;
use legaia_engine_menus::options::OptionsState;

/// What the picture-filter rows add up to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PicturePreset {
    /// Every filter off: the point-sampled picture, the first-start look.
    Crisp,
    /// Temporal AA, xBR textures and a light sharpen: soft edges, crisp
    /// detail.
    Smooth,
    /// Crisp plus the display filter's scanlines.
    Scanlines,
    /// Crisp plus the CRT display filter and the CRT gamma grade: a TV of
    /// the day.
    Crt,
    /// Crisp plus the LCD display filter's pixel grid.
    Lcd,
    /// Any other mix.
    Custom,
}

/// The looks a step walks through, in order ([`PicturePreset::Custom`] is
/// never stepped to: it is what the rows read as when moved by hand).
pub const PICTURE_PRESETS: [PicturePreset; 5] = [
    PicturePreset::Crisp,
    PicturePreset::Smooth,
    PicturePreset::Scanlines,
    PicturePreset::Crt,
    PicturePreset::Lcd,
];

/// The sharpening strength [`PicturePreset::Smooth`] sets (a notch of
/// `post_fx::SHARPEN_STEPS`): enough to give back the detail the temporal
/// resolve softens.
pub const SMOOTH_SHARPEN: u8 = 20;

impl PicturePreset {
    /// The row's value as both hosts show it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Crisp => "Crisp",
            Self::Smooth => "Smooth",
            Self::Scanlines => "Scanlines",
            Self::Crt => "CRT",
            Self::Lcd => "LCD",
            Self::Custom => "Custom",
        }
    }

    /// [`Self::label`] read back, case-insensitively; `None` for anything
    /// else.
    pub fn from_label(s: &str) -> Option<Self> {
        PICTURE_PRESETS
            .into_iter()
            .chain([Self::Custom])
            .find(|p| p.label().eq_ignore_ascii_case(s.trim()))
    }

    /// The filter rows this look sets, or `None` for Custom.
    fn rows(self) -> Option<PictureRows> {
        let crisp = PictureRows {
            texture_filter: TextureFilter::Nearest,
            temporal_on: false,
            spatial_aa: SpatialAa::Off,
            sharpen: 0,
            color_grade: ColorGrade::Off,
            display_filter: DisplayFilter::Off,
        };
        Some(match self {
            Self::Crisp => crisp,
            Self::Smooth => PictureRows {
                texture_filter: TextureFilter::Xbr,
                temporal_on: true,
                sharpen: SMOOTH_SHARPEN,
                ..crisp
            },
            Self::Scanlines => PictureRows {
                display_filter: DisplayFilter::Scanlines,
                ..crisp
            },
            Self::Crt => PictureRows {
                display_filter: DisplayFilter::Crt,
                color_grade: ColorGrade::CrtGamma,
                ..crisp
            },
            Self::Lcd => PictureRows {
                display_filter: DisplayFilter::Lcd,
                ..crisp
            },
            Self::Custom => return None,
        })
    }
}

/// The rows the preset speaks for, as one comparable value. Temporal AA is
/// read as on or off, so a stored DLSS reads as the Smooth look it upgrades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PictureRows {
    texture_filter: TextureFilter,
    temporal_on: bool,
    spatial_aa: SpatialAa,
    sharpen: u8,
    color_grade: ColorGrade,
    display_filter: DisplayFilter,
}

impl PictureRows {
    fn of(o: &OptionsState) -> Self {
        Self {
            texture_filter: o.texture_filter,
            temporal_on: o.temporal_aa.is_on(),
            spatial_aa: o.spatial_aa,
            sharpen: o.sharpen,
            color_grade: o.color_grade,
            display_filter: o.display_filter,
        }
    }
}

/// Which look `opts` (the stored options, never a retail pin over them)
/// adds up to.
pub fn picture_preset(opts: &OptionsState) -> PicturePreset {
    let rows = PictureRows::of(opts);
    PICTURE_PRESETS
        .into_iter()
        .find(|p| p.rows() == Some(rows))
        .unwrap_or(PicturePreset::Custom)
}

/// Set every row `preset` speaks for; Custom changes nothing. Turning
/// temporal AA on keeps a stored DLSS, which is the same look upgraded.
pub fn apply_picture_preset(opts: &mut OptionsState, preset: PicturePreset) {
    let Some(r) = preset.rows() else {
        return;
    };
    opts.texture_filter = r.texture_filter;
    opts.temporal_aa = match (r.temporal_on, opts.temporal_aa) {
        (false, _) => TemporalAa::Off,
        (true, TemporalAa::Dlss) => TemporalAa::Dlss,
        (true, _) => TemporalAa::Taa,
    };
    opts.spatial_aa = r.spatial_aa;
    opts.sharpen = r.sharpen;
    opts.color_grade = r.color_grade;
    opts.display_filter = r.display_filter;
}

/// Step to the next look (`dir < 0` the previous), wrapping. From Custom a
/// step forward lands on the first look and a step back on the last.
pub fn step_picture_preset(opts: &mut OptionsState, dir: i8) -> PicturePreset {
    let n = PICTURE_PRESETS.len();
    let next = match PICTURE_PRESETS
        .iter()
        .position(|p| *p == picture_preset(opts))
    {
        Some(i) if dir < 0 => PICTURE_PRESETS[(i + n - 1) % n],
        Some(i) => PICTURE_PRESETS[(i + 1) % n],
        None if dir < 0 => PICTURE_PRESETS[n - 1],
        None => PICTURE_PRESETS[0],
    };
    apply_picture_preset(opts, next);
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_start_and_retail_read_crisp() {
        assert_eq!(
            picture_preset(&OptionsState::default()),
            PicturePreset::Crisp
        );
        let mut o = OptionsState::default();
        o.pin_retail();
        assert_eq!(picture_preset(&o), PicturePreset::Crisp);
    }

    #[test]
    fn every_look_reads_back_and_its_label_round_trips() {
        for p in PICTURE_PRESETS {
            let mut o = OptionsState::default();
            apply_picture_preset(&mut o, p);
            assert_eq!(picture_preset(&o), p);
            assert_eq!(PicturePreset::from_label(p.label()), Some(p));
            assert_eq!(
                PicturePreset::from_label(&p.label().to_lowercase()),
                Some(p)
            );
        }
        assert_eq!(
            PicturePreset::from_label("Custom"),
            Some(PicturePreset::Custom)
        );
        assert_eq!(PicturePreset::from_label("vivid"), None);
    }

    #[test]
    fn a_hand_moved_row_reads_custom_and_custom_applies_nothing() {
        let mut o = OptionsState {
            color_grade: ColorGrade::Warm,
            ..OptionsState::default()
        };
        assert_eq!(picture_preset(&o), PicturePreset::Custom);
        let before = o.clone();
        apply_picture_preset(&mut o, PicturePreset::Custom);
        assert_eq!(o, before);
    }

    #[test]
    fn steps_wrap_and_leave_custom_at_either_end() {
        let mut o = OptionsState::default();
        let mut seen = Vec::new();
        for _ in 0..PICTURE_PRESETS.len() {
            seen.push(step_picture_preset(&mut o, 1));
        }
        assert_eq!(seen.last(), Some(&PicturePreset::Crisp));
        assert_eq!(step_picture_preset(&mut o, -1), PicturePreset::Lcd);
        o.color_grade = ColorGrade::Cool;
        o.display_filter = DisplayFilter::SharpBilinear;
        assert_eq!(step_picture_preset(&mut o, 1), PicturePreset::Crisp);
        o.color_grade = ColorGrade::Cool;
        assert_eq!(step_picture_preset(&mut o, -1), PicturePreset::Lcd);
    }

    #[test]
    fn a_stored_dlss_is_kept_and_reads_smooth() {
        let mut o = OptionsState {
            temporal_aa: TemporalAa::Dlss,
            ..OptionsState::default()
        };
        apply_picture_preset(&mut o, PicturePreset::Smooth);
        assert_eq!(o.temporal_aa, TemporalAa::Dlss);
        assert_eq!(picture_preset(&o), PicturePreset::Smooth);
        apply_picture_preset(&mut o, PicturePreset::Crisp);
        assert_eq!(o.temporal_aa, TemporalAa::Off);
    }

    #[test]
    fn the_upscale_quality_and_lighting_stay_out() {
        let mut o = OptionsState::default();
        o.temporal_aa_quality = o.temporal_aa_quality.stepped(1);
        o.bloom = !o.bloom;
        o.ssao = !o.ssao;
        assert_eq!(picture_preset(&o), PicturePreset::Crisp);
        let q = o.temporal_aa_quality;
        apply_picture_preset(&mut o, PicturePreset::Smooth);
        assert_eq!(o.temporal_aa_quality, q);
    }
}

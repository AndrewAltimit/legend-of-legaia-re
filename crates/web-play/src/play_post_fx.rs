//! The play page's **spatial post-processing** - anti-aliasing, sharpening
//! and the colour grade over the resolved 3D frame, the browser twin of the
//! native renderer's post chain (`legaia_engine_render`'s
//! `renderer/post_fx.rs`). NOT retail; every knob off by default, and
//! PSX mode never runs the anti-aliasing.
//!
//! The page draws the passes (`site/js/webgl-post-fx.js`); this side owns
//! the persisted settings (`OptionsState::spatial_aa`, `sharpen`,
//! `color_grade`) and hands the page the engine's packet for them
//! ([`legaia_render_kernels::post_fx::PostFx::page_words`]) and SMAA's two
//! generated lookup tables, so both hosts filter the same frame alike.

use crate::runtime::LegaiaRuntime;
use legaia_engine_camera::post_fx::{ColorGrade, SHARPEN_MAX, SpatialAa};
use legaia_render_kernels::post_fx::{self, PostFx};
use wasm_bindgen::prelude::*;

impl LegaiaRuntime {
    /// The persisted options as the post chain's settings.
    pub(crate) fn post_fx_settings(&self) -> PostFx {
        PostFx {
            aa: self.options_state.spatial_aa,
            sharpen: self.options_state.sharpen,
            grade: self.options_state.color_grade,
        }
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Set spatial anti-aliasing (`off` / `fxaa` / `smaa` - the page's
    /// *Anti-aliasing* selector, the native `--spatial-aa`), persisted.
    /// Returns the mode now in effect (an unknown name reads as `off`).
    pub fn set_spatial_aa(&mut self, name: &str) -> String {
        let v = SpatialAa::from_label(name).unwrap_or_default();
        if self.options_state.spatial_aa != v {
            self.options_state.spatial_aa = v;
            self.persist_and_apply_options();
        }
        v.label().to_string()
    }

    /// The persisted anti-aliasing mode's name.
    pub fn spatial_aa(&self) -> String {
        self.options_state.spatial_aa.label().to_string()
    }

    /// Set the sharpening strength, `0..=100` percent (`0` = none; the
    /// page's *Sharpening* slider, the native `--sharpen`), persisted.
    pub fn set_sharpen(&mut self, pct: u32) {
        let v = pct.min(u32::from(SHARPEN_MAX)) as u8;
        if self.options_state.sharpen != v {
            self.options_state.sharpen = v;
            self.persist_and_apply_options();
        }
    }

    /// The persisted sharpening strength, percent.
    pub fn sharpen(&self) -> u32 {
        u32::from(self.options_state.sharpen)
    }

    /// Set the colour-grade preset (`off` / `vivid` / `warm` / `cool` /
    /// `crt` - the page's *Colour grade* selector, the native
    /// `--color-grade`), persisted. Returns the preset now in effect.
    pub fn set_color_grade(&mut self, name: &str) -> String {
        let v = ColorGrade::from_label(name).unwrap_or_default();
        if self.options_state.color_grade != v {
            self.options_state.color_grade = v;
            self.persist_and_apply_options();
        }
        v.label().to_string()
    }

    /// The persisted colour-grade preset's name.
    pub fn color_grade(&self) -> String {
        self.options_state.color_grade.label().to_string()
    }

    /// The field ripple's band extents this frame (`World::field_ripple_rows`,
    /// the native renderer's `set_field_ripple` twin): `x_a, x_b, x_c` for
    /// each of the first 224 display rows, flat. Empty while it is not drawn,
    /// and under the page's front end.
    pub fn play_field_ripple_rows(&self) -> Vec<i16> {
        if self.boot_front_end.is_some() {
            return Vec::new();
        }
        self.scene_host
            .host()
            .and_then(|h| h.world.field_ripple_rows())
            .map(|rows| rows.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// This frame's post-processing packet for the page's passes
    /// ([`PostFx::page_words`]): `[aa mode, RCAS sharpness, grade on, 0,
    /// tint.rgb, gamma, vibrance, saturation, s-curve, 0]`. Empty while every
    /// knob is off - the page then draws no pass.
    pub fn play_post_fx_params(&self) -> Vec<f32> {
        // PSX mode never runs the anti-aliasing (`PostFx::under_psx`).
        let fx = self
            .post_fx_settings()
            .under_psx(self.page_toggles.psx_render);
        if !fx.active() {
            return Vec::new();
        }
        fx.page_words().to_vec()
    }

    /// SMAA's area lookup texture, `RG8`, 160 x 560, rows top to bottom
    /// ([`post_fx::smaa_area_tex`]).
    pub fn play_smaa_area_tex(&self) -> Vec<u8> {
        post_fx::smaa_area_tex().to_vec()
    }

    /// SMAA's search lookup texture, `R8`, 64 x 16, rows top to bottom
    /// ([`post_fx::smaa_search_tex`]).
    pub fn play_smaa_search_tex(&self) -> Vec<u8> {
        post_fx::smaa_search_tex().to_vec()
    }

    /// The *Picture* preset the filter rows add up to - `Crisp`, `Smooth`,
    /// `Scanlines`, `CRT`, `LCD` or `Custom` - through the shared
    /// `legaia_engine_session::picture_preset`, the native launcher's and
    /// `F12` panel's own row.
    pub fn picture_preset(&self) -> String {
        legaia_engine_session::picture_preset::picture_preset(&self.options_state)
            .label()
            .to_string()
    }

    /// Pick a *Picture* preset (the page's selector): set every filter row
    /// it speaks for - texture filter, temporal AA, anti-aliasing,
    /// sharpening, colour grade, display filter - persisted. `Custom` and an
    /// unknown name change nothing. Returns the preset now in effect; the
    /// page's rows read their values back after.
    pub fn set_picture_preset(&mut self, name: &str) -> String {
        use legaia_engine_session::picture_preset::{self as pp, PicturePreset};
        if let Some(p) = PicturePreset::from_label(name)
            && p != PicturePreset::Custom
        {
            let before = self.options_state.clone();
            pp::apply_picture_preset(&mut self.options_state, p);
            if self.options_state != before {
                self.persist_and_apply_options();
            }
        }
        self.picture_preset()
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    /// The page's Picture selector is the native row: each look sets the
    /// rows the shared kernel names, a row moved by hand reads Custom, and
    /// Custom changes nothing.
    #[test]
    fn picture_preset_sets_the_shared_rows() {
        let mut rt = LegaiaRuntime::new();
        assert_eq!(rt.picture_preset(), "Crisp");
        assert_eq!(rt.set_picture_preset("crt"), "CRT");
        assert_eq!(rt.display_filter(), "crt");
        assert_eq!(rt.color_grade(), "crt");
        assert_eq!(rt.set_picture_preset("Smooth"), "Smooth");
        assert_eq!(rt.temporal_aa(), "taa");
        assert_eq!(rt.display_filter(), "off");
        rt.set_spatial_aa("fxaa");
        assert_eq!(rt.picture_preset(), "Custom");
        assert_eq!(rt.set_picture_preset("Custom"), "Custom");
        assert_eq!(rt.spatial_aa(), "fxaa");
        assert_eq!(rt.set_picture_preset("Crisp"), "Crisp");
        assert_eq!(rt.spatial_aa(), "off");
    }
}

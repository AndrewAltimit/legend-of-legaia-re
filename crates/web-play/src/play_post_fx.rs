//! The play page's **spatial post-processing** - anti-aliasing, sharpening
//! and the colour grade over the resolved 3D frame, the browser twin of the
//! native renderer's post chain (`legaia_engine_render`'s
//! `renderer/post_fx.rs`). NOT retail; anti-aliasing defaults to SMAA
//! (never under PSX mode), sharpening and the grade default off.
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
}

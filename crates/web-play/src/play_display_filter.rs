//! The display filter on the play page
//! (`legaia_engine_camera::display_filter`): the persisted choice and the
//! uniform block `site/js/webgl-display-filter.js` filters the finished
//! picture with - the same block the native renderer's filter pass runs on
//! (`legaia_render_kernels::display_filter::FilterUniforms`).

use legaia_engine_camera::display_filter::DisplayFilter;
use legaia_render_kernels::display_filter::FilterUniforms;
use wasm_bindgen::prelude::*;

use crate::runtime::LegaiaRuntime;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// The display filter (`OptionsState::display_filter`, the window's
    /// *Display filter* row): `off`, `sharp-bilinear`, `scanlines`, `crt` or
    /// `lcd`. An unknown label is ignored. Persisted with the other options;
    /// Retail-faithful pins it off.
    pub fn set_display_filter(&mut self, label: &str) {
        if let Some(f) = DisplayFilter::from_label(label)
            && self.options_state.display_filter != f
        {
            self.options_state.display_filter = f;
            self.persist_and_apply_options();
        }
    }

    /// The display filter's label (`off` while Retail-faithful pins it).
    pub fn display_filter(&self) -> String {
        self.options_state.display_filter.label().to_string()
    }

    /// The filter's 16-float uniform block for a `src_w x src_h` frame shown
    /// in an `out_w x out_h` picture. With the filter off it is the
    /// sharp-bilinear one, which the page draws only for a PSX frame shown
    /// between two whole scales. `scanout15`: read the frame as PSX
    /// mode's 15-bit scanout; the page's PSX target has already written the
    /// frame so, which the quantiser leaves unchanged.
    pub fn play_display_filter_uniforms(
        &self,
        src_w: u32,
        src_h: u32,
        out_w: u32,
        out_h: u32,
        scanout15: bool,
    ) -> Vec<f32> {
        let f = match self.options_state.display_filter {
            DisplayFilter::Off => DisplayFilter::SharpBilinear,
            f => f,
        };
        FilterUniforms::for_frame(f, (src_w, src_h), (out_w as f32, out_h as f32), scanout15)
            .to_array()
            .to_vec()
    }
}

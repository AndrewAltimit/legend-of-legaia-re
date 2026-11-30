//! Widescreen on the play page (`legaia_engine_camera::widescreen`): the
//! persisted aspect, render scale and *Pillarbox cutscenes* rows, the
//! canvas widening the screen-primitive pass keeps its 4:3 column in, and
//! the per-frame pillarbox term.

use legaia_engine_camera::widescreen::{RenderScale, ViewAspect};
use wasm_bindgen::prelude::*;

use crate::runtime::LegaiaRuntime;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// The 3D view's shape (`OptionsState::view_aspect`, the window's
    /// *Aspect* row): `4:3`, `16:9`, `16:10`, `21:9` or `window`. An unknown
    /// label is ignored. Persisted with the other options; the page sizes
    /// its canvas from it.
    pub fn set_view_aspect(&mut self, label: &str) {
        if let Some(a) = ViewAspect::from_label(label)
            && self.options_state.view_aspect != a
        {
            self.options_state.view_aspect = a;
            self.persist_and_apply_options();
        }
    }

    /// The persisted view aspect's label (4:3 while Retail-faithful pins it).
    pub fn view_aspect(&self) -> String {
        self.options_state.view_aspect.label().to_string()
    }

    /// The internal render resolution (`OptionsState::render_scale`, the
    /// *Resolution* row): `window`, `native`, `2x`, `3x` or `4x`.
    pub fn set_render_scale(&mut self, label: &str) {
        if let Some(s) = RenderScale::from_label(label)
            && self.options_state.render_scale != s
        {
            self.options_state.render_scale = s;
            self.persist_and_apply_options();
        }
    }

    /// The persisted render scale's label.
    pub fn render_scale(&self) -> String {
        self.options_state.render_scale.label().to_string()
    }

    /// *Pillarbox cutscenes* (`OptionsState::pillarbox_cutscenes`).
    pub fn set_pillarbox_cutscenes(&mut self, on: bool) {
        if self.options_state.pillarbox_cutscenes != on {
            self.options_state.pillarbox_cutscenes = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether *Pillarbox cutscenes* is on.
    pub fn pillarbox_cutscenes(&self) -> bool {
        self.options_state.pillarbox_cutscenes
    }

    /// The canvas the page draws the view into: `[width, height, widen]`
    /// for aspect `label` on a `window_w x window_h` browser window at
    /// `lines` lines (`legaia_engine_camera::widescreen::page_canvas`, the
    /// rule the window's frame target follows). An unknown label is 4:3.
    pub fn view_canvas_size(
        &self,
        label: &str,
        window_w: u32,
        window_h: u32,
        lines: u32,
    ) -> Vec<f32> {
        let aspect = ViewAspect::from_label(label).unwrap_or(ViewAspect::Original);
        let ((w, h), widen) =
            legaia_engine_camera::widescreen::page_canvas(aspect, (window_w, window_h), lines);
        vec![w as f32, h as f32, widen]
    }

    /// How many times wider than its 4:3 stage the canvas is (`>= 1`), set
    /// by the page whenever it sizes the canvas: the screen primitives keep
    /// the stage column and the full-width washes and the overworld sky band
    /// span the canvas.
    pub fn set_view_widen(&mut self, widen: f32) {
        self.page_toggles.view_widen = if widen.is_finite() {
            widen.max(1.0)
        } else {
            1.0
        };
    }

    /// Whether *Pillarbox cutscenes* holds this frame at 4:3: the option is
    /// on and a scripted shot owns the field frame
    /// (`legaia_engine_screens::view_frame::cutscene_pillarboxed`, the terms
    /// the native window reads). The page eases bars over the canvas's side
    /// margins; the projection is horizontal-plus, so the column between
    /// them is the 4:3 view.
    pub fn play_cutscene_pillarboxed(&mut self) -> bool {
        if !self.options_state.pillarbox_cutscenes {
            return false;
        }
        let cutscene = self.cutscene_owns_frame();
        self.scene_host.host().is_some_and(|h| {
            legaia_engine_screens::view_frame::cutscene_pillarboxed(&h.world, cutscene)
        })
    }
}

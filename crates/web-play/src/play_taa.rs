//! The play page's **temporal anti-aliasing** - the browser twin of the
//! native renderer's TAA (`engine-render`'s `renderer/temporal_aa.rs`), fed
//! from the same jitter sequence (`legaia_engine_camera::temporal_aa`), the
//! same history bookkeeping and the same resolve response
//! (`legaia_render_kernels::temporal_aa`).
//!
//! Not retail. The persisted `OptionsState::temporal_aa` (`Insert` on both
//! hosts, the page's "Temporal AA" selector) turns it on; the retail pin
//! turns it off. The page draws at its canvas size - no upscale - and DLSS
//! is a native-window backend: a stored `dlss` resolves with TAA here. The
//! resolve is `site/js/webgl-taa.js`; this module hands it the numbers.

use crate::runtime::LegaiaRuntime;
use glam::Mat4;
use legaia_engine_camera::temporal_aa::{self as ltaa, TemporalAa};
use legaia_render_kernels::temporal_aa as ktaa;
use wasm_bindgen::prelude::*;

/// Floats in [`LegaiaRuntime::play_taa_frame`]'s packet.
pub const TAA_FRAME_FLOATS: usize = 42;

/// One frame's packet for a `w x h` canvas drawn through `view_proj`
/// (column-major, unjittered), out of `tracked`:
///
/// * `[0..2]` - the jitter as an NDC translation (premultiply the scene's
///   view-projection by it);
/// * `[2..4]` - the jitter in pixels, `+y` down;
/// * `[4]` - `1` while the history holds; `[5]` - `1` when a previous camera
///   feeds the motion;
/// * `[6..10]` - [`ktaa::resolve_params`];
/// * `[10..26]` - the current camera's [`ktaa::reproject_basis`];
/// * `[26..42]` - the previous camera.
pub fn taa_frame_packet(view_proj: Mat4, w: u32, h: u32, tracked: ktaa::TrackedFrame) -> Vec<f32> {
    let j = ltaa::jitter(tracked.index, 1.0);
    let n = ltaa::jitter_ndc(j, (w, h));
    let basis = ktaa::reproject_basis(view_proj);
    let prev = tracked.prev_cam.filter(|_| basis.is_some());
    let mut out = Vec::with_capacity(TAA_FRAME_FLOATS);
    out.extend_from_slice(&n);
    out.extend_from_slice(&j);
    out.push(if tracked.history_ok { 1.0 } else { 0.0 });
    out.push(if prev.is_some() { 1.0 } else { 0.0 });
    out.extend_from_slice(&ktaa::resolve_params());
    out.extend_from_slice(&basis.unwrap_or(Mat4::IDENTITY).to_cols_array());
    out.extend_from_slice(&prev.unwrap_or(Mat4::IDENTITY).to_cols_array());
    out
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Set temporal anti-aliasing - the page's "Temporal AA" selector,
    /// `Insert` on both hosts - persisted with the other options
    /// (`OptionsState::temporal_aa`). `off` / `taa`; DLSS is not offered
    /// here.
    pub fn set_temporal_aa(&mut self, mode: &str) {
        let Some(m) = TemporalAa::from_label(mode) else {
            return;
        };
        if self.options_state.temporal_aa != m {
            self.options_state.temporal_aa = m;
            self.persist_and_apply_options();
        }
    }

    /// The persisted temporal mode's label (`off`, `taa`, `dlss`); the page
    /// shows `dlss` as TAA, which is what it runs.
    pub fn temporal_aa(&self) -> String {
        self.options_state.temporal_aa.label().to_string()
    }

    /// Open this frame's temporal pass for a `w x h` canvas drawn through
    /// `view_proj` (the unjittered matrix the scene pass would use): the
    /// packet ([`taa_frame_packet`]), and the history bookkeeping advanced.
    /// Empty while the option is off - the page then draws without the
    /// jitter or the resolve and calls [`Self::play_taa_idle`].
    pub fn play_taa_frame(&mut self, view_proj: &[f32], w: u32, h: u32) -> Vec<f32> {
        if !self.options_state.temporal_aa.is_on() {
            self.taa_tracker.idle();
            return Vec::new();
        }
        let Ok(vp) = <[f32; 16]>::try_from(view_proj) else {
            return Vec::new();
        };
        let vp = Mat4::from_cols_array(&vp);
        let scene_key = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            self.world.mode.name().hash(&mut hasher);
            if let Some(s) = self.scene_host.host().and_then(|h| h.scene.as_ref()) {
                s.name.hash(&mut hasher);
            }
            hasher.finish()
        };
        self.taa_tracker.set_scene(scene_key);
        let tracked = self.taa_tracker.begin(&[w, h], Some(vp));
        taa_frame_packet(vp, w, h, tracked)
    }

    /// A frame drawn without the temporal pass (a menu, the title, the
    /// PlayStation pixel look): the next temporal frame starts fresh.
    pub fn play_taa_idle(&mut self) {
        self.taa_tracker.idle();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_packet_carries_the_shared_frame() {
        let vp = Mat4::from_cols_array(&[
            1.0, 0.0, 0.0, 0.0, 0.0, 1.3, 0.0, 0.0, 0.0, 0.0, -1.0, -1.0, 0.0, -50.0, 300.0, 400.0,
        ]);
        let mut t = ktaa::TemporalTracker::default();
        let first = taa_frame_packet(vp, 640, 480, t.begin(&[640, 480], Some(vp)));
        assert_eq!(first.len(), TAA_FRAME_FLOATS);
        assert_eq!((first[4], first[5]), (0.0, 0.0));
        let tracked = t.begin(&[640, 480], Some(vp));
        let p = taa_frame_packet(vp, 640, 480, tracked);
        assert_eq!((p[4], p[5]), (1.0, 1.0));
        let j = ltaa::jitter(tracked.index, 1.0);
        assert_eq!(&p[2..4], &j);
        assert_eq!(&p[0..2], &ltaa::jitter_ndc(j, (640, 480)));
        assert_eq!(&p[6..10], &ktaa::resolve_params());
        assert_eq!(
            &p[10..26],
            &ktaa::reproject_basis(vp).unwrap().to_cols_array()
        );
        assert_eq!(&p[26..42], &vp.to_cols_array());
    }
}

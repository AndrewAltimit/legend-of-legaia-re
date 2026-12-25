//! The page's screen-space layer: the same primitive lists the play hosts
//! draw (`engine-screens::minigame_hud`), built over this page's own runs and
//! handed over as the shared `ScreenVertex` stream. The page draws them with
//! `site/js/minigame-prims.js`, over the view whose VRAM holds their art.

use super::*;
use legaia_render_kernels::screen_prim::{
    PSX_DISPLAY_H, PSX_DISPLAY_W, ScreenPrim, build_geometry,
};

impl LegaiaMinigames {
    /// Stage `prims` for the page's next draw; answers how many there are.
    fn stage_prims(&mut self, prims: &[ScreenPrim]) -> u32 {
        self.screen_geom = (!prims.is_empty())
            .then(|| build_geometry(prims, PSX_DISPLAY_W as u32, PSX_DISPLAY_H as u32));
        prims.len() as u32
    }
}

#[wasm_bindgen]
impl LegaiaMinigames {
    /// Stage the cabinet's layer for this frame - the duel HUD, the round
    /// chrome, the cabinet's banners, wipes, fades, tally sheet and tints
    /// (`minigame_hud::baka_screen_prims`) - and return its primitive count.
    /// `0` with no run, or before [`Self::baka_scene_frame`] stood the duel's
    /// VRAM up.
    pub fn baka_prims_stage(&mut self) -> u32 {
        let prims = self
            .baka
            .as_ref()
            .filter(|_| self.baka_surface.hud_art_resident())
            .map(|f| {
                let mut prims = legaia_engine_screens::minigame_hud::baka_screen_prims(
                    &self.baka_surface,
                    f,
                    0,
                );
                // This page has no menu window art: a shade stands in for the
                // pause menu's frame, under the page's own lettering.
                if let Some((frame, _)) = f.pause_panel() {
                    prims.push(legaia_engine_ui::baka_strips::baka_pause_shade(
                        (frame.x, frame.y, frame.w, frame.h),
                        legaia_engine_minigames::baka_cabinet::DUEL_HUD_OT,
                    ));
                }
                prims
            })
            .unwrap_or_default();
        self.stage_prims(&prims)
    }

    /// Stage the dance hall's layer for this frame - the HUD, the rating
    /// banners and the song-end countdown, and the count-in's READY / `GO!`
    /// over them - and return its primitive count. `0` with no run, or when
    /// [`Self::dance_body_vram`] lacks the HUD's page.
    pub fn dance_prims_stage(&mut self) -> u32 {
        use legaia_engine_screens::minigame_hud as hud;
        let prims = match self.dance.as_ref().filter(|_| self.dance_hud_art_staged()) {
            Some(game) => {
                let mut prims = hud::dance_quad_prims(&game.frame_quads());
                if let Some(step) = &self.dance_countin_drawn {
                    prims.extend(hud::dance_countin_run_prims(game, step, 0));
                }
                prims
            }
            None => Vec::new(),
        };
        self.stage_prims(&prims)
    }

    /// The staged layer's vertex stream in the `ScreenVertex` layout
    /// (`site/js/play-app.js`, `ScreenPrimPass`).
    pub fn prims_vertex_bytes(&self) -> Vec<u8> {
        self.screen_geom
            .as_ref()
            .map(|g| g.vertex_bytes_with_flags(0))
            .unwrap_or_default()
    }

    /// The staged layer's triangle indices, in ordering-table draw order.
    pub fn prims_indices(&self) -> Vec<u32> {
        self.screen_geom
            .as_ref()
            .map(|g| g.indices.clone())
            .unwrap_or_default()
    }

    /// The staged layer's runs, `[blend code, index start, index count]` each.
    pub fn prims_runs(&self) -> Vec<u32> {
        self.screen_geom
            .as_ref()
            .map(|g| g.run_words())
            .unwrap_or_default()
    }
}

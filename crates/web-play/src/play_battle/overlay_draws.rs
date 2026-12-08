//! The battle overlay's draw lists: spoils chrome, post-battle overlay, arts
//! input strip, HUD frame, banner, command chips, chrome sprites and the
//! composed `battle_overlay_draws`.

use super::*;

impl LegaiaRuntime {
    /// Out-of-battle battle presentation, in **surface pixels**: the
    /// post-battle spoils panel and the game-over panel. Both sit outside
    /// [`SceneMode::Battle`], which is why they are not part of
    /// [`Self::battle_overlay_draws`], and both use the same shared
    /// `engine-ui` builder + world model as the native window
    /// (`window/battle.rs`, `window/boot_cutscene.rs`).
    ///
    /// The "this scene rolls no encounters" hint does **not** belong here.
    /// A non-empty overlay clears the canvas before it blits, so a passive
    /// hint routed through this list would wipe whatever the frame had
    /// already painted for the first seconds of a town. The page reads
    /// [`Self::scene_rolls_encounters`] and prints its own notice instead.
    /// The post-battle report's window chrome (gold nine-slice over the blue
    /// fill), one frame per window the shared builder describes. Rides the
    /// page's system-UI sprite array with the rest of the menu chrome.
    pub(crate) fn battle_spoils_chrome_sprite_draws(
        &self,
        assets: &crate::play_menu::PlayMenuAssets,
        surface_w: u32,
        surface_h: u32,
    ) -> Vec<ui::SpriteDraw> {
        if self.game_over.is_some() {
            return Vec::new();
        }
        let Some(w) = self.scene_host.host().map(|h| &h.world) else {
            return Vec::new();
        };
        let Some(rects) = assets.chrome_rects() else {
            return Vec::new();
        };
        legaia_engine_screens::battle_screens::battle_result_chrome_draws(
            w,
            rects,
            surface_w.max(1),
            surface_h.max(1),
        )
    }

    pub(crate) fn post_battle_overlay_draws(
        &self,
        assets: &crate::play_menu::PlayMenuAssets,
        surface_w: u32,
        surface_h: u32,
    ) -> Vec<TextDraw> {
        let Some(w) = self.scene_host.host().map(|h| &h.world) else {
            return Vec::new();
        };
        // Party wipe owns the frame, and draws nothing on it: retail's next
        // frame after the wipe store is the title overlay fading in, so the
        // hand-off holds the frozen battle frame and adds no chrome. The
        // native host's `boot_ui_draws` arm is silent for the same reason.
        if self.game_over.is_some() {
            return Vec::new();
        }
        // The spoils panel or the loss window, through the shared
        // composition the native window calls
        // (`battle_screens::battle_result_text_draws`).
        legaia_engine_screens::battle_screens::battle_result_text_draws(
            w,
            assets.font_ref(),
            surface_w.max(1),
            surface_h.max(1),
        )
    }

    /// The **arts command-input** chrome for the browser play page:
    /// `(sprites, texts)`. The sprites are the shared composition
    /// (`legaia_engine_screens::battle_screens::arts_input_chrome_draws`, the
    /// native window's call too), placed by the stage `origin` / `scale`; the
    /// screen is baked art, so the text half is always empty - the Begin |
    /// Reselect pick is the party's commit confirm, drawn by the command-chip
    /// cluster.
    pub(crate) fn arts_input_stage_draws(
        &self,
        _font: &legaia_font::Font,
        chrome: Option<&ui::SaveMenuAtlasRects>,
        origin: (i32, i32),
        scale: u32,
    ) -> (Vec<ui::SpriteDraw>, Vec<TextDraw>) {
        let Some(world) = self.scene_host.host().map(|h| &h.world) else {
            return (Vec::new(), Vec::new());
        };
        (
            legaia_engine_screens::battle_screens::arts_input_chrome_draws(
                world, chrome, origin, scale,
            ),
            Vec::new(),
        )
    }

    /// The shared battle screens' inputs, borrowed from this page's holders;
    /// `None` while no scene is up.
    pub(crate) fn battle_screen_inputs<'a>(
        &'a self,
        assets: &'a crate::play_menu::PlayMenuAssets,
    ) -> Option<legaia_engine_screens::battle_screens::BattleScreenInputs<'a>> {
        let font = assets.font_ref();
        Some(legaia_engine_screens::battle_screens::BattleScreenInputs {
            world: &self.scene_host.host()?.world,
            hud: &self.battle_hud,
            font,
            chrome: assets.chrome_rects(),
            badges: assets.battle_badges(),
            solid_src: ui::font_solid_src(font),
        })
    }

    /// The battle HUD's chrome sprites, the item window's frames and the
    /// command chips, or outside battle the field-side message banner's frame,
    /// for the page's system-UI atlas array. The composition is
    /// `legaia_engine_screens::battle_screens::battle_chrome_sprite_draws`,
    /// the native window's call too.
    pub(crate) fn battle_chrome_sprite_draws(
        &self,
        assets: &crate::play_menu::PlayMenuAssets,
        surface_w: u32,
        surface_h: u32,
    ) -> Vec<ui::SpriteDraw> {
        self.battle_screen_inputs(assets)
            .map(|inputs| {
                legaia_engine_screens::battle_screens::battle_chrome_sprite_draws(
                    &inputs,
                    surface_w.max(1),
                    surface_h.max(1),
                )
            })
            .unwrap_or_default()
    }

    /// The battle HUD's tabs on a glide, for the UI layout
    /// (`legaia_engine_screens::battle_screens::battle_layout_glides`, the
    /// native window's call too).
    pub(crate) fn battle_layout_glides(
        &self,
        assets: &crate::play_menu::PlayMenuAssets,
        surface_w: u32,
        surface_h: u32,
    ) -> Vec<ui::ui_layout::Glide> {
        self.battle_screen_inputs(assets)
            .map(|inputs| {
                legaia_engine_screens::battle_screens::battle_layout_glides(
                    &inputs,
                    surface_w.max(1),
                    surface_h.max(1),
                )
            })
            .unwrap_or_default()
    }

    /// Battle overlay text draws in **surface pixels**: the HUD frame's text,
    /// the font fallback of the floating value readout, the diagnostic
    /// encounter banner and the player-driven submenus, or a Muscle Dome
    /// leg's HUD text and chip labels. The list is the shared
    /// `legaia_engine_screens::battle_screens::battle_text_draws` (the native
    /// window's call too) plus the page's value-readout fallback.
    ///
    /// The sparring-tutorial prompt box is not part of this list: its rect is
    /// in retail's 320x240 stage space, and it is folded into the
    /// stage-scaled group in `play_overlay_draws_json`.
    ///
    /// Returned as `(hud, readout)`: the readout fallback rides over the
    /// struck actor, so the UI layout places the HUD half alone.
    pub(crate) fn battle_overlay_draws(
        &self,
        assets: &crate::play_menu::PlayMenuAssets,
        surface_w: u32,
        surface_h: u32,
    ) -> (Vec<TextDraw>, Vec<TextDraw>) {
        let Some(inputs) = self.battle_screen_inputs(assets) else {
            return (Vec::new(), Vec::new());
        };
        let out = legaia_engine_screens::battle_screens::battle_text_draws(
            &inputs,
            self.encounter_banner.as_ref().map(|(_, l)| l.as_str()),
            surface_w.max(1),
            surface_h.max(1),
        );
        // Floating value readout: the numeral a landed hit throws, over the
        // struck actor. With a battle render up, the page draws retail's own
        // 24x24 cells off the resident effect atlas through the screen-prim
        // pass (`battle_value_readout_prims`) and this font fallback stays
        // empty; it only draws before the battle VRAM exists.
        let readout = if inputs.world.mode == SceneMode::Battle {
            self.battle_value_readout_draws(assets.font_ref(), surface_w, surface_h)
        } else {
            Vec::new()
        };
        (out, readout)
    }

    /// The cast speed controls' hint, placed by the UI layout's dialogue
    /// group, as the native window places it. None while the on-screen pad is
    /// up and no controller was pressed: that pad covers the line's place, and
    /// its own two buttons read what they do.
    pub(crate) fn cast_pace_hint_draws(
        &self,
        font: &legaia_font::Font,
        surface_w: u32,
        surface_h: u32,
    ) -> Vec<TextDraw> {
        use crate::pad_bindings::{last_pad, prompt_label};
        let pace = self.scene_host.session().map(|s| s.cast_pace());
        let Some(hint) = pace
            .filter(|_| !self.touch_prompts || last_pad().is_some())
            .and_then(|p| p.hint())
        else {
            return Vec::new();
        };
        let mut line = legaia_engine_screens::cast_pace_hint::cast_pace_hint_draws(
            font,
            &hint,
            prompt_label("Cross").as_deref(),
            prompt_label("Triangle").as_deref(),
            surface_w.max(1),
            surface_h.max(1),
        );
        self.apply_ui_layout(
            ui::ui_layout::UiGroup::Dialogue,
            surface_w,
            surface_h,
            &mut [&mut line],
        );
        line
    }
}

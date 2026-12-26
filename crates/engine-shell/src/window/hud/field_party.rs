//! The field party HUD: when it is suppressed, where the lead projects on
//! screen, its idle-countdown tick and its draws.

use super::*;

impl PlayWindowApp {
    /// Is the field party HUD allowed to be on screen at all this frame?
    ///
    /// Retail's `_DAT_8007B868` suppress global, asked of the shared kernel
    /// [`legaia_engine_world_views::world_map_panel_host::field_hud_suppressed`].
    /// This host answers only the term the world cannot: a window-side panel
    /// with no `World` state behind it. The enumeration used to live here in
    /// full and a second copy lived on the browser play page, and the copies
    /// had drifted - the page's lacked all three of the host terms below, and
    /// this one gated the badge column (`FUN_801d095c`) differently again.
    pub(in crate::window) fn field_party_hud_suppressed(&self) -> bool {
        legaia_engine_world_views::world_map_panel_host::field_hud_suppressed(
            &self.session.host.world,
            self.window_panel_owns_frame(),
        )
    }

    /// A window-side panel with no `World` state behind it owns the frame.
    fn window_panel_owns_frame(&self) -> bool {
        self.boot_ui.is_active()
            || self.menu_runtime.is_open()
            || self.cutscene.is_some()
            || self.active_dialog.is_some()
            // The room screen or a party card owns the frame.
            || self.netplay.as_ref().is_some_and(|n| {
                legaia_engine_netplay::screens::screen_owns_frame(&n.net)
            })
    }

    /// Where the player projects on the 240-line stage this frame.
    ///
    /// Retail hands the projection the player object's position with `0x80`
    /// subtracted from Y (`addiu v0,v0,-0x80` at `0x801D0F8C`) - the torso,
    /// not the feet - and the HUD drops to its low row when the result sits
    /// above stage `y = 0x30`. `None` is retail's countdown arm, which
    /// also forces the low row.
    pub(super) fn field_hud_projected_player_y(&self) -> Option<i16> {
        let world = &self.session.host.world;
        let slot = world.player_actor_slot.map(usize::from).unwrap_or(0);
        let p = world
            .actors
            .get(slot)
            .filter(|a| a.active || a.tmd_binding.is_some())?;
        // The projection the 3D pass draws with, into the stage rect whose
        // NDC `y` is exactly the 240-line stage row.
        // The band test reads the stage row, which no surface aspect moves:
        // with no surface (headless, minimised) it projects at the stage's
        // own 4:3, as the browser play page's `play_field_hud_project` does,
        // rather than reporting retail's countdown `None` (the low row).
        let (sw, sh) = self.win.surface_size();
        let aspect = if sh == 0 {
            4.0 / 3.0
        } else {
            scene_viewport_for(
                sw,
                sh,
                legaia_engine_camera::widescreen::ViewAspect::Original,
            )
            .1
        };
        let in_world_map = world.mode == SceneMode::WorldMap;
        let cam = self.compute_scene_camera(aspect, in_world_map, None);
        let v = cam
            * glam::Vec4::new(
                p.move_state.world_x as f32,
                p.move_state.world_y as f32 - 128.0,
                p.move_state.world_z as f32,
                1.0,
            );
        let (sz_per_w, h) = legaia_engine_field::camera_frame::gte_saturation(
            world.mode,
            true,
            self.session.camera.globals.0[9] as f32,
            1.0,
            None,
        )?;
        Some(legaia_engine_field::world_map_panel_actors::hud_stage_row(
            v.y, v.w, sz_per_w, h,
        ))
    }

    /// Advance the field party HUD's countdown one frame.
    ///
    /// Runs in the mutation phase beside the other per-frame syncs; the draw
    /// pass reads the decision back off the driver.
    pub(in crate::window) fn tick_field_party_hud(&mut self) {
        // Retail's scene-change and player-engaged rearm terms, the step
        // the browser play page runs too.
        legaia_engine_screens::field_screens::field_party_hud_rearm(
            &mut self.field_party_hud,
            &mut self.field_party_hud_scene,
            &self.session.host,
        );
        // A capture taken where a gate is met (a script or battle phase)
        // has no tick to phase-align to: `capture_tick` is only its
        // deadline. A retail countdown of `0` there is a drawn readout, so
        // the countdown is pinned at `0` instead of held to the deadline.
        let gated_drawn = self.screenshot.as_ref().is_some_and(|sc| {
            (sc.script_gate.is_some() || sc.phase_gate.is_some()) && sc.hud_countdown == Some(0)
        });
        // Capture harness: phase-align the countdown to the retail state
        // being compared (`LEGAIA_HUD_COUNTDOWN`).
        if let Some(sc) = self.screenshot.as_ref()
            && let Some(n) = sc.hud_countdown
            && !gated_drawn
        {
            let mode = legaia_engine_world_views::world_map_panel_host::field_hud_view_mode(
                &self.session.host.world,
            );
            let idle = legaia_engine_field::world_map_panel_actors::hud_idle_frames(mode, false);
            if legaia_engine_field::world_map_panel_host::hud_phase_hold(
                self.tick_no,
                sc.capture_tick,
                n,
                idle,
            ) {
                self.field_party_hud.rearm();
            }
        }
        let suppressed = self.field_party_hud_suppressed();
        let projected_y = if suppressed {
            None
        } else {
            self.field_hud_projected_player_y()
        };
        legaia_engine_screens::field_screens::field_party_hud_tick(
            &mut self.field_party_hud,
            &self.session.host.world,
            suppressed,
            projected_y,
        );
        legaia_engine_screens::field_screens::field_party_hud_note_cost(
            &self.field_party_hud,
            &mut self.session.host.world,
            suppressed,
        );
        // The overworld's idle (`0xA0`) outlasts the run before the capture
        // tick, so the rearm hold above cannot reach a short retail
        // countdown on its own: clamp the running countdown as well.
        if let Some(sc) = self.screenshot.as_ref()
            && let Some(n) = sc.hud_countdown
            && let Some(cap) = legaia_engine_field::world_map_panel_host::hud_countdown_cap(
                self.tick_no,
                sc.capture_tick,
                n,
            )
        {
            self.field_party_hud.cap_countdown(cap);
        }
        if gated_drawn {
            self.field_party_hud.cap_countdown(0);
        }
    }

    /// The stage row the field party HUD draws at this frame, or `None`
    /// when it draws nothing: the kernel's decision is anything but `Draw`,
    /// or one of this window's own layers has the readout step aside.
    pub(in crate::window) fn field_party_hud_row(&self) -> Option<i16> {
        // Ask the suppress gate on the DRAW path too, not only on the tick.
        // Retail evaluates it once because `FUN_801D0D38` is both halves in
        // one function; the port splits them, and a split decision is only
        // as fresh as the last frame on which the host reached the tick. Any
        // arm that short-circuits the frame path without short-circuiting the
        // draw then paints the kernel's last pre-suppression answer - which
        // is exactly how this readout came to sit under the pause menu.
        if self.field_party_hud_suppressed() {
            return None;
        }
        // The `F12` panel's plate sits over the readout, and its bright
        // digits and dark backing showed through between the rows (most of
        // all on the light plate). The draw alone steps aside: the readout's
        // own state machine keeps ticking as it would, so it comes back in
        // place when the panel closes.
        if self.hotkey_help {
            return None;
        }
        // The Multiplayer screen covers the stage with its own backdrop, and
        // the readout drew over its title and its player list.
        if self.multiplayer_screen_up() {
            return None;
        }
        // The developer menu lists its rows in this same corner, and the two
        // drawn through each other read as neither.
        if !self.dev_menu_draws.is_empty() {
            return None;
        }
        match self.field_party_hud.decision() {
            Some(legaia_engine_field::world_map_panel_actors::HudDecision::Draw { y }) => Some(y),
            _ => None,
        }
    }

    /// The field HUD's two draw halves for this frame: the party readout
    /// when it draws ([`Self::field_party_hud_row`]), then a scripted
    /// countdown's clock, which has no idle gate.
    pub(in crate::window) fn field_party_hud_draws(
        &self,
        w: u32,
        h: u32,
    ) -> legaia_engine_ui::BattleHudDraws {
        let chrome = self.save_menu.as_ref().map(|a| &a.rects);
        let mut out = self
            .field_party_hud_row()
            .map(|y| {
                legaia_engine_screens::field_screens::field_party_hud_draws(
                    &self.session.host.world,
                    &self.font,
                    legaia_engine_screens::field_screens::FieldHudSources {
                        chrome,
                        scrim_src: self.save_menu.as_ref().and_then(|a| a.solid),
                        solid_src: self.battle_hud_solid_src(),
                    },
                    y,
                    w,
                    h,
                )
            })
            .unwrap_or_default();
        let clock = legaia_engine_screens::field_screens::countdown_clock_draws(
            &self.session.host.world,
            &self.font,
            chrome,
            self.window_panel_owns_frame(),
            w,
            h,
        );
        out.sprites.extend(clock.sprites);
        out.text.extend(clock.text);
        out
    }
}

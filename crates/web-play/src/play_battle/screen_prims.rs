//! Screen-space PSX primitives: the field-to-battle intro emitter, the frame
//! grab it captures, and the prim buffers the page uploads.

use super::*;

// ---------------------------------------------------------------------------
// Screen-space PSX primitives (the field-to-battle transition)
// ---------------------------------------------------------------------------

impl LegaiaRuntime {
    /// Arm, advance or drop the field-to-battle intro emitter so it tracks
    /// the encounter session's `Transition` phase, and cache this frame's
    /// ordered geometry for the page's screen-prim pass.
    ///
    /// The browser twin of the native window's `take_battle_intro_frame`.
    /// The *simulation* half was always shared - `World::tick_encounter` runs
    /// `tick_transition` on both hosts, so the clock, the BGM swap and the
    /// battle that opens never differed - and the *emitter* is shared now
    /// too ([`legaia_render_kernels::battle_intro`]): all five style bodies (the
    /// confetti, the shattering tiles, the curtain strips, the swirl fan)
    /// plus the backdrop and the fade come out of the same `BattleIntro` the
    /// native window ticks. What stays per-host is the readback that lands
    /// the captured field frame the styles sample: the native window
    /// re-renders offscreen, this page hands its own drawn frame to
    /// [`Self::play_intro_land_capture`] via `gl.readPixels`.
    ///
    /// Called once per simulation tick - the emitter advances working sets,
    /// so the per-frame accessors below must read a cache rather than
    /// re-tick.
    pub(crate) fn tick_battle_intro(&mut self) {
        // Each layer this page projects itself, in a struct whose ORDER is
        // not decided here: `screen_layers::compose_screen_prims` (the native
        // window's composer too) appends them, plus every layer the world
        // decides alone - the fades, the pushes, the cinematic bars, the
        // PROT-0900 widgets, the Arts banner, the Cross Beam, the shop's
        // opening fade and the pause wipe.
        // The capture frame carries no transition layer. The page reads the
        // emitter's one-shot capture back off the frame it draws, after every
        // other layer (`play-view-frame.js`), so that frame has to be the
        // field as the player sees it - the fog-pool particles, the drop
        // shadows, the light pools, the volumetric fog, the enhanced
        // lighting - and not the transition's own backdrop or strips, which
        // sample the capture rather than belong to it. The native window
        // composes its capture target the same way (`render_scene_frame`).
        let transition = self.tick_battle_intro_prims().unwrap_or_default();
        // Only for a host that reads back: one that never lands the capture
        // would otherwise lose the whole transition, not one frame.
        let transition = if self.intro_readback && self.play_intro_wants_capture() {
            Vec::new()
        } else {
            transition
        };
        let host = legaia_engine_screens::screen_layers::HostScreenPrims {
            transition,
            // The weapon-trail bands, the move-FX afterimage streak and
            // the Theeder beam: one placement and projection, the native
            // window's too (`engine-screens::battle_fx`).
            // In PSX mode each packet is depth-tested at its own link, as
            // the bodies around it are drawn (the window's rule too).
            battle_fx: self
                .scene_host
                .host()
                .map(|h| {
                    legaia_engine_screens::battle_fx::battle_fx_prims_by_link(
                        &h.world,
                        self.page_toggles.psx_render,
                    )
                })
                .unwrap_or_default(),
            field_fog: self.tick_field_fog_prims(),
            drop_shadows: self.field_drop_shadow_prims(),
            move_strips: self.tick_move_strip_prims(),
            field_lights: self.field_light_prims(),
            theeder: self
                .scene_host
                .host()
                .map(|h| {
                    legaia_engine_screens::battle_fx::theeder_prims_by_link(
                        &h.world,
                        self.page_toggles.psx_render,
                    )
                })
                .unwrap_or_default(),
            value_readout: self.battle_value_readout_prims(),
            dance_countin: self
                .scene_host
                .host()
                .map(|h| {
                    legaia_engine_screens::minigame_hud::dance_countin_prims(
                        &h.world.minigames,
                        self.side_room(),
                    )
                })
                .unwrap_or_default(),
            dance_hud: self
                .scene_host
                .host()
                .map(|h| legaia_engine_screens::minigame_hud::dance_hud_prims(&h.world.minigames))
                .unwrap_or_default(),
            baka_hud: self.baka_hud_prims(),
            slot_cabinet: self.slot_cabinet_prims(),
            slot_paylines: self.slot_payline_prims(),
            fishing_line: self.fishing_line_prims(),
            fishing_hud: self.fishing_hud_sprite_prims(),
            world_map_markers: self.world_map_marker_prims(),
            world_map_sky: self.world_map_sky_prims(),
            pack_mode_world: self.pack_mode_world_prims(),
            // Read fresh at each composition (`rebuild_screen_geom`): it
            // moves after the tick that builds these.
            cast_curtain: 0.0,
            card_fade: 0,
            display_w: self.screen_display_w(),
            line_walk: legaia_engine_screens::screen_layers::line_walk(
                self.page_toggles.psx_render,
            ),
        };
        // A battle frame's depth-tested screen primitives (the linked trail
        // and streak, the cast ribbons) carry the battle view-projection's
        // depth: the screen-prim pass inverts it through this pair, not the
        // last field projection's.
        if let Some(h) = self.scene_host.host()
            && h.world.mode == legaia_engine_mode::mode::SceneMode::Battle
        {
            let vp = legaia_engine_screens::battle_fx::battle_fx_vp(&h.world);
            self.fx_depth_affine =
                Some(legaia_engine_field::overworld_draw_order::depth_affine(&vp));
        }
        // A pack game's pieces carry the depth of its own view. The fog step
        // that records the field's does not run under a game, so a game
        // entered before the first field frame had none and drew nothing.
        if let Some(affine) = self
            .host_view_at(self.field_pass_box())
            .and_then(|v| v.pack_mode_depth_affine())
        {
            self.fx_depth_affine = Some(affine);
        }
        self.screen_prims_base = host;
        self.rebuild_screen_geom();
    }

    /// Compose this frame's screen primitives into the cached geometry: the
    /// tick's host layers ([`Self::tick_battle_intro`]) through the shared
    /// `screen_layers::compose_screen_prims`, with the world's live layers
    /// and the shop's opening fade / the pause wipe read now.
    ///
    /// Split out because the fades step with the shop and the pause menu,
    /// not with the field: the page skips `tick_frame` while a shop is up, so
    /// a fade built only on the tick was never drawn at all - the shop's
    /// first frames sat on the frozen field and then cut to black. The shop
    /// and menu steps call this after every tick they run.
    ///
    /// The two lists stay two: each goes through its own ordering-table walk
    /// and `over`'s runs follow `under`'s in one buffer, with the boundary
    /// handed to the page ([`Self::play_screen_prim_over_run_start`]). The
    /// page draws `under`, then its text layer, then `over` - the native
    /// window's present order, so a fade that covers the text covers it on
    /// both hosts.
    pub(crate) fn rebuild_screen_geom(&mut self) {
        use legaia_render_kernels::screen_prim::{
            DitherCut, DrawRun, PSX_DISPLAY_H, PSX_DISPLAY_W, append_geometry_each_cut,
            build_geometry_widened_cut, join_plain_sorted, split_backdrop, split_scene_sorted,
        };
        let widen = self.page_toggles.view_widen;
        // A draw-mode packet part of the way down a battle frame's table
        // (`World::battle_dither_cut`), as the native overlay staging marks it.
        let cut = self
            .scene_host
            .host()
            .and_then(|h| h.world.battle_dither_cut())
            .map(|through| DitherCut { through });
        let build_geometry = |list: &[legaia_render_kernels::screen_prim::ScreenPrim], w, h| {
            build_geometry_widened_cut(list, w, h, widen, cut)
        };
        let pause_wipe = self
            .scene_host
            .session()
            .and_then(|s| s.pause_wipe().curtain_level());
        let cast_curtain = self
            .scene_host
            .session()
            .map_or(0.0, |s| s.cast_pace().curtain());
        let card_fade = self.play_menu_sub_session().map_or(0, |s| s.card_fade());
        let (mut under, over) = match self.scene_host.host() {
            Some(h) => legaia_engine_screens::screen_layers::compose_screen_prims(
                &h.world,
                &self.menu,
                pause_wipe,
                legaia_engine_screens::screen_layers::HostScreenPrims {
                    cast_curtain,
                    card_fade,
                    ..self.screen_prims_base.clone()
                },
            ),
            None => (Vec::new(), Vec::new()),
        };
        // A cast's frames build on the last one under PSX rasterisation, the
        // one mode whose target outlives a frame on either host
        // (`LegaiaRuntime::play_cast_frame_persists`), and the armed wash drains
        // what they hold from under the scene.
        if self.page_toggles.psx_render
            && let Some(h) = self.scene_host.host()
            && h.world.cast_frame_persists()
        {
            under.extend(h.world.cast_armed_wash_prim());
        }
        // The multiplayer room screen / roaming panel, as the native window
        // appends it.
        under.extend(self.netplay_prims());
        let count = under.len() + over.len();
        if count == 0 {
            self.battle_intro_geom = None;
            self.screen_over_run_start = 0;
            self.screen_backdrop_run_end = 0;
            self.screen_sorted.clear();
            return;
        }
        // The display the list was composed for: the stage, or the slot
        // machine's 640-wide mode under PSX rasterisation.
        let w = self.screen_prims_base.display_w.max(PSX_DISPLAY_W as u32);
        let h = PSX_DISPLAY_H as u32;
        // `under`'s backdrops lead the buffer as their own list: the page
        // draws them before the 3D scene, as the native renderer does.
        let (backdrop, under) = split_backdrop(&under);
        let mut geom = build_geometry(&backdrop, w, h);
        self.screen_backdrop_run_end = geom.runs.len() as u32;
        let append =
            |geom: &mut legaia_render_kernels::screen_prim::OverlayGeometry,
             list: &[legaia_render_kernels::screen_prim::ScreenPrim]| {
                if list.is_empty() {
                    return;
                }
                let top = build_geometry(list, w, h);
                let (vertex_base, index_base) =
                    (geom.vertices.len() as u32, geom.indices.len() as u32);
                geom.vertices.extend(top.vertices);
                geom.indices
                    .extend(top.indices.into_iter().map(|i| i + vertex_base));
                geom.runs.extend(top.runs.into_iter().map(|r| DrawRun {
                    index_start: r.index_start + index_base,
                    ..r
                }));
            };
        // The scene-sorted primitives (the actors' drop shadows) follow the
        // backdrops, each staged alone so the page's blend pass can draw it
        // at its own key, as the native renderer's does.
        let (sorted, under) = split_scene_sorted(&under);
        self.screen_sorted.clear();
        let mut spans = Vec::with_capacity(sorted.len());
        append_geometry_each_cut(&mut geom, &sorted, w, h, widen, cut, |k, runs| {
            spans.push((k, runs))
        });
        join_plain_sorted(&mut geom, &sorted, &mut spans);
        for (k, runs) in spans {
            let rect = ndc_box(
                geom.runs[runs.clone()]
                    .iter()
                    .flat_map(|r| {
                        let i = r.index_start as usize;
                        &geom.indices[i..i + r.index_count as usize]
                    })
                    .map(|&i| &geom.vertices[i as usize]),
            );
            let (Some(key), Some(rect)) = (sorted[k].scene_key(), rect) else {
                continue;
            };
            self.screen_sorted.push([
                key,
                runs.start as f32,
                runs.end as f32,
                rect[0],
                rect[1],
                rect[2],
                rect[3],
            ]);
        }
        append(&mut geom, &under);
        self.screen_over_run_start = geom.runs.len() as u32;
        append(&mut geom, &over);
        self.battle_intro_geom = Some((count as u32, geom));
    }

    /// The intro emitter's half of [`Self::tick_battle_intro`]: arm /
    /// advance / drop the emitter, return this frame's primitives (`None`
    /// outside a transition or before the entity's first tick).
    fn tick_battle_intro_prims(
        &mut self,
    ) -> Option<Vec<legaia_render_kernels::screen_prim::ScreenPrim>> {
        use legaia_engine_session::battle_intro::{BattleIntroStep, step_battle_intro};
        let Some(host) = self.scene_host.host() else {
            self.drop_battle_intro();
            return None;
        };
        // The arming and the clock step are the step both hosts run;
        // `gl.readPixels` hands capture rows bottom-up, so the emitter flips
        // them.
        let held = |i: &Option<_>| {
            i.as_ref()
                .is_some_and(legaia_render_kernels::battle_intro::BattleIntro::field_held)
        };
        let was_held = held(&self.battle_intro);
        match step_battle_intro(
            host,
            &mut self.battle_intro,
            true,
            self.page_toggles.view_widen,
        ) {
            BattleIntroStep::Idle { dropped } => {
                if dropped {
                    self.mark_field_vram_swapped();
                }
                self.battle_intro_geom = None;
                None
            }
            // Armed but the entity has not ticked yet: keep the emitter,
            // show nothing this frame.
            BattleIntroStep::Pending => None,
            BattleIntroStep::Frame { prims, .. } => {
                // The curtain's CPU two-pass composition (and nothing else,
                // for the other styles) changes the captured page per frame;
                // the page re-uploads through the same dirty flag the field
                // CLUT effects use.
                if self
                    .battle_intro
                    .as_mut()
                    .and_then(|i| i.refresh_captured_page())
                    .is_some()
                {
                    self.field_vram_dirty = true;
                }
                if was_held != held(&self.battle_intro) {
                    self.mark_field_vram_swapped();
                }
                Some(prims)
            }
        }
    }

    /// Tear the emitter down when the transition ends (battle handoff, or a
    /// cancelled session). The captured VRAM clone drops with it, so
    /// [`Self::field_vram_bytes`] snaps back to the pristine scene page - the
    /// dirty flag makes the page re-upload it (the battle branch uploads its
    /// own VRAM on entry either way).
    fn drop_battle_intro(&mut self) {
        if self.battle_intro.take().is_some() {
            self.mark_field_vram_swapped();
        }
        self.battle_intro_geom = None;
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Declare that this page answers [`Self::play_intro_wants_capture`] by
    /// reading its finished frame back. The arming frame is then composed
    /// without the transition layer, so the readback sees the field as the
    /// player saw it; without the declaration the transition draws from its
    /// first frame, as on a host that has no readback.
    pub fn play_set_intro_readback(&mut self, on: bool) {
        self.intro_readback = on;
    }

    /// Whether the armed transition still needs its one-shot field-frame
    /// capture. The page answers by reading back its own finished frame
    /// (`gl.readPixels` after the 3D pass, the volumetric fog and both
    /// screen-prim lists - a frame [`Self::tick_battle_intro`] composed
    /// without the transition layer) and handing it to
    /// [`Self::play_intro_land_capture`].
    pub fn play_intro_wants_capture(&self) -> bool {
        self.battle_intro
            .as_ref()
            .map(|i| i.needs_capture())
            .unwrap_or(false)
    }

    /// What the display shows of the field while an encounter opens
    /// (`World::intro_picture`): `0` the frame as drawn, `1` drawn and kept
    /// for the transition to sample, `2` the kept frame, held until the
    /// style has drawn. The page draws nothing on a `2`.
    pub fn play_intro_picture(&self) -> u8 {
        use legaia_engine_core::world::IntroPicture;
        let Some(host) = self.scene_host.host() else {
            return 0;
        };
        match host.world.intro_picture() {
            IntroPicture::Live => 0,
            IntroPicture::Keep => 1,
            IntroPicture::Held => 2,
            IntroPicture::Style => match &self.battle_intro {
                Some(i) if !i.field_held() => 0,
                _ => 2,
            },
        }
    }

    /// Whether a field-VM `43 12` copy is waiting on the drawn frame
    /// (`World::framebuffer_grab_pending` - the ending vignettes' photo
    /// grab). The page answers like the transition capture: read back its
    /// finished frame (after the volumetric fog and both screen-prim lists)
    /// and hand it to [`Self::play_land_frame_grab`].
    pub fn play_frame_grab_pending(&self) -> bool {
        self.scene_host
            .host()
            .is_some_and(|h| h.world.framebuffer_grab_pending())
    }

    /// Land the drawn frame (RGBA readback, bottom-up rows, WebGL order) in
    /// the scene VRAM's display page and release the held copy, which the
    /// next field-VRAM pass runs - the native window's twin of the same
    /// handshake (`legaia_render_kernels::vram_capture::land_display_frame`).
    pub fn play_land_frame_grab(&mut self, rgba: &[u8], width: u32, height: u32) {
        let row = width as usize * 4;
        if row == 0 || rgba.len() < row * height as usize {
            return;
        }
        let flipped: Vec<u8> = rgba[..row * height as usize]
            .chunks_exact(row)
            .rev()
            .flatten()
            .copied()
            .collect();
        let Some(host) = self.scene_host.host_mut() else {
            return;
        };
        let Some(res) = host.resources.as_mut() else {
            return;
        };
        legaia_render_kernels::vram_capture::land_display_frame(
            &flipped,
            width,
            height,
            &mut res.vram,
        );
        host.world.land_framebuffer();
        self.field_vram_dirty = true;
    }

    /// Land the field-frame capture: blit the RGBA readback (bottom-up rows,
    /// WebGL order) into the texture-page rects the armed style samples,
    /// inside a clone of the scene VRAM. From this call on
    /// [`Self::field_vram_bytes`] returns the captured page - the page
    /// should re-upload it immediately so the first styled frame samples the
    /// field, not stale texels.
    pub fn play_intro_land_capture(&mut self, rgba: &[u8], width: u32, height: u32) {
        let Some(mut intro) = self.battle_intro.take() else {
            return;
        };
        // The canvas is the widened view (widescreen): its centred 4:3
        // column lands where retail's capture does, and the tile shatter's
        // margin columns take the rest.
        let widen = self.page_toggles.view_widen;
        if let Some(r) = self.res() {
            intro.land_capture_rgba_widened(rgba, width, height, &r.vram, widen);
        }
        // Run the landing frame's compose immediately (the curtain's
        // intermediate; a no-op for the other styles): this frame's strips
        // were staged by the tick that ran before the capture existed, and
        // they sample the intermediate the moment the page re-uploads.
        let _ = intro.refresh_captured_page();
        self.battle_intro = Some(intro);
    }

    /// Which CLUT animator the scene rebuild installed: `0` none, `1` the
    /// slot-5 / type-6 **walker**, `2` the legacy **ocean-head** fallback
    /// (`ClutWalkAnim::Ocean`). The two are exclusive - the animator holds one
    /// `ClutWalkAnim` - so there is no combined value.
    ///
    /// A diagnostic, and specifically a *negative* one: the ocean fallback is
    /// the arm for a kingdom bundle whose slot-5 walker table does not parse,
    /// and every retail kingdom ships one - so a ladder that enters a kingdom
    /// scene and reads `1` here is measuring that no shipped content reaches
    /// the ocean fallback at all.
    pub fn play_field_anim_kind(&self) -> u32 {
        self.field_vram_anim
            .as_ref()
            .map(|a| a.kind_code())
            .unwrap_or(0)
    }

    /// How many field screen-effect washes the world published this frame
    /// (`World::screen_tint_push_args`), i.e. how many of this frame's
    /// screen primitives are op-`0x34`-sub-0 colour-tween pushes.
    ///
    /// The page-side twin of `play_fog_stats`: a diagnostic read of the
    /// producer, so a ladder can tell "the pass carries N prims" apart from
    /// "the pass carries the wash".
    pub fn play_screen_effect_push_count(&self) -> u32 {
        self.scene_host
            .host()
            .map(|h| h.world.screen_tint_push_args().len() as u32)
            .unwrap_or(0)
    }

    /// This frame's screen-effect pushes that wash over the **text layer**
    /// (`legaia_render_kernels::screen_prim::text_layer_washes`), as
    /// `[[abr, r, g, b], ...]` in draw order; `[]` when none does.
    ///
    /// Retail links every glyph at OT bucket `1` and a push at bucket `0`
    /// draws over it - the opening's `34 05` push to black dims the crawl
    /// with the scene. The GL pass draws every push over the scene, but the
    /// page's text is a 2D canvas above the GL canvas, so the page applies
    /// these to that canvas's own pixels (`wash_channel`'s equations) - the
    /// native window draws the same pushes as primitives over its text.
    pub fn play_text_layer_washes_json(&self) -> String {
        let washes = self
            .scene_host
            .host()
            .map(|h| {
                let mut w = legaia_render_kernels::screen_prim::text_layer_washes(
                    &h.world.screen_tint_push_args(),
                );
                // The world's one live fade washes the text too when its
                // ordering-table id is in front of the text's bucket (a
                // field warp's id `0`); the summon band's flashes (id `1`)
                // stay under it. The native window makes the same split.
                for (rgb, abr, ot) in h.world.screen_fade_draws() {
                    if legaia_render_kernels::screen_prim::push_covers_text(
                        i16::try_from(ot).unwrap_or(i16::MAX),
                    ) {
                        w.push((abr, [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]));
                    }
                }
                w
            })
            .unwrap_or_default();
        serde_json::to_string(
            &washes
                .iter()
                .map(|(abr, [r, g, b])| [*abr, *r, *g, *b])
                .collect::<Vec<_>>(),
        )
        .unwrap_or_else(|_| "[]".to_string())
    }

    /// The width of the display this frame draws (`screen_display_w`): `640`
    /// in the slot machine's hi-res mode under PSX rasterisation, where the
    /// page's canvas is that display and the screen primitives come in its
    /// pixels, `320` otherwise.
    pub fn play_screen_display_width(&self) -> u32 {
        self.screen_display_w()
    }

    /// The height of the display this frame draws: `480` on the boot logo
    /// pass's own display under PSX rasterisation (the canvas is then that
    /// 640x480 display), `240` otherwise.
    pub fn play_screen_display_height(&self) -> u32 {
        self.screen_display_h()
    }

    /// How many screen-space PSX primitives this frame carries. `0` is the
    /// page's early-out (every frame outside a transition).
    pub fn play_screen_prim_count(&self) -> u32 {
        self.battle_intro_geom
            .as_ref()
            .map(|(n, _)| *n)
            .unwrap_or(0)
    }

    /// The screen-prim vertex stream as raw bytes, in the shared
    /// `ScreenVertex` layout: stride 48, `pos: vec2<f32>` (already NDC) at 0,
    /// `uv: vec2<f32>` at 8, `cba_tsb: vec2<u32>` at 16, `color: vec4<f32>` at
    /// 24, `flags: u32` at 40 (bit 0 = textured, bit 1 = depth-tested),
    /// `depth: f32` at 44. The same bytes the native
    /// renderer maps into its wgpu vertex buffer.
    ///
    /// The page never sees the primitive list, only its output: the
    /// ordering-table walk (farthest bucket first, LIFO within a bucket) is
    /// baked into the index buffer by the **shared** builder before the data
    /// crosses the WASM boundary, so there is no second place for a host to
    /// order these and no way for the two hosts to disagree about it.
    ///
    /// Under PSX mode every vertex leaves with the rule bits the native
    /// renderer's staging stamps ([`Self::psx_screen_rule_flags`]), which the
    /// page's shader reads for a Gouraud quad's dither.
    pub fn play_screen_prim_vertex_bytes(&self) -> Vec<u8> {
        self.battle_intro_geom
            .as_ref()
            .map(|(_, g)| g.vertex_bytes_with_flags(self.psx_screen_rule_flags()))
            .unwrap_or_default()
    }

    /// PSX mode's screen-vertex rule bits, the kernel's one decision
    /// (`screen_prim::psx_rule_flags`) for the console's rule: none off PSX
    /// mode, the dither table only with the game's dither word up
    /// ([`Self::play_draw_dither`]). The native renderer's overlay staging
    /// stamps the same bits.
    pub(crate) fn psx_screen_rule_flags(&self) -> u32 {
        use legaia_render_kernels::screen_prim::{PsxScreenRule, psx_rule_flags};
        let rule = if self.page_toggles.psx_render {
            PsxScreenRule::Gpu
        } else {
            PsxScreenRule::Off
        };
        psx_rule_flags(rule, self.play_draw_dither())
    }

    /// The screen-prim triangle index buffer, already in ordering-table draw
    /// order.
    pub fn play_screen_prim_indices(&self) -> Vec<u32> {
        self.battle_intro_geom
            .as_ref()
            .map(|(_, g)| g.indices.clone())
            .unwrap_or_default()
    }

    /// How many of [`Self::play_screen_prim_runs`]' runs - the first ones -
    /// are the **backdrops** (`screen_prim::split_backdrop`): primitives at
    /// the far plane, retail's farthest ordering-table bucket, which the page
    /// draws after its clear and before the 3D scene so a blended scene
    /// primitive lands over them. Runs `[n, over_run_start)` are the rest of
    /// the under list.
    pub fn play_screen_prim_backdrop_run_end(&self) -> u32 {
        self.screen_backdrop_run_end
    }

    /// The scene-sorted screen primitives (the actors' drop shadows,
    /// `screen_prim::split_scene_sorted`), seven words each: the depth key
    /// (the clip `w` the page's blend pass keys its scene prims by), the run
    /// span `[start, end)` - which follows the backdrops - and the NDC box
    /// `x0, y0, x1, y1`. The page draws each inside its blend pass at its
    /// key; runs it did not draw there are the under list's first ones.
    pub fn play_screen_prim_sorted(&self) -> Vec<f32> {
        if self.battle_intro_geom.is_none() {
            return Vec::new();
        }
        self.screen_sorted.iter().flatten().copied().collect()
    }

    /// How many of [`Self::play_screen_prim_runs`]' runs belong to the
    /// **under** list: the page draws its backdrops
    /// ([`Self::play_screen_prim_backdrop_run_end`]) before the 3D scene, the
    /// rest of runs `[0, n)` after it, its text layer next, and runs
    /// `[n, ..)` - the `over` list - last. The
    /// split is `screen_layers::compose_screen_prims`' own, which follows
    /// retail's text bucket (`screen_prim::TEXT_OT_BUCKET`).
    pub fn play_screen_prim_over_run_start(&self) -> u32 {
        self.screen_over_run_start
    }

    /// The stamp of this frame's screen-primitive answer (`ExactStamps`): the
    /// same non-zero number while every export the page stages it from
    /// (vertex bytes, indices, runs, the backdrop and over splits, the sorted
    /// primitives and the depth affine) is word for word the last one asked
    /// about, so the page keeps what it uploaded; `0` with no primitives.
    pub fn play_screen_prim_stamp(&mut self) -> u32 {
        if self.play_screen_prim_count() == 0 {
            return 0;
        }
        let mut key = crate::play::exact_actors::ExactKey::default();
        let vb = self.play_screen_prim_vertex_bytes();
        let idx = self.play_screen_prim_indices();
        let runs = self.play_screen_prim_runs();
        key.bytes(&vb)
            .words(&[idx.len() as u32])
            .words(&idx)
            .words(&[runs.len() as u32])
            .words(&runs)
            .words(&[
                self.play_screen_prim_backdrop_run_end(),
                self.play_screen_prim_over_run_start(),
            ]);
        let sorted = self.play_screen_prim_sorted();
        let affine = self.play_fx_depth_affine();
        key.words(&[sorted.len() as u32])
            .floats(&sorted)
            .words(&[affine.len() as u32])
            .floats(&affine);
        self.exact_stamps
            .stamp(crate::play::exact_actors::EXACT_SLOT_SCREEN, key)
    }

    /// The screen-prim run table, flattened to
    /// `[class_code, index_start, index_count]` triples. `class_code` is
    /// `legaia_render_kernels::screen_prim::BlendClass::code`: `0` = opaque,
    /// `1 + abr_mode` = semi-transparent - so `0` stays reserved for "no
    /// blending" and an ABR-0 (`0.5B + 0.5F`) run cannot be read as one.
    pub fn play_screen_prim_runs(&self) -> Vec<u32> {
        self.battle_intro_geom
            .as_ref()
            .map(|(_, g)| g.run_words())
            .unwrap_or_default()
    }
}

/// The NDC box of a staged primitive's corners, `None` for none.
fn ndc_box<'a>(
    mut verts: impl Iterator<Item = &'a legaia_render_kernels::screen_prim::ScreenVertex>,
) -> Option<[f32; 4]> {
    let first = verts.next()?;
    Some(verts.fold(
        [first.pos[0], first.pos[1], first.pos[0], first.pos[1]],
        |b, v| {
            [
                b[0].min(v.pos[0]),
                b[1].min(v.pos[1]),
                b[2].max(v.pos[0]),
                b[3].max(v.pos[1]),
            ]
        },
    ))
}

#[cfg(test)]
mod sorted_tests {
    use super::*;

    /// A field frame's drop shadows reach the page as scene-sorted runs:
    /// staged right after the backdrops, each with a key and an NDC box, and
    /// the under list's runs start past them.
    #[test]
    fn field_drop_shadows_stage_as_scene_sorted_runs() {
        let Ok(disc) = std::env::var("LEGAIA_DISC_BIN") else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
            return;
        };
        let Ok(bytes) = std::fs::read(&disc) else {
            eprintln!("[skip] disc unreadable");
            return;
        };
        let mut rt = LegaiaRuntime::new();
        rt.load_disc(bytes, String::new()).expect("load disc");
        rt.enter_field("town01").expect("enter town01");
        for _ in 0..30 {
            rt.tick_frame().expect("tick");
        }
        rt.rebuild_screen_geom();
        let words = rt.play_screen_prim_sorted();
        assert!(
            !words.is_empty(),
            "the player's blob stages as scene-sorted runs"
        );
        assert_eq!(words.len() % 7, 0);
        let back = rt.play_screen_prim_backdrop_run_end() as f32;
        let over = rt.play_screen_prim_over_run_start() as f32;
        let mut next = back;
        for w in words.chunks(7) {
            assert!(w[0] > 0.0, "a key in front of the eye: {w:?}");
            assert_eq!(w[1], next, "each blob cell's runs follow the last: {w:?}");
            assert!(w[2] > w[1] && w[2] <= over, "{w:?}");
            assert!(w[3] <= w[5] && w[4] <= w[6], "an NDC box: {w:?}");
            next = w[2];
        }
        eprintln!("[ran] {} scene-sorted blob cells", words.len() / 7);
    }
}

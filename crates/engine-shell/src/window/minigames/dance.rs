//! The dance minigame on the play window: entry, the HUD art staging, and
//! the venue and cast uploads with their per-frame view refresh.

use super::*;

impl PlayWindowApp {
    /// Load the dance overlay and arm a run on `mode`'s floor. The world
    /// stages the pre-song **count-in** (retail `FUN_801cf470` runs its
    /// below-10 states - the `1 2 3 READY... GO!` banner - before the beat
    /// clock starts) and starts the song when it clears.
    ///
    /// The entry is `SceneHost::start_dance_mode`, shared with the play
    /// page's picker.
    pub(in crate::window) fn start_dance_minigame_mode(
        &mut self,
        mode: legaia_engine_minigames::dance::DanceMode,
    ) -> bool {
        // The scene host's entry, the one the play page's picker takes: the
        // overlay, the chart for `mode`, the hall's clip bank and SFX bundle,
        // then `World::enter_dance` (the count-in, the how-to tutorial actor
        // and the pending song id).
        let entered = self.session.host.start_dance_mode(mode);
        if !entered {
            log::warn!("dance: overlay 0980 did not read or its step chart did not parse");
        }
        entered
    }
}

impl PlayWindowApp {
    /// Put the dance hall's own HUD texture page into the VRAM this window is
    /// drawing with for as long as a dance runs, and take it back on the way
    /// out.
    ///
    /// Retail has the page because the dance **is** the hall scene: its whole
    /// texture set is resident before the minigame starts. The port hosts the
    /// session over whichever scene the player walked in from, so the 4bpp
    /// page the widget table names holds that scene's texels and every HUD
    /// quad sampled nothing. The fix is residency, not a draw call - which is
    /// why the count-in banner had been text on both hosts with its geometry
    /// fully pinned.
    ///
    /// Only the rects the run's own widget table names are staged
    /// ([`DanceGame::hud_vram_rects`](legaia_engine_minigames::dance::DanceGame::hud_vram_rects)),
    /// because the suspended scene keeps rendering behind the HUD and the rest
    /// of that pack targets the columns a field texture pack occupies. The
    /// pristine copy is kept so the field VRAM is exact on exit rather than
    /// re-derived - the same shape the battle path uses for its own throwaway
    /// injection.
    pub(super) fn stage_dance_hud_art(&mut self) {
        // The venue owns its own VRAM, HUD page included: nothing to stage
        // over the field, and the residency claim is the venue build's.
        if let Some(g) = self.dance_venue_gpu.as_ref() {
            self.session.host.world.minigames.dance_hud_art_staged = g.hud_staged;
            return;
        }
        let in_dance = self.session.host.world.mode == SceneMode::Dance;
        if !in_dance {
            // Leaving edge: the field VRAM goes back byte for byte.
            if let Some(clean) = self.dance_vram_restore.take() {
                self.cpu_vram_base = Some(clean);
                self.upload_cpu_vram();
            }
            self.session.host.world.minigames.dance_hud_art_staged = false;
            return;
        }
        if self.dance_vram_restore.is_some() {
            return;
        }
        let Some(rects) = self
            .session
            .host
            .world
            .minigames
            .dance
            .as_ref()
            .map(|g| g.hud_vram_rects())
        else {
            return;
        };
        let Some(base) = self.cpu_vram_base.as_ref() else {
            return;
        };
        let clean = base.clone();
        let mut staged = base.clone();
        let n = legaia_engine_minigame_scenes::dance_hud_art::stage_dance_hud_vram(
            &self.session.host.index,
            &rects,
            &mut staged,
        );
        if n == 0 {
            // No page, no residency claim: the hosts fall back to the
            // placeholder letterforms together.
            log::warn!("play-window: dance HUD page not staged (PROT entry absent or unpacked 0)");
            return;
        }
        log::info!(
            "play-window: dance HUD page staged ({n} TIM(s), {} rect(s))",
            rects.len()
        );
        self.cpu_vram_base = Some(staged);
        self.upload_cpu_vram();
        self.dance_vram_restore = Some(clean);
        self.session.host.world.minigames.dance_hud_art_staged = true;
    }

    /// The dance entry's venue, once a frame: stage or restore the entry's
    /// globals through the shared kernel
    /// ([`legaia_engine_minigame_scenes::dance_venue::sync_dance_venue`] - block base,
    /// the session camera's view window, the venue camera the frame resolves
    /// through), then keep the GPU copy of the venue in step with the staging:
    /// built from [`legaia_engine_minigame_scenes::dance_venue::DanceVenue::build`] on a
    /// new generation, dropped the frame the teardown restores. The walked-in
    /// scene's render state is never rebuilt, so leaving the hall shows it
    /// exactly as it was.
    pub(in crate::window) fn sync_dance_venue(&mut self) {
        // The auto-end and the venue globals are the session's step
        // (`BootSession::step_dance_tail`), which the browser play page
        // runs too; what follows is this window's GPU copy.
        if let (Some(edge), _) = self.session.step_dance_tail() {
            log::info!("dance venue: {edge:?}");
        }
        let Some(generation) = self
            .session
            .host
            .world
            .minigames
            .dance_venue
            .map(|s| s.generation)
        else {
            self.dance_venue_gpu = None;
            self.session.host.world.restore_dance_ambient();
            if self.dance_cast_surface.has_assets() {
                self.dance_cast_surface.set_assets(None);
            }
            return;
        };
        if self
            .dance_venue_gpu
            .as_ref()
            .is_some_and(|g| g.generation == generation)
            || self.dance_venue_failed == Some(generation)
        {
            self.step_dance_venue_ambient();
            return;
        }
        match self.build_dance_venue_gpu(generation) {
            Some(g) => {
                log::info!(
                    "dance venue: {} textured + {} untextured triangles, hud page {}",
                    g.hall
                        .iter()
                        .map(|h| h.textured.indices.len() / 3)
                        .sum::<usize>(),
                    g.hall
                        .iter()
                        .map(|h| h.untextured.indices.len() / 3)
                        .sum::<usize>(),
                    g.hud_staged
                );
                self.dance_cast_surface.set_assets(g.cast_assets.clone());
                self.dance_venue_gpu = Some(g);
                self.stage_dance_venue_ambient();
            }
            None => {
                log::warn!("dance venue: build failed - the walked-in scene stays on screen");
                self.dance_venue_failed = Some(generation);
                self.dance_venue_gpu = None;
            }
        }
    }

    /// Install the hall's ambient tree off the venue block's stager bundle.
    fn stage_dance_venue_ambient(&mut self) {
        let bytes = legaia_engine_minigame_scenes::dance_venue::venue_stager_bytes(
            &self.session.host.index,
        );
        match bytes {
            Some(bytes) => {
                if let (Some(field), Some(g)) =
                    (self.cpu_vram_base.as_ref(), self.dance_venue_gpu.as_mut())
                {
                    self.session
                        .host
                        .world
                        .carry_walked_in_cells(field, &mut g.cpu_vram);
                }
                self.session.host.world.stage_dance_ambient(&bytes);
            }
            None => log::warn!("dance venue: no stager bundle, the hall stays unlit"),
        }
    }

    /// Run the hall's ambient tree on the venue's VRAM and put what it wrote
    /// on the GPU.
    fn step_dance_venue_ambient(&mut self) {
        let Some(g) = self.dance_venue_gpu.as_mut() else {
            return;
        };
        if !self.session.host.world.step_dance_ambient(&mut g.cpu_vram) {
            return;
        }
        if let Some(r) = self.win.renderer.as_ref() {
            match r.upload_vram(&g.cpu_vram) {
                Ok(v) => g.vram = v,
                Err(e) => log::warn!("dance venue: vram upload: {e:#}"),
            }
        }
    }

    pub(super) fn build_dance_venue_gpu(&self, generation: u32) -> Option<DanceVenueGpu> {
        use legaia_engine_minigame_scenes::dance_venue::DanceVenue;
        use legaia_overlay_images::static_overlay;
        let r = self.win.renderer.as_ref()?;
        let index = &self.session.host.index;
        let overlay = static_overlay::overlay_map()
            .by_prot_index(legaia_minigame_formats::dance_chart::DANCE_OVERLAY_PROT_INDEX as u32)
            .and_then(|rec| {
                let raw = index.entry_bytes_extended(rec.prot_index).ok()?;
                static_overlay::as_loaded(&raw, rec).ok()
            });
        let venue = DanceVenue::build(index, overlay.as_deref())?;
        // The floor's bodies draw off this same venue (its scene TMD pool and
        // choreography bank) plus kind 0's resident mesh (PROT 0874).
        let cast_assets = overlay
            .as_deref()
            .and_then(legaia_minigame_formats::dance_cast::parse)
            .and_then(|cast| {
                let pack = index
                    .entry_bytes(legaia_actor_formats::character_pack::PROT_ENTRY_INDEX)
                    .ok();
                legaia_engine_minigame_scenes::dance_cast_scene::DanceCastAssets::from_venue(
                    &venue,
                    &cast,
                    pack.as_deref().map(|p| p.as_slice()),
                    self.session.host.world.party_field_equip(),
                )
            })
            .map(std::sync::Arc::new);
        let res = &venue.resources;
        let vram = r
            .upload_vram(&res.vram)
            .map_err(|e| log::warn!("dance venue: vram upload: {e:#}"))
            .ok()?;
        let shade = VenueShade {
            light: legaia_render_kernels::field_light::FieldLight::MODE_INIT,
            psx: r.psx_mode(),
        };
        let mut built = VenueMeshCache::new();
        // Each record on its own, under its placement and link rule: a
        // record with flag `0x800` links at its farthest corner
        // (`FUN_80045194`), the rest at their corners' mean.
        let mut hall: Vec<super::VenueHallRecord> = Vec::with_capacity(venue.draws.len() + 1);
        for vd in &venue.draws {
            let mut h = super::VenueHallRecord {
                place: super::VenuePlace::of(vd),
                ..Default::default()
            };
            append_venue_draw(
                &venue,
                &mut built,
                vd,
                shade,
                &mut h.textured,
                &mut h.untextured,
            );
            if !h.textured.indices.is_empty() || !h.untextured.indices.is_empty() {
                hall.push(h);
            }
        }
        // The walk-ground heightfield, already in world space.
        if let Some(hf) = venue
            .scene
            .walk_heightfield(index)
            .ok()
            .flatten()
            .filter(|hf| !hf.indices.is_empty())
        {
            let v = super::super::geometry::heightfield_to_vram_mesh(&hf);
            let mut h = super::VenueHallRecord {
                place: super::VenuePlace {
                    psx: Mat4::IDENTITY,
                    clean: Mat4::IDENTITY,
                    order: 0,
                    draw: None,
                },
                ..Default::default()
            };
            let t = &mut h.textured;
            // PSX mode links the grid's cells and seats them on its emitter's
            // registers, as the field's ground (`field_ground::flat_refs`).
            if shade.psx {
                h.ground_refs = legaia_engine_scene::field_ground::flat_refs(&hf, &v.positions);
            }
            t.positions = v.positions.clone();
            t.world = v.positions;
            t.normals = v.normals;
            t.uvs = v.uvs;
            t.cba_tsb = v.cba_tsb;
            t.colors = v.colors;
            t.indices = v.indices;
            hall.push(h);
        }
        let markers = bake_venue_markers(&venue, &mut built, shade);
        let props = venue
            .props
            .iter()
            .map(|vd| super::VenuePropGpu {
                venue_draw: *vd,
                place: super::VenuePlace::of(vd),
                baked: std::collections::HashMap::new(),
                shown: None,
                gte_placed: false,
                textured_gpu: None,
                untextured_gpu: None,
            })
            .collect();
        Some(DanceVenueGpu {
            generation,
            shade,
            vram,
            cpu_vram: venue.resources.vram.clone(),
            hud_staged: venue.hud_staged,
            hall,
            markers,
            props,
            venue: Some(venue),
            cast_assets,
        })
    }

    /// Put the hall on the GPU for this frame's venue camera: only the
    /// triangles the PSX GPU draws from this eye
    /// ([`legaia_engine_minigame_scenes::dance_venue::psx_gpu_visible_indices`], the
    /// kernel the browser play page filters its baked hall through too).
    /// Re-uploads only when the kept set changes.
    pub(in crate::window) fn refresh_dance_venue_view(&mut self) {
        use legaia_engine_minigame_scenes::dance_venue as dv;
        let Some(camera) = self
            .session
            .host
            .world
            .minigames
            .dance_venue
            .as_ref()
            .map(|s| s.camera)
        else {
            return;
        };
        let (Some(r), Some(g)) = (self.win.renderer.as_ref(), self.dance_venue_gpu.as_mut()) else {
            return;
        };
        // A capture's own emulator drops polygons by its own limit.
        let gpu_visible = match r.psx_texel_rule() {
            legaia_engine_render::PsxTexelRule::PcsxRedux => dv::pcsx_gpu_visible_indices,
            _ => dv::psx_gpu_visible_indices,
        };
        let visible_indices = |place: &super::VenuePlace, world: &[[f32; 3]], indices: &[u32]| {
            if place.near_culled(&camera) {
                return Vec::new();
            }
            gpu_visible(&camera, world, [0.0; 3], indices)
        };
        for h in &mut g.hall {
            // The smoke columns turn with the camera.
            if let Some(vd) = h.place.draw.filter(|vd| vd.draw.view_skip != 0) {
                h.place = super::VenuePlace::facing(&vd, &camera);
                let p = vd.placement_from(&camera);
                let (t, c) = (&mut h.textured, &mut h.untextured);
                t.world = t.positions.iter().map(|&v| p.world(v)).collect();
                c.world = c.positions.iter().map(|&v| p.world(v)).collect();
            }
            let t = &h.textured;
            let kept = visible_indices(&h.place, &t.world, &t.indices);
            if h.textured_kept.as_ref() != Some(&kept) {
                h.textured_gpu = (!kept.is_empty())
                    .then(|| {
                        r.upload_vram_mesh_with_flat_refs(
                            &t.positions,
                            &t.uvs,
                            &t.cba_tsb,
                            &t.normals,
                            &t.colors,
                            &kept,
                            &h.ground_refs,
                            None,
                        )
                        .map_err(|e| log::warn!("dance venue: textured upload failed: {e:#}"))
                        .ok()
                    })
                    .flatten();
                h.textured_kept = Some(kept);
            }
            let c = &h.untextured;
            let kept = visible_indices(&h.place, &c.world, &c.indices);
            if h.untextured_kept.as_ref() != Some(&kept) {
                h.untextured_gpu = (!kept.is_empty())
                    .then(|| {
                        r.upload_color_mesh_blended(&c.positions, &c.colors, &kept, &c.blend)
                            .map_err(|e| log::warn!("dance venue: untextured upload failed: {e:#}"))
                            .ok()
                    })
                    .flatten();
                h.untextured_kept = Some(kept);
            }
        }
        // The step-marker tiles, on the mesh each one's flipbook staged.
        let game = self.session.host.world.minigames.dance.as_ref();
        for m in &mut g.markers {
            let bias = legaia_scene_formats::field_objects::FIELD_ACTOR_PACK_BIAS as i16;
            let slot = game
                .and_then(|d| d.step_marker_mesh(m.class))
                .map(|mesh| mesh - bias)
                .filter(|s| m.baked.contains_key(s))
                .unwrap_or(m.rest_slot);
            let Some((t, c)) = m.baked.get(&slot) else {
                continue;
            };
            let kept_t = visible_indices(&m.place, &t.world, &t.indices);
            let kept_c = visible_indices(&m.place, &c.world, &c.indices);
            if m.shown
                .as_ref()
                .is_some_and(|(s, kt, kc)| *s == slot && *kt == kept_t && *kc == kept_c)
            {
                continue;
            }
            m.textured_gpu = (!kept_t.is_empty())
                .then(|| {
                    r.upload_vram_mesh(
                        &t.positions,
                        &t.uvs,
                        &t.cba_tsb,
                        &t.normals,
                        &t.colors,
                        &kept_t,
                    )
                    .map_err(|e| log::warn!("dance marker: textured upload failed: {e:#}"))
                    .ok()
                })
                .flatten();
            m.untextured_gpu = (!kept_c.is_empty())
                .then(|| {
                    r.upload_color_mesh_blended(&c.positions, &c.colors, &kept_c, &c.blend)
                        .map_err(|e| log::warn!("dance marker: untextured upload failed: {e:#}"))
                        .ok()
                })
                .flatten();
            m.shown = Some((slot, kept_t, kept_c));
        }
        // The animated props, on the run's clip clock (frame `0` without a
        // run).
        let hall_props = game.map(|d| d.hall_props());
        let Some(venue) = g.venue.as_ref() else {
            return;
        };
        let shade = g.shade;
        let linked = legaia_engine_camera::psx_camera::fixed_point();
        let gte_place = legaia_render_kernels::gte::ActorGtePlace::new(&camera);
        for p in &mut g.props {
            let key = legaia_engine_minigame_scenes::dance_venue::prop_pose_key(
                p.venue_draw.draw.anim_id,
                hall_props,
            );
            let (t, c) = p.baked.entry(key).or_insert_with(|| {
                let (mut t, mut c) = Default::default();
                append_venue_prop(venue, &p.venue_draw, key, shade, &mut t, &mut c);
                (t, c)
            });
            // PSX mode poses each object through its own registers
            // (`VenueDraw::posed_gte`): the corners come back in world space,
            // where the frame's camera alone draws them.
            let gte = linked
                .then(|| {
                    let offsets = venue.prop_offsets_at(&p.venue_draw.draw, key)?;
                    let bones = p.venue_draw.posed_gte(&gte_place, &camera, &offsets)?;
                    let rtmd = venue.resources.tmds.get(p.venue_draw.draw.res_tmd)?;
                    let at = |object: usize, v: [i16; 3]| gte_place.world(bones.get(object), v);
                    Some(venue_draw_meshes(
                        &venue.resources,
                        rtmd,
                        Some(&offsets),
                        Some(&at),
                    ))
                })
                .flatten()
                .filter(|(v, u, _)| {
                    v.positions.len() == t.positions.len() && u.positions.len() == c.positions.len()
                });
            p.place = super::VenuePlace::of(&p.venue_draw);
            if gte.is_some() {
                p.place.psx = Mat4::IDENTITY;
            }
            let corners = |baked: &[[f32; 3]], placed: Option<&Vec<[f32; 3]>>| match placed {
                Some(at) => at.clone(),
                None => baked.to_vec(),
            };
            let at_t = corners(&t.positions, gte.as_ref().map(|(v, ..)| &v.positions));
            let at_c = corners(&c.positions, gte.as_ref().map(|(_, u, _)| &u.positions));
            let kept_t = visible_indices(&p.place, &t.world, &t.indices);
            let kept_c = visible_indices(&p.place, &c.world, &c.indices);
            // Placed corners move with the camera; baked ones only with the pose.
            let was_placed = std::mem::replace(&mut p.gte_placed, gte.is_some());
            if !p.gte_placed
                && !was_placed
                && p.shown
                    .as_ref()
                    .is_some_and(|(s, kt, kc)| *s == key && *kt == kept_t && *kc == kept_c)
            {
                continue;
            }
            p.textured_gpu = (!kept_t.is_empty())
                .then(|| {
                    r.upload_vram_mesh(&at_t, &t.uvs, &t.cba_tsb, &t.normals, &t.colors, &kept_t)
                        .map_err(|e| log::warn!("dance prop: textured upload failed: {e:#}"))
                        .ok()
                })
                .flatten();
            p.untextured_gpu = (!kept_c.is_empty())
                .then(|| {
                    r.upload_color_mesh_blended(&at_c, &c.colors, &kept_c, &c.blend)
                        .map_err(|e| log::warn!("dance prop: untextured upload failed: {e:#}"))
                        .ok()
                })
                .flatten();
            p.shown = Some((key, kept_t, kept_c));
        }
        // `LEGAIA_DIAG_DANCE_TRIS=<path>`: every textured triangle of the
        // hall, its step-marker tiles and its props the GPU keeps this frame,
        // one per line with its screen corners, texels, colours and CLUT /
        // page words, rewritten every frame so the file holds the captured
        // one. The corners are the GTE's: each record's local corners through
        // its own registers (`venue_record_gte`), as PSX mode draws them, in
        // the packet corners `ot-raster.py --list` prints for a retail table.
        if let Some(path) = std::env::var_os("LEGAIA_DIAG_DANCE_TRIS") {
            let mut out = String::new();
            let mut dump = |tag: String,
                            place: &super::VenuePlace,
                            t: &super::VenueTexturedBake,
                            kept: &[u32]| {
                let gte = venue_record_gte(&camera, place);
                for tri in kept.as_chunks::<3>().0 {
                    out.push_str(&tag);
                    for &i in tri {
                        let i = i as usize;
                        let (Some(p), Some(uv), Some(c)) =
                            (t.positions.get(i), t.uvs.get(i), t.colors.get(i))
                        else {
                            continue;
                        };
                        let s = gte.rtps(p.map(|c| c.round() as i16)).sxy;
                        out.push_str(&format!(
                            " {},{},{},{},{:02x}{:02x}{:02x}",
                            s.0, s.1, uv[0], uv[1], c[0], c[1], c[2]
                        ));
                    }
                    if let Some(w) = t.cba_tsb.get(tri[0] as usize) {
                        out.push_str(&format!(" cba{:04x} tsb{:04x}", w[0], w[1]));
                    }
                    out.push('\n');
                }
            };
            for h in &g.hall {
                if let Some(k) = h.textured_kept.as_ref() {
                    dump("hall".into(), &h.place, &h.textured, k);
                }
            }
            for m in &g.markers {
                if let Some((slot, kt, _)) = m.shown.as_ref()
                    && let Some((t, _)) = m.baked.get(slot)
                {
                    dump(format!("marker{}", m.class), &m.place, t, kt);
                }
            }
            for p in &g.props {
                if let Some((key, kt, _)) = p.shown.as_ref()
                    && let Some((t, _)) = p.baked.get(key)
                {
                    dump(
                        format!("prop{}", p.venue_draw.draw.anim_id),
                        &p.place,
                        t,
                        kt,
                    );
                }
            }
            let _ = std::fs::write(path, out);
        }
    }

    /// Pose the dance floor's bodies for this frame and put them on the GPU.
    ///
    /// The cast, the clips and the pose are the engine's
    /// ([`legaia_engine_minigame_scenes::dance_cast_scene::DanceCastSurface::frame`] over
    /// `World::minigames.dance`, the call the browser play page makes too);
    /// this host uploads the posed buffers and the redraw's venue branch
    /// draws them under the venue camera. Dropped whenever no venue is up.
    pub(in crate::window) fn refresh_dance_cast_gpu(&mut self) {
        let keep_twins = self.retail_session();
        let game = if self.dance_venue_gpu.is_some() {
            self.session.host.world.minigames.dance.as_ref()
        } else {
            None
        };
        // PSX mode places the bodies where the GTE puts them, through the
        // venue camera (`ActorGtePlace`); `LEGAIA_DIAG_FLOAT_DANCE=1` keeps
        // the `f32` skin (a probe).
        let place = (self.win.renderer.as_ref().is_some_and(|r| r.psx_mode())
            && std::env::var_os("LEGAIA_DIAG_FLOAT_DANCE").is_none())
        .then_some(self.last_frame_field_view)
        .flatten()
        .map(|v| legaia_render_kernels::gte::ActorGtePlace::new(&v));
        let Some(scene) = self.dance_cast_surface.frame_placed(game, place.as_ref()) else {
            self.dance_cast_gpu = None;
            return;
        };
        let Some(r) = self.win.renderer.as_ref() else {
            return;
        };
        // `LEGAIA_DIAG_DANCE_TRIS=<path>`: the bodies' textured triangles go
        // to `<path>.cast` in the hall dump's line format, projected through
        // the same venue camera (the bodies are placed in raw world space).
        if let Some(path) = std::env::var_os("LEGAIA_DIAG_DANCE_TRIS")
            && let Some(view) = self.last_frame_field_view
        {
            use legaia_engine_minigame_scenes::dance_venue::psx_screen_points;
            let sxy = psx_screen_points(&view, &scene.positions, [0.0; 3]);
            let mut out = String::new();
            for tri in scene.textured_indices.as_chunks::<3>().0 {
                out.push_str("cast");
                for &i in tri {
                    let i = i as usize;
                    let (Some(s), Some(uv), Some(c)) =
                        (sxy.get(i), scene.uvs.get(i), scene.colors.get(i))
                    else {
                        continue;
                    };
                    out.push_str(&format!(
                        " {},{},{},{},{:02x}{:02x}{:02x}",
                        s[0], s[1], uv[0], uv[1], c[0], c[1], c[2]
                    ));
                }
                if let Some(w) = scene.cba_tsb.get(tri[0] as usize) {
                    out.push_str(&format!(" cba{:04x} tsb{:04x}", w[0], w[1]));
                }
                out.push('\n');
            }
            let mut p = path;
            p.push(".cast");
            let _ = std::fs::write(p, out);
        }
        let normals = vec![[0.0f32; 3]; scene.positions.len()];
        let cba_tsb = super::venue_words(r, &scene.cba_tsb, keep_twins);
        // Both halves at their primitives' places in one walk of the bodies.
        let walk = {
            use legaia_render_kernels::prim_near_reject::{prim_corner_plan, prim_link_ordinals};
            let n = scene.positions.len();
            let ordinals = |idx: &[u32]| prim_link_ordinals(&prim_corner_plan(n, idx), idx);
            let (whole, total) = ordinals(&scene.indices);
            let places = |idx: &[u32]| {
                let (own, count) = ordinals(idx);
                let mut out = vec![0u32; count as usize];
                for &v in idx {
                    if let Some(p) = out.get_mut(own[v as usize] as usize) {
                        *p = whole[v as usize];
                    }
                }
                out
            };
            legaia_engine_render::LinkWalk::halves(
                &places(&scene.textured_indices),
                &places(&scene.untextured_indices),
                total,
            )
        };
        let (walk_t, walk_u) = walk.map_or((None, None), |(a, b)| (Some(a), Some(b)));
        let textured = (!scene.textured_indices.is_empty())
            .then(|| {
                r.upload_vram_mesh_linked(
                    &scene.positions,
                    &scene.uvs,
                    &cba_tsb,
                    &normals,
                    &scene.colors,
                    &scene.textured_indices,
                    walk_t,
                    &[],
                )
                .map_err(|e| log::warn!("dance cast: textured upload failed: {e:#}"))
                .ok()
            })
            .flatten();
        let fill: Vec<[u8; 3]> = scene
            .flat_rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| [c[0], c[1], c[2]])
            .collect();
        let untextured = (!scene.untextured_indices.is_empty())
            .then(|| {
                r.upload_color_mesh_linked(
                    &scene.positions,
                    &fill,
                    &scene.untextured_indices,
                    &legaia_engine_render::psx_blend::blend_words_of_tsb(&cba_tsb),
                    walk_u,
                )
                .map_err(|e| log::warn!("dance cast: untextured upload failed: {e:#}"))
                .ok()
            })
            .flatten();
        self.dance_cast_gpu = Some(DanceCastGpu {
            textured,
            untextured,
        });
    }
}

/// One mesh build per `(mesh, clip)`: a bound prop is baked at frame 0 of its
/// clip, the rest pose every host draws it in.
type VenueMeshCache = std::collections::HashMap<(usize, u8), VenueMeshes>;

/// One draw's two halves and its textured half's light-source row vertices.
type VenueMeshes = (
    legaia_tmd::mesh::VramMesh,
    legaia_tmd::mesh::ColorMesh,
    Vec<Option<legaia_tmd::mesh::LitVertex>>,
);

/// How the hall's packet colours are staged
/// (`dance_venue::venue_draw_colours`): the mode initialiser's field light
/// (`FieldLight::MODE_INIT`) and whether
/// the frame is PSX mode, where the raised cue applies as the field's
/// `DRAW_ORDER_CUE_RAISED` does.
#[derive(Clone, Copy)]
pub(in crate::window) struct VenueShade {
    pub(in crate::window) light: legaia_render_kernels::field_light::FieldLight,
    pub(in crate::window) psx: bool,
}

/// Bake one of the venue's draws into world space. Raw retail Y-down
/// transform; the camera's `FIELD_WORLD_FLIP` is the single net negation, as for
/// every field placement. The composition is `EnvDraw::place_point`
/// (`Rx * Ry * Rz`, then the world position and the coplanar lift) - the one
/// kernel the browser pages bake the same hall with.
/// One hall record's GTE registers under the venue camera, as retail loads
/// them ahead of its draw: `RT` the camera matrix times the record's q3.12
/// rotation (`MulMatrix`), `TR` a placed object's place under the camera's
/// `TR` (`FUN_8001ADA4`) or a decoration cell's place less the focus under
/// the eye words (`FUN_801F7088`), each through `MVMVA`. The heightfield
/// (no record) stands on the camera's own registers. A diagnostic's
/// projection; the draw rebuilds the same registers from its matrix.
fn venue_record_gte(
    camera: &legaia_engine_camera::psx_camera::FieldCameraView,
    place: &super::VenuePlace,
) -> legaia_render_kernels::gte::FieldGteView {
    use legaia_render_kernels::gte::{FieldGteView, mvmva};
    let view =
        FieldGteView::from_field_view(camera, legaia_engine_camera::projection::GTE_OFY as i32);
    let Some(vd) = place.draw else {
        return view;
    };
    let d = vd.draw;
    let rot = legaia_render_kernels::battle_intro::euler_rot_psx((
        d.rot_x as i16,
        d.rot_y as i16,
        d.rot_z as i16,
    ));
    let pos = [d.world_x, d.world_y, d.world_z];
    let tr = if vd.placed {
        mvmva(&view.rot, view.tr, pos.map(|v| v as i16))
    } else {
        let scale = f32::from(legaia_render_kernels::gte::FIELD_BASE_Q12) / 4096.0;
        let eye = camera.tr_eye.map(|c| (c * scale).round() as i32);
        let focus = camera.focus.map(|c| c.round() as i32);
        mvmva(
            &view.rot,
            eye,
            std::array::from_fn(|r| (pos[r] - focus[r]) as i16),
        )
    };
    FieldGteView {
        rot: view.rot.mul(&rot),
        tr,
        ..view
    }
}

fn append_venue_draw(
    venue: &legaia_engine_minigame_scenes::dance_venue::DanceVenue,
    built: &mut VenueMeshCache,
    vd: &legaia_engine_minigame_scenes::dance_venue::VenueDraw,
    shade: VenueShade,
    textured: &mut VenueTexturedBake,
    untextured: &mut VenueColorBake,
) {
    let res = &venue.resources;
    let d = vd.draw;
    let Some(rtmd) = res.tmds.get(d.res_tmd) else {
        return;
    };
    let (vmesh, cmesh, lit) = built.entry((d.res_tmd, d.anim_id)).or_insert_with(|| {
        let offsets = (d.anim_id != 0)
            .then(|| venue.frame0_bone_offsets(d.anim_id, rtmd.tmd.objects.len()))
            .flatten();
        venue_draw_meshes(res, rtmd, offsets.as_deref(), None)
    });
    place_venue_meshes(vmesh, cmesh, lit, vd, shade, textured, untextured);
}

/// One draw's two halves, posed by `offsets` when it has them, with the
/// textured half's light-source row vertices. `at` places each posed corner
/// instead of the clip's float transform.
fn venue_draw_meshes(
    res: &legaia_engine_scene::scene_resources::SceneResources,
    rtmd: &legaia_engine_scene::scene_resources::ResolvedTmd,
    offsets: Option<&[([i16; 3], [i16; 3])]>,
    at: Option<&dyn Fn(usize, [i16; 3]) -> [f32; 3]>,
) -> VenueMeshes {
    use legaia_tmd::mesh;
    let (tmd, raw) = (&rtmd.tmd, &rtmd.raw);
    let ((mut vmesh, lit), mut cmesh) = match offsets {
        Some(o) => (
            mesh::tmd_to_vram_mesh_posed_placed(tmd, raw, o, at),
            match at {
                Some(at) => mesh::tmd_to_color_mesh_posed_with(tmd, raw, o, at),
                None => mesh::tmd_to_color_mesh_posed_rot(tmd, raw, o),
            },
        ),
        None => (
            rtmd.build_filtered_vram_mesh_lit_vertices(&res.vram),
            legaia_tmd::mesh::tmd_to_color_mesh(&rtmd.tmd, &rtmd.raw),
        ),
    };
    legaia_tmd::mesh::resolve_hybrid(&mut vmesh, &mut cmesh);
    (vmesh, cmesh, lit)
}

/// Bake one animated hall prop at its place, posed at `key`
/// (`DanceVenue::prop_offsets_at`).
fn append_venue_prop(
    venue: &legaia_engine_minigame_scenes::dance_venue::DanceVenue,
    vd: &legaia_engine_minigame_scenes::dance_venue::VenueDraw,
    key: legaia_engine_scene::field_env::PropPoseKey,
    shade: VenueShade,
    textured: &mut VenueTexturedBake,
    untextured: &mut VenueColorBake,
) {
    let res = &venue.resources;
    let Some(rtmd) = res.tmds.get(vd.draw.res_tmd) else {
        return;
    };
    let offsets = venue.prop_offsets_at(&vd.draw, key);
    let (vmesh, cmesh, lit) = venue_draw_meshes(res, rtmd, offsets.as_deref(), None);
    place_venue_meshes(&vmesh, &cmesh, &lit, vd, shade, textured, untextured);
}

/// Append one draw's posed halves at its place.
fn place_venue_meshes(
    vmesh: &legaia_tmd::mesh::VramMesh,
    cmesh: &legaia_tmd::mesh::ColorMesh,
    lit: &[Option<legaia_tmd::mesh::LitVertex>],
    vd: &legaia_engine_minigame_scenes::dance_venue::VenueDraw,
    shade: VenueShade,
    textured: &mut VenueTexturedBake,
    untextured: &mut VenueColorBake,
) {
    let d = vd.draw;
    let base = textured.positions.len() as u32;
    textured.positions.extend_from_slice(&vmesh.positions);
    textured
        .world
        .extend(vmesh.positions.iter().map(|p| d.place_point(*p, vd.lift)));
    textured.normals.extend_from_slice(&vmesh.normals);
    textured.uvs.extend_from_slice(&vmesh.uvs);
    textured.cba_tsb.extend_from_slice(&vmesh.cba_tsb);
    let mut colors = vmesh.colors.clone();
    if std::env::var_os("LEGAIA_DIAG_DANCE_NO_SHADE").is_none() {
        legaia_engine_minigame_scenes::dance_venue::venue_draw_colours(
            &mut colors,
            lit,
            vd,
            &shade.light,
            shade.psx,
        );
    }
    textured.colors.extend_from_slice(&colors);
    textured
        .indices
        .extend(vmesh.indices.iter().map(|i| i + base));
    let base = untextured.positions.len() as u32;
    untextured.positions.extend_from_slice(&cmesh.positions);
    untextured
        .world
        .extend(cmesh.positions.iter().map(|p| d.place_point(*p, vd.lift)));
    let mut ccolors = cmesh.colors.clone();
    if std::env::var_os("LEGAIA_DIAG_DANCE_NO_SHADE").is_none() {
        legaia_engine_minigame_scenes::dance_venue::venue_draw_colours(
            &mut ccolors,
            &[],
            vd,
            &shade.light,
            shade.psx,
        );
    }
    untextured.colors.extend_from_slice(&ccolors);
    untextured.blend.extend_from_slice(&cmesh.blend);
    untextured
        .indices
        .extend(cmesh.indices.iter().map(|i| i + base));
}

/// Bake each marker tile's meshes at its place: the record's own, and every
/// mesh of its flipbook row, a slot of the scene's environment pack.
fn bake_venue_markers(
    venue: &legaia_engine_minigame_scenes::dance_venue::DanceVenue,
    built: &mut VenueMeshCache,
    shade: VenueShade,
) -> Vec<VenueMarkerGpu> {
    let env_tmds =
        legaia_engine_scene::field_env::env_pack_tmd_indices(&venue.scene, &venue.resources);
    let script = &venue.marker_script;
    venue
        .markers
        .iter()
        .map(|m| {
            let class = usize::from(m.class);
            let rest_slot = m.venue_draw.draw.env_slot as i16;
            let mut baked = std::collections::HashMap::new();
            let row = (0..script.steps(class)).filter_map(|i| script.entry(class, i).map(|e| e.0));
            for slot in row.chain([rest_slot]) {
                let Some(&res_tmd) = usize::try_from(slot).ok().and_then(|s| env_tmds.get(s))
                else {
                    continue;
                };
                baked.entry(slot).or_insert_with(|| {
                    let mut vd = m.venue_draw;
                    vd.draw.env_slot = slot as usize;
                    vd.draw.res_tmd = res_tmd;
                    let (mut t, mut c) = Default::default();
                    append_venue_draw(venue, built, &vd, shade, &mut t, &mut c);
                    (t, c)
                });
            }
            VenueMarkerGpu {
                class,
                rest_slot,
                place: super::VenuePlace::of(&m.venue_draw),
                baked,
                shown: None,
                textured_gpu: None,
                untextured_gpu: None,
            }
        })
        .collect()
}

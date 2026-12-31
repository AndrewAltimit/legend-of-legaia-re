//! Terrain draws and the walk ground: terrain transforms and facing, the
//! visible-tile window, the floor wave, and the ground heightfield buffers.

use super::*;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Per-terrain-draw authored pitch (object record `+0x08`), parallel to
    /// [`Self::field_terrain_slots`]. Composed with yaw and roll in retail's
    /// `Rx * Ry * Rz` order, as the native window composes every terrain
    /// cell (`battle_intro::placement_rotation`).
    pub fn field_terrain_rot_x(&self) -> Vec<u16> {
        self.field
            .as_ref()
            .map(|f| f.terrain.iter().map(|d| d.rot_x).collect())
            .unwrap_or_default()
    }

    /// The copies of the map's open-ground sheets, and of the water they end
    /// at, that a view wider than 4:3 draws behind the frame (`legaia_engine_scene::ground_sheet`, which the
    /// native window's field passes draw too): `[draw, nclip,
    /// scale x, scale z, x, z, tilt x, tilt z, rise]` a copy, its mirroring, then
    /// its move from the authored draw and what its height gains
    /// (`SheetCopy::tilt`, Y-down). A `draw` of zero or more is a terrain index;
    /// `-1 - n` is placed draw `n`, a water's. `vp` is the page's view
    /// matrix, whose world is Y-up. Empty at 4:3 and off the field.
    pub fn field_ground_sheet_copies(&self, vp: &[f32]) -> Vec<f32> {
        let (Some(f), Some(s), Ok(vp)) = (
            self.field.as_ref(),
            self.scene_host.session(),
            <&[f32; 16]>::try_from(vp),
        ) else {
            return Vec::new();
        };
        if self.page_toggles.view_widen <= 1.0
            || s.frame_draw_mode() == legaia_engine_mode::mode::SceneMode::WorldMap
        {
            return Vec::new();
        }
        let flip = glam::Mat4::from_scale(glam::Vec3::new(1.0, -1.0, 1.0));
        let g = &s.camera.globals.0;
        let focus = [-g[6] as f32, -g[8] as f32];
        let clip = glam::Mat4::from_cols_array(vp) * flip;
        let ground = f.ground_sheets.copies(focus, &clip);
        let water = f.ground_sheets.water_copies(focus, &clip);
        (ground.into_iter().map(|c| (c.draw as f32, c)))
            .chain(water.into_iter().map(|c| (-1.0 - c.draw as f32, c)))
            .flat_map(|(draw, c)| {
                let word = self.play_render_nclip_mode();
                let nclip = if c.reflected() {
                    legaia_render_kernels::sky_fill::reflected_nclip(word)
                } else {
                    word
                };
                let ([sx, sz], [x, z]) = (c.scale, c.offset);
                let [tx, tz, up] = c.tilt;
                [draw, nclip as f32, sx, sz, x, z, tx, tz, up]
            })
            .collect()
    }

    /// The mirror images past the two ends of a backdrop an actor carries
    /// (`ground_sheet::backdrop_sides`, which the native window's actor pass
    /// draws too), from the actor's mesh positions: `[nclip, scale x, scale z,
    /// x, z]` each, applied before the actor's model. Empty for any other mesh.
    pub fn field_backdrop_sides(&self, positions: &[f32]) -> Vec<f32> {
        let nclip = legaia_render_kernels::sky_fill::reflected_nclip(self.play_render_nclip_mode());
        legaia_engine_scene::ground_sheet::backdrop_sides(positions.as_chunks::<3>().0)
            .into_iter()
            .flatten()
            .flat_map(|c| {
                let ([sx, sz], [x, z]) = (c.scale, c.offset);
                [nclip as f32, sx, sz, x, z]
            })
            .collect()
    }

    /// Per-terrain-draw authored roll (object record `+0x0C`). See
    /// [`Self::field_terrain_rot_x`].
    pub fn field_terrain_rot_z(&self) -> Vec<u16> {
        self.field
            .as_ref()
            .map(|f| f.terrain.iter().map(|d| d.rot_z).collect())
            .unwrap_or_default()
    }

    /// The **camera-facing** terrain / decoration cells' linear model parts
    /// for this frame, flattened `[terrain index, 9 column-major floats]` per
    /// cell, in the page's Y-up frame (`F * K * R`, `F = scale(1,-1,1)`): the
    /// record's own `Rx * Ry * Rz` behind the basis
    /// `gte::decoration_cell_basis` resolves against the engine camera -
    /// retail's decoration pass `FUN_801F7088` drops the flagged axes
    /// (`+0x12 & 0x380`) from the camera rotation before the cell's own, so
    /// `rugi`'s candle glows and the `vell` forest trees face the lens. The
    /// page keeps each cell's translation and swaps in this linear part.
    /// **Empty** with no flagged cell, or when `vp` is not the engine
    /// camera's matrix (the page drew through its own orbit). The native
    /// window rebuilds the same draws per frame.
    pub fn field_terrain_facing(&self, vp: &[f32]) -> Vec<f32> {
        let Some(f) = self.field.as_ref() else {
            return Vec::new();
        };
        if f.terrain.iter().all(|d| d.view_skip == 0) {
            return Vec::new();
        }
        let Some(cam) = self
            .engine_camera
            .filter(|(m, _)| m.as_slice() == vp)
            .and_then(|(_, frame)| frame.field_view())
            .map(|v| legaia_render_kernels::gte::PartCameraPose::from_field_view(&v))
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (i, d) in f.terrain.iter().enumerate() {
            let Some(k) =
                legaia_render_kernels::gte::decoration_cell_basis(d.view_skip, Some(&cam))
            else {
                continue;
            };
            let r =
                legaia_render_kernels::battle_intro::placement_rotation(d.rot_x, d.rot_y, d.rot_z);
            let kr = glam::Mat3::from_cols_array_2d(&k).transpose() * glam::Mat3::from_mat4(r);
            let page = glam::Mat3::from_diagonal(glam::Vec3::new(1.0, -1.0, 1.0)) * kr;
            out.push(i as f32);
            out.extend_from_slice(&page.to_cols_array());
        }
        out
    }

    /// The **camera-facing** placed objects' linear model parts for this
    /// frame, in [`Self::field_terrain_facing`]'s layout keyed by placement
    /// index: the actor's live matrix behind the render dispatcher's skip arm
    /// (`gte::placed_object_facing_model`, the record's `+0x12 & 0x380` in the
    /// actor's `+0x52`). **Empty** under the same conditions. The native
    /// window turns the same draws per frame (`push_field_placements`).
    pub fn field_placement_facing(&self, vp: &[f32]) -> Vec<f32> {
        let (Some(f), Some(h)) = (self.field.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        // The overworld's decorations ride behind its landmarks; they are no
        // actors.
        let placed = &f.placements[..f.decoration_start.min(f.placements.len())];
        if placed.iter().all(|d| d.view_skip == 0) {
            return Vec::new();
        }
        let Some(cam) = self
            .engine_camera
            .filter(|(m, _)| m.as_slice() == vp)
            .and_then(|(_, frame)| frame.field_view())
            .map(|v| legaia_render_kernels::gte::PartCameraPose::from_field_view(&v))
        else {
            return Vec::new();
        };
        let moves = h.world.object_draw_displacements();
        let turns = h.world.object_draw_turn_matrices();
        let mut out = Vec::new();
        for (i, d) in placed.iter().enumerate() {
            if d.view_skip == 0 {
                continue;
            }
            let spawn = legaia_render_kernels::scene_lighting::placement_model(
                [d.world_x as f32, d.world_y as f32, d.world_z as f32],
                [d.rot_x, d.rot_y, d.rot_z],
                f.placement_scales.get(i).copied().unwrap_or(1.0),
            )
            .to_cols_array();
            let record = f.placement_keys.get(i).copied().flatten();
            let live =
                legaia_engine_scene::field_env::live_placed_model(&spawn, record, &turns, &moves);
            let Some(m) = legaia_render_kernels::gte::placed_object_facing_model(
                d.view_skip,
                &live,
                Some(&cam),
            ) else {
                continue;
            };
            let page = glam::Mat3::from_diagonal(glam::Vec3::new(1.0, -1.0, 1.0))
                * glam::Mat3::from_mat4(glam::Mat4::from_cols_array(&m));
            out.push(i as f32);
            out.extend_from_slice(&page.to_cols_array());
        }
        out
    }

    /// This frame's visible-tile cell rectangle through the shared
    /// `field_view_window::field_view_cells` kernel the native play-window
    /// asks: `None` = draw the map whole. `debug_camera` is the page's `F3`
    /// vantage, which (like the native window's) lifts the window and keeps
    /// the walk region.
    pub(crate) fn field_view_cells_now(
        &self,
        debug_camera: bool,
    ) -> Option<legaia_engine_scene::field_view_window::ViewCells> {
        let h = self.scene_host.host()?;
        // The suspended scene's mode under the pause wipe, as natively.
        let draw_mode = self
            .scene_host
            .session()
            .map_or(h.world.mode, |s| s.frame_draw_mode());
        legaia_engine_world_views::field_view_window::field_view_cells_under(
            &h.world,
            draw_mode,
            legaia_engine_world_views::field_view_window::crop_framing_at(
                &h.world,
                self.scene_host.camera(),
                debug_camera,
                self.page_toggles.view_widen,
            ),
        )
    }

    /// This frame's ground rectangle through the shared
    /// `field_view_window::ground_view_cells_under` kernel the native
    /// play-window culls its placed objects by: the field's visible-tile
    /// crop, or on the kingdom overworld the PROT 0901 ground emitter's
    /// window. `None` = cull nothing.
    pub(crate) fn ground_view_cells_now(
        &self,
        debug_camera: bool,
    ) -> Option<legaia_engine_scene::field_view_window::ViewCells> {
        let h = self.scene_host.host()?;
        let draw_mode = self
            .scene_host
            .session()
            .map_or(h.world.mode, |s| s.frame_draw_mode());
        legaia_engine_world_views::field_view_window::ground_view_cells_under(
            &h.world,
            draw_mode,
            legaia_engine_world_views::field_view_window::crop_framing_at(
                &h.world,
                self.scene_host.camera(),
                debug_camera,
                self.page_toggles.view_widen,
            ),
        )
    }

    /// The rectangle this frame's ground mesh is cropped to, through the
    /// shared `field_view_window::floor_view_cells_under` kernel the native
    /// play-window crops its ground by: [`Self::ground_view_cells_now`],
    /// run on past an edge a widened view holds for the scenery. `None` =
    /// draw the ground whole.
    pub(crate) fn floor_view_cells_now(
        &self,
        debug_camera: bool,
    ) -> Option<legaia_engine_scene::field_view_window::ViewCells> {
        let h = self.scene_host.host()?;
        let draw_mode = self
            .scene_host
            .session()
            .map_or(h.world.mode, |s| s.frame_draw_mode());
        legaia_engine_world_views::field_view_window::floor_view_cells_under(
            &h.world,
            draw_mode,
            legaia_engine_world_views::field_view_window::crop_framing_at(
                &h.world,
                self.scene_host.camera(),
                debug_camera,
                self.page_toggles.view_widen,
            ),
        )
    }

    /// A stamp that moves whenever the visible-tile crop can change what
    /// [`Self::field_terrain_live`] and [`Self::field_ground_indices_cropped`]
    /// return; `0` while no crop applies. The page re-reads both only when it
    /// moves - the native window re-uploads its ground on the same stamp. On
    /// the field the terrain crop's rectangle and the floor's both key it; on
    /// the overworld only the ground crops, and the two are one.
    pub fn field_view_window_stamp(&self, debug_camera: bool) -> u32 {
        let floor = self
            .floor_view_cells_now(debug_camera)
            .map_or(0, |c| c.stamp());
        let crop = self
            .ground_view_cells_now(debug_camera)
            .map_or(floor, |c| (c.stamp().rotate_left(1) ^ floor).max(1));
        legaia_engine_scene::ground_apron::NearGround::stamp(
            self.near_ground_now(debug_camera),
            legaia_engine_scene::ground_apron::stamp(crop, self.ground_apron_now()),
        )
    }

    /// The ground the walk region leaves out before a camera further back than
    /// retail's (`field_view_window::near_ground`, the native window's
    /// `sync_ground_crop`): none in PSX mode or while no crop applies.
    fn near_ground_now(
        &self,
        debug_camera: bool,
    ) -> Option<legaia_engine_scene::ground_apron::NearGround> {
        let hf = self.field.as_ref()?.ground.as_ref()?;
        if self.page_toggles.psx_render {
            return None;
        }
        self.floor_view_cells_now(debug_camera)?;
        legaia_engine_world_views::field_view_window::near_ground(
            &self.scene_host.host()?.world,
            self.scene_host.camera(),
            debug_camera,
            hf,
        )
    }

    /// The continuation of open ground this frame draws
    /// (`legaia_engine_scene::ground_apron`, the native window's
    /// `sync_ground_crop`): none in PSX mode or at 4:3.
    fn ground_apron_now(&self) -> Option<usize> {
        let hf = self.field.as_ref()?.ground.as_ref()?;
        let s = self.scene_host.session()?;
        legaia_engine_scene::ground_apron::under(
            hf,
            self.page_toggles.view_widen > 1.0 && !self.page_toggles.psx_render,
            &s.camera.globals,
            s.host.world.presentation.clear_rgb,
        )
    }

    /// Per-terrain-draw **live** mask (parallel to [`Self::field_terrain_slots`]):
    /// `1` = inside this frame's visible-tile crop
    /// (`field_view_window::terrain_draw_visible`, the gate the native
    /// window's terrain pass asks per draw). All `1` while no crop applies.
    pub fn field_terrain_live(&self, debug_camera: bool) -> Vec<u8> {
        let Some(f) = self.field.as_ref() else {
            return Vec::new();
        };
        let cells = self.field_view_cells_now(debug_camera);
        f.terrain
            .iter()
            .zip(
                f.terrain_reach
                    .iter()
                    .copied()
                    .chain(std::iter::repeat(Default::default())),
            )
            .map(|(d, reach)| {
                u8::from(
                    legaia_engine_scene::field_view_window::terrain_draw_visible(
                        cells.as_ref(),
                        legaia_engine_scene::field_view_window::CellKey::of_draw_reaching(d, reach),
                    ),
                )
            })
            .collect()
    }

    /// [`Self::field_ground_indices`] cropped to this frame's ground cells
    /// ([`Self::floor_view_cells_now`] through `field_ground::crop_indices`,
    /// the kernel the native window re-uploads its ground through). The
    /// whole list while no crop applies.
    pub fn field_ground_indices_cropped(&self, debug_camera: bool) -> Vec<u32> {
        let Some(hf) = self.field.as_ref().and_then(|f| f.ground.as_ref()) else {
            return Vec::new();
        };
        let cells = self.floor_view_cells_now(debug_camera);
        let mut out = legaia_engine_scene::field_ground::crop_indices(
            &hf.positions,
            &legaia_engine_scene::field_ground::render_indices(hf),
            cells.as_ref(),
        );
        if let Some(a) = self.ground_apron_now() {
            out.extend(legaia_engine_scene::ground_apron::indices(
                hf,
                a,
                cells.as_ref(),
            ));
        }
        if let (Some(n), Some(c)) = (self.near_ground_now(debug_camera), cells.as_ref()) {
            out.extend(n.indices(hf, c));
        }
        out
    }

    /// Turn retail's visible-tile crop on / off (the `retail_view_window`
    /// option, persisted like the native config). It only applies at retail
    /// framing either way.
    pub fn set_retail_view_window(&mut self, on: bool) {
        if self.options_state.retail_view_window != on {
            self.options_state.retail_view_window = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether retail's visible-tile crop is on.
    pub fn retail_view_window(&self) -> bool {
        self.options_state.retail_view_window
    }

    /// Whether this frame's draws link per primitive
    /// (`Renderer::set_field_prim_order`): the field frame, the world map
    /// and a battle, whose bodies, parts and backdrop all go through the
    /// same per-prim leaves (`camera_frame::prim_link_order`, the native
    /// window's gate), under the mode the frame draws in
    /// (`BootSession::frame_draw_mode`).
    pub fn play_field_prim_order(&self) -> bool {
        self.scene_host.session().is_some_and(|s| {
            legaia_engine_field::camera_frame::prim_link_order(s.frame_draw_mode())
        })
    }

    /// Whether this field frame's meshes link per primitive under the page's
    /// PSX look (`field_view_window::field_prim_link_order_under`, the native
    /// window's `Renderer::set_field_prim_order` gate): not under a swung,
    /// tilted or wheeled camera or the page's `F3` vantage (`debug_camera`),
    /// where the ground takes the dropped floor and the meshes depth-test
    /// per pixel. The page takes the clean frame's near shift then.
    pub fn play_field_prim_order_at(&self, debug_camera: bool) -> bool {
        self.page_debug_camera.set(debug_camera);
        self.scene_host.host().is_some_and(|h| {
            let draw_mode = self
                .scene_host
                .session()
                .map_or(h.world.mode, |s| s.frame_draw_mode());
            legaia_engine_world_views::field_view_window::field_prim_link_order_under(
                &h.world,
                draw_mode,
                self.scene_host.camera(),
                debug_camera,
                self.page_toggles.psx_render,
            )
        })
    }

    /// Whether this frame draws each ordering-table entry in link order
    /// (`camera_frame::prim_link_entries`, the native window's
    /// `Renderer::set_link_entries` gate); PSX mode only.
    pub fn play_render_link_entries(&self) -> bool {
        self.scene_host.session().is_some_and(|s| {
            legaia_engine_field::camera_frame::prim_link_entries(s.frame_draw_mode())
        })
    }

    /// Whether this frame's scene-sorted screen primitives carry their place
    /// inside their ordering-table entry: a field frame drawn by entry, the
    /// native window's `Renderer::set_overlay_entry_places` gate.
    pub fn play_render_overlay_entry_places(&self) -> bool {
        self.scene_host
            .session()
            .is_some_and(|s| s.frame_draw_mode() == legaia_engine_mode::mode::SceneMode::Field)
            && self.play_render_link_entries()
    }

    /// Per-terrain-draw `DRAW_ORDER_*` word (`1` = farthest corner), parallel
    /// to [`Self::field_terrain_slots`].
    pub fn field_terrain_draw_order(&self) -> Vec<u8> {
        self.field
            .as_ref()
            .map(|f| {
                f.terrain
                    .iter()
                    .map(|d| u8::from(d.far_corner_order))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Per-terrain-draw place in the frame's link order, parallel to
    /// [`Self::field_terrain_slots`] (the page's `linkClass`): a decoration
    /// cell links in the sweep's order by its cell, after the actor lists
    /// (`camera_frame::overworld_link_rank`, the native field branch's
    /// `link_rank_marks`). Read only while the frame links by entry
    /// ([`Self::play_render_link_entries`]).
    pub fn field_terrain_link_ranks(&self) -> Vec<u32> {
        use legaia_engine_field::camera_frame::{OverworldLinkClass as Link, overworld_link_rank};
        self.field
            .as_ref()
            .map(|f| {
                f.terrain
                    .iter()
                    .map(|d| overworld_link_rank(Link::Decoration, d.cell))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Per-terrain-draw depth-cue word, parallel to
    /// [`Self::field_terrain_slots`]: `1` the raised low bit of the cue
    /// weight (the cell's colour word carries a flag,
    /// [`legaia_engine_scene::field_view_window::CellKey::colour_word_flagged`]),
    /// `2` the flag itself; the word of [`Self::field_placement_cue_words`].
    /// The overworld's draws are its placements, so its terrain never raises.
    pub fn field_terrain_cue_words(&self) -> Vec<u8> {
        self.field
            .as_ref()
            .map(|f| {
                f.terrain
                    .iter()
                    .map(|d| {
                        let flagged = legaia_engine_scene::field_view_window::CellKey::of_draw(d)
                            .colour_word_flagged();
                        u8::from(flagged && !f.is_world_map) + 2 * u8::from(flagged)
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn field_terrain_slots(&self) -> Vec<u32> {
        self.field
            .as_ref()
            .map(|f| f.terrain.iter().map(|d| d.env_slot as u32).collect())
            .unwrap_or_default()
    }

    /// Per-terrain-draw coplanar lift, three floats each, parallel to
    /// [`Self::field_terrain_positions`] (which includes it).
    pub fn field_terrain_lifts(&self) -> Vec<f32> {
        self.field
            .as_ref()
            .map(|f| crate::play::env_lifts(&f.terrain, &f.coplanar_offsets))
            .unwrap_or_default()
    }

    pub fn field_terrain_positions(&self) -> Vec<f32> {
        self.field
            .as_ref()
            .map(|f| env_positions(&f.terrain, &f.coplanar_offsets))
            .unwrap_or_default()
    }

    /// Per-draw **floor-wave** Y offsets for the static map, terrain draws
    /// first then placement draws - the two lists `field_terrain_positions()`
    /// and `field_placement_positions()` return, concatenated in that order.
    ///
    /// The scene's sixteen-rung floor-height ladder is script-animated: op
    /// `0x4C` nibble-9 sub-`0..2` sets a rung oscillating every frame
    /// (`FUN_801DDE34` -> `FUN_801DA930`), which is the travelling wave under
    /// `jou`'s organic interior floor. The page bakes its draw positions once
    /// per scene, so this is what moves the drawn ground with the walk
    /// heightfield instead of leaving it at the disc-static tier.
    ///
    /// **Empty** whenever the live ladder equals the baked one, which is every
    /// frame of every scene whose script leaves it alone - the page skips the
    /// whole pass on an empty return.
    pub fn field_floor_wave_offsets(&self) -> Vec<f32> {
        let Some(f) = self.field.as_ref() else {
            return Vec::new();
        };
        let Some(h) = self.scene_host.host() else {
            return Vec::new();
        };
        // The terrain / decoration cells follow the live rungs; a placed
        // object stands on the ladder its actor was spawned against
        // (`World::placed_floor_offsets`).
        let wave = field_env::FloorWave::from_scene_and_world(
            f.floor_lut,
            &h.world.terrain.floor_height_lut,
        );
        let placed = h.world.placed_floor_offsets(
            f.floor_lut,
            f.placements.iter().map(|d| &d.floor),
            &f.window_keys,
        );
        if wave.is_none() && placed.iter().all(|&o| o == 0) {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(f.terrain.len() + f.placements.len());
        out.extend(
            f.terrain
                .iter()
                .map(|d| wave.map_or(0, |w| w.offset(&d.floor)) as f32),
        );
        out.extend(placed.into_iter().map(|o| o as f32));
        out
    }

    pub fn field_terrain_rot_y(&self) -> Vec<u16> {
        self.field
            .as_ref()
            .map(|f| f.terrain.iter().map(|d| d.rot_y).collect())
            .unwrap_or_default()
    }

    /// The walk-ground heightfield's drawn positions, flattened - through the
    /// shared [`legaia_engine_scene::field_ground::render_positions`] kernel
    /// (the `GROUND_SINK`) the native window's ground mesh also runs.
    pub fn field_ground_positions(&self) -> Vec<f32> {
        let Some(hf) = self.field.as_ref().and_then(|f| f.ground.as_ref()) else {
            return Vec::new();
        };
        legaia_engine_scene::field_ground::render_positions(hf)
            .into_iter()
            .flatten()
            .collect()
    }

    /// The walk-ground heightfield's drawn positions re-resolved through the
    /// world's **live** floor-height ladder
    /// ([`legaia_engine_scene::field_ground::live_render_positions`]), when it
    /// has moved since the last call - empty when nothing changed, so the
    /// page re-uploads only on a frame the ladder actually moved. Field VM op
    /// `0x4C` nibble 9 animates the ladder (`jouina`'s pulsing path,
    /// `concnow`'s flesh pits), and the floor sampler the player stands on
    /// reads the same ladder, so the drawn ground and the collision surface
    /// stay one shape. The native window re-uploads through the same kernel.
    pub fn field_ground_live_positions(&mut self) -> Vec<f32> {
        let Some(live) = self
            .scene_host
            .host()
            .map(|h| h.world.terrain.floor_height_lut)
        else {
            return Vec::new();
        };
        let Some(f) = self.field.as_mut() else {
            return Vec::new();
        };
        let Some(hf) = f.ground.as_ref() else {
            return Vec::new();
        };
        if f.is_world_map || f.ground_lut_applied == Some(live) {
            return Vec::new();
        }
        f.ground_lut_applied = Some(live);
        legaia_engine_scene::field_ground::live_render_positions(hf, &live)
            .into_iter()
            .flatten()
            .collect()
    }

    pub fn field_ground_uvs(&self) -> Vec<u8> {
        let Some(hf) = self.field.as_ref().and_then(|f| f.ground.as_ref()) else {
            return Vec::new();
        };
        hf.uvs.iter().flatten().copied().collect()
    }

    pub fn field_ground_cba_tsb(&self) -> Vec<u16> {
        let Some(hf) = self.field.as_ref().and_then(|f| f.ground.as_ref()) else {
            return Vec::new();
        };
        hf.cba_tsb.iter().flatten().copied().collect()
    }

    /// The walk-ground heightfield's drawn triangles, through the shared
    /// [`legaia_engine_scene::field_ground::render_indices`] kernel: reversed
    /// onto the scene TMDs' winding, so the cutscene camera's NCLIP pass keeps
    /// the ground on this page as it does in the native window.
    pub fn field_ground_indices(&self) -> Vec<u32> {
        self.field
            .as_ref()
            .and_then(|f| f.ground.as_ref())
            .map(legaia_engine_scene::field_ground::render_indices)
            .unwrap_or_default()
    }

    pub fn field_ground_quad_count(&self) -> u32 {
        self.field
            .as_ref()
            .and_then(|f| f.ground.as_ref())
            .map(|hf| hf.quad_count() as u32)
            .unwrap_or(0)
    }
}

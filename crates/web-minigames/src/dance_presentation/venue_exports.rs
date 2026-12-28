//! The dance hall's exports: the venue view-projection and the baked
//! environment mesh buffers.

use super::*;

#[wasm_bindgen]
impl LegaiaMinigames {
    /// The dance entry's own camera as a column-major view-projection over
    /// this page's baked frame (positions re-based on the human dancer's
    /// spawn, retail Y-down): the pose `FUN_801CEF54` stages - angles,
    /// `H`, the eye-space pair, focused on its beat-clock actor - through the
    /// shared kernel [`dance_venue::venue_camera`]. While a run is live the
    /// pose is the run's camera keyframe track instead
    /// (`DanceGame::camera_pose` through [`dance_venue::venue_camera_at`] -
    /// the track `dance_tick` advances). `aspect` is the canvas' width over
    /// height. Empty when the cast did not decode.
    pub fn dance_venue_vp(&self, aspect: f32) -> Vec<f32> {
        let tracked = self.dance.as_ref().and_then(|g| g.camera_pose()).map(|p| {
            dance_venue::venue_camera_at(&legaia_engine_minigames::dance::dance_scene_entry(), p)
        });
        match tracked {
            Some(camera) => self.dance_venue_vp_with(&camera, aspect),
            None => self
                .dance_bodies
                .as_ref()
                .map(|b| self.dance_venue_vp_with(&b.camera, aspect))
                .unwrap_or_default(),
        }
    }

    // ------------------------------------------------------ the dance hall
    //
    // Retail draws the dance minigame inside the host field scene: the hall -
    // the raised stage, the yellow/black checkered dance floor, the portrait
    // banners on the walls, the spotlight cones, the speaker and lamp
    // fixtures - is the `other7` scene's own environment pack instanced by
    // its `.MAP` placement / terrain layers, textured by the same scene VRAM
    // the dancer bodies already sample. These accessors hand the page that
    // map as ONE static baked mesh in the dancer frame (the human spawn at
    // the origin, retail Y-down coordinates), so the page appends it to the
    // combined vertex buffer as unposed geometry behind the cast.

    /// Baked hall vertex positions (`[x, y, z, ...]`, dancer frame). Empty
    /// when the scene's placement layers didn't resolve - the page then keeps
    /// the neutral ground and says so.
    pub fn dance_env_positions(&self) -> Vec<f32> {
        self.dance_bodies
            .as_ref()
            .filter(|b| !b.env.is_empty())
            .map(|b| b.env.positions.clone())
            .unwrap_or_default()
    }

    /// [`Self::dance_env_positions`]' vertices in their record's own
    /// coordinates (the walk ground's in raw world space), not re-based: the
    /// play page draws each record under its placement
    /// ([`Self::dance_env_records`]), as the native window does.
    pub fn dance_env_local_positions(&self) -> Vec<f32> {
        self.dance_bodies
            .as_ref()
            .filter(|b| !b.env.is_empty())
            .map(|b| b.env.local.clone())
            .unwrap_or_default()
    }

    /// The baked hall's records in the native window's draw order, 36 words
    /// each: first vertex, vertex count, far-corner flag (record flag
    /// `0x800`), cell flag (a terrain / decoration cell, whose GTE `TR`
    /// floors under the eye words), then the column-major `psx` and `clean`
    /// model matrices in raw world coordinates
    /// ([`dance_venue::VenueDraw::placement`], the kernel the native window
    /// draws its hall records under).
    pub fn dance_env_records(&self) -> Vec<f32> {
        self.dance_bodies
            .as_ref()
            .map(|b| super::record_words(&b.env.records))
            .unwrap_or_default()
    }

    /// Per-vertex `[u, v]` texel coords for the baked hall.
    pub fn dance_env_uvs(&self) -> Vec<i32> {
        self.dance_bodies
            .as_ref()
            .map(|b| b.env.uvs.clone())
            .unwrap_or_default()
    }

    /// Per-vertex `[cba, tsb]` for the baked hall.
    pub fn dance_env_cba_tsb(&self) -> Vec<u32> {
        self.dance_bodies
            .as_ref()
            .map(|b| b.env.cba_tsb.clone())
            .unwrap_or_default()
    }

    /// The first vertex of the baked hall's farthest-corner records
    /// (record flag `0x800`, `EnvDraw::far_corner_order`): the hall bakes
    /// them last, so every triangle whose vertices sit at or past this index
    /// links at its farthest corner under PSX mode, as the native window's
    /// second hall draw does. The vertex count when no record carries it.
    pub fn dance_env_far_vertex_start(&self) -> u32 {
        self.dance_bodies
            .as_ref()
            .map(|b| b.env.far_vertex_start)
            .unwrap_or_default()
    }

    /// Triangle indices for the baked hall.
    pub fn dance_env_indices(&self) -> Vec<u32> {
        self.dance_bodies
            .as_ref()
            .map(|b| b.env.indices.clone())
            .unwrap_or_default()
    }

    /// The hall's camera-turned records (the smoke columns) under the camera
    /// [`Self::dance_venue_vp`] frames with, each as its first vertex, its
    /// vertex count and its positions, to lay over
    /// [`Self::dance_env_positions`].
    pub fn dance_env_turned_positions(&self) -> Vec<f32> {
        let mut out = Vec::new();
        if let (Some(b), Some(camera)) = (self.dance_bodies.as_ref(), self.dance_track_camera()) {
            b.env.turn_positions(&camera, b.origin, |first, turned| {
                out.extend([first as f32, (turned.len() / 3) as f32]);
                out.extend_from_slice(turned);
            });
        }
        out
    }

    /// This frame's drawable subset of [`Self::dance_env_indices`] under the
    /// camera [`Self::dance_venue_vp`] frames with: the triangles the PSX GPU
    /// would not refuse for their screen span.
    pub fn dance_env_visible_indices(&self) -> Vec<u32> {
        self.dance_track_camera()
            .map(|c| self.dance_env_visible_indices_with(&c))
            .unwrap_or_default()
    }

    /// This frame's drawable subset of [`Self::dance_marker_indices`] (the
    /// marker tiles and the animated hall props) under the camera
    /// [`Self::dance_venue_vp`] frames with, over the positions the last
    /// [`Self::dance_marker_step`] handed out.
    pub fn dance_marker_visible_indices(&self) -> Vec<u32> {
        self.dance_track_camera()
            .map(|c| self.dance_marker_visible_indices_with(&c))
            .unwrap_or_default()
    }

    pub fn dance_env_flat_rgba(&self) -> Vec<u8> {
        self.dance_bodies
            .as_ref()
            .map(|b| b.env.flat.clone())
            .unwrap_or_default()
    }

    /// [`Self::dance_env_flat_rgba`] under PSX mode ([`super::cued_flat`]).
    pub fn dance_env_flat_rgba_cued(&self) -> Vec<u8> {
        self.dance_bodies
            .as_ref()
            .map(|b| super::cued_flat(&b.env.flat, &b.env.records))
            .unwrap_or_default()
    }

    /// Per-vertex normals for the baked hall, parallel to
    /// [`Self::dance_env_local_positions`]: the meshes' own, which the native
    /// window lights the hall by under enhanced lighting.
    pub fn dance_env_normals(&self) -> Vec<f32> {
        self.dance_bodies
            .as_ref()
            .map(|b| b.env.normals.clone())
            .unwrap_or_default()
    }

    /// Each hall vertex's ground cell, eight words a vertex: the walk ground's
    /// as the native window uploads them in PSX mode
    /// (`legaia_engine_scene::field_ground::flat_refs`), zeros on every other
    /// record. Empty with no ground.
    pub fn dance_env_ground_refs(&self) -> Vec<f32> {
        let Some(env) = self.dance_bodies.as_ref().map(|b| &b.env) else {
            return Vec::new();
        };
        let Some((base, refs)) = env.ground.as_ref() else {
            return Vec::new();
        };
        let mut out = vec![0.0; env.positions.len() / 3 * 8];
        let cells = refs.as_flattened();
        out[base * 8..base * 8 + cells.len()].copy_from_slice(cells);
        out
    }
}

impl LegaiaMinigames {
    /// The camera this page's own run frames its hall with: the run's track
    /// pose, else the entry record's camera.
    fn dance_track_camera(&self) -> Option<legaia_engine_camera::psx_camera::FieldCameraView> {
        let tracked = self.dance.as_ref().and_then(|g| g.camera_pose()).map(|p| {
            dance_venue::venue_camera_at(&legaia_engine_minigames::dance::dance_scene_entry(), p)
        });
        tracked.or_else(|| self.dance_bodies.as_ref().map(|b| b.camera))
    }
}

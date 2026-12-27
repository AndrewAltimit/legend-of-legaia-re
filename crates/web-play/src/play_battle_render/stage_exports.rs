//! The battle stage's exports: the clear colour, the battle gate and VRAM,
//! the backdrop shell (static and spun), the ground grid and their depth
//! cues.

use super::*;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// What this frame's 3D pass should clear to: four linear RGBA floats
    /// from the shared
    /// [`legaia_engine_ui::battle_stage_clear`] selector, the one the native
    /// window renders with.
    ///
    /// The stage dome is a front half, so the open band above it is read as
    /// sky and the clear colour *is* that sky. This page's WebGL path cleared
    /// every mode to one hard-coded near-black, which put a black ceiling
    /// over every browser battle while the native window showed sky.
    pub fn play_scene_clear_color(&self) -> Vec<f32> {
        let stage_battle = self.play_battle_active()
            && self
                .battle_render
                .as_ref()
                .is_some_and(|b| b.stage_present());
        // The dark round Rim Elm's tree pit, on a view that sees past its skirt
        // (the native window's `frame_clear` asks the same).
        if !self.page_toggles.retail
            && !self.page_toggles.psx_render
            && let Some(h) = self.scene_host.host()
            && let Some(dark) = legaia_engine_world_views::field_view_window::pit_clear(
                &h.world,
                self.scene_host.camera(),
                self.page_toggles.view_widen,
            )
        {
            return dark.to_vec();
        }
        // The page draws no boot UI through the engine; the menu-overlay
        // screen term is the shared kernel's (`MenuRuntime::covers_field`).
        match self.scene_host.host() {
            Some(h) => legaia_engine_screens::field_frame::frame_clear_color(
                &h.world,
                false,
                &self.menu,
                stage_battle,
            )
            .to_vec(),
            None => legaia_engine_ui::battle_stage_clear::scene_clear(false, stage_battle, [0; 3])
                .to_vec(),
        }
    }

    /// `true` while a battle 3D render is built and the world is in
    /// [`SceneMode::Battle`] - the page's per-frame branch gate.
    pub fn play_battle_active(&self) -> bool {
        self.battle_render.is_some()
            && self
                .scene_host
                .host()
                .is_some_and(|h| h.world.mode == SceneMode::Battle)
    }

    /// Bumps once per battle entry; the page re-uploads the battle scene
    /// when it changes.
    pub fn play_battle_generation(&self) -> u32 {
        self.battle_render
            .as_ref()
            .map(|b| b.generation)
            .unwrap_or(0)
    }

    /// The retail 4x battle world scale the page composes onto actor draws.
    pub fn play_battle_world_scale(&self) -> f32 {
        BATTLE_WORLD_SCALE
    }

    /// The battle VRAM (1 MB): stage + flame atlas + monster/party bands.
    pub fn play_battle_vram_bytes(&self) -> Vec<u8> {
        self.battle_render
            .as_ref()
            .map(|b| b.vram.as_bytes().to_vec())
            .unwrap_or_default()
    }

    fn battle_spun(&self) -> Option<&BattleMesh> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.backdrop_spun.as_ref())
    }

    pub fn play_battle_backdrop_positions(&self) -> Vec<f32> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.backdrop.as_ref())
            .map(|m| m.stage_positions())
            .unwrap_or_default()
    }

    pub fn play_battle_backdrop_uvs(&self) -> Vec<u8> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.backdrop.as_ref())
            .map(|m| m.uvs())
            .unwrap_or_default()
    }

    pub fn play_battle_backdrop_cba_tsb(&self) -> Vec<u16> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.backdrop.as_ref())
            .map(|m| m.cba_tsb())
            .unwrap_or_default()
    }

    pub fn play_battle_backdrop_indices(&self) -> Vec<u32> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.backdrop.as_ref())
            .map(|m| m.mesh.indices.clone())
            .unwrap_or_default()
    }

    pub fn play_battle_backdrop_flat_rgba(&self) -> Vec<u8> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.backdrop.as_ref())
            .map(|m| m.flat.clone())
            .unwrap_or_default()
    }

    /// The backdrop mesh's normals, one copy's mirrored onto the other
    /// (`stage_shell_mesh`), for the enhanced light.
    pub fn play_battle_backdrop_normals(&self) -> Vec<f32> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.backdrop.as_ref())
            .map(|m| m.mesh.normals.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// The NCLIP word the page draws the fixed backdrop mesh under
    /// (`legaia_engine_scene_host::scene_host::backdrop_shell_nclip`): copy A
    /// keeps its front faces only, and the mesh carries a both-sided copy B
    /// once per winding. `0` (no cull) outside a fight with a shell.
    pub fn play_battle_backdrop_nclip(&self) -> u32 {
        self.battle_render
            .as_ref()
            .and_then(|b| b.shell.as_ref())
            .map_or(0, |sh| {
                legaia_engine_scene_host::scene_host::backdrop_shell_nclip(sh.second)
            })
    }

    /// The backdrop's drawn slot 1, one copy -
    /// empty when the draw list has no slot 1. The page draws it once per
    /// model of [`Self::play_battle_backdrop_spun_models`].
    /// In raw stage units: the models carry the battle's world scale, which
    /// keeps PSX mode's turned matrix in the q12 steps the GTE holds it in.
    pub fn play_battle_backdrop_spun_positions(&self) -> Vec<f32> {
        self.battle_spun()
            .map(|m| m.mesh.positions.iter().flatten().copied().collect())
            .unwrap_or_default()
    }
    pub fn play_battle_backdrop_spun_uvs(&self) -> Vec<u8> {
        self.battle_spun().map(|m| m.uvs()).unwrap_or_default()
    }

    pub fn play_battle_backdrop_spun_cba_tsb(&self) -> Vec<u16> {
        self.battle_spun().map(|m| m.cba_tsb()).unwrap_or_default()
    }

    pub fn play_battle_backdrop_spun_indices(&self) -> Vec<u32> {
        self.battle_spun()
            .map(|m| m.mesh.indices.clone())
            .unwrap_or_default()
    }

    pub fn play_battle_backdrop_spun_flat_rgba(&self) -> Vec<u8> {
        self.battle_spun()
            .map(|m| m.flat.clone())
            .unwrap_or_default()
    }

    /// The spun slot's colour stream under one copy while a clean view wider
    /// than 4:3 thins its mist out ahead of the edge it ends on
    /// (`legaia_engine_scene_host::scene_host::backdrop_ribbon_fade`, the
    /// native window's `tick_battle_ribbon_fade`). Empty when the copy keeps
    /// its own colours, [`Self::play_battle_backdrop_spun_flat_rgba`].
    pub fn play_battle_backdrop_spun_fade(&self, copy_b: bool) -> Vec<u8> {
        let (Some(host), Some(br)) = (self.scene_host.host(), self.battle_render.as_ref()) else {
            return Vec::new();
        };
        let (Some(spun), Some(sh)) = (br.backdrop_spun.as_ref(), br.shell.as_ref()) else {
            return Vec::new();
        };
        if self.page_toggles.psx_render || self.page_toggles.view_widen <= 1.0 {
            return Vec::new();
        }
        let Some(keep) = legaia_engine_scene_host::scene_host::backdrop_ribbon_fade(
            sh.second,
            host.world.battle_backdrop_slot_1_yaw(),
            copy_b,
            &self.battle_cam_pose(),
            &spun.mesh.positions,
            &spun.mesh.cba_tsb,
        ) else {
            return Vec::new();
        };
        let mut out = spun.flat.clone();
        for (c, k) in out.as_chunks_mut::<4>().0.iter_mut().zip(keep) {
            for v in &mut c[..3] {
                *v = (f32::from(*v) * k) as u8;
            }
        }
        out
    }

    /// This frame's two model matrices for the spun backdrop slot, copy A
    /// then copy B, 16 column-major floats each: the slot's Y angle
    /// (`World::battle_backdrop_slot_1_yaw`, wound by `FUN_80046A20`) under
    /// each copy's transform
    /// (`legaia_engine_scene_host::scene_host::backdrop_slot_1_basis`, the per-object
    /// turn of `FUN_8001ADA4`'s backdrop arm) - the native window's two
    /// draws, with the page's stage Y flip composed on. Empty outside a fight
    /// with a spun slot.
    pub fn play_battle_backdrop_spun_models(&self) -> Vec<f32> {
        let (Some(host), Some(br)) = (self.scene_host.host(), self.battle_render.as_ref()) else {
            return Vec::new();
        };
        let (Some(_), Some(sh)) = (br.backdrop_spun.as_ref(), br.shell.as_ref()) else {
            return Vec::new();
        };
        let yaw = host.world.battle_backdrop_slot_1_yaw();
        let mut out = Vec::with_capacity(32);
        for copy_b in [false, true] {
            if self.page_toggles.psx_render {
                out.extend(
                    legaia_engine_scene_host::scene_host::backdrop_slot_1_gte_model(
                        sh.second,
                        yaw,
                        copy_b,
                        &self.battle_cam_pose(),
                    ),
                );
                continue;
            }
            let r =
                legaia_engine_scene_host::scene_host::backdrop_slot_1_basis(sh.second, yaw, copy_b)
                    .map(|row| row.map(|v| v * BATTLE_WORLD_SCALE));
            // The page's stage model is the Y flip (`placementModelScaledY`),
            // so each model is `flip * scale * basis`: row 1 negated.
            out.extend_from_slice(&[
                r[0][0], -r[1][0], r[2][0], 0.0, r[0][1], -r[1][1], r[2][1], 0.0, r[0][2],
                -r[1][2], r[2][2], 0.0, 0.0, 0.0, 0.0, 1.0,
            ]);
        }
        out
    }

    /// The NCLIP word of each [`Self::play_battle_backdrop_spun_models`]
    /// draw, in the same order: copy A culls its back faces, a mirrored
    /// copy B draws both sides
    /// (`legaia_engine_scene_host::scene_host::backdrop_copy_nclip`, the
    /// native window's per-draw mark). Empty when the models are.
    pub fn play_battle_backdrop_spun_nclip(&self) -> Vec<u32> {
        let Some(br) = self.battle_render.as_ref() else {
            return Vec::new();
        };
        let (Some(_), Some(sh)) = (br.backdrop_spun.as_ref(), br.shell.as_ref()) else {
            return Vec::new();
        };
        [false, true]
            .map(|copy_b| {
                legaia_engine_scene_host::scene_host::backdrop_copy_nclip(sh.second, copy_b)
            })
            .to_vec()
    }

    /// Where each primitive of the backdrop shell's mesh stands in the
    /// backdrop pair's link walk
    /// (`legaia_engine_scene_host::scene_host::BackdropLinkWalk::shell`, the
    /// native window's `LinkWalk`): the page keys the mesh's primitives on
    /// these in a frame drawn by entry.
    pub fn play_battle_backdrop_link_places(&self) -> Vec<u32> {
        use legaia_engine_scene_host::scene_host::BackdropHalf;
        self.backdrop_walk()
            .map(|w| w.shell(BackdropHalf::Hybrid))
            .unwrap_or_default()
    }

    /// [`Self::play_battle_backdrop_link_places`] for the spun slot's mesh
    /// under copy A. Copy B's stand half of
    /// [`Self::play_battle_backdrop_link_total`] on.
    pub fn play_battle_backdrop_spun_link_places(&self) -> Vec<u32> {
        use legaia_engine_scene_host::scene_host::BackdropHalf;
        self.backdrop_walk()
            .map(|w| w.spun(BackdropHalf::Hybrid, false))
            .unwrap_or_default()
    }

    /// The places the backdrop pair takes in a frame's link order, both
    /// copies. `0` outside a fight with a shell.
    pub fn play_battle_backdrop_link_total(&self) -> u32 {
        self.backdrop_walk().map_or(0, |w| w.total())
    }

    fn backdrop_walk(&self) -> Option<&legaia_engine_scene_host::scene_host::BackdropLinkWalk> {
        Some(&self.battle_render.as_ref()?.shell.as_ref()?.walk)
    }

    pub fn play_battle_ground_positions(&self) -> Vec<f32> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.ground.as_ref())
            .map(|m| m.stage_positions())
            .unwrap_or_default()
    }

    pub fn play_battle_ground_uvs(&self) -> Vec<u8> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.ground.as_ref())
            .map(|m| m.uvs())
            .unwrap_or_default()
    }

    pub fn play_battle_ground_cba_tsb(&self) -> Vec<u16> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.ground.as_ref())
            .map(|m| m.cba_tsb())
            .unwrap_or_default()
    }

    /// The grid's triangles in the emitter's tile order. It prepends each tile
    /// to one ordering-table entry, so its first tile draws on top, and the
    /// page's opaque pass gives an equal depth to the earlier triangle.
    pub fn play_battle_ground_indices(&self) -> Vec<u32> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.ground.as_ref())
            .map(|m| m.mesh.indices.clone())
            .unwrap_or_default()
    }

    /// Where the ground grid stands this frame along X, in the page's scaled
    /// battle world (the raw shift times [`BATTLE_WORLD_SCALE`]): the camera
    /// focus rounded up to a whole cell, the translation retail's render
    /// pass gives the grid alone (`World::battle_ground_grid_shift`, the
    /// native window's grid model). `0` outside a battle. The page places
    /// the grid draw there; the cell mask is in the same cell order. A
    /// scalar, so the per-frame read returns no bytes.
    pub fn play_battle_ground_shift_x(&self) -> f32 {
        self.battle_ground_shift().0
    }

    /// [`Self::play_battle_ground_shift_x`] along Y: the focus height, which
    /// the render pass leaves out of the grid's translation, plus the part of
    /// a unit that lands the grid on its own matrix's word. Retail's Y-down
    /// sense: the page's Y-up placement takes it negated.
    pub fn play_battle_ground_shift_y(&self) -> f32 {
        self.battle_ground_shift().1
    }

    /// [`Self::play_battle_ground_shift_x`] along Z.
    pub fn play_battle_ground_shift_z(&self) -> f32 {
        self.battle_ground_shift().2
    }

    /// The cells of the ground grid the emitter draws this frame
    /// (`World::battle_ground_cell_mask`: the two culls over the cells the
    /// focus shift stands, under the draw pose), PSX mode only, as the
    /// native window's `sync_battle_ground_ambient` takes them.
    fn battle_ground_mask(&self, psx: bool) -> Vec<bool> {
        if !psx || !self.play_battle_active() {
            return Vec::new();
        }
        let extra = legaia_engine_camera::widescreen::stage_extra(self.page_toggles.view_widen);
        self.scene_host
            .host()
            .map(|h| h.world.battle_ground_cell_mask(extra))
            .unwrap_or_default()
    }

    /// `World::battle_ground_grid_shift` in scaled world units, `(0, 0, 0)`
    /// outside a battle.
    fn battle_ground_shift(&self) -> (f32, f32, f32) {
        let [x, y, z] = self
            .scene_host
            .host()
            .filter(|_| self.play_battle_active())
            .map(|h| h.world.battle_ground_grid_shift())
            .unwrap_or_default();
        (
            x * BATTLE_WORLD_SCALE,
            y * BATTLE_WORLD_SCALE,
            z * BATTLE_WORLD_SCALE,
        )
    }

    /// A change key for [`Self::play_battle_ground_cull_mask`]: `0`
    /// when every cell draws (clean rendering, no battle), otherwise a hash
    /// of the drawn-cell mask. The page re-reads the positions when it moves.
    pub fn play_battle_ground_cull_key(&self, psx: bool) -> u32 {
        let mask = self.battle_ground_mask(psx);
        if mask.iter().all(|&k| k) {
            return 0;
        }
        mask.iter().fold(0x811C_9DC5u32, |h, &k| {
            (h ^ u32::from(k)).wrapping_mul(0x0100_0193)
        }) | 1
    }

    /// One byte a ground-grid cell, `1` where retail's two culls keep it this
    /// frame and `0` where they drop it, in [`Self::play_battle_ground_positions`]'
    /// cell order (sixteen vertices a cell). Empty when every cell draws. The
    /// page collapses the dropped cells of the positions it already holds - the
    /// native window's masked index list - so a moving camera sends a cell's
    /// byte across the boundary, not its vertices.
    pub fn play_battle_ground_cull_mask(&self, psx: bool) -> Vec<u8> {
        let mask = self.battle_ground_mask(psx);
        if mask.iter().all(|&k| k) {
            return Vec::new();
        }
        mask.iter().map(|&k| u8::from(k)).collect()
    }

    /// Per-vertex `[r, g, b, 255]` packet colours of the ground grid as the
    /// scene uploads it, at the settled ambient. The live colour is
    /// [`Self::play_battle_ground_colour`].
    pub fn play_battle_ground_flat_rgba(&self) -> Vec<u8> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.ground.as_ref())
            .map(|g| g.flat.clone())
            .unwrap_or_default()
    }

    /// The one packet colour every vertex of the ground grid carries now,
    /// packed `0x00BBGGRR` - the modulation half of retail's
    /// `texel * colour / 128`. It is the **live** battle ambient `0x8007B7B0`
    /// (`World::battle_ambient_base` `+ 0x404040`), which the opening ramps
    /// up and a summon close-up ramps down; the page fills the grid's colour
    /// stream with it whenever [`Self::play_battle_ground_ambient_key`]
    /// moves, the way the native window re-uploads its grid.
    pub fn play_battle_ground_colour(&self) -> u32 {
        let [r, g, b] = legaia_engine_battle_vm::battle_ground_grid::battle_ambient_colour(
            self.battle_ambient_base(),
        );
        u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
    }

    /// Whether the fight's entry fade covers the whole scene this frame:
    /// battle init holds it at full (a black or a white screen,
    /// `World::battle_entry_fade_draw`) until the stage has loaded, which the
    /// retail-faithful mode's load makes some 150 vsyncs. Nothing of the 3D
    /// pass shows through it, so a frame with no pass that reads the finished
    /// scene (bloom's glow adds over the fade) leaves the scene out.
    pub fn play_battle_scene_covered(&self) -> bool {
        self.scene_host
            .host()
            .and_then(|h| h.world.battle_entry_fade_draw())
            .is_some_and(|(rgb, abr, _)| rgb == 0x00FF_FFFF && matches!(abr, 1 | 2))
    }

    /// The battle ambient base (`World::battle_ambient_base`, 8 bits a
    /// channel) packed `0x00BBGGRR` - a change key for the ground grid's
    /// colour: when it moves, the page re-reads
    /// [`Self::play_battle_ground_colour`] and
    /// [`Self::play_battle_ground_cue_json`].
    pub fn play_battle_ground_ambient_key(&self) -> u32 {
        let [r, g, b] = self.battle_ambient_base();
        u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
    }

    /// The live battle ambient base, or the settled neutral with no scene
    /// host.
    fn battle_ambient_base(&self) -> [u8; 3] {
        self.scene_host
            .host()
            .map(|h| h.world.battle_ambient_base())
            .unwrap_or(legaia_engine_battle_vm::battle_ground_grid::GRID_FAR_BASE_NEUTRAL)
    }

    /// The backdrop's per-draw depth cue this frame
    /// (`World::battle_backdrop_cue`, `FUN_80050120`'s `+0x78` ramp on the
    /// backdrop pair): `null` for an uncued draw, `{"hidden":true}` when the
    /// ramp has taken the pair off the draw (full weight - PROT 0903's fire
    /// tunnel), otherwise a flat pull toward black
    /// `{"far":[0,0,0],"near_z":-1,"far_z":0,"max_ir0":W}` - the same cue
    /// the native window attaches to its stage draw.
    pub fn play_battle_backdrop_cue_json(&self) -> String {
        let Some(host) = self.scene_host.host() else {
            return "null".to_string();
        };
        match host.world.battle_backdrop_cue() {
            None => r#"{"hidden":true}"#.to_string(),
            Some(w) if w > 0.0 => {
                format!(r#"{{"far":[0,0,0],"near_z":-1.0,"far_z":0.0,"max_ir0":{w}}}"#)
            }
            Some(_) => "null".to_string(),
        }
    }

    /// Whether the ground grid is on the screen this frame
    /// (`World::battle_ground_grid_drawn`: retail skips the grid's draw
    /// while a cast holds `ctx[+0x278]` bit 0 with the ambient on its
    /// floor). `true` outside a running host.
    pub fn play_battle_ground_drawn(&self) -> bool {
        self.scene_host
            .host()
            .is_none_or(|h| h.world.battle_ground_grid_drawn())
    }

    /// Ground-grid depth-cue parameters:
    /// `{"far":[r,g,b],"near_z":0,"far_z":Z,"max_ir0":M}` (display 0..1
    /// colour), or `null` when no grid is up. The page attaches this to the
    /// grid placement as a **per-draw** cue, so the browser grid fogs into
    /// the stage's far colour exactly as the native `DrawCue` seam does.
    ///
    /// `far_z` is a VIEW-depth window in GTE units, and is **not** scaled:
    /// the grid's vertices ride [`BATTLE_WORLD_SCALE`] as a model transform,
    /// but the camera's translation trio is already in view units, so the
    /// fragment's view depth is retail's `SZ` as-is (see
    /// `docs/subsystems/battle.md`, the grid's depth cue).
    pub fn play_battle_ground_cue_json(&self) -> String {
        let Some(br) = self.battle_render.as_ref().filter(|b| b.grid_far.is_some()) else {
            return "null".to_string();
        };
        use legaia_engine_battle_vm::battle_ground_grid as grid;
        // The far colour `0x8007BB48` follows the same live base as the
        // near colour (both ramp through a summon close-up).
        let far = grid::grid_far_colour(self.battle_ambient_base(), br.outdoor)
            .map(|c| f32::from(c) / 255.0);
        format!(
            r#"{{"far":[{},{},{}],"near_z":0.0,"far_z":{},"max_ir0":{}}}"#,
            far[0],
            far[1],
            far[2],
            grid::grid_cue_far_z(),
            grid::grid_cue_max_ir0()
        )
    }
}

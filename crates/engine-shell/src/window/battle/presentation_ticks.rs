//! The battle's per-frame presentation ticks: face tables and face stamps,
//! Seru names, the status and effect CLUT cycles, the stage shell, the ground
//! ambient and the VRAM residency check.

use super::*;

impl PlayWindowApp {
    /// Lazily read the static face-frame tables out of the boot source's
    /// `SCUS_942.54` (`legaia_actor_formats::face_anim::FaceFrameTables`). A failed
    /// attempt (disc-free run / unparsable executable) is remembered so the
    /// probe only runs once; facial animation is simply skipped then.
    pub(in crate::window) fn load_face_tables(&mut self) {
        if self.battle_face_tables.attempted() {
            return;
        }
        use legaia_engine_scene::vfs::Vfs;
        let scus = if let Some(root) = self.extracted_root.as_deref() {
            legaia_engine_scene::vfs::DirVfs::new(root)
                .ok()
                .and_then(|v| v.read("SCUS_942.54").ok())
        } else if let Some(disc) = self.disc_path.as_deref() {
            legaia_engine_scene::vfs::DiscVfs::open(disc)
                .ok()
                .and_then(|v| v.read("SCUS_942.54").ok())
        } else {
            None
        };
        if self.battle_face_tables.load(scus.as_deref()) {
            log::info!(
                "play-window: SCUS face-frame tables unavailable - battle faces stay neutral"
            );
        }
    }

    /// Read the spell/seru display-name table from the boot SCUS so the
    /// seru-trade overlay can label each offer. Called once at launch
    /// (`window/run.rs`); a disc-free run leaves it `None` (offers fall back
    /// to "Seru NN").
    pub(in crate::window) fn ensure_seru_names(&mut self) {
        if self.seru_names.is_some() {
            return;
        }
        use legaia_engine_scene::vfs::Vfs;
        let scus = if let Some(root) = self.extracted_root.as_deref() {
            legaia_engine_scene::vfs::DirVfs::new(root)
                .ok()
                .and_then(|v| v.read("SCUS_942.54").ok())
        } else if let Some(disc) = self.disc_path.as_deref() {
            legaia_engine_scene::vfs::DiscVfs::open(disc)
                .ok()
                .and_then(|v| v.read("SCUS_942.54").ok())
        } else {
            None
        };
        self.seru_names = scus
            .as_deref()
            .and_then(legaia_game_tables::spell_names::SpellNameTable::from_scus);
    }

    /// The battle VRAM's per-tick re-stamps through the steps the page runs
    /// too (`legaia_engine_session::battle_vram`): the party's facial
    /// animation, then the status CLUT recolour, the effect CLUT stages and
    /// the stage module's queued `MoveImage`s. One re-upload when any texel
    /// moved, which moves the expected resident generation along with it so
    /// [`Self::check_battle_vram_residency`] does not read the refresh as a
    /// clobber.
    pub(in crate::window) fn tick_battle_vram_restamps(&mut self) {
        use legaia_engine_session::battle_vram::{stamp_battle_faces, step_battle_vram_edits};
        let world = &mut self.session.host.world;
        let mut dirty = false;
        if let Some(vram) = self.battle_vram.as_mut() {
            dirty |= stamp_battle_faces(
                world,
                &self.battle_face_tables,
                &mut self.battle_faces,
                vram,
            );
        }
        dirty |= step_battle_vram_edits(
            world,
            &mut self.battle_hud.status_clut,
            self.battle_vram.as_mut(),
        );
        if dirty
            && let (Some(r), Some(vram)) = (self.win.renderer.as_ref(), self.battle_vram.as_ref())
        {
            match r.upload_vram(vram) {
                Ok(v) => {
                    self.battle_vram_generation = Some(v.generation());
                    self.uploaded_vram = Some(v);
                }
                Err(e) => log::error!("play-window: battle re-stamp VRAM re-upload: {e:#}"),
            }
        }
    }

    /// A changed backdrop object list mid-fight
    /// (`SceneHost::battle_stage_object_indices` - the evolved-Cort
    /// arrival's slot-0 rebind) re-builds the stage shell meshes in place.
    /// The same arrival's VRAM edit is [`Self::tick_battle_vram_restamps`]'s.
    pub(in crate::window) fn tick_battle_stage_shell(&mut self) {
        let (Some(idx), Some((built, second))) =
            (self.battle_stage_mesh, self.battle_stage_shell.clone())
        else {
            return;
        };
        let Some((tmd, raw)) = self.scene_tmd_data.get(idx).cloned() else {
            return;
        };
        let objects = self
            .session
            .host
            .battle_stage_object_indices(tmd.objects.len());
        if objects == built {
            return;
        }
        let Some(r) = self.win.renderer.as_ref() else {
            return;
        };
        // The one mid-fight edit, the slot-0 rebind, leaves slot 1 holding
        // the object it held; its meshes are rebuilt for their places in the
        // new list's link walk. A list with no slot 1 drops them.
        let up = upload_stage_shell(r, &tmd, &raw, second, &objects);
        if let Some(m) = up.fixed {
            self.meshes[idx] = m;
        }
        match (self.battle_stage_color_mesh, up.fixed_color) {
            (Some(ci), Some(cm)) => self.color_meshes[ci] = cm,
            (Some(_), None) => self.battle_stage_color_mesh = None,
            (None, Some(cm)) => {
                self.battle_stage_color_mesh = Some(self.color_meshes.len());
                self.color_meshes.push(cm);
            }
            (None, None) => {}
        }
        self.battle_stage_ribbon = up.ribbon;
        match (self.battle_stage_spun_mesh, up.spun) {
            (Some(i), Some([a, b])) => {
                self.meshes[i] = a;
                self.meshes[i + 1] = b;
            }
            _ => self.battle_stage_spun_mesh = None,
        }
        match (self.battle_stage_spun_color_mesh, up.spun_color) {
            (Some(i), Some([a, b])) => {
                self.color_meshes[i] = a;
                self.color_meshes[i + 1] = b;
            }
            _ => self.battle_stage_spun_color_mesh = None,
        }
        log::info!("play-window: battle stage shell re-bound to objects {objects:?}");
        self.battle_stage_shell = Some((objects, second));
    }

    /// Have the battle's stage shell and ground grid uploaded again as they
    /// stand: an upload under PCSX-Redux's texel rule packs each primitive's
    /// corners where the lit looks read a normal.
    pub(in crate::window) fn rebuild_battle_stage(&mut self) {
        if let Some((built, _)) = self.battle_stage_shell.as_mut() {
            built.clear();
        }
        self.tick_battle_stage_shell();
        // The next `sync_battle_ground_ambient` sees another colour.
        self.battle_ground_rgbc = self.battle_ground_rgbc.map(|c| !c);
    }

    /// Follow the live battle ambient on the ground grid: the pre-cue vertex
    /// colour is the ambient `0x8007B7B0` (base `+ 0x404040`) and the cue's
    /// far colour `0x8007BB48` is derived from the same base, both of which a
    /// summon close-up ramps down (`World::battle_ambient_base`, docs:
    /// battle.md "A cast dims it"). The far colour is re-derived every frame;
    /// the grid mesh bakes the near colour into its vertices, so it is rebuilt
    /// only on the frames the ambient moves.
    pub(in crate::window) fn sync_battle_ground_ambient(&mut self) {
        use legaia_engine_battle_vm::battle_ground_grid as grid;
        let Some(gi) = self.battle_ground_mesh else {
            return;
        };
        if self.session.host.world.mode != SceneMode::Battle {
            return;
        }
        self.cycle_battle_ground_diag();
        let base = self.session.host.world.battle_ambient_base();
        self.battle_ground_cue_far = Some(
            grid::grid_far_colour(base, self.battle_stage_outdoor).map(|c| f32::from(c) / 255.0),
        );
        let near = grid::battle_ambient_colour(base);
        // Retail's two cell culls (`grid::cell_mask`): the far bracket and the
        // screen reject decide which cells the emitter draws this frame. PSX
        // mode only; clean rendering draws the whole plane.
        let mask = if self.psx_render {
            self.session.host.world.battle_ground_cell_mask(
                legaia_engine_camera::widescreen::stage_extra(self.view_widen()),
            )
        } else {
            Vec::new()
        };
        if near == self.battle_ground_rgbc && mask == self.battle_ground_mask {
            return;
        }
        let Some(r) = self.win.renderer.as_ref() else {
            return;
        };
        // The vertex streams change only with the colour, so a colour change
        // rebuilds and re-uploads the mesh; a mask change (most frames while
        // the camera moves) re-indexes the uploaded vertices. Each sub-quad
        // owns its four vertices, which is what `reindex_vram_mesh` needs.
        if near != self.battle_ground_rgbc || self.battle_ground_built.is_none() {
            let g = build_battle_ground_grid(near);
            match upload_ground_grid(r, &g) {
                Ok(m) => {
                    self.meshes[gi] = m;
                    self.battle_ground_rgbc = near;
                    self.battle_ground_mask = Vec::new();
                    self.battle_ground_built = Some(g);
                }
                Err(e) => {
                    log::warn!("play-window: battle ground grid re-colour: {e:#}");
                    return;
                }
            }
        }
        if mask == self.battle_ground_mask {
            return;
        }
        let Some(g) = self.battle_ground_built.as_ref() else {
            return;
        };
        let indices = grid::masked_indices(&g.indices, &mask);
        if indices.is_empty() {
            // Every cell culled: the grid is off the frame
            // (the redraw skips its draw), and wgpu takes no empty buffer.
            self.battle_ground_mask = mask;
            return;
        }
        match r.reindex_vram_mesh(&mut self.meshes[gi], &g.positions, &g.cba_tsb, &indices) {
            Ok(()) => self.battle_ground_mask = mask,
            Err(e) => log::warn!("play-window: battle ground grid cell cull: {e:#}"),
        }
    }

    /// The battle ground diagnostic cycle, for a diagnostic build only (an
    /// Android APK made with `LEGAIA_DIAG_GROUND_CYCLE` set, or any host run
    /// with it in the environment, where a test's number holds that test):
    /// every [`GROUND_DIAG_SECS`] seconds of a
    /// battle the ground grid steps to the next test, named on the notice
    /// line, so one recording of a battle shows each test in turn. Off, it
    /// does nothing and the renderer's diagnostic stays `0`.
    pub(in crate::window) fn cycle_battle_ground_diag(&mut self) {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        if option_env!("LEGAIA_DIAG_GROUND_CYCLE").is_none()
            && std::env::var_os("LEGAIA_DIAG_GROUND_CYCLE").is_none()
        {
            return;
        }
        let secs = START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs();
        // A number in the environment holds that one test.
        let held = std::env::var("LEGAIA_DIAG_GROUND_CYCLE")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|&m| (m as usize) < GROUND_DIAG_TESTS.len());
        let mode =
            held.unwrap_or(((secs / GROUND_DIAG_SECS) % GROUND_DIAG_TESTS.len() as u64) as u32);
        self.battle_ground_diag = mode;
        if let Some(r) = self.win.renderer.as_ref() {
            r.set_ground_diag(GROUND_DIAG_BITS[mode as usize]);
        }
        let left = GROUND_DIAG_SECS - secs % GROUND_DIAG_SECS;
        self.show_notice(format!(
            "Ground test {mode}: {} ({left})",
            GROUND_DIAG_TESTS[mode as usize]
        ));
    }

    /// Residency guard: while a battle texture is expected to be GPU-resident,
    /// verify no other path re-uploaded VRAM over it this frame. The
    /// white-speckle party bug (a background CLUT animator re-uploading the
    /// field snapshot mid-battle) was invisible to every CPU-side VRAM oracle
    /// because they never check *which* upload the draw samples. On a
    /// violation: log loudly, fail debug builds, and self-heal by re-uploading
    /// the stashed battle VRAM.
    pub(in crate::window) fn check_battle_vram_residency(&mut self) {
        if self.session.host.world.mode != SceneMode::Battle {
            return;
        }
        let Some(expected) = self.battle_vram_generation else {
            return;
        };
        let current = self.uploaded_vram.as_ref().map(|v| v.generation());
        if current == Some(expected) {
            return;
        }
        log::error!(
            "play-window: battle VRAM clobbered mid-battle (expected upload \
             generation {expected}, GPU holds {current:?}); re-uploading the \
             battle texture"
        );
        debug_assert!(
            false,
            "battle VRAM residency violated: expected generation {expected}, found {current:?}"
        );
        if let (Some(r), Some(vram)) = (self.win.renderer.as_ref(), self.battle_vram.as_ref()) {
            match r.upload_vram(vram) {
                Ok(v) => {
                    self.battle_vram_generation = Some(v.generation());
                    self.uploaded_vram = Some(v);
                }
                Err(e) => log::error!("play-window: battle VRAM re-upload (heal): {e:#}"),
            }
        }
    }
}

/// How long each battle ground diagnostic runs (`cycle_battle_ground_diag`).
const GROUND_DIAG_SECS: u64 = 6;

/// The battle ground diagnostic's tests in cycle order. Each raw test draws
/// one vertex-stage value through the flat (provoking vertex) varying and
/// nothing else: the colour after the overworld cue; after the vertex cue
/// (where the flat varying is written); the same value written last, after
/// the affine scaling; `192` times the clip `w`; the vertex stage's switches;
/// the attribute's bytes as fetched. Then the interpolated colour raw at
/// the floor's own depth instead of the far bucket (`push_actors`).
const GROUND_DIAG_TESTS: [&str; 8] = [
    "normal",
    "colour after the overworld cue",
    "colour after the vertex cue",
    "same colour written last",
    "192 times clip w",
    "switches: red cue, green flags, blue skip",
    "colour bytes shown raw",
    "interpolated colour raw at real depth",
];

/// [`GROUND_DIAG_TESTS`]' `Renderer::set_ground_diag` bit sets.
const GROUND_DIAG_BITS: [u32; 8] = [0, 768, 256, 1280, 2304, 4352, 320, 32];

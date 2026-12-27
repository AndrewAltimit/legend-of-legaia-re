//! The field fog pool's scene-entry install and per-frame render step, as
//! `World` methods - the seam both hosts draw the fog through.
//!
//! Retail splits the system across three sites: MAIN INIT allocates the pool
//! and the MAN installer (`FUN_8003AEB0`) hands the scene's section-4 table
//! to `DAT_80073ED8` and clears the gate; the ambient emitter spawns into
//! the pool from the actor pass; and the field render pass (`0x80026EBC` in
//! `FUN_80026CE4`) ages, moves and draws the pool when the game mode is `3`
//! and the gate word is set. The first two land here and in
//! `World::tick_cutscene_elements`; the third is [`World::fog_render_step`],
//! which each host calls from its draw path with the camera it is about to
//! draw the scene through, so the sheets project through the same matrix
//! as the geometry.

use super::*;
use legaia_engine_camera::psx_camera::FieldCameraView;
use legaia_engine_field::fog_particles::{
    FOG_CAP_DEFAULT, FOG_DPAD_MASK, FogFrameEnv, FogQuad, FogView,
};
use legaia_engine_mode::mode::SceneMode;

/// MAN sibling-section index (`sibling_sections()[3]`) that installs into
/// `DAT_80073ED8` - section 4 of the six.
const FOG_REGION_SIBLING_SECTION: usize = 3;

impl World {
    /// The seated player's world position (`+0x14 / +0x16 / +0x18` of the
    /// player actor) as the fog code reads it: the player actor's move
    /// state, which is where scene entry seats the player and the field
    /// loop moves it; the VM ctx position is the fallback for a world with no
    /// player actor.
    pub fn fog_player_world_pos(&self) -> [i32; 3] {
        let slot = usize::from(self.player_actor_slot.unwrap_or(0));
        match self.actors.get(slot) {
            Some(a) => [
                i32::from(a.move_state.world_x),
                i32::from(a.move_state.world_y),
                i32::from(a.move_state.world_z),
            ],
            None => [
                i32::from(self.field_ctx.world_x as i16),
                i32::from(self.field_ctx.world_y as i16),
                i32::from(self.field_ctx.world_z as i16),
            ],
        }
    }

    /// Scene-entry reset: a fresh pool, the gate clear, no regions, the
    /// default cap - what MAIN INIT's allocation (`0x801D7364`) and the field
    /// reset's `sw zero,-0x47ac` + `sw a0,-0x4350` (`0x8003B690` /
    /// `0x8003B6E8`) leave behind on every field entry.
    ///
    ///
    /// The live word `_DAT_8007BCA8` is not part of it. Its only writer is the
    /// render walk (`sw zero,0x990(gp)` at `0x8003F398`, the survivors' store
    /// at `0x8003F3C8`): neither the init nor the installer stores it, so the
    /// arrival frame's spawner still compares the count the scene before left.
    /// `doman_arrival_from_korb2` holds `map03`'s `30` through the whole init
    /// against `doman`'s cap of `24`, and its first pass calls the spawner six
    /// times and seats nothing; the walk that follows that pass zeroes it.
    ///
    /// REF: FUN_801D6704, FUN_8003AEB0, FUN_8003F348
    pub fn reset_fog_for_scene_entry(&mut self) {
        let live = self.fog.live;
        self.fog.reset();
        self.fog.live = live;
        self.fog.gate = false;
        self.fog.regions.clear();
        self.fog.cap = FOG_CAP_DEFAULT;
    }

    /// A battle's return to the field: the field init allocates the pool
    /// afresh and clears every record's alive byte on every entry, the
    /// re-entry one included (`0x801D7324..0x801D73D4`: all of the init's
    /// arms join at `0x801D7324`, the battle return's through the BGM poll),
    /// so the sheets a fight interrupted are gone and the spawner fills the
    /// pool again from the first field pass. Only the records go: the gate,
    /// the regions and the cap are the field reset's, and the live word is
    /// the render walk's ([`Self::reset_fog_for_scene_entry`]).
    ///
    /// REF: FUN_801D6704 (`0x801D7364..0x801D73D4`), FUN_8001FA00
    pub fn reset_fog_for_battle_return(&mut self) {
        let live = self.fog.live;
        self.fog.reset();
        self.fog.live = live;
    }

    /// Install the scene MAN's section-4 fog-region table - the
    /// `DAT_80073ED8` / `DAT_80073EDC` pair `FUN_8003AEB0` sets from the
    /// section (`+3` = count, records from `+4`) - and the pool cap the same
    /// installer derives from the MAN header
    /// ([`legaia_engine_field::fog_particles::fog_cap_for_man`]).
    ///
    /// REF: FUN_8003AEB0
    pub fn install_fog_regions(
        &mut self,
        man_file: &legaia_scene_formats::man_section::ManFile,
        man: &[u8],
    ) {
        self.fog.regions = man_file
            .sibling_sections()
            .get(FOG_REGION_SIBLING_SECTION)
            .and_then(|s| s.body(man))
            .map(legaia_render_kernels::fog_volume::parse_fog_regions)
            .unwrap_or_default();
        // `_DAT_8007BCB0`, seated by the same installer from the MAN's
        // header byte `+1` (`0x8003B6BC..0x8003B6E8`).
        self.fog.cap = legaia_engine_field::fog_particles::fog_cap_for_man(man);
    }

    /// One rendered frame of the fog pool through `view` - the field render
    /// pass's `0x80026EA4..0x80026F28`: nothing outside game mode `3` or
    /// while the gate word is clear; otherwise the pool walk with this
    /// frame's `dt`, player position, held pad, camera vertical offset and
    /// global tint.
    ///
    /// Game mode `3` is both [`SceneMode::Field`] and the kingdom overworld
    /// ([`SceneMode::WorldMap`]): retail runs the overworld as an ordinary
    /// field-run scene, and on the `map01` resident state
    /// (`keikoku_chest_preload`) the gate is up and all `0x48` records of the
    /// raised cap are live, every one at the overworld spawner's lifted
    /// height. `view` is the frame's field-frame pose
    /// ([`legaia_engine_field::camera_frame::FieldCameraFrame::field_view`]); it is also
    /// kept as the camera the next spawn's overworld depth test reads.
    ///
    /// Returns the quads to composite this frame, also kept in
    /// [`World::fog_quads`]. The `dt` is the frame step every game pass since
    /// the previous call banked (retail's `DAT_1F800393` as the render pass
    /// sees it); a call with no pass in between keeps the last frame's quads
    /// and walks nothing.
    ///
    /// REF: FUN_80026CE4 (the pass; its fog stage at `0x80026EA4`)
    /// `_DAT_8007B850 & 0xF000` (`0x8003F6CC..0x8003F6D8`): whether the
    /// packed held word carries a D-pad bit, which ages a particle by the
    /// player three times faster again. The pump holds the raw layout,
    /// where the same mask names the face buttons, so the word is packed
    /// first.
    ///
    /// REF: FUN_8003F3FC (`0x8003F6CC..0x8003F6E4`)
    fn fog_dpad_held(&self) -> bool {
        let held = legaia_engine_system::pad::retail_packed(self.input.retail_pad().held as u16);
        u32::from(held) & FOG_DPAD_MASK != 0
    }

    pub fn fog_render_step(&mut self, view: &FieldCameraView) -> &[FogQuad] {
        let dt = self.fog.pending_dt.min(u32::from(u8::MAX)) as u8;
        self.fog.pending_dt = 0;
        self.fog.depth_view = Some(*view);
        // The overworld map display stops the pass: its field caller
        // `FUN_801D0D38` is reached from the walk frame `FUN_801D1344`, which
        // the mode-13 handler does not run (and whose bytes PROT 0981 has
        // replaced).
        if !Self::fog_mode(self.mode) || !self.fog.gate || self.world_map.map_display.is_some() {
            self.fog.last_dt = dt;
            self.fog.quads.clear();
            self.fog.quads_view = None;
            return &self.fog.quads;
        }
        // A vsync between two game frames: retail's render pass does not run
        // (the frame on screen is the last pass's), so the pool is neither
        // walked nor culled. A walk here would still kill a record whose
        // last pass aged it past the fade-out, a vsync before retail's next
        // pass does, and the spawner would read the freed slot a pass early.
        if dt == 0 {
            return &self.fog.quads;
        }
        self.fog.last_dt = dt;
        // `_DAT_8007BCB8..BA`: the op `0x4C 0x12` global multiply tint,
        // `0x80` neutral - the same ramp the scene grade reads.
        let tint = self
            .presentation
            .tint
            .as_ref()
            .map(|t| {
                t.factor()
                    .map(|f| (f * 128.0).round().clamp(0.0, 255.0) as u8)
            })
            .unwrap_or([0x80; 3]);
        let env = FogFrameEnv {
            dt,
            player: self.fog_player_world_pos(),
            dpad_held: self.fog_dpad_held(),
            y_offset: self.camera.offset_ease,
            tint,
            window: self.terrain.region_attributes.box_bytes,
        };
        let proj = self.field_fx_view(view);
        self.fog.quads_view = Some(*view);
        self.fog.render_step(&proj, &env)
    }

    /// Re-run the frame's render step over a pool whose records were just
    /// replaced (`FogPool::install_snapshot`), with the `dt` the frame's own
    /// step used - capture alignment for the retail comparison's frame,
    /// never a game path. The tick's step already aged and drew the
    /// engine's own records; the snapshot replaces them, and the frame
    /// draws the retail records aged, drifted and lit by this frame's step,
    /// as retail's render pass drew them. The step runs once per tick
    /// everywhere else, so this is the one place a frame steps twice.
    pub fn restep_fog_render(&mut self, view: &FieldCameraView) -> &[FogQuad] {
        self.fog.pending_dt = u32::from(self.fog.last_dt);
        self.fog_render_step(view)
    }

    /// The projection the field screen-space effects (fog sheets, drop
    /// shadows) draw through for a frame whose field-frame pose is `view`,
    /// with its depths scaled onto the mesh frame the hosts draw the scene
    /// through.
    ///
    /// Both hosts hand these effects `FieldCameraFrame::field_view` of a
    /// frame resolved with no cutscene view, so in [`SceneMode::WorldMap`]
    /// that frame is the overworld walk frame, whose matrix composes the 6x
    /// world scale (`camera_frame::world_map_walk_vp`): its `clip.w` is six
    /// times the field view's. Screen positions agree either way; a depth
    /// taken at the field view's `w` would sit six times nearer than the
    /// continent under it in the depth buffer, and pass every test.
    ///
    /// A scripted shot on the overworld draws the scene through the plain
    /// field frame (`FieldCameraFrame::Cutscene`), at `1x`: the six there
    /// put every sheet behind the ground it lies on, and the mist round the
    /// Soren's take-off (`map03` P2[13]) went missing.
    pub fn field_fx_view(&self, view: &FieldCameraView) -> FogView {
        let scale = if self.mode == SceneMode::WorldMap && !self.scripted_shot_frames_scene() {
            legaia_engine_field::camera_frame::WORLD_MAP_WORLD_SCALE
        } else {
            1.0
        };
        FogView::from_field_view(view).with_depth_scale(scale)
    }

    /// Whether an op-`0x45` shot frames the scene instead of the follow or
    /// overworld walk camera: a timeline is up and has staged a camera
    /// parameter. Both hosts ask it through
    /// `engine-world-views::camera_view::cutscene_owns_camera`, which says
    /// why a battle never answers yes.
    pub fn scripted_shot_frames_scene(&self) -> bool {
        self.mode != SceneMode::Battle
            && !self.camera.state.params.is_empty()
            && (self.cutscene_timeline_active() || self.field_scripts_held_for_battle())
    }

    /// The mode this frame's 3D scene draws under: the suspended scene's
    /// while the pause wipe darkens it with the world already in
    /// [`SceneMode::Menu`] (retail's field overlay draws its whole frame
    /// until the menu spawns and game mode `0x16` follows), else
    /// [`Self::mode`]. Every field draw gate asks this rather than the
    /// mode word, or the wipe's first frames drop the drop shadows, strips,
    /// lights and the visible-tile crop retail keeps drawing. The same holds
    /// while the spawned menu's overlay loads and the field's last frame
    /// stands under the curtain (`MenuState::held_frame_mode`).
    pub fn draw_mode(&self) -> SceneMode {
        match (
            self.mode,
            self.menu.suspended_mode.or(self.menu.held_frame_mode),
        ) {
            (SceneMode::Menu, Some(m)) => m,
            (m, _) => m,
        }
    }

    /// Whether `mode` is one the fog pass runs in - retail's game mode `3`,
    /// which the port splits into the field and the kingdom overworld. The
    /// hosts gate their draw-path call on this so they cannot disagree.
    pub fn fog_mode(mode: SceneMode) -> bool {
        matches!(mode, SceneMode::Field | SceneMode::WorldMap)
    }

    /// The quads the last [`World::fog_render_step`] produced.
    pub fn fog_quads(&self) -> &[FogQuad] {
        &self.fog.quads
    }

    /// The projection a frame drawn through `drawn` (field frame, the pose
    /// [`Self::fog_render_step`] takes) re-projects [`Self::fog_quads`]
    /// through ([`FogQuad::reproject`]), or `None` to draw them as the pass
    /// left them.
    ///
    /// The pool walks once a game pass, and a camera that has moved since -
    /// the smooth camera's per-vsync pose, or the focus the smooth walk
    /// carries between passes - would leave the sheets standing on the
    /// screen while the scene slides under them. Under the smooth camera
    /// (`WorldToggles::smooth_camera`) each sheet follows the drawn camera;
    /// off, or drawn through the pass's own camera, `None`.
    pub fn fog_reprojection(&self, drawn: Option<&FieldCameraView>) -> Option<FogView> {
        if !self.toggles.smooth_camera || self.fog.quads.is_empty() {
            return None;
        }
        let drawn = drawn?;
        if self.fog.quads_view.as_ref()? == drawn {
            return None;
        }
        Some(self.field_fx_view(drawn))
    }
}

#[cfg(test)]
mod dpad_tests {
    use super::*;
    use legaia_engine_system::input::PadButton;

    /// The boost reads the D-pad, not the face buttons the same mask names
    /// in the raw layout.
    #[test]
    fn the_fog_boost_reads_the_dpad() {
        let mut w = World::new();
        for (b, want) in [
            (PadButton::Up, true),
            (PadButton::Left, true),
            (PadButton::Cross, false),
            (PadButton::Square, false),
        ] {
            w.input.set_pad(b.mask());
            assert_eq!(w.fog_dpad_held(), want, "{b:?}");
        }
    }
}

#[cfg(test)]
mod battle_return_tests {
    use super::*;
    use legaia_engine_field::fog_particles::FogParticle;

    /// The battle return's init allocates the pool afresh: every sheet the
    /// fight interrupted is gone, while the gate, the cap and the live word
    /// the render walk left stay.
    #[test]
    fn a_battle_return_clears_the_sheets_and_keeps_the_gate() {
        let mut w = World::new();
        w.fog.gate = true;
        w.fog.cap = 30;
        w.fog.install_snapshot(&[FogParticle {
            slot: 3,
            age: 100,
            ..FogParticle::default()
        }]);
        w.fog.live = 27;
        w.reset_fog_for_battle_return();
        assert!(w.fog.records.iter().all(|r| !r.alive));
        assert_eq!(w.fog.free_stack().0, 79);
        assert!(w.fog.gate);
        assert_eq!(w.fog.cap, 30);
        assert_eq!(w.fog.live, 27);
    }

    /// The mist takes the walk camera's six-times depth on the overworld and
    /// the plain depth under a scripted shot there, whose scene is drawn
    /// through the field frame.
    #[test]
    fn a_scripted_overworld_shot_keeps_the_mist_at_field_depth() {
        let view = FieldCameraView {
            focus: [0.0; 3],
            pitch: 0.7,
            yaw: 0.0,
            roll: 0.0,
            h: 368.0,
            tr_eye: [0.0, 0.0, 1840.0],
        };
        let mut w = World::new();
        w.mode = SceneMode::WorldMap;
        let scaled = |w: &World| {
            let plain = FogView::from_field_view(&view).w_at_sz(6000.0);
            w.field_fx_view(&view).w_at_sz(6000.0) != plain
        };
        assert!(scaled(&w), "walking");
        w.camera
            .state
            .params
            .push(legaia_engine_vm::field::CameraParam { slot: 0, value: 0 });
        assert!(scaled(&w), "a parameter with no timeline up");
        w.cutscene.timeline = Some(
            legaia_engine_field::cutscene_timeline::CutsceneTimeline::new(
                vec![0x4A, 0xFF, 0x7F],
                0,
            ),
        );
        assert!(w.scripted_shot_frames_scene());
        assert!(!scaled(&w), "a scripted shot");
    }
}

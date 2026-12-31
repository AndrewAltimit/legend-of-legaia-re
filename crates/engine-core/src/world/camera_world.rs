//! The field camera's `World` seam.
//!
//! The camera - presets, the zone follow composer and ease, the script
//! mover, the event router, the follow knobs - lives in
//! [`legaia_engine_field::camera`].
//! It reaches the world only through [`CameraWorld`]; this module is where
//! `World` implements it, each method a forward to the field or method the
//! camera used to read directly.

use legaia_engine_field::camera::*;

use crate::world::World;
use legaia_engine_field::field_events::FieldEvent;

impl World {
    /// Whether an op-`0x45` glide staged now comes from a context the
    /// frame's actor-list walk has no node after, so the mover it allocates
    /// (linked at the tail of list `0`, `FUN_80020454`) is not reached this
    /// frame: a spawned record context (the modal timeline or a helper; the
    /// record contexts are the newest nodes of list `0`) or a placement's or
    /// object's record (list `2`, walked after list `0`). The system script's
    /// slice runs from an earlier node of list `0`, so its glide steps on the
    /// frame it arms.
    ///
    /// Three PCSX-Redux walk films show a record's glide taking its first
    /// step a game frame after the op: `vozz_genesis_tree_gala_at_tree`
    /// (`P2[12]`'s `45 C0 74 00` at vsync `434`, the camera first moving at
    /// `436`), `bylon_mist_gala_goes_ahead` (`62` / `64`) and
    /// `nilboa_delilas_family_pose` (`176` / `178`).
    ///
    /// REF: FUN_801DD310, FUN_80020DE0, FUN_80020454, FUN_8002519C
    /// The script-side glide count (`CameraState::glide_frames`, the count a
    /// `4C CD` waits on) for an op-`0x45` glide of `apply` frames armed now.
    ///
    /// A glide armed while a mover still lives re-arms that mover in place:
    /// `FUN_801DD310` looks the live one up by its tick word
    /// (`jal 0x8003CF04` with `0x801DC0BC` at `0x801DD348`) and, found, reseeds
    /// its pair block and clears its progress (`0x801DD39C..0x801DD49C`) with no
    /// new node. The mover keeps the place the spawn gave it, the tail of list
    /// `0` behind the record contexts, so a record context that re-arms it is
    /// walked ahead of it and the mover credits the step on the arming frame,
    /// where a fresh one ([`Self::glide_armed_after_walk`]) waits a frame. The
    /// count spends this vsync's unit at once; the frame's other vsyncs spend
    /// theirs as on any frame. A placement's or a talk's record runs after list
    /// `0` and its re-arm waits as a fresh arm does.
    ///
    /// REF: FUN_801DD310, FUN_8003CF04, FUN_8002519C
    pub(crate) fn armed_glide_frames(&self, apply: i32) -> i32 {
        // A fresh mover steps on the arming walk too when any node stands
        // behind the record ([`Self::node_linked_behind_records`]):
        // `deroa_field_route_walk`'s `P2[9]` arms a `220`-frame glide at pass
        // `7028` with flat `23` arcing, and its `4C CD` lets the record on at
        // `7249`, the pass after the mover's last step. `opstati` `P2[0]`
        // arms its `1000`-frame glide ahead of the ambient emitter and moves
        // on at `5111` of a New Game, not a game frame later.
        let rearm_on_frame = apply > 0
            && self.field_vm.in_spawned_record_slice
            && (self.camera.state.glide_frames > 0 || self.node_linked_behind_records());
        if rearm_on_frame {
            apply - 1
        } else {
            apply.max(0)
        }
    }

    /// The script-side glide count for an op-`0x45` APPLY of `apply`
    /// frames ([`Self::armed_glide_frames`]), which a snap (`apply == 0`)
    /// zeroes by marking the live mover dead: its node stays linked behind
    /// the records through the next frame's walk
    /// (`crate::world::FieldVmState::dead_mover_slices`).
    ///
    /// REF: FUN_801DE084
    pub(crate) fn arm_camera_glide(&mut self, apply: i32) {
        if apply <= 0 && (self.camera.state.glide_frames > 0 || self.field_vm.glide_lands_next_walk)
        {
            self.field_vm.dead_mover_slices = 2;
        }
        // A fresh mover node (none live, none dead and still linked) is
        // linked on this tick; a re-armed one keeps the place it had.
        if apply > 0
            && self.camera.state.glide_frames <= 0
            && self.field_vm.dead_mover_slices == 0
            && !self.field_vm.glide_lands_next_walk
        {
            self.field_vm.mover_linked_tick = self.frame;
        }
        let frames = self.armed_glide_frames(apply);
        self.field_vm.glide_count_trails_mover = frames > 0 && frames == apply;
        self.field_vm.glide_arm_credited = self.clock.credited_frames;
        self.field_vm.glide_apply = apply.max(0) as u32;
        self.field_vm.glide_lands_next_walk = false;
        self.camera.state.glide_frames = frames;
    }

    /// Whether a talk's or a touched object's context is the one stepping: it
    /// runs on list `2`, which the walk reaches after the whole of list `0`.
    fn stepping_talk_or_prop(&self) -> bool {
        self.dialog.inline.is_some() || self.dialog.stepping_inline || self.dialog.stepping_prop
    }

    /// Whether a camera op staged now runs behind the frame's camera mover:
    /// from a list-`2` context, the mover standing on list `0`.
    pub(crate) fn camera_op_behind_mover(&self) -> bool {
        self.stepping_talk_or_prop() && !self.field_vm.in_spawned_record_slice
    }

    pub(crate) fn glide_armed_after_walk(&self) -> bool {
        // A placement's or object's record runs on list `2`, walked after
        // the whole of list `0`, so its mover never steps on the arming frame.
        // The runner holds the talk's context out of `dialog.inline` while
        // it steps it (`dialog.stepping_inline`): the Baka Fighter seat
        // (`koin1`, `baka_fighter_entry_pretransition`) arms its `45 C0 3C`
        // glide from the talk and retail's focus first moves a game frame
        // after the op.
        if self.camera_op_behind_mover() {
            return true;
        }
        if !self.field_vm.in_spawned_record_slice {
            return false;
        }
        // A dead mover still linked behind the records does the same: the
        // walk goes on past the record to it and reaches the fresh one.
        // `edkorout` `P2[0]` snaps the camera (`45 07 .. 00 00`, killing the
        // live mover) and arms a `530`-frame glide in one slice, and
        // `edson` `P2[0]` arms a `148`-frame glide the pass after its last
        // mover's final step: both new movers read progress `3` (the step)
        // at the next pass in the retail films, where a mover armed with
        // none behind the record reads `0` (`nilboa` `P2[85]`'s third).
        // REF: FUN_801DD310, FUN_8003CF04, FUN_8002519C
        !self.node_linked_behind_records()
    }

    /// Whether a record op `44` spawns from the executing context waits for
    /// the next frame's walk: its spawner stands last on list `0`, so the
    /// walk `FUN_8002519C` has already read a zero link. A live camera mover
    /// behind it, a later record, or any node
    /// [`Self::node_linked_behind_records`] counts leaves the spawner a link
    /// to follow, and the walk goes on to the new record in the same frame.
    ///
    /// `uru` `P2[30]` and `P2[34]` spawn with their glide dead and read the
    /// new record on its opening PC for a frame; `P2[32]` spawns with `85`
    /// frames of its glide to run and `conc2` `P2[11]` behind other nodes,
    /// and theirs is past its first slice on the vsync it appears.
    ///
    /// A talk's or a touched object's context runs on list `2`, behind the
    /// whole of list `0`, so its record always waits: `town0b`'s house door
    /// `P0[34]` spawns `P2[7]` (`44 66`), and retail holds the record on its
    /// opening PC for a game frame.
    // REF: FUN_8002519C, FUN_80020DE0, FUN_8003BDE0
    pub(crate) fn record_spawn_waits_a_walk(&self) -> bool {
        if !self.field_vm.in_spawned_record_slice && self.stepping_talk_or_prop() {
            return true;
        }
        // A mover this very slice linked is past the walk's end with the
        // node asked about, as the pool actors of one slice are below.
        let live_mover = (self.camera.state.glide_frames > 0
            || self.field_vm.glide_lands_next_walk)
            && self.field_vm.mover_linked_tick != self.frame;
        self.field_vm.in_spawned_record_slice
            && !self.field_vm.record_behind_stepping
            && !live_mover
            && !self.node_linked_behind_records()
    }

    /// Whether a pool actor the executing script appends to list `0` takes
    /// its first tick in the same frame's walk. One a talk or a touched
    /// object spawns does not (its context runs on list `2`, walked after
    /// the whole of list `0`); one the system script spawns does (nodes stand
    /// behind it for the whole scene); a record's does unless the record
    /// stands last ([`Self::record_spawn_waits_a_walk`]).
    ///
    /// `kor5` `P2[3]` leaves an after-image of its jumper (`4C 14`) every
    /// few frames of the arc: in retail RAM the first one, linked in the
    /// slice that starts the arc and its glide, holds fraction `0` for a
    /// frame, and each later one reads a step (`356`) on the vsync it
    /// appears.
    // REF: FUN_8002519C, FUN_80020DE0, FUN_801D835C
    pub(crate) fn appended_actor_ticks_this_walk(&self) -> bool {
        if self.field_vm.in_spawned_record_slice {
            return !self.record_spawn_waits_a_walk();
        }
        !self.stepping_talk_or_prop()
    }

    /// Take whether the scene change just posted waits a frame before its
    /// streaming actor first ticks. The packet links the actor at the tail of
    /// list `0`, so it follows
    /// [`Self::appended_actor_ticks_this_walk`]. `vozz` `P1[7]`, the touch of
    /// the Genesis Tree, sends its `3F` from list `2`; `dream` flat `17` sends
    /// it in the slice that follows its spawn by flat `16`. Per-vsync lists of
    /// both hold the actor in state `0` for a whole frame, and the chunk read
    /// starts a frame later than behind a record with nodes after it.
    // REF: FUN_8001FD44, FUN_80020DE0, FUN_8002519C, FUN_80021934
    pub fn take_scene_packet_waits_a_walk(&mut self) -> bool {
        std::mem::take(&mut self.field_vm.scene_packet_waits_a_walk)
    }

    /// Whether a node other than a live camera mover or another record is
    /// linked on list `0` behind the record contexts.
    fn node_linked_behind_records(&self) -> bool {
        // A record on its first slice was linked at the tail on this very
        // walk, so every node linked before it stands ahead of it: `nilboa`
        // flat `81`, spawned as the fade of the record ahead
        // of it retires, snaps the camera and arms a `592`-frame glide in
        // one slice, and retail's camera first moves a pass later.
        // REF: FUN_80020DE0, FUN_80020454
        if self.field_vm.first_slice_stepping && !self.field_vm.emitter_behind_stepping {
            return false;
        }
        if self.field_vm.dead_mover_slices > 0 {
            return true;
        }
        // So does an arc pair (`FUN_801D25EC` links its helper and watcher at
        // the tail of list `0`) the walk has reached, live or dead and still
        // linked ([`crate::world::FieldVmState::dead_arc_slices`]). Breakpoint
        // films of the walk show both: `jouinb_field_door_hop`'s `P2[6]` arms
        // its `45 07 .. 64 00` glide on the pass after its player arc landed
        // (`FUN_801DD310` at `253`, the pair's last visit at `251`) and
        // `FUN_801DC0BC` runs on that pass; `deroa_field_route_walk`'s `P2[9]`
        // arms `45 13 .. DC 00` with flat `23`'s arc still flying and the
        // mover runs behind the helper and watcher on the arming pass
        // (`7028`).
        // REF: FUN_801D25EC, FUN_8002519C
        if self.field_vm.dead_arc_slices > 0 || self.script_actors.arcs.iter().any(|a| !a.fresh) {
            return true;
        }
        // So does a pool actor a record spawned that retired on one of the
        // last two walks: dead (`+0x10 & 8`), it stays linked until the walk
        // frees it ([`crate::world::FieldVmState::dead_pool_slices`]).
        // `nivora_cutscene_delilas_intro`'s flat-`85` record arcs flat `32`
        // at vsync `1886` with a colour tween it spawned still linked dead
        // (`FUN_801DDC20`, `+0x10 = 0x02000008` on the state at `1885`):
        // retail's one-step arc lands on the arming frame and the record
        // moves on at `1888`, where waiting a frame put it at `1890`.
        // REF: FUN_8002519C, FUN_801DDC20
        if self.field_vm.dead_pool_slices > 0 {
            return true;
        }
        // So does a floor-ladder oscillator (`4C 90`, `FUN_801DDE34`) a
        // record seated on an earlier frame: the pool links it at the tail
        // of list `0` and it ticks there for good. `uru` `P2[31]` swings two
        // rungs at `+0x4DB` and, two hundred frames on, arms its `45 0B ..
        // 90 01` glide in the slice that ends at `+0x6C1`: retail's walk
        // reaches both oscillators (`FUN_801DA930`) behind the walk-on
        // record's driver and then the fresh mover `FUN_801DC0BC`
        // (`retail-exec actor-ticks` on the film's state at vsync `2268`),
        // and the camera first moves on the arming vsync `2270`.
        // REF: FUN_801DDE34, FUN_8002519C
        if !self.terrain.floor_tier_bobs.is_empty()
            && self
                .terrain
                .floor_tier_bob_behind_records
                .is_some_and(|f| f != self.frame)
        {
            return true;
        }
        // So does the scene's ambient emitter, behind any record the load
        // itself spawned: `FUN_801D6704` links it after the entry script's
        // install slice. `juui1` `P2[0]` and `vozz` `P2[17]` stand ahead of
        // it (`autorun_actor_list_order.lua`), and every glide they arm
        // first moves on the arming frame.
        if self.field_vm.emitter_behind_stepping {
            return true;
        }
        // So does a screen-effect widget linked on an earlier frame. The
        // ending's `edbylon` `P2[19]` holds its mask (`43 11`,
        // `FUN_801F811C`) behind it for the whole vignette, and each glide it
        // arms with no mover up moves on the arming frame (vsyncs `68` and
        // `286` of `credits_edbylon_fullscreen_pcsx`).
        // REF: FUN_801F811C, FUN_801F8D4C
        if self.field_vm.widget_behind_stepping {
            return true;
        }
        // And a narration roller linked on an earlier frame: `opdeene`'s
        // vignette record holds one behind it through each crawl, and its
        // `45 07 .. C0 12` glide moves on the arming frame (vsync `1576` of
        // a New Game).
        // REF: FUN_80037174
        if self
            .field_vm
            .roller_linked_tick
            .is_some_and(|t| t != self.frame)
        {
            return true;
        }
        // A pool actor a record spawned (an op-`0x34` colour tween, say)
        // links at the tail of list `0` behind the records, so while one
        // lives the walk goes on past the record and reaches the new mover
        // the same frame: `taiku2_field_door_hop`'s `P2[0]` fades
        // (`34 01 ..`) and, twenty vsyncs on, glides from vsync `112`, the
        // camera moving on `112`. One the scene or the system script spawned
        // sits ahead of the records and does not count
        // (`chapter2_garmel_pre_zeto`).
        //
        // Only a node linked on an earlier frame: the walk read the record's
        // next pointer before the record ran, so a pool actor the same slice
        // spawned ahead of the glide is past the walk's end with the mover.
        // `uru` `P2[35]` raises four emitters and a colour tween (`4C 60` x4,
        // `34 00`) and glides (`45 0B .. 90 01`) in one slice, and retail's
        // camera first moves a game frame after the op
        // (`uru_p2_34` vsync `1918` / `1922`).
        self.actors
            .iter()
            .any(|a| a.active && a.spawned_after_records && a.spawn_tick != self.frame)
    }
}

impl CameraWorld for World {
    fn camera_frame_step(&self) -> u8 {
        self.clock.frame_step
    }

    fn scene_mode(&self) -> legaia_engine_mode::mode::SceneMode {
        self.mode
    }

    fn player_world_pos(&self) -> Option<(i32, i32, i32)> {
        let a = self
            .player_actor_slot
            .and_then(|s| self.actors.get(s as usize))?;
        Some((
            i32::from(a.move_state.world_x),
            i32::from(a.move_state.world_y),
            i32::from(a.move_state.world_z),
        ))
    }

    fn active_actor_pos(&self, slot: usize) -> Option<(i32, i32, i32)> {
        let a = self.actors.get(slot).filter(|a| a.active)?;
        Some((
            i32::from(a.move_state.world_x),
            i32::from(a.move_state.world_y),
            i32::from(a.move_state.world_z),
        ))
    }

    fn sample_field_floor_height_static(&self, world_x: i32, world_z: i32) -> i32 {
        World::sample_field_floor_height_static(self, world_x, world_z)
    }

    fn map_region_block(&self) -> &[u8] {
        &self.terrain.map_region_block
    }

    fn region_attributes(&self) -> legaia_engine_field::field_regions::RegionAttributes {
        self.terrain.region_attributes
    }

    fn zone_table(&self) -> &[u8] {
        &self.terrain.zone_table
    }

    fn collision_grid(&self) -> &[u8] {
        &self.terrain.collision_grid
    }

    fn story_flags(&self) -> u32 {
        self.flags.story_flags
    }

    fn camera_registers(&self) -> &legaia_engine_field::register_ramp::CameraRegisterFile {
        &self.camera.registers
    }

    fn camera_shake_amplitude(&self) -> u8 {
        self.camera.shake_amplitude
    }

    fn script_focus_override(&self) -> [i16; 2] {
        self.camera.script_focus
    }

    fn scene_save_allowed(&self) -> bool {
        self.party.scene_save_allowed
    }

    fn credited_frames(&self) -> u64 {
        self.clock.credited_frames
    }

    fn field_load_held(&self) -> bool {
        self.field_init_hold > 0
    }

    fn take_glide_arm_after_walk(&mut self) -> bool {
        std::mem::take(&mut self.camera.glide_arm_after_walk)
    }

    fn take_glide_arm_behind_mover(&mut self) -> bool {
        std::mem::take(&mut self.camera.glide_arm_behind_mover)
    }

    fn take_apply_player(&mut self) -> Option<[i32; 3]> {
        (!self.camera.apply_players.is_empty()).then(|| self.camera.apply_players.remove(0))
    }

    fn display_frames(&self) -> u64 {
        self.clock.display_frames
    }

    fn cutscene_timeline_active(&self) -> bool {
        World::cutscene_timeline_active(self)
    }

    fn cutscene_timeline_holds_camera(&self) -> bool {
        World::cutscene_timeline_holds_camera(self)
    }

    fn script_arc_follow_camera(&self) -> bool {
        World::script_arc_follow_camera(self)
    }

    fn camera_zone_requery_tile(&self) -> Option<(i32, i32)> {
        self.camera.zone_requery_tile
    }

    fn field_player_movement_locked(&self) -> bool {
        World::field_player_movement_locked(self)
    }

    fn field_player_locked_at_walk_gate(&self) -> bool {
        self.locomotion.locked_at_walk_gate
    }

    fn player_pos_at_player_tick(&self) -> Option<[i32; 3]> {
        self.locomotion.player_pos_at_tick
    }

    fn camera_let_through_at_player_tick(&self) -> bool {
        self.locomotion.let_through_at_player_tick
    }

    fn camera_shake_amplitude_at_player_tick(&self) -> u8 {
        self.locomotion.shake_amplitude_at_player_tick
    }

    fn script_focus_override_at_player_tick(&self) -> [i16; 2] {
        self.locomotion.script_focus_at_player_tick
    }

    fn take_player_shake_draws(&mut self) -> Option<[u32; 2]> {
        self.locomotion.player_shake_draws.take()
    }

    fn take_mover_shake_draws(&mut self) -> Option<[u32; 2]> {
        self.locomotion.mover_shake_draws.take()
    }

    fn set_camera_mover_live(&mut self, live: bool) {
        self.locomotion.camera_mover_live = live;
    }

    fn set_camera_mover_axes(&mut self, axes: Option<u32>) {
        self.locomotion.camera_mover_axes = axes;
    }

    fn peek_player_shake_draws(&self) -> Option<[u32; 2]> {
        self.locomotion.player_shake_draws
    }

    fn scripted_shot_holds_camera(&self) -> bool {
        World::scripted_shot_holds_camera(self)
    }

    fn ledge_hop_active(&self) -> bool {
        self.locomotion.ledge_hop.is_some()
    }

    fn player_script_arc_live(&self) -> bool {
        World::player_script_arc_live(self)
    }

    fn take_camera_zone_requests(&mut self) -> Vec<CameraZoneRequest> {
        World::take_camera_zone_requests(self)
    }
    fn take_camera_zone_request_players(&mut self) -> Vec<Option<[i32; 3]>> {
        World::take_camera_zone_request_players(self)
    }

    fn drain_field_events(&mut self) -> Vec<FieldEvent> {
        World::drain_field_events(self)
    }

    fn requeue_field_events(&mut self, events: Vec<FieldEvent>) {
        self.pending_field_events.extend(events);
    }

    fn set_camera_mode_byte(&mut self, mode: Option<u8>) {
        self.locomotion.camera_mode_byte = mode;
    }
    fn set_npc_cull_view(&mut self, view: Option<FieldCullView>) {
        self.npcs.cull_view = view;
    }
    fn set_cull_camera(
        &mut self,
        globals: Option<legaia_engine_camera::retail_cam::RetailCamGlobals>,
    ) {
        self.npcs.cull_camera = globals;
    }
    fn set_frame_view(
        &mut self,
        view: Option<FieldCullView>,
        globals: Option<legaia_engine_camera::retail_cam::RetailCamGlobals>,
    ) {
        self.npcs.frame_view = Some((view, globals));
    }

    fn drop_staged_camera_shot(&mut self) {
        self.camera.state.params.clear();
    }

    fn camera_draws_steps_late(&self) -> bool {
        self.toggles.smooth_camera && self.clock.game_tick_live
    }

    fn field_held_for_battle(&self) -> bool {
        self.field_scripts_held_for_battle()
    }

    fn set_fog_view_window(&mut self, window: [i8; 4]) {
        self.fog.view_window = Some(window);
    }

    fn rng_state(&self) -> u32 {
        self.rng_state
    }

    fn set_rng_state(&mut self, state: u32) {
        self.diag_rand_span(self.rng_state, state, "camera_world:253");
        self.rng_state = state;
    }
}

impl legaia_engine_field::frame_step::FrameStepWorld for World {
    fn set_camera_azimuth(&mut self, azimuth: u16) {
        self.locomotion.camera_azimuth = azimuth;
    }

    fn set_pad_octant_live(&mut self, live: bool) {
        self.locomotion.pad_octant_live = live;
    }

    fn set_camera_focus_stored(&mut self, focus_stored_x: i32, focus_stored_z: i32) {
        World::set_camera_focus_stored(self, focus_stored_x, focus_stored_z);
    }

    fn take_field_camera_reseat(&mut self) -> bool {
        World::take_field_camera_reseat(self)
    }

    fn camera_rig(&self) -> &legaia_engine_field::camera_rig::CameraRig {
        &self.camera
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use legaia_engine_camera::camera_distance::CameraDistance;
    use legaia_engine_mode::mode::SceneMode;
    use legaia_engine_vm::Position as ActorVmPosition;

    fn world_with_actor_at(slot: u8, x: i16, z: i16) -> World {
        let mut w = World::default();
        let actor = w.spawn_actor(slot as usize);
        actor.default_pos = ActorVmPosition::new(x, 0);
        actor.move_state.world_x = x;
        actor.move_state.world_y = 0;
        actor.move_state.world_z = z;
        w
    }

    #[test]
    fn follow_mode_tracks_actor_xz() {
        let w = world_with_actor_at(0, 100, 200);
        let mut c = Camera::default();
        c.tick(&w);
        // look_at = (100, height, 200).
        assert_eq!(c.look_at, [100.0, 80.0, 200.0]);
        // eye = (100, height, 200 - distance) when yaw == 0.
        assert_eq!(c.eye, [100.0, 80.0, 200.0 - 200.0]);
    }

    #[test]
    fn follow_mode_tracks_player_after_locomotion() {
        let mut w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        w.install_field_player(0);
        w.actors[0].move_state.world_x = 100;
        w.actors[0].move_state.world_z = 100;
        let mut c = Camera::default();
        c.follow_slot = 0;
        // Walk +Z one frame (speed 8) then advance the camera.
        w.set_pad(legaia_engine_system::input::PadButton::Up.mask());
        let _ = w.tick();
        c.tick(&w);
        assert_eq!(w.actors[0].move_state.world_z, 108);
        // Camera look-at Z tracks the moved player.
        assert_eq!(c.look_at[2], 108.0);
    }

    #[test]
    fn follow_mode_yaw_offsets_eye() {
        let w = world_with_actor_at(0, 0, 0);
        let mut c = Camera::default();
        c.yaw = std::f32::consts::FRAC_PI_2;
        c.tick(&w);
        // yaw=π/2 -> sin=1, cos=0 -> eye_x = -distance, eye_z = 0.
        assert!((c.eye[0] + 200.0).abs() < 1e-3, "eye_x={}", c.eye[0]);
        assert!(c.eye[2].abs() < 1e-3, "eye_z={}", c.eye[2]);
    }

    #[test]
    fn static_mode_does_not_move_eye() {
        let mut c = Camera::default();
        c.mode = CameraMode::Static;
        c.eye = [1.0, 2.0, 3.0];
        c.look_at = [4.0, 5.0, 6.0];
        let w = world_with_actor_at(0, 99, 99);
        c.tick(&w);
        assert_eq!(c.eye, [1.0, 2.0, 3.0]);
        assert_eq!(c.look_at, [4.0, 5.0, 6.0]);
    }

    #[test]
    fn route_camera_events_consumes_camera_variants() {
        use legaia_engine_vm::field::CameraParam;
        let mut w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        // Decoded op-0x45 slots: 0 = pitch, 1 = yaw, 6/7/8 = focus.
        // 1024 (12-bit) = quarter turn = TAU/4.
        w.pending_field_events = vec![
            FieldEvent::CameraConfigure {
                params: vec![
                    CameraParam {
                        slot: 0,
                        value: 512,
                    }, // pitch 1/8 turn
                    CameraParam {
                        slot: 1,
                        value: 1024,
                    }, // yaw 1/4 turn
                    CameraParam {
                        slot: 6,
                        value: (-100i16) as u16,
                    },
                    CameraParam { slot: 7, value: 40 },
                    CameraParam {
                        slot: 8,
                        value: (-200i16) as u16,
                    },
                ],
                apply_trigger: 0,
                mode: 0,
            },
            FieldEvent::CameraApply {
                apply_trigger: 0,
                mode: 0,
            },
            FieldEvent::Bgm {
                text_id: 1,
                sub_op: 1,
            },
        ];
        let mut c = Camera::default();
        let n = c.route_camera_events(&mut w);
        assert_eq!(n, 2);
        use std::f32::consts::TAU;
        assert!((c.pitch - TAU / 8.0).abs() < 1e-3, "slot 0 -> pitch");
        assert!((c.yaw - TAU / 4.0).abs() < 1e-3, "slot 1 -> yaw");
        // Focus (6/7/8) -> look_at with X/Z negated back to world space.
        assert_eq!(c.look_at, [100.0, 40.0, 200.0]);
        // Non-camera event preserved.
        assert_eq!(w.pending_field_events.len(), 1);
        match &w.pending_field_events[0] {
            FieldEvent::Bgm { sub_op, .. } => assert_eq!(*sub_op, 1),
            other => panic!("expected Bgm, got {other:?}"),
        }
    }

    /// The records screen's turn moves the yaw word alone, one unit an event.
    #[test]
    fn a_yaw_step_turns_the_shot_one_unit() {
        let mut world = World::new();
        let mut cam = Camera::default();
        cam.globals.0[1] = 41;
        let before = cam.globals.0;
        world
            .pending_field_events
            .extend([FieldEvent::CameraYawStep, FieldEvent::CameraYawStep]);
        cam.route_camera_events(&mut world);
        let mut want = before;
        want[1] = 43;
        assert_eq!(cam.globals.0, want);
    }

    #[test]
    fn camera_configure_focus_slots_apply_per_axis() {
        use legaia_engine_vm::field::CameraParam;
        let mut w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        // A beat that supplies focus X (slot 6) and Z (slot 8) but NOT Y
        // (slot 7) - opdeene's opening beats omit slot 7 entirely. The look-at
        // must pan X/Z while keeping the prior Y, not stay frozen.
        w.pending_field_events = vec![FieldEvent::CameraConfigure {
            params: vec![
                CameraParam {
                    slot: 6,
                    value: (-100i16) as u16,
                },
                CameraParam {
                    slot: 8,
                    value: (-200i16) as u16,
                },
            ],
            apply_trigger: 0,
            mode: 0,
        }];
        // Prior look-at (e.g. the scene-centre Y a shell falls back to).
        let mut c = Camera::default();
        c.look_at = [1.0, 55.0, 2.0];
        let n = c.route_camera_events(&mut w);
        assert_eq!(n, 1);
        assert_eq!(
            c.look_at,
            [100.0, 55.0, 200.0],
            "X/Z retarget from slots 6/8; Y kept from the prior look-at (slot 7 absent)"
        );
    }

    /// A snap beat (`apply == 0`) writes every masked slot straight into the
    /// retail globals, and an absent slot holds. The focus lands in retail's
    /// STORED convention (negated X/Z) - the trace channel compares against
    /// that word, not against a world-space point.
    #[test]
    fn snap_beat_writes_all_ten_globals_in_retail_convention() {
        use legaia_engine_vm::field::CameraParam;
        let mut w = World::default();
        let p = |slot: u8, value: i16| CameraParam {
            slot,
            value: value as u16,
        };
        w.pending_field_events = vec![FieldEvent::CameraConfigure {
            // Pitch/yaw, the full eye-space trio, focus X/Z (no slot 7), H.
            params: vec![
                p(0, 240),
                p(1, -455),
                p(3, 280),
                p(4, 5462),
                p(5, 832),
                p(6, -8568),
                p(8, -8944),
                p(9, 776),
            ],
            apply_trigger: 0,
            mode: 0,
        }];
        let mut c = Camera::default();
        c.route_camera_events(&mut w);
        assert_eq!(
            c.globals.angles(),
            [240, -455, 0],
            "pitch/yaw set, roll held"
        );
        assert_eq!(c.globals.tr_eye(), [280, 5462, 832], "eye-space trio");
        assert_eq!(
            c.globals.focus_stored(),
            [-8568, 0, -8944],
            "focus stored negated in X/Z; absent slot 7 holds its prior 0"
        );
        assert_eq!(c.globals.focus_world(), [8568, 0, 8944], "world focus");
        assert_eq!(c.globals.h(), 776);
        assert!(c.mover.is_none(), "a snap cancels any glide in flight");
    }

    /// Slot 2 is the roll angle, and retail authors it - `juui2`'s opening
    /// beat stages `-660` units (-58 deg) alongside pitch, yaw, the eye trio,
    /// focus X/Z and H. The controller surfaces it as [`Camera::roll`]
    /// alongside pitch and yaw (the render hosts decode the staged slot
    /// themselves, the same way they do for those two), and a camera that
    /// drops the term frames that shot upright.
    #[test]
    fn camera_configure_slot_two_sets_the_roll() {
        use legaia_engine_vm::field::CameraParam;
        let mut w = World::default();
        let p = |slot: u8, value: i16| CameraParam {
            slot,
            value: value as u16,
        };
        // The `juui2` P2[0] beat, verbatim (entry 597, pc 0x000A).
        w.pending_field_events = vec![FieldEvent::CameraConfigure {
            params: vec![
                p(0, -643),
                p(1, -1480),
                p(2, -660),
                p(3, -19),
                p(4, 521),
                p(5, 4537),
                p(6, -3522),
                p(8, -13904),
                p(9, 280),
            ],
            apply_trigger: 0,
            mode: 0,
        }];
        let mut c = Camera::default();
        c.route_camera_events(&mut w);
        assert_eq!(c.globals.angles(), [-643, -1480, -660], "all three angles");
        let want = -660.0 * std::f32::consts::TAU / 4096.0;
        assert!(
            (c.roll - want).abs() < 1e-4,
            "slot 2 -> Camera::roll: {} vs {want}",
            c.roll
        );
        // Free-roam clears it with the rest of the scripted pose, so a rolled
        // cutscene cannot leave the field camera tilted.
        let field = World {
            mode: legaia_engine_mode::mode::SceneMode::Field,
            ..World::default()
        };
        c.reset_for_free_roam(&field);
        assert_eq!(c.roll, 0.0);
    }

    /// A glide beat (`apply != 0`) arms the mover instead of snapping, and the
    /// globals interpolate toward the target over the beat's duration in
    /// display frames, arriving exactly.
    #[test]
    fn glide_beat_arms_the_mover_and_arrives_exactly() {
        use legaia_engine_vm::field::CameraParam;
        let mut w = World {
            // Slot 5 (eye-back depth) from the field reset 16420 -> 17420.
            pending_field_events: vec![FieldEvent::CameraConfigure {
                params: vec![CameraParam {
                    slot: 5,
                    value: 17420,
                }],
                apply_trigger: 100,
                mode: 1, // linear
            }],
            ..World::default()
        };
        let mut c = Camera::default();
        c.route_camera_events(&mut w);
        assert!(c.mover.is_some(), "apply != 0 arms a glide, does not snap");
        assert_eq!(
            c.globals.tr_eye()[2],
            16420,
            "arming alone does not move the global"
        );

        // Advance 50 of the 100 display frames - halfway on a linear curve.
        w.clock.display_frames = 50;
        w.clock.credited_frames = 50;
        c.tick(&w);
        let mid = c.globals.tr_eye()[2];
        assert!(
            (16420..17420).contains(&mid),
            "midpoint {mid} interpolates between start and target"
        );

        // Run out the duration: exact arrival, and the one-shot mover retires.
        w.clock.display_frames = 100;
        w.clock.credited_frames = 100;
        c.tick(&w);
        assert_eq!(c.globals.tr_eye()[2], 17420, "glide arrives exactly");
        assert!(c.mover.is_none(), "the mover is one-shot");
    }

    /// Op `4C D7` kills the mover mid-glide (`FUN_8003CF40` raising the
    /// dead bit on every `FUN_801DC0BC` actor): the shot holds the pose the
    /// last tick wrote, and the script-side glide clock a `4C CD` waits on
    /// reads settled at once.
    #[test]
    fn retiring_the_movers_freezes_a_glide_where_it_stands() {
        use crate::world::vm_hosts::{FieldHostImpl, field_step_routed};
        use legaia_engine_vm::field::{CameraParam, FieldCtx};
        let mut w = World {
            pending_field_events: vec![FieldEvent::CameraConfigure {
                params: vec![CameraParam {
                    slot: 5,
                    value: 17420,
                }],
                apply_trigger: 100,
                mode: 1,
            }],
            ..World::default()
        };
        w.camera.state.glide_frames = 100;
        let mut c = Camera::default();
        c.route_camera_events(&mut w);
        w.clock.display_frames = 50;
        w.clock.credited_frames = 50;
        c.tick(&w);
        let mid = c.globals.tr_eye()[2];
        assert!((16420..17420).contains(&mid));
        let mut ctx = FieldCtx::default();
        let mut host = FieldHostImpl { world: &mut w };
        field_step_routed(&mut host, &mut ctx, &[0x4C, 0xD7], 0);
        assert_eq!(w.camera.state.glide_frames, 0);
        c.route_camera_events(&mut w);
        assert!(c.mover.is_none(), "the mover is dead");
        w.clock.display_frames = 100;
        w.clock.credited_frames = 100;
        c.tick(&w);
        assert_eq!(c.globals.tr_eye()[2], mid, "the shot holds mid-glide");
    }

    /// A record context that re-arms a live mover is walked ahead of it, so
    /// the script-side count spends the arming vsync's unit; a fresh arm, or
    /// a re-arm from outside the record contexts, waits a frame
    /// (`FUN_801DD310`'s lookup at `0x801DD348`).
    #[test]
    fn a_record_re_arming_a_live_glide_credits_the_arming_frame() {
        let mut w = World::default();
        w.field_vm.in_spawned_record_slice = true;
        assert_eq!(w.armed_glide_frames(60), 60, "a fresh mover waits a frame");
        w.camera.state.glide_frames = 331;
        assert_eq!(
            w.armed_glide_frames(60),
            59,
            "a live mover steps on the arm"
        );
        assert_eq!(w.armed_glide_frames(0), 0, "a snap leaves no glide");
        w.camera.state.glide_frames = 0;
        w.field_vm.widget_behind_stepping = true;
        assert_eq!(
            w.armed_glide_frames(60),
            59,
            "a fresh mover steps on the arm behind a widget's link"
        );
        w.field_vm.widget_behind_stepping = false;
        w.field_vm.in_spawned_record_slice = false;
        assert_eq!(
            w.armed_glide_frames(60),
            60,
            "a list-2 record walks after the mover"
        );
    }

    /// A record's spawn is reached in the spawning walk only with a node
    /// behind the record to follow: a mover an earlier frame linked, or a
    /// later record. A mover the same slice linked is past the walk's end.
    #[test]
    fn a_spawn_from_the_last_record_waits_for_the_next_walk() {
        let mut w = World::default();
        assert!(
            !w.record_spawn_waits_a_walk(),
            "the system script never stands last"
        );
        w.field_vm.in_spawned_record_slice = true;
        assert!(w.record_spawn_waits_a_walk(), "nothing behind the record");
        assert!(!w.appended_actor_ticks_this_walk());
        w.frame = 10;
        w.camera.state.glide_frames = 85;
        w.field_vm.mover_linked_tick = 10;
        assert!(w.record_spawn_waits_a_walk(), "linked by this very slice");
        w.frame = 12;
        assert!(!w.record_spawn_waits_a_walk(), "a live mover stands behind");
        assert!(w.appended_actor_ticks_this_walk());
        w.camera.state.glide_frames = 0;
        assert!(w.record_spawn_waits_a_walk(), "the mover is gone");
        w.field_vm.record_behind_stepping = true;
        assert!(!w.record_spawn_waits_a_walk(), "another record behind");
    }

    /// A touched object's script and a talk's run on list `2`, behind the
    /// whole of list `0`, so what they append first runs a frame later
    /// whatever stands on list `0`.
    // REF: FUN_8002519C, FUN_8003BDE0
    #[test]
    fn a_touched_objects_or_a_talks_record_waits_for_the_next_walk() {
        let mut w = World {
            frame: 10,
            ..World::default()
        };
        w.camera.state.glide_frames = 40;
        assert!(!w.record_spawn_waits_a_walk(), "the system script's own");
        assert!(w.appended_actor_ticks_this_walk());
        w.dialog.stepping_prop = true;
        assert!(w.record_spawn_waits_a_walk(), "a door's");
        assert!(!w.appended_actor_ticks_this_walk());
        w.dialog.stepping_prop = false;
        w.dialog.stepping_inline = true;
        assert!(w.record_spawn_waits_a_walk(), "a talk's");
        // A record's slice inside the same tick keeps the record's own rule.
        w.field_vm.in_spawned_record_slice = true;
        assert!(!w.record_spawn_waits_a_walk(), "a live mover stands behind");
    }

    /// A snap kills the live mover but leaves its node linked behind the
    /// records, so a glide the same slice arms steps on the arming frame
    /// (`edkorout` `P2[0]`'s `530`-frame glide); two record slices on, the
    /// node is gone and a fresh arm waits a frame again.
    #[test]
    fn a_dead_mover_still_linked_lets_a_fresh_glide_step_at_once() {
        let mut w = World::default();
        w.field_vm.in_spawned_record_slice = true;
        w.camera.state.glide_frames = 63;
        w.arm_camera_glide(0);
        assert_eq!(w.camera.state.glide_frames, 0);
        assert_eq!(w.field_vm.dead_mover_slices, 2);
        assert!(!w.glide_armed_after_walk());
        w.arm_camera_glide(530);
        assert_eq!(
            w.camera.state.glide_frames, 529,
            "it steps on the arming frame"
        );
        w.camera.state.glide_frames = 0;
        w.field_vm.dead_mover_slices = 0;
        assert_eq!(w.armed_glide_frames(530), 530, "with none behind it waits");
    }

    /// A fresh glide's count trails its mover: it agrees with the mover on
    /// each frame's opening vsync, so a count that runs out on the frame's
    /// second vsync leaves the last step to the next walk, whose records
    /// still find the mover live (`nilboa` `P2[85]`'s `55`-frame glide, armed
    /// at vsync `773`: the count runs out on `828`, the camera's last step and
    /// the record's release are the passes at `829` and `831`). A re-armed
    /// glide, which stepped on its arming walk, holds nothing past the same
    /// landing.
    #[test]
    fn a_fresh_glide_run_out_mid_frame_holds_the_next_walk() {
        fn vsync(w: &mut World, opens_frame: bool) {
            w.clock.display_frame_step = 1;
            w.clock.frame_credited = true;
            w.clock.game_tick_live = true;
            w.clock.game_tick_fired = opens_frame;
            w.step_spawned_record_contexts();
        }
        for (rearm, holds) in [(false, true), (true, false)] {
            let mut w = World::default();
            w.field_vm.in_spawned_record_slice = true;
            if rearm {
                w.camera.state.glide_frames = 9;
            }
            w.arm_camera_glide(if rearm { 4 } else { 3 });
            w.field_vm.in_spawned_record_slice = false;
            assert_eq!(w.camera.state.glide_frames, 3);
            vsync(&mut w, false);
            vsync(&mut w, true);
            vsync(&mut w, false);
            assert_eq!(w.camera.state.glide_frames, 0, "run out mid-frame");
            vsync(&mut w, true);
            assert_eq!(
                w.field_vm.dead_mover_slices > 0,
                holds,
                "the mover's dead link follows its last walk"
            );
        }
    }

    /// A record on its first slice was linked at the tail on this walk: a
    /// node linked before it stands ahead of it, and a glide it arms waits.
    #[test]
    fn a_first_slices_glide_waits_whatever_was_linked_before() {
        for (first, waits) in [(true, true), (false, false)] {
            let mut w = World::default();
            w.field_vm.in_spawned_record_slice = true;
            w.field_vm.dead_pool_slices = 1;
            w.field_vm.first_slice_stepping = first;
            assert_eq!(w.record_spawn_waits_a_walk(), waits);
        }
    }

    /// A scene change's streaming actor is linked at the tail of list `0`:
    /// sent from a talk or by the last record it waits for the next walk,
    /// sent with a node behind the record it ticks on this one.
    #[test]
    fn a_scene_change_from_the_walks_end_waits_for_the_next_walk() {
        use legaia_engine_vm::field::FieldSceneHost;
        let sent = |setup: fn(&mut World)| {
            let mut w = World::default();
            setup(&mut w);
            crate::world::FieldHostImpl { world: &mut w }.scene_transition_named("map01", 1, 1, 0);
            let first = w.take_scene_packet_waits_a_walk();
            (first, w.take_scene_packet_waits_a_walk())
        };
        assert_eq!(sent(|w| w.dialog.stepping_prop = true), (true, false));
        assert_eq!(
            sent(|w| {
                w.field_vm.in_spawned_record_slice = true;
                w.field_vm.first_slice_stepping = true;
            }),
            (true, false)
        );
        assert_eq!(
            sent(|w| {
                w.field_vm.in_spawned_record_slice = true;
                w.field_vm.dead_pool_slices = 1;
            }),
            (false, false)
        );
    }

    /// A fresh glide armed on a step-`4` frame and run on at `3`: its count
    /// runs out on an opening vsync with the mover a step short, which the
    /// next walk takes (`map03` `P2[13]`'s `418`-frame glide).
    #[test]
    fn a_count_ahead_of_its_mover_waits_for_the_owed_step() {
        fn vsync(w: &mut World, step: u8, v: u8) {
            w.clock.display_frame_step = 1;
            w.clock.game_tick_live = true;
            w.clock.frame_step = step;
            w.clock.game_tick_fired = v == 0;
            w.clock.count_credited_frame();
            w.step_spawned_record_contexts();
        }
        let mut w = World::default();
        vsync(&mut w, 4, 0);
        w.field_vm.in_spawned_record_slice = true;
        w.arm_camera_glide(7);
        w.field_vm.in_spawned_record_slice = false;
        assert_eq!(w.camera.state.glide_frames, 7, "fresh");
        for v in 1..4 {
            vsync(&mut w, 4, v);
        }
        for v in 0..3 {
            vsync(&mut w, 3, v);
        }
        vsync(&mut w, 3, 0);
        assert_eq!(w.camera.state.glide_frames, 0, "the count is out");
        assert!(
            w.field_vm.glide_lands_next_walk,
            "6 of the mover's 7 are banked"
        );
        assert_eq!(w.field_vm.dead_mover_slices, 0);
        for v in 1..3 {
            vsync(&mut w, 3, v);
            assert!(w.field_vm.glide_lands_next_walk);
        }
        vsync(&mut w, 3, 0);
        assert!(!w.field_vm.glide_lands_next_walk, "taken");
        assert!(w.field_vm.dead_mover_slices > 0);
    }

    /// A record context walked ahead of the mover finds it live on the frame
    /// its last step lands, so its `4C CD` moves on a frame later; a list-2
    /// record, walked after the mover, moves on at once.
    #[test]
    fn a_record_ahead_of_the_mover_waits_out_its_last_step() {
        use crate::world::vm_hosts::{FieldHostImpl, field_step_routed};
        use legaia_engine_vm::field::FieldCtx;
        let mut w = World::default();
        w.camera.state.glide_frames = 0;
        w.field_vm.glide_landed_on_frame = true;
        w.field_vm.in_spawned_record_slice = true;
        let mut ctx = FieldCtx::default();
        let mut host = FieldHostImpl { world: &mut w };
        assert!(
            matches!(
                field_step_routed(&mut host, &mut ctx, &[0x4C, 0xCD], 0),
                legaia_engine_vm::field::StepResult::Halt { .. }
            ),
            "the record holds on the landing frame"
        );
        host.world.field_vm.in_spawned_record_slice = false;
        assert!(
            matches!(
                field_step_routed(&mut host, &mut ctx, &[0x4C, 0xCD], 0),
                legaia_engine_vm::field::StepResult::Advance { next_pc: 2 }
            ),
            "a list-2 record moves on"
        );
    }

    /// Op-`0x45` LOAD carries one 18-byte camera-region record, and the
    /// router hands it to the camera-config loader (`FUN_801DBC20`): the
    /// parameter block takes the record's split, the follow camera keeps
    /// the frame (retail's arm loads and returns - no mode change).
    #[test]
    fn route_camera_load_splits_the_record_into_the_parameter_block() {
        let mut w = World::default();
        let mut payload = vec![0u8; legaia_engine_field::field_regions::ZONE_RECORD_STRIDE];
        payload[5] = 0x1A; // mode 1, strength 0xA
        payload[6] = 0x21;
        payload[10..12].copy_from_slice(&(-160i16).to_le_bytes());
        payload[12..14].copy_from_slice(&0x1B8i16.to_le_bytes());
        payload[16..18].copy_from_slice(&0x200i16.to_le_bytes());
        w.pending_field_events = vec![FieldEvent::CameraLoad {
            payload: payload.clone(),
        }];
        let mut c = Camera::default();
        let n = c.route_camera_events(&mut w);
        assert_eq!(n, 1);
        assert_eq!(c.zone.config.mode, 0x1A);
        assert_eq!(c.zone.config.b608, 0x21);
        assert_eq!(c.zone.config.yaw, -160);
        assert_eq!(c.zone.config.pitch, 0x1B8);
        assert_eq!(c.zone.config.h, 0x200);
        assert_eq!(
            c.zone.loaded_record.as_ref().map(|r| r.to_vec()),
            Some(payload)
        );
        assert_eq!(c.mode, CameraMode::Follow, "LOAD does not seize the camera");
        // A short payload is ignored rather than mis-split.
        w.pending_field_events = vec![FieldEvent::CameraLoad {
            payload: vec![0u8; 12],
        }];
        c.route_camera_events(&mut w);
        assert_eq!(c.zone.config.mode, 0x1A);
    }

    /// A record that loads another shot on the pass the player walks: the
    /// ease of that pass is the player tick's, so it still runs on the block
    /// he came with and turns to the new one a pass later. The GTE draws an
    /// eased pass with the `H` of the pass before it.
    #[test]
    fn a_block_a_record_loads_reaches_the_ease_a_pass_later() {
        use legaia_engine_field::field_regions::ZONE_RECORD_STRIDE;
        let shot = |pitch: i16, h: i16| {
            let mut rec = [0u8; ZONE_RECORD_STRIDE];
            rec[0] = 1;
            rec[1..5].copy_from_slice(&[0, 0, 0x7F, 0x7F]);
            rec[5..10].copy_from_slice(&[0x10, 0x10, 0x30, 0x00, 0x20]);
            rec[12..14].copy_from_slice(&pitch.to_le_bytes());
            rec[14..16].copy_from_slice(&0x3000i16.to_le_bytes());
            rec[16..18].copy_from_slice(&h.to_le_bytes());
            rec
        };
        let mut w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        w.spawn_actor(0);
        w.player_actor_slot = Some(0);
        w.actors[0].move_state.world_x = 0x1040;
        w.actors[0].move_state.world_z = 0x2040;
        let mut zone_table = vec![1u8];
        zone_table.extend_from_slice(&shot(450, 512));
        w.load_field_region_tables(&[], &zone_table);
        let mut c = Camera::default();
        c.reset_globals_for_scene_entry();
        w.tick();
        c.tick(&w);
        assert_eq!((c.globals.h(), c.gte_h()), (512, 512), "a snap loads H");

        // A pass of the main loop: the ease runs on credited frames alone.
        fn pass(w: &mut World, c: &mut Camera, step: i16, load: Option<Vec<u8>>) {
            w.actors[0].move_state.world_x += step;
            let credited = w.credited_frames();
            while w.credited_frames() == credited {
                w.tick();
            }
            if let Some(payload) = load {
                w.pending_field_events = vec![FieldEvent::CameraLoad { payload }];
            }
            c.route_camera_events(w);
            c.tick(w);
        }
        pass(&mut w, &mut c, 8, Some(shot(800, 1024).to_vec()));
        assert_eq!(c.zone.config.h, 1024, "the block is the record's");
        assert_eq!((c.globals.angles()[0], c.globals.h()), (450, 512));

        pass(&mut w, &mut c, 8, None);
        assert_eq!(c.zone.config.h, 1024, "the block stands");
        assert!(c.globals.angles()[0] > 450);
        let eased = c.globals.h();
        assert!(eased > 512);
        assert_eq!(c.gte_h(), 512, "drawn with the pass before's H");

        // The player stands: nothing eases, and the frame loads the word.
        pass(&mut w, &mut c, 0, None);
        assert_eq!((c.globals.h(), c.gte_h()), (eased, eased));
    }

    /// A terrain-bearing field world drives the zone camera: the globals
    /// leave the field reset for the composed shot, snap in on arrival, and
    /// the compass reports the live yaw's negation on a host that renders
    /// the follow view.
    #[test]
    fn zone_camera_composes_from_terrain_and_snaps_on_arrival() {
        use legaia_engine_field::field_regions::ZONE_RECORD_STRIDE;
        let mut w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        w.spawn_actor(0);
        w.player_actor_slot = Some(0);
        w.actors[0].move_state.world_x = 0x1040;
        w.actors[0].move_state.world_z = 0x2040;
        // One kind-1 record covering the whole map: mode 1 strength 0,
        // yaw -160, pitch 450, depth 0x3000, H 512.
        let mut rec = [0u8; ZONE_RECORD_STRIDE];
        rec[0] = 1;
        rec[1..5].copy_from_slice(&[0, 0, 0x7F, 0x7F]);
        rec[5] = 0x10;
        rec[6] = 0x10;
        rec[7] = 0x30;
        rec[8] = 0x00;
        rec[9] = 0x20;
        rec[10..12].copy_from_slice(&(-160i16).to_le_bytes());
        rec[12..14].copy_from_slice(&450i16.to_le_bytes());
        rec[14..16].copy_from_slice(&0x3000i16.to_le_bytes());
        rec[16..18].copy_from_slice(&512i16.to_le_bytes());
        let mut zone_table = vec![1u8];
        zone_table.extend_from_slice(&rec);
        w.load_field_region_tables(&[], &zone_table);

        let mut c = Camera::default();
        c.render_yaw_bias = legaia_engine_field::camera_frame::retail_field_render_yaw_bias();
        c.reset_globals_for_scene_entry();
        w.tick();
        c.tick(&w);
        assert!(c.zone.active);
        assert_eq!(c.zone.loaded_record, Some(rec));
        assert_eq!(c.globals.angles()[0], 450, "snapped pitch");
        assert_eq!(c.globals.angles()[1] as i16, -160, "snapped yaw");
        assert_eq!(c.globals.h(), 512);
        assert_eq!(c.globals.tr_eye()[2], 0x3000);
        assert_eq!(c.zone_follow_yaw_units(), Some(-160));
        // Compass = -yaw = +160 units.
        assert_eq!(c.compass_azimuth_units(), 160);

        // Walk one step: the ease keeps the settled pose exactly.
        w.actors[0].move_state.world_x += 2;
        w.tick();
        c.tick(&w);
        assert_eq!(c.globals.angles()[0], 450);
        assert_eq!(c.globals.angles()[1] as i16, -160);

        // A scene with NO covering record composes the miss defaults.
        let mut w2 = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        w2.spawn_actor(0);
        w2.player_actor_slot = Some(0);
        w2.load_field_region_tables(&[], &[0u8]);
        let mut c2 = Camera::default();
        c2.reset_globals_for_scene_entry();
        w2.tick();
        c2.tick(&w2);
        assert_eq!(c2.zone.loaded_record, None);
        assert_eq!(
            c2.zone.config,
            legaia_engine_field::camera_zone::CameraZoneConfig::ZONE_MISS
        );
        assert_eq!(c2.globals.angles()[0], 0x1B8);
        assert_eq!(c2.globals.angles()[1], 0);
        assert_eq!(c2.globals.h(), 0x300);
    }

    /// A mode-5 fixed shot keeps its own focus across the free-roam
    /// writeback: retail's `FUN_801DB510` pins the focus onto the player only
    /// outside mode 5 (`0x801DB724..0x801DB734` -> `0x801DB820`), eases a
    /// mode-5 focus from where the previous frame left it, and leaves it
    /// alone on a frame the player did not move.
    #[test]
    fn zone_camera_mode5_focus_eases_from_its_own_value_not_the_player() {
        use legaia_engine_field::field_regions::ZONE_RECORD_STRIDE;
        let mut w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        w.spawn_actor(0);
        w.player_actor_slot = Some(0);
        w.actors[0].move_state.world_x = 0x1040;
        w.actors[0].move_state.world_z = 0x2040;
        let mut rec = [0u8; ZONE_RECORD_STRIDE];
        rec[0] = 1;
        rec[1..5].copy_from_slice(&[0, 0, 0x7F, 0x7F]);
        rec[5] = 0x10;
        rec[16..18].copy_from_slice(&512i16.to_le_bytes());
        let mut zone_table = vec![1u8];
        zone_table.extend_from_slice(&rec);
        w.load_field_region_tables(&[], &zone_table);
        let mut c = Camera::default();
        c.reset_globals_for_scene_entry();
        w.tick();
        c.tick(&w);
        assert!(c.zone.active);

        // Turn the resident block into a fixed shot on tile (4, 6), ease
        // code 1 (`>> 5`), and snap it in: the focus sits on the anchor.
        c.zone.config.mode = 0x50;
        c.zone.config.b60b = 0x10;
        c.zone.config.anchor_x = 4;
        c.zone.config.anchor_z = 6;
        c.zone.snap_pending = true;
        w.tick();
        c.tick(&w);
        let anchor = [-(4 << 7) - 0x40, -(6 << 7) - 0x40];
        assert_eq!([c.globals.0[6], c.globals.0[8]], anchor, "snapped");

        // Standing still: the focus holds on the anchor, not the player.
        w.tick();
        c.tick(&w);
        assert_eq!([c.globals.0[6], c.globals.0[8]], anchor, "held");

        // Walking: the focus eases from the anchor toward the anchor - it
        // stays put - rather than restarting from the player's position.
        w.actors[0].move_state.world_x += 2;
        w.tick();
        c.tick(&w);
        assert_eq!([c.globals.0[6], c.globals.0[8]], anchor, "eased in place");
    }

    /// A whole-map zone record world, snapped in: the fixture for the ease's
    /// three gates.
    fn gated_zone_world() -> (World, Camera) {
        use legaia_engine_field::field_regions::ZONE_RECORD_STRIDE;
        let mut w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        // One vsync a pass, so a single tick is a whole ease step.
        w.clock.frame_step_floor = 1;
        w.clock.frame_step = 1;
        w.spawn_actor(0);
        w.player_actor_slot = Some(0);
        w.actors[0].move_state.world_x = 0x1040;
        w.actors[0].move_state.world_z = 0x2040;
        let mut rec = [0u8; ZONE_RECORD_STRIDE];
        rec[0] = 1;
        rec[1..5].copy_from_slice(&[0, 0, 0x7F, 0x7F]);
        rec[5] = 0x10;
        rec[6] = 0x10;
        rec[7] = 0x30;
        rec[9] = 0x20;
        rec[10..12].copy_from_slice(&(-160i16).to_le_bytes());
        rec[12..14].copy_from_slice(&450i16.to_le_bytes());
        rec[14..16].copy_from_slice(&0x3000i16.to_le_bytes());
        rec[16..18].copy_from_slice(&512i16.to_le_bytes());
        let mut zone_table = vec![1u8];
        zone_table.extend_from_slice(&rec);
        w.load_field_region_tables(&[], &zone_table);
        let mut c = Camera::default();
        c.reset_globals_for_scene_entry();
        w.tick();
        c.tick(&w);
        assert_eq!(c.globals.angles()[0], 450, "snapped");
        (w, c)
    }

    /// The scene-entry arrival is the arrival actor's (`FUN_801DBE9C`'s
    /// retail leg, `0x801DBFF8..0x801DC0A4`): an engaged player
    /// (`+0x10 & 0x80000`) is not snapped, the actor counts its `0xF`
    /// countdown a pass at a time, a lock that lifts inside the window snaps
    /// on that pass, and one that outlasts it leaves the scene-reset globals
    /// for the follow ease.
    #[test]
    fn scene_arrival_waits_on_an_engaged_player_and_retires_at_minus_one() {
        let (mut w, mut c) = gated_zone_world();
        let reset_pitch = {
            let mut r = Camera::default();
            r.reset_globals_for_scene_entry();
            r.globals.angles()[0]
        };
        assert_ne!(
            reset_pitch, 450,
            "the fixture's shot differs from the reset"
        );

        // Engaged for the whole window: sixteen passes, no snap, and the
        // actor is gone after them.
        c.reset_globals_for_scene_entry();
        w.actors[0].move_state.flags |= 0x0008_0000;
        for pass in 0..16 {
            w.tick();
            c.tick(&w);
            assert_eq!(c.globals.angles()[0], reset_pitch, "pass {pass}");
            assert_eq!(c.zone.arrival_pending(), pass < 15, "pass {pass}");
        }
        // Unlocked and standing still: the retired actor snaps nothing.
        w.actors[0].move_state.flags &= !0x0008_0000;
        w.tick();
        c.tick(&w);
        assert_eq!(c.globals.angles()[0], reset_pitch, "no late snap");

        // Engaged for a few passes, then free inside the window: the actor
        // snaps on the pass the lock lifts.
        c.reset_globals_for_scene_entry();
        w.actors[0].move_state.flags |= 0x0008_0000;
        for _ in 0..5 {
            w.tick();
            c.tick(&w);
            assert_eq!(c.globals.angles()[0], reset_pitch);
        }
        w.actors[0].move_state.flags &= !0x0008_0000;
        w.tick();
        c.tick(&w);
        assert_eq!(c.globals.angles()[0], 450, "snapped when the lock lifted");
        assert!(!c.zone.arrival_pending());
    }

    /// Op `4C CF` (arm `0x801E2A34`) stages the script focus override the
    /// edge clamp `FUN_801DAA50` reads: a tile byte pins that focus axis on
    /// the tile centre (stored negated, as the clamp's `0x801DAB68` /
    /// `0x801DAB84` writes it), a zero byte leaves the axis to the clamp, and
    /// `4C CF 00 00` hands the whole focus back. `uru`'s bridge regions run
    /// it from their per-frame bounding-box record.
    #[test]
    fn script_focus_override_pins_the_clamped_focus() {
        use crate::world::vm_hosts::{FieldHostImpl, field_step_routed};
        use legaia_engine_vm::field::FieldCtx;
        let (mut w, mut c) = gated_zone_world();
        let free = [c.globals.0[6], c.globals.0[8]];
        let mut ctx = FieldCtx::default();
        let mut host = FieldHostImpl { world: &mut w };
        field_step_routed(&mut host, &mut ctx, &[0x4C, 0xCF, 0x0B, 0x00], 0);
        assert_eq!(w.camera.script_focus, [0x05C0, 0]);
        w.actors[0].move_state.world_x += 2;
        w.tick();
        c.tick(&w);
        assert_eq!(c.globals.0[6], -0x05C0, "X pinned on tile 0x0B's centre");
        let mut host = FieldHostImpl { world: &mut w };
        field_step_routed(&mut host, &mut ctx, &[0x4C, 0xCF, 0x00, 0x00], 0);
        assert_eq!(w.camera.script_focus, [0, 0]);
        w.actors[0].move_state.world_x -= 2;
        w.tick();
        c.tick(&w);
        assert_ne!(c.globals.0[6], -0x05C0, "override released");
        assert_eq!([c.globals.0[6], c.globals.0[8]], free);
    }

    /// `FUN_801DB510`'s stationary test: a standing player leaves the camera
    /// where it is, unless scratchpad `0x1F800394 & 0x40000` (`2E 12`)
    /// forces the compose-and-ease (`0x801DB578..0x801DB5A4`).
    #[test]
    fn a_standing_player_eases_only_under_the_force_bit() {
        let (mut w, mut c) = gated_zone_world();
        c.zone.config.pitch = 600;
        w.tick();
        c.tick(&w);
        assert_eq!(c.globals.angles()[0], 450, "unmoved: no ease");
        w.flags.story_flags |= CAMERA_FORCE_EASE_FLAG;
        w.tick();
        c.tick(&w);
        let p = c.globals.angles()[0];
        assert!(p > 450 && p <= 600, "forced: eases toward 600, got {p}");
    }

    /// `FUN_801DB510` steps once a game pass, with no frame-step term in its
    /// shift: at step `2` the camera closes on the pose every second vsync.
    #[test]
    fn the_ease_steps_on_the_pass_grid() {
        let (mut w, mut c) = gated_zone_world();
        c.zone.config.pitch = 600;
        w.set_frame_step_floor(2);
        let mut seen = vec![];
        for _ in 0..4 {
            w.actors[0].move_state.world_x += 4;
            w.tick();
            c.tick(&w);
            seen.push(c.globals.angles()[0]);
        }
        assert_eq!(seen[0], 450, "a vsync inside the pass: no step");
        assert!(seen[1] > 450, "the pass: one step, got {seen:?}");
        assert_eq!(seen[2], seen[1], "the next pass's first vsync: no step");
        assert!(seen[3] > seen[2], "the next pass: one step, got {seen:?}");
    }

    /// A locked player the `0x10000` bit lets through (`0x801D1704..`): the
    /// stationary test reads the pair the iterator copied, so a script's walk
    /// never eases, and the focus takes the spot the pass began on.
    #[test]
    fn a_carried_player_pins_the_focus_and_does_not_ease() {
        let (mut w, mut c) = gated_zone_world();
        c.zone.config.pitch = 600;
        w.actors[0].move_state.flags |= 0x0008_0000;
        w.flags.story_flags |= CAMERA_LOCKED_EASE_FLAG;
        let x0 = w.actors[0].move_state.world_x;
        w.tick();
        c.tick(&w);
        w.actors[0].move_state.world_x += 8;
        w.tick();
        c.tick(&w);
        assert_eq!(c.globals.angles()[0], 450, "carried: no ease");
        assert_eq!(c.globals.0[6], -i32::from(x0), "a pass behind the script");
    }

    /// `FUN_801D1344`'s gate in front of the ease (branch at `0x801D17DC`):
    /// a movement-locked player (`+0x10 & 0x80000`) gets no compose, ease,
    /// focus pin or clamp - the camera holds where the lock found it -
    /// unless `0x1F800394 & 0x10000` lets the ease through.
    #[test]
    fn a_movement_locked_player_holds_the_camera() {
        let (mut w, mut c) = gated_zone_world();
        c.zone.config.pitch = 600;
        let focus = [c.globals.0[6], c.globals.0[8]];
        w.actors[0].move_state.flags |= 0x0008_0000;
        w.actors[0].move_state.world_x += 64;
        w.tick();
        c.tick(&w);
        assert_eq!(c.globals.angles()[0], 450, "locked: no ease");
        assert_eq!([c.globals.0[6], c.globals.0[8]], focus, "locked: no pin");
        // Let through, the ease reads a carried player as still; its footing
        // conform runs inside the player's tick and does count.
        w.flags.story_flags |= CAMERA_LOCKED_EASE_FLAG;
        w.actors[0].move_state.world_y -= 16;
        w.tick();
        c.tick(&w);
        let p = c.globals.angles()[0];
        assert!(
            p > 450 && p <= 600,
            "let through: eases toward 600, got {p}"
        );
        assert_ne!([c.globals.0[6], c.globals.0[8]], focus, "let through: pins");
    }

    /// A record that ends in the pass of its last step leaves the focus on
    /// the player: the player tick pinned it ahead of the slice, and the
    /// lock's fall later in the pass does not take the pin back.
    #[test]
    fn a_walk_that_ends_leaves_the_focus_on_the_player() {
        let (mut w, mut c) = gated_zone_world();
        w.actors[0].move_state.flags |= 0x0008_0000;
        w.flags.story_flags |= CAMERA_LOCKED_EASE_FLAG;
        let carry = |w: &mut World, c: &mut Camera, dx: i16, release: bool| {
            w.tick();
            w.actors[0].move_state.world_x += dx;
            if release {
                w.actors[0].move_state.flags &= !0x0008_0000;
            }
            c.tick(w);
        };
        carry(&mut w, &mut c, 8, false);
        carry(&mut w, &mut c, 8, false);
        let x = i32::from(w.actors[0].move_state.world_x);
        assert_eq!(c.globals.0[6], 8 - x, "carried: a step behind");
        carry(&mut w, &mut c, 0, true);
        assert_eq!(c.globals.0[6], -x, "released: on the player");
    }

    /// The focus is written on the ease's legs only: a standing player
    /// keeps a focus that is not on it (`0x801DB5A4` branches past the pin
    /// leg `0x801DB820`), which is what a seat landing a retail state's
    /// stale focus relies on.
    #[test]
    fn a_standing_player_keeps_a_focus_off_the_player() {
        let (mut w, mut c) = gated_zone_world();
        c.zone.seat_focus_after_snap([-0x1000, -0x2400]);
        c.zone.snap_pending = true;
        w.tick();
        c.tick(&w);
        assert_eq!([c.globals.0[6], c.globals.0[8]], [-0x1000, -0x2400]);
        w.tick();
        c.tick(&w);
        assert_eq!([c.globals.0[6], c.globals.0[8]], [-0x1000, -0x2400]);
        w.actors[0].move_state.world_x += 2;
        w.tick();
        c.tick(&w);
        assert_ne!([c.globals.0[6], c.globals.0[8]], [-0x1000, -0x2400]);
    }

    /// The eye is eased on the same legs: a seat that lands a retail state's
    /// half-eased eye keeps it while the player stands, and the ease carries
    /// on from it - not from the composed pose - once the player moves.
    #[test]
    fn a_standing_player_keeps_a_seated_eye() {
        let (mut w, mut c) = gated_zone_world();
        c.zone.snap_pending = true;
        w.tick();
        c.tick(&w);
        let composed = [c.globals.0[3], c.globals.0[4], c.globals.0[5]];
        let seated = [composed[0], composed[1] - 300, composed[2] - 40];
        c.zone.seat_eye_after_snap(seated);
        c.zone.snap_pending = true;
        w.tick();
        c.tick(&w);
        assert_eq!([c.globals.0[3], c.globals.0[4], c.globals.0[5]], seated);
        w.tick();
        c.tick(&w);
        assert_eq!(
            [c.globals.0[3], c.globals.0[4], c.globals.0[5]],
            seated,
            "standing: no ease"
        );
        w.actors[0].move_state.world_x += 2;
        w.tick();
        c.tick(&w);
        let y = c.globals.0[4];
        assert!(
            y > seated[1] && y < composed[1],
            "moved: eases from the seated eye, got {y}"
        );
    }

    /// Pitch / yaw / `H` share the eye's moved-frame legs: seated angles
    /// hold while the player stands and ease from there once it moves.
    #[test]
    fn a_standing_player_keeps_seated_angles() {
        let (mut w, mut c) = gated_zone_world();
        c.zone.snap_pending = true;
        w.tick();
        c.tick(&w);
        let composed = [c.globals.0[0], c.globals.0[1], c.globals.0[9]];
        let seated = [composed[0], composed[1] - 13, composed[2]];
        c.zone.seat_angles_after_snap(seated);
        c.zone.snap_pending = true;
        w.tick();
        c.tick(&w);
        assert_eq!([c.globals.0[0], c.globals.0[1], c.globals.0[9]], seated);
        w.tick();
        c.tick(&w);
        assert_eq!(c.globals.0[1], seated[1], "standing: no ease");
        w.actors[0].move_state.world_x += 2;
        w.tick();
        c.tick(&w);
        assert_ne!(c.globals.0[1], seated[1], "moved: the yaw eases on");
    }

    /// A seated eye and focus survive a later snap that composes the same
    /// pose on the same spot - a region selector arm's `4C 39` in the entry
    /// script's first pass, which runs on the ticks after the seat - and stop
    /// being re-landed once the player steps off the seat.
    #[test]
    fn a_snap_on_the_unmoved_seat_relands_the_seated_eye() {
        let (mut w, mut c) = gated_zone_world();
        c.zone.snap_pending = true;
        w.tick();
        c.tick(&w);
        let composed = [c.globals.0[3], c.globals.0[4], c.globals.0[5]];
        let seated = [composed[0], composed[1] - 300, composed[2] - 40];
        c.zone.seat_eye_after_snap(seated);
        c.zone.seat_focus_after_snap([-0x1000, -0x2400]);
        c.zone.snap_pending = true;
        w.tick();
        c.tick(&w);
        c.zone.request_snap();
        w.tick();
        c.tick(&w);
        assert_eq!([c.globals.0[3], c.globals.0[4], c.globals.0[5]], seated);
        assert_eq!([c.globals.0[6], c.globals.0[8]], [-0x1000, -0x2400]);
        w.actors[0].move_state.world_x += 2;
        w.tick();
        c.tick(&w);
        c.zone.request_snap();
        w.tick();
        c.tick(&w);
        assert_ne!(c.globals.0[4], seated[1], "off the seat: the snap composes");
    }

    /// The hold gates (`0x801DB550` / `0x801DB564`): with the follow switch
    /// off or scratchpad `0x1F800394 & 0x400` up, a moving player gets the
    /// pin leg - the focus on the player, no compose, no ease.
    #[test]
    fn the_hold_gates_pin_the_focus_and_skip_the_ease() {
        for switch_off in [false, true] {
            let (mut w, mut c) = gated_zone_world();
            c.zone.config.pitch = 600;
            if switch_off {
                c.zone.follow_enabled = false;
            } else {
                w.flags.story_flags |= CAMERA_HOLD_FLAG;
            }
            w.actors[0].move_state.world_x += 2;
            w.tick();
            c.tick(&w);
            assert_eq!(c.globals.angles()[0], 450, "held: no ease");
            let x = i32::from(w.actors[0].move_state.world_x);
            let z = i32::from(w.actors[0].move_state.world_z);
            let clamped = legaia_engine_field::camera_zone::clamp_focus(
                [-x, -z],
                c.zone.config.mode_nibble(),
                c.zone.attrs.kind != 0,
                c.zone.attrs.box_bytes,
                c.zone.view_window,
                w.party.scene_save_allowed,
                [0, 0],
            );
            assert_eq!([c.globals.0[6], c.globals.0[8]], clamped, "pinned");
        }
    }

    /// Op-`0x45` APPLY hands the camera back to the follow shot
    /// (`0x801DF210`: compose, clamp, `FUN_801DE084`). A scripted shot staged
    /// before it gives way to the composed zone pose on the same frame, the
    /// camera stays in `Follow`, and a looping record re-running the APPLY
    /// every frame keeps the pose there rather than freezing the camera.
    #[test]
    fn camera_apply_snaps_back_to_the_composed_follow_shot() {
        use legaia_engine_vm::field::CameraParam;
        let (mut w, mut c) = gated_zone_world();
        let composed = c.globals;
        // A scripted CONFIGURE takes the shot: pitch 100, H 900.
        w.pending_field_events.push(FieldEvent::CameraConfigure {
            params: vec![
                CameraParam {
                    slot: 0,
                    value: 100,
                },
                CameraParam {
                    slot: 9,
                    value: 900,
                },
            ],
            apply_trigger: 0,
            mode: 0,
        });
        c.route_camera_events(&mut w);
        c.tick(&w);
        assert_eq!(c.globals.angles()[0], 100, "the scripted shot holds");
        assert_eq!(c.globals.h(), 900);
        for _ in 0..3 {
            w.pending_field_events.push(FieldEvent::CameraApply {
                apply_trigger: 0,
                mode: 0,
            });
            c.route_camera_events(&mut w);
            assert_eq!(
                c.mode,
                CameraMode::Follow,
                "APPLY is not a cinematic commit"
            );
            w.tick();
            c.tick(&w);
            assert_eq!(c.globals, composed, "APPLY snaps to the follow shot");
            assert!(c.zone.active);
        }
    }

    /// The scene's ambient emitter stands behind a record the load spawned,
    /// and a narration roller behind the record that opened it: either gives
    /// the walk a link to follow to a mover the record arms, so the glide
    /// steps on the arming frame. A roller linked this very frame does not.
    #[test]
    fn the_emitter_and_an_earlier_roller_carry_the_walk_to_a_fresh_mover() {
        let mut w = World::new();
        w.field_vm.in_spawned_record_slice = true;
        w.frame = 9;
        assert!(w.glide_armed_after_walk(), "the record stands last");
        w.field_vm.emitter_behind_stepping = true;
        assert!(!w.glide_armed_after_walk());
        w.field_vm.emitter_behind_stepping = false;
        w.field_vm.roller_linked_tick = Some(9);
        assert!(w.glide_armed_after_walk(), "linked behind the read link");
        w.field_vm.roller_linked_tick = Some(8);
        assert!(!w.glide_armed_after_walk());
    }

    /// `[A3 F8 ..][4C 38][45 C0 00 00]` in one free slice cuts to the shot of
    /// the zone the player was moved into, as `doman`'s entry script does.
    #[test]
    fn a_zone_query_ahead_of_an_apply_loads_the_block_the_cut_composes_from() {
        use legaia_engine_field::field_regions::ZONE_RECORD_STRIDE;
        let zone = |x: [u8; 2], pitch: i16| {
            let mut rec = [0u8; ZONE_RECORD_STRIDE];
            rec[0] = 1;
            rec[1..5].copy_from_slice(&[x[0], 0, x[1], 0x7F]);
            rec[5..10].copy_from_slice(&[0x10, 0x10, 0x30, 0, 0x20]);
            rec[14..16].copy_from_slice(&0x3000i16.to_le_bytes());
            rec[12..14].copy_from_slice(&pitch.to_le_bytes());
            rec[16..18].copy_from_slice(&512i16.to_le_bytes());
            rec
        };
        let mut w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        // One vsync a pass, so a single tick is a whole ease step.
        w.clock.frame_step_floor = 1;
        w.clock.frame_step = 1;
        w.spawn_actor(0);
        w.player_actor_slot = Some(0);
        w.actors[0].move_state.world_x = 0x1040;
        w.actors[0].move_state.world_z = 0x2040;
        let mut table = vec![2u8];
        table.extend_from_slice(&zone([0, 0x3F], 420));
        table.extend_from_slice(&zone([0x40, 0x7F], 510));
        w.load_field_region_tables(&[], &table);
        let mut c = Camera::default();
        c.reset_globals_for_scene_entry();
        w.tick();
        c.tick(&w);
        assert_eq!(c.globals.angles()[0], 420, "the arrival's zone");

        w.actors[0].move_state.world_x = 0x3040;
        w.push_camera_zone_request(CameraZoneRequest::QueryAtPlayer);
        w.pending_field_events.push(FieldEvent::CameraApply {
            apply_trigger: 0,
            mode: 0,
        });
        c.route_camera_events(&mut w);
        assert_eq!(c.globals.angles()[0], 510, "the zone he was moved into");
    }

    /// A zero-trigger APPLY spends its snap inside the op, and a snap zone arm
    /// runs at its place among the frame's beats: a shot staged behind either
    /// holds. `garmel`'s teleporters cut over their closing glide while the
    /// snap stayed armed for the follow tick.
    #[test]
    fn a_shot_staged_behind_an_apply_or_a_zone_arm_holds() {
        use legaia_engine_vm::field::CameraParam;
        let pitch = |v| FieldEvent::CameraConfigure {
            params: vec![CameraParam { slot: 0, value: v }],
            apply_trigger: 0,
            mode: 0,
        };
        let (mut w, mut c) = gated_zone_world();
        w.pending_field_events.push(pitch(100));
        w.pending_field_events.push(FieldEvent::CameraApply {
            apply_trigger: 0,
            mode: 0,
        });
        w.pending_field_events.push(pitch(200));
        c.route_camera_events(&mut w);
        assert!(!c.zone.snap_pending, "the snap is spent");
        assert_eq!(c.globals.angles()[0], 200);
        for _ in 0..4 {
            w.tick();
            c.tick(&w);
            assert_eq!(c.globals.angles()[0], 200, "the later shot holds");
        }
    }

    /// A non-zero APPLY trigger glides to the composed shot over that many
    /// frames instead of snapping (`FUN_801DE084` -> `FUN_801DD310`).
    #[test]
    fn camera_apply_with_a_trigger_glides_to_the_follow_shot() {
        use legaia_engine_vm::field::CameraParam;
        let (mut w, mut c) = gated_zone_world();
        let composed = c.globals;
        w.pending_field_events.push(FieldEvent::CameraConfigure {
            params: vec![CameraParam {
                slot: 0,
                value: 100,
            }],
            apply_trigger: 0,
            mode: 0,
        });
        c.route_camera_events(&mut w);
        w.pending_field_events.push(FieldEvent::CameraApply {
            apply_trigger: 8,
            mode: 1,
        });
        c.route_camera_events(&mut w);
        assert!(c.mover.is_some(), "a glide is armed");
        w.tick();
        c.tick(&w);
        let p = c.globals.angles()[0];
        assert!(p > 100 && p < 450, "mid-glide pitch, got {p}");
        for _ in 0..16 {
            w.tick();
            c.tick(&w);
        }
        assert_eq!(c.globals, composed, "the glide lands on the follow shot");
    }

    #[test]
    fn reset_for_free_roam_clears_leaked_cinematic_yaw() {
        // A cutscene left the camera Cinematic at a ~180deg yaw (the state that
        // inverts the field d-pad remap). Free-roam field (no active timeline)
        // must snap it back to the follow default so `field_camera_azimuth`
        // quantises to quadrant 0.
        let w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        assert!(!w.cutscene_timeline_active(), "no timeline installed");
        let mut c = Camera::default();
        c.mode = CameraMode::Cinematic;
        c.yaw = std::f32::consts::PI;
        c.pitch = 0.5;
        c.reset_for_free_roam(&w);
        assert_eq!(c.mode, CameraMode::Follow);
        assert_eq!(c.yaw, 0.0);
        assert_eq!(c.pitch, 0.0);
    }

    #[test]
    fn reset_for_free_roam_noop_outside_field() {
        // Only free-roam field resets; other modes keep whatever the scene
        // configured (e.g. a menu / battle / world-map camera).
        for mode in [SceneMode::Menu, SceneMode::Battle, SceneMode::WorldMap] {
            let w = World {
                mode,
                ..World::default()
            };
            let mut c = Camera::default();
            c.mode = CameraMode::Cinematic;
            c.yaw = std::f32::consts::PI;
            c.reset_for_free_roam(&w);
            assert_eq!(c.mode, CameraMode::Cinematic, "mode {mode:?} untouched");
            assert_eq!(c.yaw, std::f32::consts::PI, "mode {mode:?} yaw kept");
        }
    }

    #[test]
    fn distance_preset_scales_follow_eye_only() {
        let w = world_with_actor_at(0, 0, 0);
        let mut c = Camera::default();
        c.distance = CameraDistance::Far;
        c.tick(&w);
        // Eye pulled back by the preset scale; look-at unchanged.
        assert!((c.eye[2] + 200.0 * CameraDistance::Far.scale()).abs() < 1e-3);
        assert_eq!(c.look_at, [0.0, 80.0, 0.0]);
        // Retail preset is the identity (the historical framing).
        let mut r = Camera::default();
        r.tick(&w);
        assert_eq!(r.eye, [0.0, 80.0, -200.0]);
    }

    #[test]
    fn manual_orbit_rotates_follow_eye_and_compass_together() {
        let w = world_with_actor_at(0, 0, 0);
        let mut c = Camera::default();
        c.manual_orbit = std::f32::consts::FRAC_PI_2;
        c.tick(&w);
        // Quarter-turn orbit: eye swings to -X (same as a scripted
        // yaw = pi/2 - see `follow_mode_yaw_offsets_eye`).
        assert!((c.eye[0] + 200.0).abs() < 1e-3, "eye_x={}", c.eye[0]);
        assert!(c.eye[2].abs() < 1e-3, "eye_z={}", c.eye[2]);
        // And the compass azimuth follows: pi/2 = 1024 units, so the
        // d-pad remap quantises to quadrant 1 (screen-up walks +X).
        assert_eq!(c.compass_azimuth_units(), 1024);
    }

    #[test]
    fn reset_for_free_roam_preserves_manual_orbit_and_distance() {
        let w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        let mut c = Camera::default();
        c.mode = CameraMode::Cinematic;
        c.yaw = std::f32::consts::PI;
        c.manual_orbit = 0.5;
        c.distance = CameraDistance::Farther;
        c.reset_for_free_roam(&w);
        assert_eq!(c.yaw, 0.0, "scripted yaw resets");
        assert_eq!(c.manual_orbit, 0.5, "player orbit intent is kept");
        assert_eq!(c.distance, CameraDistance::Farther, "preset is kept");
    }

    #[test]
    fn reset_for_free_roam_preserves_tilt_and_zoom() {
        let w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        let mut c = Camera::default();
        c.mode = CameraMode::Cinematic;
        c.pitch = 0.5;
        c.manual_tilt = 0.3;
        c.manual_zoom = 1.7;
        c.reset_for_free_roam(&w);
        assert_eq!(c.pitch, 0.0, "scripted pitch resets");
        assert_eq!(c.manual_tilt, 0.3, "player tilt intent is kept");
        assert_eq!(c.manual_zoom, 1.7, "player zoom intent is kept");
    }

    /// The three knobs take a gesture only while the follow camera owns the
    /// frame: a running cutscene keeps the camera where the script put it,
    /// and the gesture is dropped rather than banked.
    #[test]
    fn follow_knobs_are_locked_while_a_cutscene_owns_the_camera() {
        let mut w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        let mut c = Camera::default();
        assert!(c.follow_knobs_live(&w));
        assert!(c.orbit_by(&w, 0.25));
        assert!(c.tilt_by(&w, 0.1));
        assert!(c.zoom_by(&w, 1.5));
        assert!((c.manual_orbit - 0.25).abs() < 1e-6);
        assert!((c.manual_tilt - 0.1).abs() < 1e-6);
        assert!((c.manual_zoom - 1.5).abs() < 1e-6);

        w.cutscene.timeline =
            Some(legaia_engine_field::cutscene_timeline::CutsceneTimeline::new(vec![0], 0));
        assert!(w.cutscene_timeline_active());
        assert!(!c.follow_knobs_live(&w));
        assert!(!c.orbit_by(&w, 1.0));
        assert!(!c.tilt_by(&w, 1.0));
        assert!(!c.zoom_by(&w, 2.0));
        assert!((c.manual_orbit - 0.25).abs() < 1e-6, "orbit untouched");
        assert!((c.manual_tilt - 0.1).abs() < 1e-6, "tilt untouched");
        assert!((c.manual_zoom - 1.5).abs() < 1e-6, "zoom untouched");

        // Off the field (world map / battle / menu) the knobs are not live
        // either - those modes have cameras of their own.
        for mode in [SceneMode::Menu, SceneMode::Battle, SceneMode::WorldMap] {
            let w = World {
                mode,
                ..World::default()
            };
            assert!(!c.follow_knobs_live(&w), "mode {mode:?}");
            assert!(!c.zoom_by(&w, 2.0), "mode {mode:?}");
        }
    }

    /// The reset-camera control (`Camera::recenter_follow`, both hosts'
    /// button / double-click): in free roam it zeroes the knobs AND releases
    /// a scripted shot that never handed the focus back, so the follow
    /// camera re-pins the focus to the lead on the next tick. Clearing the
    /// knobs alone left such a camera parked on the script's focus.
    #[test]
    fn recenter_follow_releases_a_stuck_scripted_shot_in_free_roam() {
        use legaia_engine_vm::field::CameraParam;
        let mut w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        // An op-0x45 snap beat with no hand-back: the latch stays set.
        w.pending_field_events = vec![FieldEvent::CameraConfigure {
            params: vec![
                CameraParam {
                    slot: 1,
                    value: 1024,
                },
                CameraParam {
                    slot: 6,
                    value: (-100i16) as u16,
                },
            ],
            apply_trigger: 0,
            mode: 0,
        }];
        let mut c = Camera::default();
        c.route_camera_events(&mut w);
        assert!(c.script_owns_focus(), "the beat latches the focus");
        c.orbit_by(&w, 1.0);
        c.tilt_by(&w, 0.2);
        c.zoom_by(&w, 2.0);

        assert!(c.recenter_follow(&w), "free roam takes the full reset");
        assert_eq!(
            (c.manual_orbit, c.manual_tilt, c.manual_zoom),
            (0.0, 0.0, 1.0)
        );
        assert!(!c.script_owns_focus(), "the focus is the follow camera's");
        assert!(c.mover.is_none());
        assert_eq!(c.mode, CameraMode::Follow);
        assert_eq!((c.yaw, c.pitch, c.roll), (0.0, 0.0, 0.0));
        assert!(c.zone.snap_pending, "the composed follow pose snaps in");
    }

    /// Off free roam the reset still zeroes the knobs (so a stale drag does
    /// not greet the player when battle or the world map hands back), but
    /// leaves a cutscene's shot to the script.
    #[test]
    fn recenter_follow_only_clears_knobs_while_a_cutscene_owns_the_camera() {
        let mut w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        let mut c = Camera::default();
        c.orbit_by(&w, 0.5);
        c.zoom_by(&w, 1.5);
        c.yaw = 1.25;
        w.cutscene.timeline =
            Some(legaia_engine_field::cutscene_timeline::CutsceneTimeline::new(vec![0], 0));
        assert!(!c.recenter_follow(&w));
        assert_eq!(
            (c.manual_orbit, c.manual_tilt, c.manual_zoom),
            (0.0, 0.0, 1.0)
        );
        assert_eq!(c.yaw, 1.25, "the cutscene's yaw is the script's");
        for mode in [SceneMode::Battle, SceneMode::WorldMap] {
            let w = World {
                mode,
                ..World::default()
            };
            c.manual_orbit = 0.7;
            assert!(!c.recenter_follow(&w), "mode {mode:?}");
            assert_eq!(c.manual_orbit, 0.0, "mode {mode:?}");
        }
    }

    /// A staged shot no record holds goes back to the follow ease, as
    /// retail's ease `FUN_801DB510` never asks what the staging block holds:
    /// the shot stands while a talk holds the player, stands after it until
    /// the player moves (no hand-back snap), then eases toward the follow
    /// pose. The port's latch used to outlive the talk and freeze the
    /// follow camera on the shot for the rest of the scene.
    #[test]
    fn an_unapplied_shot_returns_to_the_follow_ease_once_nothing_holds_it() {
        use legaia_engine_field::field_regions::ZONE_RECORD_STRIDE;
        use legaia_engine_vm::field::CameraParam;
        let mut w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        w.spawn_actor(0);
        w.player_actor_slot = Some(0);
        w.actors[0].move_state.world_x = 0x1040;
        w.actors[0].move_state.world_z = 0x2040;
        let mut rec = [0u8; ZONE_RECORD_STRIDE];
        rec[0] = 1;
        rec[1..5].copy_from_slice(&[0, 0, 0x7F, 0x7F]);
        rec[5] = 0x10;
        rec[6] = 0x10;
        rec[7] = 0x30;
        rec[9] = 0x20;
        rec[10..12].copy_from_slice(&(-160i16).to_le_bytes());
        rec[12..14].copy_from_slice(&450i16.to_le_bytes());
        rec[14..16].copy_from_slice(&0x3000i16.to_le_bytes());
        rec[16..18].copy_from_slice(&512i16.to_le_bytes());
        let mut zone_table = vec![1u8];
        zone_table.extend_from_slice(&rec);
        w.load_field_region_tables(&[], &zone_table);
        let mut c = Camera::default();
        c.reset_globals_for_scene_entry();
        w.tick();
        c.tick_on_stream(&mut w);
        assert_eq!(c.globals.angles()[0], 450, "the follow pose snapped in");

        // A talk stages a snap shot: pitch 182, yaw -707.
        w.dialog.inline =
            Some(legaia_engine_field::inline_dialogue::InlineDialogue::from_inline(vec![0x21]));
        let shot = [(0u8, 182i16), (1, -707)];
        for (slot, value) in shot {
            w.camera.state.params.push(CameraParam {
                slot,
                value: value as u16,
            });
        }
        w.pending_field_events = vec![FieldEvent::CameraConfigure {
            params: w.camera.state.params.clone(),
            apply_trigger: 0,
            mode: 0,
        }];
        c.route_camera_events(&mut w);
        c.tick_on_stream(&mut w);
        assert!(c.script_owns_focus(), "the talk holds its shot");
        assert_eq!(c.globals.angles()[0], 182);

        // The talk ends with no APPLY: the latch and the staged mirror go,
        // the shot stands on a frame the player does not move.
        w.dialog.inline = None;
        c.tick_on_stream(&mut w);
        assert!(!c.script_owns_focus(), "nothing holds the shot");
        assert!(
            w.camera.state.params.is_empty(),
            "the stale shot is dropped"
        );
        assert_eq!(c.globals.angles()[0], 182, "no hand-back snap");
        assert_eq!(c.globals.angles()[1] as i16, -707);

        // The player walks: the ease closes on the follow pose.
        for _ in 0..240 {
            w.actors[0].move_state.world_x += 2;
            w.clock.display_frames += 1;
            w.clock.credited_frames += 1;
            c.tick_on_stream(&mut w);
        }
        assert_eq!(c.globals.angles()[0], 450, "eased back to the follow pitch");
        assert_eq!(c.globals.angles()[1] as i16, -160);
    }

    /// Tilt and zoom clamp at the knob bounds and never accumulate beyond
    /// them; orbit wraps.
    #[test]
    fn follow_knobs_clamp_and_wrap() {
        let w = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        let mut c = Camera::default();
        for _ in 0..100 {
            c.tilt_by(&w, 0.5);
            c.zoom_by(&w, 1.5);
        }
        assert_eq!(c.manual_tilt, follow_knobs::TILT_LIMIT);
        assert_eq!(c.manual_zoom, follow_knobs::ZOOM_MAX);
        for _ in 0..100 {
            c.tilt_by(&w, -0.5);
            c.zoom_by(&w, 0.5);
        }
        assert_eq!(c.manual_tilt, -follow_knobs::TILT_LIMIT);
        assert_eq!(c.manual_zoom, follow_knobs::ZOOM_MIN);
        assert!(!c.zoom_by(&w, 0.0), "a non-positive factor is refused");
        assert!(!c.zoom_by(&w, -1.0));
        c.orbit_by(&w, -0.5);
        assert!(c.manual_orbit > 0.0 && c.manual_orbit < std::f32::consts::TAU);
        c.reset_follow_knobs();
        assert_eq!(
            (c.manual_orbit, c.manual_tilt, c.manual_zoom),
            (0.0, 0.0, 1.0)
        );
    }

    /// A 60-frame glide takes 60 ticks of world time to arrive whatever the
    /// refresh rate: at 144 Hz the hosts redraw ~144 times over those ticks
    /// and the glide must still land on tick 60, not earlier.
    #[test]
    fn a_glide_spans_its_apply_frames_at_120_and_144_hz() {
        for hz in [60.0f64, 120.0, 144.0] {
            let mut world = World::default();
            let mut camera = Camera::default();
            let mut stepper = legaia_engine_field::frame_step::SimStepper::new();
            let mut mover = legaia_engine_camera::camera_mover::CameraMover::default();
            let mut target = [0; 10];
            target[6] = -600;
            mover.arm([0; 10], target, 60, 1);
            camera.mover = Some(mover);
            let mut arrived_at = None;
            for _ in 0..(hz as u32 * 2) {
                for _ in 0..stepper.drain(1.0 / hz) {
                    world.clock.display_frames += 1;
                    world.clock.credited_frames += 1;
                }
                camera.tick(&world);
                if arrived_at.is_none() && camera.globals.0[6] == -600 {
                    arrived_at = Some(world.clock.display_frames);
                }
            }
            assert_eq!(arrived_at, Some(60), "{hz} Hz");
        }
    }
}

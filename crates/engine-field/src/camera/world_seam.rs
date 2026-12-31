//! The camera's seam onto the world: `CameraWorld`, the zone request and cull view it exchanges, and the camera flag bits.

use super::*;

/// One queued camera-zone arm, drained by [`Camera::tick`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraZoneRequest {
    /// `[4C 38]` - query + load the camera parameter block from the record
    /// covering the player's tile. The ease walks the globals to the new
    /// block's composed pose.
    QueryAtPlayer,
    /// `[4C C4 x z]` - the same query at a tile the script names.
    QueryAtTile { x: u8, z: u8 },
    /// `[4C 39]` - query at the player's tile, re-conform the player's
    /// footing to the floor there, then snap the camera and clamp the focus.
    QueryConformAndSnap,
    /// `[4C 3E]` - snap the camera from the resident block and clamp the
    /// focus. No query.
    SnapAndClamp,
    /// `[4C 3D]` - re-latch the walk-region attribute box at the player's
    /// tile (`FUN_800180EC`). Camera-adjacent because the box is what the
    /// composer's position sweeps span.
    RefreshAttributes,
}

/// The camera state the cull reads, as the camera last left it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldCullView {
    /// `_DAT_80089118` / `_DAT_80089120`: the focus X / Z, **negated** as
    /// retail stores them.
    pub focus_stored: [i32; 2],
    /// The walk-region attribute box `0x1F800384..87`, `[x_lo, z_lo, x_hi,
    /// z_hi]` in world tiles.
    pub attr_box: [u8; 4],
    /// The visible tile window `0x1F8003E8..EB`, signed, focus-relative.
    pub window: [i8; 4],
}

/// Bit 10 of the scratchpad word `0x1F800394` (`World::flags.story_flags`):
/// the follow ease `FUN_801DB510` takes its pin leg (`0x801DB564`), the
/// settle skips its clip bind (`0x801D1E30`) and hop, and the player tick
/// skips the pad step (`0x801D16A8`). Retail's only setter is the world-map
/// top-view debug toggle (`0x801E7748`, gated on the debug word), and every
/// mode entry clears it.
pub const CAMERA_HOLD_FLAG: u32 = 0x0000_0400;

/// Bit 16 of the scratchpad word `0x1F800394`: the player tick `FUN_801D1344`
/// runs the follow ease even while the player is movement-locked. The tick
/// calls the ease (`jal 0x801DB510` at `0x801D1834`) only when its local
/// gate is up, and it raises the gate on this bit (`0x801D1634..0x801D1648`)
/// or on a player with `+0x10 & 0x80000` clear and this word's `0x400` clear
/// (`0x801D1694..0x801D16C0`); otherwise the frame runs only the shake
/// (`FUN_801D9D30`, `0x801D184C`) and the camera holds.
pub const CAMERA_LOCKED_EASE_FLAG: u32 = 0x0001_0000;

/// Bit 18 of the scratchpad word `0x1F800394`: the follow ease composes and
/// eases even on a frame the player did not move (`0x801DB578..0x801DB5A4`).
/// Field-VM `2E 12` sets it and `2F 12` clears it (`conc`, `opurud`,
/// `rikuroa`, `urudre2`, `bubu1` and their twins).
pub const CAMERA_FORCE_EASE_FLAG: u32 = 0x0004_0000;

/// The slice of the game world the camera reads and writes: the scene mode,
/// the player's position and footing, the walk-region / camera-zone /
/// collision blocks, the scratchpad story word, the camera register file and
/// shake, the field event queue and the zone requests the field VM queues,
/// the cull view and visible-tile window it publishes, and the `rand()`
/// stream its shake draws from. engine-core's `World` implements it; nothing
/// else in this module touches the world.
pub trait CameraWorld {
    /// The world's current scene mode.
    fn scene_mode(&self) -> legaia_engine_mode::mode::SceneMode;
    /// The player actor's world position, `None` without a player actor.
    fn player_world_pos(&self) -> Option<(i32, i32, i32)>;
    /// Actor `slot`'s world position while it is active, else `None`.
    fn active_actor_pos(&self, slot: usize) -> Option<(i32, i32, i32)>;
    /// Ground height under `(world_x, world_z)` off the static floor.
    fn sample_field_floor_height_static(&self, world_x: i32, world_z: i32) -> i32;
    /// The scene's walk-region attribute block.
    fn map_region_block(&self) -> &[u8];
    /// The latched walk-region attribute box (scratchpad `0x1F800384..87` and
    /// its kind `0x1F80037C`), as `FUN_800180EC` last wrote it.
    fn region_attributes(&self) -> crate::field_regions::RegionAttributes;
    /// The scene's camera-zone record table.
    fn zone_table(&self) -> &[u8];
    /// The scene's walkability grid.
    fn collision_grid(&self) -> &[u8];
    /// The scratchpad story word `0x1F800394`.
    fn story_flags(&self) -> u32;
    /// The camera register file the field VM's camera ops write.
    fn camera_registers(&self) -> &crate::register_ramp::CameraRegisterFile;
    /// The camera shake amplitude.
    fn camera_shake_amplitude(&self) -> u8;
    /// The script camera-focus override `[X, Z]` op `4C CF` stages
    /// (`_DAT_8007B628` / `_DAT_8007B62A`); a zero axis is unset.
    fn script_focus_override(&self) -> [i16; 2];
    /// Whether the scene allows saving - the composer's half-eye term.
    fn scene_save_allowed(&self) -> bool;
    /// Display frames so far, as the game frames credit them: a frame that
    /// runs past its step credits only its step
    /// (`FrameClock::credited_frames`), which is what the mover's clock
    /// reads.
    fn credited_frames(&self) -> u64;
    /// Whether the field's load still holds the frame
    /// (`World::field_init_hold`): the scene stands and nothing of it runs.
    fn field_load_held(&self) -> bool {
        false
    }
    /// Take whether the op-`0x45` glide being routed was staged by a context
    /// the frame's actor-list walk has no node after
    /// ([`crate::camera_rig::CameraRig::glide_arm_after_walk`]): its mover,
    /// allocated fresh, takes no step until the next frame.
    fn take_glide_arm_after_walk(&mut self) -> bool {
        false
    }
    /// Take whether the op-`0x45` being routed ran behind the frame's camera
    /// mover ([`crate::camera_rig::CameraRig::glide_arm_behind_mover`]).
    fn take_glide_arm_behind_mover(&mut self) -> bool {
        false
    }
    /// Take where the player stood when the op-`0x45` Apply being routed
    /// ran ([`crate::camera_rig::CameraRig::apply_players`]); `None` reads
    /// the live position.
    fn take_apply_player(&mut self) -> Option<[i32; 3]> {
        None
    }
    /// Display frames so far, one a world tick
    /// (`FrameClock::display_frames`): the vsync clock the follow ease
    /// banks toward its next pass on.
    fn display_frames(&self) -> u64;
    /// Vsyncs a game pass takes (`DAT_1F800393`), the cadence the follow ease
    /// steps at.
    fn camera_frame_step(&self) -> u8 {
        1
    }
    /// Whether the draw shows a stepped move of the camera over the vsyncs
    /// after it (`WorldToggles::smooth_camera`).
    fn camera_draws_steps_late(&self) -> bool {
        false
    }
    /// Whether a cutscene timeline owns the frame.
    fn cutscene_timeline_active(&self) -> bool;
    /// Whether a cutscene timeline that has run a slice owns the camera: a
    /// record spawned this frame, after the walk, does not stop this frame's
    /// follow step. The default is [`Self::cutscene_timeline_active`].
    fn cutscene_timeline_holds_camera(&self) -> bool {
        self.cutscene_timeline_active()
    }
    /// Whether a script record that holds the player has staged an op-`0x45`
    /// shot into the camera globals - the concurrent helper records the
    /// ending vignettes and boss arrivals run, which frame through the follow
    /// arm rather than the modal timeline's. The user's follow knobs stay out
    /// of such a shot exactly as they stay out of a timeline's.
    fn scripted_shot_holds_camera(&self) -> bool {
        false
    }
    /// Drop the world's mirror of the op-`0x45` staging slots
    /// (`camera.state.params`): the staged shot no longer owns the camera,
    /// so a later record must not read it back as its own framing.
    fn drop_staged_camera_shot(&mut self) {}
    /// Whether a committed battle holds the field from its request until it
    /// opens: nothing field-side steps in retail then, so no shot lets go.
    fn field_held_for_battle(&self) -> bool {
        false
    }
    /// Whether a scripted arc drives the follow camera.
    fn script_arc_follow_camera(&self) -> bool;
    /// The tile this frame's player tick re-queried the camera zone at
    /// (`CameraRig::zone_requery_tile`), `None` when it did not.
    fn camera_zone_requery_tile(&self) -> Option<(i32, i32)>;
    /// Whether the player's movement is locked.
    fn field_player_movement_locked(&self) -> bool;
    /// Whether the player's movement was locked when this frame's walk gate
    /// read it, ahead of the pad controller (`FUN_801D1344`'s `s3`,
    /// `0x801D1694..0x801D16C0`). The default is the live lock.
    fn field_player_locked_at_walk_gate(&self) -> bool {
        self.field_player_movement_locked()
    }
    /// The player's position as this frame's player tick left it, ahead of
    /// the record slices; `None` on a vsync no player tick ran.
    fn player_pos_at_player_tick(&self) -> Option<[i32; 3]> {
        None
    }
    /// Whether scratchpad `0x1F800394 & 0x10000` (the let-through of a
    /// locked player's ease) was up when the player's field tick read it
    /// (`0x801D1704..0x801D1714`). A record slice later in the same pass
    /// can drop it, and the tick has already pinned the focus by then. The
    /// default is the live word.
    fn camera_let_through_at_player_tick(&self) -> bool {
        self.story_flags() & crate::camera::CAMERA_LOCKED_EASE_FLAG != 0
    }
    /// The screen-shake amplitude `_DAT_8007B630` as the player's field tick
    /// read it for its camera leg's shake step (`FUN_801D9D30`), ahead of
    /// the record slices that may raise or drop it later in the pass. The
    /// default is the live word.
    fn camera_shake_amplitude_at_player_tick(&self) -> u8 {
        self.camera_shake_amplitude()
    }
    /// The script focus override (`_DAT_8007B628` / `_DAT_8007B62A`) as
    /// the player's field tick read it, ahead of the record slices that may
    /// stage one later in the pass. The default is the live pair.
    fn script_focus_override_at_player_tick(&self) -> [i16; 2] {
        self.script_focus_override()
    }
    /// The two `rand()` values the player's field tick drew for its camera
    /// leg's shake step, taken once per tick. Retail's step sits at the head
    /// of the frame's actor walk, ahead of every record slice and object
    /// that draws; a world that runs the camera after them draws the pair
    /// at the player tick and lends it here. The default draws live.
    fn take_player_shake_draws(&mut self) -> Option<[u32; 2]> {
        None
    }
    /// The pair [`Self::take_player_shake_draws`] will lend, left in place.
    fn peek_player_shake_draws(&self) -> Option<[u32; 2]> {
        None
    }
    /// The camera mover's shake draws, taken at the mover's seat in the
    /// frame's actor walk: the mover `FUN_801DC0BC` is a node of record list
    /// `0`, so its pair (`0x801DD298` / `0x801DD2B4`) comes after the record
    /// slices and ahead of the ambient parts' `rand()` ops. A world that
    /// runs the camera after them draws the pair there and lends it here.
    /// The default draws live.
    fn take_mover_shake_draws(&mut self) -> Option<[u32; 2]> {
        None
    }
    /// Tell the world whether a camera mover stands after this tick, so it
    /// knows to draw the mover's pair at its seat next frame
    /// ([`Self::take_mover_shake_draws`]). The default ignores it.
    fn set_camera_mover_live(&mut self, _live: bool) {}
    /// How many of the standing mover's axes move, `None` with no mover:
    /// what its tick costs the frame. The default ignores it.
    fn set_camera_mover_axes(&mut self, _axes: Option<u32>) {}
    /// Whether a ledge hop is in flight.
    fn ledge_hop_active(&self) -> bool;
    /// Whether the player's scripted arc is live.
    fn player_script_arc_live(&self) -> bool;
    /// Take the camera-zone arms the field VM queued this frame.
    fn take_camera_zone_requests(&mut self) -> Vec<CameraZoneRequest>;
    /// The player as each queued arm's op found him, in step with
    /// [`Self::take_camera_zone_requests`]; empty when they are not paired.
    fn take_camera_zone_request_players(&mut self) -> Vec<Option<[i32; 3]>> {
        Vec::new()
    }
    /// Drain the field event queue.
    fn drain_field_events(&mut self) -> Vec<FieldEvent>;
    /// Hand the events the camera did not consume back to the queue.
    fn requeue_field_events(&mut self, events: Vec<FieldEvent>);
    /// Publish the field actor cull's camera view.
    fn set_npc_cull_view(&mut self, view: Option<FieldCullView>);
    /// Publish the camera globals the frame's matrix `FUN_800172C0` builds
    /// from (`_DAT_8007B790..`, `_DAT_800840B8..`, `_DAT_80089118..`,
    /// `_DAT_8007B6F4`), alongside [`Self::set_npc_cull_view`] and under the
    /// same ownership: the draw walk `FUN_8001ADA4` transforms each actor's
    /// origin through that matrix before its near reject.
    fn set_cull_camera(
        &mut self,
        _globals: Option<legaia_engine_camera::retail_cam::RetailCamGlobals>,
    ) {
    }
    /// Publish the cull view and camera globals as the camera's tick left
    /// them this vsync ([`crate::camera::Camera::publish_frame_view`]): the
    /// view the frame's own draw walk reads, which the field frame-cost
    /// model's re-price of the frame in flight takes. [`Self::set_npc_cull_view`]
    /// and [`Self::set_cull_camera`] publish the view the next world tick's
    /// cull reads, before the camera's tick.
    fn set_frame_view(
        &mut self,
        _view: Option<FieldCullView>,
        _globals: Option<legaia_engine_camera::retail_cam::RetailCamGlobals>,
    ) {
    }
    /// Publish the parameter block's mode byte `0x8007B607` the walk step reads
    /// for its diagonal cut; `None` while the follow camera is not composing.
    fn set_camera_mode_byte(&mut self, _mode: Option<u8>) {}
    /// Publish the live visible-tile window to the fog pool.
    fn set_fog_view_window(&mut self, window: [i8; 4]);
    /// The world's `rand()` stream state.
    fn rng_state(&self) -> u32;
    /// Write back the `rand()` stream state.
    fn set_rng_state(&mut self, state: u32);
}

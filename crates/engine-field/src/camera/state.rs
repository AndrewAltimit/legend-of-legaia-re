//! `Camera` and `ZoneFollow`: the state structs, the distance / mode enums, defaults and construction.

use super::*;

/// Camera mode - controls how the camera derives its `eye` from the
/// world / scene state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraMode {
    /// Follow a specific actor slot (default - slot 0 = player).
    #[default]
    Follow,
    /// Held at the last `Apply` payload - engine expects the field VM to
    /// keep ticking it via op `0x45`. Useful for cutscenes that pre-bake
    /// camera paths.
    Cinematic,
    /// Static - no per-frame motion. Useful for menus, title screen.
    Static,
}

/// Where a frame's **draw** falls inside the game frame, for the smooth
/// camera ([`Camera::led_delta`]): `phase` is the fraction of the frame's
/// vsyncs already shown (`0` on the vsync the frame opens), `dt` the credit
/// the next game frame will step the mover by, and `lag` the share of the
/// camera's last stepped move ([`Camera::observe_present`]) the draw has
/// still to show (`1` on the vsync the move landed, `0` once it is drawn
/// whole). A presentation input only.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DrawLead {
    pub phase: f32,
    pub dt: i32,
    pub lag: f32,
    /// The follow ease rests past the shot it eases to and the draw shows
    /// the shot ([`Camera::present_overshot`]).
    pub settle: bool,
    /// The draw shows the field's bodies at their drawn roots (the smooth
    /// field actors, `WorldToggles::smooth_actors`): a follow focus pinned
    /// onto the player follows the drawn player.
    pub actors: bool,
}

impl DrawLead {
    /// The stored pose: retail's draw, and every simulation read.
    pub const NONE: Self = Self {
        phase: 0.0,
        dt: 0,
        lag: 0.0,
        settle: false,
        actors: false,
    };

    /// Whether this lead draws the stored pose: no glide lead, no stepped
    /// move left to show and no overshoot to leave out.
    pub fn is_stored(&self) -> bool {
        (self.phase <= 0.0 || self.dt <= 0) && self.lag <= 0.0 && !self.settle
    }
}

/// [`Camera::knob_blend`] at full reach (Q12 one).
pub const KNOB_BLEND_FULL: i32 = 0x1000;

/// Runtime camera. Composed from the field-VM's CameraState plus a follow
/// target. Engines call [`Camera::tick`] each frame after the world ticks
/// to update the view; the resulting `eye` / `look_at` pair feeds the
/// renderer's `view` matrix.
#[derive(Debug, Clone)]
pub struct Camera {
    pub mode: CameraMode,
    /// Actor slot to follow when `mode == Follow`. Defaults to 0.
    pub follow_slot: u8,
    /// Distance from target along the -Z axis when following. This is an
    /// engine framing choice - op-0x45 carries no eye-distance param (retail
    /// places the eye at the GTE translation and projects through `H`), so it
    /// is not driven by Camera Configure.
    pub follow_distance: f32,
    /// Y offset added to `look_at`. Engine framing default (comfortable
    /// shoulder height); like `follow_distance`, not an op-0x45 param.
    pub follow_height: f32,
    /// Computed eye position in world coordinates.
    pub eye: [f32; 3],
    /// Computed look-at point.
    pub look_at: [f32; 3],
    /// Yaw in radians (wrapped). Renderers can read this directly when they
    /// want a free-camera mode.
    pub yaw: f32,
    /// Pitch in radians.
    pub pitch: f32,
    /// Roll in radians - op-`0x45` slot `2` (`_DAT_8007B794`, the Z angle
    /// the camera's Euler kernel `FUN_80026988` composes third, after pitch
    /// and yaw, when `FUN_800172C0` builds the view).
    ///
    /// Retail authors this. An executing census of every MAN record on the
    /// disc (`crates/engine-core/tests/thread_camera_roll_execution.rs`)
    /// finds control-flow-reachable Configure beats staging a non-zero roll
    /// in eight scenes, from a `10`-unit (0.9 deg) tilt up to `-660`
    /// (-58 deg) - all in-range 12-bit angles, each held across the beats of
    /// one shot the way an authored Dutch angle is. A camera that composes
    /// pitch and yaw only frames those shots wrong.
    ///
    /// REF: FUN_800172C0, FUN_80026988
    pub roll: f32,
    /// User-controlled orbit around the follow target (radians), in the
    /// **compass sense**: positive swings "screen up" from world `+Z`
    /// toward `+X`. Composed on top of the scripted [`Self::yaw`] by both
    /// the follow-eye computation and [`Self::compass_azimuth_units`], so
    /// dragging the camera around the player keeps the movement compass
    /// aligned with the view. Preserved across
    /// [`Self::reset_for_free_roam`] (it is player intent, not leaked
    /// cutscene state). Default `0.0`.
    pub manual_orbit: f32,
    /// User-controlled **tilt** on the follow camera (radians), added to the
    /// pitch the scene composes: positive tips the lens further down toward
    /// a top-down survey, negative brings it toward the horizon. The
    /// composed pitch clamps into [`follow_knobs::PITCH_MIN`] ..
    /// [`follow_knobs::PITCH_MAX`] (widened to include the scene's own pitch
    /// so an untouched tilt never moves a retail shot). Pure framing: the
    /// compass reads yaw only, so a tilt never remaps the d-pad. Preserved
    /// across [`Self::reset_for_free_roam`] like the orbit. Default `0.0`.
    pub manual_tilt: f32,
    /// User-controlled **continuous zoom** on the follow camera: a
    /// multiplier on the eye-back depth, composed under the coarse
    /// [`Self::distance`] preset. `> 1` pulls the eye back, `< 1` brings
    /// it in, clamped to [`follow_knobs::ZOOM_MIN`] ..
    /// [`follow_knobs::ZOOM_MAX`]. Pure framing, never a simulation
    /// input. Preserved across [`Self::reset_for_free_roam`]. Default `1.0`.
    pub manual_zoom: f32,
    /// Fixed yaw the HOST's renderer frames the follow view with, in the
    /// compass sense (radians). A renderer that draws the field at a
    /// non-zero base yaw (e.g. the play-window's savestate-pinned
    /// `-160`-unit follow yaw = `+160` units compass) sets this once so
    /// [`Self::compass_azimuth_units`] reports the yaw the player actually
    /// sees. Default `0.0` (headless hosts / the plain follow eye).
    pub render_yaw_bias: f32,
    /// Discrete eye-back distance preset. Scales [`Self::follow_distance`]
    /// in the follow-eye computation; render hosts multiply their own
    /// follow-camera depth by [`CameraDistance::scale`]. Default
    /// [`CameraDistance::Retail`] keeps every headless / oracle path
    /// bit-identical; interactive hosts may default further out.
    pub distance: CameraDistance,
    /// Internal motion-VM state used for cinematic / scripted paths. Driven
    /// by [`Camera::tick_script`].
    pub motion_state: MotionState,
    /// Latest cinematic target - set when an op `0x45` apply event fires.
    pub motion_target: MotionTarget,
    /// The live retail camera globals - the pose retail actually renders and
    /// a state trace samples. Driven by op-`0x45` Configure beats through
    /// [`Self::globals`] / [`Self::mover`], and by the follow camera in
    /// [`Self::tick`].
    pub globals: RetailCamGlobals,
    /// The single in-flight camera-mover glide, when a beat staged one with
    /// `apply != 0`. `None` once it has arrived (the retail actor marks
    /// itself dead and frees its pair block).
    pub mover: Option<CameraMover>,
    /// Display-frame counter the mover was last advanced to, so a glide
    /// advances in retail display frames rather than sim ticks (retail's
    /// `DAT_1F800393` credit - see `camera_mover`'s module docs).
    pub(super) last_field_frame: u64,
    /// The mover just armed takes no step this frame: its retail actor was
    /// linked behind the walk's last node
    /// ([`crate::camera_rig::CameraRig::glide_arm_after_walk`]).
    pub(super) mover_first_step_waits: bool,
    /// The live mover took this frame's step while the frame's camera ops
    /// were routed ([`crate::camera_rig::CameraRig::glide_arm_behind_mover`]),
    /// so the camera tick steps it no further.
    pub(super) mover_walked: bool,
    /// Display frame the follow ease last banked to: the ease counts its
    /// passes on the vsync clock, not on the mover's credited one, which
    /// lands a whole step at once.
    pub(super) last_display_frame: u64,
    /// Latched once this scene has executed an op-`0x45` Configure: from then
    /// on the script owns the focus globals and the follow camera stops
    /// writing them. A scripted scene seizes the camera in retail, and the
    /// focus it stages is meant to survive the settled gaps between beats -
    /// retail holds two distinct focus values across the whole of `opdeene`.
    /// Cleared by [`Self::reset_globals_for_scene_entry`].
    pub(super) script_owns_focus: bool,
    /// How far the distance preset reaches the follow frame, Q12
    /// (`0..=4096`). An engine enhancement with no retail counterpart: a
    /// scripted shot that holds the camera puts the preset at identity, and
    /// when it lets go the preset comes back over the follow ease, one ease
    /// step per pass the ease runs ([`Self::zone_follow_tick`]), instead of
    /// in one frame ([`Self::blended_distance_scale`]). At the retail
    /// preset the blend scales identity, so the faithful frame is unchanged.
    ///
    /// A shot that takes over where the follow camera stands - a glide, or a
    /// snap onto nearly the pose already up - eases the preset out the same
    /// way ([`Self::lead_preset_out`]); a cut puts it out at once.
    pub knob_blend: i32,
    /// How much of the preset's pull-back the scene has room for
    /// ([`Self::settle_preset_room`]).
    pub(super) room: super::preset_room::PresetRoom,
    /// The globals the last [`Self::tick`] left, to tell a shot's cut from
    /// one that goes on from the follow pose.
    pub(super) last_globals: RetailCamGlobals,
    /// The field's pose under a minigame that writes the globals over the
    /// scene it was opened in ([`Self::keep_field_pose`]).
    pub(super) under_minigame: Option<RetailCamGlobals>,
    /// The zone-driven follow camera: the retail camera parameter block,
    /// the target it composes and the ease that walks the globals toward
    /// it. See [`crate::camera_zone`] and [`Self::zone_follow_tick`].
    pub zone: ZoneFollow,
    /// The smooth camera's record of the last stepped move of the globals
    /// ([`Self::observe_present`]). Presentation only: nothing the
    /// simulation reads takes it.
    pub(super) present: super::present::PresentLag,
}

/// The state of the **zone-driven field follow camera** - the engine side
/// of retail's camera parameter block (`0x8007B606..`), staging descriptor
/// (`0x801F3580`) and the per-frame ease that runs between them.
///
/// Lives on [`Camera`] so both hosts get one camera: the native window and
/// the browser play page each read the composed globals through
/// `legaia_engine_world_views::camera_view::field_follow_view`.
#[derive(Debug, Clone)]
pub struct ZoneFollow {
    /// The camera parameter block (`0x8007B607..0x8007B627`).
    pub config: crate::camera_zone::CameraZoneConfig,
    /// The last composed target (the staging descriptor's camera fields).
    pub target: crate::camera_zone::CameraTarget,
    /// The camera-region record the block was last loaded from; `None`
    /// when it holds the zone-miss defaults (or the boot zeros).
    pub loaded_record: Option<[u8; crate::field_regions::ZONE_RECORD_STRIDE]>,
    /// The walk-region attribute box the last query latched
    /// (`0x1F800384..87`), which the composer's sweeps span.
    pub attrs: crate::field_regions::RegionAttributes,
    /// `true` once this scene's follow camera has composed from field
    /// terrain - the gate `legaia_engine_world_views::camera_view::field_follow_view` reads
    /// to prefer the composed globals over its pinned fallback.
    pub active: bool,
    /// `true` while a script owns the camera globals in this zone scene (a
    /// glide in flight, a staged shot the follow ease has not taken back, a
    /// timeline's): the frame draws those globals whether or not the follow
    /// camera has composed yet. Retail's view builder `FUN_800172C0` reads
    /// the globals every frame and has no other pose; a scene-entry shot
    /// staged while the arrival actor still counts down for an engaged
    /// player (`izumi`'s opening glide) is drawn from its first frame, not
    /// from the terrain-less fallback. Read by the view only.
    ///
    /// REF: FUN_800172C0
    pub script_view: bool,
    /// The player tile the block was last queried at.
    pub(super) tile: Option<(i32, i32)>,
    /// The player `(X, footing, Z)` of the previous tick - retail eases
    /// only on a frame the player moved.
    pub(super) prev_player: Option<[i32; 3]>,
    /// The next tick copies the target straight into the globals (the
    /// arrival actor's `FUN_801DB8EC`), instead of easing. Public only so
    /// engine-core's `World`-driven camera tests can stage an arrival.
    #[doc(hidden)]
    pub snap_pending: bool,
    /// The arrival actor's `+0x54` countdown while its snap waits on an
    /// engaged player (see [`Self::arm_arrival`]); `None` once it snapped or
    /// retired.
    pub(super) arrival: Option<i16>,
    /// The arrival snap ran inside the field's load, ahead of the frame the
    /// arrival actor first ticks on: that frame snaps again, on the player as
    /// its player tick left him.
    pub(super) arrival_frame_owed: bool,
    /// The arrival snap's focus stands unclamped. `FUN_801DBE9C` stores
    /// `-player` and calls `FUN_801DB8EC`, with no `FUN_801DAA50` behind it
    /// (`0x801DC01C..0x801DC070`), and it ticks behind the player's own
    /// clamp, so the first clamp is the next pass's, and none comes while a
    /// record that took the player on the first frame holds him.
    pub(super) arrival_unclamped: bool,
    /// The next tick re-runs the zone query even on the same tile.
    pub(super) reload_pending: bool,
    /// The op-`0x43` ramp register values already folded into the block,
    /// so a ramp write is recognised as a change rather than re-applied.
    pub(super) ramp_seen: [i32; 4],
    /// Whether a script owned the camera on the previous tick - the
    /// hand-back edge snaps (see [`Camera::tick_globals`]).
    pub(super) prev_scripted: bool,
    /// Whether a cutscene timeline held the camera on the previous tick, so
    /// the follow tick can tell the frame a timeline spawned on.
    pub(super) prev_timeline: bool,
    /// The player as the player tick left him, for a pass on the frame a
    /// timeline spawned on (the records' slices run behind that pass).
    pub(super) spawn_pass_player: Option<[i32; 3]>,
    /// Whether a script's snap arm (`[4C 39]` / `[4C 3E]`) wrote the globals
    /// in this frame's event routing, after the frame's player tick.
    pub(super) script_snapped: bool,
    /// Whether the walk-on spawn frame's ease already ran in this frame's
    /// event routing, ahead of the record's first camera beat
    /// ([`Camera::ease_ahead_of_spawn_slice`]).
    pub(super) spawn_eased: bool,
    /// Camera-zone arms the field VM ran, moved off the world by
    /// [`Camera::route_camera_events`] and applied by the next
    /// [`Camera::zone_follow_tick`]. See
    /// `legaia_engine_core::world::camera_hooks`.
    pub(super) pending: Vec<CameraZoneRequest>,
    /// The player as each of [`Self::pending`]'s ops found him, in step.
    pub(super) pending_at: Vec<Option<[i32; 3]>>,
    /// The camera's **visible tile window** (`0x1F8003E8..EB`, signed
    /// tiles) as the focus edge clamp reads it. Seeded to the field default
    /// and overwritten by a camera-region record's mask-kind side-write -
    /// the four bytes [`crate::camera_zone::CameraZoneConfig::load_record`]
    /// returns. Seeded per scene entry from
    /// [`legaia_engine_system::mode_entry_init::FIELD_DEFAULT_VIEW_WINDOW`], replaced by a
    /// camera-region record's mask-kind side-write
    /// ([`Self::load_record`]) and by field-VM op `0x46`
    /// ([`Camera::route_camera_events`]) - retail's order is seed, then
    /// whichever of those the scene's script runs.
    pub view_window: [i8; 4],
    /// The jitter pair the follow ease last added into the eye X / Y
    /// globals (retail's scene control block `+0x18` / `+0x1C`,
    /// `*(0x801C6EA4)`), subtracted back out at the top of the next ease.
    pub shake_offset: [i32; 2],
    /// The `rand()` state the follow ease's shake draws from. Retail draws
    /// from the one process-wide BIOS seed, so [`Camera::tick_on_stream`]
    /// lends `World::rng_state` in here and takes it back after the tick;
    /// only a bare [`Camera::tick`] (a test, a preview) draws on this copy
    /// alone. A rest shake (`amplitude == 0`) draws nothing.
    pub(super) shake_seed: u32,
    /// The mover's pair the world drew at its seat
    /// (`CameraWorld::take_mover_shake_draws`); `None` draws live.
    pub(super) mover_shake_draws: Option<[u32; 2]>,
    /// The player tick's shake pair, drawn where its step sits in the frame
    /// (ahead of the record slices) and lent in for the tick by
    /// [`Camera::tick_on_stream`] ([`CameraWorld::take_player_shake_draws`]);
    /// `None` draws live from [`Self::shake_seed`].
    pub(super) player_shake_draws: Option<[u32; 2]>,
    /// Eye X / Y a script snap wrote this frame. Retail's player tick takes
    /// its shake step ahead of the record that snaps, so the snap's value
    /// stands on screen and only the pair the step drew is kept, to come
    /// back out on the next frame (`deroa` `P2[9]`'s shot at vsync `42`).
    pub(super) script_eye_written: [bool; 2],
    /// Focus X / Z a script snap wrote this frame. A carried player's focus
    /// pin and its clamp are the player tick's, ahead of the record that
    /// snaps, so the snap's focus stands: `tower` `P0[4]`'s rapid elevator
    /// stages its passing floor with `45 07 .. 00 00` in the slice that
    /// lowers the let-through (`2F 10`), and retail's focus is the staged
    /// `(-1410, -5544)` on that pass.
    pub(super) script_focus_written: [bool; 2],
    /// The parameter block as the player tick found it, on a frame a record's
    /// op-`0x45` LOAD replaced it. The tick's ease runs ahead of the record
    /// slice, so it composes from the block the player came with: `kor5`
    /// `P2[1]` (`46 .. / 45 40 ..`) runs on the pass Vahn steps onto its band
    /// (vsync `27`), and retail's pitch goes on to `415` there and turns back
    /// a pass later.
    // REF: FUN_801D1344, FUN_801DB510, FUN_801DBC20
    pub(super) block_at_player_tick: Option<crate::camera_zone::CameraZoneConfig>,
    /// The `H` the GTE still holds on a pass the follow ease moved
    /// `_DAT_8007B6F4` ([`Camera::gte_h`]).
    pub(super) h_before_ease: Option<i32>,
    /// The focus pair (`_DAT_80089118` / `_DAT_80089120`) this follow
    /// camera left at the end of its previous tick. A mode-5 fixed shot
    /// eases its focus from here - retail's `FUN_801DB510` pins the focus
    /// onto the player (`0x801DB820`) only for the other modes, and a
    /// stationary mode-5 frame leaves it where it was.
    pub(super) focus_held: Option<[i32; 2]>,
    /// Vsyncs banked toward the next ease step: retail eases once a game
    /// pass (`FUN_801DB510`), the world ticks once a vsync.
    pub(super) ease_credit: i32,
    /// The world's credited-frame count the last follow pass ran on: a pass
    /// runs once per game frame, on the vsync the frame opens.
    pub(super) pass_credited: u64,
    /// The player moved on a vsync since the last ease step, so the next pass
    /// eases though the pass's own vsync stood still.
    pub(super) ease_moved: bool,
    /// The player's `(X, Z)` when the current game pass began.
    pub(super) pass_player: Option<[i32; 2]>,
    /// The follow switch `_DAT_8007B606` (byte): off, `FUN_801DB510` only
    /// pins the focus onto the player and neither composes nor eases
    /// (`0x801DB550`). New-game init stores `1` (SCUS `0x80034B60`, the
    /// `_DAT_8007B868 == 0` test, which is true on retail); its only other
    /// writers are the dev menu's CAMERA row (`0x801EAD38`, `0x801EA1C8`),
    /// which the port's dev menu carries as
    /// `legaia_engine_menus::dev_menu_host::DevMenuRow::Camera`.
    pub follow_enabled: bool,
    /// A focus pair (stored form) the next snap lands instead of the
    /// player's - [`Self::seat_focus_after_snap`].
    pub(super) seat_focus: Option<[i32; 2]>,
    /// An eye translation the next snap lands instead of the composed one
    /// - [`Self::seat_eye_after_snap`].
    pub(super) seat_eye: Option<[i32; 3]>,
    /// A pitch / yaw / `H` the next snap lands instead of the composed
    /// ones - [`Self::seat_angles_after_snap`].
    pub(super) seat_angles: Option<[i32; 3]>,
    /// A parameter block the next snap leaves loaded after composing from
    /// the tile's - [`Self::seat_block_after_snap`].
    pub(super) seat_block: Option<crate::camera_zone::CameraZoneConfig>,
    /// What the seat's snap landed ([`SeatHold`]), kept while the player
    /// stands on the seat.
    pub(super) seat_hold: Option<SeatHold>,
}

/// The seat's landed focus / eye, and the pose its snap composed there.
///
/// A seat lands a retail state's focus and eye over the snap because both
/// are follow-ease history the seat cannot replay. A later snap composing
/// the same target at the same spot re-lands them rather than undoing the
/// seat: the entry script's first pass runs on the ticks after the seat, and
/// a region selector arm that ends on `4C 39` (`town01` `P1[0]` `+0x1A4`)
/// snaps there, where retail ran it on the player's arrival, before the walk
/// that left the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SeatHold {
    pub(super) player: [i32; 3],
    pub(super) target: crate::camera_zone::CameraTarget,
    pub(super) focus: Option<[i32; 2]>,
    pub(super) eye: Option<[i32; 3]>,
    pub(super) angles: Option<[i32; 3]>,
}

impl Default for ZoneFollow {
    fn default() -> Self {
        Self {
            config: crate::camera_zone::CameraZoneConfig::BOOT,
            target: crate::camera_zone::CameraTarget::default(),
            loaded_record: None,
            attrs: crate::field_regions::RegionAttributes::DEFAULT_FILL,
            active: false,
            script_view: false,
            tile: None,
            prev_player: None,
            snap_pending: false,
            arrival: None,
            arrival_frame_owed: false,
            arrival_unclamped: false,
            reload_pending: true,
            ramp_seen: crate::register_ramp::CameraRegisterFile::DEFAULTS,
            prev_scripted: false,
            prev_timeline: false,
            spawn_pass_player: None,
            script_snapped: false,
            spawn_eased: false,
            pending: Vec::new(),
            pending_at: Vec::new(),
            view_window: {
                let (a, b, c, d) = legaia_engine_system::mode_entry_init::FIELD_DEFAULT_VIEW_WINDOW;
                [a, b, c, d]
            },
            shake_offset: [0, 0],
            shake_seed: 1,
            mover_shake_draws: None,
            player_shake_draws: None,
            script_eye_written: [false; 2],
            script_focus_written: [false; 2],
            block_at_player_tick: None,
            h_before_ease: None,
            focus_held: None,
            ease_credit: 0,
            pass_credited: 0,
            ease_moved: false,
            pass_player: None,
            follow_enabled: true,
            seat_focus: None,
            seat_eye: None,
            seat_angles: None,
            seat_block: None,
            seat_hold: None,
        }
    }
}

/// The arrival actor's starting `+0x54`: the MAN loader spawns it as
/// `FUN_801DE478(0xF)` (`0x8003B9B0`), which stores the mode argument there.
pub const ARRIVAL_COUNTDOWN: i16 = 0xF;

impl ZoneFollow {
    /// The player tick's shake step (`FUN_801D9D30`, or the copy at the
    /// follow ease's tail) on eye X / Y: the pair the world drew at the
    /// player tick when it lent one, else two live draws.
    /// An axis a script snap wrote this frame keeps the snap's value
    /// ([`Self::script_eye_written`]).
    pub(super) fn player_shake_step(&mut self, eye: &mut [i32; 2], amplitude: u32) {
        use legaia_engine_camera::battle_camera::{apply_shake, apply_shake_drawn};
        let snapped = *eye;
        match self.player_shake_draws.take() {
            Some(draws) => apply_shake_drawn(eye, &mut self.shake_offset, amplitude, draws),
            None => apply_shake(eye, &mut self.shake_offset, amplitude, &mut self.shake_seed),
        }
        for axis in 0..2 {
            if self.script_eye_written[axis] {
                eye[axis] = snapped[axis];
            }
        }
    }

    /// Whether a scene-entry arrival snap is still waiting to run.
    pub fn arrival_pending(&self) -> bool {
        self.arrival.is_some()
    }

    /// Load one 18-byte camera-region record into the block (the op-`0x45`
    /// LOAD arm, `FUN_801DBC20(operand + 1)`).
    pub fn load_record(&mut self, rec: &[u8; crate::field_regions::ZONE_RECORD_STRIDE]) {
        if let Some(w) = self.config.load_record(rec) {
            self.view_window = w.map(|b| b as i8);
        }
        self.loaded_record = Some(*rec);
        self.ramp_seen = crate::register_ramp::CameraRegisterFile::DEFAULTS;
    }

    /// Copy the composed target straight into the globals on the next tick
    /// instead of easing - `FUN_801DB8EC`'s snap, which the dev menu's
    /// `CAMERA` row runs when it switches the follow camera on
    /// (`0x801EA1E4`). Unlike [`Self::arm_arrival`] it keeps the tile and the
    /// latched region, so it re-frames without re-querying the zone.
    pub fn request_snap(&mut self) {
        self.snap_pending = true;
    }

    /// [`Self::arm_arrival`] over a given parameter block instead of the
    /// tile re-query: the snap composes from `config`. For a seat that
    /// carries a retail state's own block (`0x8007B607..0x8007B627`): the
    /// block holds whichever camera-region record a script or a walk-on
    /// loader last ran (`kor5` P2[0] / P2[1], the band at tile X 26 / 28),
    /// which is walk history a seat cannot replay.
    pub fn arm_arrival_over(&mut self, config: crate::camera_zone::CameraZoneConfig) {
        self.arm_arrival();
        self.config = config;
        self.loaded_record = None;
        self.ramp_seen = crate::register_ramp::CameraRegisterFile::DEFAULTS;
        self.reload_pending = false;
    }

    /// Leave `config` loaded once the next snap has composed from the tile
    /// re-query's block. For a seat on a retail state whose block was loaded
    /// after the camera last composed (a walk-on band's `0x45` LOAD the
    /// player arrived on and has not moved from: `kor5_field_card_boot`
    /// holds `kor5`'s band record, pitch `700` / `H` `400`, under the pose
    /// of the tile's own record, pitch `340` / `H` `448`). The pose is the
    /// previous block's, which the tile re-query reproduces; the block the
    /// next compose reads is the state's, so a script's `45 C0` hand-back
    /// (`kor5` `P2[3]` at `+0x13DB`) glides to the band's shot as retail's
    /// does.
    pub fn seat_block_after_snap(&mut self, config: crate::camera_zone::CameraZoneConfig) {
        self.seat_block = Some(config);
    }

    /// Land `focus` (stored form, X / Z negated) as the focus of the next
    /// snap, after its clamp. A debug-seat aid for pairing a retail save
    /// state whose focus is not on the player: retail's follow ease writes
    /// the focus only on a frame it runs and the player moved, so a state
    /// whose player was poked - or carried by a script while
    /// movement-locked - holds a focus the seat's snap would otherwise
    /// replace. The ease then leaves it until the player moves.
    pub fn seat_focus_after_snap(&mut self, focus: [i32; 2]) {
        self.seat_focus = Some(focus);
    }

    /// Land `eye` (the eye translation `0x800840B8/BC/C0`) as the eye of the
    /// next snap. A debug-seat aid like [`Self::seat_focus_after_snap`]: the
    /// follow ease steps the eye an eighth of its gap only on a frame the
    /// player moved (`FUN_801DB510`'s stationary test) and not at all while
    /// the player is movement-locked, so a retail state whose player stopped,
    /// or was taken by a talk, before the ease closed holds an eye short of
    /// the pose the seat's snap composes. The ease then carries on from it
    /// as retail's would, the next frame the player moves.
    pub fn seat_eye_after_snap(&mut self, eye: [i32; 3]) {
        self.seat_eye = Some(eye);
    }

    /// Land `[pitch, yaw, h]` (`_DAT_8007B790` / `_DAT_8007B792` /
    /// `_DAT_8007B6F4`) as the angles of the next snap. A debug-seat aid like
    /// [`Self::seat_eye_after_snap`]: the follow ease steps the three on the
    /// same moved-frame legs as the eye (`FUN_801DB510`'s descriptor list at
    /// `0x801F2798`), so a retail state whose player stopped mid-glide - a
    /// mode-1 / 2 yaw sweep the walk left short of its target - holds angles
    /// the snap would otherwise replace.
    pub fn seat_angles_after_snap(&mut self, angles: [i32; 3]) {
        self.seat_angles = Some(angles);
    }

    /// Arm an unconditional arrival snap: re-query the tile and copy the
    /// composed target into the globals on the next tick, whatever the
    /// player is doing. For a seat that stands the engine where a retail
    /// state stood (the retail-compare seat, `LEGAIA_SEAT`, the page's debug
    /// seat): the state's camera is follow history the seat cannot replay,
    /// and the snap is the seat's best stand-in. A MAN load's own arrival
    /// is [`Self::arm_scene_arrival`].
    pub fn arm_arrival(&mut self) {
        self.snap_pending = true;
        self.arrival = None;
        self.arrival_frame_owed = false;
        self.arrival_unclamped = false;
        self.reload_pending = true;
        self.tile = None;
        self.prev_player = None;
        self.active = false;
        self.focus_held = None;
    }

    /// Arm the scene-entry arrival: re-query the tile and snap the composed
    /// target in once the player is free.
    ///
    /// The snap is the arrival actor's (`FUN_801DBE9C`, spawned by the MAN
    /// load as `FUN_801DE478(0xF)`, so its `+0x54` countdown starts at
    /// [`ARRIVAL_COUNTDOWN`]), and its retail leg (`0x801DBFF8..0x801DC0A4`)
    /// is gated on the player: an unengaged player (`+0x10 & 0x80000` clear)
    /// is snapped on the actor's first tick, an engaged one only counts the
    /// countdown down a game pass at a time, and the actor retires at `-1`
    /// without snapping. A lock that lifts inside the window snaps on that
    /// pass. [`Camera::zone_follow_tick`] runs the gate.
    pub fn arm_scene_arrival(&mut self) {
        self.arm_arrival();
        self.snap_pending = false;
        self.arrival = Some(ARRIVAL_COUNTDOWN);
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            mode: CameraMode::Follow,
            follow_slot: 0,
            follow_distance: 200.0,
            follow_height: 80.0,
            eye: [0.0, 80.0, 200.0],
            look_at: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            manual_orbit: 0.0,
            manual_tilt: 0.0,
            manual_zoom: 1.0,
            render_yaw_bias: 0.0,
            distance: CameraDistance::Retail,
            motion_state: MotionState::default(),
            motion_target: MotionTarget::default(),
            globals: RetailCamGlobals::default(),
            mover: None,
            last_field_frame: 0,
            mover_first_step_waits: false,
            mover_walked: false,
            last_display_frame: 0,
            script_owns_focus: false,
            knob_blend: KNOB_BLEND_FULL,
            room: Default::default(),
            last_globals: RetailCamGlobals::default(),
            under_minigame: None,
            zone: ZoneFollow::default(),
            present: super::present::PresentLag::default(),
        }
    }
}

impl Camera {
    pub fn new() -> Self {
        Self::default()
    }

    /// Drain the world's pending field-VM events of camera variants and
    /// fold them into this camera. Non-camera events are restored to the
    /// world queue so engine layers that also consume them aren't shorted.
    /// Returns the number of camera events applied this frame.
    ///
    /// The op-`0x45` Configure slot→camera mapping mirrors the retail apply
    /// handler; the view build it feeds is `FUN_800172C0` (Euler kernel
    /// `FUN_80026988`).
    ///
    /// Put the mover in flight exactly `left` display frames short of its
    /// duration and re-derive the globals from it - a capture-alignment aid
    /// for the retail-compare image channel, not a game path. Retail's
    /// mover credits the adaptive frame-skip factor per logic tick
    /// (`t = min(t + DAT_1F800393, d)`), so the progress a glide has made at
    /// a given script phase is frame-skip history no replay reproduces; a
    /// retail state's own mover (`+0x9E - +0x9C`) says how much it had left.
    /// No-op with no glide in flight.
    ///
    /// REF: FUN_801DC0BC
    pub fn align_glide_frames_left(&mut self, left: i32) {
        if let Some(mv) = self.mover.as_mut() {
            mv.t = (mv.d - left).clamp(0, mv.d);
            mv.write_globals(&mut self.globals.0);
        }
    }

    /// Stand the glide in flight on a retail state's own pair block - a
    /// capture-alignment aid like [`Self::align_glide_frames_left`], not a
    /// game path. The mover's start pose is the live globals at the beat, so
    /// it holds how long everything before the beat took (`concnow`'s walks
    /// into `P2[13]`), and the state's `+0x90` block records it. Taken only
    /// when the block lands where the engine's own glide lands: a wrong
    /// endpoint is a wrong shot, and has to go on reading as one. Returns
    /// whether it took.
    ///
    /// REF: FUN_801DC0BC, FUN_801DD310 (the pair block)
    pub fn seat_glide_pairs(&mut self, pairs: &[(i32, i32); 10]) -> bool {
        let Some(mv) = self.mover.as_mut() else {
            return false;
        };
        if mv.pairs.iter().zip(pairs).any(|(a, b)| a.1 != b.1) {
            return false;
        }
        mv.pairs = *pairs;
        mv.write_globals(&mut self.globals.0);
        true
    }
}

impl Camera {
    /// One tick of the distance preset's way out under a held shot
    /// ([`Self::knob_blend`]): an eighth of what is left while the globals
    /// go on from where the last tick left them, all of it where they jump.
    ///
    /// Retail's camera stands near enough for a talk that stages its shot
    /// close to the follow pose to read as no cut at all (`rayman2`'s guard
    /// at the gate). From the `Far` preset the same beat threw the frame
    /// forward by the preset's whole scaling in one frame.
    ///
    /// The jump's limits are tighter than the smooth camera's
    /// (`present::is_cut`): a cut under those still reads as one, and easing
    /// the preset after it would add a zoom the script never made.
    pub(super) fn lead_preset_out(&mut self) {
        /// The least part of the preset still worth drawing.
        const LEAST: i32 = KNOB_BLEND_FULL / 64;
        let (was, now) = (&self.last_globals.0, &self.globals.0);
        let moved = |axis: usize| now[axis].wrapping_sub(was[axis]).wrapping_abs();
        let turned = |axis: usize| {
            let d = moved(axis) & 0xFFF;
            d.min(0x1000 - d)
        };
        let cut = (0..3).any(|a| turned(a) > 0x60)
            || (3..6).any(|a| moved(a) > 0x600)
            || (6..9).any(|a| moved(a) > 0x100)
            || moved(9) > 0x60;
        self.knob_blend = match self.knob_blend - (self.knob_blend + 7) / 8 {
            left if cut || left < LEAST => 0,
            left => left,
        };
    }

    /// The distance preset's depth scale as [`Self::knob_blend`] and the
    /// scene's room behind the lens ([`Self::preset_room`]) let it reach the
    /// follow frame, lerped from identity. At full reach it is the preset's; at the retail preset it is `1.0` whatever the blend.
    ///
    /// Only the preset blends. The orbit, the tilt and the wheel zoom are
    /// direct manipulation, and the d-pad compass turns with the orbit
    /// (`Self::compass_azimuth_units`): a drag made after the shot lets go
    /// must land at once.
    pub fn blended_distance_scale(&self) -> f32 {
        let b = self.knob_blend.clamp(0, KNOB_BLEND_FULL);
        let scale = self.distance.scale();
        if b == KNOB_BLEND_FULL && self.room.share >= 1.0 {
            return scale;
        }
        1.0 + (scale - 1.0) * self.room.share * (b as f32 / KNOB_BLEND_FULL as f32)
    }
}

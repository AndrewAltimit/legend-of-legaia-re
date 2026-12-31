//! Player field-locomotion state: run / slow / precise-movement gates, step deltas, ledge hop, vertical settle, wall probes and the per-tick movement cues.
//!
//! One subsystem's state, held as a unit on the composite [`World`].
//! Fields keep their retail provenance notes.

use super::*;

/// A wall a held free-angle press slid along: which press, to which side, and
/// where the wall last answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PreciseSlide {
    /// The cardinal the press resolved as (retail direction bit).
    pub cardinal: u16,
    /// The side the resolver's sweep picked (retail direction bit).
    pub side: u16,
    /// The player's `(x, z)` on the last frame the cardinal was blocked.
    pub at: (i16, i16),
}

/// One frame's run of the pad controller `FUN_801D01B0`, as the field
/// frame-cost model prices it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct CostWalk {
    /// The resolved direction bits; `0` when no direction drove the player.
    pub dirs: u16,
    /// The units the game frame walks on each held axis, two a sub-step,
    /// whether or not a wall refuses them.
    pub units: i32,
    /// Whether the player's position changed.
    pub moved: bool,
}

/// Player field-locomotion state: run / slow / precise-movement gates, step deltas, ledge hop, vertical settle, wall probes and the per-tick movement cues.
#[derive(Debug)]
pub struct FieldLocomotion {
    /// The **arrival facing** `_DAT_80073EFC`, in retail heading space
    /// (`0` = facing -Z; the player's `render_26` is this plus `0x800`).
    /// A door's op `0x3F` writes it from its `dir` byte through the compass
    /// table at `0x80073F04` (`0x801DEBAC`); the card load zeroes it
    /// (`FUN_8003AEB0`, `0x8003B778`), as does the new-game seed; the entry
    /// script's `4C 3A` copies it onto the player
    /// ([`crate::world::World::apply_arrival_facing`]).
    pub arrival_facing: i16,
    /// When set, field free-movement snaps the player's `world_y` to the
    /// per-scene terrain elevation each step via
    /// [`crate::world::World::sample_field_floor_height`] (the port of `FUN_80019278`).
    /// Off by default so the flat-Y locomotion oracles keep their constant
    /// `world_y`; enable it for terrain-following play. Only the pad
    /// locomotion path consults it - world-map walk keeps its own height
    /// model - and it no-ops harmlessly (height `0`) until a scene supplies a
    /// floor LUT + collision grid.
    pub follow_terrain_height: bool,
    /// The player's field idle/walk clip pair (PROT 0874 §1 locomotion
    /// bundle). Installed per scene by the host
    /// ([`crate::world::World::set_field_player_anim`]); the field tick advances it after
    /// the locomotion step and folds the output into the player actor's
    /// `pose_frame`, so hosts rebuild the posed mesh exactly like the battle
    /// animation path. `None` = static rest pose.
    pub player_anim: Option<legaia_engine_field::field_anim::FieldPlayerAnim>,
    /// When set, pad locomotion blocks a direction with retail's
    /// **three-probe leading-edge footprint** (`FIELD_WALL_PROBES`, the
    /// `DAT_801f2214` table `FUN_801cfe4c` walks) instead of a single
    /// candidate-centre test: the player rests ~47 units off a wall plane
    /// exactly like retail, instead of walking up to it. Off by default so
    /// the existing locomotion oracles (and BFS nav drivers, which keep the
    /// centre test regardless) are bit-identical; enable it for
    /// retail-faithful wall standoff. Validated against the wall-press
    /// captures by `parity/tests/field_collision_discriminator.rs`.
    pub leading_edge_wall_probes: bool,
    /// The walk-through-walls cheat (`PlayerCheat::WalkThroughWalls`): the
    /// pad step commits every axis whatever the collision grid, a body or a
    /// placed prop says. Props are still probed, so a door the player walks
    /// into still posts its touch. Off by default and never retail.
    pub walk_through_walls: bool,
    /// Accumulated walked amount the field walk-regen tick drains (retail
    /// `_DAT_801F2274`). [`crate::world::World::step_field_locomotion`] bumps it on every
    /// retail frame whose locomotion step actually committed;
    /// [`crate::world::World::tick_field_walk_regen`] consumes
    /// [`legaia_engine_field::walk_regen::WALK_REGEN_STEP_COST`] per regen tick. The drain
    /// is retail-pinned, the fill unit is the engine's - see
    /// [`crate::world::World::tick_field_walk_regen`].
    pub walk_regen_steps: i32,
    /// The **Incense window** (retail `_DAT_8007B600`), counted in walk-regen
    /// ticks: the pause Items Incense confirm tops it up by `0x40` (cap
    /// `0x100`, `legaia_engine_menu_runtime::field_menu_dispatch::apply_pause_items_outcome`), the
    /// walk-regen tick drains it by one, and the field region encounter roll
    /// skips while it is non-zero - on the field and on the overworld alike,
    /// since both run the field overlay's walk tick. On its zero edge retail
    /// installs the field-overlay record `0x801F2278` (kind byte `0x0B`) as
    /// the entry context `_DAT_8007B450` and spawns the submode driver
    /// (`0x801D0CEC..0x801D0D24`), which shows the wear-off notice
    /// ([`Self::incense_notice`]).
    pub walk_regen_window: i32,
    /// The Incense wear-off notice while it is up (`FUN_801F1E48` via the
    /// kind-`0x0B` entry context; see [`crate::incense_notice`]).
    pub incense_notice: Option<crate::incense_notice::IncenseNotice>,
    /// The odd unit of a vsync's walk speed, carried to the next vsync
    /// ([`crate::world::World::step_field_locomotion`]).
    pub(crate) step_carry: i32,
    /// The pad-rotation octant `gp+0x2D8` (`_DAT_8007B5F0`): how many
    /// eighth-turns the pad remapper `FUN_800467E8` rotates the held
    /// direction by. Retail's writers are field-VM op `4C 2x` and the tile
    /// board's walker, which also saves the incoming value on entry and
    /// restores it at teardown. The free-roaming field walk reads it under
    /// the retail follow view ([`Self::pad_octant_live`]) and derives its
    /// rotation from a turned camera instead
    /// ([`crate::world::World::field_pad_ring_rotation`]).
    pub(crate) pad_octant: u32,
    /// The host's retail follow view is up with nothing turning it, so the
    /// remap reads [`Self::pad_octant`] rather than the azimuth.
    pub(crate) pad_octant_live: bool,
    /// Camera azimuth (PSX 12-bit angle, `4096` = full turn) used to make
    /// d-pad locomotion camera-relative. Retail equivalent: the view
    /// direction `func_0x800467e8` remaps the held pad against. `0` maps
    /// "screen up" to world `+Z` (the default follow camera looking down
    /// `+Z`). Engines that orbit the camera write the current azimuth here
    /// each frame; the locomotion remap quantises it to the nearest 90°.
    pub camera_azimuth: u16,
    /// Precise-movement mode for pad locomotion. When set,
    /// [`crate::world::World::step_field_locomotion`] decodes the held direction
    /// **continuously** instead of through retail's 4/8-way quantisation:
    /// the camera azimuth is applied at full angular resolution (not
    /// snapped to the nearest 90°), key diagonals walk true 45° vectors at
    /// full speed, and an analog stick ([`legaia_engine_system::input::InputState::lstick`])
    /// passes its angle through untouched. Off in the `World` default - the
    /// default path stays bit-identical to the retail-faithful quantised
    /// remap, so replays, oracles and walk films are unaffected. The play
    /// hosts turn it on from `OptionsState::precise_movement`, which defaults
    /// on and which `--retail` / `pin_retail` force off.
    pub precise_movement: bool,
    /// Walk the player's legs while a script slides them (field-VM ops
    /// `0x37` / `0x41` / `0x47`, a cutscene's move). Retail binds no clip for
    /// those ops, so the standing clip plays on under the slide. Off in the
    /// `World` default, which is what the films and the retail comparisons
    /// run on; the play hosts turn it on from `OptionsState::script_walk`,
    /// which `--retail` / `pin_retail` force off. Read by
    /// [`crate::world::World::detect_field_actor_motion`].
    pub script_walk: bool,
    /// Field Move option: `false` = Walk, `true` = Run (retail config word
    /// `0x800846CC`, the pause menu's "Field Move" row - see
    /// [`legaia_engine_system::option_values::FieldMoveOpt`]). Hosts mirror their
    /// [`legaia_engine_menus::options::OptionsState`] onto this the way they mirror
    /// [`crate::world::FieldLocomotion::precise_movement`].
    ///
    /// This is the *default*, not the state: the run button INVERTS it, so
    /// with Run selected the button walks. See
    /// [`crate::world::World::field_run_active`].
    pub run_default: bool,
    /// `true` while the field run button is held this frame. Derived from the
    /// pad word inside [`crate::world::World::set_pad`], so no host wires it separately.
    ///
    /// Retail reads it as `pad_held & mask`, where the held-pad word is
    /// `_DAT_8007B850` and the mask is the config word `0x800846DC` - `0x48`
    /// = **Cross | R1** in the packed pad layout, seeded once by the new-game
    /// data-init `FUN_80034A6C` at `0x80034AB8` and written by nothing else
    /// on the disc, so retail's run button is not configurable. The port's
    /// mask is [`crate::world::FieldLocomotion::run_button_mask`], and it defaults to those two
    /// buttons. The XOR structure around the flag, in
    /// [`crate::world::World::field_run_active`], is pinned as well.
    pub(crate) run_button_held: bool,
    /// Which pad buttons count as "the run button" for
    /// [`crate::world::FieldLocomotion::run_button_held`].
    ///
    /// Defaults to
    /// [`FIELD_RUN_BUTTON_MASK_DEFAULT`](crate::world::config::FIELD_RUN_BUTTON_MASK_DEFAULT)
    /// = retail's `Cross | R1` plus **Square**, the port's historical
    /// binding, kept as an alternate. Assign
    /// [`FIELD_RUN_BUTTON_MASK_RETAIL`](crate::world::config::FIELD_RUN_BUTTON_MASK_RETAIL)
    /// for the retail button set exactly. Which *key* produces each of those
    /// buttons is the host's binding table
    /// (`legaia-engine config set --binding`), not this mask.
    pub(crate) run_button_mask: u16,
    /// Forced-slow override: selects base step
    /// [`crate::world::config::FIELD_BASE_STEP_FORCED_SLOW`] and **skips the
    /// run check entirely** - a forced walk cannot be run out of.
    ///
    /// Retail's arm reads `_DAT_8007B6A8`, which the port carries as
    /// [`legaia_engine_menus::party_state::PartyState::scene_save_allowed`] (set on the kingdom
    /// world maps) and [`crate::world::World::field_base_step`] tests
    /// directly; this flag forces the same arm on any scene, for tests and
    /// debug drivers.
    pub(crate) forced_slow: bool,
    /// The scene control byte `*0x801C6EA4 + 0x61`: `1` turns on the terrain
    /// slow tiles. Written by field-VM op `4C DF` (`0x801E303C`), cleared by the
    /// scene reset `FUN_8003A024` (`0x8003A0A8`).
    pub scene_ctrl_61: u8,
    /// The camera parameter block's mode byte `0x8007B607`, published by the
    /// host-owned follow camera; `None` with no camera composing (a headless
    /// run), which takes the common mode `4` arm of the walk's diagonal cut.
    pub camera_mode_byte: Option<u8>,
    /// The player's movement lock as the frame's walk gate read it, before
    /// the pad controller ran. Retail's field tick `FUN_801D1344` tests the
    /// engaged bit `+0x10 & 0x80000` once, at `0x801D1694..0x801D16C0`
    /// ahead of the pad controller (`jal 0x801D01B0` at `0x801D16F4`), and
    /// keeps the answer in `s3` for the follow ease's branch at
    /// `0x801D17DC`, so a touch the walk posts this frame (which raises the
    /// bit) does not stop this frame's ease. Refreshed at the top of every
    /// tick and again at the field walk gate.
    pub locked_at_walk_gate: bool,
    /// Scratchpad `0x1F800394 & 0x10000` as the player's field tick read it
    /// (`0x801D1704..0x801D1714`): the let-through that sends a locked,
    /// script-carried player through the focus pin. The tick runs ahead of
    /// the objects' record slices, so a record that drops the bit on the
    /// pass its last leg settled still sees the focus pinned onto the
    /// player that pass (`tower_field_walk`'s lift: the bit falls at vsync
    /// `215` with the focus already on the landing). Refreshed with
    /// [`Self::locked_at_walk_gate`].
    pub let_through_at_player_tick: bool,
    /// The screen-shake amplitude `_DAT_8007B630` as the player's field tick
    /// read it: its camera leg's shake step (`FUN_801D9D30`, or the copy at
    /// the follow ease's tail) runs ahead of the objects' record slices, so
    /// a record's `4C 84` that raises the amplitude draws nothing on its own
    /// pass from the player's step (`jouind` `P2[4]`'s retail film: the
    /// record raises it at vsync `806` and `rand()` first moves at `808`).
    /// Refreshed with [`Self::let_through_at_player_tick`].
    pub shake_amplitude_at_player_tick: u8,
    /// The script focus override `_DAT_8007B628` / `_DAT_8007B62A` as the
    /// player's field tick read it: its follow arm's edge clamp
    /// (`FUN_801DAA50` at `0x801D183C`) runs ahead of the record slices, so
    /// a `4C CF` a walk-on record stages in its first slice is not yet in
    /// that clamp. Refreshed with [`Self::let_through_at_player_tick`].
    pub script_focus_at_player_tick: [i16; 2],
    /// The two `rand()` values the player tick's shake step draws, taken at
    /// the tick's seat in the frame (ahead of the record slices and every
    /// object that draws after it) and handed to the camera, which runs
    /// after the world tick (`CameraWorld::take_player_shake_draws`).
    /// Drawn only on a frame-opening vsync with the amplitude up: `deroa`
    /// `P2[9]`'s retail film shows the pair a record's `4C 84` raises on the
    /// next frame, drawn ahead of that frame's other eighty-nine values.
    pub player_shake_draws: Option<[u32; 2]>,
    /// The camera mover's two `rand()` values, drawn at the mover's seat
    /// in the actor walk (after the record slices, ahead of the ambient
    /// parts) and lent to the camera (`CameraWorld::take_mover_shake_draws`).
    pub mover_shake_draws: Option<[u32; 2]>,
    /// Whether the camera left a mover standing after its last tick
    /// (`CameraWorld::set_camera_mover_live`).
    pub camera_mover_live: bool,
    /// How many axes that mover moves, for the frame's price.
    pub camera_mover_axes: Option<u32>,
    /// The player's `(x, y, z)` as the player's tick left it on the frame's
    /// camera leg (`0x801D17DC`): after the walk and the settle, before any
    /// record slice moves him. `None` on a vsync the tick did not run.
    pub player_pos_at_tick: Option<[i32; 3]>,
    /// The last two such places, the older first: where the follow camera's
    /// focus was pinned a pass ago, and where it is pinned now.
    pub(crate) player_pins: [Option<[i32; 3]>; 2],
    /// The player's `(x, z)` as the frame found him: where the party
    /// readout's routine compares him (`FUN_801D0D38`, `jal` at `0x801D1660`
    /// in the player's tick), ahead of the pad controller at `0x801D16F8` and
    /// of every record slice. `None` before the first field frame.
    pub player_pos_at_readout: Option<(i16, i16)>,
    /// Sub-step remainder carried between precise-movement frames, in world
    /// units per axis (|carry| < one collision step). Lets shallow movement
    /// angles accumulate distance across frames instead of rounding to
    /// zero. Only touched while [`crate::world::FieldLocomotion::precise_movement`] is active with a
    /// direction held; reset when input releases.
    pub(crate) precise_move_carry: (f32, f32),
    /// The display frame precise movement last walked on under the smooth
    /// walk, a vsync its remainder held the step back on included.
    pub(crate) precise_walk_at: Option<u64>,
    /// The wall slide a held free-angle press is rounding
    /// ([`crate::world::World::resolve_field_slide_press`]). Only touched
    /// while [`crate::world::FieldLocomotion::precise_movement`] is active with
    /// a direction held; dropped when input releases.
    pub(crate) precise_slide: Option<PreciseSlide>,
    /// The player's `+0x72` ramps: op `4C` nibble-4 sub-0 aimed at the player
    /// (`CC F8 40 lo hi tlo thi` with a non-zero tick count) installs a slot of
    /// retail's generic ramp pool (`FUN_8003C5F0`, kind 2, from the live
    /// `+0x72` to the operand) and `FUN_80036D80` lerps it each frame
    /// ([`crate::world::World::tick_player_scale_ramp`]). Only the player's
    /// slot lives here: it is the one `+0x72` both play hosts read
    /// ([`crate::world::World::player_render_scale`]). Cleared at scene entry
    /// with the rest of the pool (`FUN_8003CDA8`).
    pub(crate) player_scale_ramps: legaia_engine_motion_vm::ambient_motion::RampScheduler,
    /// The player's `+0x8E` height slot: what op `4C 42` / `4C D9` aimed at
    /// `0xF8` writes, and what the height arm mirrors into Y while the
    /// player's `+0x10` carries `0x20000000` (`B1 F8 1D` / `4C D9`).
    pub(crate) player_8e: i16,
    /// The player's `4C 42` / `4C 43` / `4C 44` tweens (`+0x8E`, `+0x24`,
    /// `+0x28`; `FUN_8003C5F0` kind 2), stepped by
    /// [`crate::world::World::tick_player_scale_ramp`].
    pub(crate) player_slot_ramps: legaia_engine_motion_vm::ambient_motion::RampScheduler,
    /// Last frame's field position for every actor the motion detector
    /// tracks - the player (from its [`crate::vm::ActorMoveState`]) and every
    /// entry of [`crate::world::FieldNpcState::positions`]. Rewritten each field tick by
    /// [`crate::world::World::detect_field_actor_motion`], which is the only reader.
    ///
    /// Cleared on scene entry alongside [`crate::world::FieldNpcState::positions`]: a
    /// stale entry across a scene change would read the warp itself as one
    /// enormous step and start every actor walking on the landing frame.
    ///
    /// Public only because `World` is built with functional-update syntax in
    /// integration tests, which requires every field to be visible; treat it
    /// as internal to the detector.
    pub(crate) motion_prev: std::collections::HashMap<u8, (i16, i16)>,
    /// Placement slots whose field position CHANGED during the frame just
    /// ticked - the source-agnostic "this actor is moving" signal.
    ///
    /// Recomputed every field tick by [`crate::world::World::detect_field_actor_motion`] by
    /// diffing live positions against [`crate::world::FieldLocomotion::motion_prev`], so it is
    /// true for a walk driven by the pad, by a nav step, by a motion-VM
    /// patrol leg, by a cutscene `MoveTo`, or by anything else that commits a
    /// position - the animation layer does not have to know which. That is
    /// the point: selecting the walk clip off the *mover* rather than off the
    /// *motion* is what made script-driven actors glide.
    ///
    /// The player's own bit is folded straight into
    /// [`legaia_engine_field::field_anim::FieldPlayerAnim::moved_this_frame`] rather than
    /// left here for a host to read.
    pub(crate) actor_moving: std::collections::HashSet<u8>,
    /// The post-remap direction bits of this tick's movement attempt
    /// (`0x1000`/`0x4000`/`0x2000`/`0x8000`; `0` when no direction is held).
    /// The walk-touch dispatch derives its leading probe points from it -
    /// retail's touch fires from the same forward probes that block the
    /// step, so contact must be tested ahead of the player, not at the
    /// player's feet.
    pub(crate) last_move_dir_bits: u16,
    /// The walk the pad controller ran on the frame's tick, as the frame-cost
    /// model prices it.
    pub(crate) cost_walk: CostWalk,
    /// Where this tick's last collision probe stood, per probe direction
    /// (`FIELD_ACTOR_PROBES` index): the position a 2-unit sub-step tested
    /// from before it moved. Retail posts a walk touch from those probes
    /// (`FUN_801CFE4C`'s `FUN_801CFC40` calls inside `FUN_801D01B0`), not
    /// from where the step ends, so the walk-touch dispatch takes its
    /// leading points from here ([`crate::world::World::check_field_walk_touch`]).
    pub(crate) walk_probe_from: [Option<(i16, i16)>; 4],
    /// The last **committed** locomotion sub-step direction, one entry per
    /// axis at retail's fixed magnitude 8 - the engine's stand-in for the
    /// retail global pair `0x8007BDE0` (X) / `0x8007BDE4` (Z).
    ///
    /// Retail writes these inside the locomotion controller `FUN_801d01b0`
    /// (`0x801d0550` clears the pair on a no-input frame; `0x801d07bc` and
    /// its per-axis siblings record `+-8` alongside each committed 2-unit
    /// sub-step). The magnitude is a fixed probe scale, **not** the frame
    /// speed: the ledge-hop probe multiplies it by 4 and samples at 2x and
    /// 3x that, i.e. 64 and 96 world units ahead - one and one-and-a-half
    /// collision sub-cells.
    ///
    /// A wall-blocked axis records `0`, so a hop is only ever attempted
    /// along an axis the walk actually moved on.
    pub step_delta: (i16, i16),
    /// Run the retail vertical settle (`FUN_801d1ba0`'s rate-clamped glide
    /// toward the floor) instead of leaving the actor's Y alone.
    ///
    /// Default **off** in a bare `World`, so the flat-Y locomotion oracles
    /// keep their constant Y; both play hosts raise it beside
    /// [`crate::world::FieldLocomotion::follow_terrain_height`]. That flag
    /// alone *snaps* Y to the sampled floor on each committed step. Retail
    /// glides at `delta_scalar * 12` units per frame instead, so a step onto
    /// a raised tier takes a few vsyncs and a tall drop several; set, the
    /// glide owns the footing and the step snap stands aside (the scene-entry
    /// seat still lands on the floor at once).
    ///
    /// The ledge-hop trigger is **not** gated on this - a hop is posted off
    /// the step delta whether or not the settle runs.
    pub vertical_settle: bool,
    /// The live floor-height ladder (`World::terrain.floor_height_lut`) as
    /// [`crate::world::World::step_field_vertical`] last saw it. Under the
    /// snap ([`Self::follow_terrain_height`]) a frame on which the ladder
    /// moved re-reads the floor under a standing player, since nothing else
    /// will: the snap otherwise runs only on a committed step, and retail's
    /// every-frame glide carries the player on a script-animated floor
    /// (`jouina`'s pulsing path) whether or not they walk.
    pub ladder_seen: [i16; 16],
    /// The ledge hop [`crate::world::World::try_field_ledge_hop`] posted this frame, if any
    /// (retail hands the same triple to `FUN_801d2404`). `None` on every
    /// frame that did not start a hop.
    pub ledge_hop: Option<FieldLedgeHop>,
    /// The player actor's `+0x8E` **inverted-Y latch** - retail's third
    /// height arm, and the one thing an eased move over the player publishes
    /// besides the position triple.
    ///
    /// `FUN_801DD4C4` stores `-Y` here on every frame of a move whose target
    /// carries [`EASE_TARGET_INVERT_Y`](legaia_engine_field::field_actor_timers::EASE_TARGET_INVERT_Y)
    /// (`0x801DD6A4..0x801DD6B8`: `lw v0,0x10(a2)` / `lui v1,0x2000` / `and` /
    /// `subu v0,zero,a1` / `sh v0,0x8e(a2)`). The consumer is the field-actor
    /// driver `FUN_8003BC08`, whose height arm tests the same flag **first**
    /// (`0x8003BC4C..0x8003BC64`) and writes `-(+0x8E)` into the actor's
    /// `+0x16` in place of the ground height its other two arms would sample -
    /// so the latch is not decoration, it is what stops the floor controllers
    /// dragging an airborne scripted move back down to the terrain.
    ///
    /// The engine's two height controllers are exactly those other two arms
    /// ([`crate::world::FieldLocomotion::vertical_settle`] is the glide, and
    /// [`crate::world::FieldLocomotion::follow_terrain_height`] the snap), so both read this and step
    /// aside while it is armed. `None` is the no-mirror case, which is every
    /// ordinary frame.
    ///
    /// Player-only, and that is a real limit rather than a simplification:
    /// retail's `+0x8E` is per-actor, but a scene NPC in this engine is a
    /// placement slot with an `(x, z)` pair and a scene-build Y from
    /// [`legaia_scene_formats::field_objects::Placement::world_y`] - it has no
    /// per-frame height controller for a mirror to override.
    pub(crate) eased_mirror_y: Option<i16>,
    /// Scripted player-move cues raised by cutscene-timeline `A2 F8
    /// <move_id>` ExecMove pokes, in emission order. The windowed host
    /// drains these each frame and queues the named clip as a one-shot on
    /// [`crate::world::FieldLocomotion::player_anim`] - the clip is scene-ANM-bundle record
    /// `move_id - 1`, the same `id - 1` record space the op-`0x4B` NPC cues
    /// use (live-pinned: the `town01` post-naming ExecMove 48/49 land the
    /// retail player anim pointer on scene records 47/48).
    pub player_move_cues: Vec<u8>,
    /// The player's `+0x62` and clip rate `+0x6A` as the last op of
    /// [`Self::player_move_cues`] found them: what its consumer call steps the
    /// clip under (`World::step_player_poked_scene_clip`).
    pub(crate) player_poke_word: Option<(u16, i16)>,
    /// The `rand()` an op `4C C0` aimed at the player drew for the phase of a
    /// scene clip the frame tail has yet to bind
    /// (`World::randomize_player_clip_phase`).
    pub(crate) player_phase_draw: Option<u32>,
    /// A script settled the player since the last motion detection
    /// (`World::settle_player_motion`).
    pub(crate) motion_settled: bool,
    /// End-latch length, in engine ticks, of every record of the loaded
    /// scene's own ANM bundle (retail `*(0x8007B888)`), indexed by record:
    /// [`legaia_engine_vm::actor_tick::clip_end_ticks`] of the record's frame count at
    /// its own step ([`legaia_engine_vm::actor_tick::clip_step`] - the gated records
    /// play slower). Seeded by [`legaia_engine_scene_host::scene_host::SceneHost::load_scene`]; read
    /// by the cutscene timeline to time the end latch of a scene-bank clip it
    /// pokes onto the player without a host-owned clip player. Empty when the
    /// scene carries no bundle; `0` for a record with no frames.
    pub scene_clip_ticks: Vec<u32>,
    /// `(frame count, blend gate, step divisor)` of every record of the same
    /// bundle - header `b`, `a` high-byte bit 0, `flag` low byte - indexed
    /// like [`Self::scene_clip_ticks`]: what the world binds an NPC's clip
    /// cursor from when a script pokes a scene-bank clip onto it
    /// (`World::bind_npc_scene_clip`).
    pub scene_clip_meta: Vec<(u16, bool, u8)>,
    /// `(frame count, blend gate, step divisor)` of every record of the
    /// party locomotion bundle (PROT 0874 section 1), indexed by record -
    /// the leader's bank strided by [`legaia_engine_field::field_player_clip::party_bank_slot`]'s
    /// base. Seeded by the scene host from the disc, so the end latch of a
    /// party-bank clip a script pokes onto the player is timed on every
    /// host, a headless one included. Empty with no bundle.
    pub party_clip_meta: Vec<(u16, bool, u8)>,
    /// The player's clip rate `actor+0x6A`: `8` from every frame the pad step
    /// runs (`FUN_801D01B0` stamps it), else what a cutscene's `CC F8 41`
    /// set (halved, floor `1`). The player's picked clip steps at it.
    pub player_clip_rate: i16,
    /// The clip base `_DAT_8007BDD8`: the 1-based slot inside the leader's
    /// seven-record locomotion bank the settle tail strides into the player's
    /// clip id. Written by the pad step (idle `2` / walk `1` / run `3`, or
    /// the scene sentinel `99`), the hop phase machine (`6` / `7` / `1`) and
    /// the walk-on dispatcher; seeded `2` on scene entry. See
    /// [`legaia_engine_field::field_player_clip`].
    pub clip_base: u16,
    /// [`Self::clip_base`] as the last system-channel reset found it, for an
    /// encounter the same pass rolls (`World::on_field_step`).
    pub(crate) clip_base_walked: u16,
    /// The player actor's clip id `+0x5C`, as the settle tail last stored it.
    /// The pad step writes a base only while it is positive.
    pub player_clip: i16,
    /// The player actor's party-bank bit `+0x10 & 0x01000000`
    /// ([`legaia_engine_field::field_player_clip::PARTY_BANK_FLAG`]): raised by
    /// every pad step that writes a base, dropped by the scene-sentinel pick.
    pub player_party_bank: bool,
    /// The clip override `_DAT_8007B6AC`: field-VM op `4C CE <value>`
    /// (`0x801E2A20..0x801E2A30`) stores its byte here, and scene entry
    /// zeroes it (SCUS `0x8003B6F0`, inside `FUN_8003AEB0`). While it is
    /// non-zero a party-flagged pick binds `base + override - 1` from the
    /// **scene** bank - the two disc users (`jagaroom`, `urudre1`) point the
    /// player's walk / idle / run at scene-bundle records this way.
    pub(crate) clip_override: u32,
    /// The model id a script re-staged the **player** onto: op `4C 50` aimed
    /// at `0xF8` (`CC F8 50 lo hi`, the `jagaroom` / `urudre1` costume swaps)
    /// stores its operand here, resolved like any `4C 50` operand - a scene
    /// bank id below `0xF0`, player bank `value - 0xF0` at or above it
    /// ([`crate::model_bank::resolve_model_id`]). `None` is the lead's own
    /// field mesh, which scene entry restores.
    pub player_live_model: Option<i16>,
    /// Raised when a script changes [`Self::player_live_model`] mid-scene, so
    /// a host rebuilds the player's rig; drained by
    /// [`crate::world::World::take_player_rig_change`]. Scene entry lowers it,
    /// because every host builds the rig afresh on entry anyway.
    pub(crate) player_rig_dirty: bool,
    /// The rig source ([`crate::world::World::player_rig_source`]) as of the
    /// last [`crate::world::World::take_player_rig_change`] drain or scene
    /// entry. The drain reports a change whenever the live source differs
    /// from it, so a roster op that changes the lead mid-scene rebuilds the
    /// rig the same way a `CC F8 50` does.
    pub(crate) player_rig_bound: Option<crate::world::PlayerRigSource>,
    /// The kind-0 warp's globals `_DAT_8007B6B0` (timer), `_DAT_8007B6B4`
    /// (post-warp pad hold) and the destination pair - see
    /// [`legaia_engine_field::field_warp_tile`].
    pub(crate) warp: legaia_engine_field::field_warp_tile::WarpTimer,
    /// Tuning of the action-movement enhancement
    /// ([`crate::world::WorldToggles::action_movement`]); the kernel's
    /// default until a mode or a host writes its own.
    pub action_params: legaia_engine_field::action_movement::ActionParams,
    /// The action model's body while it drives the player (`None` until
    /// the first frame it does, and again once it hands the player back).
    pub(crate) action_body: Option<legaia_engine_field::action_movement::ActionBody>,
    /// The action model's last step, for the hosts and tests.
    pub(crate) action_last: Option<legaia_engine_field::action_movement::ActionStep>,
    /// Whether this frame's player step ran the action model; the settle
    /// that follows stands aside for it.
    pub(crate) action_drove: bool,
}

impl FieldLocomotion {
    pub fn new() -> Self {
        Self {
            follow_terrain_height: false,
            player_anim: None,
            leading_edge_wall_probes: false,
            walk_through_walls: false,
            walk_regen_steps: 0,
            walk_regen_window: 0,
            incense_notice: None,
            pad_octant: 0,
            pad_octant_live: false,
            step_carry: 0,
            camera_azimuth: 0,
            precise_movement: false,
            script_walk: false,
            run_default: false,
            run_button_held: false,
            run_button_mask: crate::world::config::FIELD_RUN_BUTTON_MASK_DEFAULT,
            forced_slow: false,
            scene_ctrl_61: 0,
            camera_mode_byte: None,
            locked_at_walk_gate: false,
            let_through_at_player_tick: false,
            shake_amplitude_at_player_tick: 0,
            script_focus_at_player_tick: [0; 2],
            player_shake_draws: None,
            mover_shake_draws: None,
            camera_mover_live: false,
            camera_mover_axes: None,
            player_pos_at_tick: None,
            player_pins: [None; 2],
            player_pos_at_readout: None,
            precise_move_carry: (0.0, 0.0),
            precise_walk_at: None,
            precise_slide: None,
            player_scale_ramps: legaia_engine_motion_vm::ambient_motion::RampScheduler::new(),
            player_8e: 0,
            player_slot_ramps: legaia_engine_motion_vm::ambient_motion::RampScheduler::new(),
            motion_prev: std::collections::HashMap::new(),
            actor_moving: std::collections::HashSet::new(),
            last_move_dir_bits: 0,
            cost_walk: CostWalk::default(),
            walk_probe_from: [None; 4],
            step_delta: (0, 0),
            vertical_settle: false,
            ladder_seen: [0; 16],
            ledge_hop: None,
            eased_mirror_y: None,
            player_move_cues: Vec::new(),
            player_poke_word: None,
            player_phase_draw: None,
            motion_settled: false,
            scene_clip_ticks: Vec::new(),
            scene_clip_meta: Vec::new(),
            party_clip_meta: Vec::new(),
            player_clip_rate: legaia_engine_field::field_anim::CLIP_RATE as i16,
            clip_base: legaia_engine_field::field_player_clip::BASE_IDLE,
            clip_base_walked: legaia_engine_field::field_player_clip::BASE_IDLE,
            player_clip: legaia_engine_field::field_player_clip::BASE_IDLE as i16,
            player_party_bank: true,
            clip_override: 0,
            player_live_model: None,
            player_rig_dirty: false,
            player_rig_bound: None,
            warp: legaia_engine_field::field_warp_tile::WarpTimer::default(),
            arrival_facing: 0,
            action_params: legaia_engine_field::action_movement::ActionParams::default(),
            action_body: None,
            action_last: None,
            action_drove: false,
        }
    }
}

impl Default for FieldLocomotion {
    fn default() -> Self {
        Self::new()
    }
}

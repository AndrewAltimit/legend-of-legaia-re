//! Auxiliary world data types (requests, markers, sprites, actors, configs,
//! camera/return state) extracted verbatim from `world.rs`.

use super::*;

/// One queued fade request. Move-VM ext sub-op 0x3C writes either an
/// immediate fade (`ticks == 0`) or a ramp (`ticks > 0`) - engines drain
/// `pending_fade` each frame to drive the screen overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadeRequest {
    pub rgb: [u8; 3],
    pub ticks: u16,
}

/// One placed field prop's collision state - the engine's row for the
/// **actor-collision arms** of retail's movement probe (`FUN_801CFC40`) and
/// the collision candidate list it feeds (`FUN_801CF754`).
///
/// A retail placed object is an actor whose contact box both **blocks** the
/// player's 2-unit step and **posts the touch** that resumes its parked
/// script; the flag word `+0x10` classes it:
///
/// - default (no class bits): static arm - box ±80 around
///   [`Self::center`] (the record-derived footprint centre), contact result
///   bit `4`, auto-posted on body contact (doors);
/// - `+0x10 & 0x40020000` ([`Self::interact`]): result bit `1` - still
///   blocks, but only the button-gated facing probe posts it (cupboards,
///   `31 1E` in the spawn prologue);
/// - `+0x10 & 0x1020000` ([`Self::moving_box`]): the box anchors at
///   [`Self::live`] with the moving-actor extents (±40);
/// - `+0x10 & 3` ([`Self::solid`] = false): exempt - `FUN_801CF754` /
///   `FUN_801CF9F4` skip the actor entirely. The door's touch pass sets bit
///   `0` (`31 00`) as the swing starts, which is when a door stops blocking.
// REF: FUN_801CFC40, FUN_801CF754, FUN_801CF9F4
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldPropCollider {
    /// Footprint-anchor tile of the placement (the [`crate::world::FieldPropState::bank`]
    /// key), when the placement is bound; `None` for unbound (window-sweep)
    /// placements.
    pub anchor: Option<(u8, u8)>,
    /// Static-arm contact-box centre (`collider_x`/`collider_z`).
    pub center: (i32, i32),
    /// Live actor position (the placement's spawn world position) - the
    /// moving-arm anchor.
    pub live: (i32, i32),
    /// `+0x10 & 0x1020000`: moving-arm box (±40 at [`Self::live`]).
    pub moving_box: bool,
    /// `+0x10 & 0x40020000`: interact-gated class (contact result bit `1`,
    /// never auto-posted).
    pub interact: bool,
    /// Clear once `+0x10 & 3` is set: the prop no longer blocks nor touches.
    pub solid: bool,
}

/// What a press of the action button posts its touch on
/// ([`World::field_interact_target`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldInteractTarget {
    /// A partition-1 placement of the talk family: the slot whose
    /// conversation runs, and the position of the actor the probe point
    /// landed in (a talk proxy's own, not its speaker's).
    Placement { slot: u8, at: (i16, i16) },
    /// A placed object, by its footprint anchor: its bind record runs.
    Object((u8, u8)),
    /// A placed object with no record bound: the post runs nothing, and
    /// nothing else answers the press.
    Unbound,
}

/// The actor the button probe's link holds ([`World::field_interact_link`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldInteractLink {
    /// As [`FieldInteractTarget::Placement`].
    Placement { slot: u8, at: (i16, i16) },
    /// A placed object, by its index among the scene's colliders.
    Object(usize),
}

/// A **live** ledge hop: the argument triple retail builds on the stack for
/// `FUN_801d2404`, plus the two clips the two helper actors that call spawns
/// carry between frames.
///
/// Retail keeps this state on a pair of pool actors - the arc helper
/// (template `0x801F227C`, ticked by `FUN_801d5c08`, which evaluates the
/// Bezier and writes the player's transform) and the paired helper (template
/// `0x801F2294`, ticked by `FUN_801d2298`, which runs the phase / SFX /
/// movement-lock machine). `engine-core` has no actor pool, so the two clips
/// live here instead and [`World::step_field_vertical`] ticks them; the
/// record is reaped the frame after [`Self::finished`] goes true, which is
/// what makes the landing cue observable.
// REF: FUN_801d1878, FUN_801d2404, FUN_801d5c08, FUN_801d2298
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldLedgeHop {
    /// Landing X - three step-deltas ahead (`x + 3 * dx * 4`).
    pub target_x: i16,
    /// Landing height, sampled by the floor sampler at one step-delta ahead
    /// (retail stashes it in the scratch half-word `0x8007BDE2`).
    pub target_y: i16,
    /// Landing Z - three step-deltas ahead (`z + 3 * dz * 4`).
    pub target_z: i16,
    /// Retail's hop-class selector, which doubles as the arc's apex height in
    /// world units. `0x18` when the floor ahead is more than `0x60` units
    /// **above** the actor - a step **up**, which needs the taller arc to
    /// clear the lip - and `0x10` when it is at least `0x61` units **below**,
    /// a drop. World Y grows downward, so the class the larger *numeric*
    /// rise selects is the one that goes down.
    pub kind: u16,
    /// The arc helper's clip: `+0x14`/`+0x24`/`+0x3C` endpoints and control
    /// point, plus the `+0x9C` cursor and `+0x9E` step.
    pub arc: legaia_engine_vm::field_ledge_hop_arc::HopArc,
    /// The paired helper's `+0x9C` / `+0x9E`, the phase machine's cursor.
    pub phase: legaia_engine_vm::field_ledge_hop_arc::HopSession,
    /// The arc reached `0x1000` and snapped the player to the landing point.
    /// The phase machine keeps running (and the movement lock keeps holding)
    /// for six more frames after this.
    pub landed: bool,
    /// The phase machine hit `extent + 6`: the movement lock is released and
    /// the record is reaped on the next tick.
    pub finished: bool,
    /// The `FUN_80035B50` cue this tick fired, if any - take-off `0x2A` or
    /// landing `0x29`. Neither host routes it to audio yet.
    pub sfx: Option<u8>,
}

impl FieldLedgeHop {
    /// `true` for the upward class - the floor ahead is above the actor, so
    /// retail selects the taller `0x18` apex.
    pub fn is_up(&self) -> bool {
        self.kind == 0x18
    }
}

/// One live eased-move record - the engine's seat for a retail
/// `0x801F2840` pool actor, which is a clock plus a back-link to the actor
/// it drives.
///
/// The kernel is [`legaia_engine_field::field_actor_timers::EasedMove`]
/// (`FUN_801DD4C4`); what the engine adds is retail's `+0x90` back-link,
/// resolved at spawn to whichever of the two things the field host can
/// address: the player's pool slot, or an NPC placement in
/// `World::npcs.positions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldEasedMove {
    /// The `+0x90` target.
    pub target: EasedMoveTarget,
    /// `+0x10` of that target, as read at spawn - only the
    /// `0x2000_0000` inverted-Y bit is consulted.
    pub target_flags: u32,
    /// The clock + endpoint triples.
    pub ease: legaia_engine_field::field_actor_timers::EasedMove,
}

/// Which actor an eased move writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EasedMoveTarget {
    /// The party leader's pool slot (`World::player_actor_slot`).
    Player,
    /// A scene NPC placement, keyed the way `World::npcs.positions` is.
    Placement(u8),
}

/// One live **reflection pair** - the engine's form of the controller actor
/// `FUN_801E573C` seats, hung off the pool slot that carries
/// [`ActorHandler::Reflection`](legaia_engine_field::actor_handler::ActorHandler::Reflection).
///
/// The two ends are not interchangeable. Retail's tick reads `+0x94` (and
/// gates the whole frame on *its* tile position) and writes `+0x90`; the
/// `4C 86` arm hands the spawner the executing script's own context as
/// `+0x90` and the actor named by the instruction's last operand byte as
/// `+0x94`. So a script installs **itself** as the mirror image of the actor
/// it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReflectionLink {
    /// `+0x90` - the end the tick writes: the installing script's actor.
    pub destination: EasedMoveTarget,
    /// `+0x94` - the end the tick reads, and whose tile position decides
    /// whether the mirror tracks this frame.
    pub source: EasedMoveTarget,
    /// `+0x80 .. +0x8A` - the mirror line and the tracking rect, as the
    /// spawner laid them out.
    pub controller: legaia_engine_field::field_actor_reflect::ReflectController,
}

/// Render-agnostic snapshot of one live effect-pool master slot, produced by
/// [`World::active_effect_markers`] - one entry per effect (effect origin +
/// age). [`World::active_effect_sprites`] is the richer per-child billboard
/// view the textured-quad render path uses; this coarse marker remains for
/// hosts/tests that only need effect positions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectMarker {
    /// Effect origin in world units (the pool stores 8.8 fixed-point; this
    /// is the integer-unit position the renderer's MVP consumes).
    pub world_pos: [f32; 3],
    /// 12-bit spawn angle (`master.angle`), passed through for hosts that
    /// orient the effect.
    pub angle: u16,
    /// Lifetime fraction in `0.0..=1.0` (0 = just spawned, 1 = about to
    /// retire). Hosts fade the marker out as this approaches 1.
    pub age01: f32,
}

/// Render-agnostic snapshot of one live effect **child sprite**, produced by
/// [`World::active_effect_sprites`] straight off the pool's live child slots
/// (`Pool::child_billboards`, the `FUN_801E0088` pass-2 port): a camera-facing
/// quad at the child's integrated world position, sized by the sprite-atlas
/// entry × the pool sprite scale, sampling VRAM at the current animation
/// frame's atlas `(u, v)` / `tpage` / `clut`, with the retail brightness
/// envelope and random UV-mirror corner order.
///
/// The texel-source VRAM upload for battle effects is not yet pinned (see
/// `docs/formats/effect.md`), so a host that samples VRAM here will draw the
/// faithful geometry/animation with whatever is resident; the `page`/`clut`/
/// `uv` carry the real coordinates so textures appear once that upload lands.
///
/// REF: FUN_801E0088
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectSprite {
    /// The pool child this sprite draws (`ChildBillboard::slot`), `None`
    /// for a sprite no pool child made: the smooth battle camera's handle.
    pub slot: Option<u16>,
    /// Child world position in world units (the pool's 16.8 coordinates
    /// `>> 8`, exactly as the retail projection input truncates).
    pub world_pos: [f32; 3],
    /// Billboard half-extents in retail view units - the pass-2 sizing
    /// `atlas w/h * sprite_scale >> 8` (x10 the texel size at the retail
    /// `0xA00` scale), which the projector adds either side of the centre.
    /// Hosts size the quad through
    /// `legaia_render_kernels::effect_billboard::world_half_extents`.
    pub size: [f32; 2],
    /// Top-left source texel within the texture page (atlas `u`, `v`).
    pub uv: [u16; 2],
    /// Source rectangle size in texels (atlas `w`, `h`).
    pub uv_size: [u16; 2],
    /// PSX `tpage` descriptor (texture-page base + colour mode).
    pub page: u16,
    /// CLUT (CBA) id.
    pub clut: u16,
    /// Brightness modulation `0..=0x80` from the retail ramp-in / ramp-out
    /// envelope (`0x80` = neutral). Hosts write it as `r = g = b`.
    pub brightness: u8,
    /// Horizontal texel-corner swap (the random UV mirror, bit 0 clear).
    pub flip_h: bool,
    /// Vertical texel-corner swap (mirror bit 1 clear).
    pub flip_v: bool,
    /// Animation fraction `0.0..=1.0` (`frame_cursor / frame_count`) - a
    /// render aid for outline fades; the faithful fade is `brightness`.
    pub age01: f32,
}

impl EffectSprite {
    /// The TSB vertex word every corner of this sprite's quad carries: the
    /// atlas page byte with the port's prim semi-transparency enable (bit 15,
    /// [`legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT`]) forced on.
    ///
    /// The enable is unconditional because retail's is: every effect child
    /// goes out as prim code `0x2E`, a flat textured quad with the GP0
    /// command's semi-transparency bit set, and nothing in the atlas entry
    /// carries it - the page is one byte, so a host that pushes it verbatim
    /// draws the whole effect system opaque (the battle's hit dust as dark
    /// solid puffs on the floor, where retail's ABR-3 `B + F/4` at the
    /// envelope's low brightness is a faint haze). Every host builds its
    /// billboards through this one word.
    ///
    /// REF: FUN_801E0088
    pub fn packet_tsb(&self) -> u16 {
        effect_sprite_tsb(self.page)
    }
}

/// [`EffectSprite::packet_tsb`] for a bare page byte, tagged `FT4`
/// ([`legaia_tmd::mesh::TSB_FLAT_QUAD_BIT`]).
pub fn effect_sprite_tsb(page: u16) -> u16 {
    legaia_tmd::mesh::pack_tsb_semi(page, true) | legaia_tmd::mesh::TSB_FLAT_QUAD_BIT
}

/// One dev-spawned synthetic effect ([`World::spawn_debug_effect`] /
/// [`World::spawn_debug_effect_model`]) - an engine-side visualization aid,
/// **not** a retail pool slot. Lives outside the effect pool so the faithful
/// walker never sees it; [`World::tick_effects`] ages it over a fixed budget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DebugEffect {
    /// Effect origin in world units.
    pub world_pos: [f32; 3],
    /// Index into [`World::global_tmd_pool`] for the model-driven debug
    /// effects (`None` for the plain marker spawn).
    pub model_index: Option<usize>,
    /// Frames elapsed since the spawn.
    pub age_frames: u32,
}

/// Render-agnostic snapshot of one live effect's **3D model** (`etmd.dat`),
/// produced by [`World::active_effect_models`]. This is the other effect
/// render path alongside [`EffectSprite`]'s 2D billboards: spell effects like
/// *Tail Fire* are small Gouraud-shaded `etmd` meshes textured by `etim`
/// (pinned pixel-exact against a live battle VRAM capture - see
/// `docs/formats/effect.md`), not billboards.
///
/// The host resolves `tmd_index` through its global TMD pool
/// ([`World::global_tmd`]), builds a VRAM mesh, and draws it at `world_pos`
/// (the `etim` texels are already resident in scene VRAM). The retail
/// effect-id -> model selection is driven by the move/art VM and not yet
/// decoded, so the only producer today is the model-spawn helper
/// ([`World::spawn_debug_effect_model`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectModel {
    /// Index into [`World::global_tmd_pool`] (the `etmd.dat` head) for this
    /// effect's mesh.
    pub tmd_index: usize,
    /// Effect origin in world units (the pool stores 8.8 fixed-point).
    pub world_pos: [f32; 3],
    /// 12-bit spawn angle (`master.angle`).
    pub angle: u16,
    /// Lifetime fraction `0.0..=1.0` (0 = just spawned, 1 = about to retire).
    pub age01: f32,
}

/// One sprite frame on a sprite sheet. Equivalent in shape to
/// `legaia_engine_ui::SpriteRequest` but lives in engine-core (which
/// can't depend on the wgpu-bound render crate). Engine binaries
/// translate one-to-one when handing the per-frame sprite list to the
/// renderer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteFrame {
    /// Atlas source rect (`x`, `y`, `w`, `h`) in atlas texels.
    pub atlas_src: (u32, u32, u32, u32),
    /// Tint multiplied with the sampled atlas texel.
    pub tint: [f32; 4],
    /// World-y offset (pixels) added to the actor's screen-space y when
    /// the renderer projects [`Actor::move_state`] coords. `0` for ground-
    /// level sprites.
    pub anchor_y: i16,
}

impl Default for SpriteFrame {
    fn default() -> Self {
        Self {
            atlas_src: (0, 0, 0, 0),
            tint: [1.0; 4],
            anchor_y: 0,
        }
    }
}

/// Per-actor sprite request emitted by [`World::collect_sprite_requests`].
/// Engine binaries map this 1:1 to `legaia_engine_ui::SpriteRequest`
/// for the wgpu sprite-batch upload.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActorSpriteRequest {
    /// Index in [`World::actors`] this request came from.
    pub actor_slot: u8,
    /// Top-left in screen-space pixels (the engine projects
    /// [`Actor::move_state`] world coords through its camera before
    /// emitting; this is the post-projection result).
    pub world_x: i32,
    pub world_y: i32,
    pub atlas_src: (u32, u32, u32, u32),
    pub tint: [f32; 4],
}

/// One entry of an actor's battle **pose-history ring** (see
/// [`Actor::battle_pose_history`]): the posed frame + world position the
/// actor rendered with on that frame, and whether the frame is
/// ghost-eligible under the retail ring-id gate
/// ([`legaia_engine_battle::battle_afterimage::GHOST_RING_ID_MIN`] - party: the committed
/// clip slot is `0x11`, the Super / Miracle SpecialStarter dash; monster:
/// any non-idle clip tag).
#[derive(Debug, Clone)]
pub struct BattleGhostFrame {
    /// The pose the actor rendered with (the `pose_frame` of that tick).
    pub pose: PoseFrame,
    /// World position that frame (retail ring `actor[+0x4C + i*8]`).
    pub pos: [i32; 3],
    /// Retail ring-id gate result for this frame.
    pub ghost_eligible: bool,
    /// The committed clip's attach-key / identity byte that frame
    /// (`MonsterAnimation::attach_key`, entry `+0x77`; `0` = idle / no
    /// entry header). The weapon-trail sweep samples the ring at even
    /// depths and stops where this stops matching the live clip - the
    /// engine equivalent of retail's cursor-underflow stop
    /// (`FUN_80048310` rewinds within the current clip only).
    pub clip_key: u8,
    /// The playing entry's variant-swap tail that frame (retail's `+0x234`
    /// entry ring) and its whole-keyframe cursor (the `+0x17A` ring): the
    /// arguments the after-image walk `FUN_80049348` re-runs the mesh-variant
    /// swap `FUN_8004CCD4` with for this frame's ghost.
    pub variant_track: legaia_actor_formats::monster_archive::VariantTrack,
    pub frame: i16,
    /// The playing entry's clip-morph lanes that frame, each with its weight
    /// at that frame's cursor (`(lane, weight)`, lane 1-based, zero weights
    /// left out): the walk draws a ghost through `FUN_80048A08` with the
    /// node's entry `+0x4C` and cursor `+0x68` swapped to the ring's, and the
    /// draw's blend `FUN_800495C8` reads both, so a ghost wears the morph of
    /// its own frame ([`crate::world::World::battle_ghost_morphed_tmd`]).
    pub morphs: Vec<(u32, i16)>,
    /// Set on a cursor past the clip's last keyframe, whose pose a ghost
    /// decodes again ([`crate::world::World::battle_ghost_pose`]).
    pub last_key: Option<legaia_engine_battle::battle_anim::LastKey>,
    /// Set on a cursor between two frames, which a ghost past the clip's loop
    /// window decodes again ([`crate::world::World::battle_ghost_pose`]).
    pub ring_cursor: Option<legaia_engine_battle::battle_anim::RingCursor>,
}

/// One planned weapon-trail draw, resolved by
/// `legaia_engine_world_views::battle_draws::battle_weapon_trail_draws`: the ring-sampled sweep of an
/// actor's three trail control points (the weapon bone chain
/// `base_part..base_part+3` of its trigger row -
/// `legaia_render_kernels::battle_trail`), in actor-local space, newest step
/// first, consecutive steps two frames apart. Hosts transform the points
/// with the same model matrix the live body draws with, project them into
/// the 320x240 stage, and hand the projected sweep to
/// `legaia_render_kernels::battle_trail::weapon_trail_prims`.
#[derive(Debug, Clone)]
pub struct BattleWeaponTrailDraw {
    pub actor_slot: u8,
    /// `steps[k][i]` = local-space position of control point `i` at sweep
    /// step `k`.
    pub steps: Vec<[[i16; 3]; legaia_render_kernels::battle_trail::TRAIL_POINTS]>,
    /// Trail tint (the trigger row's RGB).
    pub rgb: [u8; 3],
    /// The scratch's step 2 as an earlier sweep left it
    /// (`BattleState::trail_scratch`), for a two-step sweep: the far edge of
    /// its second lead band.
    pub stale: Option<[[i16; 3]; legaia_render_kernels::battle_trail::TRAIL_POINTS]>,
}

/// One planned after-image ghost draw, resolved by
/// `legaia_engine_world_views::battle_draws::battle_ghost_draws`: draw `actor_slot`'s mesh posed with
/// `pose` at `pos`, flat-coloured `color`, additive semi-transparent,
/// behind the live body.
#[derive(Debug, Clone)]
pub struct BattleGhostDraw {
    pub actor_slot: u8,
    pub pos: [i32; 3],
    pub pose: PoseFrame,
    pub color: [u8; 3],
    /// The objects this ghost draws, indexed by TMD object: the model table
    /// after the walk's re-run of the mesh-variant swap for the ghost's own
    /// frame. `None` draws every object (a seat with no model table).
    pub drawn: Option<Vec<bool>>,
    /// A monster ghost's channel count: its historical stream's part count,
    /// drawn over the registration identity table
    /// ([`Self::drawn_objects`]). `None` for a seat with a model table.
    pub monster_parts: Option<u8>,
    /// The ghost frame's clip-morph lanes ([`BattleGhostFrame::morphs`]).
    pub morphs: Vec<(u32, i16)>,
    /// The body's shatter this frame ([`crate::world::World::battle_actor_shatter`]):
    /// the walk re-draws through the node, whose `+0x7A` the ghost keeps, so
    /// a shattering body's ghosts break up with it (`FUN_80048A08` routes
    /// every object to `FUN_80029888` while `+0x7A` is non-zero,
    /// `0x80048EE0..0x80048FC4`). That renderer takes the ghost word's mode
    /// byte itself (ABE from bit `0x80`, ABR from its low bits,
    /// `0x80029A84..0x80029AB0`), so the shards stay additive. `None` while
    /// the body is whole.
    pub shatter: Option<legaia_render_kernels::shatter::ShatterInput>,
}

/// What a field clone is drawn at ([`Actor::clone_pose`]).
#[derive(Debug, Clone, Default)]
pub struct ClonePose {
    /// Each bone's `(T, R)`, as `FieldClipPlayer::pose_at_cursor_into` gives it;
    /// empty for a source that plays no clip.
    pub bones: Vec<([i16; 3], [i16; 3])>,
    /// Where it stands: the source's own position and angles at the copy
    /// (`+0x14..+0x1B`, `+0x24..+0x2B`), at render scale one (the allocator's
    /// `+0x72 = 0x1000`, `0x80020F2C`). `None` for a clone of the player,
    /// which no site on the disc takes.
    pub at: Option<super::NpcDrawPose>,
    /// The clip cursor the pose was read at (`+0x68`).
    pub cursor: u32,
    /// The source's clip was named in the spawning slice and binds at the
    /// tick's cue drain (`World::pose_clones_awaiting`): whether the cursor
    /// above is that clip's already.
    pub cue: Option<bool>,
    /// The display frame it was spawned on.
    pub display_frame: u64,
    /// The spawn's serial, the clones' order on their list.
    pub serial: u32,
}

/// Per-actor record held by the world. Composes the per-VM state structs.
///
/// Each VM's `Host` trait reads/writes only the slice it owns, so the per-VM
/// state structs don't need to know about each other. The world coalesces
/// world-XYZ to keep rendering / collision queries on one source of truth.
#[derive(Debug, Clone, Default)]
pub struct Actor {
    /// `true` if this slot is in use. Empty slots are skipped by every VM
    /// dispatcher.
    pub active: bool,

    /// A pool actor allocated while a spawned record context's slice ran: its
    /// retail node links at the tail of list `0` (`FUN_80020454`), behind the
    /// record's. While one lives, the actor-list walk has a node past the
    /// record ([`crate::world::World::glide_armed_after_walk`]).
    pub spawned_after_records: bool,

    /// The world tick ([`crate::world::World::frame`]) the actor was seated
    /// on. A node a record links during its own slice lands behind a record
    /// the walk has already read the next pointer of (`FUN_8002519C`,
    /// `0x800251D8`), so it carries the walk on only from the next frame.
    pub spawn_tick: u64,

    /// `+0x0C` - the actor's **per-frame handler**. Retail's actor identity:
    /// the allocator `FUN_80020DE0` stamps it from the spawn descriptor, the
    /// frame dispatcher `FUN_8002519C` calls it, and the find / retire
    /// leaves (`FUN_8003CF04` / `FUN_8003CF40`) plus the scene-transition
    /// sweep `FUN_801D7518` all key on it. See
    /// [`legaia_engine_field::actor_handler::ActorHandler`] for how a VA and a ported Rust
    /// kernel travel together in one value.
    ///
    /// [`ActorHandler::None`] for slots seated by paths that predate handler
    /// installation (the actor VM's own `Spawn*` opcodes, scene NPC binding);
    /// those are invisible to every identity test, which is the same thing
    /// retail's null `+0x0C` does.
    ///
    /// [`ActorHandler::None`]: legaia_engine_field::actor_handler::ActorHandler::None
    pub handler: legaia_engine_field::actor_handler::ActorHandler,

    /// `+0x50` - the per-handler **parameter word**. What it selects is the
    /// handler's business: the scripted-scene actor reads it as a program id
    /// ([`legaia_engine_field::field_actor_program`]), the submode driver has it cleared at
    /// spawn. Zero for handlers that never look at it.
    pub state_50: u16,

    /// `+0x54` - the **actor state word** every overlay-resident handler
    /// state-machines on (`FUN_801D4A60`'s 38-state jump table,
    /// `FUN_801EE328`'s five states, the submode driver's `0`). Retail unions
    /// this halfword with the countdown timer
    /// [`ActorPhysics::timer`](legaia_engine_vm::actor_tick::ActorPhysics::timer)
    /// that the `FUN_80021DF4` handler drains - same storage, and which
    /// meaning applies is decided by [`Self::handler`], which is precisely the
    /// kind of thing the handler field exists to express. The engine keeps the
    /// two views in separate fields so the ported physics tick cannot
    /// accidentally count a state number down to zero.
    pub state_54: u16,

    /// `+0xB8..+0xD6` - the colour-tween block, present only on actors whose
    /// [`Self::handler`] is
    /// [`ActorHandler::ColourTween`](legaia_engine_field::actor_handler::ActorHandler::ColourTween).
    /// Stepped once per game tick by [`World::tick_handler_actors`].
    pub colour_tween: Option<legaia_engine_field::actor_colour_tween::ColourTween>,

    /// `+0x4C` / `+0x90` / `+0x3C..+0x40` / `+0x6E` - the **morph-weight**
    /// block, present only on actors whose [`Self::handler`] is
    /// [`ActorHandler::MorphWeights`](legaia_engine_field::actor_handler::ActorHandler::MorphWeights),
    /// i.e. the ones the field VM's `4C D8` allocator seated
    /// ([`World::spawn_morph_weight_actor`]). Its envelope is stepped once
    /// per game tick by [`World::tick_handler_actors`]; hosts read the
    /// blended mesh back through [`World::morph_weight_posed_tmd`].
    pub morph_weights: Option<legaia_engine_field::morph_weight_apply::MorphWeightActor>,

    /// `+0x80 .. +0x94` - the reflection pair, present only on actors whose
    /// [`Self::handler`] is
    /// [`ActorHandler::Reflection`](legaia_engine_field::actor_handler::ActorHandler::Reflection).
    /// Stepped once per game tick by [`World::tick_handler_actors`].
    pub reflection: Option<ReflectionLink>,

    /// `+0x50` / `+0x54` / `+0x9E` / `+0x10` / `+0x16` - the scripted-scene
    /// program block, present only on actors whose [`Self::handler`] is
    /// [`ActorHandler::ScriptedScene`](legaia_engine_field::actor_handler::ActorHandler::ScriptedScene)
    /// (seated by [`World::man_load_resume_programs`]). Stepped once per game
    /// tick by [`World::tick_handler_actors`].
    pub scene_program: Option<legaia_engine_field::field_actor_program::ProgramActor>,

    /// This frame's `FUN_80024EE4` full-screen colour push, if the actor's
    /// handler emitted one. Cleared at the top of every
    /// [`World::tick_handler_actors`] pass, so it is always "this frame's",
    /// never a stale one.
    pub tint_push: Option<legaia_engine_field::actor_colour_tween::ScreenTintPush>,

    /// Default-position lookup result for the actor VM. Retail reads this
    /// from a 16-byte-stride table at `0x801E4738`; engines populate per
    /// scene from extracted assets.
    pub default_pos: ActorVmPosition,

    /// Move-VM per-actor state.
    pub move_state: MoveActorState,

    /// Per-actor physics tick state - port of `FUN_80021DF4`. Driven
    /// each frame by [`World::tick_actor_physics`]. The dispatch byte
    /// at [`ActorPhysics::dispatch_byte`] (`+0x5A`) selects the per-arm
    /// behaviour; engines set it via [`Actor::set_physics_dispatch`].
    pub physics: ActorPhysics,

    /// Per-actor move-buffer cursor + envelope state, mirroring the
    /// retail layout at `actor[+0x5C..+0xCC]`. Lives in its own struct
    /// because retail aliases `+0xA0` / `+0xB8` / `+0xC8` with the
    /// physics view; see [`vm::move_buffer::MoveBufferState`].
    /// Updated by [`World::tick_actor_physics`] in response to the
    /// per-arm [`TickEvent::MoveVmKick`] signal.
    pub move_buffer: MoveBufferState,

    /// Battle-action per-actor state. Populated only when the world is in
    /// [`SceneMode::Battle`](legaia_engine_mode::mode::SceneMode::Battle).
    pub battle: BattleActor,

    /// Sprite / actor-VM scratch fields:
    /// - `field_1d`: opaque per-actor flag (set by actor VM op `SetField1d`).
    /// - `field_20`: opaque per-actor 16-bit slot (cleared by `ClearField20`).
    pub field_1d: u8,
    pub field_20: u16,

    /// `subobj` snap-clear condition flag - engine sets this when the actor's
    /// subobj is in the "snap to anchor" configuration. Read by actor VM op
    /// `SpawnDefault`.
    pub snap_clear: bool,

    /// Optional motion target consumed by actor VM op `EffectMotion`.
    /// `None` → the op no-ops (the retail equivalent of a null subobj
    /// pointer).
    pub motion_target: Option<ActorVmPosition>,

    /// Last-frame effect spawn - engine wires whatever rendering / sound
    /// flash it has. We just record the actor id for inspection.
    pub last_effect: u32,

    /// Most recent status effect inflicted by an art strike (Toxic /
    /// Numb / …). Engines clear this when they've folded it into their
    /// status-bar UI; defaults to `None`.
    pub pending_status: Option<legaia_art::record::EnemyEffect>,

    /// Optional sprite frame for this actor. Drives the per-frame sprite
    /// batch through [`World::collect_sprite_requests`]. When `None`, the
    /// actor is invisible (or rendered as a 3D mesh through the TMD path).
    pub sprite_frame: Option<SpriteFrame>,

    /// Active keyframe animation player. `None` means no animation is
    /// playing. Set via [`World::set_actor_animation`].
    pub active_animation: Option<AnimPlayer>,

    /// Last per-bone pose produced by `active_animation.tick()` (field) or
    /// `battle_animation.tick()` (battle). `None` until the first frame after
    /// an animation is assigned. Field renderers consume this via
    /// `tmd_to_vram_mesh_posed` (translation only); battle renderers use
    /// `tmd_to_vram_mesh_posed_rot` (full per-object rigid transform).
    pub pose_frame: Option<PoseFrame>,

    /// Battle per-object rigid-transform animation player. Set at battle init
    /// for monster (and player-summon) actors from their archive idle clip; the
    /// battle tick advances it into `pose_frame`. Mutually exclusive with
    /// `active_animation` (field ANM) on a given actor.
    pub battle_animation: Option<legaia_engine_battle::battle_anim::MonsterAnimPlayer>,

    /// A party seat's per-channel model table - the render node's
    /// `*(node + 0x44) + 4` array the mesh-variant swap `FUN_8004CCD4`
    /// rewrites every anim tick and the draw pass `FUN_80048A08` reads once
    /// per channel. Installed with the assembled battle form
    /// ([`crate::battle_party_form`]); `None` for monsters, summons, a PROT
    /// 1204 fallback form and Terra (whose seat the retail pass skips).
    pub battle_model_table: Option<legaia_engine_battle::battle_attach_swap::BattleModelTable>,

    /// The objects the battle draw pass draws this frame, indexed by TMD
    /// object: the model table's entries for the playing stream's channels
    /// ([`legaia_engine_battle::battle_attach_swap::BattleModelTable::drawn_objects`]).
    /// Refreshed with every battle pose. `None` draws every object - the
    /// rule for an actor with no model table.
    pub battle_drawn_objects: Option<Vec<bool>>,

    /// Per-slot battle action clips for this actor (the player files'
    /// `record[0]` action streams, expanded so channel `i` drives TMD object
    /// `i`), indexed by action-stream slot; index 0 = the idle loop. Set by
    /// the host at battle init (see `World::set_actor_battle_action_clips`);
    /// consulted by the battle-action SM's `pose()` host hook to switch
    /// `battle_animation` between idle and action clips. `None` keeps the
    /// idle-only behavior.
    pub battle_action_clips: Option<std::sync::Arc<Vec<Option<MonsterAnimation>>>>,

    /// The monster block's clip morphs, addressed by the 1-based lane index
    /// an action entry carries at `+0x04` / `+0x08` (`table[index - 1]`,
    /// [`legaia_actor_formats::monster_archive::clip_morph_table`]). Installed
    /// with the action clips; the battle draw blends the playing clip's
    /// lanes onto the mesh through [`crate::world::World::battle_morphed_tmd`].
    /// `None` for an actor that is not a monster.
    pub battle_clip_morphs:
        Option<std::sync::Arc<Vec<Option<legaia_actor_formats::monster_archive::ClipMorph>>>>,

    /// The beat each action entry's **four-slot** event list reads in this
    /// fight, index-aligned with `battle_action_clips` (`None` for an entry
    /// whose list is not four-slot). Retail reads it at
    /// `entry[0x10 + ((entry + 0x13) & 0xFF)]`, an address the battle heap
    /// fixes from the seated party, the formation and the block sizes
    /// ([`legaia_actor_formats::monster_archive::four_slot_beats`]).
    /// Installed with the action clips; `None` for an actor that is not a
    /// monster.
    pub battle_four_slot_beats: Option<std::sync::Arc<Vec<Option<u8>>>>,

    /// The monster body's triangle count, keyed by the monster id it was
    /// read for (`(id, triangles)`): what one after-image ghost of the body
    /// costs a battle frame
    /// ([`legaia_engine_battle_loop::frame_clock::ghost_draw_cost`]). Read
    /// off the monster archive's mesh by the scene host; a stale id (a seat
    /// re-taken by another monster) and a count of `0` (no mesh) read as unknown.
    pub battle_body_triangles: Option<(u16, u16)>,

    /// A party member's battle form, its triangles per TMD object (a quad
    /// counts two). A seat whose form is known prices an after-image ghost
    /// at the party's flat cost
    /// ([`legaia_engine_battle_loop::frame_clock::PARTY_GHOST_DRAW_COST`]),
    /// where a monster's follows [`Self::battle_body_triangles`]. Installed
    /// with the form (`World::install_party_battle_form`); `None` for a
    /// monster.
    pub battle_object_triangles: Option<std::sync::Arc<[u16]>>,

    /// Pose id the current `battle_animation` was selected for, in the pose-id
    /// space the battle-action SM emits (`6` idle / `7` ready / `8` recover /
    /// `9` defeat). Lets a repeated request for the same pose keep the playing
    /// clip instead of restarting it. (Retail mechanism note: the SM's
    /// `FUN_801D5854(actor, 6..9)` calls are camera/presentation programs - the
    /// anim ids retail stages into `actor+0x1DA` are entry indices, with idle
    /// = id `0`; ids `7`/`8`/`9` are real entries staged by the SM and the
    /// anim commit `FUN_8004AD80`. The engine folds both spaces into this one
    /// hook; pose `6` plays entry 0's idle loop, which matches the frames
    /// retail shows.)
    pub battle_pose: Option<u8>,

    /// The `rand()` battle setup drew for this seat's opening clip phase
    /// (`FUN_800513F0`, `0x80051544` on a party seat and `0x800518D0` on a
    /// monster's): the node cursor `+0x68` opens at `(draw % frames) << 4`,
    /// `frames` the seat's first stream's frame count, so no two bodies idle
    /// in step. Taken by the seat's first idle
    /// ([`crate::world::World::apply_battle_pose`]).
    pub battle_idle_phase_draw: Option<u32>,

    /// Hit-reaction action tag currently playing on `battle_animation`
    /// (the retail `actor+0x1EF..+0x1F3` key space: `2`/`3` light flinch,
    /// `4` knockdown, `5` get-up, `0x0B` block). Set by
    /// [`World::queue_battle_reaction`]; cleared when the reaction chain
    /// finishes and idle resumes. Takes precedence over `battle_pose` while
    /// active.
    pub battle_reaction: Option<u8>,

    /// The action entry committed on the reaction channel (retail `+0x1D9`
    /// while a reaction plays) - what the tint SM's arm-2 gate compares
    /// against the knockdown slot `+0x1F1`.
    pub battle_reaction_entry: Option<u8>,

    /// Retail's `+0x1DB` as both clip channels leave it: the staged id the
    /// last commit `FUN_8004AD80` latched (`0x8004AEB0..0x8004AEB8`), a hit
    /// reaction's entry and the idle `0` its hand-off commits included. The
    /// commit's sustained-cue teardown compares it with the id it commits
    /// ([`crate::world::World::commit_sustained_teardown`]).
    pub battle_commit_latch: u8,

    /// The entry staged behind the playing reaction (retail `+0x1DA` as the
    /// commit's clip-tag ladder leaves it): the get-up behind a knockdown,
    /// entry `7` / `8` of a downed party member's chain. Committed at the
    /// reaction's natural end (`world::battle::clip_ladder`).
    pub battle_reaction_next: Option<u8>,

    /// A reaction a hit **staged** on this seat and its own anim tick has not
    /// committed yet: `(entry, +0x1DC bits)`, the `+0x1DA` store with the
    /// bits the stager ORs in (`1` commit-now, `4` idle at the end). The
    /// damage primitive (`FUN_800402F4` `0x80042118..0x80042170`) and the
    /// melee kernel (`FUN_801EC3E4` `0x801EEC34..0x801EECBC`) only stage;
    /// the seat's next node tick (`FUN_80047430` `0x800478EC..0x80047B58`)
    /// commits it after that tick's advance
    /// ([`crate::world::World::commit_staged_battle_reaction`]). Only on
    /// retail's battle cadence; per vsync the reaction installs at the hit.
    pub battle_reaction_stage: Option<(u8, u8)>,

    /// The `+0x1F7` **juggle window** byte as the anim tick last wrote it
    /// (`FUN_80047430` `0x80047E28..0x80047E54`, once per tick for every
    /// node, after the cursor advance): up while the playing clip is before
    /// its first listed beat. The melee kernel reads the byte, not the clip,
    /// so a clip committed between two ticks - a block the previous hit of
    /// the same combo staged - does not move it until the next tick.
    /// Written by [`crate::world::World::tick_battle_animations`].
    pub battle_juggle_window: bool,

    /// Whether the render node's colour word `+0x74` read zero (low 24 bits)
    /// at the body's last draw, the word the node tick's skip tests
    /// (`0x800474D4..0x800474E0`). Only the draw tick `FUN_800480D8` refreshes
    /// it, through the tint pass, and the render dispatcher reaches the draw
    /// tick only for a node at view depth `0xA1` or deeper, so a body the
    /// camera leaves behind keeps the word it last drew with. `None` before
    /// the first latched draw. Written by
    /// [`crate::world::World::latch_battle_node_colours`].
    pub battle_node_colour_zero: Option<bool>,

    /// Consecutive passes this monster has stood dead and idle outside the
    /// defeat fade, with no reaction playing: the count the tint pass's
    /// stand-in for the death arm waits on
    /// ([`crate::world::World::tick_battle_impact_fx`]).
    pub battle_dead_idle_passes: u8,

    /// Per-character **art-animation bank** clips (the player file's
    /// record[0] `+0x58` bank, each record's keyframe stream resolved
    /// through its `readef.DAT` `"ME"` archive and expanded so channel `i`
    /// drives TMD object `i`), indexed by bank record. The staged-anim
    /// commit ([`World::commit_staged_battle_anims`]) materializes record
    /// `q - 0x10` from here for a staged id `q >= 0x10`, exactly like
    /// retail `FUN_8004AD80`. `None` (monsters, or hosts that didn't decode
    /// the bank) treats staged ids as plain action-table entry indices.
    pub battle_art_bank: Option<std::sync::Arc<Vec<Option<MonsterAnimation>>>>,

    /// Committed anim id (post `FUN_8004AD80` rewrite) of the **staged
    /// one-shot clip** currently owning `battle_animation` - a weapon swing
    /// (`0xC..0xF`) or a materialized art record (dynamic slot `0x10`/
    /// `0x11`). While `Some`, the SM's per-frame `pose()` requests don't
    /// steal the player (same precedence rule as `battle_reaction`).
    /// Cleared by [`World::tick_battle_animations`] when the clip finishes:
    /// that's the engine's anim-end signal - `ADVANCE_DONE` is cleared so
    /// the attack chain reads its next strike byte, and the id pair
    /// converges back to idle `0`.
    pub battle_staged_anim: Option<u8>,

    /// The committed battle clip's **effect-script block** - the disc action
    /// entry's head bytes
    /// ([`legaia_actor_formats::monster_archive::MonsterAnimation::effect_script`])
    /// whose `+0x14..+0x53` region the per-frame effect-script walk reads
    /// ([`legaia_engine_effects::action_effect_script::step_effect_script`]). Installed by
    /// the anim commit alongside the player (retail: `node[+0x4C]` =
    /// `actor[+0x234+i*4]`, `FUN_80049348`); `None` when the clip carries no
    /// script or no clip is committed.
    pub battle_effect_script: Option<Vec<u8>>,

    /// Effect-script record cursor - the engine mirror of actor `+0x1F5`.
    /// Advanced by the per-frame walk, zeroed when a new anim record commits
    /// (retail `FUN_8004AD80`, `0x8004B060`), and on a loop-window rewind only
    /// for a party seat playing art slot `0x11` with latched id `>= 0x2B`
    /// (`FUN_80047430`, `0x80047840..0x80047870`) - every other looping clip
    /// fires its records once per commit.
    pub battle_effect_cursor: u8,

    /// Animation cue-track cursor - the engine mirror of actor `+0x1F6`, the
    /// resume point of the per-frame `FUN_800508DC` walk over the committed
    /// entry's `+0x54` `(frame, cue)` track ([`legaia_engine_battle::anim_cue`]). Zeroed by
    /// the anim commit (`FUN_8004AD80`, `0x8004AFD0`); unlike the effect
    /// cursor it does **not** rewind when a looping clip wraps - retail never
    /// rewinds it there.
    pub battle_anim_cue_cursor: u8,

    /// How many clip commits (`FUN_8004AD80`: an install, a re-commit, a
    /// reaction-channel entry) this actor has taken, wrapping. Only its
    /// changes are read: the battle anim pass compares it across a pass to
    /// find the actors that committed inside their own anim tick, which
    /// retail walks again at the new clip's first frame
    /// ([`crate::world::World::tick_battle_anim_pass`]).
    pub battle_clip_commits: u32,

    /// Per-frame battle pose **history ring** - the engine mirror of the
    /// retail rings `FUN_80047430` shifts every frame (position `+0x4C`,
    /// anim cursor `+0x17A`, clip `+0x234`, committed anim id `+0x1FB`;
    /// 32 slots). Front = last frame. Feeds the arts after-image ghost walk
    /// ([`legaia_engine_battle::battle_afterimage`], `legaia_engine_world_views::battle_draws::battle_ghost_draws`).
    /// Maintained only while a battle animation plays; cleared on battle
    /// exit with the rest of the battle anim state.
    pub battle_pose_history: std::collections::VecDeque<BattleGhostFrame>,

    /// Battle monster texture slot (`0..=4`). The monster TMD's on-disc CBA/TSB
    /// are nominal defaults the battle loader relocates per slot
    /// (`FUN_80055468` → `legaia_actor_formats::monster_archive::relocate_cba/relocate_tsb`).
    /// Renderers that rebuild this actor's mesh from the raw TMD each frame (the
    /// posed-animation path) must re-apply that relocation, since a fresh build
    /// carries the nominal addresses again. `None` for non-monster actors.
    pub battle_tex_slot: Option<u8>,

    /// `+0x74` - the actor's **modulation colour**, when one was installed.
    ///
    /// Retail keeps a packed word here and the sprite / widget family reads
    /// its low 24 bits as RGB (`FUN_801F7A9C` draws from it, `FUN_801F8004`
    /// writes it). The engine stores the three lanes the writer produced.
    /// `None` is an actor nothing has tinted, which draws unmodulated.
    ///
    /// Written today by the field VM's actor clone
    /// ([`World::spawn_actor_clone`], retail `FUN_801D835C`).
    pub modulation_rgb: Option<[u8; 3]>,
    /// The actor a field clone (`4C 14`, [`ActorHandler::ClipFade`]) copied:
    /// the clone keeps the source's bound record pointer `src[+0x4C]`
    /// (`FUN_801D835C`), so the draw walk draws the source's body for it.
    ///
    /// [`ActorHandler::ClipFade`]: legaia_engine_field::actor_handler::ActorHandler::ClipFade
    pub clone_of: Option<EasedMoveTarget>,
    /// The pose and `+0x26` heading a field clone froze off its source
    /// (`FUN_801D835C` copies the record pointer `+0x4C` and the cursor
    /// `+0x68`, and its handler advances neither).
    pub clone_pose: ClonePose,

    /// Index into `SceneResources::tmds` for this actor's bound mesh.
    /// `None` means no TMD is bound - the actor has no visible 3D model.
    /// Set via [`World::set_actor_tmd_binding`].
    pub tmd_binding: Option<usize>,

    /// Actor kind classifier. Retail equivalent: the `u16` at `actor[+0x3C]`
    /// written by `FUN_801D77F4` (overlay actor allocator). Zero means
    /// "unset" - either the actor was created via the actor-VM path
    /// (`spawn` / `spawn_actor`) rather than the field-VM allocator, or no
    /// kind has been wired yet.
    pub kind: u16,
    /// Actor variant. Retail equivalent: the `u16` at `actor[+0x3E]`.
    /// Co-written with `kind` by `FUN_801D77F4`.
    pub variant: u16,
    /// Record bytecode this actor was instantiated from. Retail stores a
    /// pointer at `actor[+0x4C]` whose meaning depends on the allocation
    /// path - for the field-VM `0x4C 0x80` allocator the pointer addresses
    /// the child-actor packet that the parent script's `tail` contributed.
    /// `None` for actors spawned through other paths.
    ///
    /// Distinct from [`Self::tmd_binding`] / [`Self::active_animation`],
    /// which cover the rendering side.
    pub spawn_record: Option<Vec<u8>>,

    /// Global TMD this actor was instantiated with. Retail equivalent: the
    /// `u32` at `actor[+0x48]` written by the overlay actor allocator -
    /// `iVar13 = *(int *)(&DAT_8007C018 + ((tmd_idx << 16) >> 14))`. Set by
    /// the field-VM `0x4C 0xD8` host hook from [`World::global_tmd`], and
    /// reachable from rendering / animation systems that want a mesh +
    /// raw bytes for this actor without re-walking the global pool.
    /// `None` for actors spawned through paths that don't reference the
    /// global TMD pool (the actor VM's own `Spawn*` opcodes, etc.).
    pub tmd_ref: Option<Arc<GlobalTmd>>,

    /// Monster id (1-based, into the PROT 867 monster archive) when this
    /// actor is an enemy spawned for a battle formation. `None` for party
    /// members and for actors outside a formation-driven battle. Set by
    /// `World::enter_battle_from_formation`; lets a renderer fetch the
    /// monster's battle mesh + texture pool (the on-disc CBA/TSB are
    /// relocated per battle slot - see
    /// `legaia_actor_formats::monster_archive::MonsterMesh::battle_render_mesh`).
    pub battle_monster_id: Option<u16>,

    /// This fight's element override for a monster seat: the per-seat copy
    /// of the monster record retail loads per battle (`0x801C9348[seat - 3]`,
    /// record `+0x1D`), which PROT 0964's Element Change rewrites. `None`
    /// reads the catalog's element. Cleared whenever a seat is (re)assigned
    /// a monster, so a changed element never outlives its battle.
    pub battle_element: Option<u8>,
}

impl Actor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Initialise a freshly allocated pool actor the way the retail allocator
    /// `FUN_80020DE0` does before it hands the actor back
    /// (`0x80020E34..0x80020F6C`): the handler from the descriptor, the SM
    /// state `+0x54`, X and Z, angles, the clip id and cursor, the timers
    /// `+0x9C` / `+0x9E`, the scratch bytes `+0x80..+0x8F`. The port starts
    /// from a fresh [`Actor`] and stores the allocator's non-zero defaults the
    /// move state models: the render scale `+0x72 = 0x1000`, the clip rate
    /// `+0x6A = 0x10`, the neutral modulation colour `+0x74 = 0x808080` and
    /// the `+0x10` bit `2` the allocator ORs onto the descriptor's flags.
    ///
    /// Retail does not clear the whole record: `+0x16` (Y), `+0x50`, the move
    /// PC `+0x70`, `+0x7C` and everything past `+0x8F` keep the previous
    /// occupant's bytes, and every spawn site writes the ones it reads. The
    /// port's fresh actor zeroes them, which is the same for every site that
    /// does.
    ///
    /// The scene pre-binds a slot may carry (its TMD binding and active
    /// animation, `World::ensure_actor`'s two survivors) are kept: they are
    /// the port's stand-in for the model the descriptor's `+4` names, which the
    /// caller then overrides where it has one.
    ///
    /// PORT: FUN_80020DE0 (the slot initialisation; allocation is the caller's
    /// first-free-slot scan, the descriptor's model / handler are the caller's
    /// arguments)
    pub(crate) fn init_allocated(&mut self) {
        let tmd_binding = self.tmd_binding;
        let active_animation = self.active_animation.take();
        *self = Actor::new();
        self.tmd_binding = tmd_binding;
        self.active_animation = active_animation;
        self.active = true;
        self.move_state.field_72 = 0x1000;
        self.move_state.field_6a = 0x10;
        self.move_state.field_74 = 0x0080_8080;
        self.move_state.flags |= 2;
    }

    /// Mark this slot as active. Returns `&mut Self` for chaining.
    pub fn activate(&mut self) -> &mut Self {
        self.active = true;
        self
    }

    /// Engine-side hook: set the dispatch byte the per-actor physics
    /// tick reads at `actor[+0x5A]`. See [`vm::actor_tick`] for the
    /// dispatch ladder. Most actors run dispatch byte `0x06` (the
    /// keyframe arm); engines set per-actor as scene assets are bound.
    pub fn set_physics_dispatch(&mut self, b: u16) {
        self.physics.set_dispatch(b);
    }
}

/// One monster's chosen action for its turn, produced by the action picker
/// [`World::pick_monster_action`] (the port of `FUN_801E9FD4`'s decision core).
///
/// REF: FUN_801E9FD4
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonsterAction {
    /// Physical strike against party slot `target`.
    Physical { target: u8 },
    /// Cast `spell_id` against the resolved absolute `targets` slots.
    Cast { spell_id: u8, targets: Vec<u8> },
    /// The monster breaks off and flees - the `FUN_801EC0DC` roll succeeded at
    /// the picker's flee checkpoint. Routes to action category 5,
    /// whose monster arm is the state-`0x68` leave-battle band.
    Flee,
    /// The monster spends its turn charging a telegraphed move (an
    /// expansion boss script, [`legaia_engine_expansion::boss_script`]):
    /// no action is armed, as for a skipped turn.
    Wait,
}

/// Field state snapshot taken at the `Field -> Battle` transition and
/// restored when the live loop returns from battle. See
/// [`crate::world::WorldToggles::live_gameplay_loop`].
#[derive(Debug, Clone, Default)]
pub struct FieldReturnState {
    pub actors: Vec<Actor>,
    pub player_actor_slot: Option<u8>,
    pub party_count: u8,
}

#[cfg(test)]
mod effect_sprite_tests {
    use super::EffectSprite;
    use legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT;

    /// Every host's billboard corner takes the prim-ABE enable whatever the
    /// atlas page byte is, and keeps the page itself (ABR included) intact.
    #[test]
    fn packet_tsb_forces_the_prim_semi_enable() {
        for page in [0x25u16, 0x66, 0x00, 0xFF] {
            let s = EffectSprite {
                slot: None,
                world_pos: [0.0; 3],
                size: [1.0; 2],
                uv: [0; 2],
                uv_size: [1; 2],
                page,
                clut: 0,
                brightness: 0x80,
                flip_h: false,
                flip_v: false,
                age01: 0.0,
            };
            let tsb = s.packet_tsb();
            assert_ne!(tsb & TSB_SEMI_TRANSPARENT_BIT, 0, "page {page:#04x}");
            let tags = TSB_SEMI_TRANSPARENT_BIT | legaia_tmd::mesh::TSB_FLAT_QUAD_BIT;
            assert_eq!(tsb & !tags, page, "page {page:#04x}");
        }
    }
}

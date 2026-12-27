//! The battle bodies' draw reads both play hosts take off a running
//! `World`: the after-image ghosts, the live mesh-variant table, the weapon
//! trail, the ground shadow, the floor clip, the shatter frame and the Rot
//! limb dimming over a posed mesh.
//!
//! The per-body draw decision itself (`World::battle_actor_draw_plan`) stays
//! in engine-core: the battle loop's camera ghost and its effect routing read
//! it. Everything here only answers what a host draws this frame and writes
//! nothing back.

use legaia_engine_camera::projection::BattleCamPose;
use legaia_engine_core::world::{
    BattleActorDrawPlan, BattleGhostDraw, BattleWeaponTrailDraw, World,
};
use legaia_engine_mode::mode::SceneMode;

/// How far above the floor (retail units, `-Y`) the port lays the battle
/// ground shadow, so a host's depth test draws it over the stage floor it is
/// coplanar with. Retail has no depth buffer to tie; clear of the other
/// coplanar lifts (the field drop shadow's six units).
pub const BATTLE_SHADOW_DEPTH_LIFT: f32 = 2.5;

/// The body-to-view map battle body `actor_idx`'s object matrices carry
/// above each object's pose - the battle world scale (the base matrix
/// `0x8007BF10 = 16384 * I`), the camera rotation `Rx(pitch) * Ry(yaw)`
/// and the body's facing `+0x46` - which the shatter renderer's sweep
/// arms measure a triangle's centroid through (`0x8002A000`), less the
/// node's view translation. Hand it to
/// [`legaia_render_kernels::shatter::bone_sweep_frame`]. Without a
/// camera pose the body is measured unturned by the camera.
// REF: FUN_80029DD8, FUN_80048A08
pub fn battle_shatter_view(
    world: &World,
    actor_idx: usize,
    pose: Option<&BattleCamPose>,
    world_scale: f32,
) -> [[f32; 3]; 3] {
    let to_rad = |units: f32| units / 4096.0 * std::f32::consts::TAU;
    // `Ry(b)` in the camera kernel's convention: `+Z` turns onto
    // `(sin b, 0, cos b)`, the same turn a body's facing makes.
    let ry = |b: f32| {
        let (s, c) = b.sin_cos();
        [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
    };
    let mul = |a: [[f32; 3]; 3], b: [[f32; 3]; 3]| -> [[f32; 3]; 3] {
        std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
    };
    let facing = world
        .actors
        .get(actor_idx)
        .map_or(0.0, |a| f32::from(a.battle.facing_angle & 0xFFF));
    let mut m = ry(to_rad(facing));
    if let Some(p) = pose {
        let (sa, ca) = to_rad(p.pitch).sin_cos();
        let rx = [[1.0, 0.0, 0.0], [0.0, ca, -sa], [0.0, sa, ca]];
        m = mul(mul(rx, ry(to_rad(p.yaw))), m);
    }
    m.map(|row| row.map(|x| x * world_scale))
}

/// Battle body `actor_idx`'s **ground shadow** this frame, as a mesh
/// composed like an effect part - `None` when the body is not drawn
/// (`plan.drawn`), or the shadow gate or its pitch / roll test drops it.
///
/// Retail draws it at the end of the per-actor draw `FUN_80048A08`
/// (`0x80049034..0x800492BC`): the point under the actor (its height
/// `+0x16` zeroed), a 24-column disc of radius `+0x58 * 4 / 10` built by
/// `FUN_80028158` in mode `1` ([`legaia_engine_effects::effect_default_arm::ground_shadow_mesh`]),
/// subtracted from the frame (flag word `0x8A000000`). The colours are
/// `legaia_engine_battle_vm::battle_actor_draw::shadow_plan` over the draw
/// colour word. The skip flag `+0x6A` is not modelled (no engine actor
/// carries it), so every drawn body casts one.
///
/// The disc sits [`BATTLE_SHADOW_DEPTH_LIFT`] above the floor so both
/// hosts' depth tests draw it over the stage floor it lies on.
pub fn battle_ground_shadow(
    world: &World,
    actor_idx: usize,
    plan: &BattleActorDrawPlan,
) -> Option<legaia_engine_effects::effect_ribbon::RibbonDraw> {
    let scale = world
        .actors
        .get(actor_idx)
        .and_then(|a| a.battle.render_scale)
        .map_or(0x1000, i32::from);
    ground_shadow_scaled(world, actor_idx, plan, scale)
}

/// [`battle_ground_shadow`] for a PSX-mode draw: the disc at its authored
/// radius and the GTE state the shadow section loads for it, the body's own
/// matrix (camera, angles, render scale) with the translation taken twice
/// through `MVMVA` - the root with its height zeroed through the camera
/// (`FUN_8003D344` at `0x80049058`), then the pose's centroid through the
/// body's matrix (`0x80049104`). The floor lift is the clean frame's depth
/// test's and stays out. `None` for a body with no clip, which the caller
/// draws as [`battle_ground_shadow`] places it.
// PORT: FUN_80048A08 (`0x80049034..0x80049140`, the shadow's matrix)
pub fn battle_ground_shadow_gte(
    world: &World,
    actor_idx: usize,
    plan: &BattleActorDrawPlan,
    place: &legaia_render_kernels::gte::ActorGtePlace,
) -> Option<(
    legaia_engine_effects::effect_ribbon::RibbonDraw,
    legaia_render_kernels::gte::ActorGteBone,
)> {
    let ([x, _, z], angles, scale) = battle_body_gte_inputs(world, actor_idx)?;
    let (cx, cz) = world.battle_draw_shadow_centroid(actor_idx)?;
    let draw = ground_shadow_scaled(world, actor_idx, plan, 0x1000)?;
    let bones = place.bones_at([x, 0.0, z], angles, scale, &[([cx, 0, cz], [0; 3])]);
    Some((draw, bones[0]))
}

fn ground_shadow_scaled(
    world: &World,
    actor_idx: usize,
    plan: &BattleActorDrawPlan,
    scale: i32,
) -> Option<legaia_engine_effects::effect_ribbon::RibbonDraw> {
    if world.mode != SceneMode::Battle || !plan.drawn {
        return None;
    }
    let actor = world.actors.get(actor_idx)?;
    let m = &actor.move_state;
    // The main draw's `+0x6A`: the retail pool slot is the body's
    // `+0x5A` (the plan's seat, which hands the summon creature retail's
    // slot `7`), and the after-image ghosts (`battle_afterimage`) cast
    // none.
    let skip = legaia_engine_battle_vm::battle_actor_draw::body_shadow_skip(plan.seat, false);
    // The node's `+0x24` / `+0x28` the gate tests are the actor's pitch
    // `+0x44` and roll `+0x48`, which the anim tick copies across every
    // pass (`0x800476AC..0x800476C4`, `0x80048088..0x800480A0`): a body a
    // cast module tips casts no shadow - Kemaro's frozen victim (pitch `1`,
    // `0x801F8388`), Mushura's banking creature, Barra's diving pair.
    let pitch = if actor.battle.render_pitch != 0 {
        actor.battle.render_pitch as i16
    } else {
        m.render_24
    };
    let roll = if actor.battle.render_roll != 0 {
        actor.battle.render_roll as i16
    } else {
        m.render_28
    };
    let shadow = legaia_engine_battle_vm::battle_actor_draw::shadow_plan(
        skip,
        plan.draw_colour,
        m.world_y,
        plan.radius,
        pitch,
        roll,
    )?;
    if !shadow.drawn {
        return None;
    }
    // The disc and its centroid offset go through the body's own matrix,
    // which carries the node scale `+0x72` (`ScaleMatrix` at `0x80048AF4`,
    // skipped at `0x1000`): the shadow section loads that rotation back
    // (`0x80049084..0x800490AC`) with only its translation replaced, so a
    // row a module shrinks casts a shrunk disc - Terra's and Meta's
    // half-size row (`+0x72 = 0x800`, `+0x58` halved too) a quarter of it.
    let scaled = |v: i16| ((i32::from(v) * scale) >> 12) as i16;
    let mesh = legaia_engine_effects::effect_default_arm::ground_shadow_mesh(
        shadow.inner,
        shadow.outer,
        scaled(shadow.radius),
    );
    // The disc rides the drawn body: its root (`World::battle_draw_shift`)
    // and the centroid of the pose it draws (`World::battle_draw_shadow_offset`).
    let (dx, dz) = world
        .battle_draw_shadow_offset(actor_idx)
        .unwrap_or_else(|| legaia_engine_core::world::battle_shadow_offset(actor));
    let (dx, dz) = (scaled(dx), scaled(dz));
    let shift = world.battle_draw_shift(actor_idx);
    Some(legaia_engine_effects::effect_ribbon::RibbonDraw {
        pose: None,
        builder: legaia_engine_effects::effect_ribbon::Kind4Builder::Ring,
        mesh,
        build_cycles: legaia_engine_effects::effect_default_arm::ring_build_cycles(
            legaia_engine_effects::effect_default_arm::SHADOW_BUILD_MODE,
            legaia_engine_effects::effect_default_arm::SHADOW_SEGMENTS,
        ),
        node: None,
        world_pos: [
            f32::from(m.world_x.wrapping_add(dx)) + shift[0],
            -BATTLE_SHADOW_DEPTH_LIFT,
            f32::from(m.world_z.wrapping_add(dz)) + shift[2],
        ],
        rot: [0.0; 3],
        // A battle body's ground shadow is not a move-VM node; it draws
        // under the full camera (`FUN_80048A08`).
        flags_52: 0,
        // `0x8A000000` carries no double-sided bit.
        single_sided: legaia_engine_effects::effect_default_arm::SHADOW_FLAG_WORD & 0x0800_0000
            == 0,
        tessellated: false,
        near_buckets: false,
        off_screen_test: false,
        far_corner: false,
        object_effect_kind: 0,
        object_effect_scale: 1.0,
        // Not a move-VM node: the body draw has no node near reject.
        near_reject_depth: None,
        shattered: false,
        shard_off: [0; 3],
    })
}

/// Whether battle body `actor_idx` draws through the table renderer this
/// frame: its node's `+0x42` is raised, so `FUN_80048A08` hands every object
/// to `FUN_8002735C` (`0x80048E94..0x80048FE4`), whose quad arm fans each
/// primitive from its first corner as two `GT3`s
/// ([`legaia_tmd::mesh::fan_quads_from_first_corner`]). A RAM image of
/// Ozma's arm 7 (`0xA0`) holds its creature's quads as those `GT3` pairs, the
/// packets written at `0x80027CD8` / `0x80027E68` under `0x8002789C`. Both
/// hosts re-cut such a body's quads.
// REF: FUN_80048A08, FUN_8002735C, FUN_80027C6C
pub fn battle_actor_table_rendered(world: &World, actor_idx: usize) -> bool {
    world.mode == SceneMode::Battle
        && world
            .actors
            .get(actor_idx)
            .is_some_and(|a| a.battle.floor_clip)
}

/// The clip a battle body draws under while its node's `+0x42` is raised
/// ([`legaia_engine_battle_vm::battle_action::BattleActor::floor_clip`]),
/// in the body's **mesh** space - the posed mesh both hosts upload, in
/// retail's actor-local units. `None` for a body that draws unclipped.
///
/// Retail's per-actor draw `FUN_80048A08` tests the node's `+0x42` per
/// object (`lh v0,0x42(s0)` at `0x80048E84`): raised, it runs
/// `FUN_8001C204` over the object's posed transform and hands the object
/// to the clipping renderer `FUN_8002735C` (`0x80048E94..0x80048FE4`)
/// instead of the prim dispatcher. The clip is object-effect row
/// `+0x42 - 1`, which battle setup re-seeds as angles `0`,
/// `lo = -0x7FFF`, `hi = 0`
/// ([`legaia_engine_effects::object_effect::BATTLE_ROW0`]): the half
/// space at and above the stage floor. The one battle writer is the
/// defeat fade's sink (`World::tick_battle_defeat_sink`), so a killed
/// monster goes down through the floor and is gone once its mesh is
/// under it - `player_steal_skeleton_banner` holds its skeleton `183`
/// units down with no packet of it left on the ordering table.
///
/// The effect point is `s * Rrow * (Ractor * v + pos)` over the posed
/// vertex `v`, the node position `pos` (the body's live trio) and the
/// render scale `s = +0x72`; the actor rotation is the facing yaw, which
/// the floor row's vertical normal never reads.
// REF: FUN_80048A08, FUN_8001C204, FUN_80027F00
pub fn battle_actor_floor_clip(
    world: &World,
    actor_idx: usize,
) -> Option<legaia_engine_effects::object_effect::MeshClip> {
    if world.mode != SceneMode::Battle {
        return None;
    }
    let actor = world.actors.get(actor_idx)?;
    if !actor.battle.floor_clip {
        return None;
    }
    // The summon creature's node may name another row (PROT 0927 raises
    // `+0x42 = 2`); every other clipped body is on the floor row.
    let kind = match world.casting.module_creature_clip_kind {
        k if k > 1 && world.casting.summon_actor_slot == Some(actor_idx as u8) => k,
        _ => 1,
    };
    let clip = world
        .object_effect
        .clip_for(kind, &world.sin_lut, &world.cos_lut)?;
    let m = &actor.move_state;
    let yaw = f32::from(actor.battle.facing_angle & 0xFFF) / 4096.0 * std::f32::consts::TAU;
    let (s, c) = yaw.sin_cos();
    let rows = [
        [c, 0.0, s, f32::from(m.world_x)],
        [0.0, 1.0, 0.0, f32::from(m.world_y)],
        [-s, 0.0, c, f32::from(m.world_z)],
    ];
    // The effect space carries the node scale `+0x72` (the identity at
    // `0x1F8002F4` is scaled with the actor matrix): the battle body's render
    // scale, which PROT 0932 raises to `0x1800` under its creature's row-1
    // clip.
    let scale = match m.field_72 {
        0 => actor.battle.render_scale_q12(),
        v => f32::from(v) / 4096.0,
    };
    Some(clip.in_mesh_space(rows, scale))
}

/// A mesh-space clip ([`battle_actor_floor_clip`]) taken into the space a
/// GTE-placed body's corners stand in: `model` is the body's model matrix,
/// which maps a mesh-space corner `v` to `p = A v + b`, so `m . v` is
/// `(A^-T m) . p - m . (A^-1 b)`.
pub fn placed_clip(
    clip: legaia_engine_effects::object_effect::MeshClip,
    model: &glam::Mat4,
) -> legaia_engine_effects::object_effect::MeshClip {
    let a = glam::Mat3::from_mat4(*model);
    let inv = a.inverse();
    let m = glam::Vec3::from(clip.m);
    let me = inv.transpose() * m;
    let shift = m.dot(inv * model.w_axis.truncate());
    legaia_engine_effects::object_effect::MeshClip {
        m: me.to_array(),
        lo: clip.lo + shift,
        hi: clip.hi + shift,
    }
}

/// A battle body's model at retail position `pos` (Y down) turned by its
/// facing `+0x46` in 12-bit units (fractional under the smooth camera):
/// `T(F pos) . Ry . F`, drawn under `cam * scale`. The translation takes the
/// frame flip (`F`) too, as the effect parts and ground shadows are placed,
/// so a body's height `+0x36` sinks a killed monster into the floor.
pub fn battle_body_model_units(pos: [f32; 3], facing: f32) -> glam::Mat4 {
    let rot = glam::Mat4::from_rotation_y(facing / 4096.0 * std::f32::consts::TAU);
    let pos = glam::Vec3::from(legaia_engine_battle::battle_afterimage::placement_pos(pos));
    glam::Mat4::from_translation(pos)
        * rot
        * glam::Mat4::from_scale(glam::Vec3::new(1.0, -1.0, 1.0))
}

/// Battle body `actor_idx`'s model in raw battle units, as both hosts
/// compose it: the drawn root ([`World::battle_draw_root`]) through
/// [`battle_body_model_units`], the pitch `+0x44` about the root outside
/// the facing (`F Rx(a) F = Rx(-a)`), the roll `+0x48` nearest the
/// vertices, and the render scale `+0x72` (`FUN_80048A08`,
/// `0x80048ABC..0x80048AF8`). The native window's `actor_model`; the page
/// composes the same factors from its transform, pitch, roll and cursor
/// lanes.
// REF: FUN_80048A08
pub fn battle_body_model(world: &World, actor_idx: usize) -> Option<glam::Mat4> {
    let a = world.actors.get(actor_idx)?;
    let (pos, facing) = world.battle_draw_root(actor_idx).unwrap_or((
        [
            f32::from(a.move_state.world_x),
            f32::from(a.move_state.world_y),
            f32::from(a.move_state.world_z),
        ],
        f32::from(a.battle.facing_angle & 0xFFF),
    ));
    let model = battle_body_model_units(pos, facing);
    let model = if a.battle.render_pitch & 0xFFF != 0 {
        let t = glam::Mat4::from_translation(glam::Vec3::from(
            legaia_engine_battle::battle_afterimage::placement_pos(pos),
        ));
        t * glam::Mat4::from_rotation_x(-a.battle.render_pitch_radians()) * t.inverse() * model
    } else {
        model
    };
    let model = if a.battle.render_roll & 0xFFF != 0 {
        model * glam::Mat4::from_rotation_z(a.battle.render_roll_radians())
    } else {
        model
    };
    Some(model * glam::Mat4::from_scale(glam::Vec3::splat(a.battle.render_scale_q12())))
}

/// [`battle_actor_floor_clip`] in the space a GTE-placed body's corners
/// stand in (`legaia_render_kernels::gte::ActorGtePlace::battle`, the
/// world-scaled render frame both hosts draw under the identity model):
/// the mesh-space clip through [`placed_clip`] over the world scale and
/// [`battle_body_model`]. The native window and the page
/// (`play_battle_actor_placed_floor_clips`) stage this for a placed body.
pub fn battle_actor_placed_floor_clip(
    world: &World,
    actor_idx: usize,
) -> Option<legaia_engine_effects::object_effect::MeshClip> {
    let clip = battle_actor_floor_clip(world, actor_idx)?;
    let model = battle_body_model(world, actor_idx)?;
    Some(placed_clip(
        clip,
        &(glam::Mat4::from_scale(glam::Vec3::splat(
            legaia_engine_camera::projection::BATTLE_WORLD_SCALE,
        )) * model),
    ))
}

/// What the table renderer clips a raised battle body by, in retail's
/// integers ([`legaia_render_kernels::gte::EffectTransform`]): the node scale
/// `+0x72`, the object-effect row's angles and bounds, and the node's
/// position and angles as the body's GTE placement reads them
/// ([`battle_body_gte_inputs`]). `None` for a body that draws unclipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleTableClip {
    pub scale: u16,
    pub row: [i16; 3],
    pub lo: i32,
    pub hi: i32,
    pub pos: [i16; 3],
    pub node: [i16; 3],
    /// The body's cue, `(far colour, IR0)` ([`Self::cued_by`]); `None` steps
    /// the packet colours uncued.
    pub cue: Option<([u8; 3], u16)>,
}

impl BattleTableClip {
    /// The clip with the cue `plan` hands the body. The renderer cues each
    /// corner (`DPCS` at `0x80027654..0x800277D0`) ahead of the clip
    /// (`jal 0x80027F00` at `0x80027878`), so a crossing is stepped between
    /// the cued colours.
    pub fn cued_by(mut self, plan: Option<&BattleActorDrawPlan>, render_flag: u8) -> Self {
        self.cue = plan
            .filter(|p| p.tint_cue_applies(render_flag))
            .map(|p| (p.tint.rgb(), p.tint.weight));
        self
    }

    fn cue_colour(&self, rgb: [u8; 3]) -> [u8; 3] {
        self.cue.map_or(rgb, |(far, ir0)| {
            legaia_engine_battle_vm::battle_actor_draw::dpcs_packet(rgb, far, ir0)
        })
    }

    /// The packet colour near `rgb` the draw's cue takes to `cued`. The cue is
    /// a monotone step of at most one unit a unit, so one exists wherever
    /// `cued` lies between two cued corners; a full cue keeps `rgb`.
    fn uncue(&self, rgb: [u8; 3], cued: [u8; 3]) -> [u8; 3] {
        let mut out = rgb;
        for i in 0..3 {
            for d in [0i16, -1, 1, -2, 2, -3, 3] {
                let c = (i16::from(rgb[i]) + d).clamp(0, 255) as u8;
                if self.cue_colour([c; 3])[i] == cued[i] {
                    out[i] = c;
                    break;
                }
            }
        }
        out
    }

    /// The effect transform of an object posed by keyframe `key`.
    pub fn object(&self, key: ([i16; 3], [i16; 3])) -> legaia_render_kernels::gte::EffectTransform {
        legaia_render_kernels::gte::EffectTransform::compose(
            self.scale, self.row, self.pos, self.node, key,
        )
    }
}

/// [`BattleTableClip`] for battle body `actor_idx`: its node `+0x42` raised
/// ([`battle_actor_floor_clip`] names the row) and a clip playing.
// REF: FUN_8001C204
pub fn battle_actor_table_clip(world: &World, actor_idx: usize) -> Option<BattleTableClip> {
    if world.mode != SceneMode::Battle {
        return None;
    }
    let actor = world.actors.get(actor_idx)?;
    if !actor.battle.floor_clip {
        return None;
    }
    let kind = match world.casting.module_creature_clip_kind {
        k if k > 1 && world.casting.summon_actor_slot == Some(actor_idx as u8) => k,
        _ => 1,
    };
    let row = world
        .object_effect
        .row(i16::try_from(kind).ok()?.checked_sub(1)?)?;
    let (pos, angles, scale) = battle_body_gte_inputs(world, actor_idx)?;
    Some(BattleTableClip {
        scale: (scale * 4096.0).round() as u16,
        row: [row[0], row[1], row[2]],
        lo: i32::from(row[3]),
        hi: i32::from(row[4]),
        pos: pos.map(|c| c.round() as i16),
        node: angles.map(|a| a as i16),
        cue: None,
    })
}

/// [`BattleTableClip`] for the field player, raised by field-VM `CC F8 C2`
/// (`rugi` `P2[72]` flies the party through the tower's shell so): the same
/// table renderer, off the node the player's GTE placement `pos` / `angles`
/// was read from. `None` for a player that draws unclipped.
// REF: FUN_8001B964, FUN_8001C204
pub fn field_player_table_clip(
    world: &World,
    pos: [f32; 3],
    angles: [u16; 3],
    scale: f32,
) -> Option<BattleTableClip> {
    if world.mode == SceneMode::Battle {
        return None;
    }
    let kind = i16::try_from(world.field_vm.player_field_42).ok()?;
    let row = world.object_effect.row(kind.checked_sub(1)?)?;
    Some(BattleTableClip {
        scale: (scale * 4096.0).round() as u16,
        row: [row[0], row[1], row[2]],
        lo: i32::from(row[3]),
        hi: i32::from(row[4]),
        pos: pos.map(|c| c.round() as i16),
        node: angles.map(|a| a as i16),
        cue: None,
    })
}

/// The source primitive of each triangle a slab clip built, off the source
/// vertices it returned ([`table_clip_vram_mesh`]) and the indices it walked:
/// what a mesh's places in its model's walk are rebuilt by.
pub fn table_clip_source_prims(indices: &[u32], sources: &[u32]) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut k = 0;
    while k + 3 <= indices.len() {
        let a = indices[k];
        starts.push(a);
        let quad = indices.get(k..k + 6) == Some(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        k += if quad { 6 } else { 3 };
    }
    sources
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| starts.partition_point(|&s| s <= t[0]).saturating_sub(1))
        .collect()
}

/// Where a raised body's object-local vertices stand for the table renderer's
/// walk ([`table_clip_vram_mesh`]), by object index.
pub struct TableClipPlace<'a> {
    /// The host-space corner the mesh is uploaded with.
    pub world: &'a dyn Fn(usize, [i16; 3]) -> [f32; 3],
    /// The `SXY` the GTE writes for it.
    pub screen: &'a dyn Fn(usize, [i16; 3]) -> [i32; 2],
}

/// A raised body's posed textured mesh clipped as the table renderer clips
/// it, in place: each primitive whose first three corners face away is
/// dropped (below), each other's ring (`v0, v1, v3, v2` for a quad,
/// `[a, a+1, a+2, a+1, a+3, a+2]` in the mesh) is walked against the slab
/// on its corners' effect `Y` ([`legaia_render_kernels::gte::clip_ring`]),
/// what is kept is fanned from its first corner, one triangle of its own
/// corners each, and every corner is placed by `place` from its object and
/// object-local vertex. `corners` holds each mesh vertex's object and vertex
/// (the build's placement calls, in order), `effect` each object's transform.
/// Returns the source vertex of each new one (a crossing names the corner
/// it replaced), for the caller's per-vertex streams.
///
/// The renderer runs `NCLIP` on a primitive's first three corners alone, ahead
/// of the clip, and drops it on a negative area (`bltz` at `0x8002755C` /
/// `0x8002792C`). It tests neither a quad's second half nor the triangles it
/// fans, and reads no double-sided bit. So the caller draws what comes back
/// both-sided: a half that turns away beside a front one stays, and a front
/// half goes with a first one that turns away (Koru's jaw under Thunder
/// Needle).
// PORT: FUN_80027F00, FUN_80029724
// REF: FUN_80027C6C
pub fn table_clip_vram_mesh(
    mesh: &mut legaia_tmd::mesh::VramMesh,
    corners: &[(usize, [i16; 3])],
    effect: &[legaia_render_kernels::gte::EffectTransform],
    clip: &BattleTableClip,
    place: &TableClipPlace<'_>,
) -> Vec<u32> {
    let src = std::mem::replace(
        mesh,
        legaia_tmd::mesh::VramMesh {
            positions: Vec::new(),
            uvs: Vec::new(),
            cba_tsb: Vec::new(),
            indices: Vec::new(),
            normals: Vec::new(),
            colors: Vec::new(),
        },
    );
    let mut sources = Vec::new();
    table_clip_walk(
        &src.indices,
        corners,
        effect,
        clip,
        place.screen,
        &|i| {
            let rgb = src.colors.get(i as usize).copied().unwrap_or([128; 3]);
            (Some(src.uvs[i as usize]), rgb)
        },
        &mut |o, s, c| {
            mesh.indices.push(mesh.positions.len() as u32);
            mesh.positions.push((place.world)(o, c.v));
            mesh.uvs.push(c.uv);
            // The table renderer's packet, not a leaf's.
            let [cba, tsb] = src.cba_tsb[s as usize];
            mesh.cba_tsb
                .push([cba, tsb | legaia_tmd::mesh::TSB_RUNTIME_PACKET_BIT]);
            if let Some(&n) = src.normals.get(s as usize) {
                mesh.normals.push(n);
            }
            if !src.colors.is_empty() {
                mesh.colors.push(c.rgb);
            }
            sources.push(s);
        },
    );
    sources
}

/// [`table_clip_vram_mesh`] for the body's untextured half: the same walk
/// with no texels to step.
pub fn table_clip_color_mesh(
    mesh: &mut legaia_tmd::mesh::ColorMesh,
    corners: &[(usize, [i16; 3])],
    effect: &[legaia_render_kernels::gte::EffectTransform],
    clip: &BattleTableClip,
    place: &TableClipPlace<'_>,
) -> Vec<u32> {
    let src = std::mem::take(mesh);
    let mut sources = Vec::new();
    table_clip_walk(
        &src.indices,
        corners,
        effect,
        clip,
        place.screen,
        &|i| (None, src.colors[i as usize]),
        &mut |o, s, c| {
            mesh.indices.push(mesh.positions.len() as u32);
            mesh.positions.push((place.world)(o, c.v));
            mesh.colors.push(c.rgb);
            if let Some(&b) = src.blend.get(s as usize) {
                mesh.blend.push(b);
            }
            sources.push(s);
        },
    );
    sources
}

/// Walk every primitive of `indices` against the slab and hand `emit` the
/// corners of what is kept, three to a triangle: the object, the source
/// vertex and the corner. `attr` reads a vertex's texel (`None` for an
/// untextured primitive) and colour.
fn table_clip_walk(
    indices: &[u32],
    corners: &[(usize, [i16; 3])],
    effect: &[legaia_render_kernels::gte::EffectTransform],
    clip: &BattleTableClip,
    screen: &dyn Fn(usize, [i16; 3]) -> [i32; 2],
    attr: &dyn Fn(u32) -> (Option<[u8; 2]>, [u8; 3]),
    emit: &mut dyn FnMut(usize, u32, &legaia_render_kernels::gte::ClipCorner),
) {
    use legaia_render_kernels::gte::{ClipCorner, clip_ring};
    let mut k = 0;
    while k + 3 <= indices.len() {
        let a = indices[k];
        let quad = indices.get(k..k + 6) == Some(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        let ring: Vec<u32> = if quad {
            vec![a, a + 1, a + 3, a + 2]
        } else {
            indices[k..k + 3].to_vec()
        };
        let sxy = |i: u32| {
            let (o, v) = corners[i as usize];
            screen(o, v)
        };
        let first = [indices[k], indices[k + 1], indices[k + 2]].map(sxy);
        k += if quad { 6 } else { 3 };
        if legaia_render_kernels::prim_near_reject::nclip(first[0], first[1], first[2]) < 0 {
            continue;
        }
        let textured = attr(a).0.is_some();
        let ring_c: Vec<ClipCorner> = ring
            .iter()
            .map(|&i| {
                let (o, v) = corners[i as usize];
                let (uv, rgb) = attr(i);
                ClipCorner {
                    v,
                    uv: uv.unwrap_or_default(),
                    rgb,
                    y: effect.get(o).map_or(0, |e| e.y(v)),
                }
            })
            .collect();
        let mut kept = clip_ring(&ring_c, clip.lo, clip.hi, textured, true);
        if kept.len() < 3 {
            continue;
        }
        // The crossings again between the cued colours, handed back as the
        // packet colour the draw's own cue lands there.
        if clip.cue.is_some() && kept.iter().any(|(r, c)| *c != ring_c[*r]) {
            let cued: Vec<ClipCorner> = ring_c
                .iter()
                .map(|c| ClipCorner {
                    rgb: clip.cue_colour(c.rgb),
                    ..*c
                })
                .collect();
            let cued = clip_ring(&cued, clip.lo, clip.hi, textured, true);
            for ((r, c), (_, q)) in kept.iter_mut().zip(&cued) {
                if *c != ring_c[*r] {
                    c.rgb = clip.uncue(c.rgb, q.rgb);
                }
            }
        }
        let o = corners[ring[0] as usize].0;
        for t in 1..kept.len() - 1 {
            for j in [0, t, t + 1] {
                let (r, c) = &kept[j];
                emit(o, ring[*r], c);
            }
        }
    }
}

/// Every battle body's [`battle_ground_shadow`], each judged by the
/// host's own draw plan (`plan_of`, the same call its actor pass makes).
/// Both hosts' battle FX passes draw this list after the draw-kind-4
/// list.
pub fn battle_ground_shadows(
    world: &World,
    plan_of: impl Fn(usize) -> Option<BattleActorDrawPlan>,
) -> Vec<legaia_engine_effects::effect_ribbon::RibbonDraw> {
    battle_ground_shadows_at(world, plan_of, None)
        .into_iter()
        .map(|(_, d, _)| d)
        .collect()
}

/// [`battle_ground_shadows`] with each shadow's caster (its actor slot), each on the GTE's own state where `place` is the
/// frame's PSX-mode camera ([`battle_ground_shadow_gte`]).
pub fn battle_ground_shadows_at(
    world: &World,
    plan_of: impl Fn(usize) -> Option<BattleActorDrawPlan>,
    place: Option<&legaia_render_kernels::gte::ActorGtePlace>,
) -> Vec<(
    usize,
    legaia_engine_effects::effect_ribbon::RibbonDraw,
    Option<legaia_render_kernels::gte::ActorGteBone>,
)> {
    if world.mode != SceneMode::Battle {
        return Vec::new();
    }
    (0..world.actors.len())
        .filter(|&i| world.actors[i].active)
        .filter_map(|i| {
            let plan = plan_of(i)?;
            place
                .and_then(|g| battle_ground_shadow_gte(world, i, &plan, g))
                .map(|(d, b)| (i, d, Some(b)))
                .or_else(|| Some((i, battle_ground_shadow(world, i, &plan)?, None)))
        })
        .collect()
}

/// Apply `World::battle_limb_dim_plan` to a per-frame posed battle mesh's
/// packet colours - the native window's seat. `colors` must be the
/// stream `legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot` built from the
/// same `tmd` / `raw` (it walks the textured prims in the order
/// `tmd_to_vram_mesh_with_object_ids` does, which supplies the object of
/// each vertex). Returns the dimmed corners
/// ([`legaia_engine_battle_vm::battle_actor_draw::LimbDimPlan::dimmed_vertices`]),
/// which draw on the Rot cue baked here in place of the body's whole-draw
/// cue, or `None` when nothing dims.
pub fn dim_posed_battle_mesh(
    world: &World,
    actor_idx: usize,
    tmd: &legaia_tmd::Tmd,
    raw: &[u8],
    colors: &mut [[u8; 3]],
) -> Option<Vec<bool>> {
    dim_battle_colours(world, actor_idx, tmd.objects.len(), colors, || {
        legaia_tmd::mesh::tmd_to_vram_mesh_with_object_ids(tmd, raw).1
    })
}

/// The Rot limb dimming of one body's colour stream `colors`, index-parallel
/// with its TMD object ids (`ids`, walked only once a plan exists: the walk
/// builds a whole mesh, so a body with nothing dimmed must not pay it every
/// frame): the colours dimmed in place and the dimmed corners returned,
/// `None` when nothing dims (or the streams disagree).
fn dim_battle_colours(
    world: &World,
    actor_idx: usize,
    objects: usize,
    colors: &mut [[u8; 3]],
    ids: impl FnOnce() -> Vec<u32>,
) -> Option<Vec<bool>> {
    let plan = world.battle_limb_dim_plan(actor_idx, objects)?;
    let mut ids = ids();
    if ids.len() != colors.len() {
        return None;
    }
    // The rule tests the draw pass's channel counter, so an object
    // drawn in another object's channel (an equipment variant) dims
    // with that channel.
    if let Some(ch) = battle_live_object_channels(world, actor_idx) {
        for id in &mut ids {
            *id = ch.get(*id as usize).copied().unwrap_or(*id);
        }
    }
    plan.apply_rgb(colors, &ids);
    Some(plan.dimmed_vertices(&ids))
}

/// Shade a battle body's **light-source rows** (TMD group flags
/// `0x10..=0x17`) in its packet-colour stream `colors`, and return their
/// corners, which draw on that colour alone; `None` for a body without one.
///
/// The body draw `FUN_80048A08` loads no light matrix. The GTE holds the last
/// one the switch into the battle loaded: the mode initialiser `FUN_8001DCF8`
/// stores the trio (`0x8001E0A4..0x8001E0C4`), and `FUN_800172C0` builds the
/// matrix over it while the fight loads (`jal 0x8005B648` at `0x800172F8`). A
/// battle frame's own view build `FUN_80026F50` loads none. So the matrix is
/// [`FieldLight::MODE_INIT`]'s in every fight, and no bone or facing turns it:
/// a face keeps one shade through every pose, its own normal's. One effect
/// model would replace it (`etmd.dat` entry 2, flags `0x12`, through
/// `FUN_8001ADA4`); that is not modelled.
///
/// `RGBC` is the draw's colour word (`+0x74`, a Rot-dimmed object's quartered
/// one) times the object's colour, and the leaf runs `NCCS` / `NCCT` with no
/// `DPCS` behind it (`FUN_8004409C`), so the body's blend `+0x78` never
/// reaches these corners: they leave the draw's cue out, as a dimmed limb's do.
///
/// [`FieldLight::MODE_INIT`]: legaia_render_kernels::field_light::FieldLight::MODE_INIT
// PORT: FUN_80048A08 (the light-source objects' shade, through FUN_80043390's lit leaves)
// REF: FUN_8001DCF8, FUN_800172C0, FUN_80026F50, FUN_8001ADA4, FUN_8004409C
pub fn shade_battle_lit_rows(
    world: &World,
    actor_idx: usize,
    tmd: &legaia_tmd::Tmd,
    raw: &[u8],
    draw_colour: [u8; 3],
    colors: &mut [[u8; 3]],
) -> Option<Vec<bool>> {
    use legaia_render_kernels::field_light as fl;
    let lit = legaia_tmd::mesh::tmd_lit_vertices(tmd, raw)?;
    if lit.len() != colors.len() {
        return None;
    }
    // A dimmed object's word (`0x80048D68..0x80048DA8`), by its draw channel.
    let dim = world
        .battle_limb_dim_plan(actor_idx, tmd.objects.len())
        .map(|plan| {
            let channels = battle_live_object_channels(world, actor_idx);
            let ids = legaia_tmd::mesh::tmd_to_vram_mesh_with_object_ids(tmd, raw).1;
            let dimmed: Vec<bool> = ids
                .iter()
                .map(|&o| {
                    let c = channels.as_ref().and_then(|c| c.get(o as usize));
                    plan.is_dimmed(c.copied().unwrap_or(o))
                })
                .collect();
            (dimmed, plan.far)
        });
    let light = fl::FieldLight::MODE_INIT;
    let matrix = light.light_matrix();
    for (i, (c, v)) in colors.iter_mut().zip(&lit).enumerate() {
        let Some(v) = v else { continue };
        let word = match &dim {
            Some((dimmed, far)) if dimmed.get(i) == Some(&true) => *far,
            _ => draw_colour,
        };
        *c = fl::nccs(
            &matrix,
            &fl::LIGHT_COLOUR_MATRIX,
            light.back,
            fl::staged_rgbc(word, v.object_rgb),
            v.normal,
        );
    }
    Some(lit.iter().map(Option::is_some).collect())
}

/// The dimmed corners of body `actor_idx`'s untextured half (the stream
/// [`battle_body_color_mesh`] walks), `None` when nothing dims: the corners
/// [`battle_body_color_mesh_placed`] dims, which draw on the Rot cue in
/// place of the body's whole-draw cue.
pub fn battle_body_color_dimmed(
    world: &World,
    actor_idx: usize,
    tmd: &legaia_tmd::Tmd,
    raw: &[u8],
) -> Option<Vec<bool>> {
    let plan = world.battle_limb_dim_plan(actor_idx, tmd.objects.len())?;
    let mut ids = legaia_tmd::mesh::tmd_to_color_mesh_with_object_ids(tmd, raw).1;
    if let Some(ch) = battle_live_object_channels(world, actor_idx) {
        for id in &mut ids {
            *id = ch.get(*id as usize).copied().unwrap_or(*id);
        }
    }
    Some(plan.dimmed_vertices(&ids))
}

/// A battle body's **untextured half** at rest: its `F*` / `G*` prims as a
/// colour mesh in TMD-local space with each vertex's object id, every blend
/// word carrying the ABR the body's textured packets leave in the GPU's
/// texpage register ([`legaia_tmd::mesh::textured_abr`]), or `None` for a
/// body with no untextured prim. Retail's body draw `FUN_80048A08` hands
/// every group to the prim dispatcher `FUN_80043390`, the untextured ones to
/// its `F*` / `G*` leaves; the textured builders skip them, so a host draws
/// this half beside the textured mesh. The browser page poses it with the
/// body's own bones; the native window builds the posed twin per frame
/// ([`battle_body_color_mesh_posed`]).
pub fn battle_body_color_mesh(
    tmd: &legaia_tmd::Tmd,
    raw: &[u8],
) -> Option<(legaia_tmd::mesh::ColorMesh, Vec<u32>)> {
    if !legaia_tmd::mesh::has_untextured_prims(tmd, raw) {
        return None;
    }
    let (mut mesh, ids) = legaia_tmd::mesh::tmd_to_color_mesh_with_object_ids(tmd, raw);
    if mesh.is_empty() {
        return None;
    }
    legaia_tmd::mesh::carry_untextured_abr(
        &mut mesh.blend,
        legaia_tmd::mesh::textured_abr(tmd, raw),
    );
    Some((mesh, ids))
}

/// [`battle_body_color_mesh`] posed with `bones` as the textured body is:
/// the full `R·v + T` composition when `rotate`, translation only
/// otherwise (`legaia_tmd::mesh::tmd_to_vram_mesh_posed`'s rule), with the
/// Rot limb dimming ([`dim_posed_battle_mesh`]) on its colours.
pub fn battle_body_color_mesh_posed(
    world: &World,
    actor_idx: usize,
    tmd: &legaia_tmd::Tmd,
    raw: &[u8],
    bones: &[([i16; 3], [i16; 3])],
    rotate: bool,
) -> Option<legaia_tmd::mesh::ColorMesh> {
    battle_body_color_mesh_placed(world, actor_idx, tmd, raw, bones, rotate, None)
}

/// [`battle_body_color_mesh_posed`] with each corner placed by `place`
/// (object index, raw corner) instead of the `f32` skin: the PSX-mode
/// placement through `legaia_render_kernels::gte::ActorGtePlace::battle`.
pub fn battle_body_color_mesh_placed(
    world: &World,
    actor_idx: usize,
    tmd: &legaia_tmd::Tmd,
    raw: &[u8],
    bones: &[([i16; 3], [i16; 3])],
    rotate: bool,
    place: Option<&dyn Fn(usize, [i16; 3]) -> [f32; 3]>,
) -> Option<legaia_tmd::mesh::ColorMesh> {
    if !legaia_tmd::mesh::has_untextured_prims(tmd, raw) {
        return None;
    }
    let mut mesh = if let Some(f) = place {
        legaia_tmd::mesh::tmd_to_color_mesh_posed_with(tmd, raw, bones, f)
    } else if rotate {
        legaia_tmd::mesh::tmd_to_color_mesh_posed_rot(tmd, raw, bones)
    } else {
        let moved: Vec<_> = bones.iter().map(|(t, _)| (*t, [0i16; 3])).collect();
        legaia_tmd::mesh::tmd_to_color_mesh_posed_rot(tmd, raw, &moved)
    };
    if mesh.is_empty() {
        return None;
    }
    legaia_tmd::mesh::carry_untextured_abr(
        &mut mesh.blend,
        legaia_tmd::mesh::textured_abr(tmd, raw),
    );
    dim_battle_colours(
        world,
        actor_idx,
        tmd.objects.len(),
        &mut mesh.colors,
        || legaia_tmd::mesh::tmd_to_color_mesh_with_object_ids(tmd, raw).1,
    );
    Some(mesh)
}

/// Give a blending body's untextured half, or that of its `ghost`th
/// after-image, the draw mode each primitive finds in the GPU's register this
/// frame (`BattleState::body_draw_modes`), over the one mode its own textured
/// packets carry. Runs after the colour word's
/// blend, whose ABR reaches a textured page and never an untextured packet.
/// `mesh` is the unclipped build of `tmd`. Without a walk the half keeps its
/// body's mode.
pub fn carry_body_draw_modes(
    world: &World,
    actor_idx: usize,
    ghost: Option<u8>,
    tmd: &legaia_tmd::Tmd,
    raw: &[u8],
    mesh: &mut legaia_tmd::mesh::ColorMesh,
) {
    let Some(modes) = world
        .battle
        .body_draw_modes
        .iter()
        .find(|m| usize::from(m.slot) == actor_idx && m.ghost == ghost)
    else {
        return;
    };
    legaia_tmd::mesh::carry_untextured_prim_abrs(mesh, tmd, raw, |object, n| {
        modes
            .prims
            .iter()
            .filter(|(o, _)| usize::from(*o) == object)
            .nth(n)
            .and_then(|(_, m)| *m)
    });
}

/// An after-image ghost's **untextured half**: [`battle_body_color_mesh`]
/// under the ghost word, posed with `bones` and placed by `place` where the
/// ghost's textured half is. The walk `FUN_80049348` re-runs the body's own
/// draw, so the dispatcher hands its `F*` / `G*` groups to their leaves too:
/// ABE and the word's ABR on every packet, and the DPCS at weight `0x1000`,
/// which the host's cue takes to the ghost colour.
/// `retona_approach_m136_0a070708`'s Songi (film) adds exactly his two ghosts'
/// `0x50/0x50/0x30` and `0x40/0x40/0x20` over the ground there, unmodulated.
/// `None` for a body with no untextured primitive.
// PORT: FUN_80048A08 (the object draw under the ghost word)
pub fn battle_ghost_color_mesh(
    tmd: &legaia_tmd::Tmd,
    raw: &[u8],
    bones: &[([i16; 3], [i16; 3])],
    place: Option<&dyn Fn(usize, [i16; 3]) -> [f32; 3]>,
) -> Option<legaia_tmd::mesh::ColorMesh> {
    if !legaia_tmd::mesh::has_untextured_prims(tmd, raw) {
        return None;
    }
    let mut mesh = match place {
        Some(f) => legaia_tmd::mesh::tmd_to_color_mesh_posed_with(tmd, raw, bones, f),
        None => legaia_tmd::mesh::tmd_to_color_mesh_posed_rot(tmd, raw, bones),
    };
    legaia_tmd::mesh::carry_untextured_abr(
        &mut mesh.blend,
        legaia_tmd::mesh::textured_abr(tmd, raw),
    );
    ghost_color_words(&mut mesh);
    (!mesh.is_empty()).then_some(mesh)
}

/// The ghost word over an untextured half whose blend words carry the body's
/// texpage ABR: ABE and `GHOST_ABR`. A Gouraud fill stays Gouraud in bank 2.
pub fn ghost_color_words(mesh: &mut legaia_tmd::mesh::ColorMesh) {
    use legaia_engine_battle::battle_body_blend as bb;
    bb::apply_body_blend_words(
        &mut mesh.blend,
        Some(legaia_engine_battle::battle_afterimage::GHOST_ABR),
    );
}

/// The actor half of the matrix the battle draw pass `FUN_80048A08` loads
/// for body `actor_idx`: its drawn root (raw battle units, Y down), its
/// angle triple (`+0x24` pitch, the facing, `+0x28` roll) and its `+0x72`
/// render scale, as both hosts' body models compose them - the inputs to
/// `legaia_render_kernels::gte::ActorGtePlace::bones_at` under PSX mode.
/// `None` for a body the placement leaves on the `f32` skin: no clip
/// playing. A floor-clipped body ([`battle_actor_floor_clip`]) is placed
/// too; its clip is then taken into the placed (world) space through the
/// body's model ([`placed_clip`]).
pub fn battle_body_gte_inputs(
    world: &World,
    actor_idx: usize,
) -> Option<([f32; 3], [u16; 3], f32)> {
    let a = world.actors.get(actor_idx)?;
    a.battle_animation.as_ref()?;
    let (pos, facing) = world.battle_draw_root(actor_idx).unwrap_or((
        [
            f32::from(a.move_state.world_x),
            f32::from(a.move_state.world_y),
            f32::from(a.move_state.world_z),
        ],
        f32::from(a.battle.facing_angle & 0xFFF),
    ));
    let yaw = (facing.round() as i32).rem_euclid(4096) as u16;
    Some((
        pos,
        [a.battle.render_pitch, yaw, a.battle.render_roll],
        a.battle.render_scale_q12(),
    ))
}

/// The eye point of each corner of body `actor_idx`'s shards under camera
/// `cam`, for a host that skins them in `f32`: what
/// `legaia_render_kernels::shatter::collapse_unlinked_shards` tests their
/// depth window on. `mesh` is the local mesh's positions, indices and
/// per-vertex objects. `None` where the placement has no pose for an object
/// ([`battle_body_gte_inputs`]) or outside a battle.
pub fn battle_shard_eyes(
    world: &World,
    actor_idx: usize,
    cam: &legaia_engine_camera::projection::BattleCamPose,
    bones: &[legaia_render_kernels::shatter::BonePose],
    mesh: (&[[f32; 3]], &[u32], &[u32]),
    input: &legaia_render_kernels::shatter::ShatterInput,
    sweep_of: impl Fn(u32) -> legaia_render_kernels::shatter::SweepFrame,
) -> Option<Vec<[i32; 3]>> {
    use legaia_render_kernels::shatter::{shard_eye_point, shatter_eye_corners};
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle {
        return None;
    }
    let (positions, indices, object_ids) = mesh;
    let (pos, angles, scale) = battle_body_gte_inputs(world, actor_idx)?;
    let gte =
        legaia_render_kernels::gte::ActorGtePlace::battle(cam).bones_at(pos, angles, scale, bones);
    if object_ids.iter().any(|&o| o as usize >= gte.len()) {
        return None;
    }
    Some(shatter_eye_corners(
        positions,
        indices,
        object_ids,
        input,
        sweep_of,
        |o, v, off| shard_eye_point(&gte[o as usize], v, off),
    ))
}

/// Plan this frame's arts after-image ghosts - the engine seat of the
/// retail per-actor walk `FUN_80049348` (see
/// [`legaia_engine_battle::battle_afterimage`]). For every battle actor with a pose
/// history, sample the two rate-scheduled ring depths, keep the
/// ghost-eligible ones, and resolve each ghost's flat additive colour
/// (per-character base from the SCUS `0x80076908` table via the
/// present-party ordinal; monsters share the `0x80076914` word; each
/// drawn ghost decays by `0x101010`). Hosts draw each returned pose as
/// a flat-coloured additive copy of the actor's mesh, behind the live
/// body (retail pushes the ghost `0x50` OT buckets deeper).
// REF: FUN_80049348 (the walk; kernel in `legaia_engine_battle::battle_afterimage`)
pub fn battle_ghost_draws(world: &World) -> Vec<BattleGhostDraw> {
    ghost_draws(world, true)
}

/// [`battle_ghost_draws`] at the ring's own slots, never carried on the
/// smooth battle camera's phase: what the simulation side reads (the battle
/// link census that prices a frame's work), which must not move with a
/// presentation enhancement.
pub fn battle_ghost_draws_live(world: &World) -> Vec<BattleGhostDraw> {
    ghost_draws(world, false)
}

fn ghost_draws(world: &World, carry: bool) -> Vec<BattleGhostDraw> {
    use legaia_engine_battle::battle_afterimage as ai;
    let mut out = Vec::new();
    let per_frame = world.ghost_ring_slots_per_frame();
    let pose = world.battle_draw_pose();
    for (i, actor) in world.actors.iter().enumerate() {
        // The walk runs inside the draw tick `FUN_800480D8`, so a body the
        // tick does not draw leaves no ghosts: a seat taken off (a capture
        // module's creature, node `+0x10 |= 8`) keeps its history ring, and
        // drawing from it put PROT 0964's golem back on screen as two white
        // ghosts after its arm-5 pass. Nor does a body the render
        // dispatcher's near reject drops ahead of the tick
        // (`World::battle_body_dispatched`).
        if !actor.active
            || actor.battle_pose_history.is_empty()
            || battle_body_word_zero(actor)
            || !world.battle_body_dispatched(i, &pose)
        {
            continue;
        }
        let monster = world.battle_seat_walks_as_monster(i);
        let base = if monster {
            ai::GHOST_COLOR_MONSTER
        } else {
            *ai::GHOST_COLOR_PARTY
                .get(world.party_roster_slot(i))
                .unwrap_or(&ai::GHOST_COLOR_MONSTER)
        };
        let hist = &actor.battle_pose_history;
        let plans = ai::plan_ghosts(actor.battle.anim_rate.get(), monster, base, |depth| {
            // The depth past the ring reads no history (`ghost_depths`).
            depth < ai::HISTORY_DEPTH
                && hist
                    .get(per_frame * depth)
                    .map(|f| f.ghost_eligible)
                    .unwrap_or(false)
        });
        if plans.is_empty() {
            continue;
        }
        // The walk re-runs the mesh-variant swap per ghost with that
        // ghost's historical entry and cursor, into the live table
        // (`0x800494E0..0x80049504`); a scratch copy carries the writes
        // from ghost to ghost.
        let mut table = actor.battle_model_table.clone();
        let shatter = world.battle_actor_shatter(i);
        for p in plans {
            let Some(f) = hist.get(per_frame * p.depth) else {
                continue;
            };
            let drawn = ghost_model_step(&mut table, f);
            // Under the smooth battle camera the ghost trails the drawn body
            // on the same phase (`World::battle_ghost_carry`); live off.
            let carried = carry
                .then(|| world.battle_ghost_carry(i, f, hist.get(per_frame * (p.depth + 1))))
                .flatten();
            let mut pose = world.battle_ghost_pose(i, f);
            let pos = match carried {
                Some((pos, bones)) => {
                    if let Some(bones) = bones {
                        pose.bone_outputs = bones;
                    }
                    pos
                }
                None => f.pos,
            };
            out.push(BattleGhostDraw {
                actor_slot: i as u8,
                pos,
                pose,
                color: p.color,
                drawn,
                monster_parts: (monster && table.is_none()).then_some(f.variant_track.stream_parts),
                morphs: f.morphs.clone(),
                shatter,
            });
        }
    }
    out
}

/// Whether a body's tint pass leaves its colour word's low 24 bits zero: the
/// hide (`+0x04 = 0`, `+0x21C = 0xFF`) or a fade run down to black. The draw
/// tick `FUN_800480D8` then skips the after-image walk with the rest of the
/// body (`bne v0,zero,0x80048244` at `0x800481CC`), so a cast module that
/// hides its caster takes the caster's ghosts off the stage too. The engine's
/// resting word is `0` under flag `0` where retail's is the neutral
/// `0x20080200`, and that body draws.
fn battle_body_word_zero(actor: &legaia_engine_core::world::Actor) -> bool {
    actor.battle.render_color == 0 && actor.battle.render_flag != 0
}

/// The objects actor `i`'s live body draws this frame, indexed by TMD
/// object; `None` draws every object.
///
/// The draw tick `FUN_800480D8` runs the after-image walk
/// (`jal 0x80049348` at `0x80048254`) before the live draw pass
/// (`0x800482E0` / `0x800482F8`), and the walk's per-ghost swap writes the
/// **live** model table without restoring it - only the node's entry
/// `+0x4C` and cursor `+0x68` come back (`0x80049558` / `0x80049568`). So
/// on a frame that draws ghosts the live body draws the table the last
/// ghost left, over the live stream's channels.
// REF: FUN_800480D8, FUN_80049348
pub fn battle_live_drawn_objects(world: &World, i: usize) -> Option<Vec<bool>> {
    let actor = world.actors.get(i)?;
    let (table, ghosted) = battle_live_model_table(world, i)?;
    if !ghosted {
        return actor.battle_drawn_objects.clone();
    }
    let parts = actor
        .battle_animation
        .as_ref()
        .map(|p| p.variant_track().stream_parts)
        .unwrap_or(0);
    if parts == 0 {
        return None;
    }
    Some(table.drawn_objects(usize::from(parts)))
}

/// [`battle_live_drawn_objects`] over a mesh of `n_objects` TMD objects,
/// with a monster's channels bounded too.
///
/// `FUN_80048A08` draws as many channels as the playing stream has parts
/// (the loop bound is `**(node[+0x4C] + 0x88)`, read at `0x80048B2C` and
/// again at `0x80049020`), each with the object the node's per-channel table
/// names, and a monster's table stays the registration identity. So a
/// monster whose TMD carries more objects than the playing stream has parts
/// draws only the first `parts`: Koru's sixteenth object is a staff that
/// only his 16-part action `0x15` poses, and every other clip, the 15-part
/// idle among them, leaves it undrawn (`koru_strip_forced`). Undrawn, the
/// port stood it unposed at the body's origin, a rod through the hood.
// REF: FUN_80048A08
pub fn battle_drawn_objects(world: &World, i: usize, n_objects: usize) -> Option<Vec<bool>> {
    if let Some(d) = battle_live_drawn_objects(world, i) {
        return Some(d);
    }
    let actor = world.actors.get(i)?;
    // A summon creature is drawn by the same pass under the same bound: Ozma's
    // clips 2 and 3 are 15 parts over 21 objects, and a retail table of arm 21
    // holds none of the shell the tail objects are.
    if actor.battle_monster_id.is_none() && world.casting.summon_actor_slot != Some(i as u8) {
        return None;
    }
    let parts = usize::from(
        actor
            .battle_animation
            .as_ref()?
            .variant_track()
            .stream_parts,
    );
    let swap = world
        .casting
        .creature_channel_object
        .filter(|_| world.casting.summon_actor_slot == Some(i as u8));
    if (parts == 0 || parts >= n_objects) && swap.is_none() {
        return None;
    }
    let mut drawn: Vec<bool> = (0..n_objects)
        .map(|o| parts == 0 || parts >= n_objects || o < parts)
        .collect();
    if let Some((channel, object)) = swap {
        if let Some(d) = drawn.get_mut(usize::from(channel)) {
            *d = false;
        }
        if let Some(d) = drawn.get_mut(usize::from(object)) {
            *d = true;
        }
    }
    Some(drawn)
}

/// The channel each TMD object of actor `i`'s live body is drawn in
/// (indexed by object), off the same live table as
/// [`battle_live_drawn_objects`]: a variant swapped into an
/// attach-bone channel answers that channel. The draw pass's per-channel
/// rules (the Rot limb dimming tests the channel counter
/// `FUN_80048A08` loops on) read objects through this. `None` for an
/// actor with no model table, whose objects are their own channels.
pub fn battle_live_object_channels(world: &World, i: usize) -> Option<Vec<u32>> {
    let (table, _) = battle_live_model_table(world, i)?;
    let mut out: Vec<u32> = (0..table.table.len() as u32).collect();
    // Earlier channels win, as the draw pass meets them first; an
    // object no channel names keeps its own index (it is not drawn).
    for (c, &o) in table.table.iter().enumerate().rev() {
        if let Some(slot) = out.get_mut(o as usize) {
            *slot = c as u32;
        }
    }
    Some(out)
}

/// The channel each object of actor `i`'s body is drawn in, when that is not
/// the order the TMD stores the drawn objects in; `None` when it is, which is
/// every body with no variant swapped in.
///
/// `FUN_80048A08` walks channels (`s3`, stepped at `0x80049024`) and links
/// each channel's object as it goes, so within one ordering-table entry an
/// earlier channel paints over a later one. A swapped-in variant is stored
/// past the bones but takes its attach bone's place in that walk. A mesh built
/// object by object goes through [`order_by_channel`] to stand the same way.
// REF: FUN_80048A08
pub fn battle_object_draw_order(world: &World, i: usize, n_objects: usize) -> Option<Vec<u32>> {
    let channels = battle_live_object_channels(world, i).or_else(|| {
        let (channel, object) = world
            .casting
            .creature_channel_object
            .filter(|_| world.casting.summon_actor_slot == Some(i as u8))?;
        let mut out: Vec<u32> = (0..n_objects as u32).collect();
        *out.get_mut(usize::from(object))? = u32::from(channel);
        Some(out)
    })?;
    let drawn = battle_drawn_objects(world, i, n_objects);
    let in_order = channels
        .iter()
        .enumerate()
        .filter(|(o, _)| {
            drawn
                .as_ref()
                .is_none_or(|d| d.get(*o).copied().unwrap_or(true))
        })
        .map(|(_, &c)| c)
        .is_sorted();
    (!in_order).then_some(channels)
}

/// Put a mesh's triangles in channel order: `object_ids` names each vertex's
/// object and `channels` each object's channel. The triangles of one object
/// keep their order, so a quad's pair stays a pair.
pub fn order_by_channel(indices: &mut Vec<u32>, object_ids: &[u32], channels: &[u32]) {
    let channel = |t: &[u32; 3]| {
        object_ids
            .get(t[0] as usize)
            .and_then(|&o| channels.get(o as usize))
            .copied()
            .unwrap_or(u32::MAX)
    };
    let mut tris: Vec<[u32; 3]> = indices.as_chunks::<3>().0.to_vec();
    tris.sort_by_key(channel);
    *indices = tris.into_flattened();
}

/// Actor `i`'s model table as the live draw reads it, and whether the
/// after-image walk re-ran the swap into it this frame.
fn battle_live_model_table(
    world: &World,
    i: usize,
) -> Option<(
    std::borrow::Cow<'_, legaia_engine_battle::battle_attach_swap::BattleModelTable>,
    bool,
)> {
    use legaia_engine_battle::battle_afterimage as ai;
    let actor = world.actors.get(i)?;
    let mut table = std::borrow::Cow::Borrowed(actor.battle_model_table.as_ref()?);
    let hist = &actor.battle_pose_history;
    let per_frame = world.ghost_ring_slots_per_frame();
    let monster = actor.battle_monster_id.is_some();
    let plans = ai::plan_ghosts(actor.battle.anim_rate.get(), monster, [0; 3], |depth| {
        depth < ai::HISTORY_DEPTH
            && hist
                .get(per_frame * depth)
                .map(|f| f.ghost_eligible)
                .unwrap_or(false)
    });
    for p in &plans {
        if let Some(f) = hist.get(per_frame * p.depth)
            && f.variant_track.stream_parts != 0
        {
            table.to_mut().step(
                &f.variant_track.windows,
                f.frame,
                f.variant_track.stream_parts,
            );
        }
    }
    Some((table, !plans.is_empty()))
}

/// Plan this frame's weapon-trail sweeps - the engine seat of the
/// retail trigger `FUN_8005112C` + sweep driver `FUN_80048310`
/// (kernels in `legaia_render_kernels::battle_trail`; geometry emission in
/// `legaia_render_kernels::battle_trail`).
///
/// For each party battle actor whose committed clip's `+0x77`
/// identity byte matches its character's trigger row, decode the playing
/// clip at the driver's rewound cursors
/// (`legaia_render_kernels::battle_trail::sweep_cursors`: the live cursor,
/// then `2 * record[+0x78]` back a step, down to the clip's start), up to
/// the 16-step budget or a pose without the trigger's control points.
/// A sweep below two steps draws nothing (`FUN_80048310`'s
/// `slti 0x2` gate).
// PORT: FUN_8005112C (trigger; table in `render-kernels::battle_trail`)
// REF: FUN_80048310 (sweep capture; the cursor walk is
// `render-kernels::battle_trail::sweep_cursors`)
pub fn battle_weapon_trail_draws(world: &World) -> Vec<BattleWeaponTrailDraw> {
    battle_weapon_trail_sweeps(world).0
}

/// The capture walks of this frame's weapon-trail sweeps: each triggered
/// sweep's decoded stream size and the cursors the sweep driver decodes the
/// playing clip at again, whether or not the sweep reaches the two steps a
/// band needs. What the walk costs is
/// `legaia_engine_battle_loop::derived_cost::trail_sweep_cycles`.
// REF: FUN_80048310 (`jal 0x8004998c` at `0x8004836C`)
pub fn battle_weapon_trail_sweep_walks(world: &World) -> Vec<(u32, Vec<i16>)> {
    battle_weapon_trail_sweeps(world).1
}

#[allow(clippy::type_complexity)]
fn battle_weapon_trail_sweeps(world: &World) -> (Vec<BattleWeaponTrailDraw>, Vec<(u32, Vec<i16>)>) {
    let mut out = Vec::new();
    let mut walks = Vec::new();
    for c in world.battle_weapon_trail_captures() {
        walks.push((c.parts, c.cursors));
        if c.steps.len() >= 2 {
            let stale = (c.steps.len() == 2).then(|| world.battle.trail_scratch[2]);
            out.push(BattleWeaponTrailDraw {
                actor_slot: c.actor_slot,
                steps: c.steps,
                rgb: c.rgb,
                stale,
            });
        }
    }
    (out, walks)
}

/// One ghost's re-run of the mesh-variant swap (`FUN_80049348` ->
/// `FUN_8004CCD4`) into the walk's running table, and the objects that
/// ghost's draw pass then draws over its own stream's channels.
fn ghost_model_step(
    table: &mut Option<legaia_engine_battle::battle_attach_swap::BattleModelTable>,
    f: &legaia_engine_core::world::BattleGhostFrame,
) -> Option<Vec<bool>> {
    let t = table.as_mut()?;
    let parts = f.variant_track.stream_parts;
    if parts == 0 {
        return None;
    }
    t.step(&f.variant_track.windows, f.frame, parts);
    Some(t.drawn_objects(usize::from(parts)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every piece a slab clip cuts a primitive into takes that primitive's
    /// place in its body's walk.
    #[test]
    fn a_clipped_primitives_pieces_keep_its_place() {
        // A quad over vertices 0..4, then a triangle, then another quad.
        let whole = [0, 1, 2, 1, 3, 2, 4, 5, 6, 7, 8, 9, 8, 10, 9];
        let sources = [0, 1, 3, 0, 3, 2, 7, 8, 10];
        assert_eq!(table_clip_source_prims(&whole, &sources), vec![0, 0, 2]);
    }

    /// A variant stored past the bones takes its channel's place, whole: its
    /// triangles keep their own order.
    #[test]
    fn a_swapped_variant_links_in_its_channel() {
        let object_ids = [0, 0, 0, 1, 1, 1, 2, 2, 2, 2];
        let mut indices = vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 8, 7, 9];
        order_by_channel(&mut indices, &object_ids, &[0, 2, 1]);
        assert_eq!(indices, [0, 1, 2, 6, 7, 8, 8, 7, 9, 3, 4, 5]);
    }

    /// A ghost's untextured packets carry ABE and ABR 1 over whatever rule the
    /// body's texpage left, and keep a colour a corner: bank 2 holds bank 1's
    /// untextured leaves.
    #[test]
    fn a_ghosts_untextured_half_is_additive_and_keeps_its_corners() {
        let mut mesh = legaia_tmd::mesh::ColorMesh {
            positions: vec![[0.0; 3]; 3],
            colors: vec![[8, 9, 10], [20; 3], [30; 3]],
            indices: vec![0, 1, 2],
            blend: vec![0, 1 << 5, 0],
        };
        ghost_color_words(&mut mesh);
        let additive = legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT | 1 << 5;
        assert_eq!(mesh.blend, [additive; 3]);
        assert_eq!(mesh.colors, [[8, 9, 10], [20; 3], [30; 3]]);
    }
}

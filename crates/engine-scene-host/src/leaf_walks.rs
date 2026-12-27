//! The two renderers a battle draw can take in place of the prim dispatcher,
//! walked primitive by primitive for the frame's price: the table renderer
//! `FUN_8002735C` (a floor-clipped body, a part or built node whose `+0x42` is
//! raised) and the shatter renderer `FUN_80029888` (one whose `+0x7A` is up).
//! The prices are `legaia_engine_battle_loop::derived_cost`'s.

use crate::battle_link_census::{LinkMesh, LinkObject, gte_corner};
use glam::Mat4;
use legaia_engine_battle_loop::derived_cost::{self as dc, DerivedUnits, Shard};
use legaia_render_kernels::shatter::{
    ShatterInput, ShatterObject, SweepFrame, shard_in_depth_window,
};

/// An object's pose: its bone, whether the bone's angles turn it, and the
/// object-space-to-clip matrix above it.
#[derive(Clone, Copy)]
pub(crate) struct ObjectPose<'a> {
    pub bone: Option<&'a ([i16; 3], [i16; 3])>,
    pub rotate: bool,
    pub mvp: &'a Mat4,
}

impl ObjectPose<'_> {
    /// `p` in the body's space.
    fn place(&self) -> impl Fn([f32; 3]) -> [f32; 3] {
        const A2R: f32 = std::f32::consts::TAU / 4096.0;
        let (pos, trig) = match self.bone {
            Some((p, r)) if self.rotate => {
                let [(sx, cx), (sy, cy), (sz, cz)] = r.map(|a| (f32::from(a) * A2R).sin_cos());
                (p.map(f32::from), Some([cx, sx, cy, sy, cz, sz]))
            }
            Some((p, _)) => (p.map(f32::from), None),
            None => ([0.0; 3], None),
        };
        move |v| {
            let r = match trig {
                Some([cx, sx, cy, sy, cz, sz]) => {
                    legaia_tmd::mesh::rot_zyx(v, cx, sx, cy, sy, cz, sz)
                }
                None => v,
            };
            std::array::from_fn(|i| r[i] + pos[i])
        }
    }
}

/// `[x, y, w]` of body-space point `p` under `m`.
fn clip_of(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    let c = m.mul_vec4(glam::Vec3::from(p).extend(1.0));
    [c.x, c.y, c.w]
}

/// The winding test's area over three screen corners (`NCLIP`): negative
/// turns away.
fn nclip(c: [(i32, i32, i32); 3]) -> i64 {
    let [(ax, ay, _), (bx, by, _), (cx, cy, _)] =
        c.map(|(x, y, z)| (i64::from(x), i64::from(y), z));
    ax * by + bx * cy + cx * ay - ax * cy - bx * ay - cx * by
}

/// The table renderer over one object: `keeps` answers for a posed corner
/// whether the slab keeps it. Counts the primitives' fates beside the price.
///
/// REF: FUN_8002735C
pub(crate) fn table_object(
    o: &LinkObject,
    pose: ObjectPose,
    keeps: impl Fn([f32; 3]) -> bool,
    units: &mut DerivedUnits,
) {
    let place = pose.place();
    let corners: Vec<((i32, i32, i32), bool)> = o
        .verts
        .iter()
        .map(|&v| {
            let p = place(v);
            (gte_corner(clip_of(pose.mvp, p)), keeps(p))
        })
        .collect();
    let mut cycles = dc::TABLE_OBJECT_CYCLES.0
        + dc::TABLE_OBJECT_CYCLES.1
        + dc::TABLE_OBJECT_CYCLES.2 * o.groups;
    for p in &o.prims {
        let at = |i: usize| corners[usize::from(p.v[i])];
        let n = if p.quad { 4 } else { 3 };
        let kept: [bool; 4] = std::array::from_fn(|i| i < n && at(i).1);
        cycles += if nclip([at(0).0, at(1).0, at(2).0]) < 0 {
            dc::TABLE_CULLED_CYCLES
        } else {
            dc::table_prim_cycles(p.quad, p.cued(), kept)
        };
    }
    units.table_walk_cycles += cycles;
}

/// The table renderer over a built node's one object of `quads` quads, each
/// at the price of one the winding test drops.
pub(crate) fn table_node(quads: u32, units: &mut DerivedUnits) {
    units.table_walk_cycles += dc::TABLE_OBJECT_CYCLES.0
        + dc::TABLE_OBJECT_CYCLES.1
        + dc::TABLE_OBJECT_CYCLES.2
        + quads * dc::TABLE_CULLED_CYCLES;
}

/// What `kept` of [`table_node`]'s quads cost over that: past the winding
/// test, whole.
pub(crate) fn table_node_kept(kept: u32, units: &mut DerivedUnits) {
    units.table_walk_cycles +=
        kept * (dc::table_prim_cycles(true, true, [true; 4]) - dc::TABLE_CULLED_CYCLES);
}

fn shatter_object_cycles(groups: u32, shrinks: bool) -> u32 {
    let (fixed, group, shrink) = dc::SHATTER_OBJECT_CYCLES;
    fixed + group * groups + if shrinks { shrink } else { 0 }
}

/// The shatter renderer over the drawn objects of `mesh`. `sweep` is an
/// object's sweep frame.
///
/// REF: FUN_80029888, FUN_80029DD8
pub(crate) fn shatter_mesh(
    mesh: &LinkMesh,
    drawn: Option<&[bool]>,
    bones: Option<&[([i16; 3], [i16; 3])]>,
    mvp: &Mat4,
    input: &ShatterInput,
    sweep: impl Fn(u32) -> SweepFrame,
    units: &mut DerivedUnits,
) {
    let shrinks = input.word & legaia_render_kernels::shatter::FLAG_SHRINK != 0;
    for (oi, o) in mesh.objects.iter().enumerate() {
        if drawn.is_some_and(|d| !d.get(oi).copied().unwrap_or(false)) {
            continue;
        }
        let pose = ObjectPose {
            bone: bones.and_then(|b| b.get(oi)),
            rotate: true,
            mvp,
        };
        let place = pose.place();
        let mut shatter = ShatterObject::new(input.word, &input.row, sweep(oi as u32));
        let local = |i: u16| -> [i16; 3] {
            o.verts[usize::from(i)].map(|x| x.round().clamp(-32768.0, 32767.0) as i16)
        };
        let mut shard = |v: [u16; 3]| {
            let v = v.map(local);
            let past = shatter.past_front(v);
            let sz = shatter
                .triangle(v)
                .map(|c| gte_corner(clip_of(mvp, place(c.map(|x| x as f32)))).2);
            Shard {
                past,
                linked: shard_in_depth_window(sz),
            }
        };
        let mut cycles = shatter_object_cycles(o.groups, shrinks);
        for p in &o.prims {
            let first = shard([p.v[0], p.v[1], p.v[2]]);
            cycles += if p.quad {
                let second = shard([p.v[1], p.v[2], p.v[3]]);
                dc::shatter_prim_cycles(p.cued(), &[first, second])
            } else {
                dc::shatter_prim_cycles(p.cued(), &[first])
            };
        }
        units.shatter_path_cycles += cycles;
        if input.word & legaia_render_kernels::shatter::SWEEP != 0 {
            units.shatter_sweep_cycles += cycles;
        }
    }
}

/// The shatter renderer over a built node's one object of `quads` quads,
/// every shard on the default path and linked.
pub(crate) fn shatter_node(quads: u32, units: &mut DerivedUnits) {
    let on = Shard {
        past: None,
        linked: true,
    };
    units.shatter_path_cycles +=
        shatter_object_cycles(1, false) + quads * dc::shatter_prim_cycles(true, &[on, on]);
}

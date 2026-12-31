//! The GPU draw mode each textured packet of a battle frame's ordering
//! table leaves behind, for the packets that bring none.
//!
//! A textured polygon's page word rewrites the GPU's texpage register, its
//! semi-transparency rule (ABR, bits `5..=6`) with it. An untextured one
//! carries no page, so a semi-transparent `POLY_F*` / `POLY_G*` blends by
//! the rule the packet drawn before it left. The weapon trail's bands
//! (`FUN_800485BC`, command `0x3B`, no draw mode linked beside them) are
//! such packets: a band behind its owner's body averages (`B/2 + F/2`, the
//! rule a body's pages name), one behind a body's ground shadow subtracts
//! (`B - F`, the shadow's word `0x8A000000`), one behind an after-image adds.
//! So are the untextured primitives of a battle body whose colour word blends
//! (the near-camera pass, the capture fade): most follow a packet of their own
//! body, and one behind a subtracting ray subtracts. So are those of an
//! after-image ghost, whose word always blends: over a ground shadow they
//! subtract.
//!
//! The walk order is the table's: the farthest entry first, and inside one
//! entry the last link first (`AddPrim` prepends). So the packet drawn
//! just before a link at entry `e` is the oldest link made after it on `e`
//! itself, or failing that the oldest link of the nearest entry behind.
//!
//! [`frame_draw_modes`] walks every textured packet the frame links, each at
//! the entry its leaf computes from the GTE's integer corners, and runs only
//! while a trail or such a body draws. Not walked: the screen-space packets (the streak
//! ribbons, the fades' draw modes, the HUD, which links nearer than any
//! band).
//!
//! REF: FUN_800485BC, FUN_80043390, FUN_800480D8

pub mod map_display;

use glam::Mat4;
use legaia_engine_battle_loop::battle_state::BodyDrawModes;
use legaia_engine_core::world::World;
use legaia_engine_field::camera_frame::{BattleLinkClass, BodyLink, battle_body_link_rank};
use legaia_engine_system::gpu_draw_cost::Faces;
use legaia_render_kernels::gte::{ActorGtePlace, PartCameraPose, gte_divide};

use crate::battle_link_census::{
    BattleLinkGeometry, LeafBank, LinkMesh, LinkObject, LinkSinks, body_key, gte_corner,
    stage_model, tally_retail,
};

/// One textured packet's link: where it stands in the frame's draw order and
/// the rule its page leaves in the register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct PageLink {
    entry: i32,
    /// The draw's place in the frame's link order
    /// (`camera_frame::battle_body_link_rank` and the classes).
    rank: u32,
    /// The packet's place in its draw.
    seq: u32,
    abr: u8,
}

impl PageLink {
    /// The fields' own order as one number; `seq` is each link's own, so the
    /// rule behind it never decides.
    fn order(&self) -> u128 {
        let entry = u128::from(self.entry as u32 ^ 0x8000_0000);
        entry << 64 | u128::from(self.rank) << 32 | u128::from(self.seq)
    }
}

/// How a draw's textured packets link and what its colour word does to their
/// pages.
#[derive(Debug, Clone, Copy, Default)]
pub struct PageDraw {
    pub rank: u32,
    /// Entries added to every link: an after-image's table base stands `20`
    /// words deeper (`0x80048E60..0x80048E80`).
    pub deeper: i32,
    /// The word carries `0x10000000`: the packets link at their farthest
    /// corner.
    pub far_corner: bool,
    /// The colour word's ABR, ORed into each page
    /// (`0x80043504..0x8004350C`).
    pub abr: u8,
    /// The draw goes through the table renderer, which puts [`Self::abr`] in
    /// the page's place (`battle_body_blend::table_page_word`).
    pub replaces: bool,
    /// The body slot, and the ghost of it, whose untextured primitives want
    /// their modes.
    pub wants: Option<(u8, Option<u8>)>,
}

/// An untextured primitive of a wanted body and where it stands in the draw
/// order.
#[derive(Debug, Clone, Copy)]
struct OpenLink {
    slot: u8,
    ghost: Option<u8>,
    object: u8,
    /// Its place in the walk, `None` for one its leaf drops.
    at: Option<(i32, u32, u32)>,
}

impl PageDraw {
    /// A draw at `rank` under colour word `word`.
    pub fn of_word(rank: u32, word: u32) -> Self {
        Self {
            rank,
            deeper: 0,
            far_corner: word & 0x1000_0000 != 0,
            abr: ((word >> 24) & 3) as u8,
            replaces: false,
            wants: None,
        }
    }
}

/// The textured links of one frame.
#[derive(Debug, Default)]
pub struct DrawModeWalk {
    links: Vec<PageLink>,
    open: Vec<OpenLink>,
    draw: PageDraw,
    object: u8,
    sorted: bool,
}

impl DrawModeWalk {
    pub fn clear(&mut self) {
        self.links.clear();
        self.open.clear();
        self.sorted = true;
    }

    /// The draw the following [`Self::link`] calls belong to.
    pub fn begin(&mut self, draw: PageDraw) {
        self.draw = draw;
    }

    /// Link one textured packet of the current draw, its corners' `SZ` and
    /// its page word. `otz` is the leaf's `AVSZ` mean, in the byte offsets
    /// the table is indexed by.
    pub fn link(&mut self, otz: i64, farthest_sz: i32, tsb: u16) {
        self.links.push(PageLink {
            entry: self.entry(otz, farthest_sz),
            rank: self.draw.rank,
            seq: self.links.len() as u32,
            abr: self.draw.abr
                | if self.draw.replaces {
                    0
                } else {
                    ((tsb >> 5) & 3) as u8
                },
        });
        self.sorted = false;
    }

    fn entry(&self, otz: i64, farthest_sz: i32) -> i32 {
        let at = if self.draw.far_corner {
            i64::from(farthest_sz >> 2)
        } else {
            otz
        };
        (at >> 2) as i32 + self.draw.deeper
    }

    /// One untextured primitive of the current draw, in the object's own
    /// order: linked at `(otz, farthest SZ)`, or dropped by its leaf.
    pub fn untextured(&mut self, linked: Option<(i64, i32)>) {
        let Some((slot, ghost)) = self.draw.wants else {
            return;
        };
        let at = linked.map(|(otz, far)| {
            (
                self.entry(otz, far),
                self.draw.rank,
                self.links.len() as u32,
            )
        });
        self.open.push(OpenLink {
            slot,
            ghost,
            object: self.object,
            at,
        });
    }

    /// The wanted bodies' untextured primitives with the rule each draws
    /// under, in link order a body at a time.
    fn body_modes(&mut self) -> Vec<BodyDrawModes> {
        if self.open.is_empty() {
            return Vec::new();
        }
        self.sort();
        let mut out: Vec<BodyDrawModes> = Vec::new();
        for o in &self.open {
            let mode = o.at.and_then(|at| {
                let i = self
                    .links
                    .partition_point(|l| (l.entry, l.rank, l.seq) < at);
                self.links.get(i).map(|l| l.abr)
            });
            if out
                .last()
                .is_none_or(|b| (b.slot, b.ghost) != (o.slot, o.ghost))
            {
                out.push(BodyDrawModes {
                    slot: o.slot,
                    ghost: o.ghost,
                    prims: Vec::new(),
                });
            }
            if let Some(b) = out.last_mut() {
                b.prims.push((o.object, mode));
            }
        }
        out
    }

    fn sort(&mut self) {
        if !self.sorted {
            self.links.sort_unstable_by_key(PageLink::order);
            self.sorted = true;
        }
    }

    /// The rule in the register when a packet linked at `entry` draws, its
    /// own draw standing just ahead of `rank` in the link order. `None` when
    /// no textured packet draws before it.
    pub fn mode_before(&mut self, entry: i32, rank: u32) -> Option<u8> {
        self.sort();
        let at = self
            .links
            .partition_point(|l| (l.entry, l.rank) < (entry, rank));
        self.links.get(at).map(|l| l.abr)
    }
}

/// The entries an after-image's table base stands behind its body's (`0x50`
/// bytes, `0x80048E60..0x80048E80`).
const GHOST_ENTRIES_DEEPER: i32 = 20;

/// The entries a node's or part's table base stands past the frame's: ten
/// nearer under `+0x10 & 0x80800000` (`0x28` bytes, `FUN_8001ADA4` at
/// `0x8001B204..0x8001B21C`).
const fn near_entries(near_buckets: bool) -> i32 {
    if near_buckets { -10 } else { 0 }
}

/// An eye-space point as `RTPS` leaves it: the screen pair and `SZ`.
fn eye_corner(h: u16, e: [i32; 3]) -> (i32, i32, i32) {
    let sz = e[2].clamp(0, 0xFFFF);
    let q = if 2 * sz > i32::from(h) {
        gte_divide(h, sz as u16).0
    } else {
        0x1FFFF
    };
    let at = |ofs: i32, c: i32| {
        let s = (i64::from(c.clamp(-0x8000, 0x7FFF)) * q) >> 16;
        (s as i32 + ofs).clamp(-0x400, 0x3FF)
    };
    (at(160, e[0]), at(114, e[1]), sz)
}

/// Link one object's primitives off its projected corners.
fn link_object(
    obj: &LinkObject,
    corners: &[(i32, i32, i32)],
    faces: Faces,
    offscreen: bool,
    walk: &mut DrawModeWalk,
) {
    let sinks = LinkSinks {
        pages: Some(walk),
        ..Default::default()
    };
    tally_retail(obj, corners, faces, offscreen, LeafBank::Cued, false, sinks);
}

/// A posed body's drawn objects, each through its bone's GTE state.
fn link_body(
    mesh: &LinkMesh,
    place: &ActorGtePlace,
    (pos, angles, scale): ([f32; 3], [u16; 3], f32),
    bones: &[([i16; 3], [i16; 3])],
    drawn: Option<&[bool]>,
    faces: Faces,
    walk: &mut DrawModeWalk,
) {
    let gte = place.bones_at(pos, angles, scale, bones);
    for (oi, o) in mesh.objects.iter().enumerate() {
        if drawn.is_some_and(|d| !d.get(oi).copied().unwrap_or(false)) {
            continue;
        }
        let Some(bone) = gte.get(oi) else {
            continue;
        };
        let corners: Vec<_> = o
            .verts
            .iter()
            .map(|v| eye_corner(place.gte_h(), bone.eye_point(v.map(|c| c as i16))))
            .collect();
        walk.object = oi as u8;
        link_object(o, &corners, faces, false, walk);
    }
}

/// A node's built mesh: four vertices a quad, or three a triangle.
fn link_built_mesh(
    mut mesh: legaia_tmd::mesh::VramMesh,
    eye: &[[f32; 3]],
    culled_under: Option<&Mat4>,
    walk: &mut DrawModeWalk,
) {
    let quads = mesh.positions.len() * 6 == mesh.indices.len() * 4;
    if let Some(m) = culled_under {
        legaia_engine_world_views::effect_draws::retail_front_faces(&mut mesh, &m.to_cols_array());
    }
    let n = if quads { 4 } else { 3 };
    let mut last = None;
    for t in mesh.indices.as_chunks::<3>().0 {
        let (prim, c) = if quads {
            let at = t[0] as usize / 4;
            (at, std::array::from_fn(|k| at * 4 + k))
        } else {
            (t[0] as usize, [t[0], t[1], t[2], t[2]].map(|i| i as usize))
        };
        if last.replace(prim) == Some(prim) {
            continue;
        }
        let sz = c.map(|i| eye.get(i).map_or(0, |e| (e[2] as i32).clamp(0, 0xFFFF)));
        let sum: i64 = sz[..n].iter().map(|&z| i64::from(z)).sum();
        let otz = (if quads { 0x100 } else { 0x155 } * sum) >> 12;
        if otz >= 0x10 {
            let far = sz[..n].iter().copied().max().unwrap_or(0);
            walk.link(otz, far, mesh.cba_tsb[c[0]][1]);
        }
    }
}

/// The draw modes this frame's packets without one blend under: each quad of
/// the weapon-trail bands in emission order (`BattleState::trail_draw_modes`),
/// and each untextured primitive of the bodies whose colour word blends and of
/// the after-image ghosts (`BattleState::body_draw_modes`). The frame's textured links are walked as
/// the GPU reads them, and not at all when neither draws.
pub fn frame_draw_modes(
    world: &World,
    geom: &BattleLinkGeometry,
    walk: &mut DrawModeWalk,
) -> (Vec<u8>, Vec<BodyDrawModes>) {
    use legaia_engine_camera::projection::{BATTLE_WORLD_SCALE, battle_vp};
    use legaia_engine_world_views::battle_draws as bd;
    let bands = legaia_engine_world_views::screen_passes::weapon_trail_links(world);
    let pose = world.battle_cam_pose();
    let plan_of = |i: usize| {
        world.battle_actor_draw_plan(
            i,
            Some(&pose),
            BATTLE_WORLD_SCALE,
            world.battle.stage_outdoor,
        )
    };
    let untextured: Vec<usize> = (0..world.actors.len())
        .filter(|&i| {
            body_key(world, i)
                .and_then(|k| geom.body(i, k))
                .is_some_and(LinkMesh::has_untextured)
        })
        .collect();
    let wants = |i: usize| {
        untextured.contains(&i)
            && !bd::battle_actor_table_rendered(world, i)
            && plan_of(i).is_some_and(|p| p.drawn && p.semi_mode().is_some())
    };
    let ghosts = bd::battle_ghost_draws_live(world);
    let ghost_wants = |g: &legaia_engine_core::world::BattleGhostDraw| {
        g.shatter.is_none() && untextured.contains(&usize::from(g.actor_slot))
    };
    if bands.is_empty() && !untextured.iter().any(|&i| wants(i)) && !ghosts.iter().any(ghost_wants)
    {
        return Default::default();
    }
    walk.clear();
    let place = ActorGtePlace::battle(&pose);
    let cam = Mat4::from_cols_array(&battle_vp(&pose, BATTLE_WORLD_SCALE, 320.0 / 240.0));

    // The pool's billboards, each at its centre's entry.
    walk.begin(PageDraw::of_word(BattleLinkClass::Pool.rank(), 0));
    for s in world.active_effect_sprites() {
        let sz = i32::from(place.billboard_centre(s.world_pos)[2]).max(0);
        walk.link(i64::from(sz >> 2), sz, s.packet_tsb());
    }

    // The bodies. Every body's word reaches the page: its ABR is ORed in
    // whether or not the word blends.
    for (i, a) in world.actors.iter().enumerate() {
        if a.tmd_binding.is_none() || !world.actor_slot_drawn(i) || world.battle_body_hidden(i) {
            continue;
        }
        let (Some(mesh), Some(plan), Some(inputs), Some(frame)) = (
            body_key(world, i).and_then(|k| geom.body(i, k)),
            plan_of(i).filter(|p| p.drawn),
            bd::battle_body_gte_inputs(world, i),
            a.pose_frame.as_ref(),
        ) else {
            continue;
        };
        walk.begin(PageDraw {
            replaces: a.battle.floor_clip,
            wants: wants(i).then_some((i as u8, None)),
            ..PageDraw::of_word(battle_body_link_rank(i, BodyLink::Body), plan.draw_colour)
        });
        let drawn = bd::battle_drawn_objects(world, i, mesh.object_count());
        let faces = Faces::of_word(plan.nclip_mode());
        let bones = frame.bone_outputs.as_slice();
        link_body(mesh, &place, inputs, bones, drawn.as_deref(), faces, walk);
    }
    let mut nth = (u8::MAX, 0);
    for g in &ghosts {
        nth = if nth.0 == g.actor_slot {
            (nth.0, nth.1 + 1)
        } else {
            (g.actor_slot, 0)
        };
        let i = usize::from(g.actor_slot);
        let (Some(mesh), Some((_, angles, scale))) = (
            body_key(world, i).and_then(|k| geom.body(i, k)),
            bd::battle_body_gte_inputs(world, i),
        ) else {
            continue;
        };
        let word = legaia_engine_battle::battle_afterimage::ghost_draw_word(g.color);
        walk.begin(PageDraw {
            deeper: GHOST_ENTRIES_DEEPER,
            wants: ghost_wants(g).then_some((g.actor_slot, Some(nth.1))),
            ..PageDraw::of_word(battle_body_link_rank(i, BodyLink::Ghosts), word)
        });
        let drawn = g.drawn_objects(mesh.object_count());
        let faces = Faces::of_word(g.nclip_mode());
        let inputs = (g.pos.map(|c| c as f32), angles, scale);
        let bones = g.pose.bone_outputs.as_slice();
        link_body(mesh, &place, inputs, bones, drawn.as_deref(), faces, walk);
    }

    // The backdrop pair's fixed shell. Its spun slot is left out.
    if world.battle_backdrop_cue().is_some()
        && let Some(st) = geom.stage.as_ref()
    {
        use crate::scene_host::backdrop_copy_nclip;
        walk.begin(PageDraw::of_word(BattleLinkClass::Stage.rank(), 0));
        let second = Mat4::from_scale(glam::Vec3::from(st.second.scale()));
        for (copy_b, model) in [(false, stage_model()), (true, stage_model() * second)] {
            let m = cam * model;
            let faces = Faces::of_word(backdrop_copy_nclip(st.second, copy_b));
            for o in &st.fixed.objects {
                let corners: Vec<_> = o
                    .verts
                    .iter()
                    .map(|v| {
                        let c = m * glam::Vec4::new(v[0], v[1], v[2], 1.0);
                        gte_corner([c.x, c.y, c.w])
                    })
                    .collect();
                link_object(o, &corners, faces, true, walk);
            }
        }
    }

    // The effect nodes, and the bodies' ground shadows.
    let part_cam = PartCameraPose::from_battle(&pose);
    let fx = legaia_engine_world_views::effect_draws::effect_model_draws_drawn(
        world,
        Some(&part_cam),
        Some(&place),
        plan_of,
    );
    let fx_cam = cam * Mat4::from_scale(glam::Vec3::splat(BATTLE_WORLD_SCALE));
    let rank = BattleLinkClass::Effect.rank();
    for p in &fx.parts {
        let (Some((_, mesh)), Some(gte)) = (geom.parts.get(&p.draw.model_index), p.gte.as_ref())
        else {
            continue;
        };
        walk.begin(PageDraw {
            rank,
            deeper: near_entries(p.draw.near_buckets),
            far_corner: p.far_corner,
            abr: p.draw.colour.abr,
            replaces: p.draw.object_effect_kind != 0,
            wants: None,
        });
        let faces = if p.single_sided {
            Faces::of_word(legaia_engine_core::world::BATTLE_BODY_NCLIP)
        } else {
            Faces::Both
        };
        let k = f32::from(p.draw.scale) / 4096.0;
        // A part whose morph lanes are armed links its morphed corners: a hit
        // star's rays reach far nearer and farther than the mesh at rest.
        let morphed = world.morphed_part_tmd(&p.draw).map(|g| g.tmd);
        for (oi, o) in mesh.objects.iter().enumerate() {
            let scaled: Vec<_> = match morphed.as_ref().and_then(|t| t.objects.get(oi)) {
                Some(m) if m.vertices.len() == o.verts.len() => m
                    .vertices
                    .iter()
                    .map(|v| [v.x, v.y, v.z].map(|c| f32::from(c) * k))
                    .collect(),
                _ => o.verts.iter().map(|v| v.map(|c| c * k)).collect(),
            };
            let corners: Vec<_> = gte
                .eye_points(&scaled)
                .into_iter()
                .map(|e| eye_corner(place.gte_h(), e.map(|c| c as i32)))
                .collect();
            link_object(o, &corners, faces, p.draw.colour.quads_off_screen, walk);
        }
    }
    for n in fx.kind4.into_iter().chain(fx.shadows) {
        let Some(gte) = n.gte.as_ref() else {
            continue;
        };
        walk.begin(PageDraw {
            rank: n
                .seat
                .map_or(rank, |i| battle_body_link_rank(i, BodyLink::Shadow)),
            deeper: near_entries(n.near_buckets),
            far_corner: n.far_corner,
            ..Default::default()
        });
        let eye = gte.eye_points(&n.mesh.positions);
        let m = fx_cam * Mat4::from_cols_array(&n.model);
        link_built_mesh(n.mesh, &eye, n.single_sided.then_some(&m), walk);
    }

    // A band's own link stands ahead of its owner's after-images: the draw
    // tick sweeps the trail first (`jal 0x8005112C` at `0x80048244`,
    // `jal 0x80049348` at `0x80048254`).
    let trail = bands
        .into_iter()
        .map(|(slot, entry)| {
            let rank = battle_body_link_rank(usize::from(slot), BodyLink::Ghosts);
            walk.mode_before(entry, rank).unwrap_or(0)
        })
        .collect();
    (trail, walk.body_modes())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sort's one number stands the links as their fields do.
    #[test]
    fn a_links_order_is_its_fields() {
        let links: Vec<PageLink> = [i32::MIN, -1, 0, 1, i32::MAX]
            .into_iter()
            .flat_map(|entry| [0, 7, u32::MAX].map(|rank| (entry, rank)))
            .flat_map(|(entry, rank)| {
                [0, 9, u32::MAX].map(|seq| PageLink {
                    entry,
                    rank,
                    seq,
                    abr: 0,
                })
            })
            .collect();
        for a in &links {
            for b in &links {
                assert_eq!(a.order().cmp(&b.order()), a.cmp(b));
            }
        }
    }

    /// The packet drawn just before a link is the oldest of the later links
    /// on its entry, else the oldest of the nearest entry behind.
    #[test]
    fn the_register_holds_the_packet_drawn_before() {
        let mut w = DrawModeWalk::default();
        w.clear();
        assert_eq!(w.mode_before(10, 4), None);
        // A pool sprite (additive) on the band's entry links first of all,
        // so it draws after the band.
        w.begin(PageDraw {
            rank: 0,
            ..Default::default()
        });
        w.link(10 * 4, 0, 1 << 5);
        assert_eq!(w.mode_before(10, 4), None);
        // The shadow (subtractive) two entries behind.
        w.begin(PageDraw::of_word(6, 0x8A00_0000));
        w.link(12 * 4 + 3, 0, 0);
        assert_eq!(w.mode_before(10, 4), Some(2));
        // The body on the band's own entry, first packet averaged.
        w.begin(PageDraw::of_word(5, 0x0080_8080));
        w.link(10 * 4, 0, 0);
        w.link(10 * 4, 0, 3 << 5);
        assert_eq!(w.mode_before(10, 4), Some(0));
        assert_eq!(w.mode_before(11, 4), Some(2));
    }

    /// A ghost links twenty entries deeper, a `0x10` word at its farthest
    /// corner.
    #[test]
    fn a_draws_word_places_its_links() {
        let mut w = DrawModeWalk::default();
        w.clear();
        w.begin(PageDraw {
            deeper: 20,
            ..PageDraw::of_word(1, 0x8500_0000)
        });
        w.link(30 * 4, 0, 0);
        assert_eq!(w.mode_before(50, 0), Some(1));
        assert_eq!(w.mode_before(51, 0), None);
        w.begin(PageDraw::of_word(2, 0x9200_0000));
        w.link(0, 70 * 16, 0);
        assert_eq!(w.mode_before(51, 0), Some(2));
        assert_eq!(w.mode_before(71, 0), None);
    }

    /// A near-linked part (`+0x10 & 0x80800000`) stands ten entries nearer,
    /// so its page is not in the register for a primitive on its mean's entry.
    #[test]
    fn a_near_linked_part_stands_ten_entries_nearer() {
        let mut w = DrawModeWalk::default();
        w.clear();
        w.begin(PageDraw {
            deeper: near_entries(true),
            ..PageDraw::of_word(9, 0x8100_0000)
        });
        w.link(30 * 4, 0, 0);
        assert_eq!(w.mode_before(20, 0), Some(1));
        assert_eq!(w.mode_before(21, 0), None);
        assert_eq!(near_entries(false), 0);
    }

    /// An untextured primitive takes the packet its own draw links next on
    /// its entry, another draw's when that one stands between, and none when
    /// its leaf drops it.
    #[test]
    fn an_untextured_primitive_takes_the_packet_drawn_before_it() {
        let mut w = DrawModeWalk::default();
        w.clear();
        w.begin(PageDraw {
            wants: Some((1, None)),
            ..PageDraw::of_word(5, 0x8000_0000)
        });
        w.link(10 * 4, 0, 1 << 5);
        w.untextured(Some((10 * 4, 0)));
        w.untextured(None);
        w.link(10 * 4, 0, 1 << 5);
        w.untextured(Some((10 * 4, 0)));
        // A ray linked after the body, on the same entry.
        w.begin(PageDraw::of_word(9, 0));
        w.link(10 * 4, 0, 2 << 5);
        w.untextured(Some((0, 0)));
        let got = w.body_modes();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].slot, 1);
        assert_eq!(got[0].prims, [(0, Some(1)), (0, None), (0, Some(2))]);
    }
}

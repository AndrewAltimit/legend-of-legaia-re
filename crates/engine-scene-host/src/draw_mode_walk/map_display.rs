//! The draw modes the map display's pointer blends under.
//!
//! The pointer is a move-VM part of flat untextured facets whose colour word
//! blends, so each facet takes the rule of the textured packet drawn just
//! before it in the frame's table: averaged behind a tree or a ground cell,
//! added behind a cloud or a light, subtracted behind one of Karisto's sea
//! shadows. [`MapDisplayGeometry`] holds what the kingdom links around it and
//! [`MapDisplayGeometry::pointer_modes`] walks a frame of it: the parts, the nodes, the
//! landmarks, the decoration cells, the ground cells and the fog halves, each
//! at the entry its leaf links it on (`AVSZ3` / `AVSZ4` at shift `3`,
//! `prim_near_reject::ot_entry_sz`; a ground cell at `(max SZ >> 5) + 14` and
//! a fog half at `(SZ - 0x10) >> 5`, `overworld_draw_order`), in the
//! overworld's link order.
//!
//! Not walked: the lead, whose body stands behind the pointer's farthest
//! facet, and the scripted actors (the carts and signs), so a facet just in
//! front of a sign takes the mode of whatever is behind it.
//!
//! REF: FUN_80043390, FUN_801F69D8, FUN_801F89B8

use std::collections::HashMap;

use glam::{Mat4, Vec3, Vec4};
use legaia_engine_core::world::World;
use legaia_engine_field::camera::FieldCullView;
use legaia_engine_field::camera_frame::{
    OVERWORLD_OT_SHIFT, OverworldLinkClass as Class, overworld_link_rank,
};
use legaia_engine_field::overworld_draw_order::ground_ot_index;
use legaia_engine_scene::field_env;
use legaia_engine_scene::field_view_window::{ViewCells, overworld_view_cells};
use legaia_engine_world_views::effect_draws::{FxModelDraws, FxPartModel};
use legaia_render_kernels::gte::{GteDrawCamera, GtePlacement, PartCameraPose, mvmva};
use legaia_render_kernels::prim_near_reject::{nclip, ot_entry_sz, quad_off_screen};

use super::{DrawModeWalk, OpenLink, PageLink};
use crate::battle_link_census::LinkMesh;

/// The entries `+0x10 & 0x00800000` brings a draw nearer.
const NEAR_ENTRIES: i32 = 10;

/// One stamp of the kingdom's pack.
struct Stamp {
    slot: usize,
    model: Mat4,
    /// The landmark's actor (`field_env::placed_object_key_of`).
    key: Option<usize>,
    cell: (u8, u8),
    far_corner: bool,
    view_skip: u16,
    decoration: bool,
    cull_radius: u8,
}

/// The cells the display's sweep walks: its own tile window
/// (`map_display::TILE_WINDOW`) about the survey's focus, inside the region
/// box `0x1F800384` holds while it is up (`00 00 7F 7F`).
pub fn swept_cells(focus: [i32; 3]) -> ViewCells {
    overworld_view_cells(&FieldCullView {
        window: legaia_engine_field::map_display::TILE_WINDOW,
        attr_box: [0, 0, 0x7F, 0x7F],
        focus_stored: [-focus[0], -focus[2]],
    })
}

/// What the kingdom's map links around the pointer, built once a scene.
#[derive(Default)]
pub struct MapDisplayGeometry {
    stamps: Vec<Stamp>,
    meshes: HashMap<usize, LinkMesh>,
    /// The meshes of more than one object, cut to the one a decoration draws
    /// (`field_env::lay_cell_meshes`).
    cell_meshes: HashMap<usize, LinkMesh>,
    /// The ground cells' corners and page words.
    ground: Vec<([[i16; 3]; 4], u16)>,
}

/// A pack slot's model, as the caller holds the scene's environment pack.
pub type PackModel<'a> = dyn Fn(usize) -> Option<(&'a legaia_tmd::Tmd, &'a [u8])> + 'a;

/// The untextured facets of one part, in the walk of its model: each with its
/// object and the rule in the register when it draws.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartModes {
    pub prims: Vec<(u8, Option<u8>)>,
}

impl PartModes {
    /// The rule of the `n`th untextured primitive of `object`.
    pub fn of(&self, object: usize, n: usize) -> Option<u8> {
        self.prims
            .iter()
            .filter(|(o, _)| usize::from(*o) == object)
            .nth(n)
            .and_then(|(_, m)| *m)
    }
}

/// A draw's place among the frame's links and what its colour word does.
#[derive(Clone, Copy)]
struct Draw {
    rank: u32,
    nearer: i32,
    far_corner: bool,
    abr: u8,
    /// The dispatcher's `NCLIP` test: off under a double-sided word.
    single_sided: bool,
    /// The part whose untextured primitives want their modes.
    part: Option<u8>,
}

impl MapDisplayGeometry {
    /// The kingdom's stamps and ground off its walk map, `slots` models in
    /// its pack.
    pub fn build(
        scene: &legaia_engine_scene::scene::Scene,
        index: &legaia_engine_scene::scene::ProtIndex,
        slots: usize,
        pack: &PackModel<'_>,
    ) -> Self {
        let mut out = Self::default();
        let env: Vec<usize> = (0..slots).collect();
        let lut = scene.field_floor_height_lut(index).ok().flatten();
        let binds = scene.field_object_binds(index).ok().flatten();
        let landmarks = scene.walk_object_placements(index).ok().flatten();
        let cells = scene.walk_decoration_placements(index).ok().flatten();
        for (list, decoration) in [(landmarks, false), (cells, true)] {
            let (draws, _) =
                field_env::resolve_placed_env_draws(&env, &list.unwrap_or_default(), lut, None);
            let keys =
                field_env::placed_object_keys(&draws, binds.as_ref().filter(|_| !decoration));
            for (d, key) in draws.iter().zip(keys) {
                let col = |v| Vec3::from(d.rotate(v)).extend(0.0);
                out.stamps.push(Stamp {
                    slot: d.env_slot,
                    model: Mat4::from_cols(
                        col([1.0, 0.0, 0.0]),
                        col([0.0, 1.0, 0.0]),
                        col([0.0, 0.0, 1.0]),
                        Vec4::new(d.world_x as f32, d.world_y as f32, d.world_z as f32, 1.0),
                    ),
                    key: key.filter(|_| !decoration),
                    cell: d.cell,
                    far_corner: d.far_corner_order,
                    view_skip: d.view_skip,
                    decoration,
                    cull_radius: d.cull_radius,
                });
            }
        }
        for slot in 0..slots {
            if let Some((tmd, raw)) = pack(slot) {
                out.meshes.insert(slot, LinkMesh::from_tmd(tmd, raw));
                if tmd.objects.len() > 1 {
                    let mut cut = tmd.clone();
                    cut.objects.truncate(1);
                    let cut = LinkMesh::from_tmd(&cut, raw);
                    out.cell_meshes.insert(slot, cut);
                }
            }
        }
        if let Ok(Some(hf)) = scene.walk_heightfield(index) {
            for (at, page) in hf
                .positions
                .as_chunks::<4>()
                .0
                .iter()
                .zip(hf.cba_tsb.as_chunks::<4>().0)
            {
                out.ground
                    .push((at.map(|p| p.map(|c| c.round() as i16)), page[0][1]));
            }
        }
        out
    }

    /// The modes of the untextured facets of each of the field's parts that has any and
    /// blends, by its place in the list. `cam` is the frame's camera over the
    /// raw retail frame and `gte` its registers; empty while the map display
    /// is shut.
    pub fn pointer_modes(
        &self,
        world: &World,
        cam: &Mat4,
        gte: &GteDrawCamera,
        part_cam: Option<&PartCameraPose>,
        fx: &FxModelDraws,
        walk: &mut DrawModeWalk,
    ) -> HashMap<usize, PartModes> {
        let wants = |p: &FxPartModel| {
            p.draw.colour.semi
                && self
                    .meshes
                    .get(&p.draw.model_index)
                    .is_some_and(LinkMesh::has_untextured)
        };
        if world.world_map.map_display.is_none() || !fx.field_parts.iter().any(wants) {
            return HashMap::new();
        }
        walk.clear();
        let effect = overworld_link_rank(Class::Effect, (0, 0));
        // The sprite, ribbon and ring nodes, Drake's clouds among them. They
        // stand ahead of the pointer in the node list: the display seats it
        // when it opens.
        for n in &fx.kind4 {
            let Some(at) = n.gte.as_ref() else {
                continue;
            };
            let eye = at.eye_points(&n.mesh.positions);
            let quads = n.mesh.positions.len() * 6 == n.mesh.indices.len() * 4;
            let mut last = None;
            for t in n.mesh.indices.as_chunks::<3>().0 {
                let first = if quads { t[0] / 4 * 4 } else { t[0] } as usize;
                if last.replace(first) == Some(first) {
                    continue;
                }
                let c: [usize; 4] = if quads {
                    std::array::from_fn(|k| first + k)
                } else {
                    [t[0], t[1], t[2], t[2]].map(|i| i as usize)
                };
                let sz = c.map(|i| (eye[i][2] as i32).clamp(0, 0xFFFF));
                let sides = if quads { 4 } else { 3 };
                // The leaf's own test (`FUN_80044798`): a cloud past the
                // screen's edge links no packet.
                let sxy = c.map(|i| {
                    let (x, y, _) = super::eye_corner(gte.view.h, eye[i].map(|v| v as i32));
                    [x, y]
                });
                if quads && quad_off_screen(sxy) {
                    continue;
                }
                let entry = ot_entry_sz(&sz[..sides], n.far_corner, OVERWORLD_OT_SHIFT);
                walk.links.push(PageLink {
                    entry: entry - if n.near_buckets { NEAR_ENTRIES } else { 0 },
                    rank: effect,
                    seq: walk.links.len() as u32,
                    abr: ((n.mesh.cba_tsb[c[0]][1] >> 5) & 3) as u8,
                });
            }
        }
        for (i, p) in fx.field_parts.iter().enumerate() {
            let (Some(mesh), Some(at)) = (self.meshes.get(&p.draw.model_index), p.gte.as_ref())
            else {
                continue;
            };
            let draw = Draw {
                rank: effect,
                nearer: if p.draw.near_buckets { NEAR_ENTRIES } else { 0 },
                far_corner: p.far_corner,
                abr: p.draw.colour.abr,
                single_sided: !p.draw.colour.double_sided,
                part: wants(p).then_some(i as u8),
            };
            for (oi, o) in mesh.objects.iter().enumerate() {
                let eye = at.eye_points(&o.verts);
                link(walk, draw, oi, &o.prims, gte, |v| eye[v].map(|c| c as i32));
            }
        }

        let turns = world.object_draw_turn_matrices();
        let moves = world.object_draw_displacements();
        let hidden = world.hidden_object_records();
        let models = world.object_live_models();
        let cells = swept_cells(gte.focus);
        for s in &self.stamps {
            let (col, row) = (i32::from(s.cell.0), i32::from(s.cell.1));
            if s.decoration && !cells.decoration_visible(col, row, s.cull_radius) {
                continue;
            }
            if s.key.is_some_and(|k| hidden.contains(&k)) {
                continue;
            }
            let slot = s
                .key
                .and_then(|k| models.get(&k))
                .and_then(|&m| usize::try_from(m).ok())
                .unwrap_or(s.slot);
            let cut = self.cell_meshes.get(&slot).filter(|_| s.decoration);
            let Some(mesh) = cut.or_else(|| self.meshes.get(&slot)) else {
                continue;
            };
            let mut model = s.model.to_cols_array();
            let mut nearer = 0;
            if !s.decoration {
                model = field_env::live_placed_model(&model, s.key, &turns, &moves);
                if let Some(m) = legaia_render_kernels::gte::placed_object_facing_model(
                    s.view_skip,
                    &model,
                    part_cam,
                ) {
                    model = m;
                }
                if world.landmark_near_buckets(model[12] as i32, model[14] as i32) {
                    nearer = NEAR_ENTRIES;
                }
            }
            let (rank, placed) = if s.decoration {
                (
                    overworld_link_rank(Class::Decoration, s.cell),
                    GtePlacement::Cell,
                )
            } else {
                (
                    overworld_link_rank(Class::Actor, (0, 0)),
                    GtePlacement::Actor,
                )
            };
            let mvp = *cam * Mat4::from_cols_array(&model);
            let Some((rot, tr)) = gte.draw_registers(&mvp, placed) else {
                continue;
            };
            let draw = Draw {
                rank,
                nearer,
                far_corner: s.far_corner,
                abr: 0,
                single_sided: true,
                part: None,
            };
            for (oi, o) in mesh.objects.iter().enumerate() {
                link(walk, draw, oi, &o.prims, gte, |v| {
                    mvmva(&rot, tr, o.verts[v].map(|c| c as i16))
                });
            }
        }

        let ground = overworld_link_rank(Class::Ground, (0, 0));
        if let Some((rot, tr)) = gte.draw_registers(cam, GtePlacement::Cell) {
            for (at, page) in &self.ground {
                // The cell's own tile, its lowest corner.
                let lo = |k: usize| at.iter().map(|p| i32::from(p[k])).min().unwrap_or(0) >> 7;
                if !cells.ground_visible(lo(0), lo(2)) {
                    continue;
                }
                let eye = at.map(|p| mvmva(&rot, tr, p));
                let sxy = eye.map(|e| super::eye_corner(gte.view.h, e));
                // The emitter's own test, which keeps a cell above the frame.
                if sxy.iter().all(|c| c.1 >= 240)
                    || sxy.iter().all(|c| c.0 < 0)
                    || sxy.iter().all(|c| c.0 >= 320)
                {
                    continue;
                }
                let sz = eye.map(|e| e[2].clamp(0, 0xFFFF) as u32);
                walk.links.push(PageLink {
                    entry: ground_ot_index(sz) as i32,
                    rank: ground,
                    seq: walk.links.len() as u32,
                    abr: ((page >> 5) & 3) as u8,
                });
            }
        }
        // The fog halves, linked after the ground.
        for q in world.fog_quads() {
            walk.links.push(PageLink {
                entry: q.ot_index as i32,
                rank: ground + 1,
                seq: walk.links.len() as u32,
                abr: ((q.tpage >> 5) & 3) as u8,
            });
        }
        walk.sorted = false;
        walk.body_modes()
            .into_iter()
            .map(|m| (usize::from(m.slot), PartModes { prims: m.prims }))
            .collect()
    }
}

impl crate::scene_host::SceneHost {
    /// [`MapDisplayGeometry::pointer_modes`] of this frame's effect draws while the
    /// map display is up and the frame draws on the GTE's registers. `slots`
    /// and `pack` are the scene's environment pack as the host holds it; the
    /// geometry is built on the display's first frame and kept for the scene.
    pub fn map_pointer_modes(
        &self,
        cam: &Mat4,
        gte: Option<&GteDrawCamera>,
        part_cam: Option<&PartCameraPose>,
        fx: &FxModelDraws,
        slots: usize,
        pack: &PackModel<'_>,
    ) -> HashMap<usize, PartModes> {
        let (Some(gte), Some(scene)) = (gte, self.scene.as_ref()) else {
            return HashMap::new();
        };
        if self.world.world_map.map_display.is_none() {
            return HashMap::new();
        }
        let Ok(mut held) = self.map_display_links.lock() else {
            return HashMap::new();
        };
        if held.as_ref().is_none_or(|h| h.scene != scene.name) {
            *held = Some(MapDisplayLinks {
                scene: scene.name.clone(),
                geometry: MapDisplayGeometry::build(scene, &self.index, slots, pack),
                walk: DrawModeWalk::default(),
            });
        }
        held.as_mut().map_or_else(HashMap::new, |h| {
            h.geometry
                .pointer_modes(&self.world, cam, gte, part_cam, fx, &mut h.walk)
        })
    }
}

/// The kept geometry of the scene whose display was last open, and its walk's
/// buffers.
pub(crate) struct MapDisplayLinks {
    scene: String,
    geometry: MapDisplayGeometry,
    walk: DrawModeWalk,
}

/// Link one object's primitives, each off its corners' eye points.
fn link(
    walk: &mut DrawModeWalk,
    draw: Draw,
    object: usize,
    prims: &[crate::battle_link_census::LinkPrim],
    gte: &GteDrawCamera,
    eye: impl Fn(usize) -> [i32; 3],
) {
    for p in prims {
        if !p.gpu.textured && draw.part.is_none() {
            continue;
        }
        let n = if p.quad { 4 } else { 3 };
        let c: [[i32; 3]; 4] = std::array::from_fn(|k| eye(usize::from(p.v[k.min(n - 1)])));
        let sxy = c.map(|e| {
            let (x, y, _) = super::eye_corner(gte.view.h, e);
            [x, y]
        });
        // A triangle and a kind-19 quad keep an edge-on half, a flat quad
        // drops it.
        let first = nclip(sxy[0], sxy[1], sxy[2]);
        let second = || nclip(sxy[1], sxy[2], sxy[3]);
        let faced = !draw.single_sided
            || match (p.quad, p.kind) {
                (false, _) => first >= 0,
                (true, 19) => first >= 0 || second() <= 0,
                (true, _) => first > 0 || second() < 0,
            };
        let sz = c.map(|e| e[2].clamp(0, 0xFFFF));
        // `FUN_80044798`, which the leaves of kinds `14..=19` run.
        let linked = faced && !(p.kind >= 14 && quad_off_screen(sxy));
        let entry = ot_entry_sz(&sz[..n], draw.far_corner, OVERWORLD_OT_SHIFT) - draw.nearer;
        let seq = walk.links.len() as u32;
        if p.gpu.textured {
            if linked {
                walk.links.push(PageLink {
                    entry,
                    rank: draw.rank,
                    seq,
                    abr: draw.abr | ((p.gpu.tsb >> 5) & 3) as u8,
                });
            }
        } else if let Some(slot) = draw.part {
            walk.open.push(OpenLink {
                slot,
                ghost: None,
                object: object as u8,
                at: linked.then_some((entry, draw.rank, seq)),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle_link_census::{LinkPrim, PrimGpu};
    use legaia_render_kernels::gte::GteMat3;

    fn camera() -> GteDrawCamera {
        GteDrawCamera {
            view: legaia_render_kernels::gte::FieldGteView {
                rot: GteMat3 {
                    m: [[4096, 0, 0], [0, 4096, 0], [0, 0, 4096]],
                },
                tr: [0; 3],
                h: 0x170,
                ofx: 160,
                ofy: 120,
            },
            eye: [0; 3],
            focus: [0; 3],
            sz_per_w: 1.0,
        }
    }

    fn quad(textured: bool, tsb: u16) -> LinkPrim {
        let mut gpu = PrimGpu::default();
        gpu.textured = textured;
        gpu.tsb = tsb;
        LinkPrim {
            v: [0, 1, 2, 3],
            quad: true,
            kind: 13,
            gpu,
        }
    }

    /// A facet takes the rule of the packet drawn just before it, whichever
    /// draw that was, and one its leaf drops takes none.
    #[test]
    fn a_facet_blends_by_the_packet_drawn_before_it() {
        let gte = camera();
        let mut walk = DrawModeWalk::default();
        walk.clear();
        let draw = |rank, part| Draw {
            rank,
            nearer: 0,
            far_corner: false,
            abr: 0,
            single_sided: true,
            part,
        };
        let at = |z: i32| move |v: usize| [[0, 0, z], [900, 0, z], [0, 900, z], [900, 900, z]][v];
        let turned = |v: usize| {
            [
                [900, 0, 9000],
                [0, 0, 9000],
                [900, 900, 9000],
                [0, 900, 9000],
            ][v]
        };
        link(
            &mut walk,
            draw(1, Some(0)),
            0,
            &[quad(false, 0)],
            &gte,
            at(9000),
        );
        link(
            &mut walk,
            draw(1, Some(0)),
            1,
            &[quad(false, 0)],
            &gte,
            at(20000),
        );
        link(
            &mut walk,
            draw(1, Some(0)),
            2,
            &[quad(false, 0)],
            &gte,
            turned,
        );
        // An opaque cell far behind both, a cloud between them and an opaque
        // stamp just in front of the nearer facet.
        link(
            &mut walk,
            draw(4, None),
            0,
            &[quad(true, 0x1A)],
            &gte,
            at(30000),
        );
        link(
            &mut walk,
            draw(2, None),
            0,
            &[quad(true, 0x26)],
            &gte,
            at(12000),
        );
        link(
            &mut walk,
            draw(3, None),
            0,
            &[quad(true, 0x59)],
            &gte,
            at(8000),
        );
        walk.sorted = false;
        let modes = walk.body_modes();
        assert_eq!(modes[0].prims, vec![(0, Some(1)), (1, Some(0)), (2, None)]);
    }

    /// The survey's window reaches past the frame, not over the kingdom.
    #[test]
    fn the_display_sweeps_its_own_window() {
        let cells = swept_cells([64 << 7, 0, 64 << 7]);
        assert!(cells.ground_visible(64, 64));
        assert!(!cells.ground_visible(64 + 0x1C + 2, 64));
        assert!(!cells.ground_visible(64, 64 - 0x1A - 2));
    }
}

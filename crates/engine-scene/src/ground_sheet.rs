//! Open ground carried past the sheet a map ends it with.
//!
//! A town's ground is its floor grid, and past the grid a map may lay one flat
//! sheet for what a 4:3 picture sees over a wall: Rim Elm's grass is `512 x
//! 1792` units beside its east wall. A wide view sees further along the wall
//! and past the sheet, to the clear colour. [`GroundSheets`] repeats such a
//! sheet round the piece of ground it borders, every other copy mirrored so that
//! the shading baked into it meets itself at each seam. The copies draw
//! behind everything else on the frame, so they fill clear colour and nothing
//! more. Water is the exception, being drawn over that colour: a map with a
//! flat translucent sheet beside its ground (Rim Elm's sea) has the copies end
//! at its edge, the last of them sloping down to it. Both play hosts draw them on a clean field frame wider than 4:3.

use std::collections::{HashSet, VecDeque};

use glam::{Mat4, Vec3};
use legaia_scene_formats::field_objects::WalkHeightfield;

use crate::scene_resources::SceneResources;

const CELL: f32 = 128.0;
/// The least a side of an open-ground sheet measures.
const LEAST_SIDE: f32 = 512.0;
/// The most its corners' heights part.
const LEVEL: f32 = 1.0;
/// How far, in cells, a sheet lies from the ground it borders.
const BORDER: i32 = 8;
/// How far past the authored sheet the copies reach.
const REACH: f32 = 8192.0;

type Cell = (i32, i32);

/// A copy of an open-ground sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SheetCopy {
    /// The caller's index of the draw it repeats.
    pub draw: usize,
    /// Applied to the draw's model: mirrored along the axes `scale` is `-1`
    /// on, then moved by `offset`; `[x, z]` both. The copy that ends at water
    /// is also stretched to it.
    pub scale: [f32; 2],
    pub offset: [f32; 2],
    /// What its height gains: a rise per unit of the draw's `x` and `z`, and a
    /// constant. Zero but for a copy that slopes to water.
    pub tilt: [f32; 3],
}

impl SheetCopy {
    pub fn turn(&self) -> Mat4 {
        let ([sx, sz], [x, z], [tx, tz, up]) = (self.scale, self.offset, self.tilt);
        Mat4::from_cols_array(&[
            sx, tx, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, tz, sz, 0.0, x, up, z, 1.0,
        ])
    }

    /// Whether its faces turn the other way.
    pub fn reflected(&self) -> bool {
        self.scale[0] * self.scale[1] < 0.0
    }
}

/// One flat sheet of open ground.
#[derive(Debug, Clone, PartialEq)]
struct Sheet {
    /// The caller's index of the draw it repeats.
    draw: usize,
    /// World extent, `[x, z]`.
    min: [f32; 2],
    max: [f32; 2],
    y: f32,
    /// The extent of the ground it borders, `[x, z]`.
    ground: [[f32; 2]; 2],
    /// The near edge and height of the water past each end of that ground,
    /// `[axis][low, high]`.
    shore: [[Option<Shore>; 2]; 2],
}

/// Where water begins: `(coordinate, height)`.
type Shore = (f32, f32);

/// One step of a sheet's copies along an axis: the interval it fills, whether
/// it is mirrored, and the height its far end slopes to.
#[derive(Debug, Clone, Copy)]
struct Step {
    at: [f32; 2],
    mirrored: bool,
    /// `(coordinate, height)` of the end at the water.
    shore: Option<Shore>,
}

impl Sheet {
    /// The steps along axis `k`, out to the reach past the ground or to the
    /// water before it.
    fn steps(&self, k: usize) -> Vec<Step> {
        let (lo, hi) = (self.min[k], self.max[k]);
        let size = hi - lo;
        let mut out = vec![Step {
            at: [lo, hi],
            mirrored: false,
            shore: None,
        }];
        for (end, dir) in [(0, -1.0), (1, 1.0)] {
            let from = [lo, hi][end];
            let reach = ((self.ground[end][k] - from) * dir + REACH).max(0.0);
            let shore = self.shore[k][end].filter(|s| (s.0 - from) * dir <= reach);
            let n = match shore {
                Some(s) => ((s.0 - from) * dir / size).round(),
                None => (reach / size).ceil(),
            } as i32;
            for i in 1..=n {
                let near = from + dir * size * (i - 1) as f32;
                let last = shore.filter(|_| i == n);
                let far = last.map_or(near + dir * size, |s| s.0);
                out.push(Step {
                    at: [near.min(far), near.max(far)],
                    mirrored: i % 2 != 0,
                    shore: last,
                });
            }
        }
        out
    }

    /// Note water over the box `lo..hi`, if it lies past an end of the ground.
    fn end_at(&mut self, lo: [f32; 3], hi: [f32; 3]) {
        for (k, axis, other) in [(0, 0, 2), (1, 2, 0)] {
            // Water off a corner of the ground faces neither end.
            if hi[other] <= self.ground[0][1 - k] || lo[other] >= self.ground[1][1 - k] {
                continue;
            }
            let [low, high] = &mut self.shore[k];
            if hi[axis] <= self.ground[0][k].min(self.min[k]) && low.is_none_or(|s| s.0 < hi[axis])
            {
                *low = Some((hi[axis], hi[1]));
            }
            if lo[axis] >= self.ground[1][k].max(self.max[k]) && high.is_none_or(|s| s.0 > lo[axis])
            {
                *high = Some((lo[axis], hi[1]));
            }
        }
    }

    /// The copy that fills `steps`, one on each axis.
    fn copy(&self, steps: [Step; 2]) -> SheetCopy {
        let (mut scale, mut offset, mut tilt) = ([1.0; 2], [0.0; 2], [0.0; 3]);
        for (k, s) in steps.iter().enumerate() {
            let by = (s.at[1] - s.at[0]) / (self.max[k] - self.min[k]);
            (scale[k], offset[k]) = if s.mirrored {
                (-by, s.at[1] + by * self.min[k])
            } else {
                (by, s.at[0] - by * self.min[k])
            };
            if let Some((end, y)) = s.shore {
                let start = if end == s.at[0] { s.at[1] } else { s.at[0] };
                let rise = (y - self.y) / (end - start);
                tilt[k] = rise * scale[k];
                tilt[2] += rise * (offset[k] - start);
            }
        }
        SheetCopy {
            draw: self.draw,
            scale,
            offset,
            tilt,
        }
    }
}

/// The open-ground sheets of a scene.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GroundSheets {
    sheets: Vec<Sheet>,
}

impl GroundSheets {
    /// The sheets among `draws`, each a `(draw, res.tmds index, model)` of the
    /// scene's terrain layer. A floor laid on the grid itself is a room's and
    /// is no sheet, and neither is one with no ground near it. `placed` are the
    /// placed objects, `(res.tmds index, model)`: water is laid as those.
    pub fn build(
        draws: impl IntoIterator<Item = (usize, usize, Mat4)>,
        placed: impl IntoIterator<Item = (usize, Mat4)>,
        res: &SceneResources,
        ground: &WalkHeightfield,
    ) -> Self {
        let mut grid = None;
        let mut sheets: Vec<Sheet> = draws
            .into_iter()
            .filter_map(|(draw, tmd, model)| {
                let rtmd = res.tmds.get(tmd)?;
                // The vertices alone settle nearly every mesh.
                let points = rtmd.tmd.objects.iter().flat_map(|o| &o.vertices);
                extent(points.map(|v| [f32::from(v.x), f32::from(v.y), f32::from(v.z)]))?;
                let mesh = rtmd.build_filtered_vram_mesh_lit_vertices(&res.vram).0;
                let grid = grid.get_or_insert_with(|| pieces(ground));
                sheet(draw, model, &mesh.positions, &mesh.indices, grid)
            })
            .collect();
        if !sheets.is_empty() {
            let waters = placed.into_iter().filter_map(|(tmd, model)| {
                let rtmd = res.tmds.get(tmd)?;
                let mesh = rtmd.build_filtered_vram_mesh_lit_vertices(&res.vram).0;
                let clear = |c: &[u16; 2]| c[1] & 0x8000 != 0;
                let at = |&p: &[f32; 3]| model.transform_point3(p.into()).to_array();
                (mesh.cba_tsb.iter().all(clear)).then(|| extent(mesh.positions.iter().map(at)))?
            });
            for (lo, hi) in waters {
                sheets.iter_mut().for_each(|s| s.end_at(lo, hi));
            }
        }
        Self { sheets }
    }

    pub fn is_empty(&self) -> bool {
        self.sheets.is_empty()
    }

    /// The copies a wide frame draws behind the scene, those in
    /// the picture of `clip` (projection times view), of the sheets
    /// beside the ground the camera's `focus` (`[x, z]`) stands over, or as near
    /// as a sheet lies: a shot that pans over the wall keeps its grass. A room
    /// elsewhere on the map keeps its authored surround.
    pub fn copies(&self, focus: [f32; 2], clip: &Mat4) -> Vec<SheetCopy> {
        let mut out = Vec::new();
        for s in &self.sheets {
            let off = |k: usize| (s.ground[0][k] - focus[k]).max(focus[k] - s.ground[1][k]);
            if off(0).max(off(1)) > BORDER as f32 * CELL {
                continue;
            }
            let along = s.steps(1);
            for x in s.steps(0) {
                for &z in &along {
                    let copy = s.copy([x, z]);
                    if in_picture(&(*clip * copy.turn()), s) {
                        out.push(copy);
                    }
                }
            }
        }
        out
    }
}

/// Whether any of the sheet, drawn through `clip`, may be in the picture.
fn in_picture(clip: &Mat4, s: &Sheet) -> bool {
    let corner = |k: usize| {
        let x = if k & 1 == 0 { s.min[0] } else { s.max[0] };
        let z = if k & 2 == 0 { s.min[1] } else { s.max[1] };
        *clip * Vec3::new(x, s.y, z).extend(1.0)
    };
    let c: [glam::Vec4; 4] = std::array::from_fn(corner);
    !(c.iter().all(|c| c.w <= 0.0)
        || c.iter().all(|c| c.x > c.w)
        || c.iter().all(|c| c.x < -c.w)
        || c.iter().all(|c| c.y > c.w)
        || c.iter().all(|c| c.y < -c.w))
}

/// The box of `points` when they lie flat and reach far enough both ways.
fn extent(points: impl IntoIterator<Item = [f32; 3]>) -> Option<([f32; 3], [f32; 3])> {
    let (lo, hi) = points
        .into_iter()
        .fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| {
            (
                std::array::from_fn(|k| lo[k].min(p[k])),
                std::array::from_fn(|k| hi[k].max(p[k])),
            )
        });
    (hi[1] - lo[1] <= LEVEL && hi[0] - lo[0] >= LEAST_SIDE && hi[2] - lo[2] >= LEAST_SIDE)
        .then_some((lo, hi))
}

/// The sheet a mesh drawn at `model` is, if it is one: flat, a whole
/// rectangle, off the grid and beside a piece of ground.
fn sheet(
    draw: usize,
    model: Mat4,
    positions: &[[f32; 3]],
    indices: &[u32],
    grid: &[HashSet<Cell>],
) -> Option<Sheet> {
    let at: Vec<Vec3> = positions
        .iter()
        .map(|&p| model.transform_point3(p.into()))
        .collect();
    let (lo, hi) = extent(at.iter().map(|p| p.to_array()))?;
    let area: f32 = indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|t| {
            let [a, b, c] = t.map(|i| at.get(i as usize).copied());
            Some((b? - a?).cross(c? - a?).y.abs() * 0.5)
        })
        .sum();
    if area < (hi[0] - lo[0]) * (hi[2] - lo[2]) * 0.99 {
        return None;
    }
    // The cells it covers, a cell it only touches left out.
    let first = [lo[0], lo[2]].map(|v| ((v + 1.0) / CELL).floor() as i32);
    let last = [hi[0], hi[2]].map(|v| ((v - 1.0) / CELL).floor() as i32);
    let away = |c: &Cell| {
        let gap = |v: i32, k: usize| (first[k] - v).max(v - last[k]).max(0);
        gap(c.0, 0).max(gap(c.1, 1))
    };
    let (near, piece) = grid
        .iter()
        .filter_map(|p| Some((p.iter().map(away).min()?, p)))
        .min_by_key(|(d, _)| *d)?;
    if near == 0 || near > BORDER {
        return None;
    }
    let edge = |f: fn(&Cell) -> i32| {
        let lo = piece.iter().map(f).min().unwrap_or(0);
        let hi = piece.iter().map(f).max().unwrap_or(0);
        [lo as f32 * CELL, (hi + 1) as f32 * CELL]
    };
    let (x, z) = (edge(|c| c.0), edge(|c| c.1));
    Some(Sheet {
        draw,
        min: [lo[0], lo[2]],
        max: [hi[0], hi[2]],
        y: lo[1],
        ground: [[x[0], z[0]], [x[1], z[1]]],
        shore: [[None; 2]; 2],
    })
}

/// The floor grid's cells, by the pieces that hang together.
fn pieces(ground: &WalkHeightfield) -> Vec<HashSet<Cell>> {
    // By the map's own triangles: `ground_apron` lays vertices past them.
    let quads = ground.indices.as_chunks::<6>().0.iter();
    let mut left: HashSet<Cell> = quads
        .filter_map(|q| ground.positions.get(*q.iter().min()? as usize))
        .map(|p| ((p[0] / CELL) as i32, (p[2] / CELL) as i32))
        .collect();
    let mut out = Vec::new();
    while let Some(&seed) = left.iter().next() {
        left.remove(&seed);
        let (mut piece, mut open) = (HashSet::from([seed]), VecDeque::from([seed]));
        while let Some((c, r)) = open.pop_front() {
            for n in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (c + i, r + j))) {
                if left.remove(&n) {
                    piece.insert(n);
                    open.push_back(n);
                }
            }
        }
        out.push(piece);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(cells: impl IntoIterator<Item = Cell>) -> Vec<HashSet<Cell>> {
        let mut hf = WalkHeightfield::default();
        for (c, r) in cells {
            let b = hf.positions.len() as u32;
            hf.indices.extend([b, b + 1, b + 2, b + 1, b + 3, b + 2]);
            for k in 0..4 {
                hf.positions.push([
                    (c + (k & 1)) as f32 * CELL,
                    0.0,
                    (r + (k >> 1)) as f32 * CELL,
                ]);
            }
        }
        pieces(&hf)
    }

    /// A `w x d` quad with its low corner at the origin.
    fn quad(w: f32, d: f32) -> ([[f32; 3]; 4], [u32; 6]) {
        (
            [[0.0; 3], [w, 0.0, 0.0], [0.0, 0.0, d], [w, 0.0, d]],
            [0, 1, 2, 1, 3, 2],
        )
    }

    fn at(x: f32, y: f32, z: f32) -> Mat4 {
        Mat4::from_translation(Vec3::new(x, y, z))
    }

    /// A town of `10 x 10` cells and a room far off.
    fn town() -> Vec<HashSet<Cell>> {
        let block = |c0: i32, r0: i32| (0..100).map(move |k| (c0 + k % 10, r0 + k / 10));
        grid(block(0, 0).chain(block(60, 60)))
    }

    #[test]
    fn only_a_whole_flat_sheet_beside_the_ground_counts() {
        let grid = town();
        assert_eq!(grid.len(), 2);
        let (p, i) = quad(512.0, 1792.0);
        let find = |m: Mat4, i: &[u32]| sheet(0, m, &p, i, &grid);
        let s = find(at(1600.0, -640.0, 0.0), &i).expect("beside the wall");
        assert_eq!(s.ground, [[0.0, 0.0], [1280.0, 1280.0]]);
        assert!(find(at(640.0, 0.0, 0.0), &i).is_none(), "a floor");
        assert!(find(at(4000.0, 0.0, 0.0), &i).is_none(), "far from any");
        assert!(find(at(1600.0, 0.0, 0.0), &i[..3]).is_none(), "a half");
        let (small, i) = quad(256.0, 1792.0);
        assert!(sheet(0, at(1600.0, 0.0, 0.0), &small, &i, &grid).is_none());
    }

    #[test]
    fn the_copies_close_the_picture_over_their_own_ground_alone() {
        let (p, i) = quad(512.0, 1792.0);
        let s = sheet(3, at(1600.0, 0.0, 0.0), &p, &i, &town()).expect("a sheet");
        let (size, y) = ([512.0, 1792.0], s.y);
        let sheets = GroundSheets { sheets: vec![s] };
        let eye = Vec3::new(1000.0, 3000.0, -1500.0);
        let clip = glam::camera::rh::proj::directx::perspective(0.6, 1.78, 4.0, 1.0e6)
            * glam::camera::rh::view::look_at_mat4(eye, Vec3::new(1200.0, 0.0, 600.0), Vec3::Y);
        let copies = sheets.copies([600.0, 600.0], &clip);
        assert!(!copies.is_empty() && copies.len() < 60, "{}", copies.len());
        let back = clip.inverse();
        for k in 0..25 {
            let ndc = [(k % 5) as f32, (k / 5) as f32].map(|v| v / 2.0 - 1.0);
            let far = back.project_point3(Vec3::new(ndc[0], ndc[1], 0.5));
            let ray = far - eye;
            let hit = eye + ray * ((y - eye.y) / ray.y);
            let held = copies.iter().any(|c| {
                let p = c.turn().inverse().transform_point3(hit);
                c.draw == 3
                    && (0.0..=size[0]).contains(&(p.x - 1600.0))
                    && (0.0..=size[1]).contains(&p.z)
            });
            assert!(held, "a hole at {ndc:?}");
        }
        // Water past the low end of z: the copies end on it, at its height.
        let mut sheets = sheets;
        sheets.sheets[0].end_at([-900.0, 200.0, -2900.0], [2000.0, 200.0, -2500.0]);
        // Off the corner, it ends nothing.
        sheets.sheets[0].end_at([-3000.0, 200.0, -2900.0], [-900.0, 200.0, -2500.0]);
        assert_eq!(sheets.sheets[0].shore[0], [None; 2]);
        let low = sheets.sheets[0].steps(1).into_iter().map(|s| s.at[0]);
        assert_eq!(low.fold(f32::MAX, f32::min), -2500.0);
        let steps = (sheets.sheets[0].steps(0)[0], sheets.sheets[0].steps(1)[1]);
        let turn = sheets.sheets[0].copy([steps.0, steps.1]).turn();
        // One mirrored step, stretched: the low corner meets the sheet.
        let near = turn.transform_point3(Vec3::new(1600.0, 0.0, 0.0));
        let far = turn.transform_point3(Vec3::new(1600.0, 0.0, 1792.0));
        assert!(
            (near - Vec3::new(1600.0, 0.0, 0.0)).length() < 0.01,
            "{near}"
        );
        assert!(
            (far - Vec3::new(1600.0, 200.0, -2500.0)).length() < 0.01,
            "{far}"
        );
        sheets.sheets[0].shore = Default::default();
        // Across a seam the same point of the sheet stands on both sides.
        let c = copies.iter().find(|c| c.scale == [-1.0, 1.0]);
        let c = c.expect("a mirrored neighbour");
        assert!(c.reflected());
        let n = (c.offset[0] - (1600.0 + 2112.0)) / 512.0;
        assert_eq!(n.rem_euclid(2.0), 1.0, "an odd step of whole sheets");
        assert!(sheets.copies([8000.0, 8000.0], &clip).is_empty(), "a room");
        let panned = sheets.copies([1280.0 + 1000.0, 600.0], &clip);
        assert_eq!(panned, copies, "a pan over the wall");
    }
}

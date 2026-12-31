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
//! at its edge, the last of them sloping down to it. The water itself is
//! repeated past its other three edges ([`GroundSheets::water_copies`]), blended
//! as the authored one is: Rim Elm's sea is four sheets, `5632 x 2302` units
//! together, and the shot of the town from the air sees past them. A backdrop that stands
//! upright behind open ground, one flat panel like `suimon`'s mountains, runs on
//! past its two ends the same way. Both play hosts draw them on a clean field frame wider than 4:3.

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
/// The least width and height of an upright panel that is a backdrop and no
/// piece of a set.
const PANEL_WIDTH: f32 = 3000.0;
const PANEL_HEIGHT: f32 = 512.0;
/// The same for a panel an actor carries, which may as well be a wall or a door.
const ACTOR_PANEL: [f32; 2] = [2560.0, 2048.0];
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

/// One flat upright panel behind a piece of ground, as `suimon`'s mountains.
#[derive(Debug, Clone, PartialEq)]
struct Panel {
    draw: usize,
    /// World extent.
    min: [f32; 3],
    max: [f32; 3],
    /// The axis it runs along: `0` for `x`, `2` for `z`.
    along: usize,
    /// The extent of the ground it stands behind, `[x, z]`.
    ground: [[f32; 2]; 2],
}

impl Panel {
    /// The copies past its two ends, each a mirror of the one before.
    fn copies(&self) -> impl Iterator<Item = SheetCopy> + '_ {
        let (lo, hi) = (self.min[self.along], self.max[self.along]);
        let n = (REACH / (hi - lo)).ceil() as i32;
        (-n..=n).filter(|&i| i != 0).map(move |i| {
            let by = (hi - lo) * i as f32;
            let k = self.along / 2;
            let (mut scale, mut offset) = ([1.0; 2], [0.0; 2]);
            (scale[k], offset[k]) = if i % 2 != 0 {
                (-1.0, lo + hi + by)
            } else {
                (1.0, by)
            };
            SheetCopy {
                draw: self.draw,
                scale,
                offset,
                tilt: [0.0; 3],
            }
        })
    }
}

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

    /// Note water over the box `lo..hi`, if it lies past an end of the ground:
    /// the ends it does, `[axis, end]` each.
    fn end_at(&mut self, lo: [f32; 3], hi: [f32; 3]) -> [Option<[usize; 2]>; 2] {
        let mut past = [None; 2];
        for (k, axis, other) in [(0, 0, 2), (1, 2, 0)] {
            // Water off a corner of the ground faces neither end.
            if hi[other] <= self.ground[0][1 - k] || lo[other] >= self.ground[1][1 - k] {
                continue;
            }
            let [low, high] = &mut self.shore[k];
            if hi[axis] <= self.ground[0][k].min(self.min[k]) {
                past[k] = Some([k, 0]);
                if low.is_none_or(|s| s.0 < hi[axis]) {
                    *low = Some((hi[axis], hi[1]));
                }
            }
            if lo[axis] >= self.ground[1][k].max(self.max[k]) {
                past[k] = Some([k, 1]);
                if high.is_none_or(|s| s.0 > lo[axis]) {
                    *high = Some((lo[axis], hi[1]));
                }
            }
        }
        past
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

/// The water that ends a scene's open ground: one or more flat translucent
/// sheets side by side at one height.
#[derive(Debug, Clone, PartialEq)]
struct Water {
    /// The caller's indices of the placed draws it is laid from. Two sheets may
    /// lie over each other.
    draws: Vec<usize>,
    /// The whole of it, with the land's side closed by a shore. Its `draw` is
    /// not used.
    sheet: Sheet,
    /// The ground of the open sheets it borders.
    ground: [[f32; 2]; 2],
}

impl Water {
    /// The water of `tiles`, `(placed draw, box)`, past the end `side` (`[axis,
    /// end]`) of `ground`: one rectangle filled by them, or none.
    fn of(
        tiles: &[(usize, [f32; 3], [f32; 3])],
        [axis, end]: [usize; 2],
        ground: [[f32; 2]; 2],
    ) -> Option<Self> {
        let &(_, first_lo, first_hi) = tiles.first()?;
        let (mut lo, mut hi) = (first_lo, first_hi);
        for (_, a, b) in tiles {
            lo = std::array::from_fn(|k| lo[k].min(a[k]));
            hi = std::array::from_fn(|k| hi[k].max(b[k]));
        }
        let mut boxes: Vec<[f32; 4]> = Vec::new();
        for (_, a, b) in tiles {
            let at = [a[0], a[2], b[0], b[2]];
            if !boxes.contains(&at) {
                boxes.push(at);
            }
        }
        let area: f32 = boxes.iter().map(|b| (b[2] - b[0]) * (b[3] - b[1])).sum();
        let whole = (hi[0] - lo[0]) * (hi[2] - lo[2]);
        if hi[1] - lo[1] > LEVEL || (area - whole).abs() > whole * 0.01 {
            return None;
        }
        let (min, max) = ([lo[0], lo[2]], [hi[0], hi[2]]);
        // The ground lies past the water's opposite end.
        let mut shore = [[None; 2]; 2];
        shore[axis][1 - end] = Some(([min, max][1 - end][axis], hi[1]));
        Some(Self {
            draws: tiles.iter().map(|t| t.0).collect(),
            sheet: Sheet {
                draw: usize::MAX,
                min,
                max,
                y: hi[1],
                ground: [min, max],
                shore,
            },
            ground,
        })
    }
}

/// The open-ground sheets of a scene.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GroundSheets {
    sheets: Vec<Sheet>,
    panels: Vec<Panel>,
    waters: Vec<Water>,
}

impl GroundSheets {
    /// The sheets among `draws`, each a `(draw, res.tmds index, model)` of the
    /// scene's terrain layer. A floor laid on the grid itself is a room's and
    /// is no sheet, and neither is one with no ground near it. `placed` are the
    /// placed objects, `(draw, res.tmds index, model)`: water is laid as those.
    pub fn build(
        draws: impl IntoIterator<Item = (usize, usize, Mat4)>,
        placed: impl IntoIterator<Item = (usize, usize, Mat4)>,
        res: &SceneResources,
        ground: &WalkHeightfield,
    ) -> Self {
        let mut grid = None;
        let mut panels = Vec::new();
        let mut sheets: Vec<Sheet> = draws
            .into_iter()
            .filter_map(|(draw, tmd, model)| {
                let rtmd = res.tmds.get(tmd)?;
                // The vertices alone settle nearly every mesh.
                let points = || {
                    let all = rtmd.tmd.objects.iter().flat_map(|o| &o.vertices);
                    all.map(|v| [f32::from(v.x), f32::from(v.y), f32::from(v.z)])
                };
                let placed = points().map(|p| model.transform_point3(p.into()).to_array());
                if let Some((min, max, along)) = upright(placed, [PANEL_WIDTH, PANEL_HEIGHT]) {
                    let grid = grid.get_or_insert_with(|| pieces(ground));
                    panels.extend(behind(min, max, grid).map(|ground| Panel {
                        draw,
                        min,
                        max,
                        along,
                        ground,
                    }));
                    return None;
                }
                extent(points())?;
                let mesh = rtmd.build_filtered_vram_mesh_lit_vertices(&res.vram).0;
                let grid = grid.get_or_insert_with(|| pieces(ground));
                sheet(draw, model, &mesh.positions, &mesh.indices, grid)
            })
            .collect();
        let mut waters = Vec::new();
        if !sheets.is_empty() {
            let flat = placed.into_iter().filter_map(|(draw, tmd, model)| {
                let rtmd = res.tmds.get(tmd)?;
                let mesh = rtmd.build_filtered_vram_mesh_lit_vertices(&res.vram).0;
                let clear = |c: &[u16; 2]| c[1] & 0x8000 != 0;
                let at = |&p: &[f32; 3]| model.transform_point3(p.into()).to_array();
                let (lo, hi) = (mesh.cba_tsb.iter().all(clear))
                    .then(|| extent(mesh.positions.iter().map(at)))??;
                Some((draw, lo, hi))
            });
            let flat: Vec<_> = flat.collect();
            for s in &mut sheets {
                let mut past: [Vec<_>; 4] = Default::default();
                for &(draw, lo, hi) in &flat {
                    for [axis, end] in s.end_at(lo, hi).into_iter().flatten() {
                        past[2 * axis + end].push((draw, lo, hi));
                    }
                }
                for (i, tiles) in past.iter().enumerate() {
                    if let Some(w) = Water::of(tiles, [i / 2, i % 2], s.ground)
                        && !waters.contains(&w)
                    {
                        waters.push(w);
                    }
                }
            }
        }
        Self {
            sheets,
            panels,
            waters,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sheets.is_empty() && self.panels.is_empty()
    }

    /// The copies a wide frame draws behind the scene, those in
    /// the picture of `clip` (projection times view), of the sheets
    /// beside the ground the camera's `focus` (`[x, z]`) stands over, or as near
    /// as a sheet lies: a shot that pans over the wall keeps its grass. A room
    /// elsewhere on the map keeps its authored surround.
    pub fn copies(&self, focus: [f32; 2], clip: &Mat4) -> Vec<SheetCopy> {
        let mut out = Vec::new();
        let beside = |g: &[[f32; 2]; 2]| beside(g, focus);
        for p in self.panels.iter().filter(|p| beside(&p.ground)) {
            let seen = |c: &SheetCopy| in_picture_box(&(*clip * c.turn()), p.min, p.max);
            out.extend(p.copies().filter(seen));
        }
        for s in &self.sheets {
            if !beside(&s.ground) {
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

    /// The copies of the water those sheets end at, past its far edge and both
    /// its sides, chosen as [`Self::copies`] are. A copy's `draw` is the index of
    /// a placed draw. They meet the authored water edge to edge and never lie
    /// over it, so each blends with what the authored one does: the clear colour.
    pub fn water_copies(&self, focus: [f32; 2], clip: &Mat4) -> Vec<SheetCopy> {
        let mut out = Vec::new();
        for w in self.waters.iter().filter(|w| beside(&w.ground, focus)) {
            let along = w.sheet.steps(1);
            for (i, x) in w.sheet.steps(0).into_iter().enumerate() {
                for (j, &z) in along.iter().enumerate() {
                    let copy = w.sheet.copy([x, z]);
                    if (i, j) != (0, 0) && in_picture(&(*clip * copy.turn()), &w.sheet) {
                        out.extend(w.draws.iter().map(|&draw| SheetCopy { draw, ..copy }));
                    }
                }
            }
        }
        out
    }
}

/// Whether the camera's `focus` (`[x, z]`) stands over the ground `g` or near it.
fn beside(g: &[[f32; 2]; 2], focus: [f32; 2]) -> bool {
    let off = |k: usize| (g[0][k] - focus[k]).max(focus[k] - g[1][k]);
    off(0).max(off(1)) <= BORDER as f32 * CELL
}

/// Whether any of the sheet, drawn through `clip`, may be in the picture.
fn in_picture(clip: &Mat4, s: &Sheet) -> bool {
    let [lo, hi] = [s.min, s.max].map(|[x, z]| [x, s.y, z]);
    in_picture_box(clip, lo, hi)
}

/// Whether any of the box `lo..hi`, drawn through `clip`, may be.
fn in_picture_box(clip: &Mat4, lo: [f32; 3], hi: [f32; 3]) -> bool {
    let corner = |i: usize| {
        let at = |k: usize| if i >> k & 1 == 0 { lo[k] } else { hi[k] };
        *clip * Vec3::new(at(0), at(1), at(2)).extend(1.0)
    };
    let c: [glam::Vec4; 8] = std::array::from_fn(corner);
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

/// The mirror images past the two ends of a backdrop an actor carries, applied
/// to the mesh before the actor's own model: `edson`'s evening sky is one panel
/// `3040` units wide, a little wider than a 4:3 picture. `None` for any mesh but
/// one upright panel ([`ACTOR_PANEL`]). Drawn as the copies of a sheet are,
/// behind everything else on a clean field frame wider than 4:3.
pub fn backdrop_sides(positions: &[[f32; 3]]) -> Option<[SheetCopy; 2]> {
    let (lo, hi, along) = upright(positions.iter().copied(), ACTOR_PANEL)?;
    let k = along / 2;
    let past = |end: f32| {
        let (mut scale, mut offset) = ([1.0; 2], [0.0; 2]);
        (scale[k], offset[k]) = (-1.0, 2.0 * end);
        SheetCopy {
            draw: 0,
            scale,
            offset,
            tilt: [0.0; 3],
        }
    };
    Some([past(lo[along]), past(hi[along])])
}

/// The box of `points` and the axis they run along when they are one upright
/// panel at least `width` by `height`.
fn upright(
    points: impl IntoIterator<Item = [f32; 3]>,
    [width, height]: [f32; 2],
) -> Option<([f32; 3], [f32; 3], usize)> {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in points {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let span = |k: usize| hi[k] - lo[k];
    let along = if span(0) >= span(2) { 0 } else { 2 };
    (span(2 - along) <= LEVEL && span(along) >= width && span(1) >= height)
        .then_some((lo, hi, along))
}

/// The extent of the piece of ground the panel `lo..hi` stands at the edge of,
/// `[x, z]`: every cell of it on the panel's one side.
fn behind(lo: [f32; 3], hi: [f32; 3], grid: &[HashSet<Cell>]) -> Option<[[f32; 2]; 2]> {
    let k = usize::from(hi[2] - lo[2] <= LEVEL);
    let at = lo[2 * k];
    grid.iter()
        .filter(|p| p.len() >= crate::ground_apron::OPEN_CELLS)
        .map(edges)
        .find(|g| {
            let gap = (at - g[1][k]).max(g[0][k] - at);
            let across = lo[2 - 2 * k] < g[1][1 - k] && hi[2 - 2 * k] > g[0][1 - k];
            across && (0.0..=BORDER as f32 * CELL).contains(&gap)
        })
}

/// The world extent of a piece of the floor grid, `[x, z]`.
fn edges(piece: &HashSet<Cell>) -> [[f32; 2]; 2] {
    let edge = |f: fn(&Cell) -> i32| {
        let lo = piece.iter().map(f).min().unwrap_or(0);
        let hi = piece.iter().map(f).max().unwrap_or(0);
        [lo as f32 * CELL, (hi + 1) as f32 * CELL]
    };
    let (x, z) = (edge(|c| c.0), edge(|c| c.1));
    [[x[0], z[0]], [x[1], z[1]]]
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
    Some(Sheet {
        draw,
        min: [lo[0], lo[2]],
        max: [hi[0], hi[2]],
        y: lo[1],
        ground: edges(piece),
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
        let sheets = GroundSheets {
            sheets: vec![s],
            ..Default::default()
        };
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

    /// Water past the ground runs on seaward and along the coast, each of its
    /// tiles in every copy, and never over the authored water or the land.
    #[test]
    fn the_water_runs_on_past_its_own_edges() {
        let (p, i) = quad(512.0, 1792.0);
        let mut s = sheet(3, at(1600.0, 0.0, 0.0), &p, &i, &town()).expect("a sheet");
        let tile = |k: f32| {
            let x = -800.0 + 1400.0 * k;
            ([x, 200.0, -2900.0], [x + 1400.0, 200.0, -500.0])
        };
        let mut tiles = Vec::new();
        // Two layers of two tiles.
        for draw in 0..4 {
            let (lo, hi) = tile((draw % 2) as f32);
            assert_eq!(s.end_at(lo, hi), [None, Some([1, 0])]);
            tiles.push((draw, lo, hi));
        }
        let ground = s.ground;
        assert_eq!(Water::of(&tiles[..0], [1, 0], ground), None);
        let (far, end) = tile(2.0);
        let gap = [tiles[0], (9, far, end)];
        assert_eq!(Water::of(&gap, [1, 0], ground), None, "a hole between");
        let water = Water::of(&tiles, [1, 0], ground).expect("one rectangle");
        let sheets = GroundSheets {
            waters: vec![water],
            ..Default::default()
        };
        // From straight above, nearly everything in reach is in the picture.
        let clip = glam::camera::rh::proj::directx::perspective(1.5, 1.78, 4.0, 1.0e6)
            * glam::camera::rh::view::look_at_mat4(
                Vec3::new(600.0, 30000.0, -500.0),
                Vec3::new(600.0, 0.0, -500.0),
                Vec3::Z,
            );
        let copies = sheets.water_copies([600.0, 600.0], &clip);
        for draw in 0..4 {
            let of = copies.iter().filter(|c| c.draw == draw).count();
            assert_eq!(of * 4, copies.len());
        }
        let held = |x: f32, z: f32| {
            let over = |c: &&SheetCopy| {
                let p = c.turn().inverse().transform_point3(Vec3::new(x, 200.0, z));
                let (lo, hi) = (tiles[c.draw].1, tiles[c.draw].2);
                (lo[0]..hi[0]).contains(&p.x) && (lo[2]..hi[2]).contains(&p.z)
            };
            copies.iter().filter(over).count()
        };
        assert_eq!(held(300.0, -1000.0), 0, "the authored water");
        assert_eq!(held(300.0, -400.0), 0, "the land");
        assert_eq!(held(5000.0, -400.0), 0, "and along the coast");
        for (x, z) in [(300.0, -3000.0), (2300.0, -1000.0), (-5000.0, -8000.0)] {
            assert_eq!(held(x, z), 2, "both layers at {x}, {z}");
        }
        assert!(sheets.water_copies([8000.0, 8000.0], &clip).is_empty());
    }

    /// A backdrop behind open ground runs on past both ends, and one that stands
    /// among a room's few cells or in the middle of the ground does not.
    #[test]
    fn an_actors_backdrop_is_mirrored_past_both_ends() {
        let sky = |x: f32, y: f32| [[-x, -y, 0.0], [x, 0.0, 0.0]];
        let at = |c: SheetCopy| [-1520.0, 1520.0].map(|x| c.turn().transform_point3(Vec3::X * x).x);
        let [left, right] = backdrop_sides(&sky(1520.0, 2304.0)).expect("a sky");
        assert_eq!(at(left), [-1520.0, -4560.0]);
        assert_eq!(at(right), [4560.0, 1520.0]);
        assert!(left.reflected() && right.reflected());
        assert_eq!(backdrop_sides(&sky(1520.0, 900.0)), None, "a wall");
        assert_eq!(backdrop_sides(&sky(600.0, 2304.0)), None, "a banner");
    }

    #[test]
    fn an_upright_panel_runs_on_past_its_ends() {
        let wall = |z: f32| ([1536.0, -1104.0, z], [6016.0, -208.0, z]);
        let field = |n: i32| (12..12 + n).flat_map(|x| (80..108).map(move |z| (x, z)));
        let open: Vec<HashSet<Cell>> = vec![field(30).collect()];
        let room: Vec<HashSet<Cell>> = vec![field(3).collect()];
        let (lo, hi) = wall(14016.0);
        let least = [PANEL_WIDTH, PANEL_HEIGHT];
        assert_eq!(upright([lo, hi], least), Some((lo, hi, 0)));
        let short = [3000.0, -208.0, 14016.0];
        assert_eq!(upright([lo, short], least), None, "too short");
        let ground = behind(lo, hi, &open).expect("open ground before it");
        assert_eq!(behind(lo, hi, &room), None);
        let (mid, high) = wall(12000.0);
        assert_eq!(behind(mid, high, &open), None, "inside the ground");
        let panel = Panel {
            draw: 4,
            min: lo,
            max: hi,
            along: 0,
            ground,
        };
        let copies: Vec<SheetCopy> = panel.copies().collect();
        assert_eq!(copies.len(), 4);
        // The copy past each end starts where the panel stops, mirrored.
        for c in &copies {
            let x = |v: f32| c.turn().transform_point3(Vec3::new(v, 0.0, 14016.0)).x;
            let (a, b) = (x(lo[0]), x(hi[0]));
            assert_eq!((a - b).abs(), 4480.0);
            assert!(a.min(b) >= hi[0] || a.max(b) <= lo[0]);
            assert_eq!(c.reflected(), a > b);
        }
        assert!(
            copies
                .iter()
                .any(|c| c.reflected() && c.turn().transform_point3(Vec3::from(hi)).x == hi[0])
        );
    }
}

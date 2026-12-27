//! Open field ground carried past the edge of its piece of map.
//!
//! A field map lays its places out side by side on one `128 x 128` grid, and
//! a stretch of forest or meadow ends where its cells do. Retail frames it
//! 4:3, inside that edge. A wide view reaches past it, where the ground
//! stopped on a straight line with the clear colour beyond. The rows of an
//! open piece run on outward from their last cells, each one a mirror of the
//! ground it leaves. Where the scene clears to near black, the ends of the
//! piece run on too, and the corners and gaps of its outline are filled: a
//! lighter clear colour is the sky, whose horizon stays where the map puts it.
//! A port addition with no retail counterpart: only a widened view draws it,
//! and the hosts leave it out of a session held to the original game.
//!
//! What counts as open ground is read off the map and the scene:
//!
//! - the piece holds at least [`OPEN_CELLS`] cells joined edge to edge and
//!   fills [`OPEN_FILL`] of the rectangle round it. A room's floor is a tenth
//!   of that size, and a cave's passages leave most of theirs empty;
//! - the scene clears to a colour. A map shown to its edge is given one near
//!   its ground's (the forests' `(8, 8, 8)`), where halls and rooms stand in
//!   plain black, which a wide view keeps. A colour with the blue well over
//!   the red ([`SKY_BLUE`]) is a sky: the ground ends in it, as the Sky
//!   Gardens' lawn does behind its wall, and nothing runs on. Ground that
//!   ends at the side of the grid itself ([`cut_by_the_grid`]) has no such
//!   edge of its own: Jeremi's plain stops at column 0 beside its western
//!   houses, so it runs on whatever the scene clears to.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use legaia_engine_camera::retail_cam::RetailCamGlobals;
use legaia_scene_formats::field_objects::{GroundApron, WalkHeightfield};

use crate::field_view_window::ViewCells;

/// Cells a row runs on, on each side.
pub const APRON_CELLS: i32 = 24;

/// Rows a piece runs on past each of its ends.
pub const END_ROWS: i32 = 12;

/// The brightest channel of a clear colour that reads as ground in the dark
/// rather than as sky ([`under`]).
pub const DARK_CLEAR: u8 = 16;

/// How steeply the top edge of the picture has to look down, as a slope, for
/// the ends to be drawn. A shallower shot shows the horizon, which belongs to
/// the map's sky and mountains.
pub const LEAST_DIP: f32 = 0.15;

/// Fewest cells of an open piece.
pub const OPEN_CELLS: usize = 400;

/// Least share of its bounding rectangle an open piece fills, in percent.
pub const OPEN_FILL: usize = 60;

/// The least a clear colour's blue stands over its red to be a sky. The
/// Sky Gardens' night has it `88` over, `doman`'s sky `56`; the haze over
/// `bubu2`'s river has `20`, `suimon`'s `8`.
pub const SKY_BLUE: u8 = 24;

/// Scenes of open ground that clear to black all the same. `opdeene`, the
/// opening's first shot, stands on `deene`'s map and sets no clear colour.
/// `concend`'s rock runs under a dome of sky whose foot a wide view sees past.
/// `uru` and `uru2` are fields of grass the grid's first row cuts off a few
/// steps south of the entrance, with some cells of that row missing.
const GROUND_UNDER_BLACK: [&str; 4] = ["opdeene", "concend", "uru", "uru2"];

const CELL: f32 = 128.0;

/// The last column of the floor grid.
const LAST_COLUMN: i32 = 127;

type Cell = (i32, i32);

/// Lay the aprons of every open piece of `hf` behind its own vertices. The
/// map's vertices and indices keep their places, and the new quads are
/// indexed by [`WalkHeightfield::aprons`] alone, so a host that never asks
/// for them ([`under`]) draws the map as it was. Two aprons a piece: the
/// sides alone, then the sides with the ends and gaps.
pub fn extend(hf: &mut WalkHeightfield, scene: &str) {
    // Each quad's first vertex, by cell (the builder's lowest corner first).
    let quads: HashMap<Cell, usize> = (hf.positions.as_chunks::<4>().0.iter().enumerate())
        .map(|(q, p)| (((p[0][0] / CELL) as i32, (p[0][2] / CELL) as i32), q * 4))
        .collect();
    for piece in open_pieces(&quads) {
        let laid = Piece::new(&piece, &quads);
        let [x0, z0, x1, z1] = laid.bounds;
        let mut sides = GroundApron {
            bounds: laid.bounds,
            cells: piece.iter().map(|c| quads[c] as u32).collect(),
            under_black: GROUND_UNDER_BLACK.contains(&scene),
            ..Default::default()
        };
        let mut all = sides.clone();
        let pits = laid.pits();
        for row in z0 - END_ROWS..=z1 + END_ROWS {
            for col in x0 - APRON_CELLS..=x1 + APRON_CELLS {
                let at = (col, row);
                if laid.cells.contains_key(&at) || pits.contains(&at) {
                    continue;
                }
                let base = laid.lay(hf, at) as u32;
                if quads.contains_key(&at) {
                    all.over.push(base);
                    continue;
                }
                all.indices.extend(quad(base));
                if laid.beside(at, &quads) {
                    sides.indices.extend(quad(base));
                }
            }
        }
        hf.aprons.extend([sides, all]);
    }
}

/// One open piece of ground, as its apron is laid from it.
struct Piece {
    /// Each cell's first vertex.
    cells: HashMap<Cell, usize>,
    /// `[x0, z0, x1, z1]`, inclusive.
    bounds: [i32; 4],
    /// Each row's cells, and each column's.
    rows: HashMap<i32, BTreeSet<i32>>,
    cols: HashMap<i32, BTreeSet<i32>>,
    /// Each corner line's corners by `x`, and the vertex at each.
    corners: HashMap<i32, BTreeMap<i32, usize>>,
}

impl Piece {
    fn new(piece: &[Cell], quads: &HashMap<Cell, usize>) -> Self {
        let mut rows: HashMap<i32, BTreeSet<i32>> = HashMap::new();
        let mut cols: HashMap<i32, BTreeSet<i32>> = HashMap::new();
        let mut corners: HashMap<i32, BTreeMap<i32, usize>> = HashMap::new();
        let mut bounds = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for &(col, row) in piece {
            rows.entry(row).or_default().insert(col);
            cols.entry(col).or_default().insert(row);
            let [x0, z0, x1, z1] = bounds;
            bounds = [x0.min(col), z0.min(row), x1.max(col), z1.max(row)];
            for c in 0..4 {
                let at = corners.entry(row + (c >> 1)).or_default();
                at.insert(col + (c & 1), quads[&(col, row)] + c as usize);
            }
        }
        Self {
            cells: piece.iter().map(|c| (*c, quads[c])).collect(),
            bounds,
            rows,
            cols,
            corners,
        }
    }

    /// The bare cells the piece closes in, but for a gap of one or two, which
    /// is a cell the map left out under a tree: a pit or a bridged stream
    /// keeps its bottom.
    fn pits(&self) -> HashSet<Cell> {
        let [x0, z0, x1, z1] = self.bounds;
        let mut seen: HashSet<Cell> = HashSet::new();
        let mut out = HashSet::new();
        for start in (z0..=z1).flat_map(|z| (x0..=x1).map(move |x| (x, z))) {
            if self.cells.contains_key(&start) || !seen.insert(start) {
                continue;
            }
            let (mut gap, mut at, mut open) = (vec![start], 0, false);
            while let Some(&(x, z)) = gap.get(at) {
                at += 1;
                for n in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                    if !(x0..=x1).contains(&n.0) || !(z0..=z1).contains(&n.1) {
                        open = true;
                    } else if !self.cells.contains_key(&n) && seen.insert(n) {
                        gap.push(n);
                    }
                }
            }
            if !open && gap.len() > 2 {
                out.extend(gap);
            }
        }
        out
    }

    /// Whether `at` lies past an end of its own row, with no other ground
    /// between.
    fn beside(&self, at: Cell, quads: &HashMap<Cell, usize>) -> bool {
        let ends = |row: &BTreeSet<i32>| Some((*row.first()?, *row.last()?));
        let Some((first, last)) = self.rows.get(&at.1).and_then(ends) else {
            return false;
        };
        let mut between = if at.0 < first {
            at.0..first
        } else {
            last + 1..at.0 + 1
        };
        !(first..=last).contains(&at.0)
            && between.len() <= APRON_CELLS as usize
            && !between.any(|x| quads.contains_key(&(x, at.1)))
    }

    /// The ground a bare cell repeats, and which way it is mirrored: the
    /// piece's nearest cell along its row or its column, as far inside the
    /// edge as `at` is outside it.
    fn look(&self, at: Cell) -> (usize, usize) {
        let (col, row) = at;
        // Its distance to the line's nearest cell, and the cell as deep.
        let nearest = |lines: &HashMap<i32, BTreeSet<i32>>, line: i32, v: i32| {
            let cells = lines.get(&line)?;
            let (below, above) = (cells.range(..v).next_back(), cells.range(v..).next());
            let rim = match (below, above) {
                (Some(b), Some(a)) if a - v < v - b => *a,
                (Some(b), _) => *b,
                (None, a) => *a?,
            };
            let n = (v - rim).abs();
            let deep = rim + (rim - v).signum() * (n - 1);
            Some((n, if cells.contains(&deep) { deep } else { rim }))
        };
        let by_row = nearest(&self.rows, row, col);
        let by_col = nearest(&self.cols, col, row);
        match (by_row, by_col) {
            (Some((n, _)), Some((m, z))) if m < n => (self.cells[&(col, z)], 2),
            (Some((_, x)), _) => (self.cells[&(x, row)], 1),
            (None, Some((_, z))) => (self.cells[&(col, z)], 2),
            // Off a corner: the row the piece ends with, run on.
            (None, None) => {
                let [_, z0, _, z1] = self.bounds;
                let inner = if row < z0 {
                    2 * z0 - 1 - row
                } else {
                    2 * z1 + 1 - row
                };
                let (quad, flip) = self.look((col, inner.clamp(z0, z1)));
                (quad, flip ^ 2)
            }
        }
    }

    /// The vertex a bare corner is level with: the nearest one of the piece on
    /// its corner line, or on the last line past an end. One answer a corner,
    /// so neighbouring cells meet.
    fn level(&self, (x, z): Cell) -> usize {
        let [_, z0, _, z1] = self.bounds;
        let line = &self.corners[&z.clamp(z0, z1 + 1)];
        let below = line.range(..=x).next_back();
        let above = line.range(x..).next();
        match (below, above) {
            (Some(b), Some(a)) if a.0 - x < x - b.0 => *a.1,
            (Some(b), _) => *b.1,
            (None, Some(a)) => *a.1,
            (None, None) => unreachable!("a corner line has a corner"),
        }
    }

    /// Append the quad of bare cell `at`; its first vertex.
    fn lay(&self, hf: &mut WalkHeightfield, at: Cell) -> usize {
        let base = hf.positions.len();
        let (look, flip) = self.look(at);
        for corner in 0..4usize {
            let (x, z) = (at.0 + (corner & 1) as i32, at.1 + (corner >> 1) as i32);
            let edge = self.level((x, z));
            hf.positions
                .push([x as f32 * CELL, hf.positions[edge][1], z as f32 * CELL]);
            hf.corner_tiers.push(hf.corner_tiers[edge]);
            let from = look + (corner ^ flip);
            hf.uvs.push(hf.uvs[from]);
            hf.tile_ids.push(hf.tile_ids[from]);
            hf.cba_tsb.push(hf.cba_tsb[from]);
            hf.colors.push(hf.colors[from]);
            // Under everything the map draws.
            hf.far_bucket.push(true);
        }
        base
    }
}

/// Ground of an open piece that the walk region leaves out between the region
/// and the camera.
///
/// Retail draws no cell outside the region's box, and its picture ends before
/// the box does. The *Far* camera sees past it: `uru2`'s grass goes on for four
/// rows south of the box its entrance stands in, and the picture ended there
/// in a black strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NearGround {
    /// The piece's place in [`WalkHeightfield::aprons`].
    piece: usize,
    /// The sides of the box that face the camera: low `x`, low `z`, high `x`,
    /// high `z`.
    sides: [bool; 4],
}

impl NearGround {
    /// The piece under cell `(col, row)`, seen from past `sides`.
    pub fn at(hf: &WalkHeightfield, cell: [i32; 2], sides: [bool; 4]) -> Option<Self> {
        let piece = 2 * piece_at(hf, cell)?;
        sides.contains(&true).then_some(Self { piece, sides })
    }

    /// The quads it adds to the crop of `cells`.
    pub fn indices(&self, hf: &WalkHeightfield, cells: &ViewCells) -> Vec<u32> {
        let [x0, z0, x1, z1] = drawn_box(cells);
        let near = |b: &&u32| {
            let (col, row) = cell_of(hf, **b);
            let past = [x0 - col, z0 - row, col + 1 - x1, row + 1 - z1];
            // As far as a row runs on, and no further.
            past.iter().all(|&n| n <= APRON_CELLS)
                && past.iter().zip(self.sides).any(|(&n, near)| near && n > 0)
        };
        let own = hf.aprons[self.piece].cells.iter();
        own.filter(near).flat_map(|b| quad(*b)).collect()
    }

    /// `stamp` of a crop these cells are drawn with.
    pub fn stamp(near: Option<Self>, stamp: u32) -> u32 {
        near.map_or(stamp, |n| {
            let sides = (n.sides.iter()).fold(1, |bits, &s| bits << 1 | u32::from(s));
            (stamp.rotate_left(5) ^ (sides << 16 | n.piece as u32)).max(1)
        })
    }
}

/// The open piece whose bounds hold cell `(col, row)`.
fn piece_at(hf: &WalkHeightfield, [col, row]: [i32; 2]) -> Option<usize> {
    hf.aprons.iter().step_by(2).position(|a| {
        let [x0, z0, x1, z1] = a.bounds;
        (x0..=x1).contains(&col) && (z0..=z1).contains(&row)
    })
}

/// The cell of a quad's first vertex.
fn cell_of(hf: &WalkHeightfield, base: u32) -> Cell {
    let p = hf.positions[base as usize];
    ((p[0] / CELL) as i32, (p[2] / CELL) as i32)
}

/// The cells the crop can draw, `[x0, z0, x1, z1]`, ends left out: the walk
/// region's box less its first row, which the ground emitter starts after
/// ([`ViewCells::ground_visible`]).
fn drawn_box(cells: &ViewCells) -> [i32; 4] {
    let [x0, z0, x1, z1] = cells.region.map(i32::from);
    [x0, z0 + 1, x1, z1]
}

/// A ground quad's triangles from its first vertex, wound as
/// [`crate::field_ground::render_indices`] winds the map's.
fn quad(b: u32) -> [u32; 6] {
    [b, b + 2, b + 1, b + 1, b + 2, b + 3]
}

/// What apron `at` adds to the ground a frame draws: its own quads, and the
/// piece's cells past the sides of the walk region (`cells`' box). The crop
/// ends the ground at that box, which a 4:3 view stops short of; without
/// those columns the apron stood off from the ground it continues. The apron
/// with the ends takes the cells past the box's ends too, and where it crosses
/// another piece it draws only past the box, where the crop took that piece
/// away.
pub fn indices(hf: &WalkHeightfield, at: usize, cells: Option<&ViewCells>) -> Vec<u32> {
    let apron = &hf.aprons[at];
    let mut out = Vec::new();
    if let Some([x0, z0, x1, z1]) = cells.map(drawn_box) {
        let past = |b: &u32| {
            let (col, row) = cell_of(hf, *b);
            !(x0..x1).contains(&col) || (with_ends(at) && !(z0..z1).contains(&row))
        };
        let own = apron.cells.iter().filter(|b| past(b));
        out.extend(
            own.chain(apron.over.iter().filter(|b| past(b)))
                .flat_map(|b| quad(*b)),
        );
    }
    out.extend_from_slice(&apron.indices);
    out
}

/// The open pieces of a grid: its cells joined edge to edge, by the module's
/// two measures.
fn open_pieces(quads: &HashMap<Cell, usize>) -> Vec<Vec<Cell>> {
    let mut cells: Vec<Cell> = quads.keys().copied().collect();
    cells.sort_unstable();
    let mut seen: HashSet<Cell> = HashSet::new();
    let mut out = Vec::new();
    for start in cells {
        if !seen.insert(start) {
            continue;
        }
        let mut piece = vec![start];
        let mut at = 0;
        while let Some(&(x, z)) = piece.get(at) {
            at += 1;
            for n in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                if quads.contains_key(&n) && seen.insert(n) {
                    piece.push(n);
                }
            }
        }
        let span = |f: fn(&Cell) -> i32| {
            let (lo, hi) = piece
                .iter()
                .map(f)
                .fold((i32::MAX, i32::MIN), |(l, h), v| (l.min(v), h.max(v)));
            (hi - lo + 1) as usize
        };
        let around = span(|c| c.0) * span(|c| c.1);
        if piece.len() >= OPEN_CELLS && piece.len() * 100 >= around * OPEN_FILL {
            out.push(piece);
        }
    }
    out
}

/// The apron this frame draws, as its place in [`WalkHeightfield::aprons`]:
/// that of the piece under the camera's focus, on a view `widened` past 4:3 of
/// a scene that clears to a ground's colour. Under a dark one ([`DARK_CLEAR`]) seen from
/// above ([`LEAST_DIP`]) it takes the ends and the gaps too; a lighter one keeps
/// its horizon, and a blue one ([`SKY_BLUE`]) ends the ground, unless the grid
/// is what ends it ([`cut_by_the_grid`]). The hosts
/// append its [`indices`] to the ground's cropped list.
pub fn under(
    hf: &WalkHeightfield,
    widened: bool,
    camera: &RetailCamGlobals,
    clear_rgb: [u8; 3],
) -> Option<usize> {
    let [red, _, blue] = clear_rgb;
    if !widened {
        return None;
    }
    let sky = blue.saturating_sub(red) >= SKY_BLUE;
    let [col, _, row] = camera.focus_world().map(|v| v.div_euclid(CELL as i32));
    let sides = piece_at(hf, [col, row])?;
    if sky && !cut_by_the_grid(hf.aprons[2 * sides].bounds) {
        return None;
    }
    if clear_rgb == [0; 3] && !hf.aprons[2 * sides].under_black {
        return None;
    }
    let dark = clear_rgb.iter().all(|&c| c <= DARK_CLEAR);
    Some(2 * sides + usize::from(dark && looks_down(camera)))
}

/// Whether the whole picture looks down, its top edge by [`LEAST_DIP`], so that
/// no horizon is in it.
pub fn looks_down(camera: &RetailCamGlobals) -> bool {
    // The projection's centre line stands 112 lines under the top of the frame.
    let pitch = camera.0[0] as f32 * std::f32::consts::TAU / 4096.0;
    let dip = pitch - (112.0 / camera.h().max(1) as f32).atan();
    dip.tan() >= LEAST_DIP
}

/// Whether a piece reaches the first or the last column of the floor grid, so
/// that the map's size ends it and not an edge the map gave it.
fn cut_by_the_grid([x0, _, x1, _]: [i32; 4]) -> bool {
    x0 <= 0 || x1 >= LAST_COLUMN
}

/// Whether apron `at` is one with the ends and gaps ([`extend`] lays the sides
/// first).
fn with_ends(at: usize) -> bool {
    at % 2 == 1
}

/// A ground crop's stamp with the apron it is drawn with: moves whenever
/// either does, and is `0` only with neither.
pub fn stamp(crop: u32, apron: Option<usize>) -> u32 {
    apron.map_or(crop, |a| (crop.rotate_left(7) ^ (a as u32 + 1)).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid of `cells`, one quad each, its corner tiers by `tier`.
    fn grid(cells: impl IntoIterator<Item = Cell>, tier: fn(i32, i32) -> u8) -> WalkHeightfield {
        let mut hf = WalkHeightfield::default();
        for (col, row) in cells {
            let b = hf.positions.len() as u32;
            for c in 0..4 {
                let (x, z) = (col + (c & 1), row + (c >> 1));
                let t = tier(x, z);
                hf.positions
                    .push([x as f32 * CELL, f32::from(t), z as f32 * CELL]);
                hf.corner_tiers.push(t);
                hf.uvs.push([(col as u8) * 2 + (c & 1) as u8, 0]);
                hf.tile_ids.push(0);
                hf.cba_tsb.push([1, 9]);
                hf.colors.push([0x80; 3]);
                hf.far_bucket.push(false);
            }
            hf.indices.extend([b, b + 1, b + 2, b + 1, b + 3, b + 2]);
        }
        hf
    }

    /// A field camera at `pitch`, `H` 768, focused inside cell `(col, row)`.
    fn looking(pitch: i32, col: i32, row: i32) -> RetailCamGlobals {
        let at = |v: i32| -(v * 128 + 64);
        RetailCamGlobals([pitch, 0, 0, 0, 0, 3686, at(col), 0, at(row), 768])
    }

    fn block(x: std::ops::Range<i32>, z: std::ops::Range<i32>) -> Vec<Cell> {
        z.flat_map(|z| x.clone().map(move |x| (x, z))).collect()
    }

    #[test]
    fn an_open_piece_runs_on_by_rows_and_a_room_does_not() {
        let mut cells = block(10..40, 0..20);
        let open = cells.len();
        cells.extend(block(45..55, 0..10));
        let map = grid(cells, |_, z| (z % 16) as u8);
        let mut hf = map.clone();
        extend(&mut hf, "");
        assert_eq!(hf.positions[..map.positions.len()], map.positions[..]);
        assert_eq!(hf.indices, map.indices, "the map's own list is untouched");
        assert_eq!(hf.aprons.len(), 2);
        assert_eq!(hf.aprons[0].bounds, [10, 0, 39, 19]);
        // Twenty-four cells west; east the same but for the rows that meet
        // the room five cells on.
        let n = APRON_CELLS as usize;
        assert_eq!(hf.aprons[0].indices.len() / 6, 20 * n + 10 * 5 + 10 * n);
        assert_eq!(map.positions.len(), (open + 100) * 4);
        // Level with the line they leave by, and mirrored at the seam.
        let sides = hf.aprons[0].indices.as_chunks::<6>().0;
        for (q, p) in (sides.iter())
            .map(|i| i[0] as usize / 4)
            .map(|q| (q, &hf.positions.as_chunks::<4>().0[q]))
        {
            for v in p {
                assert_eq!(v[1], ((v[2] / CELL) as i32 % 16) as f32);
            }
            if p[0][0] == 9.0 * CELL {
                assert_eq!(hf.uvs[q * 4 + 1], [20, 0], "the seam shares its texel");
            }
        }
        assert!(hf.far_bucket[map.positions.len()..].iter().all(|&f| f));
    }

    #[test]
    fn a_region_narrower_than_its_piece_leaves_no_gap_before_the_apron() {
        let mut hf = grid(block(4..34, 0..20), |_, _| 0);
        extend(&mut hf, "");
        let cells =
            crate::field_view_window::view_cells(&legaia_engine_field::camera::FieldCullView {
                focus_stored: [-13 * 128, -10 * 128],
                attr_box: [8, 0, 30, 20],
                window: [-6, -6, 6, 6],
            });
        let own = hf.aprons[0].indices.len();
        // Four columns either side of the region, twenty rows each.
        assert_eq!(indices(&hf, 0, Some(&cells)).len(), own + 8 * 20 * 6);
        assert_eq!(indices(&hf, 0, None).len(), own, "the whole map is drawn");
    }

    /// The cells between the region and the eye draw, once each, and those past
    /// the box's other sides do not.
    #[test]
    fn the_region_leaves_no_strip_before_the_camera() {
        let mut hf = grid(block(4..34, 0..20), |_, _| 0);
        extend(&mut hf, "uru2");
        let cells =
            crate::field_view_window::view_cells(&legaia_engine_field::camera::FieldCullView {
                focus_stored: [-13 * 128, -10 * 128],
                attr_box: [8, 4, 30, 18],
                window: [-12, -12, 12, 12],
            });
        let south = NearGround::at(&hf, [13, 10], [false, true, false, false]).unwrap();
        let mut drawn: Vec<Cell> = south
            .indices(&hf, &cells)
            .iter()
            .step_by(6)
            .map(|&b| cell_of(&hf, b))
            .collect();
        // Row 4 is the box's own first row, which the emitter starts after.
        assert!(!cells.ground_visible(13, 4) && cells.ground_visible(13, 5));
        drawn.sort_unstable();
        let mut want = block(4..34, 0..5);
        want.sort_unstable();
        assert_eq!(drawn, want);
        assert_eq!(NearGround::at(&hf, [40, 10], [true; 4]), None, "no piece");
        assert_eq!(NearGround::at(&hf, [13, 10], [false; 4]), None);
        assert_eq!(NearGround::stamp(None, 7), 7);
        assert_ne!(NearGround::stamp(Some(south), 7), 7);
    }

    /// Under a dark clear the ends, the notches and a one-cell gap are filled,
    /// level with the ground they meet; an enclosed pit is not, and cells over
    /// another piece draw only where the crop takes that piece away.
    #[test]
    fn the_ends_and_gaps_are_filled_and_a_pit_is_not() {
        let mut cells = block(30..60, 20..40);
        cells.retain(|&c| c != (35, 25) && !block(40..43, 30..32).contains(&c));
        cells.retain(|&(x, z)| z > 21 || x > 50);
        cells.extend(block(64..70, 20..30));
        let map = grid(cells, |x, z| ((x * 3 + z * 5) % 16) as u8);
        let mut hf = map.clone();
        extend(&mut hf, "");
        let all = &hf.aprons[1];
        let at = |b: u32| {
            let p = hf.positions[b as usize];
            ((p[0] / CELL) as i32, (p[2] / CELL) as i32)
        };
        let drawn: HashSet<Cell> = all.indices.iter().step_by(6).map(|&b| at(b)).collect();
        for c in [(35, 25), (30, 20), (45, 45), (45, 15), (10, 10), (62, 45)] {
            assert!(drawn.contains(&c), "{c:?}");
        }
        assert!(!drawn.contains(&(41, 31)), "a pit keeps its bottom");
        let over: HashSet<Cell> = all.over.iter().map(|&b| at(b)).collect();
        assert_eq!(over, block(64..70, 20..30).into_iter().collect());
        // One height a corner, the map's own where it has one.
        let mut heights: HashMap<Cell, f32> = HashMap::new();
        for p in hf.positions.iter().filter(|p| p[0] < 64.0 * CELL) {
            let corner = ((p[0] / CELL) as i32, (p[2] / CELL) as i32);
            assert_eq!(*heights.entry(corner).or_insert(p[1]), p[1], "{corner:?}");
        }
        let cells = |region: [i32; 4]| {
            crate::field_view_window::view_cells(&legaia_engine_field::camera::FieldCullView {
                focus_stored: [-45 * 128, -30 * 128],
                attr_box: region.map(|v| v as _),
                window: [-6, -6, 6, 6],
            })
        };
        let own = all.indices.len();
        assert_eq!(indices(&hf, 1, Some(&cells([30, 19, 90, 40]))).len(), own);
        let cropped = indices(&hf, 1, Some(&cells([30, 19, 60, 40])));
        assert_eq!(cropped.len(), own + 60 * 6);
        // A box from row 20 draws from row 21: the fifteen cells of row 20.
        let late = indices(&hf, 1, Some(&cells([30, 20, 90, 40])));
        assert_eq!(late.len(), own + 15 * 6);
    }

    #[test]
    fn a_ragged_cave_is_not_open_ground() {
        // Passages five cells wide in a ring: large, and mostly empty inside.
        let ring = block(0..60, 0..60)
            .into_iter()
            .filter(|&(x, z)| !(5..55).contains(&x) || !(5..55).contains(&z));
        let mut hf = grid(ring, |_, _| 0);
        extend(&mut hf, "");
        assert!(hf.aprons.is_empty());
    }

    #[test]
    fn only_a_widened_view_of_a_coloured_scene_draws_the_piece_in_focus() {
        let mut cells = block(0..30, 0..20);
        cells.extend(block(40..70, 0..20));
        let mut hf = grid(cells, |_, _| 0);
        let bare = hf.clone();
        extend(&mut hf, "");
        let forest = [8, 8, 8];
        let at = &looking(0x180, 45, 3);
        assert_eq!(under(&hf, true, at, forest), Some(3));
        assert_eq!(under(&hf, true, at, [168, 168, 176]), Some(2), "a haze");
        let shallow = &looking(0xA0, 45, 3);
        assert_eq!(under(&hf, true, shallow, forest), Some(2), "a horizon");
        assert_eq!(under(&hf, false, at, forest), None);
        assert_eq!(under(&hf, true, at, [0; 3]), None);
        for named in GROUND_UNDER_BLACK {
            let mut open = bare.clone();
            extend(&mut open, named);
            assert_eq!(under(&open, true, at, [0; 3]), Some(3), "{named}");
            assert_eq!(under(&open, false, at, [0; 3]), None);
        }
        // The credits' garden (`edteien`) ends in its sky; Jeremi's plain, cut
        // off by the grid's first column, does not.
        assert_eq!(under(&hf, true, at, [128, 128, 255]), None);
        let west = &looking(0x226, 11, 12);
        assert_eq!(under(&hf, true, west, [128, 128, 255]), Some(0));
        assert_eq!(under(&hf, false, west, [128, 128, 255]), None);
        assert_eq!(under(&hf, true, &looking(0x180, 35, 0), forest), None);
        assert_eq!(stamp(0, None), 0);
        assert_ne!(stamp(5, Some(0)), stamp(5, Some(1)));
    }
}

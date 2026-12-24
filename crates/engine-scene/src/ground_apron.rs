//! Open field ground carried past the edge of its piece of map.
//!
//! A field map lays its places out side by side on one `128 x 128` grid, and
//! a stretch of forest or meadow ends where its cells do. Retail frames it
//! 4:3, inside that edge. A wide view reaches past it, where the ground
//! stopped on a straight line with the clear colour beyond. The rows of an
//! open piece run on outward from their last cells, each one a mirror of the
//! ground it leaves. A port addition with no retail counterpart: only a
//! widened view draws it, and the hosts leave it out of a session held to the
//! original game.
//!
//! What counts as open ground is read off the map and the scene:
//!
//! - the piece holds at least [`OPEN_CELLS`] cells joined edge to edge and
//!   fills [`OPEN_FILL`] of the rectangle round it. A room's floor is a tenth
//!   of that size, and a cave's passages leave most of theirs empty;
//! - the scene clears to a colour. A map shown to its edge is given one near
//!   its ground's (the forests' `(8, 8, 8)`), where halls and rooms stand in
//!   plain black, which a wide view keeps.

use std::collections::{HashMap, HashSet};

use legaia_scene_formats::field_objects::{GroundApron, WalkHeightfield};

use crate::field_view_window::ViewCells;

/// Cells a row runs on, on each side.
pub const APRON_CELLS: i32 = 24;

/// Fewest cells of an open piece.
pub const OPEN_CELLS: usize = 400;

/// Least share of its bounding rectangle an open piece fills, in percent.
pub const OPEN_FILL: usize = 60;

const CELL: f32 = 128.0;

type Cell = (i32, i32);

/// Lay the aprons of every open piece of `hf` behind its own vertices. The
/// map's vertices and indices keep their places, and the new quads are
/// indexed by [`WalkHeightfield::aprons`] alone, so a host that never asks
/// for them ([`under`]) draws the map as it was.
pub fn extend(hf: &mut WalkHeightfield) {
    // Each quad's first vertex, by cell (the builder's lowest corner first).
    let quads: HashMap<Cell, usize> = (hf.positions.as_chunks::<4>().0.iter().enumerate())
        .map(|(q, p)| (((p[0][0] / CELL) as i32, (p[0][2] / CELL) as i32), q * 4))
        .collect();
    for piece in open_pieces(&quads) {
        let mut rows: HashMap<i32, (i32, i32)> = HashMap::new();
        for &(col, row) in &piece {
            let rim = rows.entry(row).or_insert((col, col));
            *rim = (rim.0.min(col), rim.1.max(col));
        }
        let mut rows: Vec<_> = rows.into_iter().collect();
        rows.sort_unstable();
        let cols = |f: fn(i32, i32) -> i32| piece.iter().map(|c| c.0).reduce(f).unwrap_or(0);
        let mut apron = GroundApron {
            bounds: [
                cols(i32::min),
                rows[0].0,
                cols(i32::max),
                rows[rows.len() - 1].0,
            ],
            cells: (piece.iter().map(|c| (c.0, quads[c] as u32))).collect(),
            indices: Vec::new(),
        };
        for far in [false, true] {
            let rim_of = |&(row, (first, last)): &(i32, (i32, i32))| {
                let col = if far { last } else { first };
                (row, col, quads[&(col, row)])
            };
            // The vertex a corner line leaves the piece by: the outer one of
            // the two rows that share it, so neighbouring rows meet.
            let mut line: HashMap<i32, (i32, usize)> = HashMap::new();
            for (row, col, q) in rows.iter().map(rim_of) {
                for z in 0..2 {
                    let e = line.entry(row + z as i32).or_insert((col, q + z * 2));
                    if (far && col > e.0) || (!far && col < e.0) {
                        *e = (col, q + z * 2);
                    }
                }
            }
            let step = if far { 1 } else { -1 };
            for (row, col, rim) in rows.iter().map(rim_of) {
                for n in 1..=APRON_CELLS {
                    let at = (col + step * n, row);
                    if quads.contains_key(&at) {
                        break;
                    }
                    let look = (quads.get(&(col - step * (n - 1), row)).copied()).unwrap_or(rim);
                    let base = hf.positions.len();
                    for corner in 0..4usize {
                        let (x, z) = (corner & 1, corner >> 1);
                        let inner = (x == 0) == far;
                        let edge = if n == 1 && inner {
                            rim + z * 2 + usize::from(far)
                        } else {
                            line[&(row + z as i32)].1 + usize::from(far)
                        };
                        hf.positions.push([
                            (at.0 + x as i32) as f32 * CELL,
                            hf.positions[edge][1],
                            (row + z as i32) as f32 * CELL,
                        ]);
                        hf.corner_tiers.push(hf.corner_tiers[edge]);
                        let from = look + (corner ^ 1);
                        hf.uvs.push(hf.uvs[from]);
                        hf.tile_ids.push(hf.tile_ids[from]);
                        hf.cba_tsb.push(hf.cba_tsb[from]);
                        hf.colors.push(hf.colors[from]);
                        // Under everything the map draws.
                        hf.far_bucket.push(true);
                    }
                    apron.indices.extend(quad(base as u32));
                }
            }
        }
        hf.aprons.push(apron);
    }
}

/// A ground quad's triangles from its first vertex, wound as
/// [`crate::field_ground::render_indices`] winds the map's.
fn quad(b: u32) -> [u32; 6] {
    [b, b + 2, b + 1, b + 1, b + 2, b + 3]
}

/// What apron `at` adds to the ground a frame draws: its own quads, and the
/// piece's cells past the sides of the walk region (`cells`' box). The crop
/// ends the ground at that box, which a 4:3 view stops short of; without
/// those columns the apron stood off from the ground it continues.
pub fn indices(hf: &WalkHeightfield, at: usize, cells: Option<&ViewCells>) -> Vec<u32> {
    let apron = &hf.aprons[at];
    let mut out = Vec::new();
    if let Some([x0, _, x1, _]) = cells.map(|c| c.region.map(i32::from)) {
        let past = apron.cells.iter().filter(|c| !(x0..x1).contains(&c.0));
        out.extend(past.flat_map(|c| quad(c.1)));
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
/// that of the piece under `focus` (world `x, z`), on a view `widened` past
/// 4:3 of a scene that clears to a colour. The hosts append its [`indices`]
/// to the ground's cropped list.
pub fn under(
    hf: &WalkHeightfield,
    widened: bool,
    focus: [f32; 2],
    clear_rgb: [u8; 3],
) -> Option<usize> {
    if !widened || clear_rgb == [0; 3] {
        return None;
    }
    let (col, row) = (
        (focus[0] / CELL).floor() as i32,
        (focus[1] / CELL).floor() as i32,
    );
    hf.aprons.iter().position(|a| {
        let [x0, z0, x1, z1] = a.bounds;
        (x0..=x1).contains(&col) && (z0..=z1).contains(&row)
    })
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
        extend(&mut hf);
        assert_eq!(hf.positions[..map.positions.len()], map.positions[..]);
        assert_eq!(hf.indices, map.indices, "the map's own list is untouched");
        assert_eq!(hf.aprons.len(), 1);
        assert_eq!(hf.aprons[0].bounds, [10, 0, 39, 19]);
        // Twenty-four cells west; east the same but for the rows that meet
        // the room five cells on.
        let n = APRON_CELLS as usize;
        assert_eq!(hf.aprons[0].indices.len() / 6, 20 * n + 10 * 5 + 10 * n);
        assert_eq!(map.positions.len(), (open + 100) * 4);
        // Level with the line they leave by, and mirrored at the seam.
        for (q, p) in hf.positions.as_chunks::<4>().0.iter().enumerate() {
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
        extend(&mut hf);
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

    #[test]
    fn a_ragged_cave_is_not_open_ground() {
        // Passages five cells wide in a ring: large, and mostly empty inside.
        let ring = block(0..60, 0..60)
            .into_iter()
            .filter(|&(x, z)| !(5..55).contains(&x) || !(5..55).contains(&z));
        let mut hf = grid(ring, |_, _| 0);
        extend(&mut hf);
        assert!(hf.aprons.is_empty());
    }

    #[test]
    fn only_a_widened_view_of_a_coloured_scene_draws_the_piece_in_focus() {
        let mut cells = block(0..30, 0..20);
        cells.extend(block(40..70, 0..20));
        let mut hf = grid(cells, |_, _| 0);
        extend(&mut hf);
        let forest = [8, 8, 8];
        let at = [45.0 * CELL, 3.0 * CELL];
        assert_eq!(under(&hf, true, at, forest), Some(1));
        assert_eq!(under(&hf, false, at, forest), None);
        assert_eq!(under(&hf, true, at, [0; 3]), None);
        assert_eq!(under(&hf, true, [35.0 * CELL, 0.0], forest), None);
        assert_eq!(stamp(0, None), 0);
        assert_ne!(stamp(5, Some(0)), stamp(5, Some(1)));
    }
}

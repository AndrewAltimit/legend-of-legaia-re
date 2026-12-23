//! The overworld's sea carried past the edge of its map.
//!
//! A kingdom's ground is a grid of `128 x 128` cells and ends with it. Retail
//! never shows that end: the map display holds its cursor far enough in for a
//! 4:3 picture. A 21:9 one reaches past it, where the sea stopped on a
//! straight line with the haze colour beyond. Each row and column whose
//! outermost cell is open sea repeats its last cells outward. A port addition with
//! no retail counterpart: the hosts leave it out of a session held to the
//! original game.

use std::collections::HashMap;

use legaia_scene_formats::field_objects::WalkHeightfield;

/// The palette word (CBA) of the open sea, VRAM `(0, 506)`
/// ([`crate::clut_walk_anim::OCEAN_HEAD_CLUT`]).
const SEA_CBA: u16 = (crate::clut_walk_anim::OCEAN_HEAD_CLUT.1 << 6)
    | (crate::clut_walk_anim::OCEAN_HEAD_CLUT.0 >> 4);

/// Cells the sea runs on past the map, on each side.
pub const APRON_CELLS: i32 = 24;

/// The sea's swell is drawn over blocks of cells: the apron repeats the last
/// this many of its line, where they are sea too.
const BLOCK: i32 = 4;

const CELL: f32 = 128.0;

/// Repeat the open sea on the map's rim [`APRON_CELLS`] cells outward.
/// The new quads follow the map's own, whose vertices and indices keep their
/// places.
pub fn extend(hf: &mut WalkHeightfield) {
    // Each quad's first vertex, by cell. The builder pushes four a cell, the
    // lowest corner first.
    let mut quads: HashMap<(i32, i32), usize> = (0..hf.positions.len() / 4)
        .map(|q| {
            let p = hf.positions[q * 4];
            (((p[0] / CELL) as i32, (p[2] / CELL) as i32), q * 4)
        })
        .collect();
    // Rows first, then the columns of the rows so lengthened: the corners
    // fill by themselves.
    for along_x in [true, false] {
        let mut rims: HashMap<i32, (i32, i32)> = HashMap::new();
        for &(col, row) in quads.keys() {
            let (line, at) = if along_x { (row, col) } else { (col, row) };
            let rim = rims.entry(line).or_insert((at, at));
            *rim = (rim.0.min(at), rim.1.max(at));
        }
        let mut lines: Vec<_> = rims.into_iter().collect();
        lines.sort_unstable();
        for (line, (first, last)) in lines {
            for (rim, step) in [(first, -1), (last, 1)] {
                let key = |at: i32| if along_x { (at, line) } else { (line, at) };
                let from = quads[&key(rim)];
                if hf.cba_tsb[from][0] != SEA_CBA {
                    continue;
                }
                for n in 1..=APRON_CELLS {
                    let at = key(rim + step * n);
                    let back = key(rim + step * ((n - 1) % BLOCK + 1 - BLOCK));
                    let look = (quads.get(&back).copied())
                        .filter(|&q| hf.cba_tsb[q][0] == SEA_CBA)
                        .unwrap_or(from);
                    let to = push_cell(hf, (from, look), at, along_x, step > 0);
                    quads.insert(at, to);
                }
            }
        }
    }
}

/// Lay a quad at cell `at`, textured as the quad at `look` and level with the
/// edge it leaves the quad at `from` by: the `far` one of the axis it goes
/// out along.
fn push_cell(
    hf: &mut WalkHeightfield,
    (from, look): (usize, usize),
    at: (i32, i32),
    along_x: bool,
    far: bool,
) -> usize {
    let base = hf.positions.len();
    for corner in 0..4usize {
        let bit = if along_x { 1 } else { 2 };
        let edge = from + if far { corner | bit } else { corner & !bit };
        hf.positions.push([
            (at.0 + (corner & 1) as i32) as f32 * CELL,
            hf.positions[edge][1],
            (at.1 + (corner >> 1) as i32) as f32 * CELL,
        ]);
        hf.corner_tiers.push(hf.corner_tiers[edge]);
        hf.uvs.push(hf.uvs[look + corner]);
        hf.tile_ids.push(hf.tile_ids[look + corner]);
        hf.cba_tsb.push(hf.cba_tsb[look + corner]);
        hf.colors.push(hf.colors[look + corner]);
        hf.far_bucket.push(hf.far_bucket[look + corner]);
    }
    let b = base as u32;
    hf.indices
        .extend_from_slice(&[b, b + 1, b + 2, b + 1, b + 3, b + 2]);
    base
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A strip of cells on row 0, `sea` or land, one quad each.
    fn strip(sea: &[bool]) -> WalkHeightfield {
        let mut hf = WalkHeightfield::default();
        for (col, &sea) in sea.iter().enumerate() {
            let base = hf.positions.len() as u32;
            for c in 0..4 {
                hf.positions
                    .push([(col + (c & 1)) as f32 * CELL, 5.0, (c >> 1) as f32 * CELL]);
                hf.cba_tsb.push([if sea { SEA_CBA } else { 1 }, 9]);
                hf.uvs.push([c as u8, 0]);
                hf.tile_ids.push(0);
                hf.colors.push([0x80; 3]);
                hf.corner_tiers.push(0);
                hf.far_bucket.push(false);
            }
            hf.indices
                .extend([base, base + 1, base + 2, base + 1, base + 3, base + 2]);
        }
        hf
    }

    #[test]
    fn the_sea_runs_on_and_the_land_ends() {
        let map = strip(&[false, true]);
        let mut hf = map.clone();
        extend(&mut hf);
        assert_eq!(
            hf.positions[..8],
            map.positions[..],
            "the map keeps its place"
        );
        assert_eq!(hf.indices[..12], map.indices[..]);
        let n = APRON_CELLS as usize;
        // East of the sea, then north and south of every sea column.
        assert_eq!(hf.quad_count(), 2 + n + 2 * n * (n + 1));
        let west = hf.positions.iter().map(|p| p[0]).fold(f32::MAX, f32::min);
        let east = hf.positions.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
        assert_eq!((west, east), (0.0, (2 + n) as f32 * CELL));
        assert!(hf.positions.iter().all(|p| p[1] == 5.0));
        // One quad a cell.
        let cells: std::collections::HashSet<_> = hf
            .positions
            .chunks(4)
            .map(|q| (q[0][0] as i32, q[0][2] as i32))
            .collect();
        assert_eq!(cells.len(), hf.quad_count());
        assert!(hf.cba_tsb[8..].iter().all(|c| c[0] == SEA_CBA));
    }

    #[test]
    fn a_map_with_no_sea_on_its_rim_is_left_alone() {
        let mut hf = strip(&[false, true, false]);
        // The middle column still opens north and south.
        extend(&mut hf);
        assert_eq!(hf.quad_count(), 3 + 2 * APRON_CELLS as usize);
        let mut land = strip(&[false, false]);
        extend(&mut land);
        assert_eq!(land.quad_count(), 2);
    }
}

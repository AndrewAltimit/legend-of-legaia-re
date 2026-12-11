//! Which kingdom-overworld continent cells the ground emitter `FUN_801F89B8`
//! (PROT 0901) links, and which it drops before writing a packet.
//!
//! Per cell the emitter has the four corners on screen, each `SY` already
//! bent by the curvature table (`0x801F8BE4..0x801F8C34`), in packet order
//! `(x, z)`, `(x + 1, z)`, `(x, z + 1)`, `(x + 1, z + 1)` - the previous
//! column's pair and the new one. It drops the cell when
//!
//! 1. every corner sits at or below row 240 (`addi -0xF0` / `bltz` x4,
//!    `0x801F8C50..0x801F8C74`), at or left of column 0 (`bgtz` x4,
//!    `0x801F8CA0..0x801F8CB8`) or at or right of column 320 (`addi -0x140`
//!    / `bltz` x4, `0x801F8CC8..0x801F8CEC`) - there is no test above the
//!    top edge;
//! 2. the new column's first corner `(x + 1, z)` is nearer than `SZ = 0x40`
//!    (`mfc2 SZ1` / `addi -0x40` / `bltz` at `0x801F8CFC..0x801F8D08`);
//! 3. both halves face away: `NCLIP` over `(x + 1, z)`, `(x + 1, z + 1)`,
//!    `(x, z + 1)` above zero (`blez` at `0x801F8D38` keeps the cell on
//!    `<= 0`), then over `(x + 1, z)`, `(x, z)`, `(x, z + 1)` below zero
//!    (`bgez` at `0x801F8D64` keeps it on `>= 0`). The winding is the bent
//!    corners' - unlike the object leaves, the emitter bends `SXY` before
//!    its `NCLIP`.
//!
//! The rejections in 1 are the rasteriser's own clip: a quad with every
//! corner past one of those edges covers no pixel. 2 and 3 are what a host
//! has to apply; both hosts' mesh shaders do, per ground cell on the
//! overworld (`overworld_ground_linked` in `engine-render`'s VRAM-mesh
//! vertex stage, `overworldGroundLinked` on the play page).
//! `retail-exec`'s `view_window` holds this against the emitter.

/// The nearest `SZ` a cell's `(x + 1, z)` corner may sit at and still link
/// (`addi a3, a3, -0x40` at `0x801F8D04`).
pub const GROUND_NEAR_SZ: i32 = 0x40;

/// Why the emitter dropped a cell, or that it linked it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroundCellVerdict {
    Linked,
    /// Every corner past one screen edge (bottom, left or right).
    OffScreen,
    /// The `(x + 1, z)` corner nearer than [`GROUND_NEAR_SZ`].
    Near,
    /// Both halves face away on the bent corners.
    Wound,
}

/// `NCLIP` of three screen points (`MAC0`).
fn nclip(a: [i32; 2], b: [i32; 2], c: [i32; 2]) -> i64 {
    let [ax, ay] = a.map(i64::from);
    let [bx, by] = b.map(i64::from);
    let [cx, cy] = c.map(i64::from);
    ax * by + bx * cy + cx * ay - ax * cy - bx * ay - cx * by
}

/// The emitter's verdict for a cell whose corners stand at the bent screen
/// points `sxy` (packet order: `(x, z)`, `(x + 1, z)`, `(x, z + 1)`,
/// `(x + 1, z + 1)`, `y` down, as the GPU receives them) and whose `(x + 1,
/// z)` corner projects at `sz_x1z0`.
///
/// PORT: FUN_801F89B8 (off-screen, near and winding tests `0x801F8C38..0x801F8D78`)
///
/// REPLACED-BY: the mesh shaders' per-cell twin - `overworld_ground_dropped`
/// in `engine-render`'s VRAM-mesh vertex stage and `overworldGroundDropped`
/// on the play page - which the hosts run on every overworld ground cell;
/// this is the statement of the rule the differential holds them to.
pub fn ground_cell_verdict(sxy: [[i32; 2]; 4], sz_x1z0: i32) -> GroundCellVerdict {
    if sxy.iter().all(|p| p[1] >= 240)
        || sxy.iter().all(|p| p[0] <= 0)
        || sxy.iter().all(|p| p[0] >= 320)
    {
        return GroundCellVerdict::OffScreen;
    }
    if sz_x1z0 < GROUND_NEAR_SZ {
        return GroundCellVerdict::Near;
    }
    let [p0, p1, p2, p3] = sxy;
    if nclip(p1, p3, p2) <= 0 || nclip(p1, p0, p2) >= 0 {
        GroundCellVerdict::Linked
    } else {
        GroundCellVerdict::Wound
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_facing_away_drops_and_its_mirror_links() {
        // Screen-space square, corners in packet order.
        let front = [[10, 10], [20, 10], [10, 20], [20, 20]];
        let back = [[20, 10], [10, 10], [20, 20], [10, 20]];
        let a = ground_cell_verdict(front, 0x100);
        let b = ground_cell_verdict(back, 0x100);
        assert_ne!(a, b);
        assert!(matches!(
            a,
            GroundCellVerdict::Linked | GroundCellVerdict::Wound
        ));
        assert_eq!(ground_cell_verdict(front, 0x3F), GroundCellVerdict::Near);
        let below = [[10, 240], [20, 240], [10, 250], [20, 250]];
        assert_eq!(
            ground_cell_verdict(below, 0x100),
            GroundCellVerdict::OffScreen
        );
    }
}

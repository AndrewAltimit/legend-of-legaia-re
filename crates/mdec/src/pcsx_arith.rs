//! The PCSX-Redux MDEC's arithmetic, for scoring a movie frame against that
//! emulator's captures. An instrument, never a player's picture.
//!
//! The emulator runs the Arai-Agui-Nakajima IDCT in fixed point: the row and
//! column scales are folded into the quantiser (sixteen fraction bits), a
//! block keeps ten fraction bits, and each of the butterfly's five multiplies
//! truncates a twelve-bit constant's product. Its samples reach the colour
//! matrix unrounded and the pixel is rounded once. The decoder proper rounds
//! the exact transform, so the two land a unit or two apart.

use super::{Q_MAT, ZIGZAG};
use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(false);

/// Decode with the PCSX-Redux MDEC's arithmetic from here on.
pub fn set_pcsx_arithmetic(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub(super) fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// `1.082392`, `1.414214`, `1.847759`, `2.613126` in twelve bits.
const C1: i32 = 4433;
const C2: i32 = 5793;
const C3: i32 = 7568;
const C4: i32 = 10703;

fn round_shift(v: i32, n: u32) -> i32 {
    v.wrapping_add(1 << (n - 1)) >> n
}

/// The quantiser entry at scan position `pos` times its row and column scale
/// (`1` for index 0, `sqrt 2 * cos(k pi / 16)` for `k`), in sixteen bits.
fn scaled_quant(pos: usize) -> i32 {
    let s = |k: usize| {
        if k == 0 {
            1.0
        } else {
            std::f64::consts::SQRT_2 * (k as f64 * std::f64::consts::PI / 16.0).cos()
        }
    };
    let at = ZIGZAG[pos];
    let wide = (s(at / 8) * s(at % 8) * f64::from(1 << 20)).round() as i32;
    Q_MAT[at] * round_shift(wide, 4)
}

/// One eight-point pass over `v`.
fn pass(v: [i32; 8]) -> [i32; 8] {
    let mul = |a: i32, c: i32| a.wrapping_mul(c) >> 12;
    // The even half.
    let (sum, diff) = (v[0] + v[4], v[0] - v[4]);
    let outer = v[2] + v[6];
    let inner = mul(v[2] - v[6], C2) - outer;
    let even = [sum + outer, diff + inner, diff - inner, sum - outer];
    // The odd half.
    let (s35, d35) = (v[3] + v[5], v[3] - v[5]);
    let (s17, d17) = (v[1] + v[7], v[1] - v[7]);
    let turn = (d17 - d35).wrapping_mul(C3);
    let o0 = s17 + s35;
    let o1 = (d35.wrapping_mul(C4).wrapping_add(turn) >> 12) - o0;
    let o2 = mul(s17 - s35, C2) - o1;
    let o3 = (d17.wrapping_mul(C1).wrapping_sub(turn) >> 12) + o2;
    [
        even[0] + o0,
        even[1] + o1,
        even[2] + o2,
        even[3] - o3,
        even[3] + o3,
        even[2] - o2,
        even[1] - o1,
        even[0] - o0,
    ]
}

/// A block's samples, ten fraction bits, from its `(scan position, level)`
/// pairs, the first its DC.
pub(super) fn block(levels: &[(usize, i32)], qscale: i32) -> [i32; 64] {
    static QUANT: std::sync::OnceLock<[i32; 64]> = std::sync::OnceLock::new();
    let quant = QUANT.get_or_init(|| std::array::from_fn(scaled_quant));
    let mut b = [0i32; 64];
    for (i, &(pos, level)) in levels.iter().enumerate() {
        b[ZIGZAG[pos]] = if i == 0 {
            round_shift(quant[0].wrapping_mul(level), 9)
        } else {
            round_shift(level.wrapping_mul(quant[pos]).wrapping_mul(qscale), 12)
        };
    }
    for c in 0..8 {
        let col = pass(std::array::from_fn(|r| b[r * 8 + c]));
        for (r, v) in col.into_iter().enumerate() {
            b[r * 8 + c] = v;
        }
    }
    for row in b.as_chunks_mut::<8>().0 {
        *row = pass(*row);
    }
    b
}

/// The 24-bit pixel of three such samples.
pub(super) fn rgba(y: i32, cb: i32, cr: i32) -> [u8; 4] {
    let y = y.wrapping_mul(1024);
    let out = |c: i32| (round_shift(y.wrapping_add(c), 20) + 128).clamp(0, 255) as u8;
    [
        out(cr.wrapping_mul(1434)),
        out(cb.wrapping_mul(-351).wrapping_sub(cr.wrapping_mul(728))),
        out(cb.wrapping_mul(1807)),
        255,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The transform is the decoder's own to within a unit, and a DC-only
    /// block is flat at `DC / 4`.
    #[test]
    fn the_fixed_point_transform_tracks_the_exact_one() {
        let flat = block(&[(0, 100)], 1);
        assert!(flat.iter().all(|&v| v == 25 << 10));
        let levels = [(0usize, -37), (1, 5), (2, -9), (7, 3), (12, 2), (40, -1)];
        let mut exact = [0i32; 64];
        for (i, &(pos, l)) in levels.iter().enumerate() {
            exact[ZIGZAG[pos]] = if i == 0 {
                l * Q_MAT[0]
            } else {
                (l * Q_MAT[ZIGZAG[pos]] * 4 + 4) >> 3
            };
        }
        crate::idct_8x8(&mut exact);
        for (a, b) in block(&levels, 4).iter().zip(exact) {
            assert!((round_shift(*a, 10) - b).abs() <= 1, "{a} {b}");
        }
        assert_eq!(rgba(0, 0, 0), [128, 128, 128, 255]);
    }
}

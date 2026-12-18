//! PROT 0904's (Theeder, spell `0x82`) beam packets: the four packet
//! builders its tick body calls, turned into screen primitives from the
//! projected points of one tick's [`TheederPacket`].
//!
//! PORT: FUN_801F815C (the arm-9 lightning prong, `POLY_FT4`)
//! PORT: FUN_801F83A4 (the arm-11 charge beam, two `POLY_G4`)
//! PORT: FUN_801F8634 (the sweeping beam: trail fan, trail edge, core)
//! PORT: FUN_801F8B84 (the retracting trail fan)
//!
//! # What the retail builders do
//!
//! Each projects its world points through the GTE billboard projector
//! `FUN_800195A8` and allocates packets from the scratchpad pool
//! `0x1F800314 + 0x8C`, linking them into the ordering table at
//! `*(0x1F8003F4)`:
//!
//! - **`FUN_801F815C(a, b)`** - one `0x2F808080` `POLY_FT4` (textured,
//!   semi-transparent, raw texture) from `a` to `b`, `1 + w` pixels above and
//!   below each end, `w = (0x100 - z) >> 5` for a projected depth `z <=
//!   0x100` and `0` beyond. Texture page `0x27` (4bpp at VRAM `(448, 0)`,
//!   ABR 1), CLUT `0x7700` (`(0, 476)`), `u` across the bolt over one of four
//!   32-texel cells picked by `rand() & 3`, `v` `0..0x3F` along it. Linked at
//!   the two ends' average depth.
//! - **`FUN_801F83A4(a, b, level)`** - two `0x3B808080` `POLY_G4` (gouraud,
//!   semi-transparent) glowing out from the line `a..b`: one to the line
//!   offset by `(-4, -4)`, linked at OT entry `2`, one to `(+4, +4)`, linked
//!   at the average depth; the line edge carries `(level >> 5, level >> 5,
//!   level)` and the offset edge black.
//! - **`FUN_801F8634(a, b)`** - the trail fan: for each pair of consecutive
//!   ring tips `hist[i]`, `hist[i + 1]` one `POLY_G4` `(hist[i], hist[i+1],
//!   a, a)` in blue `(16 - i) * 15` / `(15 - i) * 15`, and a one-pixel edge
//!   along the pair in `(4k, 4k, 2k)` for `k = 16 - i` / `15 - i`; then the
//!   beam core from `a` to `b`, two `POLY_G4` two pixels wide each side in
//!   `(0x40, 0x40, 0xC0)` fading to black. Everything at OT entry `0x400`.
//! - **`FUN_801F8B84(a)`** - the same fan over the whole count `n`, without
//!   the core, in `(n - i + 1) * 15` / `(n - i) * 15`.
//!
//! # Engine mapping, disclosed
//!
//! - The hosts project the points through the billboard projector's port
//!   under the view the module tick ran under and hand back its depth
//!   ([`theeder_prims_depth`]), so the prong widens near the camera and
//!   links at its ends' average. [`theeder_prims`] is the screen-point-only
//!   form, with no widening.
//! - A `POLY_G4` carries no texture page, so its blend is the GPU state the
//!   ordering-table walk left active; every packet here is a black-to-colour
//!   gradient that only reads under `B + F`, and the port pins ABR 1, as the
//!   weapon trail and the Cross Beam do.
//! - The overlay draws over the finished scene rather than interleaving
//!   through the software OT, except in PSX mode, where each packet is
//!   depth-tested at its entry; [`THEEDER_DEPTH_OT`] is the screen-point-only
//!   form's stand-in for the depth-averaged ones.

use legaia_render_kernels::cast_theeder_packet::TheederPacket;
use legaia_render_kernels::screen_prim::{FlatQuad, ScreenPrim, ScreenQuad};

/// Projected screen point.
pub type Xy = (i16, i16);

/// ABR mode every packet draws under.
pub const THEEDER_ABR_MODE: u8 = 1;
/// The fan / core entry (`ot + 0x1000`).
pub const THEEDER_FAN_OT: u32 = 0x400;
/// The charge beam's fixed entry (`ot + 8`).
pub const THEEDER_CHARGE_NEAR_OT: u32 = 2;
/// Where the depth-averaged packets link in the overlay.
pub const THEEDER_DEPTH_OT: u32 = 0x200;
/// The prong's texture page word (`li v0,0x27` at `0x801F8334`).
pub const THEEDER_PRONG_TPAGE: u16 = 0x27;
/// The prong's CLUT word (`li v0,0x7700` at `0x801F833C`).
pub const THEEDER_PRONG_CLUT: u16 = 0x7700;
/// The beam core's colour (`li s0,0x40` / `li s1,0xc0`).
pub const THEEDER_CORE_RGB: [u8; 3] = [0x40, 0x40, 0xC0];

fn g4(xy: [Xy; 4], rgb: [[u8; 3]; 4], ot: u32) -> ScreenPrim {
    let c = |c: [u8; 3]| [c[0], c[1], c[2], 0xFF];
    ScreenPrim::Flat(FlatQuad {
        xy: xy.map(gpu_vertex),
        color: c(rgb[0]),
        gouraud: Some(rgb.map(c)),
        semi_transparent: true,
        abr_mode: THEEDER_ABR_MODE,
        ot_index: ot,
        depth: None,
    })
}

/// A packet vertex as the GPU reads it: each coordinate is a signed 11-bit
/// field, so `-1026` draws at `1022`.
fn gpu_vertex(p: Xy) -> Xy {
    let f = |v: i16| ((i32::from(v) + 1024).rem_euclid(2048) - 1024) as i16;
    (f(p.0), f(p.1))
}

/// Whether the GPU draws a quad on these (wrapped) corners. The console
/// skips a triangle wider than `1023` or taller than `511`; taken here for
/// the quad whole. The PCSX-Redux software GPU measures a corner pair only
/// from a negative corner (`SoftRenderer::checkCoord4`, the rule
/// `engine-render`'s `pcsx_quad_rejected` carries for the scene), so while
/// the window draws for that emulator's capture
/// (`ui_tint::truncated_rows`) a quad the wrap stretched across the screen
/// is drawn.
fn gpu_draws_quad(q: [Xy; 4]) -> bool {
    let axis = |k: usize| -> [i32; 4] { q.map(|p| i32::from(if k == 0 { p.0 } else { p.1 })) };
    if legaia_render_kernels::ui_tint::truncated_rows() {
        for (k, lim) in [(0, 1024), (1, 512)] {
            let [p0, p1, p2, p3] = axis(k);
            let outer = |a: i32, b: i32| {
                a < 0 && (p1 - a > lim || p2 - a > lim) && {
                    // The x test of the first and last corner asks both.
                    k == 1 || (b < 0 && (p1 - b > lim || p2 - b > lim))
                }
            };
            if (k == 0 && (outer(p0, p3) || outer(p3, p0)))
                || (k == 1 && (outer(p0, p0) || (p3 < 0 && (p1 - p3 > lim || p2 - p3 > lim))))
                || (p1 < 0 && (p0 - p1 > lim || p2 - p1 > lim || p3 - p1 > lim))
                || (p2 < 0 && (p0 - p2 > lim || p1 - p2 > lim || p3 - p2 > lim))
            {
                return false;
            }
        }
        return true;
    }
    [(0, 1023), (1, 511)].into_iter().all(|(k, lim)| {
        let p = axis(k);
        [[p[0], p[1], p[2]], [p[1], p[2], p[3]]]
            .iter()
            .all(|t| t.iter().max().unwrap() - t.iter().min().unwrap() <= lim)
    })
}

fn off(p: Xy, dx: i16, dy: i16) -> Xy {
    (p.0.wrapping_add(dx), p.1.wrapping_add(dy))
}

/// `FUN_801F815C`: one lightning prong from `a` to `b` on texture cell
/// `cell` (`0..=3`), at the hosts' far-camera width (no widening).
pub fn prong_prim(a: Xy, b: Xy, cell: u8) -> ScreenPrim {
    prong_prim_widened(a, 0, b, 0, cell)
}

/// The prong's near-camera widening for an end projected at depth `z`
/// (`0x801F823C..0x801F8280`): `(0x100 - z) >> 5` when the depth's low
/// halfword, unsigned, is at most `0x100`, else `0`.
pub fn prong_widen(z: u32) -> i16 {
    if (z & 0xFFFF) <= 0x100 {
        (0x100 - (z & 0xFFFF) as i16) >> 5
    } else {
        0
    }
}

/// `FUN_801F815C` with each end's widening ([`prong_widen`]): the end's
/// top edge sits `1 + w` pixels above it and its bottom edge `1 + w` below.
pub fn prong_prim_widened(a: Xy, wa: i16, b: Xy, wb: i16, cell: u8) -> ScreenPrim {
    let u = (cell & 3) * 0x20;
    let (ta, tb) = (-1 - wa, -1 - wb);
    ScreenPrim::Textured(ScreenQuad {
        xy: [off(a, 0, ta), off(b, 0, tb), off(a, 0, -ta), off(b, 0, -tb)],
        uv: [(u, 0), (u, 0x3F), (u + 0x1F, 0), (u + 0x1F, 0x3F)],
        clut: THEEDER_PRONG_CLUT,
        tpage: THEEDER_PRONG_TPAGE,
        color: 0x80_80_80,
        gouraud: None,
        semi_transparent: true,
        ot_index: THEEDER_DEPTH_OT,
        depth: None,
    })
}

/// `FUN_801F83A4`: the charge beam's two glow quads.
pub fn charge_prims(a: Xy, b: Xy, level: u16) -> [ScreenPrim; 2] {
    let l = (level & 0xFF) as u8;
    let col = [(level >> 5) as u8, (level >> 5) as u8, l];
    let k = [0, 0, 0];
    [
        g4(
            [off(a, -4, -4), a, off(b, -4, -4), b],
            [k, col, k, col],
            THEEDER_CHARGE_NEAR_OT,
        ),
        g4(
            [a, off(a, 4, 4), b, off(b, 4, 4)],
            [col, k, col, k],
            THEEDER_DEPTH_OT,
        ),
    ]
}

/// One fan pair `p0 = hist[i]`, `p1 = hist[i + 1]` to the root `a`, with the
/// near and far intensity steps `k0` / `k1`.
fn fan_pair(out: &mut Vec<ScreenPrim>, a: Xy, p0: Xy, p1: Xy, k0: u32, k1: u32) {
    let blue = |k: u32| [0, 0, (k * 15) as u8];
    let edge = |k: u32| [(k * 4) as u8, (k * 4) as u8, (k * 2) as u8];
    out.push(g4(
        [p0, p1, a, a],
        [blue(k0), blue(k1), blue(k0), blue(k1)],
        THEEDER_FAN_OT,
    ));
    out.push(g4(
        [off(p0, 0, -1), off(p1, 0, -1), p0, p1],
        [edge(k0), edge(k1), edge(k0), edge(k1)],
        THEEDER_FAN_OT,
    ));
}

/// The primitives one tick's packet draws. `project` maps a retail battle
/// point (Y down) to stage pixels, `None` behind the camera; `trail` is the
/// ring the fan packets index (`hist[0]` newest).
pub fn theeder_prims(
    packet: &TheederPacket,
    trail: &[[i16; 3]],
    project: impl Fn([i16; 3]) -> Option<Xy>,
) -> Vec<ScreenPrim> {
    // A depth past the widening band, whose pair averages to the stand-in
    // entry.
    theeder_prims_depth(packet, trail, |p| {
        project(p).map(|xy| (xy, THEEDER_DEPTH_OT as i16))
    })
}

/// The entry two projector depths average to (`0x801F8340..0x801F8360`:
/// the sign-extended halfwords summed and halved toward zero), kept inside
/// the table.
pub fn depth_pair_ot(za: i16, zb: i16) -> u32 {
    ((i32::from(za) + i32::from(zb)) / 2).max(0) as u32
}

/// [`theeder_prims`] from a projector that hands back each point's depth
/// too (`FUN_800195A8`'s return, an ordering-table entry): the prong ends
/// widen near the camera ([`prong_widen`]) and the prong and the charge
/// beam's far half link at their ends' average, as retail's do.
pub fn theeder_prims_depth(
    packet: &TheederPacket,
    trail: &[[i16; 3]],
    project: impl Fn([i16; 3]) -> Option<(Xy, i16)>,
) -> Vec<ScreenPrim> {
    let mut out = Vec::new();
    let xy = |p: [i16; 3]| project(p).map(|(xy, _)| xy);
    match *packet {
        TheederPacket::Prongs { mouth, tips, cells } => {
            if let Some((a, za)) = project(mouth) {
                for (tip, cell) in tips.iter().zip(cells) {
                    if let Some((b, zb)) = project(*tip) {
                        let mut prim = prong_prim_widened(
                            a,
                            prong_widen(za as u16 as u32),
                            b,
                            prong_widen(zb as u16 as u32),
                            cell,
                        );
                        if let ScreenPrim::Textured(q) = &mut prim {
                            q.ot_index = depth_pair_ot(za, zb);
                        }
                        out.push(prim);
                    }
                }
            }
        }
        TheederPacket::Charge { mouth, tip, level } => {
            if let (Some((a, za)), Some((b, zb))) = (project(mouth), project(tip)) {
                let [near, mut far] = charge_prims(a, b, level);
                if let ScreenPrim::Flat(q) = &mut far {
                    q.ot_index = depth_pair_ot(za, zb);
                }
                out.extend([near, far]);
            }
        }
        TheederPacket::Sweep { mouth, tip, drawn } => {
            let project = xy;
            let Some(a) = project(mouth) else {
                return out;
            };
            for i in 0..drawn.min(trail.len().saturating_sub(1)) {
                if let (Some(p0), Some(p1)) = (project(trail[i]), project(trail[i + 1])) {
                    fan_pair(&mut out, a, p0, p1, 16 - i as u32, 15 - i as u32);
                }
            }
            if let Some(b) = project(tip) {
                let k = [0, 0, 0];
                let c = THEEDER_CORE_RGB;
                out.push(g4(
                    [off(a, -2, 0), a, off(b, -2, 0), b],
                    [k, c, k, c],
                    THEEDER_FAN_OT,
                ));
                out.push(g4(
                    [a, off(a, 2, 0), b, off(b, 2, 0)],
                    [c, k, c, k],
                    THEEDER_FAN_OT,
                ));
            }
        }
        TheederPacket::Retract { mouth, drawn } => {
            let project = xy;
            let Some(a) = project(mouth) else {
                return out;
            };
            let n = drawn as u32;
            for i in 0..drawn.min(trail.len().saturating_sub(1)) {
                if let (Some(p0), Some(p1)) = (project(trail[i]), project(trail[i + 1])) {
                    fan_pair(&mut out, a, p0, p1, n - i as u32 + 1, n - i as u32);
                }
            }
        }
    }
    // What the GPU does not draw: a quad the 11-bit wrap stretched past its
    // span limit (the core's glow on a tip the projector clamped to
    // `-1024`, whose `x - 2` wraps to `1022`).
    out.retain(|p| match p {
        ScreenPrim::Flat(q) => gpu_draws_quad(q.xy),
        ScreenPrim::Textured(_) => true,
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The core's left glow on a tip clamped to `-1024`: the packet's
    /// `-1026` is the GPU's `1022`, a quad `2046` wide. The console skips
    /// it; PCSX-Redux measures from a negative corner only where the first
    /// corner is negative too, and draws it.
    #[test]
    fn a_wrapped_glow_is_the_emulators_wedge_and_the_consoles_skip() {
        let q = [(180, 132), (182, 132), (-1026, 1023), (-1024, 1023)].map(gpu_vertex);
        assert_eq!(q[2], (1022, 1023));
        legaia_render_kernels::ui_tint::set_truncated_rows(false);
        assert!(!gpu_draws_quad(q));
        assert!(gpu_draws_quad([(10, 10), (20, 10), (10, 20), (20, 20)]));
        legaia_render_kernels::ui_tint::set_truncated_rows(true);
        assert!(gpu_draws_quad(q));
        // A negative second corner past the limit drops it there too.
        assert!(!gpu_draws_quad([(1022, 0), (-10, 0), (1022, 9), (0, 9)]));
        legaia_render_kernels::ui_tint::set_truncated_rows(false);
    }

    fn flat(p: &ScreenPrim) -> &FlatQuad {
        match p {
            ScreenPrim::Flat(q) => q,
            ScreenPrim::Textured(_) => panic!("expected a G4"),
        }
    }

    /// Identity-ish projection for the tests: `(x, z)` as the screen point.
    fn proj(p: [i16; 3]) -> Option<Xy> {
        Some((p[0], p[2]))
    }

    #[test]
    fn the_sweep_draws_two_quads_a_pair_and_a_two_quad_core() {
        let trail = [[0, 0, 10], [5, 0, 10], [10, 0, 10], [15, 0, 10]];
        let pk = TheederPacket::Sweep {
            mouth: [0, 0, 0],
            tip: [0, 0, 20],
            drawn: 3,
        };
        let prims = theeder_prims(&pk, &trail, proj);
        assert_eq!(prims.len(), 3 * 2 + 2);
        // The first pair's fan: brightest blue at the newest tip.
        let fan = flat(&prims[0]);
        assert_eq!(fan.xy, [(0, 10), (5, 10), (0, 0), (0, 0)]);
        assert_eq!(fan.gouraud.unwrap()[0], [0, 0, 240, 255]);
        assert_eq!(fan.gouraud.unwrap()[1], [0, 0, 225, 255]);
        // Its edge: (4k, 4k, 2k), one pixel up.
        let edge = flat(&prims[1]);
        assert_eq!(edge.xy[0], (0, 9));
        assert_eq!(edge.gouraud.unwrap()[0], [64, 64, 32, 255]);
        // The core's bright edge sits on the line.
        let core = flat(&prims[6]);
        assert_eq!(core.xy, [(-2, 0), (0, 0), (-2, 20), (0, 20)]);
        assert_eq!(core.gouraud.unwrap()[1], [0x40, 0x40, 0xC0, 255]);
        assert!(prims.iter().all(|p| p.ot_index() == THEEDER_FAN_OT));
    }

    #[test]
    fn the_retract_fades_from_the_count() {
        let trail = [[0, 0, 10], [5, 0, 10], [10, 0, 10]];
        let pk = TheederPacket::Retract {
            mouth: [0, 0, 0],
            drawn: 2,
        };
        let prims = theeder_prims(&pk, &trail, proj);
        assert_eq!(prims.len(), 4);
        assert_eq!(flat(&prims[0]).gouraud.unwrap()[0], [0, 0, 45, 255]);
        assert_eq!(flat(&prims[0]).gouraud.unwrap()[1], [0, 0, 30, 255]);
    }

    #[test]
    fn the_charge_glows_out_four_pixels_each_side() {
        let [near, far] = charge_prims((10, 10), (30, 10), 0xA0);
        assert_eq!(flat(&near).xy, [(6, 6), (10, 10), (26, 6), (30, 10)]);
        assert_eq!(flat(&near).gouraud.unwrap()[1], [5, 5, 0xA0, 255]);
        assert_eq!(near.ot_index(), THEEDER_CHARGE_NEAR_OT);
        assert_eq!(flat(&far).xy[1], (14, 14));
    }

    /// A prong end inside the widening band grows `(0x100 - z) >> 5` pixels
    /// each way, and the packet links at the two depths' average.
    #[test]
    fn a_near_prong_widens_and_links_at_its_ends_average() {
        let pk = TheederPacket::Prongs {
            mouth: [0, 0x40, 0],
            tips: [[40, 0x300, 0], [80, 0x100, 0]],
            cells: [1, 2],
        };
        // `(x, z)` as the screen point, `y` as the depth.
        let prims = theeder_prims_depth(&pk, &[], |p| Some(((p[0], p[2]), p[1])));
        let ScreenPrim::Textured(q) = &prims[0] else {
            panic!("expected an FT4");
        };
        // Root at depth `0x40`: `w = 6`; tip past `0x100`: `w = 0`.
        assert_eq!(q.xy, [(0, -7), (40, -1), (0, 7), (40, 1)]);
        assert_eq!(q.ot_index, (0x40 + 0x300) / 2);
        let ScreenPrim::Textured(q) = &prims[1] else {
            panic!("expected an FT4");
        };
        assert_eq!(q.xy[1], (80, -1), "depth 0x100 itself widens by zero");
        assert_eq!(q.ot_index, (0x40 + 0x100) / 2);
    }

    #[test]
    fn a_prong_samples_its_cell_along_the_bolt() {
        let ScreenPrim::Textured(q) = prong_prim((0, 0), (40, 0), 2) else {
            panic!("expected an FT4");
        };
        assert_eq!(q.uv, [(0x40, 0), (0x40, 0x3F), (0x5F, 0), (0x5F, 0x3F)]);
        assert_eq!(q.xy, [(0, -1), (40, -1), (0, 1), (40, 1)]);
        assert_eq!(q.abr_mode(), 1);
    }
}

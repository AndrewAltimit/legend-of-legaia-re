//! The world map's eight per-prim draw leaves (PROT 0901, `0x801F7644` ..
//! `0x801F8690`, slots `12..=19` of the overlay table `0x801F8968`), each run
//! through the dispatcher `FUN_80043390` with the overworld bit
//! (`_DAT_1F800394 & 1`) raised and the GTE seeded, against the kernels the
//! hosts' PSX-mode mesh stages are the twins of:
//!
//! - the corner's screen point, then the curvature bend in whole rows off
//!   that corner's own `SZ`
//!   (`overworld_curvature::curvature_closed_form`, the law of
//!   `OVERWORLD_CURVE_WGSL` and the page's `overworldCurve`);
//! - the depth cue on every packet colour at the GTE's precision
//!   (`overworld_ground_cue::dpcs_channel`, the law of
//!   `psx_cue_colour_gte`), with the colour word decoded by
//!   `sprite_arm::ColourWord::from_words` (the low-bit raise, the far bytes);
//! - the winding test on the **unbent** corners (`prim_near_reject::nclip`,
//!   the dispatcher's double-sided mask), the near reject on the unbent
//!   `AVSZ` or the farthest corner (`prim_near_reject::otz`), and the
//!   off-screen test on the **bent** corners
//!   (`prim_near_reject::quad_off_screen`, kinds `14..=19` only).
//!
//! Every linked packet is decoded and held to the port: its bucket, command,
//! colours, corners, texels, CLUT and page. The run also counts the
//! primitives whose winding reads differently on the bent corners than on
//! the unbent ones retail tests, which is what a host that culls the bent
//! triangle would get wrong.

use crate::common::{Rng, disc, scus_cpu};
use legaia_engine_field::overworld_ground_cue::dpcs_channel;
use legaia_render_kernels::overworld_curvature::{curvature_closed_form, curvature_table};
use legaia_render_kernels::prim_near_reject::{nclip, otz, quad_off_screen};
use legaia_render_kernels::sprite_arm::ColourWord;
use psx_retail_exec::Stop;
use psx_retail_exec::gte::Gte;

const DISPATCH: u32 = 0x8004_3390;
const SLOT_B_BASE: u32 = 0x801F_69D8;
const LEAF_F3: u32 = 0x801F_7644;
const LEAF_F4: u32 = 0x801F_7838;
const LEAF_G3: u32 = 0x801F_7F78;
const LEAF_G4: u32 = 0x801F_8198;
const LEAF_FT3: u32 = 0x801F_7AA4;
const LEAF_FT4: u32 = 0x801F_7CCC;
const LEAF_GT3: u32 = 0x801F_8454;
const LEAF_GT4: u32 = 0x801F_8690;
/// Slot `k`'s leaf, `k` in `12..=19` (the overlay table's words).
const LEAVES: [u32; 8] = [
    LEAF_F3, LEAF_F4, LEAF_G3, LEAF_G4, LEAF_FT3, LEAF_FT4, LEAF_GT3, LEAF_GT4,
];
const PRIM_PTR: u32 = 0x1F80_03A0;
const OT_SHIFT: u32 = 0x1F80_03A4;
const OT_PTR: u32 = 0x1F80_03F4;
const LINK_MASK: u32 = 0x1F80_03FC;
const NEAR_OTZ: u32 = 0x1F80_037E;
const SYSTEM_FLAGS: u32 = 0x1F80_0394;
/// The curvature table pointer the dispatcher stages at `-0x2BC(t2)`
/// (`0x800435E8..0x80043600`).
const CURVE_PTR: u32 = 0x8007_BB04;
const CURVE: u32 = 0x8016_0000;
const OBJECT: u32 = 0x8011_0000;
const VERTS: u32 = 0x8011_1000;
const PRIMS_IN: u32 = 0x8011_4000;
const PACKETS: u32 = 0x8012_0000;
const OT: u32 = 0x8014_0000;
const OT_WORDS: u32 = 0x4000;
const OT_END: u32 = 0x00FF_FFFF;

/// One kind's TMD primitive and GPU packet shapes.
struct Shape {
    kind: u32,
    quad: bool,
    textured: bool,
    gouraud: bool,
    /// The primitive's input stride in bytes (each leaf's `addiu a1, a1, N`).
    stride: u32,
    /// The packet's words after the tag (the leaf's `lui t8, N << 8`).
    words: u32,
    /// The GPU command byte the packet opens with.
    code: u8,
}

const SHAPES: [Shape; 8] = [
    Shape {
        kind: 12,
        quad: false,
        textured: false,
        gouraud: false,
        stride: 0xC,
        words: 4,
        code: 0x20,
    },
    Shape {
        kind: 13,
        quad: true,
        textured: false,
        gouraud: false,
        stride: 0xC,
        words: 5,
        code: 0x28,
    },
    Shape {
        kind: 14,
        quad: false,
        textured: false,
        gouraud: true,
        stride: 0x14,
        words: 6,
        code: 0x30,
    },
    Shape {
        kind: 15,
        quad: true,
        textured: false,
        gouraud: true,
        stride: 0x18,
        words: 8,
        code: 0x38,
    },
    Shape {
        kind: 16,
        quad: false,
        textured: true,
        gouraud: false,
        stride: 0x14,
        words: 7,
        code: 0x24,
    },
    Shape {
        kind: 17,
        quad: true,
        textured: true,
        gouraud: false,
        stride: 0x18,
        words: 9,
        code: 0x2C,
    },
    Shape {
        kind: 18,
        quad: false,
        textured: true,
        gouraud: true,
        stride: 0x1C,
        words: 9,
        code: 0x34,
    },
    Shape {
        kind: 19,
        quad: true,
        textured: true,
        gouraud: true,
        stride: 0x24,
        words: 12,
        code: 0x3C,
    },
];

/// One generated primitive: its corners (vertex-pool indices), colours and,
/// on a textured shape, texels, CLUT and page.
struct Prim {
    v: [u16; 4],
    rgb: [[u8; 3]; 4],
    uv: [[u8; 2]; 4],
    clut: u16,
    tpage: u16,
}

fn col(c: [u8; 3]) -> u32 {
    u32::from(c[0]) | u32::from(c[1]) << 8 | u32::from(c[2]) << 16
}
fn uvw(t: [u8; 2]) -> u32 {
    u32::from(t[0]) | u32::from(t[1]) << 8
}
fn off(v: u16) -> u32 {
    u32::from(v) * 8
}

/// The primitive's input words, laid out as the shape's leaf reads them.
fn prim_words(s: &Shape, p: &Prim) -> Vec<u32> {
    let w0 = col(p.rgb[0]) | u32::from(s.code) << 24;
    let pair = |a: u16, b: u16| off(a) | off(b) << 16;
    let (v, c) = (p.v, p.rgb);
    let uv0 = uvw(p.uv[0]) | u32::from(p.clut) << 16;
    let uv1 = uvw(p.uv[1]) | u32::from(p.tpage) << 16;
    match s.kind {
        12 => vec![w0, pair(v[0], v[1]), off(v[2])],
        13 => vec![w0, pair(v[0], v[1]), pair(v[2], v[3])],
        14 => vec![w0, col(c[1]), col(c[2]), pair(v[0], v[1]), off(v[2])],
        15 => vec![
            w0,
            col(c[1]),
            col(c[2]),
            col(c[3]),
            pair(v[0], v[1]),
            pair(v[2], v[3]),
        ],
        16 => vec![
            w0,
            uv0,
            uv1,
            uvw(p.uv[2]) | off(v[0]) << 16,
            pair(v[1], v[2]),
        ],
        17 => vec![
            w0,
            uv0,
            uv1,
            uvw(p.uv[2]) | uvw(p.uv[3]) << 16,
            pair(v[0], v[1]),
            pair(v[2], v[3]),
        ],
        18 => vec![
            w0,
            col(c[1]),
            col(c[2]),
            uv0,
            uv1,
            uvw(p.uv[2]) | off(v[0]) << 16,
            pair(v[1], v[2]),
        ],
        19 => vec![
            w0,
            col(c[1]),
            col(c[2]),
            col(c[3]),
            uv0,
            uv1,
            uvw(p.uv[2]) | uvw(p.uv[3]) << 16,
            pair(v[0], v[1]),
            pair(v[2], v[3]),
        ],
        _ => unreachable!(),
    }
}

/// A linked packet as the GPU reads it: command, colours (the pad byte of
/// every colour word but the first is not the GPU's), corners, texels,
/// CLUT, page.
#[derive(Debug, PartialEq, Eq, Clone)]
struct Packet {
    bucket: u32,
    code: u8,
    rgb: Vec<[u8; 3]>,
    xy: Vec<(i16, i16)>,
    uv: Vec<(u8, u8)>,
    clut: u16,
    tpage: u16,
}

fn read_packet(m: &mut psx_retail_exec::Memory, s: &Shape, bucket: u32, p: u32) -> Packet {
    assert_eq!(
        u32::from(m.rd8(p + 3)),
        s.words,
        "kind {} tag length",
        s.kind
    );
    let n = if s.quad { 4 } else { 3 };
    // Words per corner: xy, plus a colour on a gouraud shape, plus a texel
    // word on a textured one; the first corner's colour opens the packet.
    let per = 1 + u32::from(s.gouraud) + u32::from(s.textured);
    let xy_at = |k: u32| p + 8 + 4 * per * k;
    let rgb_at = |m: &mut psx_retail_exec::Memory, a: u32| [m.rd8(a), m.rd8(a + 1), m.rd8(a + 2)];
    let mut rgb = vec![rgb_at(m, p + 4)];
    if s.gouraud {
        for k in 1..n {
            rgb.push(rgb_at(m, xy_at(k) - 4));
        }
    }
    let xy: Vec<(i16, i16)> = (0..n)
        .map(|k| (m.rd16(xy_at(k)) as i16, m.rd16(xy_at(k) + 2) as i16))
        .collect();
    let (mut uv, mut clut, mut tpage) = (Vec::new(), 0, 0);
    if s.textured {
        for k in 0..n {
            let a = xy_at(k) + 4;
            uv.push((m.rd8(a), m.rd8(a + 1)));
            if k == 0 {
                clut = m.rd16(a + 2);
            }
            if k == 1 {
                tpage = m.rd16(a + 2);
            }
        }
    }
    Packet {
        bucket,
        code: m.rd8(p + 7),
        rgb,
        xy,
        uv,
        clut,
        tpage,
    }
}

/// The GTE's screen point and depth for one model point (`RTPS`).
fn project(g: &Gte, p: [i16; 3]) -> ([i32; 2], i32) {
    let mut g = g.clone();
    g.write_data(0, (p[0] as u16 as u32) | (p[1] as u16 as u32) << 16);
    g.write_data(1, p[2] as u16 as u32);
    g.execute(0x0018_0001);
    let sxy = g.read_data(14);
    (
        [i32::from(sxy as i16), i32::from((sxy >> 16) as i16)],
        g.read_data(19) as i32,
    )
}

/// What the port links for one primitive, or `None` when it drops it.
#[allow(clippy::too_many_arguments)]
fn port_packet(
    s: &Shape,
    p: &Prim,
    verts: &[[i16; 3]],
    g: &Gte,
    word: u32,
    level: u16,
    shift: u32,
    near: i32,
    bent_cull_differs: &mut usize,
) -> Option<Packet> {
    let n = if s.quad { 4 } else { 3 };
    let proj: Vec<([i32; 2], i32)> = (0..n)
        .map(|k| project(g, verts[usize::from(p.v[k])]))
        .collect();
    let xy: Vec<[i32; 2]> = proj.iter().map(|c| c.0).collect();
    let sz: Vec<i32> = proj.iter().map(|c| c.1).collect();
    let cw = ColourWord::from_words(word, level);
    let mask: i32 = if cw.double_sided { 0x7FFF_FFFF } else { -1 };
    let area =
        |a: usize, b: usize, c: usize, xy: &[[i32; 2]]| (nclip(xy[a], xy[b], xy[c]) as i32) & mask;
    let faces = |xy: &[[i32; 2]]| {
        if s.kind == 19 {
            // `bltz` / `bgtz` (`0x801F8740`, `0x801F8774`): an edge-on first
            // half keeps the quad.
            area(0, 1, 2, xy) >= 0 || area(1, 2, 3, xy) <= 0
        } else if s.quad {
            // `blez` / `bgez` (kind 17: `0x801F7D7C`, `0x801F7DB0`).
            area(0, 1, 2, xy) > 0 || area(1, 2, 3, xy) < 0
        } else {
            area(0, 1, 2, xy) >= 0
        }
    };
    // The bend: each corner's `SY` takes the entry its own `SZ` indexes.
    let bent: Vec<[i32; 2]> = proj
        .iter()
        .map(|(c, z)| {
            let rows = curvature_closed_form(((z >> 5) + 1) as usize);
            [c[0], i32::from((c[1] as i16).wrapping_add(rows as i16))]
        })
        .collect();
    let kept = faces(&xy);
    if kept != faces(&bent) {
        *bent_cull_differs += 1;
    }
    if !kept {
        return None;
    }
    let bucket = if cw.links_at_far_corner() {
        sz.iter().copied().max().unwrap() >> shift
    } else {
        otz(&sz, shift)
    };
    if bucket < near {
        return None;
    }
    if s.kind >= 14 {
        let four = [bent[0], bent[1], bent[2], bent[n - 1]];
        if quad_off_screen(four) {
            return None;
        }
    }
    let far = cw.far.map(|f| (i32::from(f) << 4) & 0xFFFE);
    // `IR0` is the level with the mode byte's low-bit raise, unclamped:
    // `0x1000` under a non-zero mode byte loads `0x1001`, which takes a
    // channel above the far colour one unit past it (`ColourWord` clamps its
    // own `ir0` to `0x1000`; the decoration cue,
    // `decoration_draw_cue_exact`, does not).
    let ir0 = i32::from(level) | i32::from(word >> 24 != 0);
    let cue = |c: [u8; 3]| std::array::from_fn(|k| dpcs_channel(c[k], far[k], ir0));
    let ncol = if s.gouraud { n } else { 1 };
    Some(Packet {
        bucket: (bucket as u32 & 0xFFFC) >> 2,
        code: s.code | u8::from(cw.semi) << 1,
        rgb: (0..ncol).map(|k| cue(p.rgb[k])).collect(),
        xy: bent.iter().map(|c| (c[0] as i16, c[1] as i16)).collect(),
        uv: if s.textured {
            (0..n).map(|k| (p.uv[k][0], p.uv[k][1])).collect()
        } else {
            Vec::new()
        },
        clut: if s.textured { p.clut } else { 0 },
        tpage: if s.textured {
            p.tpage | u16::from(cw.abr) << 5
        } else {
            0
        },
    })
}

/// A rotation of yaw `a` and pitch `b` (binary angles over `0x1000`) in the
/// GTE's 4.12 layout, and the same matrix for the port's own `Gte`.
fn seat_gte(g: &mut Gte, a: u32, b: u32, tr: [i32; 3], h: u32) {
    let t = |x: u32| f64::from(x) * std::f64::consts::TAU / 4096.0;
    let (sa, ca) = t(a).sin_cos();
    let (sb, cb) = t(b).sin_cos();
    let m = [
        [ca, 0.0, sa],
        [sa * sb, cb, -ca * sb],
        [-sa * cb, sb, ca * cb],
    ];
    let q = |v: f64| ((v * 4096.0).round() as i32).clamp(-0x8000, 0x7FFF) as i16 as u16 as u32;
    let pair = |x: f64, y: f64| q(x) | q(y) << 16;
    g.write_ctrl(0, pair(m[0][0], m[0][1]));
    g.write_ctrl(1, pair(m[0][2], m[1][0]));
    g.write_ctrl(2, pair(m[1][1], m[1][2]));
    g.write_ctrl(3, pair(m[2][0], m[2][1]));
    g.write_ctrl(4, q(m[2][2]));
    g.write_ctrl(5, tr[0] as u32);
    g.write_ctrl(6, tr[1] as u32);
    g.write_ctrl(7, tr[2] as u32);
    g.write_ctrl(24, 160 << 16);
    g.write_ctrl(25, 120 << 16);
    g.write_ctrl(26, h);
    g.write_ctrl(27, 0);
    g.write_ctrl(28, 0);
}

#[test]
fn the_world_map_prim_leaves_match_the_cue_and_bend_kernels() {
    differential!(
        scus(DISPATCH),
        prot(901, LEAF_F3),
        prot(901, LEAF_F4),
        prot(901, LEAF_G3),
        prot(901, LEAF_G4),
        prot(901, LEAF_FT3),
        prot(901, LEAF_FT4),
        prot(901, LEAF_GT3),
        prot(901, LEAF_GT4),
    );
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        return;
    };
    cpu.mem
        .load(SLOT_B_BASE, &disc.read_entry(901).expect("PROT 0901"));
    for &leaf in &LEAVES {
        cpu.watched.insert(leaf);
    }
    for (i, &e) in curvature_table().iter().enumerate() {
        cpu.mem.wr16(CURVE + 2 * i as u32, e as u16);
    }
    cpu.mem.wr32(CURVE_PTR, CURVE);

    let mut rng = Rng(0x0901_5EAF);
    let mut linked = [0usize; 8];
    let mut dropped = [0usize; 8];
    let mut bent_cull_differs = 0usize;
    let mut prims_total = 0usize;
    for case in 0..2400 {
        let si = case % 8;
        let s = &SHAPES[si];
        // A camera at overworld depths: the walk view's objects sit past
        // `SZ 0x5000`, the decoration cue's knee, and the bend grows with
        // depth to its saturation.
        let tr = [
            rng.below(0x800) as i32 - 0x400,
            rng.below(0x800) as i32 - 0x400,
            0x800 + rng.below(0xB000) as i32,
        ];
        let h = 0x100 + rng.below(0x300);
        let mut g = Gte::default();
        seat_gte(&mut g, rng.below(0x1000), rng.below(0x400), tr, h);
        cpu.gte = g.clone();
        let shift = rng.below(3);
        let near = [0, 0x10, rng.below(0x400) as i32][rng.below(3) as usize];
        cpu.mem.wr32(PRIM_PTR, PACKETS);
        cpu.mem.wr32(OT_PTR, OT);
        cpu.mem.wr8(OT_SHIFT, shift as u8);
        cpu.mem.wr16(NEAR_OTZ, near as u16);
        cpu.mem.wr32(SYSTEM_FLAGS, 1);
        cpu.mem.wr32(LINK_MASK, 0x00FF_FFFF);
        for w in 0..OT_WORDS {
            cpu.mem.wr32(OT + 4 * w, OT_END);
        }

        // A vertex pool spread over a few hundred units, so primitives span
        // depth and face every way.
        let spread = 0x40 + rng.below(0x400) as i32;
        let verts: Vec<[i16; 3]> = (0..64)
            .map(|_| std::array::from_fn(|_| (rng.below(2 * spread as u32) as i32 - spread) as i16))
            .collect();
        for (k, p) in verts.iter().enumerate() {
            let at = VERTS + 8 * k as u32;
            cpu.mem.wr16(at, p[0] as u16);
            cpu.mem.wr16(at + 2, p[1] as u16);
            cpu.mem.wr16(at + 4, p[2] as u16);
            cpu.mem.wr16(at + 6, 0);
        }
        let count = 1 + rng.below(24) as usize;
        let prims: Vec<Prim> = (0..count)
            .map(|_| {
                let mut v = [0u16; 4];
                for x in v.iter_mut() {
                    *x = rng.below(64) as u16;
                }
                Prim {
                    v,
                    rgb: std::array::from_fn(|_| {
                        let w = rng.next();
                        [w as u8, (w >> 8) as u8, (w >> 16) as u8]
                    }),
                    uv: std::array::from_fn(|_| [rng.next() as u8, rng.next() as u8]),
                    clut: rng.next() as u16,
                    tpage: rng.next() as u16 & 0xFF9F,
                }
            })
            .collect();
        // The colour word: the decorations' `0x00D0D0D0` and its two raised
        // forms, or a random one; the level any cue up to a full one.
        let word = match rng.below(4) {
            0 => 0x00D0_D0D0,
            1 => 0x40D0_D0D0,
            2 => 0x50D0_D0D0,
            _ => {
                let mode = rng.below(0x100) & !0x20; // bank 3 is not this table's
                mode << 24 | (rng.next() & 0x00FF_FFFF)
            }
        };
        let level = match rng.below(3) {
            0 => 0,
            1 => rng.below(0x1001) as u16,
            _ => 0x1000,
        };

        cpu.mem.wr32(PRIMS_IN, s.kind << 17 | count as u32);
        cpu.mem.wr32(PRIMS_IN + 4, 0);
        let mut at = PRIMS_IN + 8;
        for p in &prims {
            let words = prim_words(s, p);
            assert_eq!(4 * words.len() as u32, s.stride, "kind {} layout", s.kind);
            for w in words {
                cpu.mem.wr32(at, w);
                at += 4;
            }
        }
        // The walk reads its next group header past a prefetch; zero words
        // end it wherever it lands.
        for k in 0..32 {
            cpu.mem.wr32(at + 4 * k, 0);
        }
        cpu.mem.wr32(OBJECT, VERTS);
        cpu.mem.wr32(OBJECT + 8, 0);
        cpu.mem.wr32(OBJECT + 0xC, 0);
        cpu.mem.wr32(OBJECT + 0x10, PRIMS_IN);
        cpu.mem.wr32(OBJECT + 0x14, 1);
        cpu.mem.wr32(OBJECT + 0x18, 0);
        assert_eq!(
            cpu.call(DISPATCH, &[OBJECT, word, u32::from(level)]),
            Stop::Returned,
            "case {case} kind {}",
            s.kind
        );

        let mut got: Vec<(u32, Packet)> = Vec::new();
        for w in 0..OT_WORDS {
            let mut p = cpu.mem.rd32(OT + 4 * w) & 0x00FF_FFFF;
            while p != OT_END {
                let a = 0x8000_0000 | p;
                got.push((a, read_packet(&mut cpu.mem, s, w, a)));
                p = cpu.mem.rd32(a) & 0x00FF_FFFF;
            }
        }
        got.sort_by_key(|g| g.0);
        let got: Vec<Packet> = got.into_iter().map(|g| g.1).collect();
        let want: Vec<Packet> = prims
            .iter()
            .filter_map(|p| {
                port_packet(
                    s,
                    p,
                    &verts,
                    &g,
                    word,
                    level,
                    shift,
                    near,
                    &mut bent_cull_differs,
                )
            })
            .collect();
        prims_total += count;
        assert_eq!(
            got.len(),
            want.len(),
            "case {case} kind {} word {word:#x} level {level:#x}: linked count",
            s.kind
        );
        for (k, (a, b)) in got.iter().zip(&want).enumerate() {
            assert_eq!(
                a, b,
                "case {case} kind {} prim {k} word {word:#x} level {level:#x}",
                s.kind
            );
        }
        linked[si] += got.len();
        dropped[si] += count - got.len();
    }
    eprintln!(
        "linked {linked:?} dropped {dropped:?}; winding differs on the bent corners for \
         {bent_cull_differs} of {prims_total} primitives"
    );
    for k in 0..8 {
        assert!(
            linked[k] > 200 && dropped[k] > 50,
            "kind {}: {} / {}",
            SHAPES[k].kind,
            linked[k],
            dropped[k]
        );
    }
}

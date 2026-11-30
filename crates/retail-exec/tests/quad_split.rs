//! Handler bank 3's tessellating quad leaf `FUN_80045BB4`, run through the
//! per-prim dispatcher `FUN_80043390` with the GTE seeded, against
//! `legaia_render_kernels::sprite_arm::{subdivide_quad, ColourWord}`.
//!
//! The rig: a hand-built object (vertex table, one kind-19 prim group of
//! gouraud-textured quads, a zero-count terminator), the dispatcher's
//! scratchpad state (packet cursor, ordering table, link mask, near cutoff,
//! OT shift) and a GTE holding an identity rotation, a translation in
//! front of the eye, a screen centre and a focal length. The colour word
//! carries the bank-3 bit and the depth-cue level is the call's `a2`.
//!
//! Every `POLY_GT3` linked into the ordering table is decoded and held to
//! the port: the sixteen sub-triangles `subdivide_quad` makes of each quad,
//! in emit order, their corners projected by the interpreter's own GTE
//! (`RTPS`, the hardware divide) - the port's positions are model space and
//! a host projects them - their texels, CLUT and page, and their colours,
//! which must be `ColourWord::cue` of the port's interpolated colour. Retail
//! lists each sub-triangle's corners in the reverse of the port's order;
//! the port keeps the parent quad's winding for the host's face cull, and a
//! `GT3` rasterises the same either way.

use crate::common::{Rng, scus_cpu};
use legaia_render_kernels::sprite_arm::{ColourWord, SplitVertex, subdivide_quad};
use psx_retail_exec::gte::Gte;
use psx_retail_exec::{Cpu, Stop};

const DISPATCH: u32 = 0x8004_3390;
const LEAF: u32 = 0x8004_5BB4;
const PRIM_PTR: u32 = 0x1F80_03A0;
const OT_SHIFT: u32 = 0x1F80_03A4;
const OT_PTR: u32 = 0x1F80_03F4;
const LINK_MASK: u32 = 0x1F80_03FC;
const NEAR_OTZ: u32 = 0x1F80_037E;
const SYSTEM_FLAGS: u32 = 0x1F80_0394;
const OBJECT: u32 = 0x8011_0000;
const VERTS: u32 = 0x8011_1000;
const PRIMS_IN: u32 = 0x8011_2000;
const PACKETS: u32 = 0x8012_0000;
const OT: u32 = 0x8014_0000;
const OT_WORDS: u32 = 0x1000;
const OT_END: u32 = 0x00FF_FFFF;
const OFX: i32 = 160;
const OFY: i32 = 120;
const H: u32 = 0x100;
const TZ: i32 = 0x400;

fn seat(cpu: &mut Cpu) {
    let g = &mut cpu.gte;
    // Identity rotation, translation (0, 0, TZ), screen centre, focal length.
    g.write_ctrl(0, 0x1000);
    g.write_ctrl(1, 0);
    g.write_ctrl(2, 0x1000);
    g.write_ctrl(3, 0);
    g.write_ctrl(4, 0x1000);
    g.write_ctrl(5, 0);
    g.write_ctrl(6, 0);
    g.write_ctrl(7, TZ as u32);
    g.write_ctrl(24, (OFX << 16) as u32);
    g.write_ctrl(25, (OFY << 16) as u32);
    g.write_ctrl(26, H);
    g.write_ctrl(27, 0);
    g.write_ctrl(28, 0);
    cpu.mem.wr32(PRIM_PTR, PACKETS);
    cpu.mem.wr32(OT_PTR, OT);
    cpu.mem.wr8(OT_SHIFT, 0);
    cpu.mem.wr16(NEAR_OTZ, 0);
    cpu.mem.wr32(SYSTEM_FLAGS, 0);
    cpu.mem.wr32(LINK_MASK, 0x00FF_FFFF);
    for w in 0..OT_WORDS {
        cpu.mem.wr32(OT + 4 * w, OT_END);
    }
}

/// The harness GTE's projection of a model point under [`seat`]'s state.
fn project(p: [i16; 3]) -> (i16, i16) {
    let mut g = Gte::default();
    g.write_ctrl(0, 0x1000);
    g.write_ctrl(2, 0x1000);
    g.write_ctrl(4, 0x1000);
    g.write_ctrl(7, TZ as u32);
    g.write_ctrl(24, (OFX << 16) as u32);
    g.write_ctrl(25, (OFY << 16) as u32);
    g.write_ctrl(26, H);
    g.write_data(0, (p[0] as u16 as u32) | (p[1] as u16 as u32) << 16);
    g.write_data(1, p[2] as u16 as u32);
    g.execute(0x0018_0001); // RTPS
    let sxy = g.read_data(14);
    (sxy as i16, (sxy >> 16) as i16)
}

#[derive(Debug, PartialEq, Eq)]
struct Gt3 {
    code: u8,
    rgb: [[u8; 3]; 3],
    xy: [(i16, i16); 3],
    uv: [(u8, u8); 3],
    clut: u16,
    tpage: u16,
}

fn read_gt3(cpu: &mut Cpu, p: u32) -> Gt3 {
    let m = &mut cpu.mem;
    assert_eq!(m.rd8(p + 3), 9, "a POLY_GT3 is nine words");
    let at = |k: u32| p + 4 + 12 * k;
    Gt3 {
        code: m.rd8(p + 7),
        rgb: [0, 1, 2].map(|k| [m.rd8(at(k)), m.rd8(at(k) + 1), m.rd8(at(k) + 2)]),
        xy: [0, 1, 2].map(|k| (m.rd16(at(k) + 4) as i16, m.rd16(at(k) + 6) as i16)),
        uv: [0, 1, 2].map(|k| (m.rd8(at(k) + 8), m.rd8(at(k) + 9))),
        clut: m.rd16(p + 0xE),
        tpage: m.rd16(p + 0x1A),
    }
}

#[test]
fn the_bank3_quad_split_matches_subdivide_quad() {
    differential!(scus(DISPATCH), scus(LEAF));
    let Some(mut cpu) = scus_cpu() else {
        return;
    };
    // The leaf is reached through the dispatcher's jump table.
    cpu.watched.insert(LEAF);
    let mut rng = Rng(0x5350_4C54);
    let mut drawn = 0;
    for case in 0..1500 {
        seat(&mut cpu);
        // One quad in front of the eye, wound so it faces it, small enough
        // to stay on screen.
        let (cx, cy) = (
            rng.below(0x100) as i16 - 0x80,
            rng.below(0xC0) as i16 - 0x60,
        );
        let (hw, hh) = (8 + rng.below(0x30) as i16, 8 + rng.below(0x30) as i16);
        let mut rz = Rng(rng.next() as u64);
        let mut zr = || rz.below(0x40) as i16 - 0x20;
        let corners_pos = [
            [cx - hw, cy - hh, zr()],
            [cx + hw, cy - hh, zr()],
            [cx - hw, cy + hh, zr()],
            [cx + hw, cy + hh, zr()],
        ];
        let rgb: [[u8; 3]; 4] = std::array::from_fn(|_| {
            let w = rng.next();
            [w as u8, (w >> 8) as u8, (w >> 16) as u8]
        });
        let uv: [[u8; 2]; 4] = std::array::from_fn(|_| [rng.next() as u8, rng.next() as u8]);
        let clut = rng.next() as u16;
        let tpage = rng.next() as u16 & 0xFF9F;
        // The colour word: bank 3 (`0x20`), both sides (`0x08`), a random
        // ABR and ABE, and a far colour; `a2` the depth-cue level.
        let abr = rng.below(4);
        let semi = rng.below(2);
        let far = rng.next() & 0x00FF_FFFF;
        let word = semi << 31 | (0x28 | abr) << 24 | far;
        let level = 1 + rng.below(0x1000);

        for (k, p) in corners_pos.iter().enumerate() {
            let at = VERTS + 8 * k as u32;
            cpu.mem.wr16(at, p[0] as u16);
            cpu.mem.wr16(at + 2, p[1] as u16);
            cpu.mem.wr16(at + 4, p[2] as u16);
            cpu.mem.wr16(at + 6, 0);
        }
        // Kind 19, one prim, then a zero-count terminator.
        cpu.mem.wr32(PRIMS_IN, 19 << 17 | 1);
        cpu.mem.wr32(PRIMS_IN + 4, 0);
        let prim = PRIMS_IN + 8;
        let col = |c: [u8; 3]| u32::from(c[0]) | u32::from(c[1]) << 8 | u32::from(c[2]) << 16;
        let uvw = |t: [u8; 2]| u32::from(t[0]) | u32::from(t[1]) << 8;
        cpu.mem.wr32(prim, col(rgb[0]));
        cpu.mem.wr32(prim + 4, col(rgb[1]));
        cpu.mem.wr32(prim + 8, col(rgb[2]));
        cpu.mem.wr32(prim + 0xC, col(rgb[3]));
        cpu.mem
            .wr32(prim + 0x10, uvw(uv[0]) | u32::from(clut) << 16);
        cpu.mem
            .wr32(prim + 0x14, uvw(uv[1]) | u32::from(tpage) << 16);
        cpu.mem.wr32(prim + 0x18, uvw(uv[2]) | uvw(uv[3]) << 16);
        cpu.mem.wr32(prim + 0x1C, 8 << 16);
        cpu.mem.wr32(prim + 0x20, (2 * 8) | ((3 * 8) << 16));
        cpu.mem.wr32(prim + 0x24, 0);
        cpu.mem.wr32(prim + 0x28, 0);
        cpu.mem.wr32(OBJECT, VERTS);
        cpu.mem.wr32(OBJECT + 8, 0);
        cpu.mem.wr32(OBJECT + 0xC, 0);
        cpu.mem.wr32(OBJECT + 0x10, PRIMS_IN);
        cpu.mem.wr32(OBJECT + 0x14, 1);
        cpu.mem.wr32(OBJECT + 0x18, 0);
        assert_eq!(
            cpu.call(DISPATCH, &[OBJECT, word, level]),
            Stop::Returned,
            "case {case}"
        );

        // Every packet linked, in emission order (each bucket's chain runs
        // newest first; emission order is packet address order).
        let mut linked = Vec::new();
        for w in 0..OT_WORDS {
            let mut p = cpu.mem.rd32(OT + 4 * w) & 0x00FF_FFFF;
            while p != OT_END {
                linked.push(0x8000_0000 | p);
                p = cpu.mem.rd32(0x8000_0000 | p) & 0x00FF_FFFF;
            }
        }
        linked.sort_unstable();
        let got: Vec<Gt3> = linked.iter().map(|&p| read_gt3(&mut cpu, p)).collect();

        let colour = ColourWord::from_words(word, level as u16);
        let tris = subdivide_quad(std::array::from_fn(|c| SplitVertex {
            pos: corners_pos[c],
            rgb: rgb[c],
            uv: uv[c],
        }));
        let want: Vec<Gt3> = tris
            .iter()
            .map(|t| {
                // Retail's corner order is the port's reversed.
                let t = [t[2], t[1], t[0]];
                Gt3 {
                    code: 0x34 | (semi as u8) << 1,
                    rgb: t.map(|v| colour.cue(v.rgb)),
                    xy: t.map(|v| project(v.pos)),
                    uv: t.map(|v| (v.uv[0], v.uv[1])),
                    clut,
                    tpage: tpage | (abr as u16) << 5,
                }
            })
            .collect();
        assert_eq!(got.len(), 16, "case {case}: sixteen GT3s");
        for (k, (g, w)) in got.iter().zip(&want).enumerate() {
            assert_eq!(
                g, w,
                "case {case} triangle {k} word {word:#x} level {level:#x}"
            );
        }
        drawn += got.len();
    }
    assert!(drawn > 10_000, "{drawn}");
}

const OFF_SCREEN: u32 = 0x8004_4798;

/// Seats one quad of model corners under [`seat`]'s GTE, runs the
/// dispatcher over it and returns how many packets it linked.
fn run_quad(cpu: &mut Cpu, corners_pos: &[[i16; 3]; 4], single: bool, case: usize) -> usize {
    seat(cpu);
    let word = if single { 0x2000_0000u32 } else { 0x2800_0000 };
    for (k, p) in corners_pos.iter().enumerate() {
        let at = VERTS + 8 * k as u32;
        cpu.mem.wr16(at, p[0] as u16);
        cpu.mem.wr16(at + 2, p[1] as u16);
        cpu.mem.wr16(at + 4, p[2] as u16);
        cpu.mem.wr16(at + 6, 0);
    }
    cpu.mem.wr32(PRIMS_IN, 19 << 17 | 1);
    cpu.mem.wr32(PRIMS_IN + 4, 0);
    let prim = PRIMS_IN + 8;
    for w in 0..7 {
        cpu.mem.wr32(prim + 4 * w, 0x0040_4040);
    }
    cpu.mem.wr32(prim + 0x1C, 8 << 16);
    cpu.mem.wr32(prim + 0x20, (2 * 8) | ((3 * 8) << 16));
    cpu.mem.wr32(prim + 0x24, 0);
    cpu.mem.wr32(prim + 0x28, 0);
    cpu.mem.wr32(OBJECT, VERTS);
    cpu.mem.wr32(OBJECT + 8, 0);
    cpu.mem.wr32(OBJECT + 0xC, 0);
    cpu.mem.wr32(OBJECT + 0x10, PRIMS_IN);
    cpu.mem.wr32(OBJECT + 0x14, 1);
    cpu.mem.wr32(OBJECT + 0x18, 0);
    assert_eq!(
        cpu.call(DISPATCH, &[OBJECT, word, 0x1000]),
        Stop::Returned,
        "case {case}"
    );
    let mut linked = 0;
    for w in 0..OT_WORDS {
        let mut p = cpu.mem.rd32(OT + 4 * w) & 0x00FF_FFFF;
        while p != OT_END {
            linked += 1;
            p = cpu.mem.rd32(0x8000_0000 | p) & 0x00FF_FFFF;
        }
    }
    linked
}

/// The port's verdict on a quad of model corners, from the harness GTE's
/// projection.
fn port_rejects(corners_pos: &[[i16; 3]; 4], single: bool) -> ([[i32; 2]; 4], bool) {
    let sxy = corners_pos.map(|p| {
        let (x, y) = project(p);
        [i32::from(x), i32::from(y)]
    });
    (
        sxy,
        legaia_render_kernels::prim_near_reject::bank3_quad_rejected(sxy, single),
    )
}

/// The leaf's whole-quad rejects ahead of the split, against
/// `prim_near_reject::bank3_quad_rejected`: quads scattered round and past
/// the frame's edges, some turned away, under a single-sided word (the
/// winding test runs) or a double-sided one (`0x08`, it does not). A quad
/// the leaf keeps links its sixteen `GT3`s, one it rejects links nothing.
/// The corners' `SXY` are the interpreter's own `RTPS` (`project`); the
/// port's projection from a host's clip space is a separate statement.
#[test]
fn the_bank3_leaf_rejects_whole_quads_as_the_port_does() {
    differential!(scus(DISPATCH), scus(LEAF), scus(OFF_SCREEN));
    let Some(mut cpu) = scus_cpu() else {
        return;
    };
    cpu.watched.insert(LEAF);
    cpu.watched.insert(OFF_SCREEN);
    let mut rng = Rng(0x5245_4A43);
    let (mut kept, mut dropped) = (0, 0);
    for case in 0..1500 {
        let (cx, cy) = (
            rng.below(0xC00) as i16 - 0x600,
            rng.below(0x900) as i16 - 0x480,
        );
        let (hw, hh) = (8 + rng.below(0x100) as i16, 8 + rng.below(0x100) as i16);
        // Turn about half the quads away from the eye.
        let flip = rng.below(2) == 1;
        let sx = if flip { -hw } else { hw };
        let corners_pos = [
            [cx - sx, cy - hh, 0],
            [cx + sx, cy - hh, 0],
            [cx - sx, cy + hh, 0],
            [cx + sx, cy + hh, 0],
        ];
        let single = rng.below(2) == 1;
        let linked = run_quad(&mut cpu, &corners_pos, single, case);
        let (sxy, rejected) = port_rejects(&corners_pos, single);
        assert_eq!(
            linked,
            if rejected { 0 } else { 16 },
            "case {case}: corners {sxy:?} single-sided {single}"
        );
        if rejected {
            dropped += 1;
        } else {
            kept += 1;
        }
    }
    assert!(kept > 200 && dropped > 200, "kept {kept} dropped {dropped}");
}

/// The off-screen test's later corners: `FUN_80044798` decides each edge
/// on corner 0 first and reads corners 1..3 only when corner 0 is off
/// that edge (`0x800447C8..0x800447D8` top, `0x800447F4..0x80044804`
/// bottom, `0x80044844..0x80044854` left, `0x80044878..0x80044888`
/// right). An axis-aligned quad's corner 0 shares its row with corner 1
/// and its column with corner 2, so the scattered rectangles above never
/// decide on corner 1 or 2; play's partly off-screen primitives do on
/// every frame. Here every quad has corner 0 just past one edge and the
/// later corners each on-screen or past the edge on their own coin, so each
/// is now the first on-screen one and now the only one - the case where its
/// test alone keeps the quad - and the verdict is held to the port's.
#[test]
fn the_off_screen_reject_reads_every_later_corner_as_the_port_does() {
    differential!(scus(DISPATCH), scus(LEAF), scus(OFF_SCREEN));
    let Some(mut cpu) = scus_cpu() else {
        return;
    };
    cpu.watched.insert(LEAF);
    cpu.watched.insert(OFF_SCREEN);
    let mut rng = Rng(0x4F46_4653);
    // Model units per screen pixel under `seat`: `H / TZ`.
    let px = TZ / H as i32;
    // Per corner k = 1..3 and edge, a quad whose first on-screen corner is k.
    let mut first_on = [[0usize; 4]; 4];
    let mut only_on = [[0usize; 4]; 4];
    let (mut kept, mut dropped) = (0, 0);
    for case in 0..2400 {
        let edge = case % 4;
        // Corner 0 lands 1..40 pixels past the edge, in screen space.
        let past = 1 + rng.below(40) as i32;
        let along = rng.below(300) as i32 + 10;
        let (sx0, sy0) = match edge {
            0 => (along, -past),
            1 => (along.min(310), 240 + past - 1),
            2 => (1 - past, along.min(230)),
            _ => (320 + past - 1, along.min(230)),
        };
        // Each later corner stays past the edge or comes on-screen, each on
        // its own coin, so a corner is now and then the only one on-screen:
        // the case where its test alone decides the edge.
        let mut screen = [[0i32; 2]; 4];
        screen[0] = [sx0, sy0];
        for c in screen.iter_mut().skip(1) {
            let inside = rng.below(2) == 0;
            let depth = if inside {
                1 + rng.below(60) as i32
            } else {
                -(rng.below(40) as i32)
            };
            let side = rng.below(120) as i32 - 60;
            *c = match edge {
                0 => [sx0 + side, sy0 + past + depth - 1],
                1 => [sx0 + side, sy0 - past - depth + 1],
                2 => [sx0 + past + depth - 1, sy0 + side],
                _ => [sx0 - past - depth + 1, sy0 + side],
            };
        }
        let corners_pos =
            screen.map(|[x, y]| [((x - OFX) * px) as i16, ((y - OFY) * px) as i16, 0]);
        let single = false;
        let linked = run_quad(&mut cpu, &corners_pos, single, case);
        let (sxy, rejected) = port_rejects(&corners_pos, single);
        assert_eq!(
            linked,
            if rejected { 0 } else { 16 },
            "case {case}: edge {edge} corners {sxy:?}"
        );
        // Which corner the routine reads first on-screen for this edge.
        let on = |p: [i32; 2]| match edge {
            0 => p[1] >= 0,
            1 => p[1] < 240,
            2 => p[0] > 0,
            _ => p[0] < 320,
        };
        if let Some(k) = (0..4).find(|&k| on(sxy[k])) {
            first_on[edge][k] += 1;
        }
        // Exactly one corner on-screen for this edge: its test decides.
        let ons: Vec<usize> = (0..4).filter(|&k| on(sxy[k])).collect();
        if let [k] = ons[..] {
            only_on[edge][k] += 1;
        }
        if rejected {
            dropped += 1;
        } else {
            kept += 1;
        }
    }
    for edge in 0..4 {
        for k in 1..4 {
            assert!(
                first_on[edge][k] > 20 && only_on[edge][k] > 20,
                "edge {edge}: corner {k} first on-screen {} times, alone {} \
                 ({first_on:?} {only_on:?})",
                first_on[edge][k],
                only_on[edge][k]
            );
        }
    }
    assert!(kept > 200 && dropped > 100, "kept {kept} dropped {dropped}");
}

/// The kind-8 light-source leaf (flat triangle, `NCCS`).
const LIT_TRI_LEAF: u32 = 0x8004_409C;
const NORMALS: u32 = 0x8011_3000;
/// `_DAT_8007B788`: the field light's back colour, `R` in the low byte.
const BACK_COLOUR: u32 = 0x8007_B788;

/// Seats a 3x3 q3.12 matrix into the GTE's control registers from `base`
/// (`8` the light matrix, `16` the light-colour matrix), packed the way
/// `SetLightMatrix` / `SetColorMatrix` pack it.
fn seat_matrix(cpu: &mut Cpu, base: usize, m: &[[i32; 3]; 3]) {
    let h = |v: i32| v as i16 as u16 as u32;
    let f = [
        m[0][0], m[0][1], m[0][2], m[1][0], m[1][1], m[1][2], m[2][0], m[2][1], m[2][2],
    ];
    for k in 0..4 {
        cpu.gte
            .write_ctrl(base + k, h(f[2 * k]) | h(f[2 * k + 1]) << 16);
    }
    cpu.gte.write_ctrl(base + 4, h(f[8]));
}

/// The dispatcher's light staging, through the light-source leaf: for an
/// object with normals (`object[+0x0C] != 0`, `0x800433EC` falling
/// through) the dispatcher scales the colour argument by the object's
/// `+0x18` word `>> 7` per channel into the `RGBC` the leaf loads, and
/// stages the back colour from `_DAT_8007B788` (each byte `<< 4`); a kind
/// under 12 keeps that back colour (`0x800435AC` taken, where kinds 12 and
/// up overwrite it with `0x800`). Play's field light-source rows run this
/// in every lit scene; the other tests here draw kind 19 with no normals.
/// The leaf's `POLY_F3` colour is held to `field_light::staged_rgbc` and
/// `field_light::nccs` over the seated matrices, and its corners to the
/// harness projection. An object with no normals takes the colour
/// argument as it stands and leaves the back colour the GTE held.
#[test]
fn the_light_source_leaf_shades_through_the_staged_colour_as_the_port_does() {
    use legaia_render_kernels::field_light::{nccs, staged_rgbc};
    differential!(scus(DISPATCH), scus(LIT_TRI_LEAF));
    let Some(mut cpu) = scus_cpu() else {
        return;
    };
    cpu.watched.insert(LIT_TRI_LEAF);
    let mut rng = Rng(0x4C49_5452);
    let (mut lit, mut bare, mut bright) = (0, 0, 0);
    for case in 0..1200 {
        seat(&mut cpu);
        let mut m = || -> [[i32; 3]; 3] {
            std::array::from_fn(|_| std::array::from_fn(|_| rng.below(0x2000) as i32 - 0x1000))
        };
        let light = m();
        let colour = m();
        seat_matrix(&mut cpu, 8, &light);
        seat_matrix(&mut cpu, 16, &colour);
        let back_word = rng.next() & 0x00FF_FFFF;
        cpu.mem.wr32(BACK_COLOUR, back_word);
        let back = [
            back_word as u8,
            (back_word >> 8) as u8,
            (back_word >> 16) as u8,
        ];
        let has_normals = rng.below(4) != 0;
        // With no normals the back colour is whatever the GTE held.
        let held = [rng.next() as u8, rng.next() as u8, rng.next() as u8];
        for (k, &b) in held.iter().enumerate() {
            cpu.gte.write_ctrl(13 + k, u32::from(b) << 4);
        }
        let object_rgb = [rng.next() as u8, rng.next() as u8, rng.next() as u8];
        let draw = [rng.next() as u8, rng.next() as u8, rng.next() as u8];
        let normal = [0, 1, 2].map(|_| rng.below(0x2000) as i16 - 0x1000);

        // One small triangle facing the eye.
        let (cx, cy) = (
            rng.below(0x100) as i16 - 0x80,
            rng.below(0xC0) as i16 - 0x60,
        );
        let r = 8 + rng.below(0x30) as i16;
        let corners = [[cx, cy - r, 0], [cx + r, cy + r, 0], [cx - r, cy + r, 0]];
        for (k, p) in corners.iter().enumerate() {
            let at = VERTS + 8 * k as u32;
            cpu.mem.wr16(at, p[0] as u16);
            cpu.mem.wr16(at + 2, p[1] as u16);
            cpu.mem.wr16(at + 4, p[2] as u16);
            cpu.mem.wr16(at + 6, 0);
        }
        cpu.mem.wr16(NORMALS, normal[0] as u16);
        cpu.mem.wr16(NORMALS + 2, normal[1] as u16);
        cpu.mem.wr16(NORMALS + 4, normal[2] as u16);
        cpu.mem.wr16(NORMALS + 6, 0);
        cpu.mem.wr32(PRIMS_IN, 8 << 17 | 1);
        cpu.mem.wr32(PRIMS_IN + 4, 0);
        let prim = PRIMS_IN + 8;
        cpu.mem.wr32(prim, rng.next());
        cpu.mem.wr32(prim + 4, rng.next());
        cpu.mem.wr32(prim + 8, rng.next());
        cpu.mem.wr32(prim + 0xC, 0);
        cpu.mem.wr32(prim + 0x10, 8 | 16 << 16);
        cpu.mem.wr32(prim + 0x14, 0);
        cpu.mem.wr32(prim + 0x18, 0);
        cpu.mem.wr32(OBJECT, VERTS);
        cpu.mem.wr32(OBJECT + 8, NORMALS);
        cpu.mem.wr32(OBJECT + 0xC, u32::from(has_normals));
        cpu.mem.wr32(OBJECT + 0x10, PRIMS_IN);
        cpu.mem.wr32(OBJECT + 0x14, 1);
        cpu.mem.wr32(
            OBJECT + 0x18,
            u32::from(object_rgb[0])
                | u32::from(object_rgb[1]) << 8
                | u32::from(object_rgb[2]) << 16,
        );
        // Both sides drawn (`0x08`), so the winding cannot drop it.
        let word =
            0x0800_0000 | u32::from(draw[0]) | u32::from(draw[1]) << 8 | u32::from(draw[2]) << 16;
        assert_eq!(
            cpu.call(DISPATCH, &[OBJECT, word, 0x800]),
            Stop::Returned,
            "case {case}"
        );

        let mut linked = Vec::new();
        for w in 0..OT_WORDS {
            let mut p = cpu.mem.rd32(OT + 4 * w) & 0x00FF_FFFF;
            while p != OT_END {
                linked.push(0x8000_0000 | p);
                p = cpu.mem.rd32(0x8000_0000 | p) & 0x00FF_FFFF;
            }
        }
        assert_eq!(linked.len(), 1, "case {case}: one POLY_F3");
        let p = linked[0];
        let got_rgb = [cpu.mem.rd8(p + 4), cpu.mem.rd8(p + 5), cpu.mem.rd8(p + 6)];
        let got_xy: Vec<(i16, i16)> = [8, 0x10, 0x18]
            .iter()
            .map(|&o| (cpu.mem.rd16(p + o) as i16, cpu.mem.rd16(p + o + 2) as i16))
            .collect();
        let (rgbc, bk) = if has_normals {
            lit += 1;
            (staged_rgbc(draw, object_rgb), back)
        } else {
            bare += 1;
            (draw, held)
        };
        let want = nccs(&light, &colour, bk, rgbc, normal);
        if want.iter().all(|&c| c > 8) {
            bright += 1;
        }
        assert_eq!(
            got_rgb, want,
            "case {case}: normals {has_normals} draw {draw:?} object {object_rgb:?} back {bk:?} normal {normal:?}"
        );
        let want_xy: Vec<(i16, i16)> = corners.iter().map(|&c| project(c)).collect();
        assert_eq!(got_xy, want_xy, "case {case}");
    }
    assert!(
        lit > 500 && bare > 150 && bright > 100,
        "lit {lit} bare {bare} bright {bright}"
    );
}

/// Handler bank 2's kind-19 leaf: the bank a colour word carrying
/// `0x04000000` selects (`0x800434E0` falling through, `0x50 + 0x50`).
/// Play's battle bodies take it on the near-camera ghost and after-image
/// passes in most battle states; the other tests here draw bank 3 or the
/// light-source leaf. Its textured quads go out flat: one `POLY_FT4` per
/// quad in its first corner's colour, depth-cued (`lw s7,0x0(a1)` at
/// `0x80045988`). Held to `battle_body_blend::draw_colour_flat_bank` (the
/// bank test), `apply_flat_bank_colours` (every corner takes the first's
/// colour) and `ColourWord::cue`, with the corners at the harness
/// projection and the texels, CLUT and page (ABR ORed in) as the record
/// holds them.
/// A terminator packet the bank-2 test's buckets chain into.
const CHAIN_END: u32 = 0x8013_0000;
/// Handler bank 2's kind-19 leaf (`0x8007657C + 0xA0 + 19 * 4`).
const BANK2_QUAD_LEAF: u32 = 0x8004_5988;

#[test]
fn the_bank2_quad_leaf_draws_flat_in_the_first_colour_as_the_port_does() {
    use legaia_engine_battle::battle_body_blend::{apply_flat_bank_colours, draw_colour_flat_bank};
    differential!(scus(DISPATCH), scus(BANK2_QUAD_LEAF));
    let Some(mut cpu) = scus_cpu() else {
        return;
    };
    cpu.watched.insert(BANK2_QUAD_LEAF);
    let mut rng = Rng(0x4241_4E32);
    let mut drawn = 0;
    for case in 0..1200 {
        seat(&mut cpu);
        // The leaf links with `and t9,s0,v0` over the bucket's old word
        // where `v0` holds the ABR bits `<< 21` (`0x80045B84`), not the
        // tag mask: a bucket ending in the `0x00FFFFFF` terminator hands
        // those bits into the link. Retail's buckets chain through RAM
        // addresses under 2 MiB, where bits 21..22 are clear; so do these,
        // into one terminator packet.
        cpu.mem.wr32(CHAIN_END, OT_END);
        for w in 0..OT_WORDS {
            cpu.mem.wr32(OT + 4 * w, CHAIN_END & 0x00FF_FFFF);
        }
        let (cx, cy) = (
            rng.below(0x100) as i16 - 0x80,
            rng.below(0xC0) as i16 - 0x60,
        );
        let (hw, hh) = (8 + rng.below(0x30) as i16, 8 + rng.below(0x30) as i16);
        let corners_pos = [
            [cx - hw, cy - hh, 0],
            [cx + hw, cy - hh, 0],
            [cx - hw, cy + hh, 0],
            [cx + hw, cy + hh, 0],
        ];
        let rgb: [[u8; 3]; 4] = std::array::from_fn(|_| {
            let w = rng.next();
            [w as u8, (w >> 8) as u8, (w >> 16) as u8]
        });
        let uv: [[u8; 2]; 4] = std::array::from_fn(|_| [rng.next() as u8, rng.next() as u8]);
        let clut = rng.next() as u16;
        let tpage = rng.next() as u16 & 0xFF9F;
        let abr = rng.below(4);
        let semi = rng.below(2);
        let far = rng.next() & 0x00FF_FFFF;
        let word = semi << 31 | (0x0C | abr) << 24 | far;
        let level = 1 + rng.below(0x1000);
        assert!(draw_colour_flat_bank(word));
        for (k, p) in corners_pos.iter().enumerate() {
            let at = VERTS + 8 * k as u32;
            cpu.mem.wr16(at, p[0] as u16);
            cpu.mem.wr16(at + 2, p[1] as u16);
            cpu.mem.wr16(at + 4, p[2] as u16);
            cpu.mem.wr16(at + 6, 0);
        }
        cpu.mem.wr32(PRIMS_IN, 19 << 17 | 1);
        cpu.mem.wr32(PRIMS_IN + 4, 0);
        let prim = PRIMS_IN + 8;
        let col = |c: [u8; 3]| u32::from(c[0]) | u32::from(c[1]) << 8 | u32::from(c[2]) << 16;
        let uvw = |t: [u8; 2]| u32::from(t[0]) | u32::from(t[1]) << 8;
        for (k, c) in rgb.iter().enumerate() {
            cpu.mem.wr32(prim + 4 * k as u32, col(*c));
        }
        cpu.mem
            .wr32(prim + 0x10, uvw(uv[0]) | u32::from(clut) << 16);
        cpu.mem
            .wr32(prim + 0x14, uvw(uv[1]) | u32::from(tpage) << 16);
        cpu.mem.wr32(prim + 0x18, uvw(uv[2]) | uvw(uv[3]) << 16);
        cpu.mem.wr32(prim + 0x1C, 8 << 16);
        cpu.mem.wr32(prim + 0x20, (2 * 8) | ((3 * 8) << 16));
        // The bank's record is nine words; a zero group ends the list.
        cpu.mem.wr32(prim + 0x24, 0);
        cpu.mem.wr32(OBJECT, VERTS);
        cpu.mem.wr32(OBJECT + 8, 0);
        cpu.mem.wr32(OBJECT + 0xC, 0);
        cpu.mem.wr32(OBJECT + 0x10, PRIMS_IN);
        cpu.mem.wr32(OBJECT + 0x14, 1);
        cpu.mem.wr32(OBJECT + 0x18, 0);
        assert_eq!(
            cpu.call(DISPATCH, &[OBJECT, word, level]),
            Stop::Returned,
            "case {case}"
        );
        let mut linked = Vec::new();
        for w in 0..OT_WORDS {
            let mut p = cpu.mem.rd32(OT + 4 * w) & 0x00FF_FFFF;
            while p != CHAIN_END & 0x00FF_FFFF {
                linked.push(0x8000_0000 | p);
                p = cpu.mem.rd32(0x8000_0000 | p) & 0x00FF_FFFF;
            }
        }
        assert_eq!(linked.len(), 1, "case {case}: one packet");
        let p = linked[0];
        let m = &mut cpu.mem;
        assert_eq!(m.rd8(p + 3), 9, "case {case}: a POLY_FT4 is nine words");
        let got_code = m.rd8(p + 7);
        let got_rgb = [m.rd8(p + 4), m.rd8(p + 5), m.rd8(p + 6)];
        let at = |k: u32| p + 8 + 8 * k;
        let got_xy = [0, 1, 2, 3].map(|k| (m.rd16(at(k)) as i16, m.rd16(at(k) + 2) as i16));
        let got_uv = [0, 1, 2, 3].map(|k| (m.rd8(at(k) + 4), m.rd8(at(k) + 5)));
        let (got_clut, got_tpage) = (m.rd16(p + 0xE), m.rd16(p + 0x16));

        // The port: every corner takes the first's colour, then the cue.
        let mut colours = rgb.to_vec();
        apply_flat_bank_colours(&mut colours, &[0, 1, 2, 1, 3, 2]);
        assert!(colours.iter().all(|c| *c == rgb[0]));
        let cue = ColourWord::from_words(word, level as u16);
        assert_eq!(got_code, 0x2C | (semi as u8) << 1, "case {case}");
        assert_eq!(
            got_rgb,
            cue.cue(colours[0]),
            "case {case} word {word:#x} level {level:#x}"
        );
        assert_eq!(got_xy, corners_pos.map(project), "case {case}");
        assert_eq!(got_uv, uv.map(|t| (t[0], t[1])), "case {case}");
        assert_eq!(
            (got_clut, got_tpage),
            (clut, tpage | (abr as u16) << 5),
            "case {case}"
        );
        drawn += 1;
    }
    assert!(drawn == 1200, "{drawn}");
}

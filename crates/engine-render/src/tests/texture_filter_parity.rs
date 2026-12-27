//! Texture-filter parity: the native filter (`shaders/texture_filter.rs`,
//! appended to the VRAM-mesh shader) against the play page's GLSL
//! transcription in `site/js/webgl-shaders.js`, both evaluated through
//! `shader_eval` over one VRAM.
//!
//! The VRAM holds a 4bpp and an 8bpp page of seeded indices behind CLUTs
//! that carry the transparent zero, STP-set words and opaque colours, so
//! every tap class meets every other at a filter footprint. Triangles with
//! known corner UVs - an atlas tile, a whole wrapped ground tile, a mirrored
//! and a sheared mapping - are sampled at fragments inside them, with the UV
//! and corner weights' screen gradients the rasteriser would hand each host.
//! Per fragment both hosts must read the same primitive rectangle
//! (`prim_uv_limits`), and the bilinear and xBR samples must agree on the
//! routing class and the colour. The rectangle is also checked against the
//! triangle's real corners, and every tap the native filter takes is checked
//! to stay inside it, so an atlas neighbour never bleeds in.
//!
//! The nearest rule is not here: it is the unfiltered arithmetic, which
//! `shading_law_parity` holds across both hosts.

use super::page_glsl::parse_wgsl;
use super::shader_eval::{Machine, Val};
use super::shading_law_parity::page_fragment_glsl;
use crate::shaders::{VRAM_MESH_SHADER_SRC, compose_scene_lit_shader};
use std::cell::RefCell;
use std::rc::Rc;

const CLUT_ROW: u32 = 400;
const TSB_4BPP: u32 = 0;
const TSB_8BPP: u32 = 1 << 7;
const ABE: u32 = 0x8000;

fn clut_words() -> Vec<u16> {
    let mut w: Vec<u16> = vec![0x0000, 0x8000, 0x7FFF, 0x801F, 0x03E0, 0x7C00];
    let mut s: u32 = 0x9E37_79B9;
    while w.len() < 256 {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let mut v = (s >> 16) as u16;
        // A quarter of the entries transparent, a quarter STP-set.
        match (s >> 8) & 3 {
            0 => v = 0,
            1 => v |= 0x8000,
            _ => v &= 0x7FFF,
        }
        if v == 0x8000 {
            v = 0x8001;
        }
        w.push(v);
    }
    w
}

/// Page 0 (x 0..64) 4bpp indices, page 1 (x 64..128) 8bpp indices, and the
/// CLUT at `CLUT_ROW`. Indices come in 2x2 clusters so the filters meet
/// edges as well as noise.
fn vram() -> Vec<u16> {
    let mut v = vec![0u16; 1024 * 512];
    let mut s: u32 = 0x1234_5678;
    let mut idx = vec![0u8; 256 * 256];
    for cy in 0..128 {
        for cx in 0..128 {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let i = (s >> 24) as u8;
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                idx[(cy * 2 + dy) * 256 + cx * 2 + dx] = i;
            }
        }
    }
    for y in 0..256usize {
        for wx in 0..64usize {
            let n = |k: usize| u16::from(idx[y * 256 + wx * 4 + k] & 0xF);
            v[y * 1024 + wx] = n(0) | (n(1) << 4) | (n(2) << 8) | (n(3) << 12);
        }
        for wx in 0..128usize {
            let b = |k: usize| u16::from(idx[y * 256 + wx * 2 + k]);
            v[y * 1024 + 64 + wx] = b(0) | (b(1) << 8);
        }
    }
    for (i, w) in clut_words().into_iter().enumerate() {
        v[CLUT_ROW as usize * 1024 + i] = w;
    }
    v
}

/// The fetcher, recording every VRAM word address read since the last
/// `take`.
fn fetcher(
    v: Rc<Vec<u16>>,
    log: Rc<RefCell<Vec<(i32, i32)>>>,
) -> Box<super::shader_eval::ImageFetch> {
    Box::new(move |name, x, y| {
        assert!(name == "t_vram" || name == "u_vram", "fetch from {name}");
        log.borrow_mut().push((x, y));
        let w = v[(y.clamp(0, 511) as usize) * 1024 + x.clamp(0, 1023) as usize];
        [u32::from(w), 0, 0, 1]
    })
}

/// One triangle: screen corners (pixels) and UV corners.
struct Tri {
    name: &'static str,
    xy: [[f32; 2]; 3],
    uv: [[f32; 2]; 3],
    /// The rectangle a correct read gives: `(lo, hi, wrap)`.
    rect: ([f32; 2], [f32; 2], [f32; 2]),
}

fn tris() -> Vec<Tri> {
    vec![
        // An atlas tile magnified ~6x: clamps, far bound one short.
        Tri {
            name: "atlas tile",
            xy: [[10.0, 10.0], [130.0, 14.0], [12.0, 110.0]],
            uv: [[40.0, 72.0], [60.0, 72.0], [40.0, 89.0]],
            rect: ([40.0, 72.0], [59.0, 88.0], [0.0, 0.0]),
        },
        // A whole 32-texel ground tile: wraps on both axes.
        Tri {
            name: "ground tile",
            xy: [[5.0, 200.0], [205.0, 190.0], [20.0, 20.0]],
            uv: [[32.0, 64.0], [64.0, 64.0], [32.0, 32.0]],
            rect: ([32.0, 32.0], [63.0, 63.0], [32.0, 32.0]),
        },
        // Mirrored and minified (UV runs against the screen).
        Tri {
            name: "mirrored",
            xy: [[0.0, 0.0], [30.0, 2.0], [3.0, 25.0]],
            uv: [[200.0, 150.0], [120.0, 150.0], [200.0, 210.0]],
            rect: ([120.0, 150.0], [199.0, 209.0], [0.0, 0.0]),
        },
        // Sheared, ending on the page's last texel.
        Tri {
            name: "sheared",
            xy: [[50.0, 40.0], [140.0, 70.0], [70.0, 160.0]],
            uv: [[230.0, 200.0], [255.0, 230.0], [236.0, 255.0]],
            rect: ([230.0, 200.0], [254.0, 254.0], [0.0, 0.0]),
        },
    ]
}

fn bary(t: &[[f32; 2]; 3], p: [f32; 2]) -> [f32; 3] {
    let e = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let area = e(t[0], t[1], t[2]);
    [
        e(p, t[1], t[2]) / area,
        e(t[0], p, t[2]) / area,
        e(t[0], t[1], p) / area,
    ]
}

/// A fragment's interpolants: uv, uv_dx, uv_dy (GL rows run up, so the page
/// takes `-uv_dy`), and the corner weights with their gradients, the
/// quad's fourth slot dead.
struct Frag {
    uv: [f32; 2],
    uv_dx: [f32; 2],
    uv_dy: [f32; 2],
    b: [f32; 4],
    b_dx: [f32; 4],
    b_dy: [f32; 4],
}

fn frag(t: &Tri, p: [f32; 2]) -> Frag {
    let lerp = |w: [f32; 3], k: usize| (0..3).map(|i| w[i] * t.uv[i][k]).sum::<f32>();
    let b = bary(&t.xy, p);
    let bx = bary(&t.xy, [p[0] + 1.0, p[1]]);
    let by = bary(&t.xy, [p[0], p[1] + 1.0]);
    let uv = [lerp(b, 0), lerp(b, 1)];
    Frag {
        uv,
        uv_dx: [lerp(bx, 0) - uv[0], lerp(bx, 1) - uv[1]],
        uv_dy: [lerp(by, 0) - uv[0], lerp(by, 1) - uv[1]],
        b: [b[0], b[1], b[2], 0.0],
        b_dx: [bx[0] - b[0], bx[1] - b[1], bx[2] - b[2], 0.0],
        b_dy: [by[0] - b[0], by[1] - b[1], by[2] - b[2], 0.0],
    }
}

fn neg2(v: [f32; 2]) -> [f32; 2] {
    v.map(|x| -x)
}
fn neg4(v: [f32; 4]) -> [f32; 4] {
    v.map(|x| -x)
}

fn rect_of(v: &Val) -> [[f32; 2]; 3] {
    let Val::Struct(f) = v else {
        panic!("UvRect: {v:?}")
    };
    let g = |i: usize| {
        let x = f[i].floats();
        [x[0], x[1]]
    };
    [g(0), g(1), g(2)]
}

/// `(word, rgba)` of a `PrimTexel`.
fn texel_of(v: &Val) -> (u32, [f32; 4]) {
    let Val::Struct(f) = v else {
        panic!("PrimTexel: {v:?}")
    };
    let Val::U(w) = &f[0] else {
        panic!("word: {:?}", f[0])
    };
    let c = f[1].floats();
    (w[0], [c[0], c[1], c[2], c[3]])
}

#[test]
fn the_filters_read_the_same_texels_on_both_hosts() {
    let (checked, classes) = compare_hosts(&page_fragment_glsl()).expect("hosts agree");
    assert!(checked > 500, "{checked}");
    assert!(
        classes.iter().all(|&c| c > 20),
        "every class won somewhere: {classes:?}"
    );
}

/// The comparison is not vacuous: a page whose bilinear ties go to the
/// transparent class, or whose xBR cut sits a quarter texel off, parts.
#[test]
fn a_changed_page_filter_is_caught() {
    let page = page_fragment_glsl();
    for (from, to) in [
        (
            "if (cw[0] > max(cw[1], cw[2])) cls = 0u;",
            "if (cw[0] >= max(cw[1], cw[2])) cls = 0u;",
        ),
        ("q.x + q.y - 1.5);", "q.x + q.y - 1.25);"),
        ("hi.x > lo.x ? hi.x - 1.0 : hi.x", "hi.x"),
    ] {
        assert!(page.contains(from), "the page no longer carries {from:?}");
        assert!(
            compare_hosts(&page.replace(from, to)).is_err(),
            "the change {from:?} -> {to:?} went unnoticed"
        );
    }
}

/// Run the grid; `Err` names the first disagreement.
fn compare_hosts(page_glsl: &str) -> Result<(usize, [usize; 3]), String> {
    let v = Rc::new(vram());
    let log = Rc::new(RefCell::new(Vec::new()));
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = super::page_glsl::parse_glsl(page_glsl, naga::ShaderStage::Fragment);
    let mut nm = Machine::new(&native, fetcher(v.clone(), log.clone()));
    let mut pm = Machine::new(&page, fetcher(v, Rc::new(RefCell::new(Vec::new()))));
    nm.set_uniform("tex_window", Val::u(&[0; 4]));
    // The blend pass takes the STP texels (`flags.y` on, the default).
    nm.set_uniform("flags", Val::f(&[0.0, 1.0, 0.0, 0.0]));
    let (mut checked, mut classes, mut cut) = (0usize, [0usize; 3], 0usize);
    for t in tris() {
        for (tsb, cba) in [
            (TSB_4BPP, (CLUT_ROW << 6) | 3),
            (TSB_8BPP | 1, CLUT_ROW << 6),
            (TSB_8BPP | 1 | ABE, CLUT_ROW << 6),
            (TSB_4BPP | ABE, (CLUT_ROW << 6) | 7),
        ] {
            let stp_routes = tsb & ABE != 0;
            let (lo_x, hi_x, lo_y, hi_y) = (
                t.xy.iter().map(|p| p[0]).fold(f32::MAX, f32::min),
                t.xy.iter().map(|p| p[0]).fold(f32::MIN, f32::max),
                t.xy.iter().map(|p| p[1]).fold(f32::MAX, f32::min),
                t.xy.iter().map(|p| p[1]).fold(f32::MIN, f32::max),
            );
            let step = if cfg!(debug_assertions) { 9.0 } else { 3.0 };
            let mut y = lo_y.floor() + 0.5;
            while y < hi_y {
                let mut x = lo_x.floor() + 0.5;
                while x < hi_x {
                    let p = [x, y];
                    x += step;
                    if bary(&t.xy, p).iter().any(|w| *w < 0.0) {
                        continue;
                    }
                    let f = frag(&t, p);
                    let nf = nm.function("prim_uv_limits");
                    let nr = nm
                        .call(
                            nf,
                            vec![
                                Val::f(&f.uv),
                                Val::f(&f.uv_dx),
                                Val::f(&f.uv_dy),
                                Val::f(&f.b),
                                Val::f(&f.b_dx),
                                Val::f(&f.b_dy),
                            ],
                        )
                        .ok()
                        .flatten()
                        .expect("native rect");
                    let pf = pm.function("prim_uv_limits");
                    let pr = pm
                        .call(
                            pf,
                            vec![
                                Val::f(&f.uv),
                                Val::f(&f.uv_dx),
                                Val::f(&neg2(f.uv_dy)),
                                Val::f(&f.b),
                                Val::f(&f.b_dx),
                                Val::f(&neg4(f.b_dy)),
                            ],
                        )
                        .ok()
                        .flatten()
                        .expect("page rect");
                    let (nrect, prect) = (rect_of(&nr), rect_of(&pr));
                    if nrect != prect {
                        return Err(format!("{}: rects part at {p:?}", t.name));
                    }
                    assert_eq!(
                        nrect,
                        [t.rect.0, t.rect.1, t.rect.2],
                        "{}: the rect read at {p:?} is not the triangle's",
                        t.name
                    );
                    for mode in ["bilinear_prim_texel", "xbr_prim_texel"] {
                        let xbr = mode == "xbr_prim_texel";
                        // The page's tap loops are bounded by the filter's code.
                        pm.set_uniform("u_tex_filter", Val::I(vec![1 + i32::from(xbr)]));
                        let mut nargs = vec![Val::f(&f.uv)];
                        let mut pargs = vec![Val::f(&f.uv)];
                        if xbr {
                            nargs.extend([Val::f(&f.uv_dx), Val::f(&f.uv_dy)]);
                            pargs.extend([Val::f(&f.uv_dx), Val::f(&neg2(f.uv_dy))]);
                        }
                        nargs.extend([
                            nr.clone(),
                            Val::u(&[cba]),
                            Val::u(&[tsb]),
                            Val::B(vec![false]),
                        ]);
                        pargs.extend([
                            pr.clone(),
                            Val::u(&[cba]),
                            Val::u(&[tsb]),
                            Val::B(vec![false]),
                            Val::B(vec![stp_routes]),
                        ]);
                        log.borrow_mut().clear();
                        let nfun = nm.function(mode);
                        let n = nm.call(nfun, nargs).ok().flatten().expect("native texel");
                        // Every texel read sits inside the primitive's rect
                        // (CLUT reads land on the CLUT row).
                        let page_x = if tsb & TSB_8BPP != 0 { 64 } else { 0 };
                        let per_word = if tsb & TSB_8BPP != 0 { 2.0 } else { 4.0 };
                        for &(fx, fy) in log.borrow().iter() {
                            if fy as u32 == CLUT_ROW {
                                continue;
                            }
                            let (u0, u1) = (
                                (nrect[0][0] / per_word).floor() as i32 + page_x,
                                (nrect[1][0] / per_word).floor() as i32 + page_x,
                            );
                            assert!(
                                (u0..=u1).contains(&fx)
                                    && (nrect[0][1] as i32..=nrect[1][1] as i32).contains(&fy),
                                "{}: {mode} read VRAM ({fx}, {fy}) outside rect {nrect:?}",
                                t.name
                            );
                        }
                        let pfun = pm.function(mode);
                        let g = pm.call(pfun, pargs).ok().flatten().expect("page texel");
                        let ((nw, nc), (pw, pc)) = (texel_of(&n), texel_of(&g));
                        if nw != pw || (0..4).any(|k| (nc[k] - pc[k]).abs() >= 1e-5) {
                            return Err(format!(
                                "{}: {mode} parts at {p:?}: {nw:#x} {nc:?} vs {pw:#x} {pc:?}",
                                t.name
                            ));
                        }
                        // A transparent result is never coloured; an
                        // STP stand-in only on a prim that routes STP.
                        if nw == 0 {
                            assert_eq!(nc[3], 0.0);
                        }
                        if nw == 0x8001 {
                            assert!(stp_routes);
                        }
                        classes[match nw {
                            0 => 0,
                            1 => 1,
                            _ => 2,
                        }] += 1;
                        if !xbr && nc[3] > 0.0 && nw != 0 {
                            cut += 1;
                        }
                        checked += 1;
                    }
                }
                y += step;
            }
        }
    }
    eprintln!("{checked} filtered samples; classes {classes:?}; {cut} drawn bilinear");
    Ok((checked, classes))
}

/// A vertex with no primitive record (all-ones weights, zero gradients) and
/// a degenerate sliver read the open page on both hosts.
#[test]
fn an_unreadable_primitive_reads_the_open_page_on_both_hosts() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = super::page_glsl::parse_glsl(&page_fragment_glsl(), naga::ShaderStage::Fragment);
    let none = || -> Box<super::shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut nm = Machine::new(&native, none());
    let mut pm = Machine::new(&page, none());
    let open = [[0.0, 0.0], [255.0, 255.0], [0.0, 0.0]];
    for (b, bdx, bdy) in [
        ([1.0; 4], [0.0; 4], [0.0; 4]),
        (
            [0.3, 0.3, 0.4, 0.0],
            [0.1, -0.1, 0.0, 0.0],
            [0.1, -0.1, 0.0, 0.0],
        ),
    ] {
        for (m, name) in [(&mut nm, "native"), (&mut pm, "page")] {
            let f = m.function("prim_uv_limits");
            let r = m
                .call(
                    f,
                    vec![
                        Val::f(&[10.0, 10.0]),
                        Val::f(&[0.5, 0.0]),
                        Val::f(&[0.0, 0.5]),
                        Val::f(&b),
                        Val::f(&bdx),
                        Val::f(&bdy),
                    ],
                )
                .ok()
                .flatten()
                .expect("rect");
            assert_eq!(rect_of(&r), open, "{name}");
        }
    }
}

/// Temporal AA's de-jittered texel lookup (`taa_unjittered`): a fragment of
/// the triangle drawn `j` pixels off (the frame's jitter) takes, on both
/// hosts, the UV and corner weights the unjittered triangle has at that
/// pixel - the sign that keeps a magnified texel's footprint still from
/// frame to frame. The page's `dFdy` runs a row up, so it takes `-uv_dy`.
#[test]
fn the_dejittered_lookup_reads_the_unjittered_pixel_on_both_hosts() {
    assert!(dejitter_hosts_agree(&page_fragment_glsl()).is_ok());
}

/// The comparison is not vacuous: a page that adds the row term with the
/// window's sign (or drops it) parts.
#[test]
fn a_changed_page_dejitter_is_caught() {
    let page = page_fragment_glsl();
    let from = "return v + v_dx * j.x - v_dy * j.y;";
    assert!(page.contains(from), "the page no longer carries {from:?}");
    for to in [
        "return v + v_dx * j.x + v_dy * j.y;",
        "return v + v_dx * j.x;",
    ] {
        assert!(
            dejitter_hosts_agree(&page.replace(from, to)).is_err(),
            "the change -> {to:?} went unnoticed"
        );
    }
}

fn dejitter_hosts_agree(page_glsl: &str) -> Result<(), String> {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = super::page_glsl::parse_glsl(page_glsl, naga::ShaderStage::Fragment);
    let none = || -> Box<super::shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut nm = Machine::new(&native, none());
    let mut pm = Machine::new(&page, none());
    let close = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3);
    let mut checked = 0;
    for t in tris() {
        for j in [[0.25f32, -0.17], [-0.38, 0.29], [0.47, 0.41]] {
            let moved = Tri {
                name: t.name,
                xy: t.xy.map(|p| [p[0] + j[0], p[1] + j[1]]),
                uv: t.uv,
                rect: t.rect,
            };
            let lo = t.xy.iter().map(|p| p[0]).fold(f32::MAX, f32::min);
            let hi = t.xy.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
            let top = t.xy.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
            let bot = t.xy.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            let mut y = top.floor() + 0.5;
            while y < bot {
                let mut x = lo.floor() + 0.5;
                while x < hi {
                    let p = [x, y];
                    x += 7.0;
                    if bary(&moved.xy, p).iter().any(|w| *w < 0.0) {
                        continue;
                    }
                    let f = frag(&moved, p);
                    let want = frag(&t, p);
                    let uv4 = |v: [f32; 2]| [v[0], v[1], 0.0, 0.0];
                    for (v, dx, dy, w) in [
                        (uv4(f.uv), uv4(f.uv_dx), uv4(f.uv_dy), uv4(want.uv)),
                        (f.b, f.b_dx, f.b_dy, want.b),
                    ] {
                        let nf = nm.function("taa_unjittered");
                        let n = nm
                            .call(nf, vec![Val::f(&v), Val::f(&dx), Val::f(&dy), Val::f(&j)])
                            .ok()
                            .flatten()
                            .expect("native")
                            .floats()
                            .to_vec();
                        let pf = pm.function("taa_unjittered");
                        let pv = pm
                            .call(
                                pf,
                                vec![Val::f(&v), Val::f(&dx), Val::f(&neg4(dy)), Val::f(&j)],
                            )
                            .ok()
                            .flatten()
                            .expect("page")
                            .floats()
                            .to_vec();
                        assert!(
                            close(&n, &w),
                            "{}: native {n:?} is not the unjittered {w:?} at {p:?}",
                            t.name
                        );
                        if !close(&n, &pv) {
                            return Err(format!("{}: hosts part at {p:?}", t.name));
                        }
                        checked += 1;
                    }
                }
                y += 7.0;
            }
        }
    }
    assert!(checked > 200, "{checked}");
    Ok(())
}

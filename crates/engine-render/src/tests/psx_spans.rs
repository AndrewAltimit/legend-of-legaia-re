//! The PCSX-Redux instrument's triangle spans (`pcsx_tri_span` and the two
//! coverage rules over it), evaluated from the shader text against a plain
//! transcription of that emulator's walk.

use super::page_glsl::parse_wgsl;
use super::shader_eval::{Machine, Val};

type Tri = [(i32, i32); 3];

/// `setupSectionsFlatTextured3` and its row loop: each row's opening and
/// closing pixel, the edges stepped in 16.16 by truncated quotients.
fn walk(t: Tri) -> Vec<(i32, i32, i32)> {
    let mut v = t;
    if v[0].1 > v[1].1 {
        v.swap(0, 1);
    }
    if v[0].1 > v[2].1 {
        v.swap(0, 2);
    }
    if v[1].1 > v[2].1 {
        v.swap(1, 2);
    }
    let height = v[2].1 - v[0].1;
    if height == 0 {
        return Vec::new();
    }
    let temp = ((v[1].1 - v[0].1) << 16) / height;
    let longest = temp * (v[2].0 - v[0].0) + ((v[0].0 - v[1].0) << 16);
    if longest == 0 {
        return Vec::new();
    }
    let mut rows = Vec::new();
    let mut long = v[0].0 << 16;
    let long_step = ((v[2].0 - v[0].0) << 16) / height;
    for (a, b) in [(v[0], v[1]), (v[1], v[2])] {
        let h = b.1 - a.1;
        let mut bent = a.0 << 16;
        for y in a.1..b.1 {
            let (l, r) = if longest < 0 {
                (long, bent)
            } else {
                (bent, long)
            };
            rows.push((y, l >> 16, r >> 16));
            bent += ((b.0 - a.0) << 16) / h;
            long += long_step;
        }
    }
    rows
}

fn covers(m: &mut Machine<'_>, name: &str, t: Tri, p: (i32, i32)) -> bool {
    let f = m.function(name);
    let at = Val::I(vec![p.0, p.1]);
    let args = if name == "pcsx_tri_covers" {
        vec![
            Val::Struct(vec![
                Val::I(t.iter().map(|c| c.0).collect()),
                Val::I(t.iter().map(|c| c.1).collect()),
            ]),
            at,
        ]
    } else {
        let lane = |k: fn(&(i32, i32)) -> i32| {
            Val::f(&[k(&t[0]) as f32, k(&t[1]) as f32, k(&t[2]) as f32, 0.0])
        };
        vec![lane(|c| c.0), lane(|c| c.1), Val::u(&[3]), at]
    };
    match m.call(f, args).expect("no discard") {
        Some(Val::B(b)) => b[0],
        other => panic!("{name} answers {other:?}"),
    }
}

/// Every pixel of a spread of triangles, the edge-on slivers among them: an
/// opaque flat one paints the pixel its two edges meet in, any other does not.
#[test]
fn the_triangle_spans_are_the_emulators() {
    let module = parse_wgsl(&crate::shaders::screen_overlay_shader_src());
    let mut m = Machine::new(&module, Box::new(|_, _, _| [0; 4]));
    let mut tris: Vec<Tri> = vec![
        // Two packets of one body, edge-on and nearly so.
        [(119, 159), (113, 171), (115, 167)],
        [(159, 163), (159, 153), (161, 156)],
        // No area, and no height.
        [(4, 4), (8, 8), (6, 6)],
        [(4, 4), (9, 4), (6, 4)],
    ];
    let mut s = 0x2545_u32;
    let mut r = |n: u32| {
        s = s.wrapping_mul(0x41C6_4E6D).wrapping_add(12345);
        ((s >> 16) % n) as i32
    };
    for _ in 0..24 {
        tris.push([(); 3].map(|()| (r(24), r(24))));
    }
    let (mut met, mut tied) = (0, 0);
    for t in tris {
        let rows = walk(t);
        let (x0, y0) = t
            .iter()
            .fold((i32::MAX, i32::MAX), |a, c| (a.0.min(c.0), a.1.min(c.1)));
        let (x1, y1) = t
            .iter()
            .fold((i32::MIN, i32::MIN), |a, c| (a.0.max(c.0), a.1.max(c.1)));
        for y in y0 - 1..=y1 + 1 {
            let row = rows.iter().find(|q| q.0 == y);
            for x in x0 - 2..=x1 + 2 {
                let plain = row.is_some_and(|&(_, l, r)| x >= l && x < r);
                let flat = row.is_some_and(|&(_, l, r)| r >= l && x >= l && x < r.max(l + 1));
                met += i32::from(flat && !plain);
                tied += i32::from(plain);
                assert_eq!(
                    covers(&mut m, "pcsx_tri_covers", t, (x, y)),
                    flat,
                    "{t:?} ({x}, {y})"
                );
                assert_eq!(
                    covers(&mut m, "pcsx_prim_covers", t, (x, y)),
                    plain,
                    "{t:?} ({x}, {y})"
                );
            }
        }
    }
    assert!(met > 0 && tied > 0, "{met} met rows, {tied} span pixels");
}

/// `FUN_80044798`'s left edge counts a corner on column `0` as off the frame, so
/// an edge-on packet with a corner there is not sent; its pixel is one the walk
/// would paint. One corner on column `1` keeps the packet.
#[test]
fn a_triangle_on_the_left_edge_is_not_sent() {
    let module = parse_wgsl(&crate::shaders::screen_overlay_shader_src());
    let mut m = Machine::new(&module, Box::new(|_, _, _| [0; 4]));
    let sliver: Tri = [(0, 161), (0, 167), (-2, 167)];
    assert!(covers(&mut m, "pcsx_tri_covers", sliver, (0, 161)));
    let mut past = |x: [f32; 3], left: f32| {
        let f = m.function("tri_past_left_edge");
        let args = vec![Val::f(&[x[0], x[1], x[2], x[2]]), Val::f(&[left])];
        match m.call(f, args).expect("no discard") {
            Some(Val::B(b)) => b[0],
            other => panic!("answers {other:?}"),
        }
    };
    assert!(past([0.0, 0.0, -2.0], 0.0));
    assert!(!past([0.0, 1.0, -2.0], 0.0));
    assert!(
        past([40.0, 40.0, 38.0], 40.0),
        "a stage inset in its target"
    );
}

/// `getTextureTransColShade`'s result on one 15-bit background word.
fn odd_pixel(mode: u32, back: i32, texel: i32, c: i32) -> i32 {
    const LANES: [i32; 3] = [0x1F, 0x3E0, 0x7C00];
    let (d, t) = if mode == 0 {
        ((back & 0x7BDE) >> 1, (texel & 0x7BDE) >> 1)
    } else {
        (back, texel)
    };
    LANES.iter().fold(0, |out, &lane| {
        let (d, t) = (d & lane, t & lane);
        let v = match mode {
            2 => (d - ((t * c) >> 7)).max(0),
            3 => d + (((t >> 2) * c) >> 7),
            _ => d + ((t * c) >> 7),
        };
        out | if v > lane { lane } else { v & lane }
    })
}

/// The pixel an odd flat span ends on blends as the emulator's single-pixel
/// routine does, in every mode and channel.
/// The undithered Gouraud walk runs the same arithmetic on every pixel
/// (`getTextureTransColShadeX`).
#[test]
fn an_odd_spans_last_pixel_blends_as_the_emulators() {
    let module = parse_wgsl(&crate::shaders::screen_overlay_shader_src());
    let mut m = Machine::new(&module, Box::new(|_, _, _| [0; 4]));
    let word = |v: [i32; 3]| v[0] | v[1] << 5 | v[2] << 10;
    for mode in 0..4u32 {
        for t in 0..32 {
            for c in [0x1F, 0x4E, 0x5C, 0x80, 0xA7] {
                let texel = [t, (t * 7 + 3) & 31, 31 - t];
                let f = m
                    .call(
                        m.function("pcsx_odd_pixel_foreground"),
                        vec![
                            Val::f(&texel.map(|v| v as f32)),
                            Val::f(&[c as f32 / 128.0; 3]),
                            Val::u(&[mode]),
                        ],
                    )
                    .expect("no discard")
                    .expect("a foreground")
                    .floats()
                    .to_vec();
                for back in [[0, 9, 31], [17, 30, 4], [12, 1, 20]] {
                    let want = odd_pixel(mode, word(back), word(texel), c);
                    for k in 0..3 {
                        let (b, f) = (back[k], f[k] as i32);
                        let got = match mode {
                            0 => (b >> 1) + f,
                            2 => b - f,
                            _ => b + f,
                        }
                        .clamp(0, 31);
                        assert_eq!(
                            got,
                            want >> (5 * k) & 31,
                            "mode {mode} texel {t} colour {c:#x} back {b} lane {k}"
                        );
                    }
                }
            }
        }
    }
}

/// PSX mode's size limit measures the packet's whole corners: a panel from row
/// `-94` to row `418` is `512` tall, which the PCSX-Redux limit draws, while the
/// projection's own fractions (`-94 + 0.2` to `418 + 0.9`) read past it.
#[test]
fn a_panel_on_the_size_limit_is_measured_in_whole_rows() {
    let module = parse_wgsl(&crate::shaders::compose_psx_shader(
        crate::shaders::VRAM_MESH_SHADER_SRC,
    ));
    let mut m = Machine::new(&module, Box::new(|_, _, _| [0; 4]));
    // Offsets from the screen's centre, Y up (`prim_sxy`'s frame).
    let at = |x: f32, y: f32| Val::f(&[x - 160.0, 120.0 - y]);
    let mut rejected = |rows: [f32; 2]| {
        let [t, b] = rows;
        let quad = vec![at(197.0, b), at(239.0, t), at(127.0, b), at(89.0, t)];
        match m.call(m.function("pcsx_quad_rejected"), quad) {
            Ok(Some(Val::B(v))) => v[0],
            other => panic!("{other:?}"),
        }
    };
    assert!(rejected([-93.8, 418.9]));
    assert!(!rejected([-94.0, 418.0]));
    assert!(rejected([-95.0, 418.0]));
    // ... and the limit reads those corners.
    let src = crate::shaders::compose_psx_shader(crate::shaders::VRAM_MESH_SHADER_SRC);
    assert!(src.contains("pcsx_quad_rejected(q0, q1, q2, packet_sxy("));
    assert!(src.contains("span_too_big(q0, q1, q2)"));
}

/// Abutting Gouraud quads under the PCSX-Redux instrument, each drawn as the
/// host draws a packet: its halves `(v0, v1, v2)` and `(v1, v3, v2)`, their
/// corners widened by `pcsx_edge_margin`, offering every pixel whose span
/// point (`x + 1` a hair short, the row itself) lies inside. The emulator
/// draws each quad as two triangle walks, so a semi-transparent pixel blends
/// once per walk that holds it. Kept by `pcsx_prim_covers`, the widened halves
/// draw each pixel exactly that many times, shared edges and diagonals alike,
/// though a half is sometimes offered a pixel only the other half's walk holds;
/// unwidened, pixels on the shared edges go undrawn. The record must name the
/// host's halves for this to hold, which a fan does not
/// (`legaia_engine_effects::object_effect::set_fan_triangles_apart`).
#[test]
fn abutting_quads_draw_each_pixel_once_per_walk() {
    let module = parse_wgsl(&crate::shaders::compose_psx_shader(
        crate::shaders::VRAM_MESH_SHADER_SRC,
    ));
    let mut m = Machine::new(&module, Box::new(|_, _, _| [0; 4]));
    type Quad = [(i32, i32); 4];
    // The outer crystal's rows at Freed's arm 4 (`0x8A`, engine tick `677`),
    // and a pair with long diagonals sharing a slanted edge.
    let mut pairs: Vec<Vec<Quad>> = vec![
        vec![
            [(147, 115), (147, 97), (118, 115), (118, 99)],
            [(147, 132), (147, 115), (118, 130), (118, 115)],
        ],
        vec![
            [(10, 10), (40, 12), (8, 30), (42, 33)],
            [(8, 30), (42, 33), (11, 52), (39, 49)],
        ],
    ];
    // And a spread of lone quads, convex and wound as their first half.
    let mut s = 0x6A09_u32;
    let mut r = |n: u32| {
        s = s.wrapping_mul(0x41C6_4E6D).wrapping_add(12345);
        ((s >> 16) % n) as i32
    };
    while pairs.len() < 40 {
        let q: Quad = [
            (r(8), r(8)),
            (20 + r(8), r(8)),
            (r(8), 20 + r(8)),
            (20 + r(8), 20 + r(8)),
        ];
        let turn = |a: (i32, i32), b: (i32, i32), c: (i32, i32)| {
            (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
        };
        if turn(q[0], q[1], q[2]) * turn(q[1], q[3], q[2]) > 0 {
            pairs.push(vec![q]);
        }
    }
    let lanes = |q: &Quad| {
        (
            Val::f(&q.map(|c| c.0 as f32)),
            Val::f(&q.map(|c| c.1 as f32)),
        )
    };
    let mut gaps = 0;
    for pair in pairs {
        let (x0, y0, x1, y1) = pair
            .iter()
            .flatten()
            .fold((i32::MAX, i32::MAX, i32::MIN, i32::MIN), |a, c| {
                (a.0.min(c.0), a.1.min(c.1), a.2.max(c.0), a.3.max(c.1))
            });
        let mut want = std::collections::HashMap::<(i32, i32), i32>::new();
        for q in &pair {
            for t in [[q[0], q[1], q[2]], [q[1], q[2], q[3]]] {
                for (y, l, r) in walk(t) {
                    for x in l..r {
                        *want.entry((x, y)).or_default() += 1;
                    }
                }
            }
        }
        let mut kept = std::collections::HashMap::<(i32, i32), i32>::new();
        let mut bare = std::collections::HashMap::<(i32, i32), i32>::new();
        for q in &pair {
            let (qx, qy) = lanes(q);
            let margin: Vec<(f32, f32)> = (0..4)
                .map(|k| {
                    let f = m.function("pcsx_edge_margin");
                    let o = m
                        .call(
                            f,
                            vec![qx.clone(), qy.clone(), Val::u(&[4]), Val::I(vec![k])],
                        )
                        .expect("no discard")
                        .expect("a margin");
                    (o.floats()[0], o.floats()[1])
                })
                .collect();
            for slots in [[0usize, 1, 2], [1, 3, 2]] {
                let corner = |k: usize, widened: bool| {
                    let (dx, dy) = if widened { margin[k] } else { (0.0, 0.0) };
                    (q[k].0 as f64 + dx as f64, q[k].1 as f64 + dy as f64)
                };
                for y in y0 - 2..=y1 + 2 {
                    for x in x0 - 2..=x1 + 2 {
                        let s = (x as f64 + 1.0 - 1.0 / 256.0, y as f64);
                        // `PCSX_SPAN_EPS`.
                        let weights = |widened: bool| {
                            let [a, b, c] = slots.map(|k| corner(k, widened));
                            let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
                            let w = |p: (f64, f64), q: (f64, f64)| {
                                ((q.0 - p.0) * (s.1 - p.1) - (q.1 - p.1) * (s.0 - p.0)) / area
                            };
                            [w(b, c), w(c, a), w(a, b)]
                        };
                        let inside = |w: [f64; 3]| w.iter().all(|&v| v >= 0.0);
                        let wide = weights(true);
                        if inside(weights(false)) {
                            *bare.entry((x, y)).or_default() += 1;
                        }
                        if !inside(wide) {
                            continue;
                        }
                        let p = Val::I(vec![x, y]);
                        let f = m.function("pcsx_prim_covers");
                        let either = m
                            .call(f, vec![qx.clone(), qy.clone(), Val::u(&[4]), p])
                            .expect("no discard");
                        if matches!(either, Some(Val::B(ref b)) if b[0]) {
                            *kept.entry((x, y)).or_default() += 1;
                        }
                    }
                }
            }
        }
        for y in y0 - 2..=y1 + 2 {
            for x in x0 - 2..=x1 + 2 {
                let w = want.get(&(x, y)).copied().unwrap_or(0);
                let k = kept.get(&(x, y)).copied().unwrap_or(0);
                assert_eq!(k, w, "{pair:?} pixel ({x}, {y})");
                gaps += i32::from(bare.get(&(x, y)).copied().unwrap_or(0) < w);
            }
        }
    }
    assert!(gaps > 0, "the unwidened halves miss nothing");
}

/// A fan's slice, its apex written twice (the ring builder `FUN_80028158`'s
/// ground shadow, `battle_item_target_gaza2_retail`'s packet
/// `(169,222) (169,222) (66,235) (72,222)` as the host lays it out). The
/// vertex stage widens a vertex by the margin of the first corner standing
/// where it stands (`quad_corner_slot`), so both copies of the apex must take
/// one margin: the corner's own, out along the edges to the corners that
/// stand elsewhere. Off by one copy, the apex stood a hair inside the slice's
/// top row and the host never offered that row's far half to the walk that
/// holds it: the shadow's edge rows went unsubtracted.
#[test]
fn a_fans_doubled_apex_widens_as_one_corner() {
    let module = parse_wgsl(&crate::shaders::compose_psx_shader(
        crate::shaders::VRAM_MESH_SHADER_SRC,
    ));
    let mut m = Machine::new(&module, Box::new(|_, _, _| [0; 4]));
    let q: [(i32, i32); 4] = [(169, 222), (169, 222), (66, 235), (72, 222)];
    let qx = Val::f(&q.map(|c| c.0 as f32));
    let qy = Val::f(&q.map(|c| c.1 as f32));
    let margin: Vec<(f64, f64)> = (0..4)
        .map(|k| {
            let f = m.function("pcsx_edge_margin");
            let o = m
                .call(
                    f,
                    vec![qx.clone(), qy.clone(), Val::u(&[4]), Val::I(vec![k])],
                )
                .expect("no discard")
                .expect("a margin");
            (f64::from(o.floats()[0]), f64::from(o.floats()[1]))
        })
        .collect();
    assert_eq!(margin[0], margin[1], "the apex's two copies");
    // The host's real half, `(v2, v1, v3)`, its corners widened as the vertex
    // stage widens them (each by its position's first corner), offers every
    // pixel of the walk's rows.
    let corner = |k: usize| {
        let first = (0..4).find(|&j| q[j] == q[k]).unwrap();
        (
            f64::from(q[k].0) + margin[first].0,
            f64::from(q[k].1) + margin[first].1,
        )
    };
    let [a, b, c] = [2usize, 1, 3].map(corner);
    let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    for (y, l, r) in walk([q[2], q[1], q[3]]) {
        for x in l..r {
            let s = (f64::from(x) + 1.0 - 1.0 / 256.0, f64::from(y));
            let w = |p: (f64, f64), q: (f64, f64)| {
                ((q.0 - p.0) * (s.1 - p.1) - (q.1 - p.1) * (s.0 - p.0)) / area
            };
            assert!(
                [w(b, c), w(c, a), w(a, b)].iter().all(|&v| v >= 0.0),
                "pixel ({x}, {y}) is the walk's and the host does not offer it"
            );
        }
    }
}

/// A sharp corner's two edges move out by the margin only when the corner
/// moves much further. The lone corner of an unfolded quad does (a ray's
/// tip: the host offers the pixels the stepped edge adds along it); a
/// triangle's, a folded quad's, a closed quad's and a cut's stay within half a
/// pixel.
#[test]
fn a_rays_lone_corner_widens_in_full() {
    let module = parse_wgsl(&crate::shaders::compose_psx_shader(
        crate::shaders::VRAM_MESH_SHADER_SRC,
    ));
    let mut m = Machine::new(&module, Box::new(|_, _, _| [0; 4]));
    let mut margin = |q: [(i32, i32); 4], n: u32, k: i32| -> (f64, f64) {
        let f = m.function("pcsx_edge_margin");
        let qx = Val::f(&q.map(|c| c.0 as f32));
        let qy = Val::f(&q.map(|c| c.1 as f32));
        let o = m
            .call(f, vec![qx, qy, Val::u(&[n]), Val::I(vec![k])])
            .expect("no discard")
            .expect("a margin");
        (f64::from(o.floats()[0]), f64::from(o.floats()[1]))
    };
    let len = |o: (f64, f64)| o.0.hypot(o.1);
    // How far `o` carries the line through `a` and `b` sideways.
    let sideways = |o: (f64, f64), a: (i32, i32), b: (i32, i32)| {
        let d = (f64::from(b.0 - a.0), f64::from(b.1 - a.1));
        ((d.0 * o.1 - d.1 * o.0) / d.0.hypot(d.1)).abs()
    };
    let ray = [(0, 0), (200, 1), (200, 0), (210, 1)];
    let tip = margin(ray, 4, 0);
    for edge in [ray[1], ray[2]] {
        let by = sideways(tip, ray[0], edge);
        assert!((by - 1.0 / 128.0).abs() < 1e-4, "edge to {edge:?}: {by}");
    }
    assert!(len(tip) > 2.0, "the tip moves {}", len(tip));
    // The same tip as a triangle's.
    assert!(len(margin(ray, 3, 0)) <= 0.5);
    // The ray closed to a triangle: its tip is two of the packet's corners.
    let closed = [ray[0], ray[0], ray[1], ray[2]];
    assert!((0..4).all(|k| len(margin(closed, 4, k)) <= 0.5));
    // The ray with its tip on the cut.
    let cut = [ray[1], ray[0], ray[3], ray[2]];
    assert!(len(margin(cut, 4, 1)) <= 0.5);
    // A folded quad: its halves lie on one side of the shared edge.
    let folded = [(82, 245), (23, 164), (71, 229), (16, 155)];
    assert!((0..4).all(|k| len(margin(folded, 4, k)) <= 0.5));
}

/// A battle packet's halves stand apart under the PCSX-Redux instrument
/// (`pcsx_half_corner`): each half with an area gets a host triangle that holds
/// every pixel its walk fills, whatever the packet's shape, and the corners the
/// fragment stage reads its varyings back at are the ones the vertex stage took.
/// The shapes are the ones a margin past the outline cannot cover: a ray closed
/// to a triangle whose tip is a ten thousandth of a radian wide (Orb's beams,
/// `s91` retail vsync 1377, pixel (134, 46)), a folded quad, a fan's doubled
/// apex and a triangle given as a quad.
#[test]
fn a_packets_halves_each_cover_their_own_walk() {
    let module = parse_wgsl(&crate::shaders::compose_psx_shader(
        crate::shaders::VRAM_MESH_SHADER_SRC,
    ));
    let mut m = Machine::new(&module, Box::new(|_, _, _| [0; 4]));
    let mut quads: Vec<[(i32, i32); 4]> = vec![
        [(133, -55), (137, 147), (133, -56), (137, 147)],
        [(204, 144), (425, -51), (205, 143), (419, -43)],
        [(191, 146), (185, 147), (219, 143), (207, 144)],
        [(169, 222), (169, 222), (66, 235), (72, 222)],
        [(317, 75), (324, 76), (304, 75), (311, 75)],
        [(10, 10), (60, 14), (20, 50), (10, 10)],
        [(10, 10), (60, 14), (20, 50), (20, 50)],
        [(10, 10), (60, 14), (10, 10), (20, 50)],
    ];
    let mut s = 0x51_u32;
    let mut r = |lo: i32, hi: i32| {
        s = s.wrapping_mul(0x41C6_4E6D).wrapping_add(12345);
        lo + ((s >> 16) as i32) % (hi - lo)
    };
    for _ in 0..60 {
        quads.push([0; 4].map(|_| (r(-40, 380), r(-60, 280))));
        let (x, y) = (r(0, 300), r(0, 200));
        quads.push([0; 4].map(|_| (x + r(0, 9), y + r(0, 9))));
    }
    let turn = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let mut pixels = 0;
    for q in quads {
        let qx = Val::f(&q.map(|c| c.0 as f32));
        let qy = Val::f(&q.map(|c| c.1 as f32));
        // A vertex takes the first corner standing where it stands.
        let at: Vec<(f64, f64)> = (0..4)
            .map(|k| {
                let slot = (0..4).find(|&j| q[j] == q[k]).unwrap() as i32;
                let mut corner = |k: i32| {
                    let f = m.function("pcsx_half_corner");
                    let o = m
                        .call(f, vec![qx.clone(), qy.clone(), Val::I(vec![k])])
                        .expect("no discard")
                        .expect("a corner");
                    (f64::from(o.floats()[0]), f64::from(o.floats()[1]))
                };
                let by_slot = corner(slot);
                assert_eq!(by_slot, corner(k as i32), "{q:?} corner {k}");
                by_slot
            })
            .collect();
        let p = q.map(|c| (f64::from(c.0), f64::from(c.1)));
        let packet = match turn(p[0], p[1], p[2]) {
            0.0 => turn(p[1], p[3], p[2]),
            t => t,
        };
        for (second, walked, host) in [
            (false, [q[0], q[1], q[2]], [at[0], at[1], at[2]]),
            (true, [q[1], q[2], q[3]], [at[1], at[3], at[2]]),
        ] {
            let area = turn(host[0], host[1], host[2]);
            for (y, l, r) in walk(walked) {
                if !(0..240).contains(&y) {
                    continue;
                }
                for x in l.max(0)..r.min(320) {
                    pixels += 1;
                    let s = (f64::from(x) + 1.0 - 1.0 / 256.0, f64::from(y));
                    let e = [
                        turn(host[0], host[1], s),
                        turn(host[1], host[2], s),
                        turn(host[2], host[0], s),
                    ];
                    assert!(
                        e.iter().all(|v| v * area.signum() > 0.0),
                        "{q:?} second {second}: ({x}, {y}) is not offered"
                    );
                }
            }
            // A quad whose last corner is its first draws one triangle twice, a
            // fold whose facing no draw asks for.
            if area != 0.0 && q[0] != q[3] {
                assert_eq!(
                    area > 0.0,
                    (packet > 0.0) != second,
                    "{q:?} second {second}"
                );
            }
        }
    }
    assert!(pixels > 10_000);
}

/// A flat quad with a corner on the chord its outline is told apart by. The
/// emulator tests the side in 16.16 with the quotient truncated, so such a
/// corner opens a chain of its own or not by which way the edge leans. The
/// texels are what the emulator's own `drawPoly4TEx4` samples
/// (`scripts/pcsx-redux/ot-soft/quad-probe.cpp`, `FLAT=1`).
#[test]
fn a_flat_quads_corner_on_the_chord_takes_the_emulators_side() {
    let module = parse_wgsl(&crate::shaders::compose_psx_shader(
        crate::shaders::VRAM_MESH_SHADER_SRC,
    ));
    let mut m = Machine::new(&module, Box::new(|_, _, _| [0; 4]));
    type Texels = &'static [[i32; 4]];
    let quads: [([[i32; 4]; 4], Texels); 2] = [
        (
            [
                [139, 111, 83, 14],
                [137, 110, 88, 10],
                [143, 113, 70, 18],
                [142, 110, 69, 12],
            ],
            &[
                [137, 110, 88, 10],
                [138, 110, 84, 10],
                [139, 110, 80, 10],
                [140, 110, 76, 11],
                [141, 110, 72, 11],
                [139, 111, 82, 12],
                [140, 111, 77, 13],
                [141, 111, 73, 13],
                [141, 112, 76, 15],
            ],
        ),
        (
            [
                [63, 92, 77, 5],
                [64, 91, 74, 5],
                [57, 96, 94, 10],
                [59, 96, 88, 10],
            ],
            &[
                [62, 92, 78, 6],
                [61, 93, 82, 7],
                [59, 94, 86, 8],
                [60, 94, 84, 8],
                [58, 95, 90, 9],
                [59, 95, 87, 9],
            ],
        ),
    ];
    for (q, texels) in quads {
        let lane = |k: usize| Val::f(&q.map(|c| c[k] as f32));
        let mut drawn = Vec::new();
        for y in 88..116 {
            for x in 50..150 {
                let p = Val::f(&[x as f32, y as f32]);
                let f = m.function("quad_walk_covers");
                let covers = m.call(f, vec![p.clone(), lane(0), lane(1)]);
                if !matches!(covers, Ok(Some(Val::B(b))) if b[0]) {
                    continue;
                }
                let f = m.function("quad_walk_uv");
                let uv = m
                    .call(f, vec![p, lane(0), lane(1), lane(2), lane(3)])
                    .expect("no discard")
                    .expect("a texel");
                drawn.push([x, y, uv.floats()[0] as i32, uv.floats()[1] as i32]);
            }
        }
        assert_eq!(drawn, texels, "{q:?}");
    }
}

/// A ground tile with two corners on the ends of the GTE's range, 1955 pixels
/// wide: its span in 16.16 takes 27 bits, and the gradient's quotient has to
/// carry a remainder of that size. The texels are the emulator's own
/// (`quad-probe 0 -932 217 224 224 697 233 255 224 182 126 224 255 ..`).
#[test]
fn a_tile_across_the_whole_screen_range_steps_its_texels_as_the_emulator() {
    let module = parse_wgsl(&crate::shaders::compose_psx_shader(
        crate::shaders::VRAM_MESH_SHADER_SRC,
    ));
    let mut m = Machine::new(&module, Box::new(|_, _, _| [0; 4]));
    let tile = [
        [-932, 217, 224, 224],
        [697, 233, 255, 224],
        [182, 126, 224, 255],
    ];
    let lane = |k: usize| Val::I(tile.iter().map(|c| c[k]).collect());
    for (x, y, u, v) in [
        (194, 130, 225, 253),
        (180, 131, 225, 253),
        (100, 150, 227, 247),
        (20, 215, 239, 227),
    ] {
        let mut at = |k: usize| {
            let f = m.function("pcsx_interp");
            let t = Val::Struct(vec![lane(0), lane(1)]);
            let args = vec![t, lane(k), Val::I(vec![x, y]), Val::B(vec![false])];
            match m.call(f, args).expect("no discard") {
                Some(Val::I(i)) => i[0] & 255,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!((at(2), at(3)), (u, v), "({x}, {y})");
    }
}

/// Every pixel the emulator's walk fills of a lone triangle is offered by the
/// host's widened one, wound as the packet is: a hair-thin one a column wide
/// among them, a shard of Neo Star Slash's crystals seen edge-on.
#[test]
fn a_triangles_margin_offers_its_whole_walk() {
    let module = parse_wgsl(&crate::shaders::compose_psx_shader(
        crate::shaders::VRAM_MESH_SHADER_SRC,
    ));
    let mut m = Machine::new(&module, Box::new(|_, _, _| [0; 4]));
    let mut tris: Vec<Tri> = vec![
        [(258, 119), (258, 139), (257, 118)],
        [(257, 118), (256, 108), (258, 119)],
        [(258, 139), (255, 119), (257, 118)],
        [(263, 108), (263, 140), (262, 107)],
        [(64, 142), (63, 109), (67, 142)],
        [(53, 99), (52, 142), (52, 141)],
    ];
    let mut s = 0x91_u32;
    let mut r = |lo: i32, hi: i32| {
        s = s.wrapping_mul(0x41C6_4E6D).wrapping_add(12345);
        lo + ((s >> 16) as i32) % (hi - lo)
    };
    for _ in 0..200 {
        let (x, y) = (r(0, 300), r(0, 180));
        tris.push([0; 3].map(|_| (x + r(0, 4), y + r(0, 45))));
    }
    let turn = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let mut short = Vec::new();
    for t in tris {
        let lane = |k: fn(&(i32, i32)) -> i32| {
            Val::f(&[
                k(&t[0]) as f32,
                k(&t[1]) as f32,
                k(&t[2]) as f32,
                k(&t[2]) as f32,
            ])
        };
        let (qx, qy) = (lane(|c| c.0), lane(|c| c.1));
        let at: Vec<(f64, f64)> = (0..3)
            .map(|k| {
                let f = m.function("pcsx_edge_margin");
                let o = m
                    .call(
                        f,
                        vec![qx.clone(), qy.clone(), Val::u(&[3]), Val::I(vec![k])],
                    )
                    .expect("no discard")
                    .expect("a margin");
                let c = t[k as usize];
                (
                    f64::from(c.0) + f64::from(o.floats()[0]),
                    f64::from(c.1) + f64::from(o.floats()[1]),
                )
            })
            .collect();
        let p = t.map(|c| (f64::from(c.0), f64::from(c.1)));
        let (area, own) = (turn(at[0], at[1], at[2]), turn(p[0], p[1], p[2]));
        if own != 0.0 {
            assert_eq!(area > 0.0, own > 0.0, "{t:?}");
        }
        for (y, l, r) in walk(t) {
            for x in l.max(0)..r {
                let s = (f64::from(x) + 1.0 - 1.0 / 256.0, f64::from(y));
                let e = [
                    turn(at[0], at[1], s),
                    turn(at[1], at[2], s),
                    turn(at[2], at[0], s),
                ];
                if !e.iter().all(|v| v * area.signum() > 0.0) {
                    short.push((t, x, y));
                }
            }
        }
    }
    assert!(
        short.is_empty(),
        "{} pixels not offered: {:?}",
        short.len(),
        &short[..short.len().min(12)]
    );
}

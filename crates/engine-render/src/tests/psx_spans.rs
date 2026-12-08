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

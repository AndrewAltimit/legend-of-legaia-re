//! Temporal-AA parity: the native resolve's helpers
//! (`renderer::temporal_aa::TAA_SHADER_SRC`: `taa_resolve`, `taa_motion`)
//! against the play page's GLSL transcription (`TAA_COMMON_GLSL` inside
//! `FS_RESOLVE` in `site/js/webgl-taa.js`), both evaluated through
//! `shader_eval`, and the native motion against the CPU mirror
//! (`legaia_render_kernels::temporal_aa::motion`).
//!
//! The textures are analytic mocks. The page's rows run bottom-up, so its
//! mocks hand back the texel the native mock returns for the flipped row:
//! the comparison covers the flip as well as the arithmetic - the current
//! pixel at the shown size, the Gaussian upsampling gather below it, the
//! YCoCg variance clip, the Catmull-Rom history fetch, the
//! motion-weighted blend and the reset path.

use super::page_glsl::{es300_to_450, js_consts, parse_glsl, parse_wgsl, site_js, template};
use super::shader_eval::{Machine, Val};
use glam::{Mat4, Vec3, Vec4};
use legaia_render_kernels::temporal_aa as ktaa;

const W: f32 = 64.0;
const H: f32 = 48.0;

/// The current frame's colour at a top-down texel.
fn color(x: i32, y: i32) -> [f32; 4] {
    let (u, v) = (x as f32 / W, y as f32 / H);
    let edge = if (u * 3.0 + v * 2.0).fract() < 0.5 {
        0.8
    } else {
        0.1
    };
    [
        edge,
        0.5 + 0.4 * (u * 9.0 + v * 4.0).sin(),
        0.5 + 0.4 * (u * 5.0 - v * 7.0).cos(),
        1.0,
    ]
}

/// The band the G-buffer holds past each side of the picture.
const BAND: i32 = 2;

/// The G-buffer's linear depth at a texel, its band included: it varies over
/// the frame, and some texels hold no surface.
fn depth(x: i32, y: i32) -> f32 {
    let (x, y) = (x - BAND, y - BAND);
    if (x + 2 * y) % 7 == 0 {
        0.0
    } else {
        300.0 + (x * 3 + y) as f32
    }
}

/// The history at a top-down UV.
fn history(uv: [f32; 2]) -> [f32; 4] {
    [
        0.5 + 0.45 * (uv[0] * 11.0).sin(),
        0.5 + 0.45 * (uv[1] * 13.0 + 1.0).cos(),
        0.3 + 0.2 * (uv[0] * 4.0 + uv[1] * 6.0).sin(),
        1.0,
    ]
}

fn camera(eye: Vec3, at: Vec3) -> Mat4 {
    let f = (at - eye).normalize();
    let s = f.cross(Vec3::Y).normalize();
    let u = s.cross(f);
    let view = Mat4::from_cols(
        Vec4::new(s.x, u.x, -f.x, 0.0),
        Vec4::new(s.y, u.y, -f.y, 0.0),
        Vec4::new(s.z, u.z, -f.z, 0.0),
        Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    );
    let k = 1.0 / 0.45f32.tan();
    let proj = Mat4::from_cols(
        Vec4::new(k * 0.75, 0.0, 0.0, 0.0),
        Vec4::new(0.0, k, 0.0, 0.0),
        Vec4::new(0.0, 0.0, -1.0, -1.0),
        Vec4::new(0.0, 0.0, -2.0, 0.0),
    );
    proj * view
}

fn mat(m: Mat4) -> Val {
    Val::Arr(m.to_cols_array_2d().iter().map(|c| Val::f(c)).collect())
}

struct Frame {
    jitter: [f32; 4],
    /// `hist.z`: `1` at the shown size (the current pixel alone), below it
    /// the upsampling gather.
    ratio: f32,
    cur_inv: Mat4,
    prev_vp: Mat4,
}

fn frames() -> Vec<Frame> {
    let a = camera(Vec3::new(0.0, 200.0, 500.0), Vec3::ZERO);
    let b = camera(Vec3::new(12.0, 200.0, 490.0), Vec3::new(10.0, 0.0, 0.0));
    let inv = ktaa::reproject_basis(b).unwrap();
    vec![
        Frame {
            jitter: [0.25, -0.17, 1.0, 1.0],
            ratio: 1.0,
            cur_inv: inv,
            prev_vp: a,
        },
        Frame {
            jitter: [-0.38, 0.29, 1.0, 1.0],
            ratio: 1.0,
            cur_inv: inv,
            prev_vp: a,
        },
        // The upsampling gather (the ratio gates it; the rects stay put so
        // the page's row flip reads the same texels).
        Frame {
            jitter: [-0.38, 0.29, 1.0, 1.0],
            ratio: 0.75,
            cur_inv: inv,
            prev_vp: a,
        },
        // A camera that stands still: no depth read, the history on its pixel.
        Frame {
            jitter: [-0.21, 0.33, 1.0, 0.0],
            ratio: 0.75,
            cur_inv: inv,
            prev_vp: a,
        },
        Frame {
            jitter: [0.1, 0.4, 0.0, 0.0],
            ratio: 0.75,
            cur_inv: inv,
            prev_vp: a,
        },
        // A reset frame: the current gather alone.
        Frame {
            jitter: [0.1, 0.4, 0.0, 0.0],
            ratio: 1.0,
            cur_inv: inv,
            prev_vp: a,
        },
    ]
}

fn stage(m: &mut Machine<'_>, prefix: &str, f: &Frame) {
    let name = |n: &str| format!("{prefix}{n}");
    m.set_uniform(&name("in_rect"), Val::f(&[0.0, 0.0, W, H]));
    m.set_uniform(&name("out_rect"), Val::f(&[0.0, 0.0, W, H]));
    m.set_uniform(&name("jitter"), Val::f(&f.jitter));
    m.set_uniform(&name("params"), Val::f(&ktaa::resolve_params()));
    m.set_uniform(
        &name("hist"),
        Val::f(&[1.0 / W, 1.0 / H, f.ratio, BAND as f32]),
    );
    m.set_uniform(&name("cur_inv"), mat(f.cur_inv));
    m.set_uniform(&name("prev_vp"), mat(f.prev_vp));
}

fn page_module_src() -> String {
    let consts = js_consts(&site_js("webgl-taa.js"));
    es300_to_450(&template(&consts, "FS_RESOLVE"))
}

fn outputs(page_src: &str) -> (usize, Vec<String>) {
    let native = parse_wgsl(crate::renderer::TAA_SHADER_SRC);
    let page = parse_glsl(page_src, naga::ShaderStage::Fragment);
    let no_u = || -> Box<super::shader_eval::ImageFetch> {
        Box::new(|name, _, _| panic!("uint fetch from {name}"))
    };
    let mut mn = Machine::new(&native, no_u());
    mn.fetch_f = Some(Box::new(|name, x, y| match name {
        "t_color" => color(x, y),
        "t_aux" => [depth(x, y), 0.0, 0.0, 0.0],
        other => panic!("native fetch from {other}"),
    }));
    mn.sample = Some(Box::new(|name, uv, _, _| {
        assert_eq!(name, "t_hist");
        history(uv)
    }));
    let mut mp = Machine::new(&page, no_u());
    let flip = |y: i32| H as i32 - 1 - y;
    mp.fetch_f = Some(Box::new(move |name, x, y| match name {
        "u_color" => color(x, flip(y)),
        "u_aux" => [0.0, 0.0, 0.0, depth(x, flip(y - BAND) + BAND)],
        other => panic!("page fetch from {other}"),
    }));
    mp.sample = Some(Box::new(|name, uv, _, _| {
        assert_eq!(name, "u_hist_tex");
        history([uv[0], 1.0 - uv[1]])
    }));
    let (mut n, mut diffs) = (0, Vec::new());
    for f in frames() {
        stage(&mut mn, "", &f);
        stage(&mut mp, "u_", &f);
        for i in 0..16 {
            for j in 0..12 {
                let o = [(i as f32 * 4.0) + 0.5, (j as f32 * 4.0) + 0.5];
                let fa = mn.function("taa_resolve");
                let a = mn.call(fa, vec![Val::f(&o)]).unwrap().unwrap();
                let fb = mp.function("taa_resolve");
                let b = mp.call(fb, vec![Val::f(&o)]).unwrap().unwrap();
                n += 1;
                let (a, b) = (a.floats().to_vec(), b.floats().to_vec());
                if a.iter().zip(&b).any(|(x, y)| (x - y).abs() > 1e-4) {
                    diffs.push(format!(
                        "resolve {:?} o {o:?}\n  native {a:?}\n  page   {b:?}",
                        f.jitter
                    ));
                }
            }
        }
        for (c, w) in [
            ([10.5, 7.5], 350.0),
            ([40.5, 30.5], 900.0),
            ([3.5, 44.5], 0.0),
        ] {
            let fa = mn.function("taa_motion");
            let a = mn
                .call(fa, vec![Val::f(&c), Val::f(&[w])])
                .unwrap()
                .unwrap();
            let fb = mp.function("taa_motion");
            let b = mp
                .call(fb, vec![Val::f(&c), Val::f(&[w])])
                .unwrap()
                .unwrap();
            n += 1;
            let (a, b) = (a.floats().to_vec(), b.floats().to_vec());
            if a.iter().zip(&b).any(|(x, y)| (x - y).abs() > 1e-5) {
                diffs.push(format!(
                    "motion {c:?} w {w}\n  native {a:?}\n  page   {b:?}"
                ));
            }
        }
    }
    (n, diffs)
}

#[test]
fn the_temporal_resolve_matches_on_both_hosts() {
    let (n, diffs) = outputs(&page_module_src());
    for d in diffs.iter().take(8) {
        eprintln!("{d}");
    }
    assert!(
        diffs.is_empty(),
        "{} of {n} TAA evaluations differ",
        diffs.len()
    );
}

/// The native motion against the CPU mirror the page's packet is built on.
#[test]
fn the_native_motion_matches_the_kernel() {
    let native = parse_wgsl(crate::renderer::TAA_SHADER_SRC);
    let mut m = Machine::new(&native, Box::new(|_, _, _| [0; 4]));
    for f in frames().into_iter().filter(|f| f.jitter[3] > 0.5) {
        stage(&mut m, "", &f);
        for (c, w) in [([10.5, 7.5], 350.0f32), ([40.5, 30.5], 900.0)] {
            let fa = m.function("taa_motion");
            let got = m.call(fa, vec![Val::f(&c), Val::f(&[w])]).unwrap().unwrap();
            let cur_uv = [(c[0] - f.jitter[0]) / W, (c[1] - f.jitter[1]) / H];
            let want = ktaa::motion(f.cur_inv, f.prev_vp, cur_uv, w);
            let g = got.floats();
            assert!(
                (g[0] - want[0]).abs() < 1e-5 && (g[1] - want[1]).abs() < 1e-5,
                "{g:?} vs {want:?}"
            );
            assert!(want[0].abs() > 1e-4, "not vacuous: the camera moved");
        }
    }
}

/// A one-term change to the page's clip width or its blend is caught.
#[test]
fn a_changed_page_resolve_is_caught() {
    for (from, to) in [
        ("vec3 ext = 0.5 * (hi - lo)", "vec3 ext = 0.6 * (hi - lo)"),
        ("float wt = exp(-2.29 * d2);", "float wt = exp(-2.0 * d2);"),
        ("1.0 - uv.y), 0.0).rgb", "uv.y), 0.0).rgb"),
        ("bool up = u_hist.z < 0.999;", "bool up = u_hist.z < 2.0;"),
        ("+ ivec2(int(u_hist.w))", "+ ivec2(0)"),
    ] {
        let src = page_module_src();
        assert!(src.contains(from), "{from}");
        let (_, diffs) = outputs(&src.replacen(from, to, 1));
        assert!(!diffs.is_empty(), "`{from}` -> `{to}` went unnoticed");
    }
}

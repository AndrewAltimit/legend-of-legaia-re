//! Display-filter parity: the native filter pass's fragment stage
//! (`renderer::display_filter::DISPLAY_FILTER_SHADER_SRC`, `fs_main`)
//! against the play page's GLSL transcription (`FS_FILTER` in
//! `site/js/webgl-display-filter.js`), both evaluated through
//! `shader_eval` over the engine's own uniform blocks
//! (`legaia_render_kernels::display_filter::FilterUniforms`).
//!
//! The sampled texture is an analytic mock (each host samples the same
//! function of its UV), so filtering is not what is compared - the shader
//! arithmetic is: the sharp-bilinear coordinate, the 15-bit scanout, the
//! beam profile and its two-line sum, the curvature, the rounded corners,
//! the grille, the glow, the vignette and the LCD grid.

use super::page_glsl::{es300_to_450, js_consts, parse_glsl, parse_wgsl, site_js, template};
use super::shader_eval::{Machine, Val};
use legaia_engine_camera::display_filter::DisplayFilter;
use legaia_render_kernels::display_filter::FilterUniforms;

/// The analytic colour both hosts sample: three phase-shifted waves over
/// `0..1`, steep enough that neighbouring lines differ.
fn tex(uv: [f32; 2]) -> [f32; 4] {
    let [u, v] = uv;
    [
        0.5 + 0.5 * (u * 37.0 + v * 13.0).sin(),
        0.5 + 0.5 * (u * 23.0 - v * 41.0 + 1.0).sin(),
        0.5 + 0.5 * (u * 51.0 + v * 7.0).cos(),
        1.0,
    ]
}

fn page_fragment() -> String {
    let consts = js_consts(&site_js("webgl-display-filter.js"));
    es300_to_450(&template(&consts, "FS_FILTER"))
}

/// The cases: every filter over a PSX-mode native frame (the line grid,
/// read out at 15 bits) and over a full-resolution widescreen frame.
fn cases() -> Vec<(DisplayFilter, FilterUniforms)> {
    let mut out = Vec::new();
    for f in DisplayFilter::ALL.into_iter().skip(1) {
        out.push((
            f,
            FilterUniforms::for_frame(f, (320, 240), (1440.0, 1080.0), true),
        ));
        out.push((
            f,
            FilterUniforms::for_frame(f, (1920, 1080), (1920.0, 1080.0), false),
        ));
    }
    out
}

fn uvs() -> Vec<[f32; 2]> {
    let mut out = Vec::new();
    for i in 0..11 {
        for j in 0..13 {
            out.push([(i as f32 + 0.37) / 11.0, (j as f32 + 0.61) / 13.0]);
        }
    }
    // The corners, where the curvature and the rounded edge act.
    out.extend([[0.002, 0.003], [0.997, 0.004], [0.01, 0.99], [0.995, 0.996]]);
    // Along the diagonal into the top-left corner's rounding.
    out.extend((0..16).map(|k| {
        let t = 0.01 + k as f32 * 0.003;
        [t, t]
    }));
    out
}

type Out = [f32; 4];

fn run_native(m: &mut Machine<'_>, u: &FilterUniforms, uv: [f32; 2]) -> Out {
    m.set_uniform("src", Val::f(&u.src));
    m.set_uniform("outp", Val::f(&u.out));
    m.set_uniform("mode", Val::f(&u.mode));
    m.set_uniform("look", Val::f(&u.look));
    let main = m.function("fs_main");
    let ty = main.arguments[0].ty;
    let names = m.struct_member_names(ty);
    let arg = Val::Struct(
        names
            .iter()
            .map(|n| match n.as_str() {
                "pos" => Val::f(&[uv[0] * u.out[0], uv[1] * u.out[1], 0.0, 1.0]),
                "uv" => Val::f(&uv),
                other => panic!("unstaged filter input {other}"),
            })
            .collect(),
    );
    let out = m
        .call(main, vec![arg])
        .expect("no discard")
        .expect("colour");
    let o = out.floats();
    [o[0], o[1], o[2], o[3]]
}

fn run_page(m: &mut Machine<'_>, u: &FilterUniforms, uv: [f32; 2]) -> Out {
    m.set_uniform("u_src", Val::f(&u.src));
    m.set_uniform("u_out", Val::f(&u.out));
    m.set_uniform("u_mode", Val::f(&u.mode));
    m.set_uniform("u_look", Val::f(&u.look));
    m.set_global("v_uv", Val::f(&uv));
    let main = m.function("main");
    m.call(main, Vec::new()).expect("no discard");
    let o = m.global("o_color").floats();
    [o[0], o[1], o[2], o[3]]
}

/// `(fragments compared, differing descriptions, fragments that differ from
/// the plain sample)`.
fn compare(page_src: &str) -> (usize, Vec<String>, usize) {
    let native = parse_wgsl(crate::renderer::DISPLAY_FILTER_SHADER_SRC);
    let no_u = || -> Box<super::shader_eval::ImageFetch> {
        Box::new(|name, _, _| panic!("uint fetch from {name}"))
    };
    let mut mn = Machine::new(&native, no_u());
    mn.sample = Some(Box::new(|name, uv, _, _| {
        assert_eq!(name, "t_src");
        tex(uv)
    }));
    let module = parse_glsl(page_src, naga::ShaderStage::Fragment);
    let mut mp = Machine::new(&module, no_u());
    mp.sample = Some(Box::new(|name, uv, _, _| {
        assert_eq!(name, "u_tex");
        tex(uv)
    }));
    let (mut n, mut diffs, mut shaped) = (0, Vec::new(), 0);
    for (f, u) in cases() {
        for uv in uvs() {
            let a = run_native(&mut mn, &u, uv);
            let b = run_page(&mut mp, &u, uv);
            n += 1;
            let plain = tex(uv);
            if a[..3].iter().zip(&plain).any(|(x, y)| (x - y).abs() > 1e-2) {
                shaped += 1;
            }
            if a.iter().zip(&b).any(|(x, y)| (x - y).abs() > 1e-5) {
                diffs.push(format!(
                    "{f:?} {:?} uv {uv:?}\n  native {a:?}\n  page   {b:?}",
                    u.src
                ));
            }
        }
    }
    (n, diffs, shaped)
}

#[test]
fn the_display_filter_shades_identically_on_both_hosts() {
    let (n, diffs, shaped) = compare(&page_fragment());
    for d in diffs.iter().take(8) {
        eprintln!("{d}");
    }
    assert!(
        diffs.is_empty(),
        "{} of {n} display-filter fragments differ between the two hosts",
        diffs.len()
    );
    // Not vacuous: most fragments are changed by the filter.
    assert!(shaped * 2 >= n, "{shaped} of {n} fragments filtered");
}

/// A one-term change to the page's beam and to its grille is caught.
#[test]
fn a_changed_page_filter_law_is_caught() {
    let page = page_fragment();
    for (from, to) in [
        ("vec3(0.36)", "vec3(0.37)"),
        ("1.0 + 2.0 * m", "1.0 + 1.9 * m"),
        ("0.03 * size.y", "0.04 * size.y"),
    ] {
        assert!(page.contains(from), "{from}");
        let (_, diffs, _) = compare(&page.replacen(from, to, 1));
        assert!(!diffs.is_empty(), "`{from}` -> `{to}` went unnoticed");
    }
}

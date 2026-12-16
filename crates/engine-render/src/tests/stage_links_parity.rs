//! Battle effects over the stage in a clean frame: the native rule
//! (`renderer/stage_links.rs`) against the play page's (`stage_key`,
//! `stageLink` and `stage_fx_w` in `site/js/webgl-shaders.js`), both evaluated
//! through `shader_eval`, over an effect primitive and a stage surface whose
//! answer is known.
//!
//! The hosts key depth differently (reversed-Z on wgpu, the view depth `w`
//! under a log on the page), so a key and a result are compared as the `w`
//! each stands for.

use super::page_glsl::{es300_to_450, js_consts, parse_glsl, parse_wgsl, site_js, template};
use super::shader_eval::{Machine, Val, by_name};
use std::collections::HashMap;

const W: f32 = 320.0;
const H: f32 = 240.0;
const NEAR: f32 = 4.0;

/// The clip matrix of a camera at the origin looking down `+z`, `y` down (the
/// battle's raw space): `x` and `y` scaled by two, `w = z`, reversed `z`.
fn mvp() -> [f32; 16] {
    glam::Mat4::from_cols_array(&[
        2.0, 0.0, 0.0, 0.0, //
        0.0, -2.0, 0.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, //
        0.0, 0.0, NEAR, 0.0,
    ])
    .to_cols_array()
}

fn mat(m: &[f32; 16]) -> Val {
    Val::Arr((0..4).map(|c| Val::f(&m[c * 4..c * 4 + 4])).collect())
}

fn clip(p: [f32; 3]) -> [f32; 3] {
    [2.0 * p[0], -2.0 * p[1], p[2]]
}

/// A stage surface: the plane `n . p = d`, and the depth its primitive links
/// at.
#[derive(Clone, Copy, Debug)]
struct Stage {
    n: [f32; 3],
    d: f32,
    link: f32,
}

#[derive(Clone, Copy, Debug)]
struct Case {
    what: &'static str,
    stage: Stage,
    /// The effect quad's corners, `[a, b, c, d]`.
    quad: [[f32; 3]; 4],
    /// The corners' weights at the fragment.
    at: [f32; 4],
    far_corner: bool,
    /// Whether the effect paints over the surface there.
    over: bool,
}

/// The floor under a camera `400` above it.
const FLOOR: Stage = Stage {
    n: [0.0, 1.0, 0.0],
    d: 400.0,
    link: 2000.0,
};
/// A wall across the view, and one running along it.
const WALL: Stage = Stage {
    n: [0.0, 0.0, 1.0],
    d: 1000.0,
    link: 2000.0,
};
const SIDE_WALL: Stage = Stage {
    n: [1.0, 0.0, -0.1],
    d: 100.0,
    link: 5000.0,
};

/// A quad lying `y` deep, `z0..z1` away, `x` from `-100` to `100`.
fn lying(y: f32, z0: f32, z1: f32) -> [[f32; 3]; 4] {
    [
        [-100.0, y, z0],
        [100.0, y, z0],
        [-100.0, y, z1],
        [100.0, y, z1],
    ]
}

/// An upright quad at depth `z`, `x0..x1` across.
fn upright(z: f32, x0: f32, x1: f32) -> [[f32; 3]; 4] {
    [[x0, -50.0, z], [x1, -50.0, z], [x0, 50.0, z], [x1, 50.0, z]]
}

fn cases() -> Vec<Case> {
    let mid = [0.25; 4];
    let case = |what, stage, quad, at, over| Case {
        what,
        stage,
        quad,
        at,
        far_corner: false,
        over,
    };
    vec![
        case(
            "a ring a little under the floor",
            FLOOR,
            lying(404.0, 1400.0, 1800.0),
            mid,
            true,
        ),
        case(
            "the same ring over the floor",
            FLOOR,
            lying(396.0, 1400.0, 1800.0),
            mid,
            false,
        ),
        case(
            "a ring under a floor panel retail links nearer",
            Stage {
                link: 1500.0,
                ..FLOOR
            },
            lying(404.0, 1400.0, 1800.0),
            mid,
            false,
        ),
        Case {
            far_corner: true,
            ..case(
                "a far-corner ring past the panel's mean",
                Stage {
                    link: 1700.0,
                    ..FLOOR
                },
                lying(404.0, 1400.0, 1800.0),
                mid,
                false,
            )
        },
        case(
            "a sprite wholly behind a wall",
            WALL,
            upright(1300.0, -50.0, 50.0),
            mid,
            false,
        ),
        case(
            "a beam through the wall, its far half",
            WALL,
            [
                [-20.0, 0.0, 800.0],
                [20.0, 0.0, 800.0],
                [-20.0, 10.0, 1400.0],
                [20.0, 10.0, 1400.0],
            ],
            [0.1, 0.1, 0.4, 0.4],
            true,
        ),
        // The wall runs away beside it: the sprite's nearest corner is nearer
        // than the wall's surface under this pixel, and still behind the wall.
        case(
            "a sprite behind a side wall",
            SIDE_WALL,
            upright(1500.0, 260.0, 900.0),
            [0.05, 0.45, 0.05, 0.45],
            false,
        ),
    ]
}

/// The surface under the fragment: its point, and two points a pixel away.
fn stage_points(s: &Stage, ndc: [f32; 2]) -> [[f32; 3]; 3] {
    let hit = |x: f32, y: f32| {
        // The ray through the pixel, at unit depth.
        let r = [x / 2.0, -y / 2.0, 1.0];
        let t = s.d / (s.n[0] * r[0] + s.n[1] * r[1] + s.n[2] * r[2]);
        r.map(|v| v * t)
    };
    [
        hit(ndc[0], ndc[1]),
        hit(ndc[0] + 2.0 / W, ndc[1]),
        hit(ndc[0], ndc[1] + 2.0 / H),
    ]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

/// The arguments `stage_key` takes on either host, up to its depths.
fn key_args(pts: &[[f32; 3]; 3]) -> Vec<Val> {
    let c = pts.map(clip);
    let down = [0.0, -2.0, 0.0];
    [
        c[0],
        sub(c[1], c[0]),
        sub(c[2], c[0]),
        sub(pts[1], pts[0]),
        sub(pts[2], pts[0]),
        down,
    ]
    .iter()
    .map(|v| Val::f(v))
    .collect()
}

/// The depth each host gives the fragment, as a `w`, native first.
fn run(page_src: &str, c: &Case) -> [f32; 2] {
    // The fragment: the quad's point under `at`, and its pixel.
    let p: [f32; 3] = std::array::from_fn(|k| (0..4).map(|i| c.quad[i][k] * c.at[i]).sum());
    let q = clip(p);
    let ndc = [q[0] / q[2], q[1] / q[2]];
    let px = [(ndc[0] * 0.5 + 0.5) * W, (0.5 - ndc[1] * 0.5) * H];
    let pts = stage_points(&c.stage, ndc);
    let own_w = p[2];
    let no_u = || -> Box<super::shader_eval::ImageFetch> {
        Box::new(|name, _, _| panic!("uint fetch from {name}"))
    };
    let corner = |i: usize| Val::f(&c.quad[i]);
    let c0 = Val::f(&[c.quad[0][0], c.quad[0][1], c.quad[0][2], 4.0]);
    let lanes = |k: usize| Val::f(&std::array::from_fn::<f32, 4, _>(|i| clip(c.quad[i])[k]));

    let native_w = {
        let key_src = crate::renderer::stage_key_vram_source();
        let key = parse_wgsl(&key_src);
        let mut mk = Machine::new(&key, no_u());
        let mut args = key_args(&pts);
        args.extend([Val::f(&[NEAR / pts[0][2]]), Val::f(&[NEAR / c.stage.link])]);
        let f = mk.function("stage_key");
        let word = mk.call(f, args).unwrap().unwrap().floats().to_vec();
        let word: [f32; 4] = word.try_into().unwrap();

        let fx_src = crate::renderer::stage_fx_source();
        let fx = parse_wgsl(&fx_src);
        let mut m = Machine::new(&fx, no_u());
        m.fetch_f = Some(Box::new(move |name, _, _| {
            assert_eq!(name, "t_stage");
            word
        }));
        m.set_uniform("mvp", mat(&mvp()));
        m.set_uniform("tex_window", Val::u(&[0, 0, 0, u32::from(c.far_corner)]));
        m.set_global("stage_viewport", Val::f(&[0.0, 0.0, W, H]));
        let link_fn = m.function("stage_link_depth");
        let link = m
            .call(
                link_fn,
                vec![
                    c0.clone(),
                    corner(1),
                    corner(2),
                    corner(3),
                    Val::f(&[own_w]),
                ],
            )
            .unwrap()
            .unwrap()
            .floats()[0];
        let f = m.function("fx_depth");
        let ty = f.arguments[0].ty;
        let names = m.struct_member_names(ty);
        let Val::Struct(zero) = m.zero(ty) else {
            panic!("VsOut is a struct")
        };
        let mut v: HashMap<&str, Val> = HashMap::new();
        v.insert(
            "clip_pos",
            Val::f(&[px[0], px[1], NEAR / own_w, 1.0 / own_w]),
        );
        v.insert("prim_color_flat", Val::f(&[link, 0.0, 0.0]));
        v.insert("quad_x", lanes(0));
        v.insert("quad_y", lanes(1));
        v.insert("quad_v", lanes(2));
        let z = m
            .call(f, vec![by_name(&names, &v, &zero)])
            .unwrap()
            .unwrap()
            .floats()[0];
        NEAR / z
    };

    let page_w = {
        let consts = js_consts(&site_js("webgl-shaders.js"));
        let vs_src = es300_to_450(&template(&consts, "VS_SRC"));
        let vs = parse_glsl(&vs_src, naga::ShaderStage::Vertex);
        let mut mv = Machine::new(&vs, no_u());
        mv.set_uniform(
            "u_stage_link",
            Val::I(vec![if c.far_corner { 3 } else { 2 }]),
        );
        mv.set_global("a_prim_c0", c0);
        for i in 1..4 {
            mv.set_global(&format!("a_prim_c{i}"), corner(i));
        }
        let f = mv.function("stageLink");
        mv.call(f, vec![mat(&mvp()), Val::f(&[own_w])]).unwrap();

        let fs = parse_glsl(page_src, naga::ShaderStage::Fragment);
        let mut m = Machine::new(&fs, no_u());
        let mut args = key_args(&pts);
        args.extend([Val::f(&[pts[0][2]]), Val::f(&[c.stage.link])]);
        let f = m.function("stage_key");
        let word = m.call(f, args).unwrap().unwrap().floats().to_vec();
        let word: [f32; 4] = word.try_into().unwrap();
        m.fetch_f = Some(Box::new(move |name, _, _| {
            assert_eq!(name, "u_stage_keys");
            word
        }));
        m.set_uniform("u_flip_y", Val::I(vec![0]));
        m.set_uniform("u_gbuf_view", Val::f(&[0.0, 0.0, W, H]));
        // GL's window y runs up.
        m.set_global(
            "gl_FragCoord",
            Val::f(&[px[0], H - px[1], 0.5, 1.0 / own_w]),
        );
        for v in ["v_stage_link_w", "v_corner_x", "v_corner_y", "v_corner_w"] {
            let val = mv.global(v).clone();
            m.set_global(v, val);
        }
        let f = m.function("stage_fx_w");
        m.call(f, vec![Val::f(&[own_w])]).unwrap().unwrap().floats()[0]
    };
    [native_w, page_w]
}

fn page_fragment() -> String {
    let consts = js_consts(&site_js("webgl-shaders.js"));
    es300_to_450(&template(&consts, "FS_SRC"))
}

/// What differs from the known answer, one line a host.
fn diffs(page_src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for c in cases() {
        let own: f32 = (0..4).map(|i| c.quad[i][2] * c.at[i]).sum();
        let p: [f32; 3] = std::array::from_fn(|k| (0..4).map(|i| c.quad[i][k] * c.at[i]).sum());
        let q = clip(p);
        let stage_w = stage_points(&c.stage, [q[0] / q[2], q[1] / q[2]])[0][2];
        for (host, w) in ["native", "page"].iter().zip(run(page_src, &c)) {
            let ok = if c.over {
                // In front of the surface, by less than a body's clearance.
                w < stage_w && w > stage_w * 0.999
            } else {
                (w - own).abs() <= own * 1e-5
            };
            if !ok {
                out.push(format!(
                    "{host}: {}: w {w}, own {own}, stage {stage_w}",
                    c.what
                ));
            }
        }
    }
    out
}

#[test]
fn an_effect_takes_the_stage_by_link_on_both_hosts() {
    let d = diffs(&page_fragment());
    assert!(d.is_empty(), "{d:#?}");
}

#[test]
fn a_changed_page_rule_is_caught() {
    let law = page_fragment();
    for (from, to) in [
        ("v_stage_link_w > s.y", "false"),
        ("if (s.z < STAGE_FLOOR) {", "if (false) {"),
        ("dot(k, down) > 0.0 && ", "dot(k, down) < 0.0 && "),
        (
            "if (min(min(side.x, side.y), min(side.z, side.w)) > 1.001) return own_w;",
            "return own_w;",
        ),
    ] {
        assert!(law.contains(from), "page lacks `{from}`");
        assert!(!diffs(&law.replace(from, to)).is_empty(), "`{to}` passed");
    }
}

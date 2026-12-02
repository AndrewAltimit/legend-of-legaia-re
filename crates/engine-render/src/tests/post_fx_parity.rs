//! Spatial post-processing parity: the native chain's fragment stages
//! (`renderer::post_fx::POST_FX_SHADER_SRC`: `fs_fxaa`, `fs_smaa_edge`,
//! `fs_smaa_weight`, `fs_smaa_blend`, `fs_finish`) against the play page's
//! GLSL transcription (`FS_FXAA`, `FS_SMAA_EDGE`, `FS_SMAA_WEIGHT`,
//! `FS_SMAA_BLEND`, `FS_FINISH` in `site/js/webgl-post-fx.js`), both
//! evaluated through `shader_eval` over every pixel of a small synthetic
//! frame.
//!
//! Every texture is a bilinear mock over real data - the frame, SMAA's
//! generated lookup tables, and, for SMAA's second and third passes, the
//! edges and weights the native pass before them produced - so the searches
//! walk real edges and the comparison covers the shader arithmetic end to
//! end: FXAA's span search and sub-pixel blend, SMAA's diagonal and
//! orthogonal searches, corner rounding and blending, RCAS's lobe and noise
//! damping, and each colour-grade preset.

use super::page_glsl::{es300_to_450, js_consts, parse_glsl, parse_wgsl, site_js, template};
use super::shader_eval::{Machine, Val};
use crate::renderer::post_fx::{ColorGrade, PostFx, PostUniforms, SpatialAa};
use legaia_render_kernels::post_fx::{
    SMAA_AREA_SIZE, SMAA_SEARCH_SIZE, smaa_area_tex, smaa_search_tex,
};
use std::cell::RefCell;
use std::rc::Rc;

const W: usize = 28;
const H: usize = 20;

/// A float RGBA image sampled bilinearly with clamp-to-edge, as the passes'
/// linear sampler reads it.
#[derive(Clone)]
struct Img {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Img {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![[0.0; 4]; w * h],
        }
    }

    fn at(&self, x: i64, y: i64) -> [f32; 4] {
        let x = x.clamp(0, self.w as i64 - 1) as usize;
        let y = y.clamp(0, self.h as i64 - 1) as usize;
        self.px[y * self.w + x]
    }

    fn sample(&self, uv: [f32; 2]) -> [f32; 4] {
        let fx = uv[0] * self.w as f32 - 0.5;
        let fy = uv[1] * self.h as f32 - 0.5;
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let mut out = [0.0; 4];
        for (c, o) in out.iter_mut().enumerate() {
            let a = self.at(x0, y0)[c] * (1.0 - tx) + self.at(x0 + 1, y0)[c] * tx;
            let b = self.at(x0, y0 + 1)[c] * (1.0 - tx) + self.at(x0 + 1, y0 + 1)[c] * tx;
            *o = a * (1.0 - ty) + b * ty;
        }
        out
    }

    fn from_bytes(w: usize, h: usize, bytes: &[u8], channels: usize) -> Self {
        let mut img = Self::new(w, h);
        for (i, p) in img.px.iter_mut().enumerate() {
            for c in 0..channels {
                p[c] = f32::from(bytes[i * channels + c]) / 255.0;
            }
        }
        img
    }
}

/// The frame under test: hard-edged shapes the anti-aliasing has work on -
/// a shallow and a steep diagonal, an axis-aligned box, a one-pixel line -
/// over a soft gradient, in colour.
fn frame() -> Img {
    let mut img = Img::new(W, H);
    for y in 0..H {
        for x in 0..W {
            let (fx, fy) = (x as f32, y as f32);
            let mut c = [
                0.15 + 0.3 * fx / W as f32,
                0.2 + 0.2 * fy / H as f32,
                0.35,
                1.0,
            ];
            if fy > 0.35 * fx + 2.0 && fx < 14.0 {
                c = [0.9, 0.75, 0.3, 1.0];
            }
            if fx > 16.0 && fy < 2.5 * (fx - 16.0) && fy > 3.0 {
                c = [0.1, 0.6, 0.95, 1.0];
            }
            if (20..25).contains(&x) && (13..18).contains(&y) {
                c = [0.95, 0.95, 0.9, 1.0];
            }
            if y == 9 && (2..12).contains(&x) {
                c = [0.05, 0.05, 0.05, 1.0];
            }
            img.px[y * W + x] = c;
        }
    }
    img
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Fxaa,
    SmaaEdge,
    SmaaWeight,
    SmaaBlend,
    Finish,
}

impl Stage {
    fn native_entry(self) -> &'static str {
        match self {
            Stage::Fxaa => "fs_fxaa",
            Stage::SmaaEdge => "fs_smaa_edge",
            Stage::SmaaWeight => "fs_smaa_weight",
            Stage::SmaaBlend => "fs_smaa_blend",
            Stage::Finish => "fs_finish",
        }
    }

    fn page_template(self) -> &'static str {
        match self {
            Stage::Fxaa => "FS_FXAA",
            Stage::SmaaEdge => "FS_SMAA_EDGE",
            Stage::SmaaWeight => "FS_SMAA_WEIGHT",
            Stage::SmaaBlend => "FS_SMAA_BLEND",
            Stage::Finish => "FS_FINISH",
        }
    }
}

fn page_fragment(stage: Stage) -> String {
    let consts = js_consts(&site_js("webgl-post-fx.js"));
    es300_to_450(&template(&consts, stage.page_template()))
}

/// The textures one stage reads, by role.
struct Textures {
    src: Img,
    aux: Img,
    area: Img,
    search: Img,
}

type Shared = Rc<RefCell<Textures>>;

fn sampler(tex: &Shared, page: bool) -> Box<super::shader_eval::SampleFn> {
    let tex = tex.clone();
    Box::new(move |name, uv, _, _| {
        let t = tex.borrow();
        let name = if page {
            name.strip_prefix("u_").unwrap_or(name)
        } else {
            name.strip_prefix("t_").unwrap_or(name)
        };
        match name {
            "src" => t.src.sample(uv),
            "aux" => t.aux.sample(uv),
            "area" => t.area.sample(uv),
            "search" => t.search.sample(uv),
            other => panic!("unstaged texture {other}"),
        }
    })
}

fn no_fetch() -> Box<super::shader_eval::ImageFetch> {
    Box::new(|name, _, _| panic!("uint fetch from {name}"))
}

/// `None` where the fragment discards.
fn run_native(
    m: &mut Machine<'_>,
    stage: Stage,
    u: &PostUniforms,
    x: usize,
    y: usize,
) -> Option<[f32; 4]> {
    m.set_uniform("rt", Val::f(&u.rt));
    m.set_uniform("sharp", Val::f(&u.sharp));
    m.set_uniform("tint", Val::f(&u.tint));
    m.set_uniform("look", Val::f(&u.look));
    let main = m.function(stage.native_entry());
    let names = m.struct_member_names(main.arguments[0].ty);
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let arg = Val::Struct(
        names
            .iter()
            .map(|n| match n.as_str() {
                "pos" => Val::f(&[px, py, 0.0, 1.0]),
                "uv" => Val::f(&[px / W as f32, py / H as f32]),
                other => panic!("unstaged input {other}"),
            })
            .collect(),
    );
    let out = m.call(main, vec![arg]).ok()?.expect("colour");
    let o = out.floats();
    Some([o[0], o[1], o[2], o[3]])
}

fn run_page(
    m: &mut Machine<'_>,
    stage: Stage,
    u: &PostUniforms,
    x: usize,
    y: usize,
) -> Option<[f32; 4]> {
    let _ = stage;
    m.set_uniform("u_rt", Val::f(&u.rt));
    m.set_uniform("u_sharp", Val::f(&u.sharp));
    m.set_uniform("u_tint", Val::f(&u.tint));
    m.set_uniform("u_look", Val::f(&u.look));
    m.set_global(
        "v_uv",
        Val::f(&[(x as f32 + 0.5) / W as f32, (y as f32 + 0.5) / H as f32]),
    );
    let main = m.function("main");
    m.call(main, Vec::new()).ok()?;
    let o = m.global("o_color").floats();
    Some([o[0], o[1], o[2], o[3]])
}

/// What one comparison run saw.
#[derive(Default, Debug)]
struct Report {
    compared: usize,
    diffs: Vec<String>,
    edge_px: usize,
    weighted_px: usize,
    fxaa_moved: usize,
    smaa_moved: usize,
    finish_moved: usize,
}

fn settings() -> Vec<PostFx> {
    let mut out = Vec::new();
    for sharpen in [0, 40, 100] {
        for grade in ColorGrade::ALL {
            if sharpen == 0 && grade == ColorGrade::Off {
                continue;
            }
            out.push(PostFx {
                aa: SpatialAa::Off,
                sharpen,
                grade,
            });
        }
    }
    out
}

fn compare(page: impl Fn(Stage) -> String) -> Report {
    let native = parse_wgsl(crate::renderer::POST_FX_SHADER_SRC);
    let src = frame();
    let tex: Shared = Rc::new(RefCell::new(Textures {
        src: src.clone(),
        aux: Img::new(W, H),
        area: Img::from_bytes(SMAA_AREA_SIZE.0, SMAA_AREA_SIZE.1, smaa_area_tex(), 2),
        search: Img::from_bytes(SMAA_SEARCH_SIZE.0, SMAA_SEARCH_SIZE.1, smaa_search_tex(), 1),
    }));
    let mut mn = Machine::new(&native, no_fetch());
    mn.sample = Some(sampler(&tex, false));
    let mut r = Report::default();
    let base = PostUniforms::new(&PostFx::default(), W as u32, H as u32);

    // Runs one stage over the frame on both hosts; the native outputs come
    // back as an image (discarded fragments read as the cleared zero).
    let mut stage_run = |stage: Stage, u: &PostUniforms, r: &mut Report| -> Img {
        let module = parse_glsl(&page(stage), naga::ShaderStage::Fragment);
        let mut mp = Machine::new(&module, no_fetch());
        mp.sample = Some(sampler(&tex, true));
        let mut out = Img::new(W, H);
        for y in 0..H {
            for x in 0..W {
                let a = run_native(&mut mn, stage, u, x, y);
                let b = run_page(&mut mp, stage, u, x, y);
                r.compared += 1;
                let same = match (a, b) {
                    (Some(a), Some(b)) => a.iter().zip(&b).all(|(p, q)| (p - q).abs() <= 1e-4),
                    (None, None) => true,
                    _ => false,
                };
                if !same {
                    r.diffs.push(format!(
                        "{stage:?} sharp {:?} at ({x}, {y})\n  native {a:?}\n  page   {b:?}",
                        u.sharp
                    ));
                }
                out.px[y * W + x] = a.unwrap_or([0.0; 4]);
            }
        }
        out
    };
    let moved = |a: &Img, b: &Img| {
        a.px.iter()
            .zip(&b.px)
            .filter(|(p, q)| {
                p.iter()
                    .zip(q.iter())
                    .take(3)
                    .any(|(x, y)| (x - y).abs() > 1e-3)
            })
            .count()
    };

    let fxaa = stage_run(Stage::Fxaa, &base, &mut r);
    r.fxaa_moved = moved(&fxaa, &src);

    let edges = stage_run(Stage::SmaaEdge, &base, &mut r);
    r.edge_px = edges.px.iter().filter(|p| p[0] + p[1] > 0.0).count();
    tex.borrow_mut().aux = edges;
    let weights = stage_run(Stage::SmaaWeight, &base, &mut r);
    r.weighted_px = weights
        .px
        .iter()
        .filter(|p| p.iter().any(|&v| v > 0.0))
        .count();
    tex.borrow_mut().aux = weights;
    let smaa = stage_run(Stage::SmaaBlend, &base, &mut r);
    r.smaa_moved = moved(&smaa, &src);

    for fx in settings() {
        let u = PostUniforms::new(&fx, W as u32, H as u32);
        let out = stage_run(Stage::Finish, &u, &mut r);
        r.finish_moved += moved(&out, &src);
    }
    r
}

#[test]
fn the_post_fx_passes_shade_identically_on_both_hosts() {
    let r = compare(page_fragment);
    for d in r.diffs.iter().take(8) {
        eprintln!("{d}");
    }
    assert!(
        r.diffs.is_empty(),
        "{} of {} post-fx fragments differ between the two hosts",
        r.diffs.len(),
        r.compared
    );
    // Not vacuous: the frame has edges, SMAA weights them and both
    // anti-aliasers move pixels, and every closing setting changes the frame.
    let px = W * H;
    assert!(r.edge_px * 10 > px && r.edge_px < px, "{r:?}");
    assert!(r.weighted_px * 20 > px, "{r:?}");
    assert!(r.fxaa_moved * 20 > px && r.smaa_moved * 20 > px, "{r:?}");
    assert!(r.finish_moved > settings().len() * px / 10, "{r:?}");
}

/// A one-term change to the page's SMAA corner rounding, its RCAS limit or
/// its FXAA sub-pixel weight is caught.
#[test]
fn a_changed_page_post_fx_law_is_caught() {
    for (from, to) in [
        (
            "SMAA_CORNER_ROUNDING_NORM = 0.25",
            "SMAA_CORNER_ROUNDING_NORM = 0.5",
        ),
        ("RCAS_LIMIT = 0.1875", "RCAS_LIMIT = 0.12"),
        ("FXAA_SUBPIX = 0.5", "FXAA_SUBPIX = 0.25"),
        ("(1.0 - sat)", "(0.9 - sat)"),
    ] {
        assert!(
            [Stage::Fxaa, Stage::SmaaWeight, Stage::Finish]
                .iter()
                .any(|&s| page_fragment(s).contains(from)),
            "{from}"
        );
        let r = compare(|stage| page_fragment(stage).replacen(from, to, 1));
        assert!(!r.diffs.is_empty(), "`{from}` -> `{to}` went unnoticed");
    }
}

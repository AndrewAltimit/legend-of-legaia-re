//! Vertex-stage parity: the native VRAM-mesh `vs_main` against the play
//! page's field-mesh vertex shader (`VS_SRC` in `site/js/webgl-shaders.js`),
//! both evaluated through `shader_eval`.
//!
//! One grid of vertices goes through both: the overworld screen-Y curvature
//! (`overworld_curve_clip` / `overworldCurve`) at the walk camera's scale and
//! a scripted shot's, the continent's flat bucket depth and ground depth cue
//! (`overworld_flat_depth` + `overworld_ground_cue` / their GLSL twins), the
//! field ground's sorted cells and far bucket, each `DRAW_ORDER_*` key
//! (`prim_mean_depth` / `primMeanW`, clean and PSX), the PSX vertex snap,
//! and retail's per-primitive near reject with and without the GPU span
//! limit. The clip position's `x`, `y` and `w`, the packet colour the cue
//! leaves, the reject decision and the depth the depth test keys on must
//! agree.
//!
//! The hosts write depth differently by design (reversed-Z on wgpu, a
//! log-of-`w` depth on the page, the field far bucket moved in the page's
//! fragment stage), so depth is compared as what each encodes: the view
//! depth the native clip `z` decodes to through the matrix's depth row, and
//! the page's `v_depth_w` with its `v_far_bucket` slice. Per vertex is the
//! right grain: a key is constant over its primitive or, unkeyed, the
//! vertex's own `w`, and both interpolate either exactly. The page's
//! curvature bias (`u_curve_bias`) is held at 0: native folds the same
//! constant into its clip matrix instead.

use super::page_glsl::{es300_to_450, js_consts, parse_glsl, parse_wgsl, site_js, template};
use super::shader_eval::{Machine, Val};
use crate::shaders::{COLOR_MESH_SHADER_SRC, VRAM_MESH_SHADER_SRC, compose_scene_lit_shader};

const STAGE_W: f32 = 320.0;
const STAGE_H: f32 = 240.0;

pub(super) fn page_vertex_glsl() -> String {
    let consts = js_consts(&site_js("webgl-shaders.js"));
    es300_to_450(&template(&consts, "VS_SRC"))
}

pub(super) fn no_fetch() -> Box<super::shader_eval::ImageFetch> {
    Box::new(|name, _, _| panic!("vertex stage fetched from {name}"))
}

/// A column-major 4x4 as the evaluator's matrix value.
fn mat(m: &[f32; 16]) -> Val {
    Val::Arr((0..4).map(|c| Val::f(&m[c * 4..c * 4 + 4])).collect())
}

/// One frame's vertex-stage state, in the engine's terms.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub(super) mvp: [f32; 16],
    /// The overworld's `clip.w`-to-`SZ` factor (0 = off the overworld).
    pub(super) curve: f32,
    pub(super) snap: bool,
    /// `(enable, sz_per_w, ot_shift, near_otz)` of the near reject.
    pub(super) prim_near: [f32; 4],
    /// The field ground's drop (`Renderer::set_field_ground_drop`), 0 =
    /// retail's buckets.
    pub(super) ground_drop: f32,
    /// The draw's `DRAW_ORDER_*` word (`Renderer::set_draw_order` / the
    /// page's `meanDepth - 1`), or none.
    pub(super) order: Option<u8>,
    /// The GTE's register limits `(sz_per_w, H)` (`Renderer::set_gte_saturation`
    /// / the page's `u_gte_sat`), zero = off. Read under PSX mode only.
    pub(super) gte_sat: [f32; 2],
    /// A frame drawn by entry: the primitives linked ahead of the draw and
    /// the frame's total (`Renderer::set_link_entries`).
    pub(super) link: Option<(u32, u32)>,
    /// A widened PSX stage's width (`Renderer::psx_stage_width`, the page's
    /// `psxWideStage`), both hosts' `gte_sat.w`; `0` = the 4:3 stage.
    pub(super) stage_w: f32,
}

/// One vertex of one primitive.
#[derive(Clone, Copy, Debug)]
pub(super) struct Vertex {
    pub(super) pos: [f32; 3],
    pub(super) colour: [u8; 3],
    /// The continent cell `[x0, z0, x1, z1]` / `[y00, y10, y01, y11]`, zero
    /// off the continent.
    pub(super) fa: [f32; 4],
    pub(super) fb: [f32; 4],
    /// The primitive's corners (`c0.w` = corner count, 0 = no owner).
    pub(super) corners: [[f32; 4]; 4],
}

/// `(clip x, y, w, rejected)`, the packet colour in bytes, and the view
/// depth the depth write keys on (native: read back off clip `z` through the
/// matrix's depth row; page: `v_depth_w`).
pub(super) type VOut = ([f32; 3], bool, [f32; 3], f32);

/// The `w` whose normalised depth is `ndc` under `m`'s depth row, inverting
/// the shaders' `depth_affine` (`ndc = a + b / w`).
fn w_of_ndc(m: &[f32; 16], ndc: f32) -> f32 {
    let col = |c: usize| &m[c * 4..c * 4 + 4];
    let mut c = col(2);
    if col(0)[3].abs() > c[3].abs() && col(0)[3].abs() >= col(1)[3].abs() {
        c = col(0);
    } else if col(1)[3].abs() > c[3].abs() {
        c = col(1);
    }
    let a = if c[3].abs() > 1e-7 { c[2] / c[3] } else { 0.0 };
    let b = m[14] - a * m[15];
    b / (ndc - a)
}

/// Both hosts' PSX word for a frame: the stage's size under the snap alone.
fn psx_word(f: &Frame) -> [f32; 4] {
    let w = if f.stage_w > 0.0 { f.stage_w } else { STAGE_W };
    [w, STAGE_H, if f.snap { 1.0 } else { 0.0 }, 0.0]
}

fn rejected(clip: &[f32]) -> bool {
    clip == [2.0, 2.0, 2.0, 1.0]
}

pub(super) fn run_native(m: &mut Machine<'_>, f: &Frame, v: &Vertex) -> VOut {
    run_native_with(m, f, v, false, 0x80)
}

/// [`run_native`] with the corner's cue skip (`VERTEX_CUE_SKIP` /
/// `BLEND_CUE_SKIP`) raised when `skip`, under page word `tsb`.
fn run_native_with(m: &mut Machine<'_>, f: &Frame, v: &Vertex, skip: bool, tsb: u32) -> VOut {
    m.set_uniform("mvp", mat(&f.mvp));
    // The order word as `scene_staging`'s `push` stages it: under PSX mode
    // the overworld carries it above `flags.z`'s occlusion bit and the field
    // in `flags.w`; a clean field frame keeps only the near shift.
    let mut flags = [0.0, 1.0, 0.0, f.curve];
    if let Some(o) = f.order {
        if !f.snap {
            if o & crate::DRAW_ORDER_NEAR_CLEAN != 0 && f.curve == 0.0 {
                flags[3] = crate::CLEAN_NEAR_FLAG_W;
            }
        } else if f.curve > 0.0 {
            flags[2] += 2.0 * (1.0 + f32::from(o));
            if let Some((base, _)) = f.link {
                flags[2] += (2 * crate::LINK_WORD_STRIDE * (1 + base)) as f32;
            }
        } else {
            flags[3] = -1.0 - f32::from(o);
            if let Some((base, _)) = f.link {
                flags[3] -= (crate::LINK_WORD_STRIDE * (1 + base)) as f32;
            }
        }
    }
    let total = f.link.map_or(0.0, |l| l.1 as f32);
    m.set_uniform("flags", Val::f(&flags));
    m.set_uniform(
        "gte_sat",
        Val::f(&[f.gte_sat[0], f.gte_sat[1], total, f.stage_w]),
    );
    m.set_uniform("psx_params", Val::f(&psx_word(f)));
    m.set_uniform("prim_near", Val::f(&f.prim_near));
    m.set_uniform("ground_drop", Val::f(&[f.ground_drop, 0.0, 0.0, 0.0]));
    let main = m.function("vs_main");
    let c = v.corners;
    let args: Vec<Val> = main
        .arguments
        .iter()
        .map(|a| match a.name.as_deref().unwrap_or_default() {
            "position" => Val::f(&v.pos),
            "uv_in" => Val::u(&[3, 7, u32::from(skip) * u32::from(crate::VERTEX_CUE_SKIP), 0]),
            "cba_tsb_in" => Val::u(&[0, tsb]),
            "normal_in" => Val::f(&[0.0; 3]),
            "color_in" => Val::u(&[
                u32::from(v.colour[0]),
                u32::from(v.colour[1]),
                u32::from(v.colour[2]),
                255,
            ]),
            "flat_a" => Val::f(&v.fa),
            "flat_b" => Val::f(&v.fb),
            "prim_c0" => Val::f(&c[0]),
            "prim_c1" => Val::f(&c[1][..3]),
            "prim_c2" => Val::f(&c[2][..3]),
            "prim_c3" => Val::f(&c[3][..3]),
            // The colour mesh's inputs: the packet colour normalised, and its
            // blend word (no flags).
            "color" => Val::f(&[
                f32::from(v.colour[0]) / 255.0,
                f32::from(v.colour[1]) / 255.0,
                f32::from(v.colour[2]) / 255.0,
                1.0,
            ]),
            "blend" => Val::u(&[if skip { crate::BLEND_CUE_SKIP } else { 0 }]),
            other => panic!("unstaged vertex input {other}"),
        })
        .collect();
    let out = m.call(main, args).expect("no discard").expect("VsOut");
    let Val::Struct(fields) = out else {
        panic!("VsOut")
    };
    let names = m.struct_member_names(main.result.as_ref().unwrap().ty);
    let field = |n: &str| fields[names.iter().position(|x| x == n).unwrap()].clone();
    let clip = field("clip_pos");
    let clip = clip.floats();
    // The VRAM mesh carries the packet colour in bytes, the colour mesh
    // normalised.
    let col = match names.iter().any(|x| x == "prim_color") {
        true => field("prim_color").floats().to_vec(),
        false => field("color").floats().iter().map(|c| c * 255.0).collect(),
    };
    (
        [clip[0], clip[1], clip[3]],
        rejected(clip),
        [col[0], col[1], col[2]],
        w_of_ndc(&f.mvp, clip[2] / clip[3]),
    )
}

pub(super) fn run_page(m: &mut Machine<'_>, f: &Frame, v: &Vertex) -> VOut {
    run_page_with(m, f, v, false, 0x80)
}

/// [`run_page`] with the corner's cue-skip alpha (`mark_cue_skip`'s `0xC0`
/// on a textured corner) when `skip`, under page word `tsb`.
fn run_page_with(m: &mut Machine<'_>, f: &Frame, v: &Vertex, skip: bool, tsb: u32) -> VOut {
    const IDENTITY: [f32; 16] = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    m.set_uniform("u_mvp", mat(&f.mvp));
    m.set_uniform("u_model", mat(&IDENTITY));
    m.set_uniform("u_curve", Val::f(&[f.curve]));
    m.set_uniform("u_curve_bias", Val::f(&[0.0]));
    m.set_uniform("u_psx", Val::f(&psx_word(f)));
    m.set_uniform("u_prim_near", Val::f(&f.prim_near));
    m.set_uniform("u_ground_drop", Val::f(&[f.ground_drop]));
    m.set_uniform(
        "u_prim_mean_depth",
        Val::f(&[f.order.map_or(0.0, |o| {
            1.0 + f32::from(o)
                + f.link
                    .map_or(0.0, |l| (crate::LINK_WORD_STRIDE * (1 + l.0)) as f32)
        })]),
    );
    m.set_uniform("u_fog_enable", Val::I(vec![0]));
    m.set_uniform(
        "u_gte_sat",
        Val::f(&[
            f.gte_sat[0],
            f.gte_sat[1],
            f.link.map_or(0.0, |l| l.1 as f32),
            f.stage_w,
        ]),
    );
    m.set_global("a_position", Val::f(&v.pos));
    m.set_global("a_uv_cba_tsb", Val::u(&[3, 7, 0, tsb]));
    m.set_global(
        "a_flat_rgba",
        Val::f(&[
            f32::from(v.colour[0]) / 255.0,
            f32::from(v.colour[1]) / 255.0,
            f32::from(v.colour[2]) / 255.0,
            if skip { 192.0 / 255.0 } else { 1.0 },
        ]),
    );
    m.set_global("a_ground_ref_xz", Val::f(&v.fa));
    m.set_global("a_ground_ref_y", Val::f(&v.fb));
    m.set_global("a_normal", Val::f(&[0.0; 3]));
    let c = v.corners;
    m.set_global("a_prim_c0", Val::f(&c[0]));
    m.set_global("a_prim_c1", Val::f(&c[1][..3]));
    m.set_global("a_prim_c2", Val::f(&c[2][..3]));
    m.set_global("a_prim_c3", Val::f(&c[3][..3]));
    let main = m.function("main");
    m.call(main, Vec::new()).expect("no discard");
    let clip = m.global("gl_Position").floats().to_vec();
    let w = m.global("v_affine_w").floats()[0];
    let col = m.global("v_flat_rgba_pw").floats().to_vec();
    // The fragment stage's `depth_w`: a dropped floor cell stages its plane's
    // inverse scale, negated, over the fragment's own `1 / w`.
    let staged = m.global("v_depth_w").floats()[0];
    let depth_w = if staged < 0.0 && clip[3] > 0.0 {
        -clip[3] / staged
    } else {
        staged
    };
    (
        [clip[0], clip[1], clip[3]],
        rejected(&clip),
        [col[0] / w * 255.0, col[1] / w * 255.0, col[2] / w * 255.0],
        depth_w,
    )
}

/// A field-camera-shaped projection: the retail stage's 320x240 frame, H
/// near the field default, a view a few thousand units off, Y flipped as
/// both hosts' field frames are.
fn camera(yaw: f32, dist: f32) -> [f32; 16] {
    let (s, c) = yaw.sin_cos();
    let h = 352.0;
    let sx = 2.0 * h / STAGE_W;
    let sy = 2.0 * h / STAGE_H;
    // view = rotate about Y, then push `dist` down +Z; clip w = view z.
    [
        sx * c,
        0.0,
        0.0,
        -s,
        0.0,
        -sy,
        0.0,
        0.0,
        sx * s,
        0.0,
        0.0,
        c,
        0.0,
        40.0,
        1.0,
        dist,
    ]
}

fn frames() -> Vec<Frame> {
    let mut out = Vec::new();
    for mvp in [camera(0.0, 2400.0), camera(0.7, 6000.0)] {
        for curve in [0.0, 1.0, 6.0] {
            for snap in [false, true] {
                for prim_near in [
                    [0.0; 4],
                    [1.0, 1.0, 2.0, 120.0],
                    [352.0, 1.0, 2.0, 120.0],
                    [352.0, 1.0, 2.0, -120.0],
                ] {
                    for order in [None, Some(0), Some(1), Some(2), Some(4), Some(8)] {
                        out.push(Frame {
                            mvp,
                            curve,
                            snap,
                            prim_near,
                            ground_drop: 0.0,
                            order,
                            gte_sat: [0.0; 2],
                            link: None,
                            stage_w: 0.0,
                        });
                    }
                }
            }
        }
    }
    out
}

fn vertices() -> Vec<Vertex> {
    let mut out = Vec::new();
    let mut s: u32 = 0x9E37_79B9;
    let mut rnd = |lo: f32, hi: f32| {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        lo + (hi - lo) * ((s >> 8) as f32 / (1u32 << 24) as f32)
    };
    for k in 0..48 {
        let pos = [
            rnd(-3000.0, 3000.0),
            rnd(-400.0, 100.0),
            rnd(-3000.0, 3000.0),
        ];
        let colour = [
            (k * 37 % 256) as u8,
            (k * 91 % 256) as u8,
            (k * 13 % 256) as u8,
        ];
        let x0 = pos[0] - 64.0;
        let z0 = pos[2] - 64.0;
        let heights = [pos[1], pos[1] - 10.0, pos[1] + 5.0, pos[1]];
        let (fa, fb) = match k % 6 {
            // A sorted cell (an overworld cell on the curve's frames).
            0 | 3 => ([x0, z0, x0 + 128.0, z0 + 128.0], heights),
            // Far-bucket cells: a sloped one (x pair swapped), a flat one
            // (z pair swapped).
            1 if k % 4 == 1 => ([x0 + 128.0, z0, x0, z0 + 128.0], heights),
            5 if k % 4 == 1 => ([x0, z0 + 128.0, x0 + 128.0, z0], [pos[1]; 4]),
            _ => ([0.0; 4], [0.0; 4]),
        };
        let n = [0.0, 3.0, 4.0][k % 3];
        let jitter = rnd(20.0, 900.0);
        let corners = [
            [pos[0], pos[1], pos[2], n],
            [pos[0] + jitter, pos[1], pos[2], 1.0],
            [pos[0], pos[1], pos[2] + jitter, 1.0],
            [pos[0] + jitter, pos[1], pos[2] + jitter, 1.0],
        ];
        out.push(Vertex {
            pos,
            colour,
            fa,
            fb,
            corners,
        });
    }
    out
}

/// Compares clip `x`, `y`, `w`, the packet colour, the reject decision and
/// the depth each host's depth test keys on: native, the view depth its
/// clip `z` decodes to through the matrix's depth row; the page, the
/// `depth_w` its log-depth write takes and its `v_far_bucket` slice.
/// Returns `(far-slice vertices, vertices whose depth a key moved)`.
fn compare(native_src: &str, verts: &[Vertex]) -> (usize, usize) {
    let (far, keyed, diffs) = compare_against(native_src, &page_vertex_glsl(), verts);
    for d in diffs.iter().take(8) {
        eprintln!("{d}");
    }
    assert!(
        diffs.is_empty(),
        "{} vertices project differently on the two hosts",
        diffs.len()
    );
    (far, keyed)
}

fn compare_against(
    native_src: &str,
    page_src: &str,
    verts: &[Vertex],
) -> (usize, usize, Vec<String>) {
    compare_frames(native_src, page_src, verts, &frames())
}

fn compare_frames(
    native_src: &str,
    page_src: &str,
    verts: &[Vertex],
    frames: &[Frame],
) -> (usize, usize, Vec<String>) {
    let native = parse_wgsl(native_src);
    let page = parse_glsl(page_src, naga::ShaderStage::Vertex);
    let mut mn = Machine::new(&native, no_fetch());
    let mut mp = Machine::new(&page, no_fetch());
    let (mut n, mut diffs, mut far, mut keyed) = (0, Vec::new(), 0, 0);
    for &f in frames {
        for v in verts {
            let a = run_native(&mut mn, &f, v);
            let b = run_page(&mut mp, &f, v);
            n += 1;
            let close = |x: &[f32; 3], y: &[f32; 3], tol: f32| {
                x.iter()
                    .zip(y)
                    .all(|(p, q)| (p - q).abs() <= tol * p.abs().max(1.0))
            };
            let depth_a = native_depth(&a);
            let depth_b = (mp.global("v_far_bucket").floats()[0] > 0.5, b.3);
            let depth_same = depth_a.0 == depth_b.0
                && (depth_a.1 - depth_b.1).abs() <= 1e-4 * depth_a.1.abs().max(1.0);
            if depth_a.0 {
                far += 1;
            }
            if (a.3 - a.0[2]).abs() > 1e-3 * a.0[2].abs().max(1.0) {
                keyed += 1;
            }
            if a.1 != b.1
                || (!a.1
                    && (!close(&a.0, &b.0, 1e-5)
                        || !close(&a.2, &b.2, 1e-3)
                        || (a.0[2] > 1.0 && !depth_same)))
            {
                diffs.push(format!(
                    "{f:?}\n  {v:?}\n  native {a:?} {depth_a:?}\n  page   {b:?} {depth_b:?}"
                ));
            }
        }
    }
    assert!(n > 0);
    (far, keyed, diffs)
}

/// A one-term change to each of the page's depth keys is caught: the
/// sorted cell's bucket, the far slice's gate, a primitive's farthest-corner
/// key and the twenty-bucket ghost shift.
#[test]
fn a_changed_page_depth_key_is_caught() {
    let law = page_vertex_glsl();
    let native = compose_scene_lit_shader(VRAM_MESH_SHADER_SRC);
    for (from, to) in [
        (
            "return (float((sz >> 5) + 2) + place) * 32.0 / FIELD_SZ_PER_W;",
            "return (float((sz >> 5) + 3) + place) * 32.0 / FIELD_SZ_PER_W;",
        ),
        (
            "return u_curve <= 0.0 && u_ground_drop <= 0.0 && fa.x > fa.z;",
            "return false;",
        ),
        (
            "float w = atFar ? far : sum / n;",
            "float w = (order == 3) ? far : sum / n;",
        ),
        (
            "if ((word & 8) != 0) w += 320.0;",
            "if ((word & 8) != 0) w += 300.0;",
        ),
    ] {
        assert!(law.contains(from), "{from}");
        let (_, _, diffs) = compare_against(&native, &law.replacen(from, to, 1), &vertices());
        assert!(!diffs.is_empty(), "`{from}` -> `{to}` went unnoticed");
    }
}

/// The native vertex's depth as the depth test reads it: whether it sits in
/// the far bucket's slice (`FIELD_FAR_BUCKET_DEPTH_SCALE` scales its
/// reversed-Z depth by a thousandth, so its decoded view depth reads a
/// thousand times its own - no bucket key moves a depth by more than a few
/// buckets' span, so the factor is unambiguous) and the view depth it keys
/// on inside that slice or out of it.
fn native_depth(a: &VOut) -> (bool, f32) {
    if a.3 > 100.0 * a.0[2].max(1.0) {
        (true, a.3 * 0.001)
    } else {
        (false, a.3)
    }
}

/// Textured field vertices: the VRAM-mesh pipeline.
#[test]
fn field_vertices_project_identically_on_both_hosts() {
    let (far, keyed) = compare(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC), &vertices());
    // Not vacuous: the far slice and the bucket keys are reached.
    assert!(far > 50, "{far} far-bucket vertices");
    assert!(keyed > 500, "{keyed} keyed vertices");
}

/// Untextured field vertices: the colour-mesh pipeline against the same
/// page program (it draws both halves of a hybrid mesh), off the
/// continent - the colour mesh carries no ground cell.
#[test]
fn untextured_vertices_project_identically_on_both_hosts() {
    let verts: Vec<Vertex> = vertices()
        .into_iter()
        .map(|v| Vertex {
            fa: [0.0; 4],
            fb: [0.0; 4],
            ..v
        })
        .collect();
    let (_, keyed) = compare(&compose_scene_lit_shader(COLOR_MESH_SHADER_SRC), &verts);
    assert!(keyed > 200, "{keyed} keyed vertices");
}

/// A battle body's Rot-dimmed corner (`VERTEX_CUE_SKIP` / `BLEND_CUE_SKIP`,
/// the page's quarter-off alpha) leaves the draw's cue out on both hosts and
/// both meshes: retail's body draw `FUN_80048A08` hands the dimmed object the
/// Rot colour word and blend in place of the body's (`0x80048D68..
/// 0x80048DA8`), so the corner keeps the colour it carries, while an
/// unmarked corner of the same draw takes the cue.
#[test]
fn a_rot_dimmed_corner_skips_the_draw_cue_on_both_hosts() {
    let page = parse_glsl(&page_vertex_glsl(), naga::ShaderStage::Vertex);
    let f = frames()
        .into_iter()
        .find(|f| f.snap && f.curve == 0.0 && f.order.is_none())
        .expect("a PSX field frame");
    let v = Vertex {
        fa: [0.0; 4],
        fb: [0.0; 4],
        colour: [0x38, 0x38, 0x50],
        ..vertices()[0]
    };
    // The body's whole-draw cue: grey `0x80` at `IR0` 0.4, one value for the
    // draw (`DrawCue` near `-1`, far `0`).
    let far = [128.0 / 255.0; 3];
    for src in [VRAM_MESH_SHADER_SRC, COLOR_MESH_SHADER_SRC] {
        let native = parse_wgsl(&compose_scene_lit_shader(src));
        let mut mn = Machine::new(&native, no_fetch());
        let mut mp = Machine::new(&page, no_fetch());
        mn.set_uniform("depth_cue", Val::f(&[far[0], far[1], far[2], 0.0]));
        mn.set_uniform("cue_ramp", Val::f(&[-1.0, 1.0, 0.4, 1.0]));
        mp.set_uniform("u_cue", Val::f(&[-1.0, 0.0, 0.4, 1.0]));
        mp.set_uniform("u_cue_far", Val::f(&far));
        for skip in [false, true] {
            let a = run_native_with(&mut mn, &f, &v, skip, 0x80);
            let b = run_page_with(&mut mp, &f, &v, skip, 0x80);
            for k in 0..3 {
                assert!((a.2[k] - b.2[k]).abs() < 1e-3, "{skip}: {a:?} {b:?}");
            }
            let raw = f32::from(v.colour[0]);
            if skip {
                assert_eq!(a.2[0], raw, "a skipped corner keeps its colour");
                assert!(matches!(mp.global("v_cued"), Val::I(c) if c[0] == 1));
            } else {
                assert!(a.2[0] > raw + 20.0, "the cue reaches an unmarked corner");
            }
        }
    }
}

/// A primitive linked at its mean takes that depth whole under PSX mode, so a
/// corner standing between the eye and the near plane stays inside the volume
/// on both hosts and no plane trims the primitive. The window writes the mean
/// over every corner's `z`; the page writes it in the fragment stage and has
/// to keep the corner's own `z` from the clipper. A primitive with no link
/// word keeps the plane.
#[test]
fn a_linked_corner_nearer_than_the_near_plane_is_kept_on_both_hosts() {
    // The page's projection: clip `z` is `w` less the near distance.
    const NEAR: f32 = 4.0;
    let mut mvp = camera(0.0, 2400.0);
    for c in 0..4 {
        mvp[c * 4 + 2] = mvp[c * 4 + 3];
    }
    mvp[14] -= NEAR;
    let mut f = frames()
        .into_iter()
        .find(|f| f.snap && f.curve == 0.0 && f.order == Some(0) && f.prim_near == [0.0; 4])
        .expect("a linked PSX field frame");
    f.mvp = mvp;
    let z = NEAR * 0.25 - 2400.0;
    let corner = |dx: f32, dz: f32| [dx, 0.0, z + dz, 4.0];
    let v = Vertex {
        pos: [0.0, 0.0, z],
        fa: [0.0; 4],
        fb: [0.0; 4],
        corners: [
            corner(0.0, 0.0),
            corner(400.0, 0.0),
            corner(0.0, 900.0),
            corner(400.0, 900.0),
        ],
        ..vertices()[0]
    };
    let page = parse_glsl(&page_vertex_glsl(), naga::ShaderStage::Vertex);
    let mut mp = Machine::new(&page, no_fetch());
    let mut page_inside = |f: &Frame| {
        run_page(&mut mp, f, &v);
        let clip = mp.global("gl_Position").floats().to_vec();
        clip[3] > 0.0 && clip[2] >= -clip[3]
    };
    assert!(
        page_inside(&f),
        "the page's near plane trims a linked corner"
    );
    for src in [VRAM_MESH_SHADER_SRC, COLOR_MESH_SHADER_SRC] {
        let native = parse_wgsl(&compose_scene_lit_shader(src));
        let mut mn = Machine::new(&native, no_fetch());
        let (clip, _, _, w) = run_native(&mut mn, &f, &v);
        assert!((clip[2] - NEAR * 0.25).abs() < 1e-3, "{clip:?}");
        assert!(w > NEAR, "the window keeps the corner's own depth {w}");
    }
    f.order = None;
    assert!(!page_inside(&f), "an unlinked corner keeps the plane");
}

/// The PSX vertex snap truncates onto the 320 x 240 stage, rows top-down, as
/// the GTE's `SX` / `SY` are floored: every snapped vertex lands on a whole
/// stage pixel at or up-left of its exact position, less than one pixel away.
#[test]
fn the_psx_snap_truncates_onto_the_stage_grid() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let mut m = Machine::new(&native, no_fetch());
    let mvp = camera(0.3, 2600.0);
    let stage = |clip: &[f32; 3]| {
        let (x, y) = (clip[0] / clip[2], clip[1] / clip[2]);
        ((x * 0.5 + 0.5) * STAGE_W, (0.5 - y * 0.5) * STAGE_H)
    };
    let mut n = 0;
    for v in vertices() {
        let frame = |snap| Frame {
            mvp,
            curve: 0.0,
            snap,
            prim_near: [0.0; 4],
            ground_drop: 0.0,
            order: None,
            gte_sat: [0.0; 2],
            link: None,
            stage_w: 0.0,
        };
        let (exact, rej, _, _) = run_native(&mut m, &frame(false), &v);
        let (snapped, _, _, _) = run_native(&mut m, &frame(true), &v);
        if rej || exact[2] <= 0.0 {
            continue;
        }
        let (ex, ey) = stage(&exact);
        let (sx, sy) = stage(&snapped);
        assert!((sx - sx.round()).abs() < 1e-3 && (sy - sy.round()).abs() < 1e-3);
        assert!(
            (sx - (ex + SNAP_BIAS).floor()).abs() < 1e-3,
            "x {ex} snapped to {sx}"
        );
        assert!(
            (sy - (ey + SNAP_BIAS).floor()).abs() < 1e-3,
            "y {ey} snapped to {sy}"
        );
        n += 1;
    }
    assert!(n > 20, "the grid covers the stage: {n} vertices checked");
}

/// The snap's tie bias (`PSX_SNAP_TIE_BIAS`, a 1024th of a stage pixel).
const SNAP_BIAS: f32 = 0.0009765625;

/// Both hosts read the snap's floor `PSX_SNAP_TIE_BIAS` past a corner's exact
/// stage position: a corner on a whole pixel, a hair under it by either
/// host's float error (the window's per-draw matrix, the page's baked FX
/// stream), snaps to that pixel on both, and one a pixel's worth less the
/// bias under it still floors to the pixel before.
#[test]
fn the_psx_snap_reads_one_tie_bias_on_both_hosts() {
    let consts = js_consts(&site_js("webgl-shaders.js"));
    match consts.get("PSX_SNAP_TIE_BIAS") {
        Some(super::page_glsl::JsConst::Num(v)) => assert_eq!(*v as f32, SNAP_BIAS),
        other => panic!("PSX_SNAP_TIE_BIAS: {other:?}"),
    }
    assert!(
        compose_scene_lit_shader(VRAM_MESH_SHADER_SRC)
            .contains("const PSX_SNAP_TIE_BIAS: f32 = 0.0009765625;"),
        "the native prelude carries the same bias"
    );
}

/// The field ground off retail's vantage: a far-bucket cell - flat (its `z`
/// pair swapped) or sloped (its `x` pair swapped) - and a flat sorted cell
/// are depth-tested on both hosts as the level plane `drop` units beyond the
/// cell's corner farthest from the eye, along each vertex's ray:
/// `w * (h + drop) / d` (less a small share of the vertex's own) for an eye `h` from that corner and the vertex `d`
/// from the eye's height (`legaia_engine_scene::field_ground::dropped_floor_w`
/// / `dropped_floor_ref`; `d = h` on a flat cell), with `x`, `y` and `w`
/// untouched. A sloped sorted cell and an unmarked mesh keep their depth; at
/// drop 0 nothing moves.
#[test]
fn the_dropped_floor_depth_agrees_on_both_hosts() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_vertex_glsl(), naga::ShaderStage::Vertex);
    let mut mn = Machine::new(&native, no_fetch());
    let mut mp = Machine::new(&page, no_fetch());
    let drop = 8.0;
    let (mut n, mut sloped) = (0, 0);
    for mvp in [camera(0.0, 2400.0), camera(0.7, 6000.0)] {
        // The test camera's eye height: its clip `y` row is `-sy * y + 40`.
        let eye_y = 40.0 / -mvp[5];
        for (k, v) in vertices().into_iter().enumerate() {
            let y = v.pos[1];
            let (x0, z0) = (v.pos[0] - 64.0, v.pos[2] - 64.0);
            // The sloped cells' far corner sits 30 units past the vertex, on
            // the far side of it from the eye.
            let far = y + 30.0 * (y - eye_y).signum();
            let (fa, fb, dropped) = match k % 5 {
                0 => ([x0, z0 + 128.0, x0 + 128.0, z0], [y; 4], true),
                1 => ([x0, z0, x0 + 128.0, z0 + 128.0], [y; 4], true),
                2 => ([x0 + 128.0, z0, x0, z0 + 128.0], [y, far, y, y], true),
                3 => ([x0, z0, x0 + 128.0, z0 + 128.0], [y, far, y, y], false),
                _ => ([0.0; 4], [0.0; 4], false),
            };
            let v = Vertex {
                fa,
                fb,
                corners: [[0.0; 4]; 4],
                ..v
            };
            let f = |ground_drop| Frame {
                mvp,
                curve: 0.0,
                snap: false,
                prim_near: [0.0; 4],
                ground_drop,
                order: None,
                gte_sat: [0.0; 2],
                link: None,
                stage_w: 0.0,
            };
            let plain = run_native(
                &mut mn,
                &f(0.0),
                &Vertex {
                    fa: [0.0; 4],
                    fb: [0.0; 4],
                    ..v
                },
            );
            let a = run_native(&mut mn, &f(drop), &v);
            let b = run_page(&mut mp, &f(drop), &v);
            if plain.0[2] <= 1.0 {
                continue;
            }
            assert_eq!(a.0, plain.0, "native moved x / y / w");
            let near = |p: f32, q: f32| (p - q).abs() <= 1e-5 * p.abs().max(1.0);
            assert!(
                b.0.iter().zip(&plain.0).all(|(p, q)| near(*p, *q)),
                "page moved x / y / w"
            );
            let want = if dropped {
                let floor_y = if k % 5 == 2 { far } else { y };
                let h = (floor_y - eye_y).abs();
                let d = (floor_y - eye_y).signum() * (y - eye_y);
                if k % 5 == 2 {
                    sloped += 1;
                    assert!(d < h, "the vertex sits nearer the eye than its far corner");
                } else {
                    n += 1;
                }
                legaia_engine_scene::field_ground::dropped_floor_w(
                    plain.0[2], eye_y, y, floor_y, drop,
                )
            } else {
                plain.0[2]
            };
            for (host, got) in [("native", a.3), ("page", b.3)] {
                assert!(
                    (got - want).abs() <= 3e-4 * want,
                    "{host}: cell {k} depth {got}, want {want}"
                );
            }
        }
    }
    assert!(n > 20, "{n} flat cells checked");
    assert!(sloped > 10, "{sloped} sloped far-bucket cells checked");
}

/// Vertices near and behind the eye, far off to the side: corners whose
/// screen point the GTE's registers saturate (`IR` past `0x7FFF`, `SX` / `SY`
/// past `+-1024`, the divide capped at `SZ < H / 2`), and corners behind the
/// eye whose primitive reaches in front of it, which the GTE seats on screen.
fn saturating_vertices() -> Vec<Vertex> {
    let mut out = Vec::new();
    let mut s: u32 = 0x3C6E_F372;
    let mut rnd = |lo: f32, hi: f32| {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        lo + (hi - lo) * ((s >> 8) as f32 / (1u32 << 24) as f32)
    };
    for k in 0..64 {
        // camera(0, 2400): clip w = z + 2400.
        let w = [rnd(1.0, 40.0), rnd(40.0, 400.0), rnd(-60.0, -1.0)][k % 3];
        let pos = [rnd(-9000.0, 9000.0), rnd(-3000.0, 3000.0), w - 2400.0];
        let n = [3.0, 4.0][k % 2];
        let corners = [
            [pos[0], pos[1], pos[2], n],
            [pos[0] + 300.0, pos[1], pos[2] + rnd(50.0, 500.0), 1.0],
            [pos[0], pos[1] + 200.0, pos[2] + rnd(50.0, 500.0), 1.0],
            [pos[0] + 300.0, pos[1] + 200.0, pos[2] + 600.0, 1.0],
        ];
        out.push(Vertex {
            pos,
            colour: [0x80, 0x60, 0x40],
            fa: [0.0; 4],
            fb: [0.0; 4],
            corners,
        });
    }
    out
}

fn saturating_frames() -> Vec<Frame> {
    let mut out = Vec::new();
    for gte_sat in [[1.0, 352.0], [6.0, 352.0]] {
        for order in [None, Some(0)] {
            out.push(Frame {
                mvp: camera(0.0, 2400.0),
                curve: 0.0,
                snap: true,
                prim_near: [0.0; 4],
                ground_drop: 0.0,
                order,
                gte_sat,
                link: None,
                stage_w: 0.0,
            });
        }
    }
    out
}

/// The GTE's register limits under PSX mode (`gte_saturate_prim` /
/// `gteSaturateClip`): a corner past a register's range lands where retail's
/// packet put it, and a corner behind the eye of a primitive that reaches in
/// front is seated on screen, on both hosts.
#[test]
fn the_gte_register_limits_agree_on_both_hosts() {
    let verts = saturating_vertices();
    let (_, _, diffs) = compare_frames(
        &compose_scene_lit_shader(VRAM_MESH_SHADER_SRC),
        &page_vertex_glsl(),
        &verts,
        &saturating_frames(),
    );
    for d in diffs.iter().take(8) {
        eprintln!("{d}");
    }
    assert!(
        diffs.is_empty(),
        "{} saturating vertices project differently on the two hosts ({} with an order word)",
        diffs.len(),
        diffs.iter().filter(|d| d.contains("order: Some")).count()
    );
    // Not vacuous: the limits move a real share of the corners.
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let mut m = Machine::new(&native, no_fetch());
    let moved = verts
        .iter()
        .filter(|v| {
            let on = saturating_frames()[0];
            let off = Frame {
                gte_sat: [0.0; 2],
                link: None,
                stage_w: 0.0,
                ..on
            };
            run_native(&mut m, &on, v).0 != run_native(&mut m, &off, v).0
        })
        .count();
    assert!(
        moved * 3 >= verts.len(),
        "{moved} of {} corners moved",
        verts.len()
    );
}

/// A frame drawn by entry: both hosts key a primitive inside its integer
/// ordering-table entry (`prim_near_reject::ot_entry`), the earlier-linked
/// nearer, whichever draw it belongs to.
#[test]
fn a_linked_prim_keys_inside_its_entry_on_both_hosts() {
    use legaia_render_kernels::prim_near_reject as pnr;
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_vertex_glsl(), naga::ShaderStage::Vertex);
    let mut mn = Machine::new(&native, no_fetch());
    let mut mp = Machine::new(&page, no_fetch());
    let total = 4000;
    let mvp = camera(0.0, 2400.0);
    for (k, order) in [0u8, 1, crate::DRAW_ORDER_FAR_BUCKETS]
        .into_iter()
        .cycle()
        .take(24)
        .enumerate()
    {
        let n = [3usize, 4][k % 2];
        let z = 900.0 + 611.0 * k as f32;
        let base = [
            [0.0, 0.0, z],
            [200.0, 0.0, z + 37.0],
            [0.0, 150.0, z + 90.0],
            [200.0, 150.0, z + 127.0],
        ];
        // Clip w = z + 2400 under this camera.
        let w: Vec<f32> = base[..n].iter().map(|c| c[2] + 2400.0).collect();
        let shift = if order == crate::DRAW_ORDER_FAR_BUCKETS {
            20
        } else {
            0
        };
        let entry = pnr::ot_entry(&w, order & 1 != 0, 1.0, 2) + shift;
        // A light-source Gouraud row's packet stays at its mean.
        let lit_tsb = u32::from(crate::psx_blend::TSB_LIT_ROW_BIT)
            | u32::from(crate::psx_blend::TSB_GOURAUD_BIT);
        let lit_entry = pnr::ot_entry(&w, false, 1.0, 2) + shift;
        let mut last = f32::MIN;
        // The second primitive of one draw, then the first of a later one.
        for (linked, ordinal) in [(10u32, 0u32), (10, 1), (2000, 0), (3990, 9)] {
            let f = Frame {
                mvp,
                curve: 0.0,
                snap: true,
                prim_near: pnr::shader_params(Some((1.0, 2)), None),
                ground_drop: 0.0,
                order: Some(order),
                gte_sat: [0.0; 2],
                link: Some((linked, total)),
                stage_w: 0.0,
            };
            let mut corners = base.map(|c| [c[0], c[1], c[2], 1.0]);
            corners[0][3] = pnr::prim_ref_count_lane(n as f32, ordinal);
            let depths: Vec<f32> = base[..n]
                .iter()
                .flat_map(|&pos| {
                    let v = Vertex {
                        pos,
                        colour: [0x80; 3],
                        fa: [0.0; 4],
                        fb: [0.0; 4],
                        corners,
                    };
                    let lit = [
                        run_native_with(&mut mn, &f, &v, false, lit_tsb).3,
                        run_page_with(&mut mp, &f, &v, false, lit_tsb).3,
                    ];
                    for d in lit {
                        assert_eq!((d / 16.0).floor() as i32, lit_entry, "{k}: lit {d}");
                    }
                    [run_native(&mut mn, &f, &v).3, run_page(&mut mp, &f, &v).3]
                })
                .collect();
            for d in &depths {
                assert!((d - depths[0]).abs() < 2e-3, "{k}: {depths:?}");
                assert_eq!((d / 16.0).floor() as i32, entry, "{k}: {d}");
            }
            assert!(depths[0] > last, "{k}: later-linked stands deeper");
            last = depths[0] + 2e-3;
        }
    }
}

/// The overworld links by entry too (`camera_frame::prim_link_entries`),
/// its order word and link base above `flags.z`'s occlusion bit on the
/// native host, on its own `SZ` scale and shift 3 with no near reject
/// (`prim_near_reject::shader_params_linked`).
#[test]
fn an_overworld_prim_keys_inside_its_entry_on_both_hosts() {
    use legaia_render_kernels::prim_near_reject as pnr;
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_vertex_glsl(), naga::ShaderStage::Vertex);
    let mut mn = Machine::new(&native, no_fetch());
    let mut mp = Machine::new(&page, no_fetch());
    let total = 2000;
    let mvp = camera(0.0, 2400.0);
    for (k, order) in [0u8, 1].into_iter().cycle().take(16).enumerate() {
        let n = [3usize, 4][k % 2];
        let z = 900.0 + 611.0 * k as f32;
        let base = [
            [0.0, 0.0, z],
            [200.0, 0.0, z + 37.0],
            [0.0, 150.0, z + 90.0],
            [200.0, 150.0, z + 127.0],
        ];
        let w: Vec<f32> = base[..n].iter().map(|c| c[2] + 2400.0).collect();
        let entry = pnr::ot_entry(&w, order & 1 != 0, 1.0, 3);
        let mut last = f32::MIN;
        for (linked, ordinal) in [(10u32, 0u32), (10, 1), (900, 0), (1990, 9)] {
            let f = Frame {
                mvp,
                curve: 1.0,
                snap: true,
                prim_near: pnr::shader_params_linked(None, None, Some((1.0, 3))),
                ground_drop: 0.0,
                order: Some(order),
                gte_sat: [0.0; 2],
                link: Some((linked, total)),
                stage_w: 0.0,
            };
            let mut corners = base.map(|c| [c[0], c[1], c[2], 1.0]);
            corners[0][3] = pnr::prim_ref_count_lane(n as f32, ordinal);
            let depths: Vec<f32> = base[..n]
                .iter()
                .flat_map(|&pos| {
                    let v = Vertex {
                        pos,
                        colour: [0x80; 3],
                        fa: [0.0; 4],
                        fb: [0.0; 4],
                        corners,
                    };
                    [run_native(&mut mn, &f, &v).3, run_page(&mut mp, &f, &v).3]
                })
                .collect();
            for d in &depths {
                assert!((d - depths[0]).abs() < 4e-3, "{k}: {depths:?}");
                assert_eq!((d / 32.0).floor() as i32, entry, "{k}: {d}");
            }
            assert!(depths[0] > last, "{k}: later-linked stands deeper");
            last = depths[0] + 4e-3;
        }
    }
}

/// A wide clean frame keeps the long panel the console's polygon-size limit
/// skips (`prim_near_reject::keep_long`) and still skips one that stands
/// wholly beside the eye; a PSX-mode frame skips both.
#[test]
fn a_wide_clean_frame_keeps_the_long_panel_on_both_hosts() {
    use legaia_render_kernels::prim_near_reject as pnr;
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_vertex_glsl(), naga::ShaderStage::Vertex);
    let mut mn = Machine::new(&native, no_fetch());
    let mut mp = Machine::new(&page, no_fetch());
    let retail = pnr::shader_params(Some((1.0, 3)), Some(256.0));
    let wide = pnr::keep_long(retail, pnr::LongReach::Panels);
    let sky = pnr::keep_long(retail, pnr::LongReach::Sky);
    // A wall 200 units beside the eye, from behind it to `far` ahead.
    let wall = |far: f32| {
        [
            [200.0, -400.0, -2600.0],
            [200.0, -400.0, far - 2400.0],
            [200.0, 400.0, -2600.0],
            [200.0, 400.0, far - 2400.0],
        ]
    };
    for (far, params, snap, kept) in [
        (4000.0, retail, false, false),
        (4000.0, wide, false, true),
        (850.0, wide, false, true),
        (700.0, wide, false, false),
        (4000.0, wide, true, false),
        (4000.0, sky, false, false),
        (9000.0, sky, false, true),
        (9000.0, sky, true, false),
    ] {
        let c = wall(far);
        let depths = c.map(|p| p[2] + 2400.0);
        assert_eq!(pnr::long_kept(params, &depths), kept || snap);
        let f = Frame {
            mvp: camera(0.0, 2400.0),
            curve: 0.0,
            snap,
            prim_near: params,
            ground_drop: 0.0,
            order: None,
            gte_sat: [0.0; 2],
            link: None,
            stage_w: 0.0,
        };
        let mut corners = c.map(|p| [p[0], p[1], p[2], 1.0]);
        corners[0][3] = 4.0;
        // The far corner stands in front of the eye: a kept one projects.
        let v = Vertex {
            pos: c[1],
            colour: [0x80; 3],
            fa: [0.0; 4],
            fb: [0.0; 4],
            corners,
        };
        let native = run_native(&mut mn, &f, &v);
        let page = run_page(&mut mp, &f, &v);
        assert_eq!(native.1, page.1, "{far} {params:?} {snap}");
        assert_eq!(!native.1, kept, "{far} {params:?} {snap}");
    }
}

/// A clean frame keeps the battle ground's tile under the lens, which the
/// console's polygon-size limit skips and which would leave a black corner in a
/// wide view. The same tile of a field sheet pinned behind the frame, and a
/// PSX-mode frame's, still go.
#[test]
fn a_clean_frame_keeps_the_battle_ground_under_the_lens_on_both_hosts() {
    use legaia_render_kernels::prim_near_reject as pnr;
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_vertex_glsl(), naga::ShaderStage::Vertex);
    let mut mn = Machine::new(&native, no_fetch());
    let mut mp = Machine::new(&page, no_fetch());
    // From behind the eye to 850 ahead of it, 100 under it.
    let tile = [
        [-700.0, 100.0, -2600.0, 4.0],
        [700.0, 100.0, -2600.0, 1.0],
        [-700.0, 100.0, -1550.0, 1.0],
        [700.0, 100.0, -1550.0, 1.0],
    ];
    let v = Vertex {
        pos: [-700.0, 100.0, -1550.0],
        colour: [0x80; 3],
        fa: [0.0; 4],
        fb: [0.0; 4],
        corners: tile,
    };
    for (scale, pinned, snap, kept) in [
        (1.0, true, false, true),
        (1.0, false, false, false),
        (6.0, true, false, false),
        (1.0, true, true, false),
    ] {
        let mut mvp = camera(0.0, 2400.0);
        if pinned {
            // `pin_to_far_bucket`: the depth row a sliver of the `w` row.
            for col in mvp.as_chunks_mut::<4>().0 {
                col[2] = col[3] * 1.0e-6;
            }
        }
        let f = Frame {
            mvp,
            curve: 0.0,
            snap,
            prim_near: pnr::shader_params(Some((scale, 3)), Some(256.0 * scale)),
            ground_drop: 0.0,
            order: None,
            gte_sat: [0.0; 2],
            link: None,
            stage_w: 0.0,
        };
        mp.set_uniform("u_far_slice", Val::I(vec![i32::from(pinned)]));
        let (native, page) = (run_native(&mut mn, &f, &v), run_page(&mut mp, &f, &v));
        assert_eq!(native.1, page.1, "{scale} {pinned} {snap}");
        assert_eq!(!native.1, kept, "{scale} {pinned} {snap}");
    }
}

/// A flat textured quad drawn both sides drops when its first half has no
/// area on the packet's whole corners
/// (`prim_near_reject::masked_flat_quad_dropped`), on a PSX-mode frame of both
/// hosts. Any other packet kind, a quad of one side and a clean frame keep it.
#[test]
fn a_masked_flat_quad_edge_on_drops_on_both_hosts() {
    use legaia_render_kernels::prim_near_reject as pnr;
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_vertex_glsl(), naga::ShaderStage::Vertex);
    let mut mn = Machine::new(&native, no_fetch());
    let mut mp = Machine::new(&page, no_fetch());
    const FLAT: u32 = crate::psx_blend::TSB_FLAT_QUAD_BIT as u32;
    const GOURAUD: u32 = crate::psx_blend::TSB_GOURAUD_BIT as u32;
    // `rise` lifts the third corner off the first two's row.
    let quad = |rise: f32| {
        [
            [0.0, 100.0, 0.0],
            [-150.0, 100.0, 0.0],
            [220.0, 100.0 + rise, 0.0],
            [10.0, 200.0, 0.0],
        ]
    };
    let mut dropped = 0;
    for gte in [[0.0; 2], [1.0, 256.0]] {
        for (rise, masked, kind, snap) in [
            (0.0, true, FLAT, true),
            (90.0, true, FLAT, true),
            (0.0, false, FLAT, true),
            (0.0, true, GOURAUD, true),
            (0.0, true, FLAT | GOURAUD, true),
            (0.0, true, FLAT, false),
        ] {
            let c = quad(rise);
            let f = Frame {
                mvp: camera(0.0, 2400.0),
                curve: 0.0,
                snap,
                prim_near: pnr::shader_params(Some((1.0, 2)), Some(256.0)),
                ground_drop: 0.0,
                order: None,
                gte_sat: gte,
                link: None,
                stage_w: 0.0,
            };
            let mut corners = c.map(|p| [p[0], p[1], p[2], 1.0]);
            let mark = if masked { pnr::MASKED_QUAD } else { 0 };
            corners[0][3] = pnr::prim_ref_count_lane(4.0, 7 | mark);
            let want = rise == 0.0 && masked && kind == FLAT && snap;
            for pos in c {
                let v = Vertex {
                    pos,
                    colour: [0x80; 3],
                    fa: [0.0; 4],
                    fb: [0.0; 4],
                    corners,
                };
                let n = run_native_with(&mut mn, &f, &v, false, 0x80 | kind);
                let p = run_page_with(&mut mp, &f, &v, false, 0x80 | kind);
                assert_eq!(n.1, want, "native {rise} {masked} {kind:#x} {snap} {gte:?}");
                assert_eq!(p.1, want, "page {rise} {masked} {kind:#x} {snap} {gte:?}");
                dropped += usize::from(want);
            }
        }
    }
    assert_eq!(dropped, 8);
}

/// Both vertex stages' `H / SZ` quotient is the GTE's own divide
/// (`legaia_render_kernels::gte::divide::gte_divide`), table, rounding and cap.
#[test]
fn both_hosts_divide_as_the_gte_does() {
    use legaia_render_kernels::gte::divide::gte_divide;
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_vertex_glsl(), naga::ShaderStage::Vertex);
    let mut mn = Machine::new(&native, no_fetch());
    let mut mp = Machine::new(&page, no_fetch());
    let (fnn, fnp) = (mn.function("gte_quotient"), mp.function("gteQuotient"));
    for h in [256u16, 321, 512, 1084] {
        for sz in (1u32..0x10000).step_by(61).chain([1, 128, 0x7FFF, 0xFFFF]) {
            let want = gte_divide(h, sz as u16).0;
            let int = |v: Option<Val>| match v.expect("quotient") {
                Val::U(v) => i64::from(v[0]),
                Val::I(v) => i64::from(v[0]),
                other => panic!("{other:?}"),
            };
            let n = mn.call(fnn, vec![Val::u(&[u32::from(h)]), Val::u(&[sz])]);
            assert_eq!(int(n.ok().flatten()), want, "native {h} / {sz}");
            let args = vec![Val::I(vec![i32::from(h)]), Val::I(vec![sz as i32])];
            let p = mp.call(fnp, args);
            assert_eq!(int(p.ok().flatten()), want, "page {h} / {sz}");
        }
    }
}

/// The sink both vertex stages take back out of a ground cell is the one the
/// walk-ground mesh is built with.
#[test]
fn the_ground_sink_is_the_meshs_own() {
    let want = format!("GROUND_SINK: f32 = {:?};", 0.4f32);
    assert!(VRAM_MESH_SHADER_SRC.contains(&format!("const {want}")));
    assert!(page_vertex_glsl().contains("const float GROUND_SINK = 0.4;"));
    let src = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../engine-scene/src/coplanar_draws.rs"
    );
    let src = std::fs::read_to_string(src).expect("engine-scene source");
    assert!(src.contains(&format!("pub const {want}")));
}

/// PSX mode under a retail camera (`Renderer::set_gte_camera` /
/// the page's `u_gte_draw`): a draw's clip matrix carries the whole registers
/// retail loads for it (`GteDrawCamera::whole_register_matrix`), and the
/// vertex stage runs `MVMVA` in integers (`gte_mvmva` / `gteMvmva`). Both
/// hosts land every whole corner on the same point, and the integer path is
/// some land off the point the host's own `f32` matrix puts them.
#[test]
fn the_whole_register_path_agrees_on_both_hosts() {
    use legaia_engine_camera::psx_camera::{FieldCameraView, camera_rotation_q12, psx_projection};
    use legaia_render_kernels::gte::{GteDrawCamera, GtePlacement};
    let a = |v: f32| v * std::f32::consts::TAU / 4096.0;
    let view = FieldCameraView {
        pitch: a(450.0),
        yaw: a(92.0),
        roll: 0.0,
        h: 512.0,
        tr_eye: [-85.0 / 6.0, 554.0 / 6.0, 10953.0 / 6.0],
        focus: [2854.0, -32.0, 1808.0],
    };
    let cam = GteDrawCamera::from_field_view(&view, 6.0);
    let vp = glam::Mat4::from_cols_array(&psx_projection(view.h, 4.0 / 3.0))
        * glam::Mat4::from_translation(view.tr_eye.into())
        * glam::Mat4::from_cols_array(&camera_rotation_q12(view.pitch, view.yaw, view.roll))
        * glam::Mat4::from_translation(-glam::Vec3::from(view.focus));
    let model = glam::Mat4::from_translation(glam::Vec3::new(2777.0, -64.0, 2301.0));
    let whole = cam
        .whole_register_matrix(&(vp * model), GtePlacement::Actor)
        .expect("a whole placement");
    let frame = Frame {
        mvp: whole.to_cols_array(),
        curve: 0.0,
        snap: true,
        prim_near: [0.0; 4],
        ground_drop: 0.0,
        order: None,
        gte_sat: [6.0, view.h],
        link: None,
        stage_w: 0.0,
    };
    let float_frame = Frame {
        mvp: (vp * model).to_cols_array(),
        ..frame
    };
    let focus = [
        cam.focus[0] as f32,
        cam.focus[1] as f32,
        cam.focus[2] as f32,
        1.0,
    ];
    let eye = [cam.eye[0] as f32, cam.eye[1] as f32, cam.eye[2] as f32, 0.0];
    let mut verts = Vec::new();
    let mut s: u32 = 0x1234_5678;
    let mut rnd = |lo: i32, hi: i32| {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        lo + ((s >> 8) % (hi - lo) as u32) as i32
    };
    for _ in 0..48 {
        let pos = [
            rnd(-600, 600) as f32,
            rnd(-300, 100) as f32,
            rnd(-600, 600) as f32,
        ];
        let corners = [
            [pos[0], pos[1], pos[2], 3.0],
            [pos[0] + 64.0, pos[1], pos[2], 1.0],
            [pos[0], pos[1], pos[2] + 64.0, 1.0],
            [0.0; 4],
        ];
        verts.push(Vertex {
            pos,
            colour: [0x80, 0x80, 0x80],
            fa: [0.0; 4],
            fb: [0.0; 4],
            corners,
        });
    }
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_vertex_glsl(), naga::ShaderStage::Vertex);
    let mut mn = Machine::new(&native, no_fetch());
    let mut mp = Machine::new(&page, no_fetch());
    let (mut moved, mut diffs) = (0, Vec::new());
    for v in &verts {
        let words = |m: &mut Machine<'_>, on: bool| {
            m.set_uniform("gte_focus", Val::f(&if on { focus } else { [0.0; 4] }));
            m.set_uniform("gte_eye", Val::f(&eye));
        };
        // The host's own `f32` matrix, which the frame's words replace.
        words(&mut mn, false);
        let floats = run_native(&mut mn, &float_frame, v).0;
        words(&mut mn, true);
        let n = run_native(&mut mn, &frame, v).0;
        mp.set_uniform("u_gte_draw", Val::I(vec![1]));
        mp.set_uniform("u_gte_mvp", mat(&frame.mvp));
        mp.set_uniform("u_gte_focus", Val::f(&focus));
        mp.set_uniform("u_gte_eye", Val::f(&eye));
        let p = run_page(&mut mp, &frame, v).0;
        if n != floats {
            moved += 1;
        }
        let close = n
            .iter()
            .zip(p.iter())
            .all(|(a, b)| (a - b).abs() <= 1e-4 * a.abs().max(1.0));
        if !close {
            diffs.push(format!("{:?}: native {n:?} page {p:?}", v.pos));
        }
    }
    for d in diffs.iter().take(8) {
        eprintln!("{d}");
    }
    assert!(diffs.is_empty(), "{} whole corners land apart", diffs.len());
    assert!(
        moved > 0,
        "the whole registers moved no corner off the f32 matrix's"
    );
}

/// A widened PSX stage (`psx_stage_w`): the projection narrows clip `x` by
/// `320` over the stage's width and both hosts read the GTE's `SX` back as
/// retail's, so every corner lands on the 4:3 stage's pixel plus the
/// widening's half - whole pixels, through the snap and the register limits
/// - and the page draws each corner where the window does.
#[test]
fn a_widened_stage_keeps_retails_screen_points_on_both_hosts() {
    let narrowed = |m: [f32; 16], w: f32| {
        let mut m = m;
        for c in 0..4 {
            m[c * 4] *= STAGE_W / w;
        }
        m
    };
    let mut verts = saturating_vertices();
    verts.extend(vertices());
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let mut mn = Machine::new(&native, no_fetch());
    let stage_x = |clip: [f32; 3], w: f32| (clip[0] / clip[2] * 0.5 + 0.5) * w;
    let (mut checked, mut off) = (0, Vec::new());
    for gte_sat in [[0.0, 0.0], [1.0, 352.0], [6.0, 352.0]] {
        let base = Frame {
            mvp: camera(0.3, 2400.0),
            curve: 0.0,
            snap: true,
            prim_near: [0.0; 4],
            ground_drop: 0.0,
            order: None,
            gte_sat,
            link: None,
            stage_w: 0.0,
        };
        // 640 narrows by exactly a half, so the two frames' matrices are the
        // same numbers and any difference is the stage's.
        let wide = Frame {
            mvp: narrowed(base.mvp, 640.0),
            stage_w: 640.0,
            ..base
        };
        for v in &verts {
            let a = run_native(&mut mn, &base, v);
            let b = run_native(&mut mn, &wide, v);
            if a.1 || b.1 || a.0[2] <= 0.0 {
                continue;
            }
            checked += 1;
            let (xa, xb) = (stage_x(a.0, STAGE_W), stage_x(b.0, 640.0));
            if (xb - xa - 160.0).abs() > 1e-3 || (a.0[1] / a.0[2] - b.0[1] / b.0[2]).abs() > 1e-6 {
                off.push(format!("{gte_sat:?} {:?}: 4:3 {xa} widened {xb}", v.pos));
            }
        }
    }
    for d in off.iter().take(8) {
        eprintln!("{d}");
    }
    assert!(checked > 40, "only {checked} corners on screen");
    assert!(off.is_empty(), "{} corners left retail's pixel", off.len());
    // The page agrees at an uneven widening too.
    let mut frames = Vec::new();
    for gte_sat in [[0.0, 0.0], [1.0, 352.0], [6.0, 352.0]] {
        for w in [426.0, 640.0] {
            frames.push(Frame {
                mvp: narrowed(camera(0.3, 2400.0), w),
                curve: 0.0,
                snap: true,
                prim_near: [0.0; 4],
                ground_drop: 0.0,
                order: None,
                gte_sat,
                link: None,
                stage_w: w,
            });
        }
    }
    let (_, _, diffs) = compare_frames(
        &compose_scene_lit_shader(VRAM_MESH_SHADER_SRC),
        &page_vertex_glsl(),
        &verts,
        &frames,
    );
    for d in diffs.iter().take(8) {
        eprintln!("{d}");
    }
    assert!(
        diffs.is_empty(),
        "{} widened corners land apart",
        diffs.len()
    );
}

/// PSX mode in battle: a GTE-placed effect corner reaches the stage as the
/// whole eye point retail's `RTPS` holds, under the camera's projection
/// alone (`ActorGtePlace::eye_projection`). Both hosts read it back as
/// itself and land it on the pixel the GTE's divide writes, under the
/// fixed-point camera whose q3.12 rows are not orthonormal.
#[test]
fn a_battle_eye_point_lands_on_the_gte_pixel_on_both_hosts() {
    use legaia_engine_camera::projection::BattleCamPose;
    use legaia_render_kernels::gte::{ActorGtePlace, gte_divide};
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_vertex_glsl(), naga::ShaderStage::Vertex);
    let mut mn = Machine::new(&native, no_fetch());
    let mut mp = Machine::new(&page, no_fetch());
    // No frame camera words: the battle stages none.
    mn.set_uniform("gte_focus", Val::f(&[0.0; 4]));
    mn.set_uniform("gte_eye", Val::f(&[0.0; 4]));
    mp.set_uniform("u_gte_focus", Val::f(&[0.0; 4]));
    mp.set_uniform("u_gte_eye", Val::f(&[0.0; 4]));
    // The page hands a draw its own clip matrix as `u_gte_mvp`.
    mp.set_uniform("u_gte_draw", Val::I(vec![1]));
    let mut s: u32 = 0x1234_5678;
    let mut rnd = |lo: i32, hi: i32| {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        lo + ((s >> 8) % (hi - lo) as u32) as i32
    };
    for (pitch, yaw, stage_w) in [
        (300.0, 1500.0, 0.0),
        (77.0, 3011.0, 0.0),
        (300.0, 1500.0, 426.0),
    ] {
        let pose = BattleCamPose {
            pitch,
            yaw,
            roll: 0.0,
            tr: [12.0, 900.0, 6000.0],
            focus: [200.0, -50.0, -300.0],
        };
        let place = ActorGtePlace::battle(&pose);
        let aspect = if stage_w > 0.0 {
            stage_w / 240.0
        } else {
            4.0 / 3.0
        };
        let fx = glam::Mat4::from_cols_array(&battle_vp_q12(&pose, aspect))
            * glam::Mat4::from_scale(glam::Vec3::splat(4.0));
        let eye_mvp = place.eye_projection(&fx.to_cols_array()).unwrap();
        let frame = Frame {
            mvp: eye_mvp,
            curve: 0.0,
            snap: true,
            prim_near: [0.0; 4],
            ground_drop: 0.0,
            order: None,
            gte_sat: [1.0, 256.0],
            link: None,
            stage_w,
        };
        let half_w = if stage_w > 0.0 { stage_w * 0.5 } else { 160.0 };
        for _ in 0..64 {
            let e = [rnd(-400, 400), rnd(-300, 300), rnd(200, 3000)];
            let tri = [e, [e[0] + 40, e[1], e[2] + 3], [e[0], e[1] + 40, e[2] - 5]]
                .map(|e| e.map(|c| c as f32));
            let v = Vertex {
                pos: tri[0],
                colour: [0x80; 3],
                fa: [0.0; 4],
                fb: [0.0; 4],
                corners: [
                    [tri[0][0], tri[0][1], tri[0][2], 3.0],
                    [tri[1][0], tri[1][1], tri[1][2], 1.0],
                    [tri[2][0], tri[2][1], tri[2][2], 1.0],
                    [0.0; 4],
                ],
            };
            let q = gte_divide(256, e[2] as u16).0;
            let want = [
                160 + ((i64::from(e[0]) * q) >> 16),
                114 + ((i64::from(e[1]) * q) >> 16),
            ];
            let n = run_native(&mut mn, &frame, &v);
            mp.set_uniform("u_gte_mvp", mat(&frame.mvp));
            let p = run_page(&mut mp, &frame, &v);
            for (host, o) in [("native", n), ("page", p)] {
                let px = [
                    o.0[0] / o.0[2] * half_w + 160.0,
                    (1.0 - o.0[1] / o.0[2]) * 120.0,
                ];
                assert!(
                    (px[0] - want[0] as f32).abs() < 0.01 && (px[1] - want[1] as f32).abs() < 0.01,
                    "{host}: eye point {e:?} drew at {px:?}, the GTE writes {want:?}"
                );
            }
        }
    }
}

/// `battle_vp` over the GTE's q3.12 camera rotation, as PSX mode draws it
/// (`psx_camera::set_fixed_point`, a process-wide switch a test leaves be).
fn battle_vp_q12(pose: &legaia_engine_camera::projection::BattleCamPose, aspect: f32) -> [f32; 16] {
    use legaia_engine_camera::psx_camera::{WORLD_FLIP, camera_rotation_q12, psx_projection};
    let a = |v: f32| v * std::f32::consts::TAU / 4096.0;
    let f = pose.focus.map(|c| c * 4.0);
    (glam::Mat4::from_cols_array(&psx_projection(
        legaia_engine_camera::projection::GTE_H,
        aspect,
    )) * glam::Mat4::from_translation(pose.tr.into())
        * glam::Mat4::from_cols_array(&camera_rotation_q12(
            a(pose.pitch),
            a(pose.yaw),
            a(pose.roll),
        ))
        * glam::Mat4::from_translation(-glam::Vec3::from(f))
        * glam::Mat4::from_cols_array(&WORLD_FLIP))
    .to_cols_array()
}

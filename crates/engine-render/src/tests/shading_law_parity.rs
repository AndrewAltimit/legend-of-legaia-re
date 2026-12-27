//! Shading-law parity: the native renderer's WGSL against the browser play
//! page's GLSL, evaluated, not compared as text.
//!
//! The two hosts write the field mesh shading law twice - the VRAM-mesh and
//! colour-mesh pipelines in WGSL here, one fragment shader in GLSL in
//! `site/js/webgl-shaders.js` - and no compiler relates them. This test
//! parses both into naga IR (the page's template resolved against its own
//! JS constants and re-declared as GLSL 4.50 bindings, with no law line
//! touched), runs them on the CPU through `shader_eval`, and pushes one grid
//! of inputs through each: every CLUT word of a grid page through a CLUT row
//! the prologue's palette law reaches and one it does not, packet colours
//! across the `0x80` neutral, both prim families, the opaque pass and each
//! ABR mode's blend pass (composited through each host's blend state), the
//! colour grade, the palette collapse, the view-depth cue ramp and the
//! 15-bit dither over a 4x4 pixel block. Outputs must agree to float
//! rounding; under the dither a value exactly on a 5-bit boundary may land
//! one step apart (the native law divides the colour byte by 128, the page
//! multiplies the normalised colour by 255 / 128), and those are counted
//! and bounded.
//!
//! The native side is the scene pipelines (the real point-light and
//! occlusion layer); with that block zeroed they are the single-mesh
//! pipelines exactly. A second grid raises the enhancement layer at its
//! enabled settings (both hosts default it on): the key light, screen pool,
//! ambient floor, emissive gain, window glow and two point lights, the
//! occlusion fade's screen-door decision, and the object-effect clip through
//! the native f16 packing. Each host stages it in its own frame: the page's
//! world is `(x, -y, z)` and its fade pixels count rows from the bottom.
//!
//! The lights' shadows run on their own grid. Each host samples maps it
//! rendered under its own light matrix and clip conventions (wgpu rows
//! top-down with NDC depth, GL rows bottom-up with `(z + 1) / 2`), so the
//! mock renders one occluder per light into each host's layer through that
//! host's own matrix - the window's `light_view_proj`, the page's matrix
//! transcribed and pinned as text - and both sample it through the
//! comparison filter both state (linear, clamp to edge, `LessEqual`).
//!
//! Out of the grid: the constant depth cue (`MeshUniforms.depth_cue.a`
//! with the ramp off - no production caller stages it, and the page has no
//! such arm).

use crate::shaders::{
    COLOR_MESH_SHADER_SRC, VRAM_MESH_SHADER_SRC, compose_psx_shader, compose_scene_lit_shader,
};
use std::collections::HashMap;

use super::page_glsl::{es300_to_450, js_consts, parse_wgsl, site_js, template};

/// The page's one field-mesh fragment shader (`FS_SRC`), materialised.
pub(super) fn page_fragment_glsl() -> String {
    let consts = js_consts(&site_js("webgl-shaders.js"));
    es300_to_450(&template(&consts, "FS_SRC"))
}

fn parse_glsl(src: &str) -> naga::Module {
    super::page_glsl::parse_glsl(src, naga::ShaderStage::Fragment)
}

#[test]
fn both_shader_texts_parse() {
    let _ = parse_wgsl(&compose_psx_shader(VRAM_MESH_SHADER_SRC));
    let _ = parse_wgsl(&compose_psx_shader(COLOR_MESH_SHADER_SRC));
    let _ = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let _ = parse_wgsl(&compose_scene_lit_shader(COLOR_MESH_SHADER_SRC));
    let _ = parse_glsl(&page_fragment_glsl());
}

/// The affine emulation's build (`shaders::with_affine_emulation`) parses
/// and validates under both compositions, with no `linear` varying left.
#[test]
fn affine_emulation_builds_validate() {
    use crate::shaders::with_affine_emulation;
    for compose in [compose_psx_shader, compose_scene_lit_shader] {
        let off = compose(VRAM_MESH_SHADER_SRC);
        assert!(off.contains("const AFFINE_EMULATION: u32 = 0u;"));
        let src = with_affine_emulation(off.clone(), 1);
        assert!(src.contains("const AFFINE_EMULATION: u32 = 1u;"));
        assert!(!src.contains("@interpolate(linear) uv_affine"));
        assert_eq!(src.matches("let in = affine_inputs(in_raw);").count(), 2);
        // The vertex stage's Adreno structure (`vs_main`): each colour stage
        // read back into a local, the flat channel written from gated branches.
        assert!(src.contains("let diag_after_overworld = out.prim_color;"));
        assert!(src.contains("let diag_after_cue = out.prim_color;"));
        assert!(src.contains("out.prim_color_flat = diag_after_cue;"));
        let module = parse_wgsl(&src);
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("affine emulation: {e:?}"));
        assert_eq!(with_affine_emulation(off.clone(), 0), off);
    }
}

/// Every fragment entry that reads a screen-linear varying opens on
/// `affine_inputs` in the emulated build. One that does not reads each value
/// times `1 / w`: the ambient-occlusion pre-pass sampled the wrong texels so
/// on a phone, and a plant's clear corners shaded the ground as a solid card.
#[test]
fn every_entry_of_the_affine_emulation_is_opened() {
    use crate::renderer::{ssao, stage_fx_source, stage_key_vram_source};
    use crate::shaders::with_affine_emulation;
    let mut opened = 0;
    for (label, src) in [
        ("scene", compose_scene_lit_shader(VRAM_MESH_SHADER_SRC)),
        ("ssao prepass", ssao::prepass_vram_source()),
        ("stage key", stage_key_vram_source()),
        ("stage effect", stage_fx_source()),
    ] {
        let src = with_affine_emulation(src, 1);
        parse_wgsl(&src);
        for entry in src.split("@fragment").skip(1) {
            let body = &entry[..entry.find("\n}").expect("an entry ends")];
            let reads = ["in.uv_affine", "in.prim_bary", "in.prim_color."]
                .iter()
                .any(|v| body.contains(v));
            let opens = body.contains("let in = affine_inputs(in_raw);");
            assert!(opens || !reads, "{label}: {}", &body[..60.min(body.len())]);
            opened += usize::from(opens);
        }
    }
    assert!(opened >= 3, "{opened}");
}

/// The blend pass's foreground is the GPU's truncated 5-bit channel on both
/// hosts: `floor(texel5 * colour / 128)`. A dim texel under a dim colour
/// adds nothing, and an exact step keeps its value.
#[test]
fn the_blend_foreground_truncates_to_five_bits_on_both_hosts() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_fragment_glsl());
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut machines = [
        Machine::new(&native, no_fetch()),
        Machine::new(&page, no_fetch()),
    ];
    // `(texel5, colour byte)` -> the GPU's 5-bit foreground.
    let cases: [(u32, u32, u32); 5] = [
        (1, 0x40, 0),
        (10, 0x30, 3),
        (10, 0x60, 7),
        (16, 0x80, 16),
        (31, 0xFF, 31),
    ];
    for m in &mut machines {
        let f = m.function("psx_blend_foreground");
        for &(t5, c, want) in &cases {
            let x = t5 as f32 / 31.0 * c as f32 / 128.0;
            let out = m
                .call(f, vec![Val::f(&[x, x, x])])
                .ok()
                .flatten()
                .expect("foreground");
            let got = (out.floats()[0] * 31.0).round() as u32;
            assert_eq!(got, want, "texel5 {t5} colour {c:#x}");
        }
    }
}

/// A dithered textured draw blends at the GPU's precision: the 5-bit texel
/// times the colour byte, `(t5 * c8) >> 4`, an 8-bit value - not the texel's
/// display expansion `t5 * 255 / 31`, which reads up to `t5 / 4` levels
/// brighter (`t5 = 31` at `0x80`: `248`, not `255`).
#[test]
fn the_dithered_modulate_takes_the_texel_at_five_bits() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut m = Machine::new(&native, no_fetch());
    let f = m.function("psx_modulate_gpu");
    // `(texel5, colour byte)` -> the GPU's 8-bit value.
    for (t5, c, want) in [
        (31u32, 0x80u32, 248u32),
        (16, 0x80, 128),
        (10, 0x60, 60),
        (31, 0xFF, 255),
        (1, 0x08, 0),
    ] {
        let texel = t5 as f32 / 31.0;
        let out = m
            .call(f, vec![Val::f(&[texel; 3]), Val::f(&[c as f32; 3])])
            .ok()
            .flatten()
            .expect("modulate");
        assert_eq!(
            (out.floats()[0] * 255.0).round() as u32,
            want,
            "texel5 {t5} colour {c:#x}"
        );
    }
}

/// The PCSX-Redux instrument's two rules: its dither table rounds a channel
/// up when the low three bits pass `{7,0,6,1, 2,5,3,4, 1,6,0,7, 4,3,5,2}`
/// (an offset of `0..7`, the console's `-4..3`), and a Gouraud blend's
/// foreground rounds on the same table. Over a 4x4 block the instrument's
/// mean is the 8-bit value itself, the console's half a step under it.
#[test]
fn the_pcsx_redux_instrument_rounds_where_the_console_floors() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut m = Machine::new(&native, no_fetch());
    let dither = m.function("psx_dither");
    let fg = m.function("psx_blend_foreground_pcsx");
    let c8 = 100.0f32; // 12 steps and 4 levels.
    let (mut console, mut pcsx, mut blend) = (0u32, 0u32, 0u32);
    for y in 0..4 {
        for x in 0..4 {
            let frag = [x as f32 + 0.5, y as f32 + 0.5];
            let mut run = |rule: f32| -> u32 {
                let out = m
                    .call(
                        dither,
                        vec![Val::f(&[c8 / 255.0; 3]), Val::f(&frag), Val::f(&[rule])],
                    )
                    .ok()
                    .flatten()
                    .expect("dither");
                (out.floats()[0] * 255.0).round() as u32 >> 3
            };
            console += run(1.0);
            pcsx += run(2.0);
            let out = m
                .call(fg, vec![Val::f(&[c8 / 248.0; 3]), Val::f(&frag)])
                .ok()
                .flatten()
                .expect("foreground");
            blend += (out.floats()[0] * 31.0).round() as u32;
        }
    }
    // 100 = 12.5 steps: the table rounds half the block up, the console's
    // offsets reach the next step on none of it.
    assert_eq!(pcsx, 12 * 16 + 8, "pcsx dither");
    assert_eq!(blend, 12 * 16 + 8, "pcsx foreground");
    assert_eq!(console, 12 * 16, "console dither");
}

// ---- the shared scene state, staged into each host's uniforms ----

const STAGE_W: f32 = 320.0;
const STAGE_H: f32 = 240.0;

/// One scene's shading state, in the engine's terms; each host's staging
/// below turns it into that shader's uniforms.
#[derive(Clone, Copy, Debug)]
struct SceneState {
    /// Colour grade `(tint rgb, strength)`; strength 0 = identity.
    grade: [f32; 4],
    /// Prologue palette collapse `(screen tint rgb, enable)`.
    palette: [f32; 4],
    /// View-depth cue ramp `(near_z, far_z, max_ir0)`, or none.
    ramp: Option<[f32; 3]>,
    /// DPCS far colour, display 0..1.
    far: [f32; 3],
    /// PSX mode: every write cut to 5 bits.
    psx: bool,
    /// The draw mode's dither bit, under PSX mode.
    dither: bool,
    /// The enhancement layer this frame stages, or none (the faithful path).
    enh: Option<&'static Enhance>,
}

impl SceneState {
    /// The PSX word both hosts stage (`psx_params` / `u_psx`).
    fn psx_word(&self) -> [f32; 4] {
        let on = |b: bool| if b { 1.0 } else { 0.0 };
        [STAGE_W, STAGE_H, on(self.psx), on(self.psx && self.dither)]
    }
}

/// One frame's enhancement layer, in the engine's (retail Y-down) frame -
/// what `scene_lighting::LightingMood::uniforms`, the scene-light pick, the
/// occlusion fade and the object-effect clip hand each host.
#[derive(Debug)]
struct Enhance {
    /// Key light direction (unit), key colour x strength, pool weight.
    key_dir: [f32; 3],
    key_rgb: [f32; 3],
    pool: f32,
    /// Ambient floor and emissive gain.
    ambient: [f32; 3],
    emissive: f32,
    /// The mood's window glow.
    window: f32,
    /// Point lights: world position, radius, gain colour.
    lights: &'static [([f32; 3], f32, [f32; 3])],
    /// The lights' shadows on, sampling maps of `OCCLUDERS`
    /// (`shadow_maps`); off, every light shades unshadowed.
    shadows: bool,
    occl: Option<Occl>,
    /// The object-effect clip `lo <= m . p <= hi`, mesh space.
    clip: Option<([f32; 3], f32, f32)>,
}

/// The occlusion fade's staging, in top-down framebuffer pixels.
#[derive(Debug, Clone, Copy)]
struct Occl {
    focus: [f32; 2],
    focus_z: f32,
    strength: f32,
    radius: f32,
    feet: Option<[f32; 2]>,
    /// The draw is environment the fade leaves solid this frame - it hides
    /// nothing (`Renderer::set_occlusion_fade_draws`): native
    /// `OCCL_WORD_ENV_SOLID` on `flags.z`, the page's `u_occl_allow == 2`.
    solid: bool,
    /// The draw has ground or a roof in it (`FadeHole::Body`): native
    /// `OCCL_WORD_ENV_FADE_BODY`, the page's `u_occl_allow == 3`.
    body: bool,
}

/// The textured CLUT rows the grid draws through: 480 is inside the rect
/// the prologue's CLUT cyclers re-upload, 300 outside it.
const CLUT_ROWS: [u32; 2] = [480, 300];

/// The 8bpp texture page the grid samples (`tsb` page 0, depth bits = 1):
/// row 0 holds the indices `0..=255` in order, so texel `u` is CLUT entry
/// `u`.
const TSB_8BPP: u32 = 1 << 7;
/// The engine's packed ABE (semi-transparency) bit on `tsb` / `blend`.
const ABE: u32 = 0x8000;

/// The CLUT words the grid puts behind each index: the transparent zero,
/// black with STP, the pure primaries, greys, STP-set colours and a spread
/// of mixed words.
fn clut_words() -> Vec<u16> {
    let mut w: Vec<u16> = vec![0x0000, 0x8000, 0x001F, 0x03E0, 0x7C00, 0x7FFF, 0xFFFF];
    for g in [1u16, 8, 15, 16, 24, 31] {
        w.push(g | (g << 5) | (g << 10));
    }
    let mut s: u32 = 0x1234_5678;
    while w.len() < 256 {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        w.push((s >> 16) as u16);
    }
    w
}

fn vram() -> Vec<u16> {
    let mut v = vec![0u16; 1024 * 512];
    for (x, w) in v.iter_mut().take(128).enumerate() {
        let lo = (2 * x) as u16;
        *w = lo | ((lo + 1) << 8);
    }
    let words = clut_words();
    for row in CLUT_ROWS {
        for (i, &w) in words.iter().enumerate() {
            v[row as usize * 1024 + i] = w;
        }
    }
    v
}

fn fetcher(v: std::rc::Rc<Vec<u16>>) -> Box<shader_eval::ImageFetch> {
    Box::new(move |name, x, y| {
        assert!(name == "t_vram" || name == "u_vram", "fetch from {name}");
        let w = v[(y.clamp(0, 511) as usize) * 1024 + x.clamp(0, 1023) as usize];
        [u32::from(w), 0, 0, 1]
    })
}

use super::shader_eval::{self, Machine, Val};

/// One fragment of one prim.
#[derive(Clone, Copy, Debug)]
struct Fragment {
    /// Textured: `Some((cba, tsb, u))`; untextured: `None` (`blend` bits in
    /// `flat_bits`).
    tex: Option<(u32, u32, u32)>,
    flat_bits: u32,
    /// Packet colour bytes.
    colour: [u8; 3],
    /// Top-down stage pixel.
    px: (u32, u32),
    view_z: f32,
    /// `None` for the opaque pass; `Some(abr)` for the blend pass of a
    /// semi-transparent prim drawn with ABR mode `abr`.
    blend: Option<u8>,
    geo: Geometry,
}

/// Where a fragment sits, for the enhancement layer: its world position
/// (retail frame), its mesh-space position with the surface's screen
/// gradients (top-down rows), and its smoothed vertex normal (zero = none).
#[derive(Clone, Copy, Debug)]
struct Geometry {
    world: [f32; 3],
    pos: [f32; 3],
    dpos: ([f32; 3], [f32; 3]),
    normal: [f32; 3],
}

const NO_GEOMETRY: Geometry = Geometry {
    world: [0.0; 3],
    pos: [0.0; 3],
    dpos: ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    normal: [0.0; 3],
};

/// The fragment's output, `None` when it is discarded. Clamped to the
/// framebuffer's 0..1, which is what either host's target stores.
type Out = Option<[f32; 3]>;

fn clamp_out(v: &Val) -> [f32; 3] {
    let f = v.floats();
    [
        f[0].clamp(0.0, 1.0),
        f[1].clamp(0.0, 1.0),
        f[2].clamp(0.0, 1.0),
    ]
}

thread_local! {
    /// The texture filter the grid draws under (`TextureFilter::shader_code`;
    /// 0 = nearest, every test but the filtered grid's).
    static FILTER: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The native renderer: the VRAM-mesh pipeline for a textured fragment, the
/// colour-mesh pipeline for an untextured one, each with the uniforms
/// `Renderer` stages for `scene`.
fn run_native(m: &mut Machine<'_>, scene: &SceneState, frag: &Fragment) -> Out {
    let (ramp, cue_a) = match scene.ramp {
        Some([near, far, max]) => ([near, 1.0 / (far - near), max, 1.0], 0.0),
        None => ([0.0; 4], 0.0),
    };
    m.set_uniform(
        "depth_cue",
        Val::f(&[scene.far[0], scene.far[1], scene.far[2], cue_a]),
    );
    m.set_uniform("psx_params", Val::f(&scene.psx_word()));
    m.set_uniform("grade", Val::f(&scene.grade));
    m.set_uniform("palette", Val::f(&scene.palette));
    m.set_uniform("cue_ramp", Val::f(&ramp));
    stage_native_enhancements(m, scene.enh);
    let filter = FILTER.with(|f| f.get());
    if filter != 0 && scene.enh.is_none() {
        m.set_uniform("tex_window", Val::u(&[filter << 5, 0, 0, 0]));
    }
    let g = &frag.geo;
    m.gradients
        .insert("world_pos".into(), (g.dpos.0.to_vec(), g.dpos.1.to_vec()));
    // The PSX-mode texel row (`psx_sample_uv`) reads the UV's row step; the
    // fragments here are off PSX mode, so its value never reaches a texel.
    m.gradients
        .insert("uv_affine".into(), (vec![0.0; 2], vec![0.0; 2]));
    m.gradients
        .insert("prim_bary".into(), (vec![0.0; 4], vec![0.0; 4]));
    // The PCSX-Redux instrument's flat-polygon test reads the packet colour's
    // width; these fragments run the console's rule, where it never decides.
    m.gradients
        .insert("prim_color".into(), (vec![0.0; 3], vec![0.0; 3]));
    m.gradients
        .insert("color".into(), (vec![0.0; 4], vec![0.0; 4]));
    // The renderer's per-ABR blend pipelines pick the mode's own entry
    // (`psx_blend::blend_entry`).
    let entry = match frag.blend {
        None => "fs_main",
        Some(abr) => crate::psx_blend::blend_entry(abr),
    };
    let f = m.function(entry);
    let ty = f.arguments[0].ty;
    let names = m.struct_member_names(ty);
    let zero = match m.zero(ty) {
        Val::Struct(z) => z,
        _ => unreachable!(),
    };
    let clip = Val::f(&[
        frag.px.0 as f32 + 0.5,
        frag.px.1 as f32 + 0.5,
        0.5,
        1.0 / frag.view_z,
    ]);
    let rgb = frag.colour.map(f32::from);
    let mut vals: HashMap<&str, Val> = HashMap::new();
    vals.insert("clip_pos", clip);
    vals.insert("world_pos", Val::f(&g.pos));
    vals.insert("world_w", Val::f(&g.world));
    vals.insert("normal", Val::f(&g.normal));
    match frag.tex {
        Some((cba, tsb, u)) => {
            vals.insert("uv_affine", Val::f(&[u as f32 + 0.25, 0.25]));
            vals.insert("cba_tsb", Val::u(&[cba, tsb]));
            vals.insert("prim_color", Val::f(&rgb));
        }
        None => {
            vals.insert(
                "color",
                Val::f(&[rgb[0] / 255.0, rgb[1] / 255.0, rgb[2] / 255.0, 1.0]),
            );
            vals.insert("blend", Val::u(&[frag.flat_bits]));
        }
    }
    let arg = shader_eval::by_name(&names, &vals, &zero);
    m.call(f, vec![arg, Val::B(vec![true])])
        .ok()
        .map(|v| clamp_out(&v.expect("fragment colour")))
}

/// The enhancement layer as the native renderer stages it: the mood on
/// `MeshUniforms.light_dir` / `light_color` and the scene-lights block, the
/// lights with their shadows off, the occlusion fade on `flags.z` and the
/// scene-lights block, the clip packed into `tex_window` lanes 1..3.
fn stage_native_enhancements(m: &mut Machine<'_>, enh: Option<&Enhance>) {
    let zero4 = Val::f(&[0.0; 4]);
    let shadows = enh.is_some_and(|e| e.shadows);
    let light = |p: [f32; 3], r: f32, c: [f32; 3]| {
        let vp = if shadows {
            native_light_vp(p, r)
        } else {
            [[0.0; 4]; 4]
        };
        Val::Struct(vec![
            Val::f(&[p[0], p[1], p[2], r]),
            Val::f(&[c[0], c[1], c[2], if shadows { 1.0 } else { 0.0 }]),
            Val::Arr(vp.iter().map(|c| Val::f(c)).collect()),
        ])
    };
    let mut lights = vec![light([0.0; 3], 0.0, [0.0; 3]); 8];
    let Some(e) = enh else {
        m.set_uniform("flags", Val::f(&[0.0, 1.0, 0.0, 0.0]));
        m.set_uniform("light_dir", zero4.clone());
        m.set_uniform("light_color", zero4.clone());
        m.set_uniform("ambient", zero4.clone());
        m.set_uniform("params", zero4.clone());
        m.set_uniform("occl_focus", zero4.clone());
        m.set_uniform("occl_params", zero4.clone());
        m.set_uniform("occl_lift", zero4);
        m.set_uniform("lights", Val::Arr(lights));
        m.set_uniform("tex_window", Val::u(&[0; 4]));
        return;
    };
    m.set_uniform(
        "light_dir",
        Val::f(&[e.key_dir[0], e.key_dir[1], e.key_dir[2], 1.0]),
    );
    m.set_uniform(
        "light_color",
        Val::f(&[e.key_rgb[0], e.key_rgb[1], e.key_rgb[2], e.pool]),
    );
    m.set_uniform(
        "ambient",
        Val::f(&[e.ambient[0], e.ambient[1], e.ambient[2], e.emissive]),
    );
    let (texel, bias) = if e.shadows {
        (
            1.0 / crate::renderer::SHADOW_MAP_DIM as f32,
            crate::renderer::SHADOW_COMPARE_BIAS,
        )
    } else {
        (0.0, 0.0)
    };
    m.set_uniform(
        "params",
        Val::f(&[e.lights.len() as f32, texel, bias, e.window]),
    );
    for (i, (p, r, c)) in e.lights.iter().enumerate() {
        lights[i] = light(*p, *r, *c);
    }
    m.set_uniform("lights", Val::Arr(lights));
    match e.occl {
        Some(o) => {
            let word = if o.solid {
                crate::occlusion_fade::OCCL_WORD_ENV_SOLID
            } else if o.body {
                crate::occlusion_fade::OCCL_WORD_ENV_FADE_BODY
            } else {
                crate::occlusion_fade::OCCL_WORD_ENV_FADE
            };
            m.set_uniform("flags", Val::f(&[0.0, 1.0, word, 0.0]));
            m.set_uniform(
                "occl_focus",
                Val::f(&[o.focus[0], o.focus[1], o.focus_z, o.strength]),
            );
            m.set_uniform("occl_params", Val::f(&occl_params(o)));
            let lift = match o.feet {
                Some(f) => {
                    let a = crate::occlusion_fade::lift_axis(f, o.focus);
                    [f[0], f[1], a[0], a[1]]
                }
                None => [0.0; 4],
            };
            m.set_uniform("occl_lift", Val::f(&lift));
        }
        None => {
            m.set_uniform("flags", Val::f(&[0.0, 1.0, 0.0, 0.0]));
            m.set_uniform("occl_focus", zero4.clone());
            m.set_uniform("occl_params", zero4.clone());
            m.set_uniform("occl_lift", zero4);
        }
    }
    let clip = e
        .clip
        .map(|(mm, lo, hi)| crate::renderer::DrawClip { m: mm, lo, hi });
    let w = crate::renderer::pack_draw_clip(clip);
    m.set_uniform("tex_window", Val::u(&[0, w[0], w[1], w[2]]));
}

/// `(radius_px, min_keep, depth_margin, feather_px)` - the staged
/// `occlusion_fade` constants both hosts send.
fn occl_params(o: Occl) -> [f32; 4] {
    use crate::occlusion_fade as of;
    [
        o.radius,
        of::OCCL_MIN_KEEP,
        of::OCCL_DEPTH_MARGIN,
        of::feather_px(o.radius),
    ]
}

/// The same layer as the play page stages it (`webgl-tmd-frame-state.js`):
/// positions in its (x, -y, z) frame, the fade's pixels in `gl_FragCoord`
/// space (rows from the bottom, so the lift axis's y negated), the clip as
/// plain floats.
fn stage_page_enhancements(m: &mut Machine<'_>, enh: Option<&Enhance>) {
    let zero4 = Val::f(&[0.0; 4]);
    let mut pr = vec![Val::f(&[0.0; 4]); 8];
    let mut col = vec![Val::f(&[0.0; 4]); 8];
    m.set_uniform("u_shadow", zero4.clone());
    m.set_uniform("u_light_vp", Val::Arr(vec![page_mat(&[[0.0; 4]; 4]); 8]));
    let Some(e) = enh else {
        m.set_uniform("u_dyn_dir", zero4.clone());
        m.set_uniform("u_dyn_color", zero4.clone());
        m.set_uniform("u_dyn_ambient", zero4.clone());
        m.set_uniform("u_dyn_window", Val::f(&[0.0]));
        m.set_uniform("u_light_count", Val::I(vec![0]));
        m.set_uniform("u_light_pr", Val::Arr(pr));
        m.set_uniform("u_light_col", Val::Arr(col));
        m.set_uniform("u_occl_allow", Val::I(vec![0]));
        m.set_uniform("u_occl_focus", zero4.clone());
        m.set_uniform("u_occl_params", zero4.clone());
        m.set_uniform("u_occl_lift", zero4.clone());
        m.set_uniform("u_eclip_m", zero4);
        m.set_uniform("u_eclip_b", Val::f(&[0.0; 2]));
        return;
    };
    m.set_uniform(
        "u_dyn_dir",
        Val::f(&[e.key_dir[0], e.key_dir[1], e.key_dir[2], 1.0]),
    );
    m.set_uniform(
        "u_dyn_color",
        Val::f(&[e.key_rgb[0], e.key_rgb[1], e.key_rgb[2], e.pool]),
    );
    m.set_uniform(
        "u_dyn_ambient",
        Val::f(&[e.ambient[0], e.ambient[1], e.ambient[2], e.emissive]),
    );
    m.set_uniform("u_dyn_window", Val::f(&[e.window]));
    m.set_uniform("u_light_count", Val::I(vec![e.lights.len() as i32]));
    for (i, (p, r, c)) in e.lights.iter().enumerate() {
        pr[i] = Val::f(&[p[0], -p[1], p[2], *r]);
        col[i] = Val::f(&[c[0], c[1], c[2], 0.0]);
    }
    m.set_uniform("u_light_pr", Val::Arr(pr));
    m.set_uniform("u_light_col", Val::Arr(col));
    if e.shadows {
        let c = js_consts(&site_js("webgl-tmd.js"));
        let num = |n: &str| match c.get(n) {
            Some(super::page_glsl::JsConst::Num(v)) => *v as f32,
            other => panic!("{n}: {other:?}"),
        };
        m.set_uniform(
            "u_shadow",
            Val::f(&[
                1.0,
                1.0 / num("SHADOW_MAP_DIM"),
                num("SHADOW_COMPARE_BIAS"),
                0.0,
            ]),
        );
        let mut vps = vec![page_mat(&[[0.0; 4]; 4]); 8];
        for (i, (p, r, _)) in e.lights.iter().enumerate() {
            vps[i] = page_mat(&page_light_vp([p[0], -p[1], p[2]], *r));
        }
        m.set_uniform("u_light_vp", Val::Arr(vps));
    }
    match e.occl {
        Some(o) => {
            m.set_uniform(
                "u_occl_allow",
                Val::I(vec![if o.solid {
                    2
                } else if o.body {
                    3
                } else {
                    1
                }]),
            );
            m.set_uniform(
                "u_occl_focus",
                Val::f(&[o.focus[0], STAGE_H - o.focus[1], o.focus_z, o.strength]),
            );
            m.set_uniform("u_occl_params", Val::f(&occl_params(o)));
            let lift = match o.feet {
                Some(f) => {
                    let fg = [f[0], STAGE_H - f[1]];
                    let cg = [o.focus[0], STAGE_H - o.focus[1]];
                    // `occlLiftAxis` (webgl-shaders.js) is
                    // `occlusion_fade::lift_axis` over the GL-space points.
                    let a = crate::occlusion_fade::lift_axis(fg, cg);
                    [fg[0], fg[1], a[0], a[1]]
                }
                None => [0.0; 4],
            };
            m.set_uniform("u_occl_lift", Val::f(&lift));
        }
        None => {
            m.set_uniform("u_occl_allow", Val::I(vec![0]));
            m.set_uniform("u_occl_focus", zero4.clone());
            m.set_uniform("u_occl_params", zero4.clone());
            m.set_uniform("u_occl_lift", zero4.clone());
        }
    }
    match e.clip {
        Some((mm, lo, hi)) => {
            m.set_uniform("u_eclip_m", Val::f(&[mm[0], mm[1], mm[2], 1.0]));
            m.set_uniform("u_eclip_b", Val::f(&[lo, hi]));
        }
        None => {
            m.set_uniform("u_eclip_m", zero4);
            m.set_uniform("u_eclip_b", Val::f(&[0.0; 2]));
        }
    }
}

/// The browser play page: its one fragment shader, both prim families, with
/// the uniforms `TmdRenderer` stages for `scene`.
fn run_page(m: &mut Machine<'_>, scene: &SceneState, frag: &Fragment) -> Out {
    let cue = match scene.ramp {
        Some([near, far, max]) => [near, far, max, 1.0],
        None => [0.0; 4],
    };
    m.set_uniform("u_psx", Val::f(&scene.psx_word()));
    m.set_uniform("u_grade", Val::f(&scene.grade));
    m.set_uniform("u_palette", Val::f(&scene.palette));
    m.set_uniform("u_cue_far", Val::f(&scene.far));
    m.set_uniform("u_semi_pass", Val::I(vec![i32::from(frag.blend.is_some())]));
    // `_setSemiBlend` stages the mode with its blend state.
    let semi_mode = frag.blend.filter(|_| scene.psx).map_or(-1, i32::from);
    m.set_uniform("u_semi_mode", Val::I(vec![semi_mode]));
    m.set_uniform("u_use_flat_colors", Val::I(vec![1]));
    m.set_uniform("u_pair_front", Val::I(vec![1]));
    stage_page_enhancements(m, scene.enh);
    m.set_uniform(
        "u_tex_filter",
        Val::I(vec![FILTER.with(|f| f.get()) as i32]),
    );
    let g = &frag.geo;
    // The page frame is (x, -y, z), and GL counts rows from the bottom, so
    // its y screen gradient is the native one negated.
    let flip = |v: [f32; 3]| [v[0], -v[1], v[2]];
    m.gradients.insert(
        "v_obj_pos".into(),
        (g.dpos.0.to_vec(), g.dpos.1.map(|x| -x).to_vec()),
    );
    m.gradients
        .insert("v_uv".into(), (vec![0.0; 2], vec![0.0; 2]));
    m.gradients
        .insert("v_prim_bary".into(), (vec![0.0; 4], vec![0.0; 4]));
    m.gradients
        .insert("v_flat_rgba".into(), (vec![0.0; 4], vec![0.0; 4]));
    // Both vertex stages run a PSX-mode draw's cue on its corners
    // (`cue_at_vertex`), and hand the fragment stage the cued colour.
    let cued = scene.psx && scene.palette[3] <= 0.5 && scene.ramp.is_some();
    m.set_global("v_cued", Val::I(vec![i32::from(cued)]));
    m.set_global("v_prim_n", Val::I(vec![0]));
    m.set_global("v_corner_x", Val::f(&[0.0; 4]));
    m.set_global("v_corner_y", Val::f(&[0.0; 4]));
    m.set_global("v_obj_pos", Val::f(&g.pos));
    m.set_global("v_normal", Val::f(&g.normal));
    m.set_global("v_world", Val::f(&flip(g.world)));
    let rgb = frag.colour.map(|c| f32::from(c) / 255.0);
    let (uv, cba_tsb, flag) = match frag.tex {
        Some((cba, tsb, u)) => ([u as f32 + 0.25, 0.25], [cba, tsb], 1.0),
        None => ([0.0, 0.0], [0, frag.flat_bits], 0.0),
    };
    m.set_global("v_uv_pw", Val::f(&uv));
    m.set_global("v_flat_rgba_pw", Val::f(&[rgb[0], rgb[1], rgb[2], flag]));
    m.set_global("v_affine_w", Val::f(&[1.0]));
    m.set_global("v_prim_bary_pw", Val::f(&[1.0; 4]));
    m.set_global("v_cba_tsb", Val::u(&cba_tsb));
    m.set_global("v_view_z", Val::f(&[frag.view_z]));
    // The cue word reaches the fragment stage as a flat varying: the vertex
    // stage hands down `u_cue`, or an instanced run's own word.
    m.set_global("v_cue", Val::f(&cue));
    m.set_global("v_depth_w", Val::f(&[frag.view_z]));
    // gl_FragCoord counts rows from the bottom.
    m.set_global(
        "gl_FragCoord",
        Val::f(&[
            frag.px.0 as f32 + 0.5,
            STAGE_H - (frag.px.1 as f32 + 0.5),
            0.5,
            1.0 / frag.view_z,
        ]),
    );
    m.set_global("gl_FrontFacing", Val::B(vec![true]));
    let main = m.function("main");
    match m.call(main, Vec::new()) {
        Err(()) => None,
        Ok(_) => Some(clamp_out(m.global("o_color"))),
    }
}

/// The scene states the grid crosses: identity, the grade, the prologue
/// palette collapse, the view-depth cue ramp, and the grade under the ramp,
/// each with the 15-bit dither off and on.
fn scenes() -> Vec<SceneState> {
    let base = SceneState {
        grade: [1.0, 1.0, 1.0, 0.0],
        palette: [1.0, 1.0, 1.0, 0.0],
        ramp: None,
        far: [0.0; 3],
        psx: false,
        dither: false,
        enh: None,
    };
    let grade = [1.15, 0.9, 0.55, 0.7];
    let ramp = Some([200.0, 2200.0, 0.85]);
    let far = [0.62, 0.48, 0.21];
    let mut out = Vec::new();
    for (psx, dither) in [(false, false), (true, false), (true, true)] {
        let b = SceneState {
            psx,
            dither,
            ..base
        };
        out.push(b);
        out.push(SceneState { grade, ..b });
        out.push(SceneState {
            palette: [0.95, 0.86, 0.66, 1.0],
            ..b
        });
        out.push(SceneState { ramp, far, ..b });
        out.push(SceneState {
            grade,
            ramp,
            far,
            ..b
        });
    }
    out
}

/// Packet colours: black, the `0x80` neutral and its neighbours, the dark
/// and bright tails, and off-neutral words.
const COLOURS: [[u8; 3]; 9] = [
    [0, 0, 0],
    [0x80, 0x80, 0x80],
    [0x7F, 0x80, 0x81],
    [0x40, 0x40, 0x40],
    [0xFF, 0xFF, 0xFF],
    [0xC0, 0x60, 0x20],
    [0x10, 0xF0, 0x90],
    [0xF8, 0xF8, 0xF8],
    [98, 94, 42],
];

/// The draws a prim takes: an opaque prim draws once; a semi-transparent
/// (ABE) prim draws in the opaque pass (its non-blending texels) and again
/// in the blend pass. Neither host hands a blend pass an opaque prim - the
/// native renderer's blend pass draws only the ABE index tail - so that
/// pairing is not in the grid.
const PASSES: [(u32, Option<u8>); 6] = [
    (0, None),
    (ABE, None),
    (ABE, Some(0)),
    (ABE, Some(1)),
    (ABE, Some(2)),
    (ABE, Some(3)),
];

/// The CLUT-index stride of the textured grid: every 19th of the page's
/// 256 texels in a debug build, every 7th under an optimised test profile
/// (`release-test`), where the interpreter runs fast enough for the full
/// density.
const TEXEL_STEP: usize = if cfg!(debug_assertions) { 19 } else { 7 };

/// View depths: inside the ramp's near plane, mid-ramp, past its far end.
const DEPTHS: [f32; 3] = [100.0, 1200.0, 5000.0];

struct Diff {
    what: String,
    native: Out,
    page: Out,
}

/// The backbuffer values a blend-pass fragment is composited over.
const BACKGROUNDS: [f32; 4] = [0.0, 0.3, 0.7, 1.0];

/// One channel through a native blend pipeline: the `wgpu::BlendState` the
/// renderer builds for ABR mode `abr` (`psx_blend::blend_state`), with the
/// blend constant its passes set (`psx_blend::mode0_blend_constant`).
fn native_composite(psx: bool, abr: u8, f: f32, b: f32) -> f32 {
    use wgpu::{BlendFactor as Bf, BlendOperation as Bop};
    let c = crate::psx_blend::blend_state(abr).color;
    let k = if psx {
        crate::psx_blend::MODE0_PSX_BLEND_CONSTANT
    } else {
        crate::psx_blend::MODE0_BLEND_CONSTANT
    } as f32;
    let factor = |x: Bf| match x {
        Bf::One => 1.0,
        Bf::Zero => 0.0,
        Bf::Constant => k,
        other => panic!("blend factor not modelled: {other:?}"),
    };
    let (s, d) = (f * factor(c.src_factor), b * factor(c.dst_factor));
    let r = match c.operation {
        Bop::Add => s + d,
        Bop::Subtract => s - d,
        Bop::ReverseSubtract => d - s,
        other => panic!("blend op not modelled: {other:?}"),
    };
    r.clamp(0.0, 1.0)
}

/// The play page's `_setSemiBlend(mode, modeLoc)` (webgl-tmd.js),
/// whitespace collapsed. [`page_composite`] is this body's arithmetic; the
/// text is pinned so an edit to the page's blend table fails here rather
/// than going unevaluated.
const PAGE_SEMI_BLEND_BODY: &str = "const gl = this.gl; const psx = !!this.psxMode; \
     gl.blendEquation(mode === 2 ? gl.FUNC_REVERSE_SUBTRACT : gl.FUNC_ADD); \
     if (psx && mode === 0) { gl.blendColor(0, 0, 0, 0.4985); \
     gl.blendFunc(gl.ONE, gl.CONSTANT_ALPHA); } \
     else if (psx) { gl.blendFunc(gl.ONE, gl.ONE); } \
     else if (mode === 0) { gl.blendColor(0, 0, 0, 0.5); \
     gl.blendFunc(gl.CONSTANT_ALPHA, gl.ONE_MINUS_CONSTANT_ALPHA); } \
     else if (mode === 3) { gl.blendColor(0, 0, 0, 0.25); \
     gl.blendFunc(gl.CONSTANT_ALPHA, gl.ONE); } \
     else { gl.blendFunc(gl.ONE, gl.ONE); } \
     if (modeLoc) gl.uniform1i(modeLoc, psx ? mode : -1);";

/// The page's blend state on either side of PSX mode.
fn page_composite(psx: bool, abr: u8, f: f32, b: f32) -> f32 {
    let r = match abr {
        0 if psx => f + 0.4985 * b,
        3 if psx => f + b,
        0 => 0.5 * f + (1.0 - 0.5) * b,
        3 => 0.25 * f + b,
        2 => b - f,
        _ => f + b,
    };
    r.clamp(0.0, 1.0)
}

#[test]
fn the_page_blend_table_is_the_one_evaluated() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/js/webgl-tmd.js");
    let js = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
    let start = js
        .find("_setSemiBlend(mode, modeLoc) {")
        .expect("_setSemiBlend");
    let open = start + js[start..].find('{').unwrap();
    let mut depth = 0;
    let mut end = open;
    for (i, c) in js[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = open + i;
                    break;
                }
            }
            _ => {}
        }
    }
    let body = js[open + 1..end]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let want = PAGE_SEMI_BLEND_BODY
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(
        body, want,
        "the page's ABR blend table changed: re-derive page_composite"
    );
}

/// How two outputs relate.
enum Verdict {
    Same,
    /// Every channel within one 5-bit step under the dither: the two texts
    /// reach the dither's truncation with values a float rounding apart
    /// (the native shader modulates by the colour byte over 128, the page by
    /// the normalised colour times 255 / 128), and a value sitting exactly
    /// on a 5-bit boundary truncates to adjacent steps.
    DitherStep,
    Different,
}

fn verdict(native: Out, page: Out, dither: bool) -> Verdict {
    match (native, page) {
        (None, None) => Verdict::Same,
        (Some(a), Some(b)) => {
            let d: Vec<f32> = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).collect();
            if d.iter().all(|x| *x <= 1e-5) {
                Verdict::Same
            } else if dither && d.iter().all(|x| *x <= 9.0 / 255.0 + 1e-5) {
                Verdict::DitherStep
            } else {
                Verdict::Different
            }
        }
        _ => Verdict::Different,
    }
}

struct Tally {
    n: usize,
    dither_steps: usize,
    diffs: Vec<Diff>,
}

fn compare(frags: &[Fragment]) -> Tally {
    compare_against(frags, &page_fragment_glsl(), &scenes())
}

fn compare_against(frags: &[Fragment], page_glsl: &str, scenes: &[SceneState]) -> Tally {
    let v = std::rc::Rc::new(vram());
    // The scene pipelines (the real point-light / occlusion layer): with the
    // enhancement block zeroed they are the single-mesh pipelines exactly.
    let native_tex = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let native_flat = parse_wgsl(&compose_scene_lit_shader(COLOR_MESH_SHADER_SRC));
    let page = parse_glsl(page_glsl);
    let mut mt = Machine::new(&native_tex, fetcher(v.clone()));
    let mut mf = Machine::new(&native_flat, fetcher(v.clone()));
    let mut mp = Machine::new(&page, fetcher(v));
    mt.sample = Some(shadow_sampler(MapHost::Native));
    mf.sample = Some(shadow_sampler(MapHost::Native));
    mp.sample = Some(shadow_sampler(MapHost::Page));
    let mut t = Tally {
        n: 0,
        dither_steps: 0,
        diffs: Vec::new(),
    };
    for scene in scenes {
        for frag in frags {
            let native = if frag.tex.is_some() {
                run_native(&mut mt, scene, frag)
            } else {
                run_native(&mut mf, scene, frag)
            };
            let page = run_page(&mut mp, scene, frag);
            // A blend-pass fragment reaches the framebuffer through its ABR
            // equation, so compare the composites over a set of backbuffer
            // values; an opaque fragment is the stored colour itself.
            let pairs: Vec<(Out, Out)> = match frag.blend {
                None => vec![(native, page)],
                Some(abr) => BACKGROUNDS
                    .iter()
                    .map(|&b| {
                        let comp = |o: Out, f: &dyn Fn(u8, f32, f32) -> f32| {
                            o.map(|c| c.map(|x| f(abr, x, b)))
                        };
                        (
                            comp(native, &|m, f, b| native_composite(scene.psx, m, f, b)),
                            comp(page, &|m, f, b| page_composite(scene.psx, m, f, b)),
                        )
                    })
                    .collect(),
            };
            for (native, page) in pairs {
                t.n += 1;
                match verdict(native, page, scene.dither) {
                    Verdict::Same => {}
                    Verdict::DitherStep => t.dither_steps += 1,
                    Verdict::Different => t.diffs.push(Diff {
                        what: format!("{scene:?} {frag:?}"),
                        native,
                        page,
                    }),
                }
            }
        }
    }
    t
}

fn report(t: &Tally) {
    for d in t.diffs.iter().take(12) {
        eprintln!("{}\n  native {:?}\n  page   {:?}", d.what, d.native, d.page);
    }
    eprintln!(
        "{} outputs compared, {} differ, {} one dither step apart",
        t.n,
        t.diffs.len(),
        t.dither_steps
    );
    assert!(
        t.diffs.is_empty(),
        "{} of {} outputs shade differently on the two hosts",
        t.diffs.len(),
        t.n
    );
    // The rounding flips are rare by construction (a value exactly on a
    // 5-bit boundary); a law change that moved whole bands one step would
    // swamp this bound.
    assert!(
        t.dither_steps * 1000 <= t.n,
        "{} of {} outputs sit one dither step apart - more than float rounding explains",
        t.dither_steps,
        t.n
    );
}

/// Textured prims: every CLUT word of the grid through both CLUT rows (so
/// the palette law both reaches and skips), with and without the ABE bit,
/// in the opaque and the blend pass, at every packet colour, depth and
/// scene state - and at the sixteen dither phases of a 4x4 pixel block.
#[test]
fn textured_fragments_shade_identically_on_both_hosts() {
    let mut frags = Vec::new();
    for row in CLUT_ROWS {
        for (abe, blend) in PASSES {
            {
                for (k, colour) in COLOURS.iter().enumerate() {
                    for (d, view_z) in DEPTHS.iter().enumerate() {
                        for u in (0..256u32).step_by(TEXEL_STEP) {
                            let px = ((u + k as u32) % 4, (u / 4 + d as u32) % 4);
                            frags.push(Fragment {
                                tex: Some((row << 6, TSB_8BPP | abe, u)),
                                flat_bits: 0,
                                colour: *colour,
                                px: (16 + px.0, 32 + px.1),
                                view_z: *view_z,
                                blend,
                                geo: NO_GEOMETRY,
                            });
                        }
                    }
                }
            }
        }
    }
    report(&compare(&frags));
}

/// The texture filters through the whole fragment stage: the same textured
/// grid under bilinear and xBR (the filters' own reads are held by
/// `texture_filter_parity`), so the routing stand-in word and the filtered
/// colour reach the opaque and blend passes alike on both hosts.
#[test]
fn filtered_textured_fragments_shade_identically_on_both_hosts() {
    let mut frags = Vec::new();
    for row in CLUT_ROWS {
        for (abe, blend) in PASSES {
            for (k, colour) in COLOURS.iter().enumerate().step_by(3) {
                for u in (0..256u32).step_by(TEXEL_STEP * 2) {
                    frags.push(Fragment {
                        tex: Some((row << 6, TSB_8BPP | abe, u)),
                        flat_bits: 0,
                        colour: *colour,
                        px: (16 + (u + k as u32) % 4, 32 + (u / 4) % 4),
                        view_z: DEPTHS[1],
                        blend,
                        geo: NO_GEOMETRY,
                    });
                }
            }
        }
    }
    for filter in [1, 2] {
        FILTER.with(|f| f.set(filter));
        let t = compare(&frags);
        FILTER.with(|f| f.set(0));
        report(&t);
    }
}

/// Untextured prims: the packet colour is the shading, with and without the
/// ABE bit, in both passes, at every colour, depth and scene state, over a
/// 4x4 block of dither phases.
#[test]
fn untextured_fragments_shade_identically_on_both_hosts() {
    let mut frags = Vec::new();
    for (abe, blend) in PASSES {
        {
            for colour in COLOURS {
                for view_z in DEPTHS {
                    for p in 0..16u32 {
                        frags.push(Fragment {
                            tex: None,
                            flat_bits: abe,
                            colour,
                            px: (40 + p % 4, 60 + p / 4),
                            view_z,
                            blend,
                            geo: NO_GEOMETRY,
                        });
                    }
                }
            }
        }
    }
    report(&compare(&frags));
}

/// The comparison is not vacuous: a one-byte change to the page's modulate
/// law (`/ 128` read as `/ 127`) and a dither matrix with one entry negated
/// are each caught.
#[test]
fn a_changed_page_law_is_caught() {
    let frags: Vec<Fragment> = COLOURS
        .iter()
        .take(3)
        .flat_map(|&colour| {
            (0..256u32).step_by(37).flat_map(move |u| {
                (0..16u32).map(move |p| Fragment {
                    tex: Some((CLUT_ROWS[1] << 6, TSB_8BPP, u)),
                    flat_bits: 0,
                    colour,
                    px: (p % 4, p / 4),
                    view_z: 1200.0,
                    blend: None,
                    geo: NO_GEOMETRY,
                })
            })
        })
        .collect();
    let law = page_fragment_glsl();
    let modulate = "(255.0 / 128.0)";
    assert!(law.contains(modulate));
    let off_by_one = law.replacen(modulate, "(255.0 / 127.0)", 1);
    assert!(
        !compare_against(&frags, &off_by_one, &scenes())
            .diffs
            .is_empty()
    );
    let dm = "float dm[16] = float[16](-4.0, 0.0,";
    assert!(law.contains(dm), "dither matrix spelling");
    let moved = law.replacen(dm, "float dm[16] = float[16](4.0, 0.0,", 1);
    let t = compare_against(&frags, &moved, &scenes());
    assert!(!t.diffs.is_empty() || t.dither_steps > 0);
}

// ---- the enhancement layer at its enabled settings ----

/// Two point lights the enhancement grid shades under, in the retail frame.
const LIGHTS: [([f32; 3], f32, [f32; 3]); 2] = [
    ([100.0, -200.0, 300.0], 400.0, [0.8, 0.6, 0.3]),
    ([-150.0, -50.0, -100.0], 250.0, [0.2, 0.3, 0.9]),
];

/// The default-on mood: key light, screen pool, ambient floor, emissive
/// gain, window glow and two lamps.
const ENH_LIGHT: Enhance = Enhance {
    key_dir: [0.299_342_5, -0.798_246_7, 0.498_904_2],
    key_rgb: [0.9, 0.85, 0.7],
    pool: 0.35,
    ambient: [0.55, 0.55, 0.6],
    emissive: 1.15,
    window: 0.6,
    lights: &LIGHTS,
    shadows: false,
    occl: None,
    clip: None,
};

static ENH_LIGHT_S: Enhance = ENH_LIGHT;

/// The mood with the occlusion fade raised around a player at the stage
/// centre, at full strength and mid-ease, feet below the centre.
static ENH_FADE_FULL: Enhance = Enhance {
    occl: Some(Occl {
        focus: [160.0, 120.0],
        focus_z: 800.0,
        strength: 1.0,
        radius: 60.0,
        feet: Some([160.0, 165.0]),
        solid: false,
        body: false,
    }),
    ..ENH_LIGHT
};
/// [`ENH_FADE_FULL`] on a draw the fade leaves solid (a wall beside the
/// player, not between the lens and them): every fragment keeps.
static ENH_FADE_SOLID: Enhance = Enhance {
    occl: Some(Occl {
        focus: [160.0, 120.0],
        focus_z: 800.0,
        strength: 1.0,
        radius: 60.0,
        feet: Some([160.0, 165.0]),
        solid: true,
        body: false,
    }),
    ..ENH_LIGHT
};
/// [`ENH_FADE_FULL`] on a draw with ground in it: the hole is
/// `OCCL_BODY_FRAC` of the circle.
static ENH_FADE_BODY: Enhance = Enhance {
    occl: Some(Occl {
        focus: [160.0, 120.0],
        focus_z: 800.0,
        strength: 1.0,
        radius: 60.0,
        feet: Some([160.0, 165.0]),
        solid: false,
        body: true,
    }),
    ..ENH_LIGHT
};
static ENH_FADE_HALF: Enhance = Enhance {
    occl: Some(Occl {
        focus: [160.0, 120.0],
        focus_z: 800.0,
        strength: 0.5,
        radius: 60.0,
        feet: None,
        solid: false,
        body: false,
    }),
    ..ENH_LIGHT
};

/// The object-effect clip, along mesh Y and along a tilted axis whose terms
/// do not survive the native f16 packing exactly.
static ENH_CLIP_Y: Enhance = Enhance {
    clip: Some(([0.0, 1.0, 0.0], -50.0, 40.0)),
    ..ENH_LIGHT
};
static ENH_CLIP_TILT: Enhance = Enhance {
    clip: Some(([0.3, 0.9, 0.1], -33.3, 21.7)),
    ..ENH_LIGHT
};

/// The mood with the lamps' shadows on.
static ENH_SHADOW: Enhance = Enhance {
    shadows: true,
    ..ENH_LIGHT
};

/// One level disc between each of `LIGHTS` and the floor under it,
/// `(y, cx, cz, radius)` in the retail frame: what each host's shadow pass
/// would have written into that light's layer.
const OCCLUDERS: [[f32; 4]; 2] = [[-120.0, 110.0, 290.0, 40.0], [-20.0, -150.0, -95.0, 12.0]];

/// A column-major matrix as the evaluator's `mat4` (one vector per column).
fn page_mat(cols: &[[f32; 4]; 4]) -> Val {
    Val::Arr(cols.iter().map(|c| Val::f(c)).collect())
}

/// The window's light view-projection (`scene_lights::light_view_proj`),
/// retail frame, wgpu 0..1 depth.
fn native_light_vp(pos: [f32; 3], radius: f32) -> [[f32; 4]; 4] {
    crate::scene_lights::light_view_proj(&legaia_render_kernels::scene_lighting::ScenePointLight {
        pos,
        color: [1.0; 3],
        radius,
        halo: true,
    })
    .to_cols_array_2d()
}

/// The page's light view-projection, transcribed from
/// `TmdRenderer._renderLightShadows` (`webgl-tmd-frame-state.js`; the text
/// is pinned by `the_page_light_matrix_is_the_one_evaluated`): the page
/// frame `(x, -y, z)` and a GL projection.
fn page_light_vp(e: [f32; 3], r: f32) -> [[f32; 4]; 4] {
    let c = js_consts(&site_js("webgl-tmd.js"));
    let num = |n: &str| match c.get(n) {
        Some(super::page_glsl::JsConst::Num(v)) => *v as f32,
        other => panic!("{n}: {other:?}"),
    };
    let g = 1.0 / (num("SHADOW_FOV") / 2.0).tan();
    let near = (r * num("SHADOW_NEAR_FRAC")).max(num("SHADOW_NEAR_MIN"));
    let far = r.max(near * 2.0);
    let a = (far + near) / (near - far);
    let b = (2.0 * far * near) / (near - far);
    let mut m = [0.0f32; 16];
    m[0] = g;
    m[12] = -g * e[0];
    m[9] = g;
    m[13] = -g * e[2];
    m[6] = a;
    m[14] = -a * e[1] + b;
    m[7] = -1.0;
    m[15] = e[1];
    [
        [m[0], m[1], m[2], m[3]],
        [m[4], m[5], m[6], m[7]],
        [m[8], m[9], m[10], m[11]],
        [m[12], m[13], m[14], m[15]],
    ]
}

/// The page's light-matrix lines `page_light_vp` transcribes, whitespace
/// and comments aside.
const PAGE_LIGHT_VP_BODY: &str = "const g = 1 / Math.tan(SHADOW_FOV / 2); \
     for (let i = 0; i < n; i++) { \
     const ex = f.pr[i * 4], ey = f.pr[i * 4 + 1], ez = f.pr[i * 4 + 2]; \
     const r = f.pr[i * 4 + 3]; \
     const near = Math.max(r * SHADOW_NEAR_FRAC, SHADOW_NEAR_MIN); \
     const far = Math.max(r, near * 2); \
     const a = (far + near) / (near - far); \
     const b = (2 * far * near) / (near - far); \
     const m = this.lightVps.subarray(i * 16, i * 16 + 16); \
     m.fill(0); \
     m[0] = g; m[12] = -g * ex; \
     m[9] = g; m[13] = -g * ez; \
     m[6] = a; m[14] = -a * ey + b; \
     m[7] = -1; m[15] = ey;";

/// Which host's conventions a shadow layer is rendered under.
#[derive(Clone, Copy, Debug)]
enum MapHost {
    /// wgpu: texel rows top-down from NDC `y = 1`, depth = NDC `z`.
    Native,
    /// GL: texel rows bottom-up from NDC `y = -1`, depth = `(z + 1) / 2`.
    Page,
}

/// The depth texel `(i, j)` of light `li`'s layer holds on `host`: its
/// centre's ray through the host's own light matrix, met with the light's
/// occluder disc, projected back through the same matrix - the cleared
/// `1.0` where the ray misses it. The two hosts' layers differ in storage
/// (row order, depth encoding); a texel's content is the scene's.
fn shadow_texel(
    host: MapHost,
    vp: &glam::DMat4,
    inv: &glam::DMat4,
    li: usize,
    i: i32,
    j: i32,
) -> f32 {
    let dim = f64::from(crate::renderer::SHADOW_MAP_DIM);
    let (u, v) = ((f64::from(i) + 0.5) / dim, (f64::from(j) + 0.5) / dim);
    let nx = 2.0 * u - 1.0;
    let (ny, z0, z1) = match host {
        MapHost::Native => (1.0 - 2.0 * v, 0.25, 0.75),
        MapHost::Page => (2.0 * v - 1.0, -0.5, 0.5),
    };
    let un = |z: f64| {
        let p = *inv * glam::DVec4::new(nx, ny, z, 1.0);
        p.truncate() / p.w
    };
    let (a, b) = (un(z0), un(z1));
    // The occluder's plane in the host's frame.
    let [oy, cx, cz, r] = OCCLUDERS[li].map(f64::from);
    let plane_y = match host {
        MapHost::Native => oy,
        MapHost::Page => -oy,
    };
    if (b.y - a.y).abs() < 1e-12 {
        return 1.0;
    }
    let hit = a + (b - a) * ((plane_y - a.y) / (b.y - a.y));
    if (hit.x - cx).powi(2) + (hit.z - cz).powi(2) > r * r {
        return 1.0;
    }
    let c = *vp * hit.extend(1.0);
    let ndc_z = c.z / c.w;
    let d = match host {
        MapHost::Native => ndc_z,
        MapHost::Page => ndc_z * 0.5 + 0.5,
    };
    if c.w <= 0.0 || !(0.0..=1.0).contains(&d) {
        return 1.0;
    }
    d as f32
}

/// A host's comparison sampler over its shadow layers, as both hosts state
/// it (linear filter, clamp to edge, `LessEqual`): the four texels around
/// the sample, each compared, bilinearly weighted.
fn shadow_sampler(host: MapHost) -> Box<shader_eval::SampleFn> {
    let vps: Vec<glam::DMat4> = LIGHTS
        .iter()
        .map(|(p, r, _)| {
            let cols = match host {
                MapHost::Native => native_light_vp(*p, *r),
                MapHost::Page => page_light_vp([p[0], -p[1], p[2]], *r),
            };
            glam::Mat4::from_cols_array_2d(&cols).as_dmat4()
        })
        .collect();
    let invs: Vec<glam::DMat4> = vps.iter().map(|m| m.inverse()).collect();
    let want = match host {
        MapHost::Native => "t_shadow",
        MapHost::Page => "u_shadow_maps",
    };
    Box::new(move |name, uv, layer, dref| {
        assert_eq!(name, want, "{host:?} sampled {name}");
        let li = layer.expect("a layer") as usize;
        let dref = dref.expect("a comparison");
        let dim = crate::renderer::SHADOW_MAP_DIM as i32;
        let tx = uv[0] * dim as f32 - 0.5;
        let ty = uv[1] * dim as f32 - 0.5;
        let (x0, y0) = (tx.floor(), ty.floor());
        let (fx, fy) = (tx - x0, ty - y0);
        let mut vis = 0.0;
        for (dx, dy, w) in [
            (0, 0, (1.0 - fx) * (1.0 - fy)),
            (1, 0, fx * (1.0 - fy)),
            (0, 1, (1.0 - fx) * fy),
            (1, 1, fx * fy),
        ] {
            let i = (x0 as i32 + dx).clamp(0, dim - 1);
            let j = (y0 as i32 + dy).clamp(0, dim - 1);
            if dref <= shadow_texel(host, &vps[li], &invs[li], li, i, j) {
                vis += w;
            }
        }
        [vis, 0.0, 0.0, 0.0]
    })
}

/// Floor fragments around each lamp's occluder shadow, inside it, across
/// its edge and clear of it, plus points between an occluder and its lamp,
/// on the occluder's own face and outside the lamp's cone: textured and
/// untextured.
fn shadow_fragments() -> Vec<Fragment> {
    let mut out = Vec::new();
    let mut push = |world: [f32; 3]| {
        let geo = Geometry {
            world,
            pos: world,
            dpos: ([0.8, 0.1, 0.0], [0.0, 0.3, 0.9]),
            normal: [0.0, -1.0, 0.0],
        };
        out.push(Fragment {
            tex: Some((CLUT_ROWS[1] << 6, TSB_8BPP, 40)),
            flat_bits: 0,
            colour: [0x80, 0x80, 0x80],
            px: (160, 108),
            view_z: 900.0,
            blend: None,
            geo,
        });
        out.push(Fragment {
            tex: None,
            flat_bits: 0,
            colour: [0x80, 0x80, 0x80],
            px: (160, 108),
            view_z: 900.0,
            blend: None,
            geo,
        });
    };
    for (li, (p, _, _)) in LIGHTS.iter().enumerate() {
        let [oy, cx, cz, r] = OCCLUDERS[li];
        // The disc's shadow on the floor (y = 0) from the lamp.
        let s = (0.0 - p[1]) / (oy - p[1]);
        let (sx, sz, sr) = (p[0] + (cx - p[0]) * s, p[2] + (cz - p[2]) * s, r * s);
        for f in [0.0, 0.5, 0.9, 0.97, 1.0, 1.03, 1.1, 1.6] {
            for (ax, az) in [(1.0, 0.0), (0.0, 1.0), (-0.6, 0.8), (-0.6, -0.8)] {
                push([sx + ax * sr * f, 0.0, sz + az * sr * f]);
            }
        }
        // Between the disc and its lamp: lit.
        push([cx, (oy + p[1]) * 0.5, cz]);
        // On the disc's own face, where only the compare bias keeps it lit.
        for (ax, az) in [(0.0, 0.0), (0.4, 0.1), (-0.2, 0.5)] {
            push([cx + ax * r, oy, cz + az * r]);
        }
        // Off to the side, past the cone's edge at this depth.
        push([p[0] + 3.0 * (0.0 - p[1]), 0.0, p[2]]);
    }
    out
}

/// The lamps' shadow-map sampling, paired: each host's shadow lookup
/// (`scene_light_shadow` / `light_shadow`) over layers holding the same
/// occluders, each rendered under that host's own light matrix and clip
/// conventions, through the whole lit fragment stage.
#[test]
fn the_lamp_shadows_sample_identically_on_both_hosts() {
    let frags = shadow_fragments();
    let scenes = [enh_scene(&ENH_SHADOW, false), enh_scene(&ENH_SHADOW, true)];
    report(&compare_against(&frags, &page_fragment_glsl(), &scenes));
    // Not vacuous: the occluders darken a real share of the grid, and leave
    // a real share lit.
    let v = std::rc::Rc::new(vram());
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let mut m = Machine::new(&native, fetcher(v));
    m.sample = Some(shadow_sampler(MapHost::Native));
    let (mut dark, mut lit) = (0, 0);
    for f in frags.iter().filter(|f| f.tex.is_some()) {
        let on = run_native(&mut m, &enh_scene(&ENH_SHADOW, false), f);
        let off = run_native(&mut m, &enh_scene(&ENH_LIGHT_S, false), f);
        if on == off {
            lit += 1;
        } else {
            dark += 1;
        }
    }
    assert!(dark >= 10 && lit >= 10, "{dark} shadowed, {lit} lit");
}

/// A page shadow lookup that reads its layer the window's way up, or turns
/// the compare bias around (an occluder then shadows its own face), is
/// caught.
#[test]
fn a_changed_page_shadow_lookup_is_caught() {
    let law = page_fragment_glsl();
    for (from, to) in [
        (
            "vec2 uv = ndc.xy * 0.5 + 0.5;",
            "vec2 uv = vec2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);",
        ),
        (
            "float ref = ndc.z * 0.5 + 0.5 - u_shadow.z;",
            "float ref = ndc.z * 0.5 + 0.5 + u_shadow.z;",
        ),
    ] {
        assert!(law.contains(from), "{from}");
        let t = compare_against(
            &shadow_fragments(),
            &law.replacen(from, to, 1),
            &[enh_scene(&ENH_SHADOW, false)],
        );
        assert!(!t.diffs.is_empty(), "`{from}` -> `{to}` went unnoticed");
    }
}

/// The page's light matrix and its sampler state are the ones evaluated.
#[test]
fn the_page_light_matrix_is_the_one_evaluated() {
    let js = site_js("webgl-tmd-frame-state.js");
    let start = js
        .find("const g = 1 / Math.tan(SHADOW_FOV / 2);")
        .expect("the light matrix");
    let end_pat = "m[7] = -1; m[15] = ey;";
    let end = start + js[start..].find(end_pat).expect("its last line") + end_pat.len();
    let mut body = String::new();
    let mut rest = &js[start..end];
    while let Some(i) = rest.find("/*") {
        body.push_str(&rest[..i]);
        rest = &rest[i + rest[i..].find("*/").expect("comment end") + 2..];
    }
    body.push_str(rest);
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(
        norm(&body),
        norm(PAGE_LIGHT_VP_BODY),
        "the page's light matrix changed: re-derive page_light_vp"
    );
    let tmd = site_js("webgl-tmd.js");
    for state in [
        "gl.TEXTURE_MIN_FILTER, gl.LINEAR",
        "gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE",
        "gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE",
        "gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL",
    ] {
        assert!(tmd.contains(state), "page shadow sampler: {state}");
    }
    let native = include_str!("../renderer/construct/lighting.rs");
    for state in [
        "compare: Some(wgpu::CompareFunction::LessEqual)",
        "address_mode_u: wgpu::AddressMode::ClampToEdge",
        "address_mode_v: wgpu::AddressMode::ClampToEdge",
        "min_filter: wgpu::FilterMode::Linear",
    ] {
        assert!(native.contains(state), "native shadow sampler: {state}");
    }
}

fn enh_scene(enh: &'static Enhance, dither: bool) -> SceneState {
    SceneState {
        grade: [1.0, 1.0, 1.0, 0.0],
        palette: [1.0, 1.0, 1.0, 0.0],
        ramp: None,
        far: [0.0; 3],
        psx: dither,
        dither,
        enh: Some(enh),
    }
}

/// The engine's prim flag bits on `tsb` / `blend`: emissive (13) and window
/// (12).
const EMISSIVE: u32 = 0x2000;
const WINDOW: u32 = 0x1000;

const NORMALS: [[f32; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [0.0, -1.0, 0.0],
    [0.580_381_9, -0.580_381_9, 0.483_651_6],
    [1.0, 0.0, 0.0],
];

const WORLDS: [[f32; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [120.0, -150.0, 280.0],
    [-100.0, -60.0, -80.0],
    [500.0, 0.0, 500.0],
];

/// Lit fragments of both families: every normal (none, up, tilted, side) at
/// world points inside, between and outside the two lamps, plain, emissive
/// and window prims, across the screen pool.
fn lit_fragments() -> Vec<Fragment> {
    let mut out = Vec::new();
    for (k, colour) in [[0x80, 0x80, 0x80], [0xC0, 0x60, 0x20], [0x10, 0x20, 0x60]]
        .into_iter()
        .enumerate()
    {
        for normal in NORMALS {
            for world in WORLDS {
                for flags in [0, EMISSIVE, WINDOW] {
                    let geo = Geometry {
                        world,
                        pos: world,
                        dpos: ([0.8, 0.1, 0.0], [0.0, 0.3, 0.9]),
                        normal,
                    };
                    for (i, u) in [5u32, 40, 120, 200].into_iter().enumerate() {
                        let px = [(20, 20), (160, 108), (90, 200), (300, 30)][(i + k) % 4];
                        out.push(Fragment {
                            tex: Some((CLUT_ROWS[1] << 6, TSB_8BPP | flags, u)),
                            flat_bits: 0,
                            colour,
                            px,
                            view_z: 900.0,
                            blend: None,
                            geo,
                        });
                    }
                    out.push(Fragment {
                        tex: None,
                        flat_bits: flags,
                        colour,
                        px: (160, 108),
                        view_z: 900.0,
                        blend: None,
                        geo,
                    });
                }
            }
        }
    }
    out
}

/// Dynamic light, the window glow and the point lights at their enabled
/// settings: the same fragments through both hosts.
#[test]
fn the_enhanced_lighting_shades_identically_on_both_hosts() {
    let frags = lit_fragments();
    let scenes = [
        enh_scene(&ENH_LIGHT_S, false),
        enh_scene(&ENH_LIGHT_S, true),
    ];
    report(&compare_against(&frags, &page_fragment_glsl(), &scenes));
}

/// The occlusion fade: fragments inside, on the feather of and outside the
/// fade circle, above and below the feet line, nearer and farther than the
/// player, at full and half strength - the screen-door decision must agree
/// pixel for pixel, which pins the Bayer matrix's row order too.
#[test]
fn the_occlusion_fade_discards_the_same_fragments_on_both_hosts() {
    let mut frags = Vec::new();
    for y in [60u32, 90, 105, 118, 119, 120, 121, 135, 160, 166, 175, 200] {
        for x in [100u32, 125, 140, 150, 158, 159, 160, 161, 175, 195, 230] {
            for view_z in [300.0, 790.0, 1200.0] {
                frags.push(Fragment {
                    tex: Some((CLUT_ROWS[1] << 6, TSB_8BPP, 40)),
                    flat_bits: 0,
                    colour: [0x80, 0x80, 0x80],
                    px: (x, y),
                    view_z,
                    blend: None,
                    geo: NO_GEOMETRY,
                });
            }
        }
    }
    let scenes = [
        enh_scene(&ENH_FADE_FULL, false),
        enh_scene(&ENH_FADE_HALF, false),
        enh_scene(&ENH_FADE_SOLID, false),
        enh_scene(&ENH_FADE_BODY, false),
    ];
    report(&compare_against(&frags, &page_fragment_glsl(), &scenes));
}

/// The environment the fade leaves solid (it stands beside or behind the
/// player, not between the lens and them) keeps every fragment on both
/// hosts, where the same draw allowed to fade discards some - the
/// comparison above would pass if both hosts dropped the word alike.
#[test]
fn environment_the_fade_leaves_solid_keeps_every_fragment_on_both_hosts() {
    let mut frags = Vec::new();
    for y in [90u32, 105, 118, 120, 135] {
        for x in [125u32, 150, 159, 160, 161, 175] {
            frags.push(Fragment {
                tex: Some((CLUT_ROWS[1] << 6, TSB_8BPP, 40)),
                flat_bits: 0,
                colour: [0x80, 0x80, 0x80],
                px: (x, y),
                view_z: 300.0,
                blend: None,
                geo: NO_GEOMETRY,
            });
        }
    }
    let v = std::rc::Rc::new(vram());
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_fragment_glsl());
    let mut mn = Machine::new(&native, fetcher(v.clone()));
    let mut mp = Machine::new(&page, fetcher(v));
    mn.sample = Some(shadow_sampler(MapHost::Native));
    mp.sample = Some(shadow_sampler(MapHost::Page));
    let mut discarded = |enh: &'static Enhance| {
        let scene = enh_scene(enh, false);
        let n = frags
            .iter()
            .filter(|f| run_native(&mut mn, &scene, f).is_none())
            .count();
        let p = frags
            .iter()
            .filter(|f| run_page(&mut mp, &scene, f).is_none())
            .count();
        (n, p)
    };
    let (n, p) = discarded(&ENH_FADE_FULL);
    assert!(
        n > 0 && n == p,
        "a fading draw dissolves: native {n}, page {p}"
    );
    assert_eq!(discarded(&ENH_FADE_SOLID), (0, 0));
    // The small hole is there, and small.
    let (body, wide) = (discarded(&ENH_FADE_BODY).0, discarded(&ENH_FADE_FULL).0);
    assert!(body > 0 && body * 4 < wide, "{body} of {wide}");
}

/// The object-effect clip on both families: mesh points either side of and
/// on each bound, along a clean axis and a tilted one.
#[test]
fn the_effect_clip_keeps_the_same_fragments_on_both_hosts() {
    let mut frags = Vec::new();
    for y in [
        -80.0, -50.5, -50.0, -49.5, -33.0, 0.0, 21.0, 22.5, 39.5, 40.0, 40.5, 80.0,
    ] {
        for x in [-40.0, 0.0, 35.0] {
            let geo = Geometry {
                pos: [x, y, 10.0],
                ..NO_GEOMETRY
            };
            frags.push(Fragment {
                tex: Some((CLUT_ROWS[1] << 6, TSB_8BPP, 40)),
                flat_bits: 0,
                colour: [0x80, 0x80, 0x80],
                px: (40, 40),
                view_z: 900.0,
                blend: None,
                geo,
            });
            frags.push(Fragment {
                tex: None,
                flat_bits: 0,
                colour: [0x80, 0x80, 0x80],
                px: (40, 40),
                view_z: 900.0,
                blend: None,
                geo,
            });
        }
    }
    let scenes = [
        enh_scene(&ENH_CLIP_Y, false),
        enh_scene(&ENH_CLIP_TILT, false),
    ];
    report(&compare_against(&frags, &page_fragment_glsl(), &scenes));
}

/// PSX mode's texel row (`psx_sample_uv` / the page's `psxSampleUv`): the
/// sample moves up half a stage row, but never off its own triangle. Each
/// case is a fragment of a triangle on the truncating snap's stage grid,
/// drawn at 3x: its UV, barycentric weights and their framebuffer-row steps
/// go to both hosts (the page's steps a row up, GL's `dFdy`), which must
/// agree, and the sample must read a texel the triangle maps.
#[test]
fn the_psx_texel_row_stays_on_its_triangle_on_both_hosts() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_fragment_glsl());
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let (mut nm, mut pm) = (
        Machine::new(&native, no_fetch()),
        Machine::new(&page, no_fetch()),
    );
    let scale = 3.0f32;
    let psx = |on: bool| {
        Val::f(&[
            STAGE_W * scale,
            STAGE_H * scale,
            f32::from(u8::from(on)),
            0.0,
        ])
    };
    // Barycentric weights of stage point `p` in triangle `t`.
    let bary = |t: [[f32; 2]; 3], p: [f32; 2]| -> [f32; 3] {
        let e = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        };
        let area = e(t[0], t[1], t[2]);
        [
            e(p, t[1], t[2]) / area,
            e(t[0], p, t[2]) / area,
            e(t[0], t[1], p) / area,
        ]
    };
    // A leaf card whose top edge sits on stage row 70 (texel row 128, the
    // card above it in the page ends at 127), and an edge-on sliver of it
    // a third of a stage row tall.
    let card = (
        [[66.0, 70.0], [79.0, 70.0], [67.0, 92.0]],
        [[31.0, 128.0], [63.0, 128.0], [31.0, 183.0]],
    );
    let sliver = (
        [[20.0, 66.0], [60.0, 66.0], [61.0, 66.34]],
        [[0.0, 128.0], [61.0, 128.0], [61.0, 183.0]],
    );
    let mut checked = 0;
    for (tri, uvs) in [card, sliver] {
        let (v_lo, v_hi) = (128.0f32, 183.0f32);
        for fy in 0..3 {
            for fx in 0..60 {
                // Framebuffer pixel centre on the stage.
                let p = [
                    (66.0 * scale + fx as f32 * 0.5 + 0.5) / scale,
                    ((tri[0][1] * scale).floor() + fy as f32 + 0.5) / scale,
                ];
                let b = bary(tri, p);
                if b.iter().any(|w| *w < 0.0) {
                    continue;
                }
                let below = bary(tri, [p[0], p[1] + 1.0 / scale]);
                let lerp = |w: [f32; 3], k: usize| (0..3).map(|i| w[i] * uvs[i][k]).sum::<f32>();
                let uv = [lerp(b, 0), lerp(b, 1)];
                let uv_dy = [lerp(below, 0) - uv[0], lerp(below, 1) - uv[1]];
                let b4 = [b[0], b[1], b[2], 0.0];
                let bdy = [below[0] - b[0], below[1] - b[1], below[2] - b[2], 0.0];
                let neg = |v: [f32; 4]| v.map(|x| -x);
                nm.set_uniform("psx_params", psx(true));
                pm.set_uniform("u_psx", psx(true));
                let fnat = nm.function("psx_sample_uv");
                let n = nm
                    .call(
                        fnat,
                        vec![Val::f(&uv), Val::f(&uv_dy), Val::f(&b4), Val::f(&bdy)],
                    )
                    .ok()
                    .flatten()
                    .expect("native sample");
                let fpage = pm.function("psxSampleUv");
                let g = pm
                    .call(
                        fpage,
                        vec![
                            Val::f(&uv),
                            Val::f(&[-uv_dy[0], -uv_dy[1]]),
                            Val::f(&b4),
                            Val::f(&neg(bdy)),
                        ],
                    )
                    .ok()
                    .flatten()
                    .expect("page sample");
                let (n, g) = (n.floats(), g.floats());
                assert!(
                    (n[0] - g[0]).abs() < 1e-3 && (n[1] - g[1]).abs() < 1e-3,
                    "hosts part at {p:?}: native {n:?} page {g:?}"
                );
                assert!(
                    n[1].trunc() >= v_lo && n[1] <= v_hi,
                    "{p:?} samples texel row {} outside the triangle's {v_lo}..{v_hi}",
                    n[1]
                );
                // Deep enough inside, the move is the whole half row.
                if bary(tri, [p[0], p[1] - 0.6]).iter().all(|w| *w > 0.0) {
                    assert!((n[1] - (uv[1] - uv_dy[1] * 0.5 * scale)).abs() < 1e-3);
                }
                // Off PSX mode the sample is the pixel centre, past the tie
                // bias (`the_clean_texel_is_past_the_tie_bias_on_both_hosts`).
                nm.set_uniform("psx_params", psx(false));
                let off = nm
                    .call(
                        fnat,
                        vec![Val::f(&uv), Val::f(&uv_dy), Val::f(&b4), Val::f(&bdy)],
                    )
                    .ok()
                    .flatten()
                    .expect("native sample");
                let tie = 0.003_906_25;
                assert_eq!(off.floats(), &[uv[0] + tie, uv[1] + tie][..]);
                checked += 1;
            }
        }
    }
    assert!(
        checked > 40,
        "the fragments cover both triangles: {checked}"
    );
}

/// PSX mode on the native target (`psx_params.z = 2`,
/// `Renderer::set_native_resolution`): the fragment's UV is the GPU's at its
/// integer sample point already, and both hosts take the texel the GPU's
/// half-texel bias rounds it to - with no row move, wherever the fragment
/// sits in its triangle. The page lifts its primitives by
/// `PSX_NATIVE_TIE_ROWS` for its fill rule's tie, so its interpolated UV is
/// the window's that far down the row step, and its sample takes it back.
/// Both read `PSX_TEXEL_TIE_BIAS` past the half texel, so a texel boundary on
/// a pixel centre takes one texel on both.
#[test]
fn the_native_psx_texel_is_the_rounded_uv_on_both_hosts() {
    let consts = js_consts(&site_js("webgl-shaders.js"));
    let tie = match consts.get("PSX_NATIVE_TIE_ROWS") {
        Some(super::page_glsl::JsConst::Num(v)) => *v as f32,
        other => panic!("PSX_NATIVE_TIE_ROWS: {other:?}"),
    };
    let bias = match consts.get("PSX_TEXEL_TIE_BIAS") {
        Some(super::page_glsl::JsConst::Num(v)) => *v as f32,
        other => panic!("PSX_TEXEL_TIE_BIAS: {other:?}"),
    };
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_fragment_glsl());
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let (mut nm, mut pm) = (
        Machine::new(&native, no_fetch()),
        Machine::new(&page, no_fetch()),
    );
    let psx = Val::f(&[STAGE_W, STAGE_H, 2.0, 1.0]);
    nm.set_uniform("psx_params", psx.clone());
    pm.set_uniform("u_psx", psx);
    for (uv, uv_dy, b) in [
        ([31.0f32, 128.0], [0.0f32, 2.5], [0.2f32, 0.3, 0.5, 0.0]),
        ([12.25, 40.75], [0.4, -1.0], [0.0, 0.0, 1.0, 0.0]),
    ] {
        let bdy = [0.01f32, -0.02, 0.01, 0.0];
        let fnat = nm.function("psx_texel_uv");
        let n = nm
            .call(
                fnat,
                vec![
                    Val::f(&uv),
                    Val::f(&[1.0, 0.0]),
                    Val::f(&uv_dy),
                    Val::f(&b),
                    Val::f(&[0.0; 4]),
                    Val::f(&bdy),
                    Val::f(&[0.5]),
                ],
            )
            .ok()
            .flatten()
            .expect("native sample");
        let fpage = pm.function("psxSampleUv");
        // The page's window y runs up: its row step is the negated one, and
        // its lifted primitive puts the window's UV a `tie` row lower.
        let page_uv = [uv[0] + uv_dy[0] * tie, uv[1] + uv_dy[1] * tie];
        let g = pm
            .call(
                fpage,
                vec![
                    Val::f(&page_uv),
                    Val::f(&[-uv_dy[0], -uv_dy[1]]),
                    Val::f(&b),
                    Val::f(&bdy.map(|x| -x)),
                ],
            )
            .ok()
            .flatten()
            .expect("page sample");
        let want = [uv[0] + (0.5 + bias), uv[1] + (0.5 + bias)];
        assert_eq!(n.floats(), &want[..], "native");
        let got = g.floats();
        assert!(
            (got[0] - want[0]).abs() < 1e-4 && (got[1] - want[1]).abs() < 1e-4,
            "page: {got:?} vs {want:?}"
        );
    }
}

/// The clean frame (PSX rasterisation off, `psx_params.z = 0`): both hosts
/// truncate the UV past `PSX_TEXEL_TIE_BIAS`. A primitive whose corners share
/// one `V` puts every fragment on that texel boundary; the window's `linear`
/// varying holds it exactly and the page's `uv * w / w` lands a hair below,
/// so without the bias the page read the texel row above the window's - Big
/// Wave's beams, a two-texel strip, drew split on the page.
#[test]
fn the_clean_texel_is_past_the_tie_bias_on_both_hosts() {
    let consts = js_consts(&site_js("webgl-shaders.js"));
    let bias = match consts.get("PSX_TEXEL_TIE_BIAS") {
        Some(super::page_glsl::JsConst::Num(v)) => *v as f32,
        other => panic!("PSX_TEXEL_TIE_BIAS: {other:?}"),
    };
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_fragment_glsl());
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let (mut nm, mut pm) = (
        Machine::new(&native, no_fetch()),
        Machine::new(&page, no_fetch()),
    );
    let clean = Val::f(&[960.0, 720.0, 0.0, 0.0]);
    nm.set_uniform("psx_params", clean.clone());
    pm.set_uniform("u_psx", clean);
    // A corner value the page's division lands just under, and one inside a texel.
    for uv in [[1.0f32, 241.0 - 1e-5], [12.25, 40.75]] {
        let b = [0.2f32, 0.3, 0.5, 0.0];
        let fnat = nm.function("psx_texel_uv");
        let n = nm
            .call(
                fnat,
                vec![
                    Val::f(&uv),
                    Val::f(&[1.0, 0.0]),
                    Val::f(&[0.0, 1.0]),
                    Val::f(&b),
                    Val::f(&[0.0; 4]),
                    Val::f(&[0.0; 4]),
                    Val::f(&[0.5]),
                ],
            )
            .ok()
            .flatten()
            .expect("native sample");
        let fpage = pm.function("psxSampleUv");
        let g = pm
            .call(
                fpage,
                vec![
                    Val::f(&uv),
                    Val::f(&[0.0, -1.0]),
                    Val::f(&b),
                    Val::f(&[0.0; 4]),
                ],
            )
            .ok()
            .flatten()
            .expect("page sample");
        let want = [uv[0] + bias, uv[1] + bias];
        for (host, got) in [("native", n.floats()), ("page", g.floats())] {
            assert!(
                (got[0] - want[0]).abs() < 1e-4 && (got[1] - want[1]).abs() < 1e-4,
                "{host}: {got:?} vs {want:?}"
            );
            assert_eq!(
                got[1].floor(),
                241f32.min(want[1].floor()),
                "{host}: texel row"
            );
        }
    }
}

/// Under PCSX-Redux's texel rule (`psx_params.z = 3`) a Gouraud packet colour
/// is taken at the same span point as the texel: a row starts its colour from
/// the left edge's own value and steps a whole pixel per pixel, so pixel `j`
/// reads the value at `j + fract(left)` where the host's centre stands at the
/// span point `j + 1` (`pcsx_span_back`). Every other mode keeps the host's
/// interpolated colour.
#[test]
fn the_pcsx_redux_gouraud_colour_takes_the_span_point() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    // Corner 0's weight falls 0.1 a pixel going right and reaches zero at
    // the left edge, 2.5 pixels back from the fragment.
    let bary = [0.25f32, 0.25, 0.5, 0.0];
    let bary_dx = [0.1f32, -0.05, -0.05, 0.0];
    let colour = [100.0f32, 50.0, 0.0];
    let colour_dx = [20.0f32, 0.0, -4.0];
    let at = |z: f32, frag_x: f32| -> Vec<f32> {
        let mut nm = Machine::new(&native, no_fetch());
        nm.set_uniform("psx_params", Val::f(&[STAGE_W, STAGE_H, z, 1.0]));
        let f = nm.function("pcsx_span_colour");
        nm.call(
            f,
            vec![
                Val::f(&colour),
                Val::f(&colour_dx),
                Val::f(&bary),
                Val::f(&bary_dx),
                Val::f(&[frag_x]),
            ],
        )
        .ok()
        .flatten()
        .expect("span colour")
        .floats()
        .to_vec()
    };
    // The console's rule and the window-sized mode: the host's own value.
    assert_eq!(at(2.0, 12.5), colour.to_vec());
    assert_eq!(at(0.0, 12.5), colour.to_vec());
    // Pixel `12`'s span point is `13`; its left edge, 2.5 pixels back, is at
    // `10.5`, so the row reads the value at `12.5`, half a pixel back.
    let c = at(3.0, 12.5);
    let back = (colour[0] - c[0]) / colour_dx[0];
    assert!((back - 0.5).abs() < 0.02, "moved back {back} pixels");
    assert!((c[2] - (colour[2] + 4.0 * back)).abs() < 1e-3);
}

/// PSX mode on the native target under PCSX-Redux's texel rule
/// (`psx_params.z = 3`, `PsxTexelRule::PcsxRedux`): a fragment on its
/// triangle's top edge samples the edge's own `V`, never the texel row above
/// it. The host's interpolation lands a hair outside the corner value there;
/// truncated, that read the row above the battle ground tile's `(192..=255)²`
/// window - VRAM zeros, CLUT index 0, a pure-green line along every grid row.
/// A fragment inside its triangle keeps its row.
#[test]
fn the_pcsx_redux_texel_row_stays_on_a_top_edge() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut nm = Machine::new(&native, no_fetch());
    nm.set_uniform("psx_params", Val::f(&[STAGE_W, STAGE_H, 3.0, 1.0]));
    // A grid quad's upper triangle: corners 0 / 1 on the top edge
    // (`V = 0xC0`), corner 2 below it; `V` steps 2.5 texels a row.
    let bdy = [-0.02f32, -0.02, 0.04, 0.0];
    let uv_dy = [0.0f32, 2.5];
    let sample = |nm: &mut Machine<'_>, uv: [f32; 2], b: [f32; 4]| -> [f32; 2] {
        let f = nm.function("psx_texel_uv");
        let n = nm
            .call(
                f,
                vec![
                    Val::f(&uv),
                    Val::f(&[0.0, 0.0]),
                    Val::f(&uv_dy),
                    Val::f(&b),
                    Val::f(&[0.0; 4]),
                    Val::f(&bdy),
                    Val::f(&[0.5]),
                ],
            )
            .ok()
            .flatten()
            .expect("native sample");
        let v = n.floats();
        [v[0], v[1]]
    };
    // On the edge, the float interpolation a hair outside it.
    let edge = sample(
        &mut nm,
        [200.0, 191.9995],
        [0.5, 0.5000002, -0.0000002, 0.0],
    );
    assert_eq!(
        edge[1].trunc(),
        192.0,
        "top-edge fragment reads row {}",
        edge[1]
    );
    assert_eq!(edge[0], 200.0, "no column move");
    // Inside the triangle: the row is the interpolated one.
    let inner = sample(&mut nm, [200.0, 194.5], [0.4, 0.4, 0.2, 0.0]);
    assert_eq!(inner, [200.0, 194.5]);
    // A vertex with no corner record (weights all ones, no row step) never
    // moves.
    let mut m2 = Machine::new(&native, no_fetch());
    m2.set_uniform("psx_params", Val::f(&[STAGE_W, STAGE_H, 3.0, 1.0]));
    let f = m2.function("psx_texel_uv");
    let n = m2
        .call(
            f,
            vec![
                Val::f(&[10.0, 191.9995]),
                Val::f(&[0.0, 0.0]),
                Val::f(&uv_dy),
                Val::f(&[1.0; 4]),
                Val::f(&[0.0; 4]),
                Val::f(&[0.0; 4]),
                Val::f(&[0.5]),
            ],
        )
        .ok()
        .flatten()
        .expect("native sample");
    assert_eq!(n.floats(), &[10.0, 191.9995][..]);
}

/// PCSX-Redux's software GPU walks a flat-shaded textured quad along its
/// outline (`SoftRenderer::setupSectionsFlatTextured4`) instead of splitting
/// it: a fragment's UV is the row's lerp between the left and right chains.
/// On corners that lie on no one UV plane, the two laws part: the centre of
/// this square reads `(25, 25)` by the walk, `(50, 50)` on the split's diagonal.
#[test]
fn a_flat_quad_takes_the_pcsx_redux_outline_walk() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut m = Machine::new(&native, no_fetch());
    let f = m.function("quad_walk_uv");
    let mut at = |x: f32, y: f32| -> [f32; 2] {
        let v = m
            .call(
                f,
                vec![
                    Val::f(&[x, y]),
                    Val::f(&[0.0, 100.0, 0.0, 100.0]),
                    Val::f(&[0.0, 0.0, 100.0, 100.0]),
                    Val::f(&[0.0, 100.0, 0.0, 0.0]),
                    Val::f(&[0.0, 0.0, 100.0, 0.0]),
                ],
            )
            .ok()
            .flatten()
            .expect("walk");
        let v = v.floats();
        [v[0], v[1]]
    };
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01;
    // The walk returns its texel's centre.
    assert!(near(at(50.0, 50.0), [25.5, 25.5]), "{:?}", at(50.0, 50.0));
    // The chains' own values at a row's two ends.
    assert!(near(at(0.0, 50.0), [0.5, 50.5]), "{:?}", at(0.0, 50.0));
    assert!(near(at(100.0, 50.0), [50.5, 0.5]), "{:?}", at(100.0, 50.0));
}

/// On an 8-bit page the walk reads the pixel an odd span ends on from the `V`
/// one step past its own (`drawPoly4TEx8`'s `if (j == xmax)` arm); every other
/// pixel, and every pixel on a 4-bit page, takes its own.
#[test]
fn an_8_bit_quads_odd_last_pixel_reads_the_next_v() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut m = Machine::new(&native, no_fetch());
    let f = m.function("quad_walk_page_uv");
    // `V` climbs two texels a pixel along the row.
    let mut v_at = |x: f32, width: f32, tsb: u32| -> f32 {
        let v = m
            .call(
                f,
                vec![
                    Val::f(&[x, 5.0]),
                    Val::f(&[0.0, width, 0.0, width]),
                    Val::f(&[0.0, 0.0, 10.0, 10.0]),
                    Val::f(&[0.0, width, 0.0, width]),
                    Val::f(&[0.0, 2.0 * width, 0.0, 2.0 * width]),
                    Val::U(vec![tsb]),
                ],
            )
            .ok()
            .flatten()
            .expect("walk");
        v.floats()[1]
    };
    const PAGE_8BIT: u32 = 0x0AC;
    const PAGE_4BIT: u32 = 0x02C;
    // Eleven pixels, `0..=10`: the last stands alone.
    assert_eq!(v_at(9.0, 11.0, PAGE_8BIT), 18.5);
    assert_eq!(v_at(10.0, 11.0, PAGE_8BIT), 22.5);
    assert_eq!(v_at(10.0, 11.0, PAGE_4BIT), 20.5);
    // Ten: the last is the second of a pair.
    assert_eq!(v_at(9.0, 10.0, PAGE_8BIT), 18.5);
}

/// The walk fills the polygon its chains bound, so a quad whose outline the
/// GTE's screen clamp twisted covers the corners' hull there, where the
/// console's two triangles overlap. `balden_devil_pump_pre_multi_cutter`'s
/// backdrop panel (a retail `POLY_FT4`, corners as its packet holds them):
/// the triangles take the outline `0 -> 3 -> 1 -> 2`, slot 1 standing at corner
/// 3 and slot 3 at corner 1. An untwisted quad keeps its corners.
#[test]
fn a_twisted_flat_quad_covers_the_pcsx_redux_walks_outline() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut m = Machine::new(&native, no_fetch());
    let f = m.function("quad_walk_outline_corner");
    let mut slots = |qx: [f32; 4], qy: [f32; 4]| -> [i32; 4] {
        [0, 1, 2, 3].map(|k| {
            match m
                .call(f, vec![Val::I(vec![k]), Val::f(&qx), Val::f(&qy)])
                .ok()
                .flatten()
                .expect("outline corner")
            {
                Val::I(v) => v[0],
                other => panic!("{other:?}"),
            }
        })
    };
    assert_eq!(
        slots([-1024.0, 1023.0, 291.0, 636.0], [-146.0, 147.0, 66.0, 46.0]),
        [0, 3, 2, 1]
    );
    assert_eq!(
        slots([0.0, 100.0, 0.0, 100.0], [0.0, 0.0, 100.0, 100.0]),
        [0, 1, 2, 3]
    );
    // A convex quad listed the other way round keeps its corners too.
    assert_eq!(
        slots([100.0, 0.0, 100.0, 0.0], [0.0, 0.0, 100.0, 100.0]),
        [0, 1, 2, 3]
    );
    // So does a simple but bent one (corner 3 pulled in past the diagonal).
    assert_eq!(
        slots([0.0, 100.0, 0.0, 30.0], [0.0, 0.0, 100.0, 30.0]),
        [0, 1, 2, 3]
    );
}

/// A walk-ground cell that folds over itself on screen
/// (`map01_field_door_hop`'s mountain foot, the corners its packet holds): the
/// host's two triangles on the packet's corners leave part of the walk
/// uncovered, and on the stand-in corners every pixel the walk fills lies in
/// one of them.
#[test]
fn a_folded_ground_cells_stand_in_covers_the_walk() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut m = Machine::new(&native, no_fetch());
    let corner = m.function("quad_walk_outline_corner");
    let covers = m.function("quad_walk_covers");
    let (qx, qy) = ([51.0f32, 76.0, 58.0, 78.0], [7.0f32, 16.0, 11.0, -7.0]);
    let slots = [0, 1, 2, 3].map(|k| {
        match m
            .call(corner, vec![Val::I(vec![k]), Val::f(&qx), Val::f(&qy)])
            .ok()
            .flatten()
            .expect("outline corner")
        {
            Val::I(v) => v[0] as usize,
            other => panic!("{other:?}"),
        }
    });
    assert_ne!(slots, [0, 1, 2, 3]);
    // Within a pixel of the triangle: the walk's truncated edges fill that far.
    let inside = |t: [usize; 3], px: f32, py: f32| {
        let turn = |a: usize, b: usize| {
            let (dx, dy) = (qx[b] - qx[a], qy[b] - qy[a]);
            (dx * (py - qy[a]) - dy * (px - qx[a])) / dx.hypot(dy)
        };
        let e = [turn(t[0], t[1]), turn(t[1], t[2]), turn(t[2], t[0])];
        e.iter().all(|&v| v >= -1.0) || e.iter().all(|&v| v <= 1.0)
    };
    let (mut filled, mut bare) = (0, 0);
    for y in -7..17 {
        for x in 51..79 {
            let (px, py) = (x as f32, y as f32);
            let hit = match m
                .call(covers, vec![Val::f(&[px, py]), Val::f(&qx), Val::f(&qy)])
                .ok()
                .flatten()
                .expect("covers")
            {
                Val::B(v) => v[0],
                other => panic!("{other:?}"),
            };
            if !hit {
                continue;
            }
            filled += 1;
            let (cx, cy) = (px + 0.5, py + 0.5);
            let by = |s: [usize; 4]| {
                inside([s[0], s[1], s[2]], cx, cy) || inside([s[1], s[3], s[2]], cx, cy)
            };
            bare += usize::from(!by([0, 1, 2, 3]));
            assert!(by(slots), "({x}, {y}) is out of the stand-in's reach");
        }
    }
    assert!(filled > 100 && bare > 0, "filled {filled}, bare {bare}");
}

/// On frames held to PCSX-Redux's own spans a ground cell's stand-in corners
/// are drawn past themselves (`ground_cell_margin`), so the host offers every
/// pixel the walk fills. On the corners themselves it misses some: a chain's
/// truncated slope opens the span on a pixel the exact edge passes through.
#[test]
fn a_ground_cells_margin_offers_every_pixel_of_the_walk() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let mut m = Machine::new(&native, Box::new(|_, _, _| [0, 0, 0, 1]));
    let slots_of = m.function("ground_cell_walk_corners");
    let bent = m.function("ground_cell_bent");
    let margin = m.function("pcsx_edge_margin");
    let covers = m.function("quad_walk_covers");
    let mut s = 0x6A09_u32;
    let mut r = |n: u32| {
        s = s.wrapping_mul(0x41C6_4E6D).wrapping_add(12345);
        ((s >> 16) % n) as f32
    };
    let mut cells = vec![([51.0f32, 76.0, 58.0, 78.0], [7.0f32, 16.0, 11.0, -7.0])];
    while cells.len() < 30 {
        cells.push((
            [r(8), 20.0 + r(8), r(8), 20.0 + r(8)],
            [r(8), r(8), 16.0 + r(8), 16.0 + r(8)],
        ));
    }
    let mut missed = 0;
    for (qx, qy) in cells {
        let corners = || vec![Val::f(&qx), Val::f(&qy)];
        if matches!(m.call(bent, corners()).ok().flatten(), Some(Val::B(b)) if b[0]) {
            continue;
        }
        let slots = match m.call(slots_of, corners()).ok().flatten() {
            Some(Val::I(v)) => [0, 1, 2, 3].map(|k| v[k] as usize),
            other => panic!("{other:?}"),
        };
        let (sx, sy) = (slots.map(|k| qx[k]), slots.map(|k| qy[k]));
        let out = [0, 1, 2, 3].map(|k| {
            let o = m
                .call(
                    margin,
                    vec![Val::f(&sx), Val::f(&sy), Val::u(&[4]), Val::I(vec![k])],
                )
                .ok()
                .flatten()
                .expect("margin");
            let o = o.floats();
            (f64::from(o[0]), f64::from(o[1]))
        });
        for y in -8..32 {
            for x in -2..82 {
                let at = Val::f(&[x as f32, y as f32]);
                let hit = m
                    .call(covers, vec![at, Val::f(&qx), Val::f(&qy)])
                    .ok()
                    .flatten();
                if !matches!(hit, Some(Val::B(b)) if b[0]) {
                    continue;
                }
                // The instrument's span point (`PCSX_SPAN_EPS`).
                let p = (f64::from(x) + 1.0 - 1.0 / 256.0, f64::from(y));
                let offered = |by: f64| {
                    let c = [0usize, 1, 2, 3].map(|k| {
                        (
                            f64::from(sx[k]) + by * out[k].0,
                            f64::from(sy[k]) + by * out[k].1,
                        )
                    });
                    [[0, 1, 2], [1, 3, 2]].iter().any(|t: &[usize; 3]| {
                        let e = [0, 1, 2].map(|i| {
                            let (a, b) = (c[t[i]], c[t[(i + 1) % 3]]);
                            (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
                        });
                        e.iter().all(|&v| v >= 0.0) || e.iter().all(|&v| v <= 0.0)
                    })
                };
                missed += usize::from(!offered(0.0));
                assert!(offered(1.0), "{qx:?} {qy:?}: ({x}, {y}) is not offered");
            }
        }
    }
    assert!(missed > 0, "the bare corners miss nothing");
}

/// A bent ground cell (one corner inside the triangle of the other three) is
/// walked as that triangle: the first half's slots take it, wound as the two
/// halves are, and the second half collapses. A convex cell keeps its corners.
#[test]
fn a_bent_ground_cell_stands_in_as_its_hull() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut m = Machine::new(&native, no_fetch());
    let f = m.function("ground_cell_walk_corners");
    let bent = m.function("ground_cell_bent");
    let mut at = |qx: [f32; 4], qy: [f32; 4]| -> (Vec<usize>, bool) {
        let args = || vec![Val::f(&qx), Val::f(&qy)];
        let slots = match m.call(f, args()).ok().flatten().expect("corners") {
            Val::I(v) => v.iter().map(|&k| k as usize).collect(),
            other => panic!("{other:?}"),
        };
        match m.call(bent, args()).ok().flatten().expect("bent") {
            Val::B(v) => (slots, v[0]),
            other => panic!("{other:?}"),
        }
    };
    let turn = |q: &[usize], qx: [f32; 4], qy: [f32; 4]| {
        let (a, b, c) = (q[0], q[1], q[2]);
        (qx[b] - qx[a]) * (qy[c] - qy[a]) - (qy[b] - qy[a]) * (qx[c] - qx[a])
    };
    let square = ([0.0, 100.0, 0.0, 100.0], [0.0, 0.0, 100.0, 100.0]);
    assert_eq!(at(square.0, square.1), (vec![0, 1, 2, 3], false));
    // Corner 3 pulled in past the diagonal, listed either way round.
    for (qx, qy) in [
        ([0.0, 100.0, 0.0, 30.0], [0.0, 0.0, 100.0, 30.0]),
        ([0.0, 0.0, 100.0, 30.0], [0.0, 100.0, 0.0, 30.0]),
    ] {
        let (slots, is_bent) = at(qx, qy);
        assert!(is_bent);
        let mut hull = slots[..3].to_vec();
        hull.sort_unstable();
        assert_eq!(hull, [0, 1, 2], "the bent corner is passed by");
        assert!(slots[1..3].contains(&slots[3]), "the second half is empty");
        let halves = turn(&[0, 1, 2], qx, qy) + turn(&[1, 3, 2], qx, qy);
        assert!(turn(&slots[..3], qx, qy) * halves > 0.0, "{slots:?}");
    }
}

/// The console's interpolated byte at pixel `p`, written out from the rule: a
/// q12 gradient per axis truncated toward zero, stepped from the corner the GPU
/// starts at, off that corner's value plus one half. Drawing retail's own
/// packets by it reproduces Mednafen's frames to the last pixel.
fn console_byte(x: [i64; 3], y: [i64; 3], a: [i64; 3], p: [i64; 2]) -> i64 {
    let cross =
        |u: [i64; 3], v: [i64; 3]| (u[1] - u[0]) * (v[2] - v[1]) - (u[2] - u[1]) * (v[1] - v[0]);
    let den = cross(x, y);
    let core = match (x[1] <= x[0], x[2] <= x[1], x[2] < x[0]) {
        (true, true, _) | (false, _, true) => 2,
        (true, false, _) => 1,
        _ => 0,
    };
    let (gx, gy) = (cross(a, y) * 4096 / den, cross(x, a) * 4096 / den);
    (a[core] * 4096 + 2048 + gx * (p[0] - x[core]) + gy * (p[1] - y[core])) >> 12
}

/// Both hosts read the GPU's own byte off the host's float varying: the corner
/// bytes come back exactly from the value and its derivatives, and the integer
/// rule runs from there, on either half of a quad and on a wedge whose first
/// half has no area.
#[test]
fn both_hosts_interpolate_the_gpus_own_bytes() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_fragment_glsl());
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut wgsl = Machine::new(&native, no_fetch());
    let mut glsl = Machine::new(&page, no_fetch());
    glsl.set_uniform("u_flip_y", Val::I(vec![1]));
    let quads: [([i64; 4], [i64; 4], [i64; 4]); 4] = [
        ([100, 139, 103, 140], [181, 181, 155, 155], [0, 31, 0, 31]),
        ([-40, 300, 12, 260], [20, 33, 200, 170], [255, 3, 90, 180]),
        // A battle shadow's wedge: `v0` on `v2`.
        ([120, 143, 120, 138], [64, 73, 64, 80], [63, 7, 63, 7]),
        ([10, 9, 200, 210], [10, 90, 11, 95], [12, 200, 14, 190]),
    ];
    let mut checked = 0;
    for (x, y, a) in quads {
        for half in [[0usize, 1, 2], [1, 2, 3]] {
            let pick = |v: [i64; 4]| half.map(|k| v[k]);
            let (tx, ty, ta) = (pick(x), pick(y), pick(a));
            let cross = |u: [i64; 3], v: [i64; 3]| {
                (u[1] - u[0]) * (v[2] - v[1]) - (u[2] - u[1]) * (v[1] - v[0])
            };
            let den = cross(tx, ty);
            if den == 0 {
                continue;
            }
            let (gx, gy) = (
                cross(ta, ty) as f64 / den as f64,
                cross(tx, ta) as f64 / den as f64,
            );
            for px in (0..320).step_by(7) {
                for py in (0..240).step_by(5) {
                    // Strictly inside this half.
                    let e = |i: usize, j: usize| {
                        ((tx[j] - tx[i]) * (py - ty[i]) - (ty[j] - ty[i]) * (px - tx[i]))
                            * den.signum()
                    };
                    if !(e(0, 1) > 0 && e(1, 2) > 0 && e(2, 0) > 0) {
                        continue;
                    }
                    let v = ta[0] as f64 + gx * (px - tx[0]) as f64 + gy * (py - ty[0]) as f64;
                    let want = console_byte(tx, ty, ta, [px, py]);
                    let host = Val::f(&[px as f32, py as f32]);
                    let corners = [x, y].map(|c| Val::f(&c.map(|k| k as f32)));
                    let t = wgsl
                        .call(
                            wgsl.function("prim_tri_at"),
                            vec![
                                corners[0].clone(),
                                corners[1].clone(),
                                Val::u(&[4]),
                                host.clone(),
                            ],
                        )
                        .ok()
                        .flatten()
                        .expect("triangle");
                    let at = wgsl
                        .call(
                            wgsl.function("prim_drawn_at"),
                            vec![
                                t.clone(),
                                corners[0].clone(),
                                corners[1].clone(),
                                Val::u(&[4]),
                                Val::u(&[0]),
                            ],
                        )
                        .ok()
                        .flatten()
                        .expect("drawn corners");
                    let bytes = wgsl
                        .call(
                            wgsl.function("prim_corner_bytes"),
                            vec![
                                at,
                                Val::f(&[v as f32]),
                                Val::f(&[gx as f32]),
                                Val::f(&[gy as f32]),
                                host.clone(),
                            ],
                        )
                        .ok()
                        .flatten()
                        .expect("corner bytes");
                    let int = |v: Val| match v {
                        Val::I(v) => i64::from(v[0]),
                        other => panic!("{other:?}"),
                    };
                    let p = Val::I(vec![px as i32, py as i32]);
                    let n = wgsl
                        .call(wgsl.function("gpu_interp"), vec![t, bytes, p])
                        .ok()
                        .flatten()
                        .expect("native byte");
                    assert_eq!(int(n), want, "native {x:?} {y:?} at ({px}, {py})");
                    glsl.set_global("v_corner_x", corners[0].clone());
                    glsl.set_global("v_corner_y", corners[1].clone());
                    glsl.set_global("v_prim_n", Val::I(vec![4]));
                    let t = glsl
                        .call(glsl.function("primTriAt"), vec![host.clone()])
                        .ok()
                        .flatten()
                        .expect("page triangle");
                    let g = glsl
                        .call(
                            glsl.function("gpuInterp"),
                            vec![
                                t,
                                Val::f(&[v as f32]),
                                Val::f(&[gx as f32]),
                                Val::f(&[gy as f32]),
                                host,
                            ],
                        )
                        .ok()
                        .flatten()
                        .expect("page byte");
                    assert_eq!(int(g), want, "page {x:?} {y:?} at ({px}, {py})");
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 500, "{checked}");
}

/// Both hosts hand a folded quad's fragment the half its host triangle is, and
/// drop a folded ground cell's first half where its second covers it; off a
/// fold the side test names the triangle, and nothing is dropped.
#[test]
fn a_folded_quad_takes_its_own_half_on_both_hosts() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_fragment_glsl());
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut wgsl = Machine::new(&native, no_fetch());
    let mut glsl = Machine::new(&page, no_fetch());
    glsl.set_uniform("u_flip_y", Val::I(vec![1]));
    let word = Val::f(&[320.0, 240.0, 2.0, 0.0]);
    wgsl.set_uniform("psx_params", word.clone());
    glsl.set_uniform("u_psx", word);
    // Two folds (both apexes on one side of `v1`-`v2`) and a flat quad.
    let quads: [([f32; 4], [f32; 4], bool); 3] = [
        ([10.0, 60.0, 20.0, 30.0], [10.0, 12.0, 70.0, 16.0], true),
        (
            [100.0, 180.0, 90.0, 120.0],
            [100.0, 110.0, 150.0, 90.0],
            true,
        ),
        ([10.0, 60.0, 12.0, 70.0], [10.0, 12.0, 70.0, 66.0], false),
    ];
    let names_of = |v: Val| format!("{v:?}");
    let (mut second, mut covered) = (0, 0);
    for (x, y, folded) in quads {
        // A quad's packet, then a walk-ground cell's.
        for n in [4u32, 5] {
            for bary in [[0.5, 0.25, 0.25, 0.0], [0.0, 0.25, 0.25, 0.5]] {
                for px in (0..200).step_by(6) {
                    for py in (0..160).step_by(6) {
                        let ty = {
                            let f = wgsl.function("fragment_tri");
                            f.arguments[0].ty
                        };
                        let names = wgsl.struct_member_names(ty);
                        let Val::Struct(zero) = wgsl.zero(ty) else {
                            unreachable!()
                        };
                        let mut vals: HashMap<&str, Val> = HashMap::new();
                        let at = [px as f32 + 0.5, py as f32 + 0.5, 0.5, 1.0];
                        vals.insert("clip_pos", Val::f(&at));
                        vals.insert("quad_x", Val::f(&x));
                        vals.insert("quad_y", Val::f(&y));
                        vals.insert("prim_n", Val::u(&[n]));
                        vals.insert("prim_bary", Val::f(&bary));
                        let frag = shader_eval::by_name(&names, &vals, &zero);
                        let host = Val::f(&[px as f32, py as f32]);
                        let call = |m: &mut Machine<'_>, f: &str, a: Vec<Val>| {
                            let f = m.function(f);
                            m.call(f, a).ok().flatten().expect("a value")
                        };
                        let nt = call(
                            &mut wgsl,
                            "fragment_tri",
                            vec![frag.clone(), host.clone(), Val::B(vec![false])],
                        );
                        let nc = call(&mut wgsl, "folded_cell_covered", vec![frag]);
                        glsl.set_global("v_corner_x", Val::f(&x));
                        glsl.set_global("v_corner_y", Val::f(&y));
                        glsl.set_global("v_prim_n", Val::I(vec![n as i32]));
                        glsl.set_global("v_prim_bary", Val::f(&bary));
                        let pt = call(&mut glsl, "fragmentTri", vec![host.clone()]);
                        let pc = call(&mut glsl, "foldedCellCovered", vec![host]);
                        let here = format!("{x:?} {y:?} n {n} {bary:?} at ({px}, {py})");
                        let (nt, pt) = (names_of(nt), names_of(pt));
                        assert_eq!(nt, pt, "triangle, {here}");
                        let (nc, pc) = (names_of(nc), names_of(pc));
                        assert_eq!(nc, pc, "covered, {here}");
                        assert!(folded || nc.contains("false"), "{here}");
                        second += u32::from(folded && bary[0] == 0.0);
                        covered += u32::from(nc.contains("true"));
                    }
                }
            }
        }
    }
    assert!(second > 500 && covered > 10, "{second} {covered}");
}

/// Both hosts name the same packets as a Gouraud textured quad with an edge-on
/// half, which retail links whichever way the other half faces
/// (`0x80045634..0x80045668`, and the flat bank's leaf at
/// `0x80045A38..0x80045A6C`): PSX mode, four corners, the Gouraud group's tag
/// with or without the flat packet's, and no area in either half on the stage's
/// whole pixels.
#[test]
fn a_gt4_with_an_edge_on_half_is_kept_on_both_hosts() {
    let native = parse_wgsl(&compose_scene_lit_shader(VRAM_MESH_SHADER_SRC));
    let page = parse_glsl(&page_fragment_glsl());
    let no_fetch = || -> Box<shader_eval::ImageFetch> { Box::new(|_, _, _| [0, 0, 0, 1]) };
    let mut wgsl = Machine::new(&native, no_fetch());
    let mut glsl = Machine::new(&page, no_fetch());
    let ty = wgsl.function("gt4_half_edge_on").arguments[0].ty;
    let names = wgsl.struct_member_names(ty);
    let Val::Struct(zero) = wgsl.zero(ty) else {
        unreachable!()
    };
    // The first half, then the second, then neither on a line.
    let quads = [
        (
            [248.0, 248.0, 205.0, 209.0],
            [81.0, 81.0, 118.0, 109.0],
            true,
        ),
        ([10.0, 60.0, 10.0, 35.0], [10.0, 10.0, 60.0, 35.0], true),
        ([10.0, 60.0, 10.0, 60.0], [10.0, 10.0, 60.0, 60.0], false),
    ];
    const GT4: u32 = 0x4000;
    const FT4: u32 = 0x0400;
    for (x, y, edge_on) in quads {
        for (tsb, n, snap) in [
            (GT4, 4u32, 1.0),
            (GT4, 4, 0.0),
            (GT4, 3, 1.0),
            (GT4 | FT4, 4, 1.0),
            (FT4, 4, 1.0),
            (0, 4, 1.0),
        ] {
            let word = Val::f(&[320.0, 240.0, snap, 0.0]);
            wgsl.set_uniform("psx_params", word.clone());
            glsl.set_uniform("u_psx", word);
            let mut vals: HashMap<&str, Val> = HashMap::new();
            vals.insert("quad_x", Val::f(&x));
            vals.insert("quad_y", Val::f(&y));
            vals.insert("prim_n", Val::u(&[n]));
            vals.insert("cba_tsb", Val::u(&[0, tsb]));
            let frag = shader_eval::by_name(&names, &vals, &zero);
            glsl.set_global("v_corner_x", Val::f(&x));
            glsl.set_global("v_corner_y", Val::f(&y));
            glsl.set_global("v_prim_n", Val::I(vec![n as i32]));
            let kept = |m: &mut Machine<'_>, f: &str, a: Vec<Val>| {
                let f = m.function(f);
                match m.call(f, a).ok().flatten() {
                    Some(Val::B(b)) => b[0],
                    other => panic!("{other:?}"),
                }
            };
            let want = edge_on && tsb & GT4 != 0 && n == 4 && snap > 0.0;
            let here = format!("{x:?} {y:?} tsb {tsb:#x} n {n} snap {snap}");
            assert_eq!(
                kept(&mut wgsl, "gt4_half_edge_on", vec![frag]),
                want,
                "native {here}"
            );
            assert_eq!(
                kept(&mut glsl, "gt4HalfEdgeOn", vec![Val::u(&[tsb])]),
                want,
                "page {here}"
            );
        }
    }
}

/// A rejected primitive's vertices leave the stage by one `select` over the
/// collected verdicts. Moved inside a branch on `a || b`, primitives nothing
/// rejects went missing on an Adreno 830 in PSX mode, a summon's light beam
/// first; no desktop driver shows it.
#[test]
fn a_rejected_vertex_moves_by_one_select() {
    let vs = VRAM_MESH_SHADER_SRC
        .split("fn vs_main(")
        .nth(1)
        .and_then(|s| s.split("\n}\n").next())
        .expect("the vertex entry");
    assert_eq!(vs.matches("PRIM_REJECTED_CLIP").count(), 1);
    assert!(vs.contains("out.clip_pos = select(clip, PRIM_REJECTED_CLIP, gone > 0.5);"));
}

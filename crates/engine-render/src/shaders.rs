//! WGSL shader sources for the renderer's pipelines, plus the PSX
//! 24->15-bit ordered-dither compose helper. Extracted from the crate root.

mod bare_mesh;
mod blit;
mod color_mesh;
mod glow;
mod lines;
mod prim_reject;
mod psx_interp;
mod psx_prelude;
mod scene_lights;
mod screen_overlay;
mod shadow_mesh;
mod text;
mod texture_filter;
mod vram_mesh;

pub(crate) use bare_mesh::*;
pub(crate) use blit::*;
pub(crate) use color_mesh::*;
pub(crate) use glow::*;
pub(crate) use lines::*;
pub(crate) use prim_reject::*;
pub(crate) use psx_interp::*;
pub(crate) use psx_prelude::*;
pub(crate) use scene_lights::*;
pub(crate) use screen_overlay::*;
pub(crate) use shadow_mesh::*;
pub(crate) use text::*;
pub(crate) use vram_mesh::*;

/// The real scene-lights WGSL, exposed for the lockstep tests in
/// [`crate::scene_lights`].
#[cfg(test)]
pub(crate) fn scene_lights_wgsl_for_tests() -> &'static str {
    SCENE_LIGHTS_REAL_WGSL
}

/// A shader source as this platform builds it: the affine emulation
/// switched to [`affine_emulation_mode`] where the source declares it and
/// the clip positions marked as [`platform_positions`] says, every other
/// source untouched.
pub(crate) fn platform_source(source: String) -> String {
    let source = with_affine_emulation(source, affine_emulation_mode());
    platform_positions(source)
}

/// `source` with an unread variable holding `salt` at the top of every entry
/// point: the same picture from a module no shader cache has seen
/// (`pipes::pipeline_salt`).
pub(crate) fn salted_source(source: &str, salt: u32) -> String {
    let mut out = String::with_capacity(source.len() + 256);
    let mut rest = source;
    while let Some(at) = ["@vertex", "@fragment"]
        .iter()
        .filter_map(|stage| rest.find(stage))
        .min()
    {
        let Some(open) = rest[at..].find('\u{7b}') else {
            break;
        };
        let cut = at + open + 1;
        out.push_str(&rest[..cut]);
        out.push_str(&format!(" var legaia_salt: u32 = {salt}u;"));
        rest = &rest[cut..];
    }
    out + rest
}

/// The affine emulation's declaration in the VRAM-mesh source
/// (`vram_mesh.rs`'s `affine_inputs`), off as written.
const AFFINE_EMULATION_DECL: &str = "const AFFINE_EMULATION: u32 = 0u;";

/// The affine emulation this process builds its VRAM-mesh modules with:
/// `0` off, `1` on - the screen-linear (`@interpolate(linear)`)
/// interpolants rebuilt from perspective-interpolated ones.
///
/// On by default on the Android build: the Adreno 830's `NoPerspective`
/// interpolation scrambles the PSX look's textures (skin as green speckle,
/// floor texels smeared in rows), and the emulation draws them as the
/// desktop does. The desktop and browser builds keep the source as written
/// (the browser's WebGL path already does the same thing in GLSL).
/// `LEGAIA_DIAG_AFFINE` (`0` / `1`) overrides it at run time on any host;
/// an Android build made with `LEGAIA_DIAG_AFFINE=0` leaves it off.
pub(crate) fn affine_emulation_mode() -> u32 {
    if let Ok(v) = std::env::var("LEGAIA_DIAG_AFFINE") {
        return u32::from(!matches!(v.as_str(), "0" | "off"));
    }
    u32::from(
        cfg!(target_os = "android") && !matches!(option_env!("LEGAIA_DIAG_AFFINE"), Some("0")),
    )
}

/// The three screen-linear varyings the affine emulation re-declares.
const AFFINE_VARYINGS: [&str; 3] = [
    "@location(1) @interpolate(linear) uv_affine",
    "@location(4) @interpolate(linear) prim_color",
    "@location(6) @interpolate(linear) prim_bary",
];

/// The fragment entries the affine emulation opens on `affine_inputs`:
/// each takes its input as `in_raw`, and its `// affine entry` line (the
/// first of its body) rebinds `in`.
const AFFINE_ENTRIES: [(&str, &str); 4] = [
    ("fn fs_main(in: VsOut,", "fn fs_main(in_raw: VsOut,"),
    (
        "fn fs_ssao_prepass(in: VsOut,",
        "fn fs_ssao_prepass(in_raw: VsOut,",
    ),
    (
        "fn blend_pass_color(in: VsOut,",
        "fn blend_pass_color(in_raw: VsOut,",
    ),
    (
        "    // affine entry\n",
        "    let in = affine_inputs(in_raw);\n",
    ),
];

/// `source` with its affine emulation (if it declares one) built in `mode`:
/// the switch set and the three varyings left to perspective interpolation.
pub(crate) fn with_affine_emulation(source: String, mode: u32) -> String {
    if mode == 0 || !source.contains(AFFINE_EMULATION_DECL) {
        return source;
    }
    let mut out = source.replacen(
        AFFINE_EMULATION_DECL,
        &format!("const AFFINE_EMULATION: u32 = {mode}u;"),
        1,
    );
    for v in AFFINE_VARYINGS {
        out = out.replace(v, &v.replace(" @interpolate(linear)", ""));
    }
    for (from, to) in AFFINE_ENTRIES {
        out = out.replace(from, to);
    }
    out
}

/// Whether the depth-tested vertex stages compile their clip position
/// `@invariant` ([`invariant_positions`]): on an Android build made with
/// `LEGAIA_DIAG_INVARIANT` set (a diagnostic APK) only.
///
/// Several pipelines draw one vertex through one `vs_main` - the opaque
/// pass, the four blend modes (`GreaterEqual` against the opaque pass's
/// depth), the SSAO pre-pass - and only an invariant position promises the
/// same bits from each. A mobile compiler builds every pipeline on its own
/// and may contract or reassociate the projection differently in each. On
/// the desktop drivers the decoration is not free: it moves a handful of
/// pixels a frame by one step (a vertex's snap or an interpolated colour
/// rounding the other way), so the desktop and browser pictures keep the
/// undecorated build.
pub(crate) const INVARIANT_POSITIONS: bool =
    cfg!(target_os = "android") && option_env!("LEGAIA_DIAG_INVARIANT").is_some();

/// The clip-position outputs the depth-tested vertex stages declare: the
/// `VsOut` field of the mesh, line, glow, overlay and text shaders and the
/// shadow map's bare return.
const POSITION_OUTPUTS: [(&str, &str); 2] = [
    (
        "@builtin(position) clip_pos: vec4<f32>,",
        "@builtin(position) @invariant clip_pos: vec4<f32>,",
    ),
    (
        "-> @builtin(position) vec4<f32> {",
        "-> @builtin(position) @invariant vec4<f32> {",
    ),
];

/// `src` with every clip-position output of [`POSITION_OUTPUTS`] marked
/// `@invariant`. The `VsOut` struct is also the fragment entry's input, so
/// both stages carry the attribute, as WGSL asks.
pub(crate) fn invariant_positions(src: &str) -> String {
    POSITION_OUTPUTS
        .iter()
        .fold(src.to_string(), |s, (from, to)| s.replace(from, to))
}

/// [`invariant_positions`] where [`INVARIANT_POSITIONS`] holds, else `src`.
pub(crate) fn platform_positions(src: String) -> String {
    if INVARIANT_POSITIONS {
        invariant_positions(&src)
    } else {
        src
    }
}

/// Prepend [`PSX_DITHER_WGSL`] (and the stub `scene_point_gain`) to a
/// shaded 3D shader source so its fragment stage can call `psx_dither` /
/// `dyn_light`. WGSL module-scope declarations are order-independent, so
/// the leading helpers are valid ahead of the shader's own structs and
/// entry points. Single-mesh pipelines compile this variant - their
/// layouts carry no lights group, so the point-light layer is the zero
/// stub.
pub(crate) fn compose_psx_shader(base: &str) -> String {
    format!(
        "{PSX_DITHER_WGSL}\n{PSX_BLEND_WGSL}\n{OVERWORLD_CURVE_WGSL}\n{PRIM_NEAR_WGSL}\n{PSX_INTERP_WGSL}\n{EFFECT_CLIP_WGSL}\n{SCENE_LIGHTS_STUB_WGSL}\n{base}"
    )
}

/// The scene-pipeline twin of [`compose_psx_shader`]: same prelude but
/// with the REAL per-scene point-light layer ([`SCENE_LIGHTS_REAL_WGSL`] -
/// lights uniform + shadow-map array at group 2) in place of the stub.
pub(crate) fn compose_scene_lit_shader(base: &str) -> String {
    format!(
        "{PSX_DITHER_WGSL}\n{PSX_BLEND_WGSL}\n{OVERWORLD_CURVE_WGSL}\n{PRIM_NEAR_WGSL}\n{PSX_INTERP_WGSL}\n{EFFECT_CLIP_WGSL}\n{SCENE_LIGHTS_REAL_WGSL}\n{base}"
    )
}

#[cfg(test)]
mod invariant_position_tests {
    use super::*;

    /// Every depth-tested vertex stage, as its pipeline composes it, with
    /// the number of clip-position outputs it declares.
    fn depth_tested_sources() -> Vec<(&'static str, String, usize)> {
        vec![
            (
                "scene vram mesh",
                compose_scene_lit_shader(VRAM_MESH_SHADER_SRC),
                1,
            ),
            (
                "scene colour mesh",
                compose_scene_lit_shader(COLOR_MESH_SHADER_SRC),
                1,
            ),
            ("vram mesh", compose_psx_shader(VRAM_MESH_SHADER_SRC), 1),
            ("mesh", compose_psx_shader(MESH_SHADER_SRC), 1),
            (
                "textured mesh",
                compose_psx_shader(TEXTURED_MESH_SHADER_SRC),
                1,
            ),
            ("lines", LINES_SHADER_SRC.to_string(), 1),
            ("glow", GLOW_SHADER_SRC.to_string(), 1),
            ("shadow map", SHADOW_MESH_SHADER_SRC.to_string(), 1),
            ("text", text_shader_src(), 1),
            ("screen overlay", screen_overlay_shader_src(), 1),
        ]
    }

    #[test]
    fn every_depth_tested_position_is_marked_and_validates() {
        use wgpu::naga;
        for (label, src, outputs) in depth_tested_sources() {
            let marked = invariant_positions(&src);
            assert_eq!(marked.matches("@invariant").count(), outputs, "{label}");
            let module = naga::front::wgsl::parse_str(&marked).unwrap_or_else(|e| {
                panic!("{label} failed to parse: {}", e.emit_to_string(&marked))
            });
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{label} failed to validate: {e:?}"));
        }
    }

    /// A salted source is still valid WGSL with the number in every entry.
    #[test]
    fn a_salted_source_validates() {
        use wgpu::naga;
        for (label, src, _) in depth_tested_sources() {
            let salted = salted_source(&src, 41);
            let module = naga::front::wgsl::parse_str(&salted)
                .unwrap_or_else(|e| panic!("{label}: {}", e.emit_to_string(&salted)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{label}: {e:?}"));
            assert!(
                module.entry_points.iter().all(|e| e
                    .function
                    .local_variables
                    .iter()
                    .any(|(_, v)| v.name.as_deref() == Some("legaia_salt"))),
                "{label}"
            );
        }
    }

    /// The desktop and browser builds compile the sources as written.
    #[test]
    fn only_the_android_build_marks_positions() {
        assert_eq!(INVARIANT_POSITIONS, cfg!(target_os = "android"));
        let src = compose_scene_lit_shader(VRAM_MESH_SHADER_SRC);
        assert_eq!(platform_positions(src.clone()) == src, !INVARIANT_POSITIONS);
    }
}

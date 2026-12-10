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

/// The ground guard's declaration in the VRAM-mesh source
/// (`vram_mesh.rs`'s `ground_guard`), off as written.
const GROUND_GUARD_DECL: &str = "const GROUND_GUARD: u32 = 0u;";

/// The ground guard this process builds its VRAM-mesh modules with: `0`
/// off, `1` correct, `2` paint the fragments it would correct magenta.
///
/// On by default on the Android build only. The guard reroutes a battle
/// ground fragment whose interpolated position has left its primitive, which
/// a desktop GPU never produces, so the desktop and browser builds keep the
/// source as written. `LEGAIA_DIAG_GROUND_GUARD` (`0` / `off`, `1`, `probe`)
/// overrides it at run time on any host; an Android build made with
/// `LEGAIA_DIAG_GROUND_PROBE` set probes instead of correcting.
pub(crate) fn ground_guard_mode() -> u32 {
    if let Ok(v) = std::env::var("LEGAIA_DIAG_GROUND_GUARD") {
        return match v.as_str() {
            "0" | "off" => 0,
            "probe" => 2,
            _ => 1,
        };
    }
    if cfg!(target_os = "android") {
        return if option_env!("LEGAIA_DIAG_GROUND_PROBE").is_some() {
            2
        } else {
            1
        };
    }
    0
}

/// A shader source as this platform builds it: the ground guard switched to
/// [`ground_guard_mode`] where the source declares it, every other source
/// untouched.
pub(crate) fn platform_source(source: String) -> String {
    with_ground_guard(source, ground_guard_mode())
}

/// `source` with its ground guard (if it declares one) built in `mode`.
pub(crate) fn with_ground_guard(source: String, mode: u32) -> String {
    if mode == 0 || !source.contains(GROUND_GUARD_DECL) {
        return source;
    }
    source.replacen(
        GROUND_GUARD_DECL,
        &format!("const GROUND_GUARD: u32 = {mode}u;"),
        1,
    )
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

//! The scene point-light WGSL chunk, real and stub variants.

/// Per-scene point-light layer - the REAL variant, compiled only into the
/// multi-actor **scene** pipelines (VRAM + colour mesh), whose layouts bind
/// the lights uniform + shadow-map array at group 2. Derivation of the
/// lights lives in [`crate::scene_lights`]; the analytic (non-shadow) part
/// of `scene_point_gain` is mirrored there by `point_gain` /
/// `point_attenuation`, and the count is staged to zero whenever dynamic
/// lighting (or its shadow sub-toggle) is off, so this whole layer costs
/// one uniform read on the faithful path.
///
/// Shadowing: each light renders the scene's opaque geometry into one
/// layer of a depth array from a downward cone ([`crate::scene_lights::
/// light_view_proj`]); fragments compare through a 3x3 PCF kernel
/// (`textureSampleCompareLevel`, hardware-filtered comparisons) for soft
/// edges. Fragments outside a light's cone sample as unshadowed - they
/// still attenuate by distance.
pub(crate) const SCENE_LIGHTS_REAL_WGSL: &str = r#"
const SCENE_LIGHT_MAX: u32 = 8u;

struct ScenePointLightU {
    // xyz = world position, w = influence radius (attenuation reaches 0).
    pos_radius: vec4<f32>,
    // rgb = gain colour, w = shadows on (1) / off (0: the light still
    // shades, unshadowed - the `Y` toggle).
    color: vec4<f32>,
    // The light's shadow view-projection (downward cone, 0..1 depth).
    viewproj: mat4x4<f32>,
};

struct SceneLightsU {
    // x = active light count (0 = layer off), y = shadow-map texel size
    // (1 / dimension), z = depth-compare bias, w = the mood's window glow
    // (`LightingMood::window_word`, read by `dyn_window`).
    params: vec4<f32>,
    // Camera-occlusion fade (opt-in see-through-walls enhancement,
    // NON-RETAIL - see `crate::occlusion_fade`): .xy = the player's
    // projected framebuffer pixel, .z = the player's view-space depth,
    // .w = fade strength 0..1 (the host's eased visibility-gate output;
    // 0.0, the default, is the identity - every fragment keeps).
    occl_focus: vec4<f32>,
    // (radius_px, min_keep, depth_margin, feather_px) - the staged
    // `crate::occlusion_fade` constants (radius/feather scaled to the
    // viewport height). Only read while `occl_focus.w` is set.
    occl_params: vec4<f32>,
    // Feet-line rule: .xy = the player's projected feet (framebuffer
    // pixels), .zw = the lift axis (`crate::occlusion_fade::lift_axis`) -
    // `dot(frag - feet, axis)` is 0 on the feet line and 1 where the fade
    // reaches full strength. A zero axis switches the rule off.
    occl_lift: vec4<f32>,
    // The enhanced-lighting mood's ambient floor (rgb) + emissive gain (w)
    // (`scene_lighting::LightingMood::uniforms`'s third word). Read only
    // while the enhancement is on (`light_dir.w`).
    ambient: vec4<f32>,
    // Retail's per-primitive near reject (`prim_near_reject` in
    // engine-ui): (enable, sz_per_w, ot_shift, near_otz). Read by the
    // vertex stage; all-zero (the default) never rejects.
    prim_near: vec4<f32>,
    // The GTE's register limits (`prim_near_reject::gte_saturated_clip`):
    // (sz_per_w, H, primitive total, stage width). Read by the vertex stage
    // under PSX mode; all-zero (the default) leaves every corner where it
    // projects on a 320-wide stage (`psx_stage_w`).
    gte_sat: vec4<f32>,
    // The frame's camera words for the ground emitters
    // (`Renderer::set_gte_camera`): the focus point, `w` set while the draws'
    // matrices hold whole registers, and the eye translation.
    gte_focus: vec4<f32>,
    gte_eye: vec4<f32>,
    // The field ground's depth rule (`Renderer::set_field_ground_drop`) and
    // the frame's dither cut (`Renderer::set_dither_cut`), then the stage's
    // origin in the target (`psx_stage_origin`): (drop, cut depth, x, y).
    // All-zero (the default) keeps retail's buckets and dither.
    ground_drop: vec4<f32>,
    // The temporal frame's jitter in internal pixels (xy, +y down; zw = 0).
    // All-zero while the temporal pass is off.
    taa_jitter: vec4<f32>,
    lights: array<ScenePointLightU, 8u>,
};

@group(2) @binding(0) var<uniform> sl: SceneLightsU;

fn prim_near_params() -> vec4<f32> {
    return sl.prim_near;
}

fn gte_sat_params() -> vec4<f32> {
    return sl.gte_sat;
}

// The stage's width in stage pixels (`Renderer::set_scene_viewport`): the
// 240-line display at the scene viewport's ratio, `gte_sat.w`, or the PSX
// screen's `320` where that is `0` (a 4:3 view).
fn psx_stage_w() -> f32 {
    return select(PSX_STAGE_W, sl.gte_sat.w, sl.gte_sat.w > 0.0);
}

// Where the stage's top-left pixel sits in the target
// (`Renderer::set_scene_viewport`): `ground_drop.zw`, zero unless the scene
// viewport is inset in its target (a pillarboxed shot on a widened one).
fn psx_stage_origin() -> vec2<f32> {
    return sl.ground_drop.zw;
}

fn gte_focus_word() -> vec4<f32> {
    return sl.gte_focus;
}

fn gte_eye_word() -> vec4<f32> {
    return sl.gte_eye;
}

fn ground_drop_param() -> f32 {
    return sl.ground_drop.x;
}

// The frame's dither cut (`Renderer::set_dither_cut`): the scene depth a
// primitive linked nearer than draws undithered, in `CornerDepth`'s forward
// convention (a fragment's reversed-Z depth `z` is nearer when
// `1 - z < cut`), `0` (the default) none.
fn dither_cut_depth() -> f32 {
    return sl.ground_drop.y;
}

// The temporal frame's jitter in pixels (`+y` down): the projection moved
// the geometry by this much. Zero whenever the temporal pass is off.
fn taa_texel_jitter() -> vec2<f32> {
    return sl.taa_jitter.xy;
}

// The battle ground diagnostic (`Renderer::set_ground_diag`): 0 none.
fn ground_diag_mode() -> u32 {
    return u32(sl.taa_jitter.z);
}

// The mood's (ambient rgb, emissive gain) for `dyn_light`.
fn mood_ambient() -> vec4<f32> {
    return sl.ambient;
}

// The mood's window glow for `dyn_window`.
fn mood_window() -> f32 {
    return sl.params.w;
}
@group(2) @binding(1) var t_shadow: texture_depth_2d_array;
@group(2) @binding(2) var s_shadow: sampler_comparison;

// 3x3 PCF visibility of `world_pos` from light `idx`: 0 = fully shadowed,
// 1 = fully lit. Out-of-cone / behind-the-light fragments return 1.0
// (distance attenuation still bounds them).
fn scene_light_shadow(idx: u32, world_pos: vec3<f32>) -> f32 {
    if (sl.lights[idx].color.w < 0.5) {
        return 1.0;
    }
    let clip = sl.lights[idx].viewproj * vec4<f32>(world_pos, 1.0);
    if (clip.w <= 0.0) {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    if (ndc.x < -1.0 || ndc.x > 1.0 || ndc.y < -1.0 || ndc.y > 1.0
        || ndc.z <= 0.0 || ndc.z >= 1.0) {
        return 1.0;
    }
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let depth_ref = ndc.z - sl.params.z;
    let ts = sl.params.y;
    var sum = 0.0;
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let o = vec2<f32>(f32(dx), f32(dy)) * ts;
            sum = sum + textureSampleCompareLevel(
                t_shadow, s_shadow, uv + o, i32(idx), depth_ref);
        }
    }
    return sum / 9.0;
}

// Camera-occlusion fade keep probability for one fragment - 1.0 = keep
// unconditionally (the identity while the enable is off). A fragment
// fades only when it is nearer the camera than the player by more than
// the depth margin, within the screen-space fade circle around the
// player's projected centre, AND above the player's feet on screen; the
// keep ramps from 1.0 at the rim to
// `min_keep` at the centre. The caller discards when
// `occl_bayer(frag) >= keep` (screen-door transparency - no blend state,
// depth writes intact). CPU mirror: `crate::occlusion_fade::
// keep_probability` (kept in lockstep by that module's tests).
// `frag_w` is `@builtin(position).w` = 1/clip_w, so `1/frag_w` is the
// fragment's view-space depth (same recovery as `cue_ramp_ir0`).
//
// `word` is the draw's `flags.z`: a mesh with ground or a roof in it opens
// only `OCCL_BODY_FRAC` of the circle.
const OCCL_BODY_FRAC: f32 = 0.22;
fn occl_keep(frag_px: vec2<f32>, frag_w: f32, word: f32) -> f32 {
    // `.w` is the host's eased fade strength (0..1): 0 = off (identity),
    // fractional values blend the geometric keep toward 1.0 so the
    // screen-door dissolves in/out with the visibility gate.
    let s = sl.occl_focus.w;
    if (s < 0.004) {
        return 1.0;
    }
    let view_z = 1.0 / max(frag_w, 1e-8);
    if (view_z >= sl.occl_focus.z - sl.occl_params.z) {
        return 1.0;
    }
    let d = distance(frag_px, sl.occl_focus.xy);
    let share = select(1.0, OCCL_BODY_FRAC, (word % 2.0) > 1.25);
    let r = sl.occl_params.x * share;
    if (d >= r) {
        return 1.0;
    }
    // Feet-line rule: a fragment at or below the player's feet on screen
    // cannot be hiding them (the floor in front of the character, the foot
    // of the wall that hides them) - see `crate::occlusion_fade::lift_factor`.
    var lift = 1.0;
    if (any(sl.occl_lift.zw != vec2<f32>(0.0))) {
        lift = clamp(dot(frag_px - sl.occl_lift.xy, sl.occl_lift.zw), 0.0, 1.0);
    }
    if (lift <= 0.0) {
        return 1.0;
    }
    let t = smoothstep(r - sl.occl_params.w * share, r, d);
    return mix(1.0, mix(sl.occl_params.y, 1.0, t), s * lift);
}

// Summed point-light gain for one fragment (the `point_gain` argument of
// `dyn_light`). Attenuation `(1 - (d/r)^2)^2`, |N.L| orientation with the
// mixed-winding abs() the global term uses, PCF shadow per light.
fn scene_point_gain(
    world_pos: vec3<f32>,
    vert_normal: vec3<f32>,
    geo_normal: vec3<f32>,
) -> vec3<f32> {
    let n_lights = u32(sl.params.x);
    if (n_lights == 0u) {
        return vec3<f32>(0.0);
    }
    var n = vert_normal;
    if (dot(n, n) < 1e-8) {
        n = geo_normal;
    }
    let n_len = length(n);
    var gain = vec3<f32>(0.0);
    for (var i = 0u; i < SCENE_LIGHT_MAX; i = i + 1u) {
        if (i >= n_lights) {
            break;
        }
        let l = sl.lights[i];
        let to_l = l.pos_radius.xyz - world_pos;
        let dist = length(to_l);
        let radius = l.pos_radius.w;
        if (radius <= 0.0 || dist >= radius) {
            continue;
        }
        var att = clamp(1.0 - (dist * dist) / (radius * radius), 0.0, 1.0);
        att = att * att;
        // Half-Lambert wrap: a lamp grazing a wall still lifts it.
        var lam = DYN_LAMBERT_FALLBACK;
        if (n_len > 1e-6 && dist > 1e-3) {
            lam = abs(dot(n / n_len, to_l / dist)) * 0.5 + 0.5;
        }
        gain = gain + l.color.rgb * (att * lam * scene_light_shadow(i, world_pos));
    }
    return gain;
}
"#;

/// Stub twin of [`SCENE_LIGHTS_REAL_WGSL`] for the single-mesh pipelines,
/// whose layouts carry no lights group: same signature, always zero, so
/// one shader body serves both variants.
pub(crate) const SCENE_LIGHTS_STUB_WGSL: &str = r#"
fn scene_point_gain(
    world_pos: vec3<f32>,
    vert_normal: vec3<f32>,
    geo_normal: vec3<f32>,
) -> vec3<f32> {
    return vec3<f32>(0.0);
}

// Mood stub: the single-mesh pipelines carry no lights block, so they
// light under the daylight mood (`scene_lighting::LightingMood::DAY`).
fn mood_ambient() -> vec4<f32> {
    return vec4<f32>(0.7, 0.7, 0.7, 1.15);
}

// Window-glow stub: daylight - no window glows.
fn mood_window() -> f32 {
    return 0.0;
}

// Camera-occlusion fade stub: the single-mesh pipelines carry no scene
// focus (group 2 is absent from their layouts), so every fragment keeps.
fn occl_keep(frag_px: vec2<f32>, frag_w: f32, word: f32) -> f32 {
    return 1.0;
}

// Per-primitive near reject stub: the single-mesh pipelines carry no scene
// block, so no primitive is ever rejected.
fn prim_near_params() -> vec4<f32> {
    return vec4<f32>(0.0);
}

fn gte_sat_params() -> vec4<f32> {
    return vec4<f32>(0.0);
}

// Stage width stub: the single-mesh pipelines draw a 4:3 stage.
fn psx_stage_w() -> f32 {
    return PSX_STAGE_W;
}

// Stage origin stub: the single-mesh pipelines draw from the target's corner.
fn psx_stage_origin() -> vec2<f32> {
    return vec2<f32>(0.0);
}

fn gte_focus_word() -> vec4<f32> {
    return vec4<f32>(0.0);
}

fn gte_eye_word() -> vec4<f32> {
    return vec4<f32>(0.0);
}

// Field ground depth stub: the single-mesh pipelines keep retail's buckets.
fn ground_drop_param() -> f32 {
    return 0.0;
}

// Dither cut stub: the single-mesh pipelines dither on the draw's word alone.
fn dither_cut_depth() -> f32 {
    return 0.0;
}

// Temporal jitter stub: the single-mesh pipelines are never jittered.
fn taa_texel_jitter() -> vec2<f32> {
    return vec2<f32>(0.0);
}

// Ground diagnostic stub: the single-mesh pipelines draw no battle ground.
fn ground_diag_mode() -> u32 {
    return 0u;
}
"#;

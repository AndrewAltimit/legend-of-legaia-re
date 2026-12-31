//! Screen-space ambient occlusion (an enhancement, NOT retail) over a thin
//! G-buffer: contact shadows where geometry closes over a surface - a
//! wall's foot, the floor under a table, the ground at a character's feet.
//!
//! Shading stays forward. With the toggle on ([`Renderer::set_ssao`]) and a
//! scene camera staged ([`Renderer::set_ssao_camera`]), a
//! [`RenderTarget::Scene`] frame gains:
//!
//! 1. **pre-pass** - the opaque scene draws (textured and untextured, the
//!    same uniform slots and the same vertex entry as the main pass, so the
//!    same fragment wins every pixel) into two targets: the
//!    view-space face normal and the linear view depth (clip `w`). The fragment entries repeat the opaque entries' discards
//!    (effect clip, NCLIP, double-sided copies, the occlusion fade's screen
//!    door, transparent texels, the STP texels a semi prim defers), so the
//!    G-buffer covers exactly the opaque fragments the frame shows. Actor
//!    draws (`flags[2] == 0`, the [`Renderer::set_occlusion_env_draws`]
//!    watermark: the player, NPCs, battle bodies) write their depth with a
//!    zero normal: they occlude the ground around them but receive no AO,
//!    which on a character's own folds reads as shadows across its face.
//!    Normals are flat face normals from the derivatives of the
//!    reconstructed view position - the TMDs author normals only on their
//!    lit rows, and the depth tricks that keep retail's draw order
//!    (`field_far_bucket_depth` and kin) move clip `z`, never `w`. The
//!    depth stands apart because the AO samples read it alone;
//! 2. **AO** - the Alchemy estimator over a golden-angle spiral at full
//!    resolution up to a 540-row output (the native 320 x 240 target), half
//!    above it, times the contact-shadow march toward enhanced lighting's
//!    key light (inert while enhanced lighting is off);
//! 3. **blur** - one separable depth- and normal-aware pass pair;
//! 4. **apply** - inside the main pass, right after the opaque draws: a
//!    full-screen triangle that multiplies the framebuffer by the AO (a
//!    joint-bilateral upsample when AO ran at half resolution). The
//!    semi-transparent prims, the glow sprites, the fog, the bloom and every
//!    screen-space layer draw after it, so none of them darkens.
//!
//! Off, none of this runs: no pass is encoded, no pipeline is built, and
//! the frame is the one it always was. The numbers and the per-sample law
//! are [`legaia_render_kernels::ssao`], which the browser twin shares.

use super::stage_links::with_vertex_tail;
use super::view_cull::Seen;
use super::*;

pub use legaia_render_kernels::ssao::SsaoParams;

/// The pre-pass's normals. Half floats: the pre-pass writes every pixel of the
/// picture, and full ones cost it twice the memory for the same shade.
const NORMAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The words at the AO's size: view normal and linear depth in one read.
const GBUF_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
const AO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
/// The G-buffer's depth on its own, for the passes that read no normal: the AO
/// samples are far apart, and each then costs a quarter of the memory.
const DEPTH_WORD_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

fn target(
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> Option<wgpu::ColorTargetState> {
    Some(wgpu::ColorTargetState {
        format,
        blend,
        write_mask: wgpu::ColorWrites::ALL,
    })
}

/// The frame block every SSAO stage reads, and its view-position
/// reconstruction. Shared by the pre-pass entries (at group 3) and the
/// AO / blur / apply passes (at group 0).
pub(crate) const SSAO_FRAME_WGSL: &str = r#"
// A G-buffer word from an actor draw: a surface with depth (it occludes)
// and a zero normal (it receives no AO). Every real surface writes a unit
// normal.
fn ssao_is_actor(g: vec4<f32>) -> bool {
    return g.w > 0.0 && dot(g.xyz, g.xyz) < 0.25;
}

struct SsaoFrame {
    // (kx, ky, kw): `legaia_render_kernels::ssao::view_scale`; w = the band the
    // G-buffer holds past each side of the target, in pixels (`guard_px`).
    view_k: vec4<f32>,
    // The scene viewport in target pixels (x, y, w, h).
    viewport: vec4<f32>,
    // (radius, bias, intensity, power).
    p0: vec4<f32>,
    // (min_ao, max_radius_frac, min_radius_px, samples).
    p1: vec4<f32>,
    // (blur_radius, blur_depth_sigma, blur_normal_power, blur_sigma).
    p2: vec4<f32>,
    // xy = the blur axis (AO texels), z = the AO downscale, w = 1 for the
    // apply pass's AO-only debug view.
    pass_info: vec4<f32>,
    // (contact_length, contact_thickness, contact_steps, contact_bias).
    p3: vec4<f32>,
    // `legaia_render_kernels::ssao::contact_light`: the key light's view
    // direction and the contact-shadow strength (0 = no march).
    light: vec4<f32>,
};

// A target pixel's view-space position in world units from its linear
// depth `w` (`view_position` in the kernel).
fn ssao_view_pos(f: SsaoFrame, px: vec2<f32>, w: f32) -> vec3<f32> {
    let ndc = vec2<f32>(
        (px.x - f.viewport.x) / f.viewport.z * 2.0 - 1.0,
        1.0 - (px.y - f.viewport.y) / f.viewport.w * 2.0,
    );
    return vec3<f32>(ndc.x * w * f.view_k.x, ndc.y * w * f.view_k.y, w * f.view_k.z);
}
"#;

/// What the pre-pass writes: the G-buffer word as its normal and its depth.
const SSAO_GBUFFER_OUT_WGSL: &str = r#"
struct GBufferOut {
    @location(0) normal: vec4<f32>,
    @location(1) depth: f32,
};
"#;

/// The pre-pass's G-buffer word for one fragment: the face normal from the
/// derivatives of the reconstructed view position, turned to face the
/// camera, and the linear depth. Called ahead of any discard so the
/// derivatives are taken in uniform control flow.
const SSAO_PREPASS_COMMON_WGSL: &str = r#"
@group(3) @binding(0) var<uniform> ssao_frame: SsaoFrame;

// A corner's clip position in the pre-pass, whose viewport holds the picture
// and the band round it: the picture's own pixels keep their places.
fn ssao_widen(clip: vec4<f32>) -> vec4<f32> {
    let size = ssao_frame.viewport.zw;
    return vec4<f32>(clip.xy * (size / (size + 2.0 * ssao_frame.view_k.w)), clip.zw);
}

// A pre-pass fragment with its position counted from the picture's corner, as
// the main pass counts it.
fn ssao_in_picture(in: VsOut) -> VsOut {
    var out = in;
    out.clip_pos = vec4<f32>(in.clip_pos.xy - ssao_frame.view_k.w, in.clip_pos.zw);
    return out;
}

fn ssao_gbuffer_word(frag: vec4<f32>) -> vec4<f32> {
    let w = 1.0 / max(frag.w, 1e-8);
    // An actor draw (`flags[2] == 0`, `OCCL_WORD_ACTOR`: the player, NPCs,
    // battle bodies) writes the receiver-less word: its depth, so it still
    // occludes the ground around it, and a zero normal, which the passes
    // read as "no AO on this pixel" (`ssao_is_actor`). An environment draw
    // the occlusion fade leaves solid (`OCCL_WORD_ENV_SOLID`, `0.5`) is
    // still a receiver.
    if (u.flags.z < 0.25) {
        return vec4<f32>(0.0, 0.0, 0.0, w);
    }
    let p = ssao_view_pos(ssao_frame, frag.xy, w);
    var n = cross(dpdx(p), dpdy(p));
    let len = length(n);
    if (len < 1e-12) {
        n = -normalize(p);
    } else {
        n = n / len;
        if (dot(n, p) > 0.0) {
            n = -n;
        }
    }
    return vec4<f32>(n, w);
}
"#;

/// The textured pre-pass entry: `fs_main`'s discards, then the G-buffer
/// word. Keep the discard chain in step with `fs_main` in
/// `VRAM_MESH_SHADER_SRC`.
const SSAO_PREPASS_VRAM_WGSL: &str = r#"
@fragment
fn fs_ssao_prepass(in: VsOut, @builtin(front_facing) host_facing: bool) -> GBufferOut {
    // affine entry
    return ssao_prepass(ssao_in_picture(in), host_facing);
}

fn ssao_prepass(in: VsOut, host_facing: bool) -> GBufferOut {
    let front_facing = packet_facing(in, host_facing);
    let uv_dy = dpdy(in.uv_affine);
    let bary_dy = dpdy(in.prim_bary);
    let uv_dx = dpdx(in.uv_affine);
    let bary_dx = dpdx(in.prim_bary);
    let g = ssao_gbuffer_word(in.clip_pos);
    if effect_clipped(in.world_pos) {
        discard;
    }
    if winding_dropped(in, front_facing) || folded_cell_covered(in) {
        discard;
    }
    if pair_copy_hidden(in, front_facing) {
        discard;
    }
    if ((u.flags.z % 2.0) > 0.75
        && occl_bayer(in.clip_pos.xy) >= occl_keep(in.clip_pos.xy, in.clip_pos.w, u.flags.z)) {
        discard;
    }
    let tsb = in.cba_tsb.y;
    let cba = in.cba_tsb.x;
    let tin = taa_dejittered(in, uv_dx, uv_dy, bary_dx, bary_dy);
    let texel = sample_prim_texel(
        psx_texel_uv(tin.uv_affine, uv_dx, uv_dy, tin.prim_bary, bary_dx, bary_dy, in.clip_pos.x),
        tin.uv_affine, uv_dx, uv_dy, tin.prim_bary, bary_dx, bary_dy, cba, tsb, u.palette.w > 0.5,
    );
    let word = texel.word;
    if texel.color.a <= 0.0 {
        discard;
    }
    if u.flags.y >= 0.5 && ((tsb & 0x8000u) != 0u || u.flags.y >= 1.5)
        && ((word >> 15u) & 1u) == 1u {
        discard;
    }
    return GBufferOut(vec4<f32>(g.xyz, 0.0), g.w);
}
"#;

/// The untextured pre-pass entry: the colour mesh's `fs_main` discards.
const SSAO_PREPASS_COLOR_WGSL: &str = r#"
@fragment
fn fs_ssao_prepass(in: VsOut, @builtin(front_facing) host_facing: bool) -> GBufferOut {
    return ssao_prepass(ssao_in_picture(in), host_facing);
}

fn ssao_prepass(in: VsOut, host_facing: bool) -> GBufferOut {
    let front_facing = host_facing != fill_apart_second(in);
    let g = ssao_gbuffer_word(in.clip_pos);
    if effect_clipped(in.world_pos) {
        discard;
    }
    if fill_dropped(in, front_facing) {
        discard;
    }
    if ((in.blend & 0x4000u) != 0u && front_facing) {
        discard;
    }
    if (u.flags.y >= 0.5 && ((in.blend & 0x8000u) != 0u || u.flags.y >= 1.5)) {
        discard;
    }
    if ((u.flags.z % 2.0) > 0.75
        && occl_bayer(in.clip_pos.xy) >= occl_keep(in.clip_pos.xy, in.clip_pos.w, u.flags.z)) {
        discard;
    }
    return GBufferOut(vec4<f32>(g.xyz, 0.0), g.w);
}
"#;

/// The AO, blur and apply passes. Each helper mirrors the function of the
/// same name in `legaia_render_kernels::ssao`.
pub(crate) const SSAO_PASS_WGSL: &str = r#"
@group(0) @binding(0) var<uniform> f: SsaoFrame;
// The G-buffer's normals (`xyz`) at full size.
@group(0) @binding(1) var t_normal: texture_2d<f32>;
@group(0) @binding(2) var t_ao: texture_2d<f32>;
// The G-buffer's depths alone.
@group(0) @binding(3) var t_depth: texture_2d<f32>;
// The G-buffer words of the pixels the AO texels stand for (`texel_pixel`),
// at the AO's size: neighbours there are neighbours in memory.
@group(0) @binding(4) var t_gsmall: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var out: VOut;
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    return out;
}

const TAU: f32 = 6.2831853;
const GOLDEN_ANGLE: f32 = 2.3999632;

fn spin(px: vec2<f32>) -> f32 {
    return fract(52.982918 * fract(0.06711056 * px.x + 0.00583715 * px.y));
}

fn sample_offset(i: u32, n: u32, s: f32) -> vec2<f32> {
    let t = (f32(i) + 0.5) / f32(max(n, 1u));
    let r = sqrt(t);
    let a = f32(i) * GOLDEN_ANGLE + s * TAU;
    return vec2<f32>(r * cos(a), r * sin(a));
}

fn radius_px(view_z: f32) -> f32 {
    if (view_z <= 0.0 || f.view_k.y <= 0.0) {
        return 0.0;
    }
    let px = f.p0.x * 0.5 * f.viewport.w * f.view_k.z / (f.view_k.y * view_z);
    return min(px, f.p1.y * f.viewport.w);
}

fn occlusion_term(v: vec3<f32>, n: vec3<f32>, view_z: f32) -> f32 {
    let vv = dot(v, v);
    let r2 = f.p0.x * f.p0.x;
    let falloff = max(1.0 - vv / r2, 0.0);
    let num = max(dot(v, n) - f.p0.y * view_z, 0.0);
    return f.p0.x * num / (vv + 0.01 * r2) * falloff;
}

fn ao_from_sum(sum: f32, n: u32) -> f32 {
    let a = clamp(1.0 - f.p0.z * sum / f32(max(n, 1u)), 0.0, 1.0);
    return max(pow(a, f.p0.w), f.p1.x);
}

fn blur_weight(t: f32, z0: f32, z: f32, n0: vec3<f32>, n: vec3<f32>) -> f32 {
    if (z <= 0.0) {
        return 0.0;
    }
    let g = exp(-(t * t) / (2.0 * f.p2.w * f.p2.w));
    let dz = abs(z - z0) / (max(z0, 1e-3) * f.p2.y);
    let dw = exp(-(dz * dz));
    let nw = pow(max(dot(n0, n), 0.0), f.p2.z);
    return g * dw * nw;
}

// A view-space point's target pixel (`view_to_ndc` in the kernel, then the
// viewport with y down).
fn view_to_px(q: vec3<f32>) -> vec2<f32> {
    let w = q.z / f.view_k.z;
    let ndc = vec2<f32>(q.x / (w * f.view_k.x), q.y / (w * f.view_k.y));
    return vec2<f32>(
        f.viewport.x + (ndc.x * 0.5 + 0.5) * f.viewport.z,
        f.viewport.y + (0.5 - ndc.y * 0.5) * f.viewport.w,
    );
}

fn contact_hit(ray_z: f32, scene_z: f32) -> f32 {
    let dz = ray_z - scene_z;
    if (dz > f.p3.w * ray_z && dz < f.p3.y) {
        return 1.0;
    }
    return 0.0;
}

fn contact_fade(t: f32) -> f32 {
    return clamp(1.0 - t / max(f.p3.x, 1e-3), 0.0, 1.0);
}

fn contact_from_hit(hit: f32, ndl: f32, strength: f32) -> f32 {
    let facing = clamp(ndl * 4.0, 0.0, 1.0);
    return 1.0 - strength * clamp(hit, 0.0, 1.0) * facing;
}

// The target's size: the G-buffer's without its band.
fn gbuf_dims() -> vec2<i32> {
    return vec2<i32>(textureDimensions(t_depth)) - vec2<i32>(2 * guard());
}

fn ao_dims() -> vec2<i32> {
    return vec2<i32>(textureDimensions(t_ao));
}

// The full-resolution pixel an AO texel stands for.
fn texel_pixel(t: vec2<i32>) -> vec2<i32> {
    let d = i32(f.pass_info.z);
    return clamp(t * d + vec2<i32>(d / 2), vec2<i32>(0), gbuf_dims() - vec2<i32>(1));
}

fn guard() -> i32 {
    return i32(f.view_k.w);
}

// The G-buffer word of a full-resolution pixel.
fn gbuf_word(px: vec2<i32>) -> vec4<f32> {
    let at = px + vec2<i32>(guard());
    return vec4<f32>(textureLoad(t_normal, at, 0).xyz, textureLoad(t_depth, at, 0).r);
}

// Its depth alone. `px` may lie in the band past the target's edge.
fn gbuf_depth(px: vec2<i32>) -> f32 {
    return textureLoad(t_depth, px + vec2<i32>(guard()), 0).r;
}

// The first and the last pixel the G-buffer holds.
fn gbuf_first() -> vec2<i32> {
    return vec2<i32>(-guard());
}

fn gbuf_last() -> vec2<i32> {
    return gbuf_dims() + vec2<i32>(guard() - 1);
}

struct AoOut {
    @location(0) ao: vec4<f32>,
    @location(1) word: vec4<f32>,
};

@fragment
fn fs_ao(in: VOut) -> AoOut {
    let c = texel_pixel(vec2<i32>(in.pos.xy));
    let g = gbuf_word(c);
    return AoOut(ao_texel(in, c, g), g);
}

fn ao_texel(in: VOut, c: vec2<i32>, g: vec4<f32>) -> vec4<f32> {
    if (g.w <= 0.0 || ssao_is_actor(g)) {
        return vec4<f32>(1.0);
    }
    let pc = vec2<f32>(c) + vec2<f32>(0.5);
    let p = ssao_view_pos(f, pc, g.w);
    let r = radius_px(p.z);
    if (r < f.p1.z) {
        return vec4<f32>(1.0);
    }
    let n = g.xyz;
    let ns = u32(f.p1.w);
    let s = spin(floor(in.pos.xy));
    let lo = gbuf_first();
    let hi = gbuf_last();
    var sum = 0.0;
    for (var i = 0u; i < ns; i = i + 1u) {
        let q = clamp(vec2<i32>(round(pc + sample_offset(i, ns, s) * r)), lo, hi);
        let wq = gbuf_depth(q);
        if (wq <= 0.0) {
            continue;
        }
        let v = ssao_view_pos(f, vec2<f32>(q) + vec2<f32>(0.5), wq) - p;
        sum = sum + occlusion_term(v, n, p.z);
    }
    return vec4<f32>(max(ao_from_sum(sum, ns) * contact_shadow(p, n, s), f.p1.x));
}

// The contact-shadow march toward the key light from view point `p` with
// normal `n`, its start jittered by `s` of a step; 1.0 is unshadowed.
fn contact_shadow(p: vec3<f32>, n: vec3<f32>, s: f32) -> f32 {
    let strength = f.light.w;
    let l = f.light.xyz;
    let ndl = dot(n, l);
    if (strength <= 0.0 || ndl <= 0.0) {
        return 1.0;
    }
    let steps = u32(f.p3.z);
    let origin = p + n * (f.p3.w * p.z);
    let lo = gbuf_first();
    let hi = gbuf_last();
    var hit = 0.0;
    for (var i = 0u; i < steps; i = i + 1u) {
        let t = (f32(i) + s) / f32(max(steps, 1u)) * f.p3.x;
        let q = origin + l * t;
        if (q.z <= 0.0) {
            break;
        }
        let px = vec2<i32>(floor(view_to_px(q)));
        if (any(px < lo) || any(px > hi)) {
            break;
        }
        let wq = gbuf_depth(px);
        if (wq <= 0.0) {
            continue;
        }
        hit = max(hit, contact_hit(q.z, wq * f.view_k.z) * contact_fade(t));
    }
    return contact_from_hit(hit, ndl, strength);
}

@fragment
fn fs_blur(in: VOut) -> @location(0) vec4<f32> {
    let t = vec2<i32>(in.pos.xy);
    let g0 = textureLoad(t_gsmall, t, 0);
    let a0 = textureLoad(t_ao, t, 0).r;
    if (g0.w <= 0.0 || ssao_is_actor(g0)) {
        return vec4<f32>(a0);
    }
    let axis = vec2<i32>(f.pass_info.xy);
    let hi = ao_dims() - vec2<i32>(1);
    let taps = i32(f.p2.x);
    // Most of a frame is open ground at one AO value, and any mean of equal
    // values is that value: such a texel never reads the G-buffer's words,
    // which are sixteen bytes each.
    var flat_ao = true;
    for (var k = -taps; k <= taps; k = k + 1) {
        if (textureLoad(t_ao, clamp(t + axis * k, vec2<i32>(0), hi), 0).r != a0) {
            flat_ao = false;
            break;
        }
    }
    if (flat_ao) {
        return vec4<f32>(a0);
    }
    var sum = a0;
    var wsum = 1.0;
    for (var k = -taps; k <= taps; k = k + 1) {
        if (k == 0) {
            continue;
        }
        let tt = clamp(t + axis * k, vec2<i32>(0), hi);
        let g = textureLoad(t_gsmall, tt, 0);
        // An actor texel holds no AO: the ground beside a character's feet
        // averages only its own kind.
        let w = select(blur_weight(f32(k), g0.w, g.w, g0.xyz, g.xyz), 0.0, ssao_is_actor(g));
        sum = sum + textureLoad(t_ao, tt, 0).r * w;
        wsum = wsum + w;
    }
    return vec4<f32>(sum / wsum);
}

// The multiplier at a full-resolution pixel: 1 where the pre-pass left it
// empty (sky, backdrops, the letterbox) and on an actor, else its AO - the
// texel itself at full resolution, a joint-bilateral blend of the four nearest
// texels at half (bilinear weights times the blur's depth and normal terms
// against this pixel). Open ground answers 1 from the AO alone.
fn ao_at(px: vec2<i32>) -> f32 {
    let d = f.pass_info.z;
    if (d < 1.5) {
        let a = textureLoad(t_ao, px, 0).r;
        if (a == 1.0) {
            return 1.0;
        }
        let g = gbuf_word(px);
        return select(a, 1.0, g.w <= 0.0 || ssao_is_actor(g));
    }
    let base = (vec2<f32>(px) + vec2<f32>(0.5)) / d - vec2<f32>(0.5);
    let i0 = vec2<i32>(floor(base));
    let fr = base - floor(base);
    let hi = ao_dims() - vec2<i32>(1);
    // Four equal texels blend to themselves (`fs_blur`'s shortcut).
    let a00 = textureLoad(t_ao, clamp(i0, vec2<i32>(0), hi), 0).r;
    let a10 = textureLoad(t_ao, clamp(i0 + vec2<i32>(1, 0), vec2<i32>(0), hi), 0).r;
    let a01 = textureLoad(t_ao, clamp(i0 + vec2<i32>(0, 1), vec2<i32>(0), hi), 0).r;
    let a11 = textureLoad(t_ao, clamp(i0 + vec2<i32>(1, 1), vec2<i32>(0), hi), 0).r;
    let level = a00 == a10 && a00 == a01 && a00 == a11;
    if (level && a00 == 1.0) {
        return 1.0;
    }
    let g = gbuf_word(px);
    if (g.w <= 0.0 || ssao_is_actor(g)) {
        return 1.0;
    }
    if (level) {
        return a00;
    }
    let four = vec4<f32>(a00, a10, a01, a11);
    var sum = 0.0;
    var wsum = 0.0;
    for (var j = 0; j < 4; j = j + 1) {
        let o = vec2<i32>(j & 1, j >> 1u);
        let t = clamp(i0 + o, vec2<i32>(0), hi);
        let bx = select(1.0 - fr.x, fr.x, o.x == 1);
        let by = select(1.0 - fr.y, fr.y, o.y == 1);
        let gt = textureLoad(t_gsmall, t, 0);
        let w = select(bx * by * blur_weight(0.0, g.w, gt.w, g.xyz, gt.xyz), 0.0, ssao_is_actor(gt))
            + 1e-5 * bx * by;
        sum = sum + four[j] * w;
        wsum = wsum + w;
    }
    return sum / max(wsum, 1e-8);
}

// Apply: the multiplier the blend state multiplies the framebuffer by
// (`dst * src`). A pixel at 1 stays as it is, unread and unwritten; the
// AO-only debug view (`pass_info.w`) shows it white.
@fragment
fn fs_apply(in: VOut) -> @location(0) vec4<f32> {
    let a = ao_at(vec2<i32>(in.pos.xy));
    if (a == 1.0 && f.pass_info.w < 0.5) {
        discard;
    }
    return vec4<f32>(a, a, a, 1.0);
}
"#;

/// What the pre-pass adds at the end of the scene's vertex entry.
const WIDEN_VERTEX_TAIL: &str = "    out.clip_pos = ssao_widen(out.clip_pos);\n";

/// The pre-pass shader source: the scene shader, its corners placed in the
/// wider viewport, with the frame block and the pre-pass entry appended (WGSL
/// declarations are order-free).
fn widened(scene: &str, entry: &str) -> String {
    let scene = with_vertex_tail(&compose_scene_lit_shader(scene), WIDEN_VERTEX_TAIL);
    format!(
        "{scene}\n{SSAO_FRAME_WGSL}\n{SSAO_GBUFFER_OUT_WGSL}\n{SSAO_PREPASS_COMMON_WGSL}\n{entry}"
    )
}

pub(crate) fn prepass_vram_source() -> String {
    widened(VRAM_MESH_SHADER_SRC, SSAO_PREPASS_VRAM_WGSL)
}

pub(crate) fn prepass_color_source() -> String {
    widened(COLOR_MESH_SHADER_SRC, SSAO_PREPASS_COLOR_WGSL)
}

/// A pre-pass source over the picture alone, for the stage's key pass, which
/// takes its discards and has no frame block to read a band from.
pub(crate) fn over_the_picture(prepass: &str) -> String {
    (prepass.replacen(WIDEN_VERTEX_TAIL, "", 1)).replacen(
        "ssao_prepass(ssao_in_picture(in),",
        "ssao_prepass(in,",
        1,
    )
}

pub(crate) fn pass_source() -> String {
    format!("{SSAO_FRAME_WGSL}\n{SSAO_PASS_WGSL}")
}

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct SsaoFrameUniform {
    view_k: [f32; 4],
    viewport: [f32; 4],
    p0: [f32; 4],
    p1: [f32; 4],
    p2: [f32; 4],
    pass_info: [f32; 4],
    p3: [f32; 4],
    light: [f32; 4],
}

/// The size-dependent half: the G-buffer, the two AO ping-pong targets and
/// the bind groups over them.
struct SsaoTargets {
    size: (u32, u32),
    /// The band round the target the G-buffer holds, in pixels: `guard_px`
    /// under SSAO, none where the temporal pass alone reads the depth.
    guard: u32,
    /// The wider pre-pass's own depth; without a band it borrows the main one.
    zbuf: Option<wgpu::TextureView>,
    downscale: u32,
    normal_view: wgpu::TextureView,
    depth_word_view: wgpu::TextureView,
    gsmall_view: wgpu::TextureView,
    a_view: wgpu::TextureView,
    b_view: wgpu::TextureView,
    /// AO (reads the G-buffer), blur into B (reads A), blur into A (reads
    /// B), apply (reads A).
    bg_ao: wgpu::BindGroup,
    bg_h: wgpu::BindGroup,
    bg_v: wgpu::BindGroup,
    bg_apply: wgpu::BindGroup,
}

/// The pass's GPU resources. The pipelines are declared with the renderer's
/// others, so the warm-up builds them (through the pipeline cache) before the
/// first scene that runs SSAO.
pub(crate) struct SsaoPass {
    prepass_vram: PerLook<Pipe>,
    prepass_color: PerLook<Pipe>,
    ao: Pipe,
    blur: Pipe,
    apply: Pipe,
    apply_debug: Pipe,
    pass_bgl: wgpu::BindGroupLayout,
    /// AO, horizontal blur, vertical blur, apply (the pre-pass reads the
    /// AO block's frame words through `prepass_bg`).
    ubufs: [wgpu::Buffer; 4],
    prepass_bg: wgpu::BindGroup,
    targets: Option<SsaoTargets>,
}

impl SsaoPass {
    /// `groups` are the scene pipelines' bind groups: uniforms, VRAM, lights.
    pub(crate) fn new(
        device: &wgpu::Device,
        view_format: wgpu::TextureFormat,
        groups: [&wgpu::BindGroupLayout; 3],
        pipes: &mut Pipes,
    ) -> Self {
        static VRAM_ATTRS: [wgpu::VertexAttribute; 11] = construct::vram_vertex_attributes();
        static COLOR_ATTRS: [wgpu::VertexAttribute; 7] = construct::color_mesh_vertex_attributes();
        let uniform_entry = |visibility| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let prepass_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ssao prepass frame bgl"),
            entries: &[uniform_entry(wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let pass_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ssao pass bgl"),
            entries: &[
                uniform_entry(wgpu::ShaderStages::FRAGMENT),
                tex_entry(1),
                tex_entry(2),
                tex_entry(3),
                tex_entry(4),
            ],
        });
        let ubufs: [wgpu::Buffer; 4] = std::array::from_fn(|_| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ssao frame uniforms"),
                size: std::mem::size_of::<SsaoFrameUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let prepass_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ssao prepass frame bg"),
            layout: &prepass_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ubufs[0].as_entire_binding(),
            }],
        });

        // Pre-pass: the scene layouts plus the frame block at group 3.
        let prepass_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ssao prepass layout"),
            bind_group_layouts: &[
                Some(groups[0]),
                Some(groups[1]),
                Some(groups[2]),
                Some(&prepass_bgl),
            ],
            immediate_size: 0,
        });
        let prepass = |pipes: &mut Pipes,
                       label: &'static str,
                       src: String,
                       layout: wgpu::VertexBufferLayout<'static>| {
            let module = pipes.module(label, src);
            let prepass_layout = prepass_layout.clone();
            pipes.defer(label, move |device, cache| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&prepass_layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_main"),
                        buffers: &[Some(layout)],
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs_ssao_prepass"),
                        targets: &[target(NORMAL_FORMAT, None), target(DEPTH_WORD_FORMAT, None)],
                        compilation_options: Default::default(),
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(true),
                        depth_compare: Some(wgpu::CompareFunction::Greater),
                        stencil: wgpu::StencilState::default(),
                        bias: wgpu::DepthBiasState::default(),
                    }),
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache,
                })
            })
        };
        let prepass_vram = PerLook::declare(pipes, |pipes, look| {
            prepass(
                pipes,
                "ssao prepass (vram mesh)",
                look_source(prepass_vram_source(), look),
                construct::vram_vertex_layout(&VRAM_ATTRS),
            )
        });
        let prepass_color = PerLook::declare(pipes, |pipes, look| {
            prepass(
                pipes,
                "ssao prepass (colour mesh)",
                look_source(prepass_color_source(), look),
                construct::color_mesh_vertex_layout(&COLOR_ATTRS),
            )
        });

        let module = pipes.module("ssao passes", pass_source());
        let pass_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ssao pass layout"),
            bind_group_layouts: &[Some(&pass_bgl)],
            immediate_size: 0,
        });
        let mut full =
            |entry: &'static str, targets: Vec<Option<wgpu::ColorTargetState>>, depth: bool| {
                let (pass_layout, module) = (pass_layout.clone(), module.clone());
                pipes.defer("ssao pass", move |device, cache| {
                    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                        label: Some("ssao pass"),
                        layout: Some(&pass_layout),
                        vertex: wgpu::VertexState {
                            module: &module,
                            entry_point: Some("vs_main"),
                            buffers: &[],
                            compilation_options: Default::default(),
                        },
                        fragment: Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some(entry),
                            targets: &targets,
                            compilation_options: Default::default(),
                        }),
                        primitive: wgpu::PrimitiveState::default(),
                        // The apply draw runs inside the main pass, which carries the
                        // depth attachment: test nothing, write nothing.
                        depth_stencil: depth.then_some(wgpu::DepthStencilState {
                            format: DEPTH_FORMAT,
                            depth_write_enabled: Some(false),
                            depth_compare: Some(wgpu::CompareFunction::Always),
                            stencil: wgpu::StencilState::default(),
                            bias: wgpu::DepthBiasState::default(),
                        }),
                        multisample: wgpu::MultisampleState::default(),
                        multiview_mask: None,
                        cache,
                    })
                })
            };
        // `framebuffer * ao`, alpha kept.
        let multiply = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Dst,
                dst_factor: wgpu::BlendFactor::Zero,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        Self {
            prepass_vram,
            prepass_color,
            ao: full(
                "fs_ao",
                vec![target(AO_FORMAT, None), target(GBUF_FORMAT, None)],
                false,
            ),
            blur: full("fs_blur", vec![target(AO_FORMAT, None)], false),
            apply: full("fs_apply", vec![target(view_format, Some(multiply))], true),
            apply_debug: full("fs_apply", vec![target(view_format, None)], true),
            pass_bgl,
            ubufs,
            prepass_bg,
            targets: None,
        }
    }

    /// (Re)build the size-dependent targets for a `w x h` target and a band of
    /// `guard` pixels round it.
    /// `picture` is the target the frame draws into and `(w, h)` as much of it
    /// as the 3D half covers, from the origin.
    fn ensure_targets(
        &mut self,
        device: &wgpu::Device,
        picture: (u32, u32),
        (w, h): (u32, u32),
        guard: u32,
    ) {
        // By the whole picture: a smaller 3D half must not cost more AO.
        let d = legaia_render_kernels::ssao::ao_downscale(picture.0, picture.1);
        // The main depth target serves where it is this size.
        let own_depth = guard > 0 || picture != (w, h);
        if (self.targets.as_ref()).is_some_and(|t| {
            t.size == (w, h)
                && t.guard == guard
                && t.downscale == d
                && t.zbuf.is_some() == own_depth
        }) {
            return;
        }
        let tex = |label, tw: u32, th: u32, format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: tw.max(1),
                        height: th.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let (aw, ah) = (w.div_ceil(d), h.div_ceil(d));
        let (gw, gh) = (w + 2 * guard, h + 2 * guard);
        let normal_view = tex("ssao normals", gw, gh, NORMAL_FORMAT);
        let depth_word_view = tex("ssao depth words", gw, gh, DEPTH_WORD_FORMAT);
        let zbuf = own_depth.then(|| tex("ssao prepass depth", gw, gh, DEPTH_FORMAT));
        let gsmall_view = tex("ssao g-buffer at ao size", aw, ah, GBUF_FORMAT);
        let a_view = tex("ssao ao a", aw, ah, AO_FORMAT);
        let b_view = tex("ssao ao b", aw, ah, AO_FORMAT);
        let bg = |ubuf: &wgpu::Buffer, ao: &wgpu::TextureView, small: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ssao pass bg"),
                layout: &self.pass_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: ubuf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&normal_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(ao),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&depth_word_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(small),
                    },
                ],
            })
        };
        self.targets = Some(SsaoTargets {
            size: (w, h),
            guard,
            zbuf,
            downscale: d,
            // The AO pass reads no AO and writes the small G-buffer; B and
            // the full one are bound only to fill the slots.
            bg_ao: bg(&self.ubufs[0], &b_view, &normal_view),
            bg_h: bg(&self.ubufs[1], &a_view, &gsmall_view),
            bg_v: bg(&self.ubufs[2], &b_view, &gsmall_view),
            bg_apply: bg(&self.ubufs[3], &a_view, &gsmall_view),
            depth_word_view,
            gsmall_view,
            normal_view,
            a_view,
            b_view,
        });
    }

    fn fullscreen(
        enc: &mut wgpu::CommandEncoder,
        label: &'static str,
        pipeline: &wgpu::RenderPipeline,
        bg: &wgpu::BindGroup,
        targets: &[&wgpu::TextureView],
    ) {
        let attach = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        let targets: Vec<_> = targets.iter().copied().map(attach).collect();
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &targets,
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            multiview_mask: None,
            timestamp_writes: super::gpu_time::pass(label),
        });
        rp.set_pipeline(pipeline);
        rp.set_bind_group(0, bg, &[]);
        rp.draw(0..3, 0..1);
    }
}

/// Whether a frame runs SSAO, and the view-space reconstruction factors it
/// runs with: the toggle on and a scene camera staged whose rows are not
/// degenerate. `None` - the renderer default, every retail-pinned host -
/// encodes nothing.
pub(crate) fn ssao_gate(on: bool, camera: Option<Mat4>) -> Option<[f32; 3]> {
    if !on {
        return None;
    }
    let k = legaia_render_kernels::ssao::view_scale(&camera?.to_cols_array());
    (!k.contains(&0.0)).then_some(k)
}

/// The contact-shadow word (`legaia_render_kernels::ssao::contact_light`)
/// under the staged scene camera. Every camera a host stages here takes
/// retail's Y-down points: the field, world-map, scripted and debug cameras
/// post-multiply the window's world flip, and a battle's is composed with
/// the battle stage model. (The browser play page keeps a Y-up field frame
/// and passes that to the kernel itself.)
pub fn contact_key_light(
    params: &SsaoParams,
    camera: &Mat4,
    mood: &legaia_render_kernels::scene_lighting::LightingMood,
    enhanced: bool,
) -> [f32; 4] {
    legaia_render_kernels::ssao::contact_light(
        params,
        &camera.to_cols_array(),
        mood.key_dir,
        mood.key_rgb,
        true,
        enhanced,
    )
}

impl Renderer {
    /// Toggle the **SSAO enhancement** (see the module docs). Off by default,
    /// and off draws the frame exactly as without the feature. The play
    /// window mirrors the persisted `OptionsState::ssao` into it.
    pub fn set_ssao(&self, enable: bool) {
        self.ssao_on.set(enable);
    }

    /// Whether SSAO is on.
    pub fn ssao(&self) -> bool {
        self.ssao_on.get()
    }

    /// Stage this frame's scene camera (world to clip, before the reversed-Z
    /// remap) for SSAO's view-space reconstruction; `None` leaves the pass
    /// inert for the frame. Held until the next call. It takes retail's
    /// Y-down points ([`contact_key_light`]).
    pub fn set_ssao_camera(&self, world_to_clip: Option<Mat4>) {
        self.ssao_camera.set(world_to_clip);
    }

    /// Replace the SSAO response (the shared defaults otherwise).
    pub fn set_ssao_params(&self, params: SsaoParams) {
        self.ssao_params.set(params);
    }

    /// Draw the AO term alone (white unoccluded, darker occluded) in place
    /// of the scene's opaque colour - a tuning view, not a player mode.
    pub fn set_ssao_debug_view(&self, enable: bool) {
        self.ssao_debug.set(enable);
    }

    /// Whether this frame runs SSAO: on (or its G-buffer wanted by the
    /// `temporal` pass's motion), a camera staged and a usable projection.
    /// Sizes the pass's targets and writes the frame blocks.
    /// `Some(true)` runs the whole pass, `Some(false)` the pre-pass alone.
    pub(super) fn ssao_stage(
        &self,
        scene_vp: Option<(u32, u32, u32, u32)>,
        temporal: Option<super::temporal_aa::TemporalFrame>,
    ) -> Option<bool> {
        let full = self.ssao_on.get();
        let k = ssao_gate(
            full || temporal.is_some_and(|f| f.moves),
            self.ssao_camera.get(),
        )?;
        let mut slot = self.ssao_pass.borrow_mut();
        let pass = &mut *slot;
        let picture = self.target_size();
        // Below the shown size a temporal frame draws in a corner of the
        // target: that corner is all there is to read, clear and keep.
        let (w, h) = match scene_vp {
            Some((x, y, vw, vh)) if temporal.is_some() => (x + vw, y + vh),
            _ => picture,
        };
        let params = self.ssao_params.get();
        let guard = if full {
            legaia_render_kernels::ssao::guard_px(&params, h)
        } else {
            0
        };
        pass.ensure_targets(&self.device, picture, (w, h), guard);
        let d = pass.targets.as_ref().map_or(1, |t| t.downscale) as f32;
        let (vx, vy, vw, vh) = scene_vp.unwrap_or((0, 0, w, h));
        let [p0, p1, p2, p3] = legaia_render_kernels::ssao::shader_words(&params);
        let mood = self.lighting_mood.get();
        let light = self.ssao_camera.get().map_or([0.0; 4], |cam| {
            contact_key_light(&params, &cam, &mood, self.dyn_lighting.get())
        });
        let base = SsaoFrameUniform {
            view_k: [k[0], k[1], k[2], guard as f32],
            viewport: [vx as f32, vy as f32, vw as f32, vh as f32],
            p0,
            p1,
            p2,
            pass_info: [0.0, 0.0, d, 0.0],
            p3,
            light,
        };
        let debug = if self.ssao_debug.get() { 1.0 } else { 0.0 };
        let blocks = [
            base,
            SsaoFrameUniform {
                pass_info: [1.0, 0.0, d, 0.0],
                ..base
            },
            SsaoFrameUniform {
                pass_info: [0.0, 1.0, d, 0.0],
                ..base
            },
            SsaoFrameUniform {
                pass_info: [0.0, 0.0, d, debug],
                ..base
            },
        ];
        for (buf, b) in pass.ubufs.iter().zip(blocks) {
            self.queue.write_buffer(buf, 0, bytemuck::cast_slice(&[b]));
        }
        Some(full)
    }

    /// The pre-pass's linear view depth, the temporal pass's motion source, and
    /// the band round the target it holds. `None` before the pass has run.
    pub(super) fn ssao_depth_view(&self) -> Option<(wgpu::TextureView, u32)> {
        let slot = self.ssao_pass.borrow();
        (slot.targets.as_ref()).map(|t| (t.depth_word_view.clone(), t.guard))
    }

    /// Encode the pre-pass and (with `full`) the AO + blur passes for
    /// `scene`, ahead of the main pass. The pre-pass borrows the main depth
    /// target, which the main pass clears again.
    pub(super) fn encode_ssao_passes(
        &self,
        enc: &mut wgpu::CommandEncoder,
        scene: &Scene<'_>,
        scene_vp: Option<(u32, u32, u32, u32)>,
        full: bool,
    ) {
        let pass = self.ssao_pass.borrow();
        let Some(t) = pass.targets.as_ref() else {
            return;
        };
        let attach = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ssao prepass"),
                color_attachments: &[attach(&t.normal_view), attach(&t.depth_word_view)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: t.zbuf.as_ref().unwrap_or(&self.depth_view),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(DEPTH_CLEAR),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: super::gpu_time::pass("ssao prepass"),
            });
            // The picture and the band round it; a draw is culled against both.
            let (x, y, w, h) = scene_vp.unwrap_or((0, 0, t.size.0, t.size.1));
            let [x, y, w, h] = [x, y, w, h].map(|v| v as f32);
            let band = 2.0 * t.guard as f32;
            rp.set_viewport(x, y, w + band, h + band, 0.0, 1.0);
            let widen = Mat4::from_scale(glam::Vec3::new(w / (w + band), h / (h + band), 1.0));
            let bg_borrow = self.scene_uniforms_bg.borrow();
            let bg: &wgpu::BindGroup = &bg_borrow;
            let stride = self.uniform_offset_alignment;
            rp.set_bind_group(1, &scene.vram.bind_group, &[]);
            rp.set_bind_group(2, &self.scene_lights_bg, &[]);
            rp.set_bind_group(3, &pass.prepass_bg, &[]);
            rp.set_pipeline(pass.prepass_vram.get(self.look()));
            let view_cull = self.view_cull();
            for (i, draw) in scene.draws.iter().enumerate() {
                if view_cull.draw(&(widen * draw.mvp), &draw.mesh.bounds) == Seen::Out {
                    continue;
                }
                rp.set_bind_group(0, bg, &[(i as u32) * stride]);
                rp.set_vertex_buffer(0, draw.mesh.vertex_buf.slice(..));
                rp.set_index_buffer(draw.mesh.index_buf.slice(..), wgpu::IndexFormat::Uint32);
                rp.draw_indexed(0..draw.mesh.index_count, 0, 0..1);
            }
            if !scene.color_draws.is_empty() {
                let color_base = scene.draws.len() as u32 + scene.overlay_lines.is_some() as u32;
                rp.set_pipeline(pass.prepass_color.get(self.look()));
                for (i, draw) in scene.color_draws.iter().enumerate() {
                    if view_cull.draw(&(widen * draw.mvp), &draw.mesh.bounds) == Seen::Out {
                        continue;
                    }
                    rp.set_bind_group(0, bg, &[(color_base + i as u32) * stride]);
                    rp.set_vertex_buffer(0, draw.mesh.vertex_buf.slice(..));
                    rp.set_index_buffer(draw.mesh.index_buf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..draw.mesh.index_count, 0, 0..1);
                }
            }
        }
        if !full {
            return;
        }
        SsaoPass::fullscreen(
            enc,
            "ssao pass",
            &pass.ao,
            &t.bg_ao,
            &[&t.a_view, &t.gsmall_view],
        );
        SsaoPass::fullscreen(enc, "ssao blur pass", &pass.blur, &t.bg_h, &[&t.b_view]);
        SsaoPass::fullscreen(enc, "ssao blur pass", &pass.blur, &t.bg_v, &[&t.a_view]);
    }

    /// Draw the apply triangle into the open main pass: the framebuffer
    /// times the AO over the opaque draws (the AO alone in the debug view).
    pub(super) fn draw_ssao_apply(&self, rp: &mut wgpu::RenderPass<'_>) {
        let pass = self.ssao_pass.borrow();
        let Some(t) = pass.targets.as_ref() else {
            return;
        };
        let pipeline = if self.ssao_debug.get() {
            &pass.apply_debug
        } else {
            &pass.apply
        };
        rp.set_pipeline(pipeline);
        rp.set_bind_group(0, &t.bg_apply, &[]);
        rp.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn validate(label: &str, src: &str) {
        use wgpu::naga;
        let module = naga::front::wgsl::parse_str(src)
            .unwrap_or_else(|e| panic!("{label} failed to parse: {}", e.emit_to_string(src)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{label} failed to validate: {e:?}"));
    }

    #[test]
    fn ssao_shaders_parse_and_validate() {
        validate("ssao prepass (vram)", &prepass_vram_source());
        validate("ssao prepass (colour)", &prepass_color_source());
        validate("ssao passes", &pass_source());
    }

    /// Off is the frame without SSAO: the gate the encoder asks refuses
    /// every frame while the toggle is off (the renderer's default, which
    /// `--retail` and so every retail-compare child keeps), and a frame with
    /// no staged camera.
    #[test]
    fn the_gate_is_closed_off_and_without_a_camera() {
        let cam = glam::camera::rh::proj::directx::perspective(1.0, 4.0 / 3.0, 1.0, 1000.0)
            * glam::camera::rh::view::look_at_mat4(
                glam::Vec3::new(0.0, 300.0, 600.0),
                glam::Vec3::ZERO,
                glam::Vec3::Y,
            );
        assert_eq!(ssao_gate(false, Some(cam)), None);
        assert_eq!(ssao_gate(true, None), None);
        assert_eq!(ssao_gate(true, Some(Mat4::ZERO)), None);
        assert!(ssao_gate(true, Some(cam)).is_some());
    }

    /// A renderer starts with SSAO off: a host that never asks for it (the
    /// asset viewer, the parity oracles) renders without it.
    #[test]
    fn the_renderer_default_is_off() {
        let construct = include_str!("construct.rs");
        assert!(construct.contains("ssao_on: std::cell::Cell::new(false)"));
    }

    #[test]
    fn frame_block_matches_the_wgsl_struct() {
        assert_eq!(std::mem::size_of::<SsaoFrameUniform>(), 8 * 16);
    }

    /// The pre-pass shares the scene shaders' vertex entry and appends to
    /// their source: the main pipelines' own sources carry no SSAO text, so
    /// a renderer with SSAO off compiles exactly what it did without it.
    #[test]
    fn the_scene_shaders_carry_no_ssao_text() {
        for src in [
            compose_scene_lit_shader(VRAM_MESH_SHADER_SRC),
            compose_scene_lit_shader(COLOR_MESH_SHADER_SRC),
        ] {
            assert!(!src.contains("ssao"), "scene shader names ssao");
        }
        for (pre, src) in [
            (prepass_vram_source(), VRAM_MESH_SHADER_SRC),
            (prepass_color_source(), COLOR_MESH_SHADER_SRC),
        ] {
            assert_eq!(pre.matches(WIDEN_VERTEX_TAIL).count(), 1);
            let plain = over_the_picture(&pre);
            assert!(!plain.contains("ssao_in_picture(in)"));
            assert!(plain.starts_with(&compose_scene_lit_shader(src)));
        }
    }

    /// Actor draws receive no AO but still occlude: the pre-pass word of an
    /// actor slot (`flags[2] == 0`) keeps its depth and zeroes its normal,
    /// and every pass that reads a G-buffer word as a receiver - the AO
    /// centre, the blur centre and taps, the upsample taps, the apply -
    /// asks `ssao_is_actor` first. The occluder reads (the AO samples, the
    /// contact march) take only the depth, so a character still shades the
    /// ground at its feet.
    #[test]
    fn actor_pixels_occlude_but_receive_no_ao() {
        assert!(SSAO_PREPASS_COMMON_WGSL.contains("if (u.flags.z < 0.25)"));
        assert!(SSAO_PREPASS_COMMON_WGSL.contains("return vec4<f32>(0.0, 0.0, 0.0, w);"));
        assert!(SSAO_FRAME_WGSL.contains("fn ssao_is_actor(g: vec4<f32>) -> bool"));
        for gate in [
            "if (g.w <= 0.0 || ssao_is_actor(g))",
            "if (g0.w <= 0.0 || ssao_is_actor(g0))",
            "0.0, ssao_is_actor(g));",
            "0.0, ssao_is_actor(gt))",
            "select(a, 1.0, g.w <= 0.0 || ssao_is_actor(g))",
        ] {
            assert!(SSAO_PASS_WGSL.contains(gate), "passes lack {gate}");
        }
        // The AO centre and the apply at half resolution.
        let gate = "if (g.w <= 0.0 || ssao_is_actor(g))";
        assert_eq!(SSAO_PASS_WGSL.matches(gate).count(), 2);
    }

    /// The pre-pass entries keep the opaque entries' discards: every
    /// `discard` condition of the textured and untextured opaque entry
    /// appears in the pre-pass entry that shadows it.
    #[test]
    fn the_prepass_keeps_the_opaque_discards() {
        let vram_tests = [
            "let front_facing = packet_facing(in, host_facing);",
            "if winding_dropped(in, front_facing) || folded_cell_covered(in)",
            "effect_clipped(in.world_pos)",
            "if pair_copy_hidden(in, front_facing) {",
            "occl_bayer(in.clip_pos.xy) >= occl_keep(in.clip_pos.xy, in.clip_pos.w, u.flags.z)",
            "((tsb & 0x8000u) != 0u || u.flags.y >= 1.5)\n        && ((word >> 15u) & 1u) == 1u",
        ];
        for t in vram_tests {
            assert!(VRAM_MESH_SHADER_SRC.contains(t), "fs_main lost {t}");
            assert!(SSAO_PREPASS_VRAM_WGSL.contains(t), "prepass lacks {t}");
        }
        let color_tests = [
            "let front_facing = host_facing != fill_apart_second(in);",
            "if fill_dropped(in, front_facing)",
            "effect_clipped(in.world_pos)",
            "(in.blend & 0x4000u) != 0u && front_facing",
            "((in.blend & 0x8000u) != 0u || u.flags.y >= 1.5)",
        ];
        for t in color_tests {
            assert!(COLOR_MESH_SHADER_SRC.contains(t), "colour fs_main lost {t}");
            assert!(
                SSAO_PREPASS_COLOR_WGSL.contains(t),
                "colour prepass lacks {t}"
            );
        }
    }
}

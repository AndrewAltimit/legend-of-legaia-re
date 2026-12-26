//! The untextured colour mesh shader.

/// Vertex-colour mesh shader: untextured `F*`/`G*` props. Each vertex carries a
/// position, an RGB colour, and a blend word (ABE bit 15 + ABR bits 5..=6,
/// see `psx_blend::pack_blend_word`). No VRAM lookup - the colour comes
/// straight from the TMD's per-prim colour block (`legaia_tmd::mesh::ColorMesh`),
/// and it is drawn **as-is**: an untextured PSX prim is filled with its packet
/// colour, with no modulation and no light source. That colour is the baked
/// shading, so re-lighting it would double-shade the prim.
///
/// PSX semi-transparency (`psx_params.z >= 0.5`): an untextured ABE prim
/// blends **all** its pixels on retail hardware (no per-texel STP gate), so
/// the opaque entry discards those prims entirely and the per-ABR blend
/// entries (`psx_blend::blend_entry`) re-draw them through the per-mode
/// fixed-function blend pipelines.
pub(crate) const COLOR_MESH_SHADER_SRC: &str = r#"
struct MeshUniforms {
    mvp: mat4x4<f32>,
    depth_cue: vec4<f32>,
    psx_params: vec4<f32>,
    tex_window: vec4<u32>,
    // Full-scene colour grade (gold_rgb, strength). strength 0 = identity.
    grade: vec4<f32>,
    // Render flags. .x = backface cull mode: 0 = draw both sides,
    // 1 = discard back-facing fragments, 2 = discard front-facing.
    // (Retail GTE NCLIP winding rejection as a fragment discard.)
    flags: vec4<f32>,
    // Opt-in dynamic-lighting enhancement (see `dyn_light` in the prelude).
    // `.xyz` = direction TOWARD the light (mesh model space), `.w` = enable
    // (0.0 = off = retail-identical, the default).
    light_dir: vec4<f32>,
    // `.xyz` = warm light tint applied to the diffuse + pool terms,
    // `.w` = ambient floor.
    light_color: vec4<f32>,
    // View-depth IR0 ramp for the per-render-node depth cue (see
    // `cue_ramp_ir0` in the prelude): (near_z, inv_range, max_ir0, enable).
    // enable 0 (the default) = constant `depth_cue.a` (identity when 0).
    cue_ramp: vec4<f32>,
    // Prologue palette-collapse grade (see `palette_law_word` in the
    // prelude): .xyz = the global screen tint (neutral 1,1,1), .w = enable.
    // When enabled the textured/colour paths collapse texels + packet
    // colours to gold instead of the `apply_grade` multiply, and the
    // view-depth cue ramp is inert (the capture shows no node carries a
    // depth cue during the prologue).
    palette: vec4<f32>,
    // The draw's model (mesh -> world) matrix as its three affine rows
    // (see the VRAM-mesh shader). Only the per-scene point-light layer
    // reads it.
    model_r0: vec4<f32>,
    model_r1: vec4<f32>,
    model_r2: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: MeshUniforms;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    // PSX gouraud interpolation is affine in screen space, as the VRAM mesh
    // shader's `prim_color` and the play page's `v_flat_rgba_pw` take it: a
    // perspective-correct colour shades a big floor-plane fan (the Baka
    // duel's additive glow disc) darker toward the camera than retail draws it.
    @location(1) @interpolate(linear) color: vec4<f32>,
    @location(2) @interpolate(flat) blend: u32,
    // World-space position (`u.model * position`) for the per-scene
    // point-light layer.
    @location(3) world_w: vec3<f32>,
    // The primitive's corners in whole stage pixels and how many there are
    // (`PSX_INTERP_WGSL`); 0 off the native target.
    @location(4) @interpolate(flat) corner_x: vec4<f32>,
    @location(5) @interpolate(flat) corner_y: vec4<f32>,
    @location(6) @interpolate(flat) prim_n: u32,
    // The overworld's winding verdict on the unbent corners
    // (`overworld_unbent_winding`).
    @location(7) @interpolate(flat) wound: u32,
    // Whether the primitive's halves are drawn apart (`pcsx_drawn_apart`), and
    // the last corner's weight, which is zero on the first half.
    @location(8) @interpolate(flat) apart: u32,
    @location(9) @interpolate(linear) second: f32,
};

// Whether the fragment is of the second half of a quad drawn apart.
fn fill_apart_second(in: VsOut) -> bool {
    return in.apart != 0u && in.second != 0.0;
}

// Retail's winding rejection of a fragment, and under the PCSX-Redux instrument
// the pixels its half's walk leaves out.
fn fill_dropped(in: VsOut, facing: bool) -> bool {
    if in.apart != 0u {
        let x = vec4<i32>(in.corner_x);
        let y = vec4<i32>(in.corner_y);
        var half = PrimTri(x.xyz, y.xyz);
        if fill_apart_second(in) {
            half = PrimTri(x.yzw, y.yzw);
        }
        if !tri_span_has(half, vec2<i32>(floor(in.clip_pos.xy))) {
            return true;
        }
    }
    return in.wound != WOUND_KEPT && !quad_folded(in.corner_x, in.corner_y, in.prim_n)
        && ((u.flags.x >= 0.5 && u.flags.x < 1.5 && !facing)
            || (u.flags.x >= 1.5 && facing));
}

// A fill's colour in whole bytes across its primitive (`prim_colour`); one drawn
// apart takes its own half's.
fn fill_colour(in: VsOut, dx: vec3<f32>, dy: vec3<f32>) -> vec3<f32> {
    let z = u.psx_params.z;
    if in.apart == 0u {
        return prim_colour(
            in.color.rgb * 255.0, dx, dy, in.corner_x, in.corner_y, in.prim_n, in.clip_pos.xy, z,
            DRAWN_AT_PACKET,
        );
    }
    let x = vec4<i32>(in.corner_x);
    let y = vec4<i32>(in.corner_y);
    var half = PrimTri(x.xyz, y.xyz);
    if fill_apart_second(in) {
        half = PrimTri(x.yzw, y.yzw);
    }
    return prim_colour_on(
        half, in.color.rgb * 255.0, dx, dy, in.corner_x, in.corner_y, in.prim_n, in.clip_pos.xy, z,
        DRAWN_APART,
    );
}

// One corner on the snapped stage; `z < 0` for one with no screen position.
fn fill_corner_stage(c: vec3<f32>) -> vec3<f32> {
    let clip = gte_place_clip(c, false);
    if clip.w <= 0.0 {
        return vec3<f32>(0.0, 0.0, -1.0);
    }
    let s = psx_snap_stage(clip);
    return vec3<f32>(
        round((s.x / s.w * 0.5 + 0.5) * psx_stage_w()),
        round((0.5 - s.y / s.w * 0.5) * PSX_STAGE_H),
        1.0,
    );
}

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) blend: u32,
    @location(7) prim_c0: vec4<f32>,
    @location(8) prim_c1: vec3<f32>,
    @location(9) prim_c2: vec3<f32>,
    @location(10) prim_c3: vec3<f32>,
) -> VsOut {
    var out: VsOut;
    out.clip_pos = overworld_curve_clip(u.mvp * vec4<f32>(position, 1.0), u.flags.w);
    out.clip_pos = prim_mean_depth(out.clip_pos, prim_c0, prim_c1, prim_c2, prim_c3);
    // The PSX vertex snap, after the bend, as the VRAM mesh takes it: the
    // GTE hands an untextured prim integer screen coordinates too.
    // The GTE's register limits first: a corner past them is where retail's
    // packet put it, not where an unclamped projection would.
    if u.psx_params.z >= 0.5 {
        out.clip_pos = gte_place_prim(
            out.clip_pos, position, false, prim_c0, prim_c1, prim_c2, prim_c3,
        );
        out.clip_pos = psx_snap_stage(out.clip_pos);
    }
    if u.psx_params.z >= 1.5 {
        out.clip_pos = psx_native_centre_stage(out.clip_pos, u.psx_params.z);
    }
    out.wound = overworld_unbent_winding(prim_c0, prim_c1, prim_c2, prim_c3, false);
    let rejected = prim_near_rejected(u.mvp, prim_c0, prim_c1, prim_c2, prim_c3) || out.wound == WOUND_DROPPED;
    out.apart = 0u;
    out.second = 0.0;
    if rejected {
        out.clip_pos = PRIM_REJECTED_CLIP;
    }
    out.prim_n = 0u;
    if u.psx_params.z >= 1.5 && prim_c0.w > 2.5 {
        let n = u32(prim_c0.w + 0.5);
        let a = fill_corner_stage(prim_c0.xyz);
        let b = fill_corner_stage(prim_c1);
        let c = fill_corner_stage(prim_c2);
        var d = c;
        if n == 4u {
            d = fill_corner_stage(prim_c3);
        }
        if min(min(a.z, b.z), min(c.z, d.z)) >= 0.0 {
            // On the target's pixels (`psx_stage_origin`).
            let o = psx_stage_origin();
            out.corner_x = vec4<f32>(a.x, b.x, c.x, d.x) + o.x;
            out.corner_y = vec4<f32>(a.y, b.y, c.y, d.y) + o.y;
            out.prim_n = n;
            if pcsx_drawn_apart() && out.clip_pos.w > 0.0 {
                let k = max(quad_corner_slot(
                    position, prim_c0.xyz, prim_c1, prim_c2, select(prim_c2, prim_c3, n == 4u),
                ), 0);
                let p = pcsx_half_corner(out.corner_x, out.corner_y, k) - o;
                let at = psx_native_centre_stage(
                    vec4<f32>(
                        p.x / psx_stage_w() * 2.0 - 1.0, 1.0 - p.y / PSX_STAGE_H * 2.0,
                        out.clip_pos.z / out.clip_pos.w, 1.0,
                    ),
                    u.psx_params.z,
                );
                out.apart = 1u;
                out.second = select(0.0, 1.0, k == 3);
                if !rejected {
                    out.clip_pos = at;
                }
            }
        }
    }
    out.world_pos = position;
    out.color = color;
    // Prologue palette mode: retail rewrote the resident colour words to the
    // gold law, so it runs on each corner's word and the GPU interpolates the
    // results.
    if u.palette.w > 0.5 {
        let m = max(color.r, max(color.g, color.b));
        out.color = vec4<f32>(prologue_sepia_word(m * 255.0) / 255.0, color.a);
    }
    // A corner whose blend word raises bit 16 (`BLEND_CUE_SKIP`, a Rot-dimmed
    // battle limb) carries its own cue in its colour: no draw cue on it.
    if cue_at_vertex() && (blend & 0x10000u) == 0u {
        // `DPCS` runs on the fill's corner words, as on a textured packet's,
        // and the GPU interpolates the results.
        out.color = vec4<f32>(
            psx_fill_cue_gte(
                vertex_cue_near(out.color.rgb), u.depth_cue.rgb, vertex_ir0(position),
            ),
            color.a,
        );
    }
    out.blend = blend;
    let p4 = vec4<f32>(position, 1.0);
    out.world_w = vec3<f32>(dot(u.model_r0, p4), dot(u.model_r1, p4), dot(u.model_r2, p4));
    return out;
}

// The draw mode's dither word as it reaches one fill (`psx_params.w`): both
// GPUs dither a Gouraud packet and write a flat one (`F3` / `F4`) truncated.
// The packet kind rides the blend word (bit 12,
// `legaia_tmd::mesh::BLEND_GOURAUD_BIT`); a mesh whose builder does not tag it
// is Gouraud where its colour changes across the fragment's quad.
// A fill linked nearer than the frame's dither cut (`dither_cut_depth`, its
// fragment depth `frag_z` the link's) draws after a draw-mode packet that
// lowered the bit, so it is written undithered too.
fn fill_dither(width: vec3<f32>, blend: u32, frag_z: f32) -> f32 {
    let flat = pcsx_flat_shaded(width * 255.0);
    if (flat && (blend & 0x1000u) == 0u) || frag_z > 1.0 - dither_cut_depth() {
        return 0.0;
    }
    return u.psx_params.w;
}

// The fill colour a PSX-mode write reads, in whole bytes
// (`psx_packet_colour`); a clean frame keeps its full precision.
fn fill_bytes(rgb: vec3<f32>) -> vec3<f32> {
    if u.psx_params.z < 0.5 {
        return rgb;
    }
    return floor(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 + 0.01) / 255.0;
}

// The 5 bits PCSX-Redux keeps of a stepped channel it writes undithered
// (`(cR1 >> 19) & 0x1f`).
fn fill_low_bits(raw: vec3<i32>) -> vec3<f32> {
    return vec3<f32>((raw >> vec3<u32>(3u)) & vec3<i32>(31));
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) host_facing: bool) -> @location(0) vec4<f32> {
    let front_facing = host_facing != fill_apart_second(in);
    // Taken ahead of any discard, in uniform control flow.
    let color_dx = dpdx(in.color);
    let color_dy = dpdy(in.color);
    let color_w = fwidth(in.color);
    // Object-effect clip of a raised `+0x42` (see EFFECT_CLIP_WGSL).
    if effect_clipped(in.world_pos) {
        discard;
    }
    // Retail GTE NCLIP winding rejection (see MeshUniforms.flags).
    if fill_dropped(in, front_facing) {
        discard;
    }
    // Double-sided pair copies (blend bit 14, set by
    // `legaia_tmd::mesh::resolve_hybrid` - the colour-half twin of the
    // VRAM-mesh shader's CBA bit 15): draw only the camera-facing copy,
    // same field-frame parity as the textured discard above it mirrors.
    if ((in.blend & 0x4000u) != 0u && front_facing) {
        discard;
    }
    // Semi-transparency (ABE): an untextured ABE prim blends every pixel, so
    // nothing of it belongs in the opaque pass - the blend pass re-draws it
    // from the per-ABR-mode index tail. Gated on the semi-blend flag
    // (`flags.y`, default on). Mirrors the textured opaque pass discarding
    // STP texels of semi prims.
    // `flags.y >= 1.5`: the draw's colour word forces ABE on every prim.
    if (u.flags.y >= 0.5 && ((in.blend & 0x8000u) != 0u || u.flags.y >= 1.5)) {
        discard;
    }
    // `drawPolyShade4` paints a quad's second half and then its first, and by a
    // seam the walks of both can fill one pixel: an opaque one is the first's.
    if fill_apart_second(in)
        && tri_span_has(
            PrimTri(vec3<i32>(in.corner_x.xyz), vec3<i32>(in.corner_y.xyz)),
            vec2<i32>(floor(in.clip_pos.xy)),
        ) {
        discard;
    }
    // Camera-occlusion fade (opt-in see-through-walls enhancement):
    // screen-door discard of fragments between the camera and the player,
    // mirroring the textured opaque pass. Identity while disabled.
    if ((u.flags.z % 2.0) > 0.75
        && occl_bayer(in.clip_pos.xy) >= occl_keep(in.clip_pos.xy, in.clip_pos.w, u.flags.z)) {
        discard;
    }
    // An untextured PSX prim is filled with its packet colour directly - no
    // modulation, no light source. The colour IS the baked shading. The
    // opt-in dynamic light (identity when disabled) layers over it; this
    // vertex format carries no normals, so the helper falls back to the
    // screen-space geometric normal (flat per-face shading on props).
    // In prologue palette mode the corners carry the gold collapse already.
    let palette_on = u.palette.w > 0.5;
    var base = in.color.rgb;
    if u.psx_params.z >= 0.5 {
        base = fill_colour(in, color_dx.rgb * 255.0, color_dy.rgb * 255.0) / 255.0;
    }
    let geo_n = cross(dpdx(in.world_pos), dpdy(in.world_pos));
    let pg = scene_point_gain(in.world_w, vec3<f32>(0.0), geo_n);
    let enhanced = dyn_light(
        base, vec3<f32>(0.0), geo_n, in.clip_pos.xy, u.psx_params.xy,
        u.light_dir, u.light_color, pg, (in.blend & 0x2000u) != 0u,
    );
    // An untextured prim is filled with the packet colour, so its DPCS far
    // term is the far colour itself (no texel multiply). Grade-then-cue,
    // matching the textured path; the far colour is not re-tinted. Palette
    // mode carries the global tint in `palette.rgb` and holds the cue ramp
    // inert, exactly as the textured path does.
    var graded: vec3<f32>;
    var ir0: f32;
    if palette_on {
        graded = enhanced * u.palette.rgb;
        ir0 = select(u.depth_cue.a, 0.0, cue_at_vertex());
    } else if cue_at_vertex() {
        // The corners carry the cue already.
        graded = enhanced;
        ir0 = 0.0;
    } else {
        graded = apply_grade(enhanced, u.grade);
        ir0 = select(cue_ramp_ir0(u.depth_cue.a, u.cue_ramp, in.clip_pos.w), 0.0, (in.blend & 0x10000u) != 0u);
    }
    let cued = psx_depth_cue(graded, dyn_far(u.depth_cue.rgb, u.light_dir, u.light_color), ir0);
    let dither = fill_dither(color_w.rgb, in.blend, in.clip_pos.z);
    var rgb = psx_write5(fill_bytes(cued), in.clip_pos.xy, u.psx_params.z, dither);
    if u.psx_params.z > 2.5 && any(prim_raw_outside()) {
        // Dithered, a colour outside a byte is taken for an overflow; not, its
        // low bits are stored.
        let stored = select(fill_low_bits(prim_raw), vec3<f32>(31.0), dither >= 1.5);
        rgb = select(rgb, stored * (8.0 / 255.0), prim_raw_outside());
    }
    return vec4<f32>(rgb, 1.0);
}

// Blend-pass entries: emit the prim colour as the foreground term F; the
// per-mode fixed-function blend state combines it with the framebuffer.
// Only runs in PSX-faithful mode, where the synthetic Lambert is off
// (shade = 1.0). Unlike the textured blend pass (raw texels - never
// dithered on retail), an untextured ABE prim's foreground IS shading
// arithmetic output, which retail dithers down to 15-bit before the blend
// math - so the dither stage applies to F here, before mode 3's 0.25
// pre-scale (retail folds that scale into the blend itself).
// What the last `blend_pass_color` filled with, for `renderer::pcsx_wrap`: a
// fill has no texel (`-1`).
var<private> wrap_texel: vec3<i32> = vec3<i32>(-1);
var<private> wrap_dithered: bool = false;

fn blend_pass_color(in: VsOut, host_facing: bool, mode: u32) -> vec4<f32> {
    let front_facing = host_facing != fill_apart_second(in);
    let color_dx = dpdx(in.color);
    let color_dy = dpdy(in.color);
    let color_w = fwidth(in.color);
    if effect_clipped(in.world_pos) {
        discard;
    }
    // Retail GTE NCLIP winding rejection, the same test as the opaque entry:
    // retail's prim leaves cull a semi prim's back face exactly as they cull
    // an opaque one, so without it an open translucent strand blends twice
    // wherever its far side faces the camera.
    if fill_dropped(in, front_facing) {
        discard;
    }
    // Double-sided pair copies: same facing discard as the opaque entry
    // (mirrors the textured blend pass).
    if ((in.blend & 0x4000u) != 0u && front_facing) {
        discard;
    }
    // Camera-occlusion fade: same screen-door as the opaque colour pass.
    if ((u.flags.z % 2.0) > 0.75
        && occl_bayer(in.clip_pos.xy) >= occl_keep(in.clip_pos.xy, in.clip_pos.w, u.flags.z)) {
        discard;
    }
    // Opt-in dynamic light first (identity when disabled), matching the
    // opaque colour pass so a semi prim blends against equally-lit pixels.
    // Prologue palette mode mirrors the opaque colour pass exactly.
    let palette_on = u.palette.w > 0.5;
    var base = in.color.rgb;
    if u.psx_params.z >= 0.5 {
        base = fill_colour(in, color_dx.rgb * 255.0, color_dy.rgb * 255.0) / 255.0;
    }
    let geo_n = cross(dpdx(in.world_pos), dpdy(in.world_pos));
    let pg = scene_point_gain(in.world_w, vec3<f32>(0.0), geo_n);
    let enhanced = dyn_light(
        base, vec3<f32>(0.0), geo_n, in.clip_pos.xy, u.psx_params.xy,
        u.light_dir, u.light_color, pg, (in.blend & 0x2000u) != 0u,
    );
    // Grade-then-cue, matching the opaque colour pass (far colour direct -
    // an untextured prim has no texel multiply).
    var graded: vec3<f32>;
    var ir0: f32;
    if palette_on {
        graded = enhanced * u.palette.rgb;
        ir0 = select(u.depth_cue.a, 0.0, cue_at_vertex());
    } else if cue_at_vertex() {
        // The corners carry the cue already.
        graded = enhanced;
        ir0 = 0.0;
    } else {
        graded = apply_grade(enhanced, u.grade);
        ir0 = select(cue_ramp_ir0(u.depth_cue.a, u.cue_ramp, in.clip_pos.w), 0.0, (in.blend & 0x10000u) != 0u);
    }
    let cued = psx_depth_cue(graded, dyn_far(u.depth_cue.rgb, u.light_dir, u.light_color), ir0);
    // Off PSX mode the blend state finishes the equation with the mode's
    // factor (`psx_blend::src_shader_scale`), saturated first (see the
    // VRAM-mesh blend pass).
    if u.psx_params.z < 0.5 {
        return vec4<f32>(clamp(cued, vec3<f32>(0.0), vec3<f32>(1.0)) * psx_blend_scale(mode), 1.0);
    }
    // PSX mode: the foreground term of the GPU's 5-bit result (`psx_blend`).
    // The console dithers the fill to 5 bits and blends that; the PCSX-Redux
    // instrument blends a Gouraud fill in 8 bits before its dither
    // (`getShadeTransColDither`) and a flat one at `colour >> 3`, halving or
    // quartering it for mode 0 / 3 (`getShadeTransCol`).
    let dither = fill_dither(color_w.rgb, in.blend, in.clip_pos.z);
    wrap_dithered = dither >= 1.5;
    if u.psx_params.z > 2.5 {
        if dither >= 1.5 {
            let m8 = floor(fill_bytes(cued) * 255.0 + 0.001);
            return vec4<f32>(psx_blend_term_pcsx_dithered(m8, psx_pcsx_dither_offset(in.clip_pos.xy), mode), 1.0);
        }
        let f5 = select(psx_bin5(cued), fill_low_bits(prim_raw), prim_raw_outside());
        if mode == 0u {
            return vec4<f32>(floor(f5 / 2.0) * (8.0 / 255.0), 1.0);
        }
        return vec4<f32>(psx_blend_term_gpu(f5, mode), 1.0);
    }
    let rgb = psx_write5(fill_bytes(cued), in.clip_pos.xy, u.psx_params.z, dither);
    return vec4<f32>(psx_blend_term_gpu(psx_bin5(rgb), mode), 1.0);
}

// The blend pass's per-ABR entries (`psx_blend::blend_entry`).
@fragment
fn fs_blend_half(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    return blend_pass_color(in, front_facing, 0u);
}

@fragment
fn fs_blend(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    return blend_pass_color(in, front_facing, 1u);
}

@fragment
fn fs_blend_sub(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    return blend_pass_color(in, front_facing, 2u);
}

@fragment
fn fs_blend_quarter(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    return blend_pass_color(in, front_facing, 3u);
}
"#;

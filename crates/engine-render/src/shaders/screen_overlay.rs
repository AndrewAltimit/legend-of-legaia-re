//! The screen-space PSX primitive overlay shader.

/// Screen-space 2D overlay shader (see [`crate::screen_overlay`]): PSX
/// `POLY_FT4` textured quads + flat quads in NDC, sampling the shared PSX
/// VRAM (`R16Uint`, group 0) with the same 4/8/15-bpp + CLUT decode the 3D
/// VRAM-mesh path uses. `flags` bit 0 selects textured vs flat; `color` is
/// a `/128` modulation factor for textured quads and a straight `/255`
/// colour for flat quads. The opaque entry (`fs_opaque`) writes solid; the
/// blend entries ([`crate::psx_blend::blend_entry`]) feed the per-ABR
/// fixed-function [`crate::psx_blend::blend_state`]. A semi-transparent run
/// draws twice, as the VRAM-mesh path does: `fs_semi_opaque` writes its
/// textured prims' STP-clear texels solid, then the blend entries take the
/// STP-set texels and every pixel of its untextured prims.
pub(crate) fn screen_overlay_shader_src() -> String {
    format!(
        "{}\n{}\n{}",
        super::PSX_BLEND_WGSL,
        super::PSX_INTERP_WGSL,
        SCREEN_OVERLAY_SHADER_BODY
    )
}

const SCREEN_OVERLAY_SHADER_BODY: &str = r#"
@group(0) @binding(0) var t_vram: texture_2d<u32>;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) @interpolate(linear) uv: vec2<f32>,
    @location(1) @interpolate(flat) cba_tsb: vec2<u32>,
    @location(2) color: vec4<f32>,
    @location(3) @interpolate(flat) flags: u32,
    // The quad's own packet (`screen_prim::QuadPacket`): its corners in
    // whole stage pixels, their texels and colour bytes by channel. `pkt_n`
    // is 0 off the native target.
    @location(4) @interpolate(flat) pkt_x: vec4<f32>,
    @location(5) @interpolate(flat) pkt_y: vec4<f32>,
    @location(6) @interpolate(flat) pkt_u: vec4<f32>,
    @location(7) @interpolate(flat) pkt_v: vec4<f32>,
    @location(8) @interpolate(flat) pkt_r: vec4<u32>,
    @location(9) @interpolate(flat) pkt_g: vec4<u32>,
    @location(10) @interpolate(flat) pkt_b: vec4<u32>,
    @location(11) @interpolate(flat) pkt_n: u32,
    // The first corner's weight: zero across a quad's second half
    // `(v1, v2, v3)`, which is how a fragment knows the half it was
    // rasterised for.
    @location(12) @interpolate(linear) first_corner: f32,
};

@vertex
fn vs_main(
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) cba_tsb: vec2<u32>,
    @location(3) color: vec4<f32>,
    @location(4) flags: u32,
    @location(5) depth: f32,
    @location(6) pkt_x: vec4<i32>,
    @location(7) pkt_y: vec4<i32>,
    @location(8) pkt_u: vec4<u32>,
    @location(9) pkt_v: vec4<u32>,
    @location(10) pkt_r: vec4<u32>,
    @location(11) pkt_g: vec4<u32>,
    @location(12) pkt_b: vec4<u32>,
    @location(13) pkt_n: u32,
    @builtin(vertex_index) vertex: u32,
) -> VsOut {
    var out: VsOut;
    // z = 1.0 is the reversed-Z near plane: overlay quads pass the
    // GreaterEqual test against any scene depth and composite on top. A
    // depth-tested quad (flags bit 1, the overworld markers) carries the
    // shared view-projection's normalised depth instead, remapped the way
    // the scene pass remaps it (`reverse_z`: z' = 1 - z), so it hides
    // behind nearer terrain.
    var z = 1.0;
    if (flags & 2u) != 0u {
        z = 1.0 - depth;
    }
    out.clip_pos = vec4<f32>(pos, z, 1.0);
    out.uv = uv;
    out.cba_tsb = cba_tsb;
    out.color = color;
    out.flags = flags;
    out.pkt_x = vec4<f32>(pkt_x);
    out.pkt_y = vec4<f32>(pkt_y);
    out.pkt_u = vec4<f32>(pkt_u);
    out.pkt_v = vec4<f32>(pkt_v);
    out.pkt_r = pkt_r;
    out.pkt_g = pkt_g;
    out.pkt_b = pkt_b;
    out.pkt_n = pkt_n;
    // Every overlay primitive is a quad of four vertices in packet order.
    out.first_corner = select(0.0, 1.0, vertex % 4u == 0u);
    return out;
}

// Whether a pixel on a quad's shared edge `v1`-`v2` belongs to its second
// half. The GPU fills a triangle's left and top edges and leaves its right
// and bottom ones, so a pixel the two halves share is drawn by the half that
// lies to its right, or below it on a level edge. That half steps its own
// truncated gradients from its own corner, and where the plane stands on a
// half texel there the two halves read neighbouring texels.
fn overlay_tie_second(qx: vec4<f32>, qy: vec4<f32>, host: vec2<f32>) -> bool {
    let e = vec2<f32>(qx.z - qx.y, qy.z - qy.y);
    let here = e.x * (host.y - qy.y) - e.y * (host.x - qx.y);
    if (here != 0.0) {
        return false;
    }
    let far = e.x * (qy.w - qy.y) - e.y * (qx.w - qx.y);
    let side = select(-e.y, e.x, e.y == 0.0);
    return far * side > 0.0;
}

// Whether the quad's vertices cover its packet's box, the PCSX-Redux walk
// picking the pixels (`screen_prim::FLAG_WALK_BOXED`).
fn overlay_walked(in: VsOut) -> bool {
    return (in.flags & 0x2000u) != 0u;
}

// Whether each half of the quad covers the packet's box, its own walk picking
// the pixels (`screen_prim::FLAG_HALVES_BOXED`).
fn overlay_halved(in: VsOut) -> bool {
    return (in.flags & 0x4000u) != 0u;
}

// How far the texel coordinates move across a pixel ([`smooth_texel`]). Every
// entry takes it first (`gpu_fragment`), ahead of any `discard`: a derivative
// taken after one is undefined beside the dropped pixels on a driver that ends
// their invocations.
var<private> uv_step: vec2<f32>;

// The fragment with its texel and colour as the GPU's own arithmetic gives
// them from the packet (`PSX_INTERP_WGSL`): the triangle's interpolators, or
// for a flat textured quad under the PCSX-Redux rule (`flags` bit 9) that
// emulator's walk of the whole outline. The fragment as it came when the quad
// carries no packet.
fn gpu_fragment(f: VsOut, opaque_run: bool) -> VsOut {
    var in = f;
    uv_step = fwidth(f.uv);
    if in.pkt_n == 5u || in.pkt_n == 6u {
        // The quad's own texels (`screen_prim::texel_bounds`): a pixel centre
        // on its edge must not read the one packed before them.
        let lo = vec2<f32>(in.pkt_u.x, in.pkt_v.x);
        let hi = vec2<f32>(in.pkt_u.y, in.pkt_v.y) + 0.99609375;
        in.uv = clamp(in.uv, lo, hi);
        return in;
    }
    if in.pkt_n != 4u {
        return in;
    }
    if overlay_walked(in) && !quad_walk_covers(floor(in.clip_pos.xy), in.pkt_x, in.pkt_y) {
        discard;
    }
    let pcsx = (in.flags & 0x200u) != 0u;
    let z = select(2.0, 3.0, pcsx);
    let gouraud = (in.flags & 4u) != 0u;
    let textured = (in.flags & 1u) != 0u;
    let host = prim_host_point(in.clip_pos.xy, z);
    var t = prim_tri_at(in.pkt_x, in.pkt_y, 4u, host);
    if overlay_halved(in) || quad_folded(in.pkt_x, in.pkt_y, 4u) {
        // A folded quad's halves lie on one side of their shared edge, so the
        // side test names the first for both. Theeder's beam core on a tip
        // the projector clamped is such a quad, a corner wrapped across the
        // screen (`engine-ui::cast_theeder`).
        // The half the fragment was rasterised for: both are drawn, so
        // where they overlap each adds its own colour, as the two
        // triangles of the packet do on either GPU.
        if in.first_corner == 0.0 {
            t = PrimTri(vec3<i32>(in.pkt_x.yzw), vec3<i32>(in.pkt_y.yzw));
        } else {
            t = PrimTri(vec3<i32>(in.pkt_x.xyz), vec3<i32>(in.pkt_y.xyz));
        }
    } else if !pcsx && overlay_tie_second(in.pkt_x, in.pkt_y, host) {
        // A flat quad's halves meet on the shared edge, and the side test
        // gives a pixel on it to the first. The console's fill rule gives it
        // to the half on its right.
        t = PrimTri(vec3<i32>(in.pkt_x.yzw), vec3<i32>(in.pkt_y.yzw));
    }
    if overlay_halved(in) && !tri_span_has(t, vec2<i32>(floor(in.clip_pos.xy))) {
        discard;
    }
    let second = all(t.x == vec3<i32>(in.pkt_x.yzw)) && all(t.y == vec3<i32>(in.pkt_y.yzw));
    if textured {
        if pcsx && !gouraud {
            in.uv = quad_walk_page_uv(
                floor(in.clip_pos.xy), in.pkt_x, in.pkt_y, in.pkt_u, in.pkt_v, in.cba_tsb.y,
            );
        } else {
            let cu = vec4<i32>(in.pkt_u);
            let cv = vec4<i32>(in.pkt_v);
            let at = vec2<i32>(
                prim_interp(t, select(cu.xyz, cu.yzw, second), in.clip_pos.xy, z),
                prim_interp(t, select(cv.xyz, cv.yzw, second), in.clip_pos.xy, z),
            );
            in.uv = vec2<f32>(at & vec2<i32>(255)) + vec2<f32>(0.5);
        }
    }
    if gouraud {
        let one = select(255.0, 128.0, textured);
        let r = vec4<i32>(in.pkt_r);
        let g = vec4<i32>(in.pkt_g);
        let b = vec4<i32>(in.pkt_b);
        let zc = prim_colour_rule(z, opaque_run && textured && !poly_dithered(in.flags));
        let c = vec3<i32>(
            prim_interp(t, select(r.xyz, r.yzw, second), in.clip_pos.xy, zc),
            prim_interp(t, select(g.xyz, g.yzw, second), in.clip_pos.xy, zc),
            prim_interp(t, select(b.xyz, b.yzw, second), in.clip_pos.xy, zc),
        );
        in.color = vec4<f32>(vec3<f32>(clamp(c, vec3<i32>(0), vec3<i32>(255))) / one, in.color.a);
    }
    return in;
}

fn bgr555_to_rgba(c: u32) -> vec4<f32> {
    let r = f32(c & 0x1Fu) / 31.0;
    let g = f32((c >> 5u) & 0x1Fu) / 31.0;
    let b = f32((c >> 10u) & 0x1Fu) / 31.0;
    let stp = (c >> 15u) & 1u;
    var alpha = 1.0;
    if c == 0u && stp == 0u {
        alpha = 0.0;
    }
    return vec4<f32>(r, g, b, alpha);
}

// Same texture-page + 4/8/15bpp CLUT decode as the VRAM-mesh shader, minus
// the GP0(E2) texture-window remap (screen sprites never use it).
fn fetch_vram_word(uv: vec2<f32>, cba: u32, tsb: u32) -> u32 {
    let u_pix = u32(max(uv.x, 0.0)) & 0xFFu;
    let v_pix = u32(max(uv.y, 0.0)) & 0xFFu;
    let tpage_x = (tsb & 0xFu) * 64u;
    let tpage_y = ((tsb >> 4u) & 1u) * 256u;
    let depth = (tsb >> 7u) & 0x3u; // 0=4bpp, 1=8bpp, 2=15bpp

    if depth == 0u {
        let vx = i32(tpage_x + (u_pix >> 2u));
        let vy = i32(tpage_y + v_pix);
        let word = textureLoad(t_vram, vec2<i32>(vx, vy), 0).r;
        let nibble = u_pix & 3u;
        let pal_idx = (word >> (nibble * 4u)) & 0xFu;
        let cx = i32((cba & 0x3Fu) * 16u + pal_idx);
        let cy = i32((cba >> 6u) & 0x1FFu);
        return textureLoad(t_vram, vec2<i32>(cx, cy), 0).r;
    } else if depth == 1u {
        let vx = i32(tpage_x + (u_pix >> 1u));
        let vy = i32(tpage_y + v_pix);
        let word = textureLoad(t_vram, vec2<i32>(vx, vy), 0).r;
        let byte_sel = u_pix & 1u;
        let pal_idx = (word >> (byte_sel * 8u)) & 0xFFu;
        let cx = i32((cba & 0x3Fu) * 16u + pal_idx);
        let cy = i32((cba >> 6u) & 0x1FFu);
        return textureLoad(t_vram, vec2<i32>(cx, cy), 0).r;
    }
    let vx = i32(tpage_x + u_pix);
    let vy = i32(tpage_y + v_pix);
    return textureLoad(t_vram, vec2<i32>(vx, vy), 0).r;
}

// The PSX texture blend at the framebuffer's 5-bit depth
// (`legaia_render_kernels::screen_prim::psx_texture_blend`): `(t5 * c8) >> 7`,
// saturated at 31, so a dim packet colour drops a faint texel to zero rather
// than adding a fraction of a step. `texel` is the decoded 0..1 texel,
// `factor` the vertex's `/128` colour factor. Exact at the neutral 0x80.
fn psx_texture_blend(texel: vec3<f32>, factor: vec3<f32>, flags: u32) -> vec3<f32> {
    let t5 = vec3<u32>(round(texel * 31.0));
    let c8 = vec3<u32>(packet_bytes(factor, 128.0, flags));
    return vec3<f32>(min((t5 * c8) >> vec3<u32>(7u), vec3<u32>(31u))) / 31.0;
}

// A textured quad on a stage magnified by an odd fraction (`pkt_n` 5,
// `texel_bounds`): the pixel's box over the texels, the modulated colours of
// the ones drawn as `word`'s is (same STP bit, not transparent) averaged by
// their share, so columns keep even widths. `word`, the nearest texel, still
// decides whether the pixel draws and in which pass. Only a magnified quad
// (the axis-aligned step under a texel a pixel) has a box to average.
fn smooth_texel(in: VsOut, word: u32) -> vec3<f32> {
    let step = uv_step;
    var c = psx_texture_blend(bgr555_to_rgba(word).rgb, in.color.rgb, in.flags);
    if any(step >= vec2<f32>(1.0)) || any(step <= vec2<f32>(0.0)) {
        return c;
    }
    let lo = vec2<f32>(in.pkt_u.x, in.pkt_v.x);
    let hi = vec2<f32>(in.pkt_u.y, in.pkt_v.y);
    let a = floor(in.uv - 0.5 * step);
    let b = floor(in.uv + 0.5 * step);
    let w = select(vec2<f32>(0.0), clamp((in.uv + 0.5 * step - b) / step, vec2<f32>(0.0), vec2<f32>(1.0)), b > a);
    var sum = vec4<f32>(0.0);
    for (var i = 0u; i < 4u; i = i + 1u) {
        let right = (i & 1u) != 0u;
        let down = (i & 2u) != 0u;
        let at = clamp(vec2<f32>(select(a.x, b.x, right), select(a.y, b.y, down)), lo, hi);
        let t = fetch_vram_word(at, in.cba_tsb.x, in.cba_tsb.y);
        let share = select(1.0 - w.x, w.x, right) * select(1.0 - w.y, w.y, down);
        if t != 0u && (t & 0x8000u) == (word & 0x8000u) {
            sum = sum + vec4<f32>(psx_texture_blend(bgr555_to_rgba(t).rgb, in.color.rgb, in.flags), 1.0) * share;
        }
    }
    if sum.a > 0.0 {
        c = sum.rgb / sum.a;
    }
    return c;
}

// Resolve the RGB foreground for one fragment. `discard`s texels that must
// not draw (fully transparent VRAM word 0x0000). Textured quads modulate
// the sampled texel by `color` (a /128 factor) through the GPU's 5-bit
// texture blend; flat quads emit `color`.
fn overlay_color(in: VsOut) -> vec4<f32> {
    if (in.flags & 1u) != 0u {
        let word = fetch_vram_word(in.uv, in.cba_tsb.x, in.cba_tsb.y);
        if word == 0u {
            discard;
        }
        if in.pkt_n == 5u {
            return vec4<f32>(smooth_texel(in, word), in.color.a);
        }
        let texel = bgr555_to_rgba(word);
        return vec4<f32>(psx_texture_blend(texel.rgb, in.color.rgb, in.flags), in.color.a * texel.a);
    }
    return in.color;
}

// Whether the fragment's polygon takes the ordered dither
// (`screen_prim::dithers_opaque_write`): a `POLY_G4` / `POLY_GT4` (`flags` bit
// 2) behind the 2D chrome (bit 4 clear) under either table, and under the console's (bit 11) a flat textured one
// as well (bit 3), since the console dithers every texture-blended polygon.
// PSX mode's staging sets bit 10 for the PCSX-Redux instrument's table
// (`applyDither`, offsets `0..7`, which that emulator applies to Gouraud
// polygons only) and bit 11 for the console's (`-4..3`); neither is set off
// PSX mode or with the draw mode's dither down.
fn poly_dithered(flags: u32) -> bool {
    return ((flags & 20u) == 4u && (flags & 0xC00u) != 0u)
        || ((flags & 8u) != 0u && (flags & 0x800u) != 0u);
}

// The packet colour in whole bytes over `one`: the console's interpolators
// round it, the PCSX-Redux software GPU's (bit 9) truncate.
fn packet_bytes(c: vec3<f32>, one: f32, flags: u32) -> vec3<f32> {
    let bias = select(0.5, 0.004, (flags & 0x200u) != 0u);
    return floor(clamp(c, vec3<f32>(0.0), vec3<f32>(255.0 / one)) * one + bias);
}

// The 8-bit channel a polygon's write cuts to 5 bits: an untextured quad's
// interpolated colour, a textured one's modulated texel `(t5 * c8) >> 4`.
fn poly_bytes(in: VsOut) -> vec3<f32> {
    if (in.flags & 1u) == 0u {
        return packet_bytes(in.color.rgb, 255.0, in.flags);
    }
    let word = fetch_vram_word(in.uv, in.cba_tsb.x, in.cba_tsb.y);
    let t5 = round(bgr555_to_rgba(word).rgb * 31.0);
    return min(floor(t5 * packet_bytes(in.color.rgb, 128.0, in.flags) / 16.0), vec3<f32>(255.0));
}

fn dithered5(m: vec3<f32>, frag: vec2<f32>, flags: u32) -> vec3<f32> {
    if (flags & 0x400u) != 0u {
        return min(floor((m + psx_pcsx_dither_offset(frag)) / 8.0), vec3<f32>(31.0));
    }
    var dm = array<f32, 16>(
        -4.0,  0.0, -3.0,  1.0,
         2.0, -2.0,  3.0, -1.0,
        -3.0,  1.0, -4.0,  0.0,
         3.0, -1.0,  2.0, -2.0,
    );
    let d = dm[(u32(frag.y) & 3u) * 4u + (u32(frag.x) & 3u)];
    return floor(clamp(m + d, vec3<f32>(0.0), vec3<f32>(255.0)) / 8.0);
}

fn opaque_out(in: VsOut) -> vec4<f32> {
    let c = overlay_color(in);
    if !poly_dithered(in.flags) {
        return c;
    }
    let c5 = dithered5(poly_bytes(in), in.clip_pos.xy, in.flags);
    return vec4<f32>((c5 * 8.0 + floor(c5 / 4.0)) / 255.0, c.a);
}

@fragment
fn fs_opaque(in: VsOut) -> @location(0) vec4<f32> {
    return opaque_out(gpu_fragment(in, true));
}

// The STP bit of a textured fragment's VRAM word. A semi-transparent PSX
// prim blends only the texels whose STP bit is set; an STP-clear texel of the
// same prim draws opaque. An untextured semi prim blends every pixel.
fn texel_stp(in: VsOut) -> bool {
    return (fetch_vram_word(in.uv, in.cba_tsb.x, in.cba_tsb.y) & 0x8000u) != 0u;
}

// The opaque half of a semi-transparent run (drawn through the opaque
// pipeline, before the blend half): the STP-clear texels of its textured
// prims. Untextured semi prims and STP-set texels belong to the blend half.
@fragment
fn fs_semi_opaque(f: VsOut) -> @location(0) vec4<f32> {
    let in = gpu_fragment(f, false);
    if (in.flags & 1u) == 0u || texel_stp(in) {
        discard;
    }
    return opaque_out(in);
}

// Blend entries: emit the foreground term; the per-ABR fixed-function blend
// state combines it with the framebuffer B (`psx_blend`). Off PSX mode the
// term is F times the mode's factor (`psx_blend_scale`). In PSX mode
// (`flags` bit 8, set by the renderer's staging) it is the foreground term
// of the GPU's 5-bit result; bit 9 takes the PCSX-Redux software GPU's
// rule and bit 10 that emulator's dither, which it applies to a Gouraud
// quad's 8-bit sum (`getTextureTransColShadeXDither`,
// `getShadeTransColDither`) and not to a flat one. A flat textured quad is
// taken for a polygon, which it walks in pixel pairs
// (`getTextureTransColShade32`: mode 0 the console's average, mode 3 the
// texel quartered before the modulate); an untextured flat one halves each
// term for mode 0 (`getShadeTransCol`). A textured prim's STP-clear texels
// were drawn by `fs_semi_opaque`.
fn blend_out(in: VsOut, mode: u32) -> vec4<f32> {
    let textured = (in.flags & 1u) != 0u;
    if textured && !texel_stp(in) {
        discard;
    }
    let c = overlay_color(in);
    if (in.flags & 0x100u) == 0u {
        return vec4<f32>(c.rgb * psx_blend_scale(mode), 1.0);
    }
    if (in.flags & 0x200u) == 0u {
        // The console cuts the polygon's 8-bit foreground to 5 bits, through
        // the dither when the draw takes it, and blends that.
        var f5 = psx_bin5(c.rgb);
        if poly_dithered(in.flags) {
            f5 = dithered5(poly_bytes(in), in.clip_pos.xy, in.flags);
        }
        return vec4<f32>(psx_blend_term_gpu(f5, mode), 1.0);
    }
    let dithered = (in.flags & 0x400u) != 0u;
    if textured {
        let word = fetch_vram_word(in.uv, in.cba_tsb.x, in.cba_tsb.y);
        let t5 = round(bgr555_to_rgba(word).rgb * 31.0);
        let c8 = packet_bytes(in.color.rgb, 128.0, in.flags);
        if dithered && (in.flags & 20u) == 4u {
            return vec4<f32>(psx_blend_term_pcsx_dithered(
                floor(t5 * c8 / 16.0), psx_pcsx_dither_offset(in.clip_pos.xy), mode), 1.0);
        }
        // The walked quad's pairs leave the last pixel of an odd span to
        // `getTextureTransColShade`, as the 3D pass's flat quads do
        // (`pcsx_odd_pixel`): its mode 0 is `(B >> 1) + ((t5 >> 1) * c8 >> 7)`.
        // An undithered Gouraud polygon takes it on every pixel.
        if (in.flags & 4u) != 0u {
            let f = min(pcsx_odd_pixel_foreground(t5, c8 / 128.0, mode), vec3<f32>(31.0));
            return vec4<f32>(f * (8.0 / 255.0), 1.0);
        }
        if in.pkt_n == 4u {
            let p = vec2<i32>(floor(in.clip_pos.xy));
            if pcsx_span_odd_pixel(quad_walk_span(in.pkt_x, in.pkt_y, p.y), p.x) {
                let f = min(pcsx_odd_pixel_foreground(t5, c8 / 128.0, mode), vec3<f32>(31.0));
                return vec4<f32>(f * (8.0 / 255.0), 1.0);
            }
        }
        if mode != 3u {
            return vec4<f32>(psx_blend_term_gpu(min(floor(t5 * c8 / 128.0), vec3<f32>(31.0)), mode), 1.0);
        }
        let fk = min(floor(floor(t5 / 4.0) * c8 / 128.0), vec3<f32>(31.0));
        return vec4<f32>(fk * (8.0 / 255.0), 1.0);
    }
    if dithered && (in.flags & 20u) == 4u {
        return vec4<f32>(psx_blend_term_pcsx_dithered(
            floor(clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 + 0.001),
            psx_pcsx_dither_offset(in.clip_pos.xy), mode), 1.0);
    }
    let f5 = psx_bin5(c.rgb);
    var fk = f5;
    if mode == 0u {
        fk = floor(f5 / 2.0);
    } else if mode == 3u {
        fk = floor(f5 / 4.0);
    }
    return vec4<f32>(fk * (8.0 / 255.0), 1.0);
}

// The per-ABR entries (`psx_blend::blend_entry`).
@fragment
fn fs_blend_half(in: VsOut) -> @location(0) vec4<f32> {
    return blend_out(gpu_fragment(in, false), 0u);
}

@fragment
fn fs_blend(in: VsOut) -> @location(0) vec4<f32> {
    return blend_out(gpu_fragment(in, false), 1u);
}

@fragment
fn fs_blend_sub(in: VsOut) -> @location(0) vec4<f32> {
    return blend_out(gpu_fragment(in, false), 2u);
}

@fragment
fn fs_blend_quarter(in: VsOut) -> @location(0) vec4<f32> {
    return blend_out(gpu_fragment(in, false), 3u);
}
"#;

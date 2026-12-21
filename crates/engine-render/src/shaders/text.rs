//! The text / sprite overlay shader.

/// 2D text shader: pre-converted NDC positions + atlas UVs + per-vertex
/// RGBA tint. The fragment tints the sampled atlas texel through
/// `ui_tint` - retail's 5-bit texture modulation and the font CLUTs' own
/// shadow colours, generated from `legaia_render_kernels::ui_tint` - and the
/// alpha-blend pipeline handles final compositing.
///
/// `UI_QUANTIZE` is a pipeline-overridable constant: `true` (the default,
/// retail) truncates every tinted texel to the 5-bit grid, `false` keeps the
/// plain 8-bit multiply (`Renderer::set_ui_psx_tint`).
pub(crate) fn text_shader_src() -> String {
    format!(
        "{}\n{}\nconst SUBTRACT_ALPHA_BASE: f32 = {:?};\n{}",
        legaia_render_kernels::ui_tint::wgsl_ui_tint(),
        super::PSX_BLEND_WGSL,
        legaia_render_kernels::ui_tint::ALPHA_SUBTRACT_BASE,
        TEXT_SHADER_BODY
    )
}

const TEXT_SHADER_BODY: &str = r#"
override UI_QUANTIZE: bool = true;
// The blend pass's rule (`psx_blend`): `0` off PSX mode, `1` the console's
// 5-bit arithmetic, `2` the PCSX-Redux software GPU's (a flat textured quad:
// mode 0 / 3 halve or quarter the tinted texel).
override PSX_BLEND: u32 = 0u;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    // The quad's own texels (`TextVertex::texels`), zero when the 2D layers
    // draw at a whole step.
    @location(2) @interpolate(flat) texels: vec4<f32>,
};

@vertex
fn vs_main(
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) texels: vec4<f32>,
) -> VsOut {
    var out: VsOut;
    out.clip_pos = vec4<f32>(pos, 0.0, 1.0);
    out.uv = uv;
    out.color = color;
    out.texels = texels;
    return out;
}

@group(0) @binding(0) var t_atlas: texture_2d<f32>;
@group(0) @binding(1) var s_atlas: sampler;

// The atlas point a sprite pixel samples. The console's GPU takes a quad's UV
// at the pixel plus half a texel, which the host's pixel centre gives. The
// PCSX-Redux software GPU (`PSX_BLEND == 2`) walks a flat quad from its corner
// UV a whole step a pixel, so its pixel `k` reads the UV at the pixel's own
// corner: a 16-texel cell over 15 pixels (the command ring's D-pad glyph,
// `uv 0..16` over `220..235`) is a crop of its first fifteen texels there,
// where the console squeezes the whole cell. Only a draw that stands for such
// a quad says so (`ui_tint::ALPHA_WALKED_QUAD`): a window's sprites and tiles
// are other packets, which that emulator samples at the pixel.
fn sprite_uv(uv: vec2<f32>, alpha: f32) -> vec2<f32> {
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    if PSX_BLEND != 2u || alpha < 3.5 || alpha > 4.5 {
        return uv;
    }
    let dims = vec2<f32>(textureDimensions(t_atlas));
    let step = vec2<f32>(dx.x, dy.y);
    let back = select(vec2<f32>(0.0), 0.5 * step - vec2<f32>(1.0 / 64.0) / dims, step > vec2<f32>(0.0));
    return uv - back;
}

// The texels under one frame pixel of a quad magnified by an odd fraction
// (`Renderer::layout_is_fractional`): the pixel's box over the texel grid,
// which spans at most two texels a side. `a` is the first, `b` the second
// (the same one inside a texel), `w` the second's share. Sampled nearest,
// 4.5 pixels a texel draws columns four and five wide by turns; averaged,
// every texel keeps its width and only the pixel on a boundary mixes. The
// quad's own texels bound it, so a glyph packed beside it never bleeds in.
struct Box {
    a: vec2<f32>,
    b: vec2<f32>,
    w: vec2<f32>,
};
fn texel_box(uv: vec2<f32>, texels: vec4<f32>, step: vec2<f32>) -> Box {
    let p = uv * vec2<f32>(textureDimensions(t_atlas));
    let last = texels.zw - vec2<f32>(1.0);
    var o: Box;
    o.a = floor(p - 0.5 * step);
    o.b = floor(p + 0.5 * step);
    o.w = select(vec2<f32>(0.0), clamp((p + 0.5 * step - o.b) / step, vec2<f32>(0.0), vec2<f32>(1.0)), o.b > o.a);
    o.a = clamp(o.a, texels.xy, last);
    o.b = clamp(o.b, texels.xy, last);
    return o;
}
fn box_weight(b: Box, i: u32) -> f32 {
    let x = select(1.0 - b.w.x, b.w.x, (i & 1u) != 0u);
    let y = select(1.0 - b.w.y, b.w.y, (i & 2u) != 0u);
    return x * y;
}
fn box_texel(b: Box, i: u32) -> vec4<f32> {
    let at = vec2<f32>(select(b.a.x, b.b.x, (i & 1u) != 0u), select(b.a.y, b.b.y, (i & 2u) != 0u));
    return textureLoad(t_atlas, vec2<i32>(at), 0);
}
// Texels a frame pixel steps, and whether the quad is box-filtered: only a
// magnified one is.
fn texel_step(uv: vec2<f32>) -> vec2<f32> {
    return fwidth(uv) * vec2<f32>(textureDimensions(t_atlas));
}
fn boxed(texels: vec4<f32>, step: vec2<f32>) -> bool {
    return texels.z > texels.x && all(step > vec2<f32>(0.0)) && all(step < vec2<f32>(1.0));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let texel = textureSample(t_atlas, s_atlas, sprite_uv(in.uv, in.color.a));
    let step = texel_step(in.uv);
    if !boxed(in.texels, step) {
        return shade(in, texel);
    }
    // Each texel is tinted by the console's rule first, then averaged by the
    // light it puts on the frame.
    let b = texel_box(in.uv, in.texels, step);
    var sum = vec4<f32>(0.0);
    for (var i = 0u; i < 4u; i = i + 1u) {
        let c = shade(in, box_texel(b, i));
        sum = sum + vec4<f32>(c.rgb * c.a, c.a) * box_weight(b, i);
    }
    return vec4<f32>(sum.rgb / max(sum.a, 1e-5), sum.a);
}

fn shade(in: VsOut, texel: vec4<f32>) -> vec4<f32> {
    if PSX_BLEND != 0u && abs(texel.a * 255.0 - DIALOG_FILL_ALPHA) < 0.5 {
        return dialog_fill(texel.rgb * in.color.rgb, in.clip_pos.xy);
    }
    if poly_dithered(in.color.a) && texel.a >= 0.5 {
        let m = poly_bytes(texel, in.color.rgb);
        var c5 = floor(clamp(m + console_dither_offset(in.clip_pos.xy), vec3<f32>(0.0), vec3<f32>(255.0)) / 8.0);
        if PSX_BLEND == 2u {
            c5 = min(floor((m + psx_pcsx_dither_offset(in.clip_pos.xy)) / 8.0), vec3<f32>(31.0));
        }
        return vec4<f32>((c5 * 8.0 + floor(c5 / 4.0)) / 255.0, 1.0);
    }
    let tinted = ui_tint(texel, in.color.rgb, UI_QUANTIZE);
    // A text under a full-screen `B - F` quad (`ui_tint::ALPHA_SUBTRACT_BASE`,
    // the save screen's darkening): retail draws the glyph and the quad then
    // takes its grey off what the glyph left, `grey >> 3` on 5-bit channels in
    // PSX mode, floored at black. Opaque.
    if in.color.a >= SUBTRACT_ALPHA_BASE && in.color.a < SUBTRACT_ALPHA_BASE + 1.0 {
        let grey = round((in.color.a - SUBTRACT_ALPHA_BASE) * 256.0);
        if PSX_BLEND != 0u {
            return vec4<f32>(ui_expand5(max(psx_bin5(tinted.rgb) - vec3<f32>(floor(grey / 8.0)), vec3<f32>(0.0))), tinted.a);
        }
        return vec4<f32>(max(tinted.rgb - vec3<f32>(grey / 255.0), vec3<f32>(0.0)), tinted.a);
    }
    // Half-transparent black is a mode-0 `POLY_F4` of colour 0 (the field
    // HUD's plates): `B >> 1`. At exactly one half a bright odd background's
    // own low bits round up into the next bin, as `psx_blend`'s mode 0 says.
    if PSX_BLEND != 0u && in.color.a == 0.5 && tinted.a == 1.0 && all(tinted.rgb == vec3<f32>(0.0)) {
        return vec4<f32>(0.0, 0.0, 0.0, HALF_BLACK_ALPHA);
    }
    return vec4<f32>(tinted.rgb, min(in.color.a, 1.0) * tinted.a);
}

// `1 - psx_blend::MODE0_PSX_BLEND_CONSTANT`.
const HALF_BLACK_ALPHA: f32 = 0.5015;

// A draw standing for one quad of a polygon the GPU dithers, by its tint's
// alpha (`ui_tint::ALPHA_GOURAUD_POLY`, `ALPHA_FLAT_POLY`): the console dithers
// every texture-blended polygon, the PCSX-Redux software GPU a Gouraud one.
fn poly_dithered(alpha: f32) -> bool {
    return (PSX_BLEND != 0u && alpha > 1.5 && alpha < 2.5) || (PSX_BLEND == 1u && alpha >= 2.5 && alpha < 3.5);
}

// The polygon's 8-bit modulate `(t5 * c8) >> 4`, which the dither cuts.
fn poly_bytes(texel: vec4<f32>, tint: vec3<f32>) -> vec3<f32> {
    let t5 = floor(texel.rgb * 255.0 / 8.0 + 0.001);
    let m = floor(t5 * floor(tint * 128.0 + 0.5) / 16.0 + 0.001);
    if PSX_BLEND == 2u {
        return m;
    }
    return min(m, vec3<f32>(255.0));
}

fn console_dither_offset(frag: vec2<f32>) -> f32 {
    var dm = array<f32, 16>(
        -4.0,  0.0, -3.0,  1.0,
         2.0, -2.0,  3.0, -1.0,
        -3.0,  1.0, -4.0,  0.0,
         3.0, -1.0,  2.0, -2.0,
    );
    return dm[(u32(frag.y) & 3u) * 4u + (u32(frag.x) & 3u)];
}

// The dialog window's fill in PSX mode. Retail draws one dithered mode-0
// `POLY_G4` twice, `(((B + F) >> 1) + F) >> 1` on 5-bit channels, which is
// `(B + 3F) >> 2` whatever the bits. `F` is the row's colour cut through the
// console's `-4..3` table; the PCSX-Redux software GPU halves the 8-bit colour
// and adds its `0..7` offset before each cut, which comes to the same sum over
// `F = ((c >> 1) + d) >> 2`. Source-over then lands the result in its 8-wide
// bin: `6F` from the source, and just under a quarter of the background so
// its own low bits never carry.
const DIALOG_FILL_ALPHA: f32 = 191.0;
const DIALOG_FILL_SRC: f32 = 0.7515;
fn dialog_fill(rgb: vec3<f32>, frag: vec2<f32>) -> vec4<f32> {
    let c = floor(rgb * 255.0 + 0.5);
    let d = console_dither_offset(frag);
    var f5 = floor(clamp(c + d, vec3<f32>(0.0), vec3<f32>(255.0)) / 8.0);
    if PSX_BLEND == 2u {
        f5 = floor((floor(c / 2.0) + psx_pcsx_dither_offset(frag)) / 4.0);
    }
    return vec4<f32>(f5 * (6.0 / 255.0) / DIALOG_FILL_SRC, DIALOG_FILL_SRC);
}

// PSX semi-transparent quads (`OverlayBlendSpan`): the foreground F is the
// modulated texel's colour, and the per-ABR fixed-function blend state
// (`psx_blend::blend_state`) combines it with the framebuffer. A texel whose
// atlas alpha is zero is PSX colour 0x0000 - never drawn - so it discards.
// The tint's alpha plays no part: the equation carries the blend.
fn blend_color(in: VsOut, mode: u32) -> vec4<f32> {
    let texel = textureSample(t_atlas, s_atlas, sprite_uv(in.uv, in.color.a));
    let step = texel_step(in.uv);
    if PSX_BLEND == 0u && boxed(in.texels, step) {
        // The mode's equation has no coverage to give, so the drawn texels
        // hold the pixel when they cover half of it.
        let b = texel_box(in.uv, in.texels, step);
        var sum = vec4<f32>(0.0);
        for (var i = 0u; i < 4u; i = i + 1u) {
            let t = box_texel(b, i);
            if t.a >= 0.5 {
                sum = sum + vec4<f32>(ui_tint(t, in.color.rgb, UI_QUANTIZE).rgb, 1.0) * box_weight(b, i);
            }
        }
        if sum.a < 0.5 {
            discard;
        }
        return vec4<f32>(sum.rgb / sum.a * psx_blend_scale(mode), 1.0);
    }
    if (texel.a < 0.5) {
        discard;
    }
    let tinted = ui_tint(texel, in.color.rgb, UI_QUANTIZE);
    if PSX_BLEND == 0u {
        return vec4<f32>(tinted.rgb * psx_blend_scale(mode), 1.0);
    }
    var f5 = psx_bin5(tinted.rgb);
    if poly_dithered(in.color.a) {
        let m = poly_bytes(texel, in.color.rgb);
        if PSX_BLEND == 2u {
            return vec4<f32>(psx_blend_term_pcsx_dithered(m, psx_pcsx_dither_offset(in.clip_pos.xy), mode), 1.0);
        }
        f5 = floor(clamp(m + console_dither_offset(in.clip_pos.xy), vec3<f32>(0.0), vec3<f32>(255.0)) / 8.0);
    } else if PSX_BLEND == 2u && mode == 0u {
        return vec4<f32>(floor(f5 / 2.0) * (8.0 / 255.0), 1.0);
    } else if PSX_BLEND == 2u && mode == 2u {
        f5 = pcsx_sub_term(texel, in.color.rgb, f5);
    }
    return vec4<f32>(psx_blend_term_gpu(f5, mode), 1.0);
}

// The PCSX-Redux software GPU's undithered textured `B - F`
// (`getTextureTransColShadeX`, twin of `psx_blend::pcsx_sub_term`): it
// subtracts each channel's modulate in place in the 15-bit word, so the
// fraction a shifted channel keeps rounds the subtrahend up. Red, at bit 0,
// takes `(t5 * c) >> 7`; green, at bit 5, `ceil(((t5 * c) >> 2) / 32)`;
// blue, at bit 10, `ceil(t5 * c / 128)`. Only for an opaque texel under a
// packet colour byte `c` (the tint `c / 128`); any other tint keeps `f5`.
fn pcsx_sub_term(texel: vec4<f32>, tint: vec3<f32>, f5: vec3<f32>) -> vec3<f32> {
    let c = floor(tint * 128.0 + 0.5);
    if texel.a < 0.999 || any(abs(tint * 128.0 - c) > vec3<f32>(0.01)) {
        return f5;
    }
    let p = floor(texel.rgb * 255.0 / 8.0 + 0.001) * c;
    return vec3<f32>(floor(p.x / 128.0), ceil(floor(p.y / 4.0) / 32.0), ceil(p.z / 128.0));
}

// The per-ABR entries (`psx_blend::blend_entry`).
@fragment
fn fs_blend_half(in: VsOut) -> @location(0) vec4<f32> {
    return blend_color(in, 0u);
}

@fragment
fn fs_blend(in: VsOut) -> @location(0) vec4<f32> {
    return blend_color(in, 1u);
}

@fragment
fn fs_blend_sub(in: VsOut) -> @location(0) vec4<f32> {
    return blend_color(in, 2u);
}

@fragment
fn fs_blend_quarter(in: VsOut) -> @location(0) vec4<f32> {
    return blend_color(in, 3u);
}
"#;

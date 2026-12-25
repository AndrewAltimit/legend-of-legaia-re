//! The WGSL prelude every PSX-shaded pipeline is composed with: overworld curvature, dither, grade,
//! palette law, modulate, depth cue and the dynamic-light model.

/// The kingdom overworld's **screen-Y curvature**, prepended to every shaded
/// 3D shader alongside [`PSX_DITHER_WGSL`]. Retail's overworld prim leaves
/// (the world-map dispatch rows `12..19` at `0x801F8968`, e.g.
/// `0x801F7770..0x801F77E4`) add `T[(SZ >> 5) + 1]` to every vertex's `SY`
/// after the `RTPT`, `T` being the table `FUN_800271A8` builds into
/// `_DAT_8007BB04` (`legaia_render_kernels::overworld_curvature`). The table is
/// a closed form of its index, so the shader evaluates it instead of
/// sampling it: entry `i >= 2` is the drop `960 * ramp[3(i - 2) / 2] / 2000`
/// saturated at `SY = 1023`, `ramp[k] = (0x2AB980 + 20 k (k + 1)) >> 18`
/// (entries `0` and `1` are `0`). `SZ` saturates at `0xFFFF`, so no index
/// past `2048` is reachable and the 32-bit accumulator never wraps.
/// `legaia_render_kernels::overworld_curvature::curvature_closed_form` is the
/// CPU twin, pinned entry for entry against the built table; the browser
/// play page's GLSL (`site/js/webgl-shaders.js`) carries the same law.
///
/// `SZ` is `clip.w` times the frame's scale
/// (`legaia_engine_field::camera_frame::frame_curve_scale`: `1` under
/// the overworld walk camera, whose matrix carries the 6x world scale, `6`
/// under a `1x` scripted shot), and the bend moves `SY` in PSX stage rows,
/// `240` to the NDC span of `2`. A scale of `0` is the identity.
pub(crate) const OVERWORLD_CURVE_WGSL: &str = r#"
fn overworld_curvature_entry(i: i32) -> i32 {
    if (i < 2) {
        return 0;
    }
    let k = (3 * (i - 2)) / 2;
    let y = (0x2AB980 + 20 * k * (k + 1)) >> 18u;
    return min((960 * y) / 2000 + 120, 1023) - 120;
}

// The rows the bend adds to a corner's `SY`, off the GTE's own floored `SZ`;
// `0` off the overworld.
fn overworld_curve_rows(w: f32, sz_scale: f32) -> f32 {
    if (sz_scale <= 0.0 || sz_scale == 1.0 + 1.0 / 4096.0 || w <= 0.0) {
        return 0.0;
    }
    let sz = clamp(i32(floor(w * sz_scale + 0.015625)), 0, 0xFFFF);
    return f32(overworld_curvature_entry((sz >> 5u) + 1));
}

fn overworld_curve_clip(clip: vec4<f32>, sz_scale: f32) -> vec4<f32> {
    // `1 + 1/4096` is `overworld_curvature::FLAT_TABLE_SCALE`: the map
    // display's flat table.
    if (sz_scale <= 0.0 || sz_scale == 1.0 + 1.0 / 4096.0 || clip.w <= 0.0) {
        return clip;
    }
    let sz = clamp(i32(round(clip.w * sz_scale)), 0, 0xFFFF);
    let t = f32(overworld_curvature_entry((sz >> 5u) + 1));
    return vec4<f32>(clip.x, clip.y - t * (2.0 / 240.0) * clip.w, clip.z, clip.w);
}
"#;

/// PSX 24-bit -> 15-bit ordered-dither helper, prepended to every shaded
/// 3D shader via [`compose_psx_shader`]. Mirrors [`psx_dither`] on the CPU
/// (kept in lockstep - see that module's tests). Gated on `enable` so the
/// default (non-PSX) render path is bit-unchanged.
pub(crate) const PSX_DITHER_WGSL: &str = r#"
// PSX GPU ordered dithering: a signed 4x4 offset is added to each 8-bit
// colour component before truncation to the 5-bit-per-channel BGR555
// framebuffer. `enable < 0.5` passes the colour through unchanged.
// Reference: nocash PSX-SPX "GPU - Dithering/Color-Depth".
//
// `dither_on >= 1.5` is the PCSX-Redux instrument
// (`PsxTexelRule::PcsxRedux`): that emulator's software GPU rounds a channel
// up when its low three bits exceed `{7,0,6,1, 2,5,3,4, 1,6,0,7, 4,3,5,2}`
// (`src/gpu/soft/soft.cc`, `applyDither`), an offset of `0..7` where the
// console's is `-4..3`: half a 5-bit step brighter on every dithered pixel.
fn psx_dither(rgb: vec3<f32>, frag: vec2<f32>, dither_on: f32) -> vec3<f32> {
    if (dither_on < 0.5) {
        return rgb;
    }
    var d = psx_gpu_dither_offset(frag);
    if (dither_on >= 1.5) {
        d = psx_pcsx_dither_offset(frag);
    }
    var outc = vec3<f32>(0.0, 0.0, 0.0);
    for (var i = 0u; i < 3u; i = i + 1u) {
        // The channel comes in as a byte over 255, which an f32 does not
        // hold: read back plain, every other value lands a hair under itself
        // and drops a step where the offset completes one.
        let c8 = clamp(floor(rgb[i] * 255.0 + 0.01) + d, 0.0, 255.0);
        let c5 = floor(c8 / 8.0);            // truncate to 5 bits
        let e8 = c5 * 8.0 + floor(c5 / 4.0); // expand 5->8: (c5<<3)|(c5>>2)
        outc[i] = e8 / 255.0;
    }
    return outc;
}

// The PSX screen the GTE projects onto, in stage pixels: the vertex snap's
// grid, whatever scale the host draws the stage at. A widened view
// (widescreen) is wider than the screen at the same pixel scale, and every
// stage-pixel step reads its width off `psx_stage_w()`: the snap, the native
// target's pixel centre and the corners the fragment stage rebuilds its UVs
// and colours from are then all on the target's own pixels. On a 320-wide
// grid stretched over a wider target those corners stood a third of the way
// off the pixels they were rebuilt at, and the extrapolated bytes clamped:
// one saturated colour per primitive, texels smeared along rows.
const PSX_STAGE_W: f32 = 320.0;
const PSX_STAGE_H: f32 = 240.0;

// How far past a vertex's exact stage position the PSX snap reads, in stage
// pixels. The port builds some corners on whole pixels (Thunder Storm's
// orbs: draw-kind-4 sprite-arm quads whose corners retail writes as integer
// screen offsets), and a float transform lands each a hair either side of
// it: the window's per-draw matrix and the play page's baked stream on
// different sides, so the page drew every orb a row up. A 1024th of a pixel is
// far above that noise and far below a pixel (the page's
// `PSX_SNAP_TIE_BIAS` is the same).
const PSX_SNAP_TIE_BIAS: f32 = 0.0009765625;

// Snap a clip-space x/y down to the integer pixel of a (vp_w, vp_h) stage the
// GTE would have written (`PSX_STAGE_W` x `PSX_STAGE_H`). Returns the snapped
// clip position with z/w preserved. This is the GTE-style "vertex jitter"
// that gives PSX rendering its characteristic shimmer on slow-moving
// geometry, and the truncation puts each edge on the pixel boundary retail's
// does. Shared by the VRAM-mesh and colour-mesh vertex stages: retail snaps
// every vertex, textured or not.
fn psx_snap_clip(clip: vec4<f32>, vp_w: f32, vp_h: f32) -> vec4<f32> {
    // A vertex on or behind the camera plane has no screen pixel to snap
    // to: dividing by its `w` would fold it through the eye (or produce
    // NaN at `w = 0`) and move the clipper's crossing point. Left as is,
    // as the browser play page leaves it.
    if vp_w <= 0.0 || vp_h <= 0.0 || clip.w <= 0.0 {
        return clip;
    }
    // NDC after perspective divide.
    let ndc_x = clip.x / clip.w;
    let ndc_y = clip.y / clip.w;
    // Stage pixel coords, rows top-down as retail's: the scene viewport is
    // the `vp_w x vp_h` stage (the 320 x 240 PSX screen the GTE projects
    // onto, whatever integer scale the host draws it at).
    let px = (ndc_x * 0.5 + 0.5) * vp_w;
    let py = (0.5 - ndc_y * 0.5) * vp_h;
    // Truncate, as the GTE's `SX` / `SY` are: `(IR * (H / SZ)) >> 16` is an
    // arithmetic (floor) shift. A vertex on integer `SX` covers the pixel
    // whose left edge it is, which is where the rasteriser's pixel centres
    // put the same floor. The floor reads `PSX_SNAP_TIE_BIAS` past the exact
    // position, so a corner the port places on a whole pixel (a screen-space
    // sprite-arm quad, retail's integer `SX` / `SY` unprojected) keeps that
    // pixel on both hosts whichever side each one's float error lands.
    let snapped_x = floor(px + PSX_SNAP_TIE_BIAS);
    let snapped_y = floor(py + PSX_SNAP_TIE_BIAS);
    // Back to NDC.
    let nx = (snapped_x / vp_w) * 2.0 - 1.0;
    let ny = 1.0 - (snapped_y / vp_h) * 2.0;
    // Re-multiply by w to rebuild clip space.
    return vec4<f32>(nx * clip.w, ny * clip.w, clip.z, clip.w);
}

// `psx_snap_clip` on the stage (`psx_stage_w`): the literal `320 x 240` on a
// 4:3 stage, as every caller always passed it, so a driver that folds the
// constant draws the 4:3 frame bit for bit as before.
fn psx_snap_stage(clip: vec4<f32>) -> vec4<f32> {
    if psx_stage_w() > PSX_STAGE_W {
        return psx_snap_clip(clip, psx_stage_w(), PSX_STAGE_H);
    }
    return psx_snap_clip(clip, PSX_STAGE_W, PSX_STAGE_H);
}

// `psx_native_centre_rule` on the stage, the same way.
fn psx_native_centre_stage(clip: vec4<f32>, z: f32) -> vec4<f32> {
    if psx_stage_w() > PSX_STAGE_W {
        return psx_native_centre_rule(clip, psx_stage_w(), PSX_STAGE_H, z);
    }
    return psx_native_centre_rule(clip, PSX_STAGE_W, PSX_STAGE_H, z);
}

// The native target's pixel centre (`Renderer::set_native_resolution`, PSX
// mode's `psx_params.z = 2`): a snapped vertex moves half a stage pixel down
// and right, so the integer point the GPU tests a pixel at is the host's
// pixel centre, and the host's own top-left rule there is the GPU's fill
// rule. Coverage is then whole stage pixels, each one primitive's, as the
// GPU's is - which no fragment discard at a window-sized target can give.
fn psx_native_centre(clip: vec4<f32>, vp_w: f32, vp_h: f32) -> vec4<f32> {
    if vp_w <= 0.0 || vp_h <= 0.0 || clip.w <= 0.0 {
        return clip;
    }
    return vec4<f32>(clip.x + clip.w / vp_w, clip.y - clip.w / vp_h, clip.z, clip.w);
}

// `psx_native_centre` under the native target's texel rule `z`
// (`psx_params.z`). On `z > 2.5` - the PCSX-Redux instrument, scoring a frame
// against that emulator's captures - a row covers what its software GPU's
// span covers: it walks each edge from the corner's whole `x` in 16.16 and
// fills `[left >> 16, (right >> 16) - 1]` (`src/gpu/soft/soft.cc`, every
// `drawPoly*` row loop: `xmin = m_leftX >> 16`, `xmax = (m_rightX >> 16) - 1`),
// so pixel `j` is drawn when `left < j + 1 <= right`: the console's test at
// the integer point `j + 1`, with the tie on the other side. A snapped
// vertex then moves a hair under half a stage pixel left, which puts the
// host's pixel centre at that point; a whole-pixel edge (a snapped corner's
// own column) covers what it covers under the console's rule. Rows are the
// console's (`m_yMin = y1`, `m_yMax = y3 - 1`), so the vertical half pixel is
// kept.
fn psx_native_centre_rule(clip: vec4<f32>, vp_w: f32, vp_h: f32, z: f32) -> vec4<f32> {
    if z <= 2.5 || vp_w <= 0.0 || vp_h <= 0.0 || clip.w <= 0.0 {
        return psx_native_centre(clip, vp_w, vp_h);
    }
    let dx = -(1.0 - 2.0 * PCSX_SPAN_EPS) * clip.w / vp_w;
    return vec4<f32>(clip.x + dx, clip.y - clip.w / vp_h, clip.z, clip.w);
}

// Full-scene colour grade. `grade.rgb` is a per-channel multiply tint and
// `grade.a` the strength: the shaded pixel is cross-faded toward
// `rgb * grade.rgb`. strength 0 (the identity default) passes the colour
// through unchanged.
//
// A *multiply*, not a luminance collapse, to match the retail mechanism:
// the prologue's amber is baked into the drawn colour (dim ambient + gold
// far-colour depth cue folded into per-vertex gouraud / texture-modulation
// words), while bulk backdrop textures draw at NEUTRAL 0x808080 modulation
// and keep their pre-baked warm texel chroma. A multiply preserves that
// texel chroma exactly the way retail does; a luminance collapse would
// flatten it. Drives the opening prologue (`opdeene`): green/blue crush
// toward amber while the narration text - drawn by a separate shader -
// stays white.
fn apply_grade(rgb: vec3<f32>, grade: vec4<f32>) -> vec3<f32> {
    if (grade.a <= 0.0) {
        return rgb;
    }
    return mix(rgb, rgb * grade.rgb, grade.a);
}

// Prologue palette-collapse law - the retail gold grade's ASSET half. Two
// pairs of mode-3 CLUT-cell cyclers (`FUN_80019D50`) re-upload the CLUT
// strip every frame: one pair greys the disc entry (saturation -1024, so
// L = max(r, g, b)), the other captured that grey and tints it at hue
// +0x38 / saturation +0x80. Composed, in 5-bit BGR555 space with the STP
// bit preserved:
//     L = max(r, g, b);  (L, (L * 247) >> 8, L >> 1)
// (see docs/subsystems/cutscene.md "full-scene sepia grade"). Because a
// CLUT rewrite is per palette entry and a 4/8bpp texel IS a palette entry,
// applying the law to the decoded texel word is exactly equivalent.
fn palette_law_word(w: u32) -> u32 {
    let r = w & 0x1Fu;
    let g = (w >> 5u) & 0x1Fu;
    let b = (w >> 10u) & 0x1Fu;
    let l = max(r, max(g, b));
    let g2 = (l * 247u) >> 8u;
    return (w & 0x8000u) | ((l >> 1u) << 10u) | (g2 << 5u) | l;
}

// Whether a prim's texels go through `palette_law_word`: retail's cyclers
// capture and re-upload exactly two VRAM rects, `(0, 473, 320, 2)` and
// `(0, 476, 320, 34)`, so only a 4/8bpp prim whose CLUT base sits there is
// graded - a 15-bit page has no CLUT, and rows 475, 510 and 511 and every
// column from 320 keep their disc colours.
fn palette_law_reaches(cba: u32, tsb: u32) -> bool {
    let depth = (tsb >> 7u) & 0x3u;
    let cx = (cba & 0x3Fu) * 16u;
    let cy = (cba >> 6u) & 0x1FFu;
    let row = (cy >= 473u && cy <= 474u) || (cy >= 476u && cy <= 509u);
    return depth < 2u && cx < 320u && row;
}

// The packet-colour half of the same grade: the prologue scripts' two
// `4C E6` ops, `FUN_801D8280` -> `FUN_801D5E20`, rewrite every baked colour
// word of every resident TMD through the SCUS HSV pair - first saturation
// `-0x100` (grey at `W = min(max(rgb), 0xF8)`, the `0xF8` cap of
// `FUN_8001A6C8`), then hue `+0x38` / saturation `+0x90` / value `-0x1E`.
// Composed, a word depends on its `max` alone:
//     V = max(W - 30, 0);  (V, V * 246 >> 8, V * 112 >> 8)
// (capture-pinned: every resident colour word of the retail `opdeene`
// state lies on it, `0x80` authored words at `(98, 94, 42)`). The ground
// kernel's runtime-emitted neutral `0x80,0x80,0x80` words are not TMD words
// and stay neutral. `prim` is in 0..255 colour-byte units.
fn prologue_sepia_word(m: f32) -> vec3<f32> {
    let w = min(floor(m + 0.5), 248.0);
    let v = max(w - 30.0, 0.0);
    return vec3<f32>(v, floor(v * 246.0 / 256.0), floor(v * 112.0 / 256.0));
}

// A light-source row (TSB bit `0x0200`) has no baked word: the mesh builder
// fills in `0x80`, which is no authored word and stays.
fn palette_collapse_prim(prim: vec3<f32>, tsb: u32) -> vec3<f32> {
    if ((tsb & 0x0200u) != 0u && prim.r == 128.0 && prim.g == 128.0 && prim.b == 128.0) {
        return prim;
    }
    return prologue_sepia_word(max(prim.r, max(prim.g, prim.b)));
}

// PSX GPU texture blending - THE field lighting model.
//
// A textured primitive's texel is modulated by the packet colour:
//     out = texel * colour / 128
// so colour 0x80 leaves the texel exactly as-is, 0x00 blacks it out, and 0xFF
// brightens it by 255/128 ~= 2x. The colour is the TMD prim's baked colour
// word - retail's two TMD renderers issue no GTE light op at all (their only
// colour op is DPCS, the depth cue below), so all field shading is baked here
// and this multiply is the whole of it. Dropping it flattens the scene to the
// raw texel and loses BOTH tails of the contrast: across a town's env packs
// ~81% of colour components sit below 0x80 (darkening) and ~12% above
// (brightening).
//
// `colour` is the raw 0..255 byte value. Saturates at 1.0, like the GPU.
// Reference: nocash PSX-SPX "GPU - Texture Color / Blending".
fn psx_modulate(texel: vec3<f32>, colour: vec3<f32>) -> vec3<f32> {
    return clamp(texel * colour / 128.0, vec3<f32>(0.0), vec3<f32>(1.0));
}

// The same blend at the GPU's own precision, for a dithered draw: the 5-bit
// texel times the 8-bit colour, `(t5 * c8) >> 4`, an 8-bit value the dither
// then cuts to 5 bits. The texel enters as `t5 * 8`, not as its display
// expansion `(t5 << 3) | (t5 >> 2)` (`t5 * 255 / 31`), which reads every
// modulated texel up to `t5 / 4` levels too bright - 2.8% of the channel.
// Mednafen (`ModTexel`) and PCSX-Redux (`getTextureTransColShadeXDither`,
// `XCOL1D(color) * m1 >> 4`) compute it this way.
// Reference: nocash PSX-SPX "GPU - Texture Color / Blending".
fn psx_modulate_gpu(texel: vec3<f32>, colour: vec3<f32>) -> vec3<f32> {
    let t5 = floor(clamp(texel, vec3<f32>(0.0), vec3<f32>(1.0)) * 31.0 + 0.5);
    let c8 = clamp(colour, vec3<f32>(0.0), vec3<f32>(255.0));
    return min(floor(t5 * c8 / 16.0), vec3<f32>(255.0)) / 255.0;
}

// The foreground a semi-transparent textured prim hands the GPU's blend
// equation, truncated to its 5-bit channel: the modulate
// `texel5 * colour / 128` is floored to a 5-bit value before `B + F` reads
// it. `rgb` is `texel5 / 31 * colour / 128`, so `rgb * 31` is the GPU's
// pre-truncation value. A dim additive layer loses up to one 5-bit step per
// channel to the floor, so a large faint layer (Ultra Charge's
// camera-locked discs) adds nothing where a full-precision sum would wash
// the frame. Ordered dithering, where enabled, takes the same mean: its
// offsets `-4..3` average out to the floor's loss.
// Reference: nocash PSX-SPX "GPU - Texture Color / Blending".
fn psx_blend_foreground(rgb: vec3<f32>) -> vec3<f32> {
    return floor(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 31.0 + 0.001) / 31.0;
}

// The same foreground under the PCSX-Redux instrument
// (`PsxTexelRule::PcsxRedux`, `dither >= 1.5`): that emulator's software GPU
// adds the 8-bit modulate `(t5 * c8) >> 4` to the 8-bit background and runs
// its dither over the sum (`getTextureTransColShadeXDither`), so the
// background's whole steps pass and the foreground's low bits round up on
// its `0..7` table - about half a step per layer where the console floors.
// Stacked additive layers (`jagaroom`'s curtains, Big Wave's water sheet)
// gain that half step once each.
// A primitive whose packet colour is one word on every corner: no change
// across the fragment's quad (`width` is `fwidth` of the packet colour, in
// bytes). The PCSX-Redux instrument's test for the flat draw that emulator
// neither dithers nor blends at full precision. A constant interpolates with
// the rasteriser's rounding noise on it, so the test is a bound, under the
// `1 / 320` a pixel of the shallowest ramp a packet can carry.
fn pcsx_flat_shaded(width: vec3<f32>) -> bool {
    return all(width < vec3<f32>(1.0 / 1024.0));
}

// A colour cut to the framebuffer's 5 bits with no dither, expanded back as
// `(c5 << 3) | (c5 >> 2)`: a flat-shaded textured draw under the PCSX-Redux
// instrument, `(t5 * c8) >> 7`.
fn psx_floor5(rgb: vec3<f32>) -> vec3<f32> {
    let c5 = floor(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 / 8.0 + 0.001);
    return (c5 * 8.0 + floor(c5 / 4.0)) / 255.0;
}

// One framebuffer write of a shaded or texture-blended draw, `rgb` an 8-bit
// value over 255. Off PSX mode (`z < 0.5`) it passes through; in PSX mode it
// is cut to 5 bits, through the dither while the draw mode's dither bit is up
// (`w`) and by plain truncation while it is down.
fn psx_write5(rgb: vec3<f32>, frag: vec2<f32>, z: f32, w: f32) -> vec3<f32> {
    if (z >= 0.5 && w < 0.5) {
        return psx_floor5(rgb);
    }
    return psx_dither(rgb, frag, w);
}

fn psx_blend_foreground_pcsx(rgb: vec3<f32>, frag: vec2<f32>) -> vec3<f32> {
    let d = psx_pcsx_dither_offset(frag);
    let m8 = floor(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 248.0 + 0.001);
    return min(floor((m8 + d) / 8.0), vec3<f32>(31.0)) / 31.0;
}

// GTE depth cue (DPCS, cop2 0x780010) - the one colour op the retail TMD
// renderers run. Blends the shaded colour toward a far term by IR0:
//     out = c + (fc - c) * ir0
// `far_rgb` is the far term in 0..1, `ir0` the blend factor in 0..1 (hardware
// 0..0x1000). ir0 = 0 is the identity - the unfogged field case, and what a
// town0c retail capture shows (baked colours leave the GTE's RGB FIFO
// byte-unchanged).
//
// A textured prim does not come through here: retail runs DPCS on the PACKET
// COLOUR before the GPU's texture blend, which is `psx_cue_colour`. What is
// left is an untextured prim, filled with the packet colour directly, so its
// far term is the far colour itself, and the palette-mode pixel.
fn psx_depth_cue(rgb: vec3<f32>, far_rgb: vec3<f32>, ir0: f32) -> vec3<f32> {
    if (ir0 <= 0.0) {
        return rgb;
    }
    return clamp(mix(rgb, far_rgb, ir0), vec3<f32>(0.0), vec3<f32>(1.0));
}

// The packet colour DPCS hands the GPU: `prim` and `far_bytes` in colour-byte
// units, the result clamped by the op's own output limit. `ir0` may run past 1
// (a bare `mtc2` load never saturates). The caller modulates the texel by this.
//
// The order is visible. The GPU's blend saturates, so a bright texel under a
// bright colour clips: retail clips what the cue has already dimmed, and a
// pixel-space cue, which blends the clipped near pixel toward the far pixel,
// clips first and then dims the flat top. `battle_tunnelc_freed_strike`'s ice
// floor (texels `(169, 190, 204)`, near colour `0xC0`) is the worked case: the
// wrong order keeps its red, loses half its contrast and greys its blue.
fn psx_cue_colour(prim: vec3<f32>, far_bytes: vec3<f32>, ir0: f32) -> vec3<f32> {
    return clamp(mix(prim, far_bytes, ir0), vec3<f32>(0.0), vec3<f32>(255.0));
}

// `psx_cue_colour` at the GTE's own precision, for a PSX-mode draw. `DPCS`
// with `sf = 1` (`cop2 0x780010`) forms `IR = (FC << 4) - (C << 4)`, adds
// `IR * IR0 >> 12` to `C << 4` with an arithmetic (flooring) shift, and the
// colour FIFO takes that over 16, floored again. So any `IR0 > 0` toward a
// darker far colour takes a whole unit off the channel: the battle backdrop,
// cued at `IR0 = 1` (`FUN_80043390`'s low-bit raise), hands the GPU `0x7F`
// for its baked `0x80` words, a full 5-bit step under the texel after the
// modulate. The continuous blend read those words as `0x80`.
fn psx_cue_colour_gte(prim: vec3<f32>, far_bytes: vec3<f32>, ir0: f32) -> vec3<f32> {
    let c = round(clamp(prim, vec3<f32>(0.0), vec3<f32>(255.0)));
    let f = round(clamp(far_bytes, vec3<f32>(0.0), vec3<f32>(255.0)));
    let w = round(max(ir0, 0.0) * 4096.0);
    let inner = floor((f - c) * 16.0 * w / 4096.0);
    return clamp(floor((c * 16.0 + inner) / 16.0), vec3<f32>(0.0), vec3<f32>(255.0));
}

// `psx_cue_colour_gte` for an untextured prim's fill, in display units:
// the colour word is the fill, so the cue's floor reaches the framebuffer
// directly. The near term is not clamped first (an enhancement grade may lift
// it past a byte), so the two hosts agree with the continuous blend's clamp.
fn psx_fill_cue_gte(rgb: vec3<f32>, far_rgb: vec3<f32>, ir0: f32) -> vec3<f32> {
    let c = floor(rgb * 255.0 + 0.5);
    let f = round(clamp(far_rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0);
    let w = round(max(ir0, 0.0) * 4096.0);
    let inner = floor((f - c) * 16.0 * w / 4096.0);
    return clamp(floor((c * 16.0 + inner) / 16.0) / 255.0, vec3<f32>(0.0), vec3<f32>(1.0));
}

// View-depth-driven IR0 - the prologue's per-render-node depth-cue pull.
//
// Retail stages the DPCS far colour + IR0 PER RENDER NODE (`+0x74` / `+0x78`,
// written by the cutscene host across the opening's narration beats), so far
// scenery (sky planes, distant spires) is pulled hard toward the gold far
// colour while near ground keeps the modulation tint almost unblended. The
// engine reproduces that depth dependence with a linear view-depth ramp:
//     ir0(z) = clamp((z - near) * inv_range, 0, 1) * max_ir0
// `ramp = (near_z, inv_range, max_ir0, enable)`; `frag_w` is the fragment
// `@builtin(position).w` = 1/clip_w, so `view_z = 1/frag_w` is the view-space
// depth the vertex projected at. `enable <= 0` falls back to the constant
// `cue_a` (the fog-op path; 0 = the unfogged identity default).
fn cue_ramp_ir0(cue_a: f32, ramp: vec4<f32>, frag_w: f32) -> f32 {
    if (ramp.w <= 0.0) {
        return cue_a;
    }
    let view_z = 1.0 / max(frag_w, 1e-8);
    return clamp((view_z - ramp.x) * ramp.y, 0.0, 1.0) * ramp.z;
}

// ---- Opt-in dynamic-lighting enhancement (NON-RETAIL) ----
//
// Retail field rendering has no light source at all (see `psx_modulate`
// above - the shading is baked into the TMD colour words). This helper is a
// deliberate opt-in enhancement layered *over* the baked shading, gated on
// `light_dir.w`: when it is zero (the default) the input colour is returned
// bit-unchanged, keeping the faithful path pixel-identical.
//
// Model (the enhanced-lighting mood, `legaia_render_kernels::scene_lighting`):
//   out = baked * min(min(ambient + (diffuse*|N.L| + pool_w*pool) * key, MAX)
//                     + point_gain, TOTAL_MAX)
//   emissive prims: out = baked * emissive_gain
//   * |N.L| - a soft directional term off the smoothed per-vertex normals
//     (the TMD-derived normals retail authors but never feeds to the GTE on
//     the field path). abs() rather than max(,0) because the corpus' prim
//     winding is mixed - the accumulated normals have no canonical side -
//     and it keeps a mostly-vertical light Y-flip invariant.
//   * pool - a soft screen-space "pool of light" centred a touch above the
//     middle of the frame, falling off toward the corners: the reference
//     look's gentle vignette-of-light over the ground.
//   * the whole gain is clamped to DYN_MAX_GAIN so nothing ever exceeds
//     ~1.3x the baked brightness (no blow-out), and the result saturates.
//
// `point_gain` is the per-scene point-light layer's additive gain (candle
// / wall-light sources with shadows - `scene_point_gain`, compiled only
// into the scene pipelines); the global term caps at DYN_MAX_GAIN and the
// combined gain at DYN_TOTAL_MAX_GAIN.
//
// Tunables (kept in lockstep with the CPU mirror `crate::dyn_light`):
const DYN_DIFFUSE: f32 = 0.55;   // weight of the orientation (|N.L|) term
const DYN_MAX_GAIN: f32 = 1.3;   // gain ceiling relative to baked colour
const DYN_TOTAL_MAX_GAIN: f32 = 1.9; // ceiling with the point-light layer added
const DYN_LAMBERT_FALLBACK: f32 = 0.6; // orientation term when no normal exists
const DYN_POOL_CENTER: vec2<f32> = vec2<f32>(0.5, 0.45); // pool centre, 0..1
const DYN_POOL_INNER: f32 = 0.15; // pool full-strength radius (screen frac)
const DYN_POOL_OUTER: f32 = 0.75; // pool fade-out radius (screen frac)
// Lit windows (`scene_lighting::LIT_WINDOWS` / `shade_window`): a prim
// tagged TSB bit 12 samples a curated window art; its glass texels (blue
// clearly above red and dominant, or near-black) blend toward a warm lamp
// colour by the mood's window glow.
const WIN_GLASS_MIN_BLUE: f32 = 0.19;
const WIN_GLASS_BLACK_MAX: f32 = 0.1;
const WIN_RGB: vec3<f32> = vec3<f32>(1.0, 0.72, 0.4);
const WIN_FLOOR: f32 = 0.6;

// 4x4 Bayer threshold in [0, 1) for the camera-occlusion fade's
// screen-door discard (see `occl_keep` in the scene-lights layer). CPU
// mirror: `crate::occlusion_fade::bayer_threshold` (kept in lockstep).
// A fragment is discarded when this threshold >= its keep probability, so
// keep = 1.0 (the identity) never discards: the largest threshold is
// 15.5/16.
fn occl_bayer(frag: vec2<f32>) -> f32 {
    var bm = array<f32, 16>(
         0.0,  8.0,  2.0, 10.0,
        12.0,  4.0, 14.0,  6.0,
         3.0, 11.0,  1.0,  9.0,
        15.0,  7.0, 13.0,  5.0,
    );
    let xi = u32(frag.x) & 3u;
    let yi = u32(frag.y) & 3u;
    return (bm[yi * 4u + xi] + 0.5) / 16.0;
}

// The depth cue's far term under the enhancement: the GTE DPCS pulls a
// distant fragment toward a far colour, and a bright far colour (the outdoor
// battle grid's near-white) would otherwise ignore the mood entirely and keep
// a night stage's floor lit like noon. The far term takes the mood's flat
// gain (ambient + half the key, capped) - the light a surface with no
// orientation gets. Identity while the enhancement is off. CPU mirror:
// `scene_lighting::far_gain`.
fn dyn_far(far_rgb: vec3<f32>, light_dir: vec4<f32>, light_color: vec4<f32>) -> vec3<f32> {
    if (light_dir.w < 0.5) {
        return far_rgb;
    }
    let amb = mood_ambient();
    let g = min(amb.rgb + 0.5 * DYN_DIFFUSE * light_color.xyz, vec3<f32>(DYN_MAX_GAIN));
    return clamp(far_rgb * g, vec3<f32>(0.0), vec3<f32>(1.0));
}

// Lit windows (NON-RETAIL, part of enhanced lighting): a window prim's
// glass texel turns toward lamp light by the mood's window glow
// (`mood_window`). `texel` is the raw decoded texel, `lit` the shaded
// colour. Identity while the enhancement is off, the glow is zero, the prim
// is not a window, or the texel is not glass. CPU mirror:
// `scene_lighting::shade_window`.
fn dyn_window(lit: vec3<f32>, texel: vec3<f32>, light_dir: vec4<f32>, window: bool) -> vec3<f32> {
    let glow = mood_window();
    if (light_dir.w < 0.5 || !window || glow <= 0.0) {
        return lit;
    }
    let blue = texel.b - texel.r >= WIN_GLASS_MIN_BLUE && texel.b >= texel.g;
    let black = max(texel.r, max(texel.g, texel.b)) <= WIN_GLASS_BLACK_MAX;
    if (!blue && !black) {
        return lit;
    }
    let pane = WIN_RGB * (WIN_FLOOR + (1.0 - WIN_FLOOR) * texel.b);
    return clamp(mix(lit, pane, clamp(glow, 0.0, 1.0)), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn dyn_light(
    rgb: vec3<f32>,
    vert_normal: vec3<f32>,
    geo_normal: vec3<f32>,
    frag_px: vec2<f32>,
    viewport: vec2<f32>,
    light_dir: vec4<f32>,
    light_color: vec4<f32>,
    point_gain: vec3<f32>,
    emissive: bool,
) -> vec3<f32> {
    if (light_dir.w < 0.5) {
        return rgb;
    }
    // The mood's ambient floor (rgb) + emissive gain (w): the scene
    // pipelines read the per-frame lights block, the single-mesh pipelines
    // a daylight constant (see `mood_ambient` in the scene-lights layer).
    let amb = mood_ambient();
    // Emissive prims (lamps, glow sheets, the Genesis Tree - TSB / blend
    // bit 13, tagged by `scene_lighting::tag_emissive_*`) ignore the mood
    // and the point lights: the emissive gain is their light. A point light
    // sits inside the prims it was derived from, so adding it would light
    // the glow with itself.
    if (emissive) {
        return clamp(rgb * amb.w, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    // Orientation term. Prefer the smoothed per-vertex normal (continuous
    // shading across connected surfaces); fall back to the screen-space
    // geometric normal for zero entries (singleton normal bins, and the
    // untextured colour-mesh path which carries no normals at all).
    var lambert = DYN_LAMBERT_FALLBACK;
    var n = vert_normal;
    if (dot(n, n) < 1e-8) {
        n = geo_normal;
    }
    let n_len = length(n);
    if (n_len > 1e-6) {
        lambert = abs(dot(n / n_len, normalize(light_dir.xyz)));
    }
    // Soft screen-space light pool, weighted by the mood (`light_color.w`).
    var pool = 0.0;
    if (viewport.x > 0.0 && viewport.y > 0.0) {
        let d = distance(frag_px / viewport, DYN_POOL_CENTER);
        pool = 1.0 - smoothstep(DYN_POOL_INNER, DYN_POOL_OUTER, d);
    }
    let base = amb.rgb + (DYN_DIFFUSE * lambert + light_color.w * pool) * light_color.xyz;
    let gain = min(min(base, vec3<f32>(DYN_MAX_GAIN)) + point_gain, vec3<f32>(DYN_TOTAL_MAX_GAIN));
    return clamp(rgb * gain, vec3<f32>(0.0), vec3<f32>(1.0));
}
"#;

/// The GPU's 5-bit semi-transparency arithmetic as the foreground term a
/// blend-pass fragment hands its fixed-function blend state
/// (`crate::psx_blend`, "The GPU's 5-bit arithmetic"). Every shader with a
/// blend pass is composed with it: the VRAM-mesh and colour-mesh shaders
/// through [`compose_psx_shader`] / [`compose_scene_lit_shader`], the screen
/// overlay and the text shader on their own. The CPU twins are
/// `psx_blend::gpu_term` and `psx_blend::pcsx_dithered_term`.
pub(crate) const PSX_BLEND_WGSL: &str = r#"
// Off PSX mode the foreground's factor (`psx_blend::src_shader_scale`): the
// blend state adds it at one over the background's own factor.
fn psx_blend_scale(mode: u32) -> f32 {
    if mode == 0u {
        return 0.5;
    }
    if mode == 3u {
        return 0.25;
    }
    return 1.0;
}

// The console's term for a 5-bit foreground `f5` (`psx_blend::gpu_term`):
// mode 0 writes half a bin per step over the background's `K * B`, modes 1
// and 2 a bin per step, mode 3 a bin per `F >> 2`. In 0..1 target units.
fn psx_blend_term_gpu(f5: vec3<f32>, mode: u32) -> vec3<f32> {
    let f = clamp(f5, vec3<f32>(0.0), vec3<f32>(31.0));
    if mode == 0u {
        return f * (4.0 / 255.0);
    }
    if mode == 3u {
        return floor(f / 4.0) * (8.0 / 255.0);
    }
    return f * (8.0 / 255.0);
}

// The PCSX-Redux software GPU's term for an 8-bit foreground `m8` that it
// blends before its dither (`getShadeTransColDither`,
// `getTextureTransColShadeXDither`): `d` is its offset `0..7` at the pixel
// (`7 - s_dithertable`). Twin of `psx_blend::pcsx_dithered_term`. The
// foreground is the raw modulate, up to `(31 * 255) >> 4 = 494`: that
// emulator saturates only the sum (`psx_blend::PCSX_MODULATE_MAX`).
fn psx_blend_term_pcsx_dithered(m8: vec3<f32>, d: f32, mode: u32) -> vec3<f32> {
    let m = floor(clamp(m8, vec3<f32>(0.0), vec3<f32>(494.0)) + 0.001);
    if mode == 0u {
        return 4.0 * floor((floor(m / 2.0) + d) / 4.0) / 255.0;
    }
    if mode == 2u {
        return 8.0 * floor(max(m - d + 7.0, vec3<f32>(0.0)) / 8.0) / 255.0;
    }
    if mode == 3u {
        return 8.0 * floor((floor(m / 4.0) + d) / 8.0) / 255.0;
    }
    return 8.0 * floor((m + d) / 8.0) / 255.0;
}

// One cell of a 4x4 dither matrix packed four bits a cell, the first cell
// lowest: `table.x` the upper two rows, `table.y` the lower. Shifts and not an
// `array`: with two such arrays in a stage an Adreno 830's compiler reads the
// other one's cells, so PSX mode came out on the emulator's offsets there, half
// a 5-bit step too bright.
fn psx_dither_cell(table: vec2<u32>, frag: vec2<f32>) -> f32 {
    let row = u32(frag.y) & 3u;
    let word = select(table.x, table.y, row >= 2u);
    return f32((word >> (((row & 1u) * 4u + (u32(frag.x) & 3u)) * 4u)) & 15u);
}

// The GPU's own offset at a fragment: `{-4,0,-3,1, 2,-2,3,-1, -3,1,-4,0,
// 3,-1,2,-2}`, held four up.
fn psx_gpu_dither_offset(frag: vec2<f32>) -> f32 {
    return psx_dither_cell(vec2<u32>(0x37265140u, 0x26374051u), frag) - 4.0;
}

// That emulator's offset at a fragment: its `applyDither` rounds a channel's
// low three bits up past `{7,0,6,1, 2,5,3,4, 1,6,0,7, 4,3,5,2}`, which is
// adding `7 - coeff` and flooring.
fn psx_pcsx_dither_offset(frag: vec2<f32>) -> f32 {
    return psx_dither_cell(vec2<u32>(0x34256170u, 0x52430716u), frag);
}

// A colour's 5-bit channel as the framebuffer holds it: every PSX-mode write
// keeps a 5-bit value `c5` inside `8 * c5 ..= 8 * c5 + 7`.
fn psx_bin5(rgb: vec3<f32>) -> vec3<f32> {
    return min(floor(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 / 8.0 + 0.001), vec3<f32>(31.0));
}
"#;

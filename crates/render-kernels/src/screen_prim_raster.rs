//! A CPU rasteriser for a [`ScreenPrim`] list - the GPU screen-primitive
//! pass's twin for a surface that has no GPU pass: a 2D canvas.
//!
//! It runs the same per-pixel rules both hosts' screen-prim shaders run
//! (`screen_overlay_shader_src` in `engine-render`, `FS_SCREEN_PRIM` on the
//! play page): the [`order_primitives`] ordering-table walk, two triangles
//! per quad (`v0 v1 v2` + `v1 v2 v3`), affine UV and colour interpolation,
//! the VRAM texel fetch through the texpage's colour depth and the CLUT, a
//! `0x0000` texel discarded, the 5-bit [`psx_texture_blend`] modulation, and
//! the four ABR equations applied to a semi-transparent prim's pixels - every
//! pixel of an untextured one, only the STP-set texels of a textured one (an
//! STP-clear texel draws opaque, as on the GPU). It is a presentation path for a page, not a parity oracle for the
//! GPU: edge coverage is pixel-centre sampling rather than the PSX fill rule.

use crate::screen_prim::{
    PSX_DISPLAY_H, PSX_DISPLAY_W, ScreenPrim, order_primitives, psx_texture_blend,
};

/// VRAM width in 16-bit words.
const VRAM_W: usize = 1024;
/// VRAM height in rows.
const VRAM_H: usize = 512;

fn vram_word(vram: &[u16], x: usize, y: usize) -> u16 {
    vram.get((y % VRAM_H) * VRAM_W + (x % VRAM_W))
        .copied()
        .unwrap_or(0)
}

/// The texel word at `(u, v)` through `tsb`'s page and depth and `cba`'s
/// CLUT - the shaders' `fetch_vram_word`.
fn fetch(vram: &[u16], u: f32, v: f32, cba: u16, tsb: u16) -> u16 {
    let u_pix = (u.max(0.0) as u32 & 255) as usize;
    let v_pix = (v.max(0.0) as u32 & 255) as usize;
    let page_x = (tsb as usize & 15) * 64;
    let page_y = ((tsb as usize >> 4) & 1) * 256;
    let clut_x = (cba as usize & 63) * 16;
    let clut_y = (cba as usize >> 6) & 511;
    match (tsb >> 7) & 3 {
        0 => {
            let word = vram_word(vram, page_x + (u_pix >> 2), page_y + v_pix);
            let idx = (word >> ((u_pix & 3) * 4)) & 15;
            vram_word(vram, clut_x + idx as usize, clut_y)
        }
        1 => {
            let word = vram_word(vram, page_x + (u_pix >> 1), page_y + v_pix);
            let idx = (word >> ((u_pix & 1) * 8)) & 255;
            vram_word(vram, clut_x + idx as usize, clut_y)
        }
        _ => vram_word(vram, page_x + u_pix, page_y + v_pix),
    }
}

/// One corner as the rasteriser reads it: target-space position, texel
/// coordinates and an 8-bit-per-channel colour (`0x80` = neutral for a
/// textured quad).
#[derive(Clone, Copy)]
struct Corner {
    x: f32,
    y: f32,
    u: f32,
    v: f32,
    c: [f32; 3],
}

/// Whether a pixel whose barycentric weight `w` against the edge `e` is zero
/// is drawn: only on a top edge (horizontal, the triangle below it) or a left
/// edge (the triangle to its right), the top-left rule. `area` is the
/// triangle's signed doubled area, whose sign fixes the winding.
fn owns_edge(w: f32, e: [Corner; 2], area: f32) -> bool {
    if w > 1e-6 {
        return true;
    }
    let (dx, dy) = (e[1].x - e[0].x, e[1].y - e[0].y);
    // Orient the edge as if the triangle were wound clockwise on screen.
    let (dx, dy) = if area < 0.0 { (-dx, -dy) } else { (dx, dy) };
    (dy == 0.0 && dx < 0.0) || dy > 0.0
}

fn blend(back: f32, front: f32, abr: u8) -> f32 {
    match abr & 3 {
        0 => 0.5 * back + 0.5 * front,
        1 => back + front,
        2 => back - front,
        _ => back + 0.25 * front,
    }
    .clamp(0.0, 1.0)
}

/// Rasterise `prims` (authored in the 320x240 display space) onto a
/// `w x h` RGBA8 surface cleared to black, sampling textures out of `vram`
/// (1024x512 BGR555 words).
pub fn rasterize_rgba(prims: &[ScreenPrim], vram: &[u16], w: u32, h: u32) -> Vec<u8> {
    rasterize(prims, vram, w, h, false)
}

/// [`rasterize_rgba`] for an **overlay**: a pixel no primitive drew comes back
/// fully transparent instead of black, so a page can composite the list over
/// a frame it drew itself (the minigames page's fishing HUD over its pond).
/// A drawn pixel is opaque; a blended primitive is blended against black,
/// which is exact for the additive (ABR 1) sprites and an approximation for
/// the other rates.
pub fn rasterize_rgba_overlay(prims: &[ScreenPrim], vram: &[u16], w: u32, h: u32) -> Vec<u8> {
    rasterize(prims, vram, w, h, true)
}

/// [`rasterize_rgba`] onto a frame that is already there: `display` is a
/// `w x h` 15-bpp image (BGR555 words, the display space the primitives are
/// authored in) the list draws over, blending each semi-transparent pixel
/// against what the image holds, and every stored pixel is written back at
/// the 5-bit channel depth a PSX framebuffer keeps. The CPU model of a display
/// buffer a style draws into without clearing it (the battle intro's particle
/// fields).
pub fn rasterize_onto_15bpp(
    prims: &[ScreenPrim],
    vram: &[u16],
    display: &mut [u16],
    w: u32,
    h: u32,
) {
    let (wu, hu) = (w as usize, h as usize);
    if display.len() < wu * hu {
        return;
    }
    let mut px: Vec<[f32; 3]> = display[..wu * hu]
        .iter()
        .map(|&p| [p & 31, (p >> 5) & 31, (p >> 10) & 31].map(|c| f32::from(c) / 31.0))
        .collect();
    let mut covered = vec![false; wu * hu];
    raster_into(prims, vram, wu, hu, &mut px, &mut covered);
    for ((d, p), &hit) in display.iter_mut().zip(px.iter()).zip(covered.iter()) {
        if !hit {
            continue;
        }
        let c = p.map(|v| (v * 31.0).round().clamp(0.0, 31.0) as u16);
        *d = (*d & 0x8000) | c[0] | (c[1] << 5) | (c[2] << 10);
    }
}

/// [`rasterize_rgba`] for primitives authored in a display of their own
/// size, `w x h` (the boot logo pass's 640x480): one display pixel a
/// surface pixel. An opaque Gouraud textured quad is walked as the
/// PCSX-Redux capture rule walks it ([`pcsx_gouraud_textured_quad`]): its
/// spans, its fixed-point gradients and the 8-bit modulate `(t5 * c8) >> 4`
/// through that emulator's ordered dither down to 5 bits - the native
/// screen-prim shader's `z = 3` path - so the page's logo stage reads as the
/// window's.
pub fn rasterize_rgba_native(prims: &[ScreenPrim], vram: &[u16], w: u32, h: u32) -> Vec<u8> {
    let (wu, hu) = (w as usize, h as usize);
    let mut px = vec![[0.0f32; 3]; wu * hu];
    let mut covered = vec![false; wu * hu];
    raster_into_scaled(prims, vram, wu, hu, (1.0, 1.0, true), &mut px, &mut covered);
    // Each channel is a 5-bit framebuffer value, read back as a display
    // reads it: `(c5 << 3) | (c5 >> 2)`.
    let mut out = Vec::with_capacity(wu * hu * 4);
    for p in &px {
        out.extend(p.map(|v| {
            let c5 = (v * 31.0).round().clamp(0.0, 31.0) as u8;
            (c5 << 3) | (c5 >> 2)
        }));
        out.push(0xFF);
    }
    out
}

fn rasterize(prims: &[ScreenPrim], vram: &[u16], w: u32, h: u32, overlay: bool) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let mut px = vec![[0.0f32; 3]; w * h];
    let mut covered = vec![false; w * h];
    raster_into(prims, vram, w, h, &mut px, &mut covered);
    let mut out = Vec::with_capacity(w * h * 4);
    for (p, &hit) in px.iter().zip(covered.iter()) {
        out.extend(p.map(|v| (v * 255.0).round() as u8));
        out.push(if overlay && !hit { 0 } else { 0xFF });
    }
    out
}

/// An opaque Gouraud textured quad as PCSX-Redux's software GPU draws it at
/// one display pixel a surface pixel - the CPU twin of the native
/// screen-primitive shader under the capture rule (`gpu_fragment` with
/// `z = 3`, `PSX_INTERP_WGSL`). A row covers what that emulator's span covers,
/// the console's test at the point `(x + 1 - 1/256, y)` with the top-left
/// rule (`psx_native_centre_rule`); the half the point falls in
/// (`prim_tri_at`) carries the texel and the colour, each stepped down its
/// left edge in 16.16 and across the row by the half's one gradient
/// (`pcsx_interp`); the texel is modulated `(t5 * c8) >> 4` and dithered to
/// 5 bits.
fn pcsx_gouraud_textured_quad(
    q: &crate::screen_prim::ScreenQuad,
    vram: &[u16],
    w: usize,
    h: usize,
    px: &mut [[f32; 3]],
    covered: &mut [bool],
) {
    let xs: [i32; 4] = core::array::from_fn(|k| i32::from(q.xy[k].0));
    let ys: [i32; 4] = core::array::from_fn(|k| i32::from(q.xy[k].1));
    let cs = q.gouraud.unwrap_or([q.color; 4]);
    let chan = |sh: u32| -> [i32; 4] { core::array::from_fn(|k| ((cs[k] >> sh) & 0xFF) as i32) };
    let (rs, gs, bs) = (chan(16), chan(8), chan(0));
    let us: [i32; 4] = core::array::from_fn(|k| i32::from(q.uv[k].0));
    let vs: [i32; 4] = core::array::from_fn(|k| i32::from(q.uv[k].1));
    let tris = [[0usize, 1, 2], [1, 2, 3]];
    let pick = |v: &[i32; 4], t: [usize; 3]| [v[t[0]], v[t[1]], v[t[2]]];
    let (x0, x1) = (
        *xs.iter().min().unwrap_or(&0),
        *xs.iter().max().unwrap_or(&0),
    );
    let (y0, y1) = (
        *ys.iter().min().unwrap_or(&0),
        *ys.iter().max().unwrap_or(&0),
    );
    const EPS: f64 = 1.0 / 256.0;
    for y in y0.max(0)..y1.min(h as i32) {
        for x in x0.max(0)..x1.min(w as i32) {
            let host = (f64::from(x) + 1.0 - EPS, f64::from(y));
            if !tris
                .iter()
                .any(|&t| tri_covers_top_left(pick(&xs, t), pick(&ys, t), host))
            {
                continue;
            }
            let t = tris[usize::from(second_half_at(&xs, &ys, host))];
            let (tx, ty) = (pick(&xs, t), pick(&ys, t));
            let at = |v: &[i32; 4]| pcsx_interp(tx, ty, pick(v, t), (x, y));
            let word = fetch(
                vram,
                (at(&us) & 255) as f32,
                (at(&vs) & 255) as f32,
                q.clut,
                q.tpage,
            );
            if word == 0 {
                continue;
            }
            let d = PCSX_DITHER[((y & 3) * 4 + (x & 3)) as usize];
            let c8 = [at(&rs), at(&gs), at(&bs)].map(|c| c.clamp(0, 255) as u32);
            let t5 = [word & 31, (word >> 5) & 31, (word >> 10) & 31];
            let i = y as usize * w + x as usize;
            px[i] = core::array::from_fn(|k| {
                let m8 = ((u32::from(t5[k]) * c8[k]) >> 4).min(494);
                ((m8 + d) >> 3).min(31) as f32 / 31.0
            });
            covered[i] = true;
        }
    }
}

/// Whether `p` lies in the triangle under the top-left rule.
fn tri_covers_top_left(tx: [i32; 3], ty: [i32; 3], p: (f64, f64)) -> bool {
    let v: [(f64, f64); 3] = core::array::from_fn(|k| (f64::from(tx[k]), f64::from(ty[k])));
    let area = (v[1].0 - v[0].0) * (v[2].1 - v[0].1) - (v[2].0 - v[0].0) * (v[1].1 - v[0].1);
    if area == 0.0 {
        return false;
    }
    (0..3).all(|k| {
        let (a, b, c) = (v[k], v[(k + 1) % 3], v[(k + 2) % 3]);
        let e = |q: (f64, f64)| (b.0 - a.0) * (q.1 - a.1) - (b.1 - a.1) * (q.0 - a.0);
        let (here, inner) = (e(p), e(c));
        if here * inner > 0.0 {
            return true;
        }
        if here != 0.0 {
            return false;
        }
        // On the edge: a top edge (the interior below it) or a left one
        // (the interior right of it) draws it.
        if a.1 == b.1 {
            c.1 > a.1
        } else {
            let edge_x = a.0 + (b.0 - a.0) * (c.1 - a.1) / (b.1 - a.1);
            c.0 > edge_x
        }
    })
}

/// `prim_tri_at`: whether `host` falls in a quad's second half `(v1, v2,
/// v3)` - on the other side of the shared edge from `v0`, or the first half
/// has no area.
fn second_half_at(xs: &[i32; 4], ys: &[i32; 4], host: (f64, f64)) -> bool {
    let f = |k: usize| (f64::from(xs[k]), f64::from(ys[k]));
    let (v0, v1, v2, v3) = (f(0), f(1), f(2), f(3));
    let e = (v2.0 - v1.0, v2.1 - v1.1);
    let cross = |q: (f64, f64)| e.0 * (q.1 - v1.1) - e.1 * (q.0 - v1.0);
    let (here, apex, far) = (cross(host), cross(v0), cross(v3));
    here * apex < 0.0 || (apex == 0.0 && far != 0.0)
}

/// `(n << 10) / d` truncated toward zero, the numerator past 32 bits
/// (`shl10_div`).
fn shl10_div(n: i32, d: i32) -> i32 {
    ((i64::from(n) << 10) / i64::from(d)) as i32
}

/// PCSX-Redux's software GPU's value of a varying at pixel `p` of a
/// triangle (`pcsx_interp` in the native shaders, `src/gpu/soft/soft.cc`'s
/// `setupSections*3` and row loops): the left edge carries it down the rows
/// in 16.16, and each row steps it by the triangle's one `x` gradient from
/// the pixel `left >> 16`.
fn pcsx_interp(tx: [i32; 3], ty: [i32; 3], a: [i32; 3], p: (i32, i32)) -> i32 {
    let mut v = [
        (tx[0], ty[0], a[0]),
        (tx[1], ty[1], a[1]),
        (tx[2], ty[2], a[2]),
    ];
    if v[0].1 > v[1].1 {
        v.swap(0, 1);
    }
    if v[0].1 > v[2].1 {
        v.swap(0, 2);
    }
    if v[1].1 > v[2].1 {
        v.swap(1, 2);
    }
    let height = v[2].1 - v[0].1;
    if height == 0 {
        return a[0];
    }
    let temp = ((v[1].1 - v[0].1) << 16).wrapping_div(height);
    let mut longest = temp
        .wrapping_mul(v[2].0 - v[0].0)
        .wrapping_add((v[0].0 - v[1].0) << 16);
    let (mut top, mut bottom) = (v[0], v[2]);
    if longest < 0 {
        longest = longest.min(-0x1000);
    } else {
        longest = longest.max(0x1000);
        if p.1 < v[1].1 {
            bottom = v[1];
        } else {
            top = v[1];
        }
    }
    let hh = (bottom.1 - top.1).max(1);
    let row = p.1 - top.1;
    let left = (top.0 << 16).wrapping_add((((bottom.0 - top.0) << 16) / hh).wrapping_mul(row));
    let start = (top.2 << 16).wrapping_add((((bottom.2 - top.2) << 16) / hh).wrapping_mul(row));
    let step = shl10_div(
        temp.wrapping_mul((v[2].2 - v[0].2) << 6)
            .wrapping_add((v[0].2 - v[1].2) << 22),
        longest,
    );
    let column = p.0 - (left >> 16);
    start.wrapping_add(step.wrapping_mul(column)) >> 16
}

/// The console's value of a varying at pixel `p` of a triangle (`gpu_interp`
/// in the native shaders): both gradients in q12, truncated, stepped from the
/// corner the GPU starts at off that corner's value plus one half.
fn gpu_interp(tx: [i32; 3], ty: [i32; 3], a: [i32; 3], p: (i32, i32)) -> i32 {
    let den = (tx[1] - tx[0]) * (ty[2] - ty[1]) - (tx[2] - tx[1]) * (ty[1] - ty[0]);
    let k = if tx[1] <= tx[0] {
        1 + usize::from(tx[2] <= tx[1])
    } else if tx[2] < tx[0] {
        2
    } else {
        0
    };
    if den == 0 {
        return a[k];
    }
    let gx = ((a[1] - a[0]) * (ty[2] - ty[1]) - (a[2] - a[1]) * (ty[1] - ty[0])) * 4096 / den;
    let gy = ((tx[1] - tx[0]) * (a[2] - a[1]) - (tx[2] - tx[1]) * (a[1] - a[0])) * 4096 / den;
    (a[k] * 4096 + 2048 + gx * (p.0 - tx[k]) + gy * (p.1 - ty[k])) >> 12
}

/// The corner values `a` at pixel `p` of an upright quad (corners in packet
/// order), on the triangle that draws the pixel: PCSX-Redux's walk with
/// `pcsx`, the console's interpolator without. For a host that draws a scaled
/// `POLY_GT4` as sprites and has to know each pixel's texel itself.
pub fn upright_quad_values<const N: usize>(
    xy: [(i32, i32); 4],
    a: [[i32; 4]; N],
    p: (i32, i32),
    pcsx: bool,
) -> [i32; N] {
    let (w, h) = (xy[3].0 - xy[0].0, xy[3].1 - xy[0].1);
    // Where the shared edge crosses the row: the console gives a pixel on it to
    // the half on its right, and that emulator's span opens on its whole part.
    let run = w * (h - (p.1 - xy[0].1));
    let first = xy[0].0
        + if pcsx {
            run / h.max(1)
        } else {
            (run + h - 1) / h.max(1)
        };
    let t = usize::from(p.0 >= first);
    let tx = core::array::from_fn(|k| xy[t + k].0);
    let ty = core::array::from_fn(|k| xy[t + k].1);
    a.map(|v| {
        let c = core::array::from_fn(|k| v[t + k]);
        if pcsx {
            pcsx_interp(tx, ty, c, p)
        } else {
            gpu_interp(tx, ty, c, p)
        }
    })
}

/// PCSX-Redux's ordered-dither offsets by `(y & 3) * 4 + (x & 3)`
/// (`psx_pcsx_dither_offset` in the native shaders).
const PCSX_DITHER: [u32; 16] = [0, 7, 1, 6, 5, 2, 4, 3, 6, 1, 7, 0, 3, 4, 2, 5];

fn raster_into(
    prims: &[ScreenPrim],
    vram: &[u16],
    w: usize,
    h: usize,
    px: &mut [[f32; 3]],
    covered: &mut [bool],
) {
    let scale = (
        w as f32 / PSX_DISPLAY_W as f32,
        h as f32 / PSX_DISPLAY_H as f32,
        false,
    );
    raster_into_scaled(prims, vram, w, h, scale, px, covered);
}

fn raster_into_scaled(
    prims: &[ScreenPrim],
    vram: &[u16],
    w: usize,
    h: usize,
    (sx, sy, pcsx_dither): (f32, f32, bool),
    px: &mut [[f32; 3]],
    covered: &mut [bool],
) {
    for i in order_primitives(prims) {
        if pcsx_dither
            && (sx, sy) == (1.0, 1.0)
            && let ScreenPrim::Textured(q) = &prims[i]
            && q.gouraud.is_some()
            && !q.semi_transparent
        {
            pcsx_gouraud_textured_quad(q, vram, w, h, px, covered);
            continue;
        }
        let shaded = matches!(&prims[i], ScreenPrim::Textured(q) if q.gouraud.is_some());
        let (corners, textured, cba, tsb, semi, abr) = match &prims[i] {
            ScreenPrim::Textured(q) => {
                let col = |c: u32| {
                    [
                        ((c >> 16) & 0xFF) as f32,
                        ((c >> 8) & 0xFF) as f32,
                        (c & 0xFF) as f32,
                    ]
                };
                let cs = q.gouraud.unwrap_or([q.color; 4]);
                let corners: [Corner; 4] = core::array::from_fn(|k| Corner {
                    x: q.xy[k].0 as f32 * sx,
                    y: q.xy[k].1 as f32 * sy,
                    u: q.uv[k].0 as f32,
                    v: q.uv[k].1 as f32,
                    c: col(cs[k]),
                });
                (
                    corners,
                    true,
                    q.clut,
                    q.tpage,
                    q.semi_transparent,
                    q.abr_mode(),
                )
            }
            ScreenPrim::Flat(q) => {
                let cs = q.gouraud.unwrap_or([q.color; 4]);
                let corners: [Corner; 4] = core::array::from_fn(|k| Corner {
                    x: q.xy[k].0 as f32 * sx,
                    y: q.xy[k].1 as f32 * sy,
                    u: 0.0,
                    v: 0.0,
                    c: [cs[k][0] as f32, cs[k][1] as f32, cs[k][2] as f32],
                });
                (corners, false, 0, 0, q.semi_transparent, q.abr_mode & 3)
            }
        };
        for tri in [[0usize, 1, 2], [1, 2, 3]] {
            let [a, b, c] = tri.map(|k| corners[k]);
            let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
            if area.abs() < 1e-6 {
                continue;
            }
            let x0 = a.x.min(b.x).min(c.x).floor().max(0.0) as usize;
            let x1 = (a.x.max(b.x).max(c.x).ceil() as usize).min(w);
            let y0 = a.y.min(b.y).min(c.y).floor().max(0.0) as usize;
            let y1 = (a.y.max(b.y).max(c.y).ceil() as usize).min(h);
            for y in y0..y1 {
                for x in x0..x1 {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let wa = ((b.x - fx) * (c.y - fy) - (c.x - fx) * (b.y - fy)) / area;
                    let wb = ((c.x - fx) * (a.y - fy) - (a.x - fx) * (c.y - fy)) / area;
                    let wc = 1.0 - wa - wb;
                    if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                        continue;
                    }
                    // A pixel centre on an edge belongs to one triangle only:
                    // the GPU's fill rule draws a primitive's top and left
                    // edges and leaves its bottom and right ones to the
                    // neighbour, so a quad's diagonal and the edge two quads
                    // share are drawn once - an additive fan would
                    // otherwise double every seam.
                    if !owns_edge(wa, [b, c], area)
                        || !owns_edge(wb, [c, a], area)
                        || !owns_edge(wc, [a, b], area)
                    {
                        continue;
                    }
                    let lerp = |p: f32, q: f32, r: f32| wa * p + wb * q + wc * r;
                    let col: [f32; 3] = core::array::from_fn(|k| lerp(a.c[k], b.c[k], c.c[k]));
                    // Whether this pixel blends: an untextured semi prim
                    // blends every pixel, a textured one only the texels
                    // whose STP bit (15) is set - an STP-clear texel draws
                    // opaque inside a semi-transparent prim.
                    let mut blends = semi;
                    let front = if textured {
                        let word = fetch(vram, lerp(a.u, b.u, c.u), lerp(a.v, b.v, c.v), cba, tsb);
                        if word == 0 {
                            continue;
                        }
                        blends = semi && word & 0x8000 != 0;
                        let t5 = [word & 31, (word >> 5) & 31, (word >> 10) & 31];
                        let d = PCSX_DITHER[(y & 3) * 4 + (x & 3)];
                        core::array::from_fn(|k| {
                            let c8 = col[k].round().clamp(0.0, 255.0) as u8;
                            if pcsx_dither && shaded && !blends {
                                let m8 = ((u32::from(t5[k]) * u32::from(c8)) >> 4).min(494);
                                ((m8 + d) >> 3).min(31) as f32 / 31.0
                            } else {
                                psx_texture_blend(t5[k] as u8, c8) as f32 / 31.0
                            }
                        })
                    } else {
                        col.map(|v| (v / 255.0).clamp(0.0, 1.0))
                    };
                    covered[y * w + x] = true;
                    let dst = &mut px[y * w + x];
                    *dst = if blends {
                        core::array::from_fn(|k| blend(dst[k], front[k], abr))
                    } else {
                        front
                    };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen_prim::{FlatQuad, ScreenQuad};

    #[test]
    fn a_flat_quad_fills_its_rect_and_a_nearer_one_draws_over_it() {
        let quad = |x0: i16, x1: i16, rgb: [u8; 3], ot: u32| {
            ScreenPrim::Flat(FlatQuad {
                xy: [(x0, 0), (x1, 0), (x0, 10), (x1, 10)],
                color: [rgb[0], rgb[1], rgb[2], 255],
                gouraud: None,
                semi_transparent: false,
                abr_mode: 0,
                ot_index: ot,
                depth: None,
            })
        };
        let vram = vec![0u16; VRAM_W * VRAM_H];
        let img = rasterize_rgba(
            &[quad(0, 20, [255, 0, 0], 1), quad(10, 30, [0, 0, 255], 9)],
            &vram,
            320,
            240,
        );
        let at = |x: usize, y: usize| &img[(y * 320 + x) * 4..(y * 320 + x) * 4 + 3];
        assert_eq!(at(5, 5), &[255, 0, 0]);
        // Overlap: bucket 1 is nearer than bucket 9, so red wins.
        assert_eq!(at(15, 5), &[255, 0, 0]);
        assert_eq!(at(25, 5), &[0, 0, 255]);
        assert_eq!(at(35, 5), &[0, 0, 0]);
    }

    /// The display-model raster draws over what the frame holds: an additive
    /// (ABR 1) quad adds to it, frame after frame, and a pixel no primitive
    /// reaches keeps its value.
    #[test]
    fn an_additive_quad_accumulates_on_the_frame_it_draws_over() {
        let vram = vec![0u16; VRAM_W * VRAM_H];
        let add = ScreenPrim::Flat(FlatQuad {
            xy: [(0, 0), (2, 0), (0, 1), (2, 1)],
            color: [64, 0, 0, 255],
            gouraud: None,
            semi_transparent: true,
            abr_mode: 1,
            ot_index: 0,
            depth: None,
        });
        let mut display = vec![0x0004u16; 320 * 240];
        rasterize_onto_15bpp(std::slice::from_ref(&add), &vram, &mut display, 320, 240);
        let once = display[0] & 31;
        rasterize_onto_15bpp(std::slice::from_ref(&add), &vram, &mut display, 320, 240);
        assert!(
            once > 4 && display[0] & 31 > once,
            "{once} then {}",
            display[0] & 31
        );
        assert_eq!(display[5], 0x0004, "an undrawn pixel keeps the frame");
    }

    /// An additive quad's diagonal and the edge a fan's neighbours share
    /// are drawn once (the top-left rule): every pixel of two adjacent
    /// squares, split along their diagonals, takes one layer.
    #[test]
    fn an_additive_fan_adds_each_pixel_once() {
        let vram = vec![0u16; VRAM_W * VRAM_H];
        let quad = |x0: i16| {
            ScreenPrim::Flat(FlatQuad {
                xy: [(x0, 0), (x0 + 8, 0), (x0, 8), (x0 + 8, 8)],
                color: [64, 0, 0, 255],
                gouraud: None,
                semi_transparent: true,
                abr_mode: 1,
                ot_index: 0,
                depth: None,
            })
        };
        // A slanted pair sharing the edge (8,0)-(12,8) as well.
        let slant = [
            ScreenPrim::Flat(FlatQuad {
                xy: [(20, 0), (28, 0), (20, 8), (32, 8)],
                color: [64, 0, 0, 255],
                gouraud: None,
                semi_transparent: true,
                abr_mode: 1,
                ot_index: 0,
                depth: None,
            }),
            ScreenPrim::Flat(FlatQuad {
                xy: [(28, 0), (36, 0), (32, 8), (40, 8)],
                color: [64, 0, 0, 255],
                gouraud: None,
                semi_transparent: true,
                abr_mode: 1,
                ot_index: 0,
                depth: None,
            }),
        ];
        let mut prims = vec![quad(0), quad(8)];
        prims.extend(slant);
        let mut display = vec![0u16; 320 * 240];
        rasterize_onto_15bpp(&prims, &vram, &mut display, 320, 240);
        let one = (64.0f32 / 255.0 * 31.0).round() as u16;
        for y in 0..8 {
            for x in (0..16).chain(20..40) {
                let p = display[y * 320 + x] & 31;
                assert!(p == one || (x >= 20 && p == 0), "({x},{y}) took {p}");
            }
        }
    }

    #[test]
    fn a_textured_quad_samples_its_clut_and_drops_zero_texels() {
        let mut vram = vec![0u16; VRAM_W * VRAM_H];
        // 15bpp page at (0, 0): texel (0,0) white, texel (1,0) transparent.
        vram[0] = 0x7FFF;
        let q = ScreenPrim::Textured(ScreenQuad {
            xy: [(0, 0), (2, 0), (0, 1), (2, 1)],
            uv: [(0, 0), (2, 0), (0, 1), (2, 1)],
            clut: 0,
            tpage: 2 << 7,
            color: 0x0080_8080,
            gouraud: None,
            semi_transparent: false,
            ot_index: 0,
            depth: None,
        });
        let img = rasterize_rgba(&[q], &vram, 320, 240);
        assert_eq!(&img[0..3], &[255, 255, 255]);
        assert_eq!(&img[4..7], &[0, 0, 0]);
    }

    #[test]
    fn a_semi_textured_quad_blends_only_its_stp_texels() {
        // The fishing HUD's case: an additive (ABR 1) sprite whose CLUT
        // entries are all STP-clear draws opaque over what is under it, so a
        // glyph under the LINE plate stays hidden. Only an STP-set texel adds.
        let mut vram = vec![0u16; VRAM_W * VRAM_H];
        vram[0] = 0x0010; // dim red, STP clear -> replaces
        vram[1] = 0x8010; // dim red, STP set -> adds
        let under = ScreenPrim::Flat(FlatQuad {
            xy: [(0, 0), (2, 0), (0, 1), (2, 1)],
            color: [0, 0, 248, 255],
            gouraud: None,
            semi_transparent: false,
            abr_mode: 0,
            ot_index: 1,
            depth: None,
        });
        let over = ScreenPrim::Textured(ScreenQuad {
            xy: [(0, 0), (2, 0), (0, 1), (2, 1)],
            uv: [(0, 0), (2, 0), (0, 1), (2, 1)],
            clut: 0,
            tpage: (2 << 7) | (1 << 5),
            color: 0x0080_8080,
            gouraud: None,
            semi_transparent: true,
            ot_index: 0,
            depth: None,
        });
        let img = rasterize_rgba(&[under, over], &vram, 320, 240);
        let red = (16.0f32 / 31.0 * 255.0).round() as u8;
        assert_eq!(&img[0..3], &[red, 0, 0], "STP-clear texel draws opaque");
        assert_eq!(img[4], red, "STP-set texel adds its red");
        assert!(img[6] > 200, "and keeps the blue under it");
    }

    /// The native-size raster writes an opaque Gouraud texel through the
    /// PCSX-Redux dither: `t5 = 31` under `0x7E` lands on 30 or 31 by the
    /// pixel's offset, and reads back as the display's 5-bit expansion.
    #[test]
    fn a_native_stage_gouraud_texel_takes_the_pcsx_dither() {
        let mut vram = vec![0u16; VRAM_W * VRAM_H];
        vram[..4].fill(0x7FFF);
        let c = 0x007E_7E7E;
        let q = ScreenPrim::Textured(ScreenQuad {
            xy: [(0, 0), (4, 0), (0, 1), (4, 1)],
            uv: [(0, 0), (4, 0), (0, 1), (4, 1)],
            clut: 0,
            tpage: 2 << 7,
            color: c,
            gouraud: Some([c; 4]),
            semi_transparent: false,
            ot_index: 0,
            depth: None,
        });
        let img = rasterize_rgba_native(&[q], &vram, 8, 4);
        // m8 = (31 * 0x7E) >> 4 = 244; offsets 0, 7, 1, 6 on row 0.
        let row: Vec<u8> = (0..4).map(|x| img[x * 4]).collect();
        assert_eq!(row, [247, 255, 247, 255]);
    }

    /// A shrunk banner quad (217 texels over 273 columns): the console rounds
    /// each step to the nearest texel, PCSX-Redux truncates it, and both take
    /// a pixel right of the shared edge from the second triangle.
    #[test]
    fn an_upright_quad_reads_its_own_triangle() {
        let xy = [(23, 24), (296, 24), (23, 103), (296, 103)];
        let u = [0, 217, 0, 217];
        let at = |x, y, pcsx| upright_quad_values(xy, [u], (x, y), pcsx)[0];
        let row = |y, pcsx| (23..296).map(|x| at(x, y, pcsx)).collect::<Vec<_>>();
        for y in [24, 60, 102] {
            let (console, redux) = (row(y, false), row(y, true));
            for (i, (c, r)) in console.iter().zip(&redux).enumerate() {
                let plane = 217.0 * i as f64 / 273.0;
                assert!(
                    (f64::from(*c) - plane).abs() < 1.0,
                    "row {y} column {i}: {c}"
                );
                assert!(
                    (plane - f64::from(*r)).abs() < 1.1,
                    "row {y} column {i}: {r}"
                );
            }
            assert_ne!(console, redux);
        }
        // `217 / 273` a column: column 1 stands at 0.79.
        assert_eq!((at(24, 24, false), at(24, 24, true)), (1, 0));
    }
}

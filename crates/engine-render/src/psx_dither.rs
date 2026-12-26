//! CPU mirror of the `PSX_DITHER_WGSL` shader helper, kept byte-for-byte
//! equivalent so the dither algorithm can be unit-tested without a GPU. The
//! PSX GPU dithers when packing a 24-bit shaded colour into the 15-bit
//! (BGR555) framebuffer: a signed 4x4 matrix offset is added to each 8-bit
//! component, the result is clamped, truncated to 5 bits, then expanded back
//! to 8 bits by bit-replication.

/// The PSX GPU's 4x4 ordered-dither offset matrix, row-major by
/// `(y & 3, x & 3)`. Reference: nocash PSX-SPX "GPU - Dithering".
pub const DITHER_MATRIX: [i32; 16] = [
    -4, 0, -3, 1, //
    2, -2, 3, -1, //
    -3, 1, -4, 0, //
    3, -1, 2, -2,
];

/// Dither + quantize one 8-bit colour component at screen pixel
/// `(x, y)`. Returns the 5-bit-truncated value re-expanded to 8 bits
/// (the value the BGR555 framebuffer would read back as).
pub fn dither_component(c8: i32, x: u32, y: u32) -> u8 {
    let d = DITHER_MATRIX[((y & 3) * 4 + (x & 3)) as usize];
    let c = (c8 + d).clamp(0, 255);
    let c5 = c >> 3; // truncate to 5 bits
    ((c5 << 3) | (c5 >> 2)) as u8
}

/// Dither a linear `[0, 1]` RGB triple at pixel `(x, y)`, returning the
/// quantized triple back in `[0, 1]`.
pub fn dither_rgb(rgb: [f32; 3], x: u32, y: u32) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        let c8 = (rgb[i] * 255.0).round() as i32;
        out[i] = dither_component(c8, x, y) as f32 / 255.0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shaders::*;

    /// The shader's packed cells are this matrix, and the PCSX-Redux table is
    /// `7 - coeff` of its `applyDither`.
    #[test]
    fn the_shader_s_packed_cells_are_the_matrix() {
        let cells = |name: &str| -> Vec<i32> {
            let body = PSX_BLEND_WGSL.split(&format!("fn {name}(")).nth(1).unwrap();
            let words = body.split("vec2<u32>(").nth(1).unwrap();
            words[..words.find(')').unwrap()]
                .split(", ")
                .flat_map(|w| {
                    let w = w.trim_start_matches("0x").trim_end_matches('u');
                    let w = u32::from_str_radix(w, 16).unwrap();
                    (0..8).map(move |i| ((w >> (4 * i)) & 15) as i32)
                })
                .collect()
        };
        let gpu: Vec<i32> = cells("psx_gpu_dither_offset")
            .iter()
            .map(|c| c - 4)
            .collect();
        assert_eq!(gpu, DITHER_MATRIX);
        let coeff = [7, 0, 6, 1, 2, 5, 3, 4, 1, 6, 0, 7, 4, 3, 5, 2];
        assert_eq!(cells("psx_pcsx_dither_offset"), coeff.map(|c| 7 - c));
    }

    /// No stage indexes two constant tables of one size: an Adreno 830's
    /// compiler reads one through the other.
    #[test]
    fn a_shader_holds_one_table_at_most() {
        for (label, src) in [
            ("vram mesh", compose_scene_lit_shader(VRAM_MESH_SHADER_SRC)),
            (
                "colour mesh",
                compose_scene_lit_shader(COLOR_MESH_SHADER_SRC),
            ),
            ("text", text_shader_src()),
            ("screen overlay", screen_overlay_shader_src()),
        ] {
            assert!(src.matches("array<f32, 16>(").count() <= 1, "{label}");
        }
    }
}

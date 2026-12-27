//! The grey patch of the resident system textures, which the menu overlays
//! and minigames fill their gauges with.
//!
//! A gauge fill is a `POLY_GT4` over `uv (0, 0xF0)..(2, 0xF2)` of texture page
//! `0x1F` through CLUT `0x7F84`. Every texel there is 4-bit index `2`, BGR555
//! grey `14` with its mask bit set. The GPU multiplies that grey by the
//! interpolated vertex colour and dithers the product before it drops it to
//! 5 bits, so a red of `0xBC` (`14 * 0xBC / 16` = `164` of `255`) is drawn as
//! 5-bit `20` and `21` by turns. A fill in the product's 5-bit value alone is
//! flat.
//!
//! The system textures stay in VRAM for the whole game on retail. A minigame's
//! VRAM here is assembled from its own archive entries, so [`stand`] adds the
//! patch to it.

use crate::screen_prim::{ScreenPrim, ScreenQuad};

/// The patch's texture page, `(960, 256)`, 4 bits a texel.
pub const TPAGE: u16 = 0x1F;
/// The patch's palette, `(64, 510)`.
pub const CLUT: u16 = 0x7F84;
/// The corners every fill samples.
pub const UV: [(u8, u8); 4] = [(0, 0xF0), (2, 0xF0), (0, 0xF2), (2, 0xF2)];
/// The palette entry the patch reads, `(66, 510)`: grey `14`, mask bit set.
const COLOUR: (u16, u16, u16) = (66, 510, 0xB9CE);
/// The patch's 4-bit texels: `x`, `y`, rows, and the word each row holds.
const TEXELS: (u16, u16, u16, u16) = (960, 256 + 0xF0, 3, 0x2222);

/// Write the patch and its palette entry into `vram`.
pub fn stand(vram: &mut psx_tim::Vram) {
    let (cx, cy, c) = COLOUR;
    vram.write_clut_row(cx, cy, &c.to_le_bytes());
    let (tx, ty, rows, t) = TEXELS;
    let bytes: Vec<u8> = (0..rows).flat_map(|_| t.to_le_bytes()).collect();
    vram.write_block(tx, ty, 1, rows, &bytes);
}

/// An 8-bit vertex channel as the patch is drawn without the dither, for a
/// surface that has no VRAM to sample: `(14 * c) >> 7` in 5 bits.
pub fn drawn_channel(c: u8) -> u8 {
    (((14 * u32::from(c)) >> 7).min(31) << 3) as u8
}

/// The fill over `(x0, y0, x1, y1)` with a colour at each corner, in packet
/// order, at `ot_index`.
pub fn fill_prim(
    (x0, y0, x1, y1): (i16, i16, i16, i16),
    rgb: [[u8; 3]; 4],
    ot_index: u32,
) -> ScreenPrim {
    let rgb = rgb.map(|c| u32::from_be_bytes([0, c[0], c[1], c[2]]));
    ScreenPrim::Textured(ScreenQuad {
        xy: [(x0, y0), (x1, y0), (x0, y1), (x1, y1)],
        uv: UV,
        clut: CLUT,
        tpage: TPAGE,
        color: rgb[0],
        gouraud: Some(rgb),
        semi_transparent: false,
        ot_index,
        depth: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The texels and the palette entry stand where the packet's own words
    /// name them.
    #[test]
    fn the_patch_stands_where_its_packet_samples() {
        let mut vram = psx_tim::Vram::new();
        stand(&mut vram);
        let (cx, cy) = ((CLUT & 0x3F) * 16, CLUT >> 6);
        assert_eq!(vram.pixel(usize::from(cx) + 2, usize::from(cy)), 0xB9CE);
        let (px, py) = (
            usize::from(TPAGE & 0xF) * 64,
            usize::from(TPAGE >> 4 & 1) * 256,
        );
        for v in 0xF0..=0xF2 {
            assert_eq!(vram.pixel(px, py + v) & 0x0FFF, 0x0222, "row {v}");
        }
    }

    /// The full bar end `0xBC` comes out at the `160` a retail duel measures.
    #[test]
    fn the_drawn_channel_is_the_texel_times_the_colour() {
        assert_eq!((drawn_channel(0xBC), drawn_channel(0)), (160, 0));
    }
}

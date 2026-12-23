//! The fishing **line** as a screen-space primitive.
//!
//! Retail draws the line once a frame from the tail of the lure tick
//! (`FUN_801D26CC`): one `LINE_G2` packet (GP0 `0x50`, a Gouraud two-point
//! line, opaque) from the fish's projected point to the rod tip, clipped by
//! `FUN_801D56E4` and linked at the rod tip's depth bucket. The engine builds
//! that packet (`legaia_engine_fishing::fishing::PondSession::line_frame`, clip
//! and colours included); this module turns it into the prim set's line kind,
//! [`legaia_render_kernels::screen_prim::line_quad`], with the two end colours carried as
//! per-corner Gouraud colours.
//!
//! In PSX mode the packet is instead the pixels the GPU's line walk lights
//! between the endpoints, each run of a row and colour one quad
//! ([`legaia_render_kernels::gpu_line::shaded_line_run_quads`]).
//!
//! The native window and the browser play page both draw the line through
//! [`fishing_line_prims`]; the minigames page strokes the same clipped
//! endpoints and colours on its canvas.

use legaia_render_kernels::gpu_line::{LineRule, shaded_line_run_quads};
use legaia_render_kernels::screen_prim::{ScreenPrim, line_quad};

/// The line's primitives: on the clean stage (`walk` `None`) the one quad
/// [`fishing_line_prim`] builds, in PSX mode the GPU's walk under `walk`.
pub fn fishing_line_prims(
    fish: (i16, i16),
    rod: (i16, i16),
    fish_rgb: [u8; 3],
    rod_rgb: [u8; 3],
    ot: u32,
    walk: Option<LineRule>,
) -> Vec<ScreenPrim> {
    let Some(rule) = walk else {
        return fishing_line_prim(fish, rod, fish_rgb, rod_rgb, ot)
            .into_iter()
            .collect();
    };
    shaded_line_run_quads(
        ((i32::from(fish.0), i32::from(fish.1)), fish_rgb),
        ((i32::from(rod.0), i32::from(rod.1)), rod_rgb),
        rule,
        false,
        0,
        ot,
    )
    .into_iter()
    .map(ScreenPrim::Flat)
    .collect()
}

/// The line's quad in display space: `fish` / `rod` are the clipped
/// endpoints in retail 320x240 screen space, each end carrying its packet
/// colour. `None` for a zero-length line.
pub fn fishing_line_prim(
    fish: (i16, i16),
    rod: (i16, i16),
    fish_rgb: [u8; 3],
    rod_rgb: [u8; 3],
    ot: u32,
) -> Option<ScreenPrim> {
    let a = [fish_rgb[0], fish_rgb[1], fish_rgb[2], 0xFF];
    let b = [rod_rgb[0], rod_rgb[1], rod_rgb[2], 0xFF];
    let mut q = line_quad(
        (fish.0 as f32, fish.1 as f32),
        (rod.0 as f32, rod.1 as f32),
        a,
        false,
        0,
        ot,
    )?;
    // `line_quad` lays its corners out `[a0, b0, a1, b1]`: the two `a`
    // corners sit on the fish end, the two `b` corners on the rod end.
    q.gouraud = Some([a, b, a, b]);
    Some(ScreenPrim::Flat(q))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quad_carries_the_fish_colour_at_the_fish_end() {
        let Some(ScreenPrim::Flat(q)) =
            fishing_line_prim((10, 100), (160, 20), [0x30; 3], [0x80; 3], 7)
        else {
            panic!("a flat quad");
        };
        let g = q.gouraud.expect("per-corner colours");
        for (xy, c) in q.xy.iter().zip(g) {
            let near_fish = (xy.0 - 10).abs() <= 1 && (xy.1 - 100).abs() <= 1;
            let want = if near_fish { 0x30 } else { 0x80 };
            assert_eq!(c[0], want, "corner {xy:?}");
        }
        assert!(!q.semi_transparent, "LINE_G2 0x50 is opaque");
        assert_eq!(q.ot_index, 7);
    }

    #[test]
    fn a_zero_length_line_draws_nothing() {
        assert!(fishing_line_prim((5, 5), (5, 5), [0; 3], [0; 3], 0).is_none());
        assert!(
            fishing_line_prims(
                (5, 5),
                (5, 5),
                [0; 3],
                [0; 3],
                0,
                Some(LineRule::PCSX_STAGE)
            )
            .is_empty()
        );
    }

    /// In PSX mode the line is the walk's pixels, opaque, at the packet's
    /// bucket: one quad a run, covering each pixel once.
    #[test]
    fn psx_mode_draws_the_gpus_line() {
        for rule in [LineRule::Console, LineRule::PCSX_STAGE] {
            let p = fishing_line_prims((10, 100), (160, 20), [0x30; 3], [0x80; 3], 7, Some(rule));
            let mut lit = 0;
            for prim in &p {
                let ScreenPrim::Flat(q) = prim else {
                    panic!("flat")
                };
                assert!(!q.semi_transparent);
                assert_eq!(q.ot_index, 7);
                assert_eq!(q.xy[2].1 - q.xy[0].1, 1);
                lit += i32::from(q.xy[1].0 - q.xy[0].0);
            }
            assert_eq!(lit, 151, "{rule:?}");
        }
        assert_eq!(
            fishing_line_prims((10, 100), (160, 20), [0x30; 3], [0x80; 3], 7, None).len(),
            1
        );
    }
}

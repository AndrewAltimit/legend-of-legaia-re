//! Slot-machine **payline** segments as screen-space primitives.
//!
//! Retail draws each of the five paylines as one GP0 `0x43` packet - a flat,
//! semi-transparent two-point line - after `RTPS`-projecting both endpoints
//! (`FUN_801D3380`, ported as `legaia_engine_minigames::slot_machine::payline_prims`
//! with the projection in `slot_machine::projected_paylines`). The overlay
//! framebuffer this module feeds carries quads, not lines. On the machine's
//! own 640-wide display (PSX mode) each segment is the pixels the GPU's line
//! walk lights between the endpoints `RTPS` returns
//! ([`legaia_render_kernels::gpu_line`]), one flat quad a run of a row; on
//! the 320-wide clean stage it is the prim set's line kind,
//! [`legaia_render_kernels::screen_prim::line_quad`]: a one-pixel-thick flat
//! quad along the line.
//!
//! Input coordinates are on the machine's own **640x240** framebuffer (the
//! slot overlay sets video mode `0x280`, see
//! `legaia_minigame_formats::minigame_slot_scene::SCREEN_W`); the output is in the
//! `PSX_DISPLAY_W` x `PSX_DISPLAY_H` space every screen primitive is authored
//! in, so x is halved on the way through.

use legaia_render_kernels::gpu_line::{LineRule, line_run_prims};
use legaia_render_kernels::screen_prim::{PSX_DISPLAY_W, ScreenPrim, line_quad};

/// Width of the framebuffer the segment endpoints are expressed on.
pub const SLOT_FRAMEBUFFER_W: f32 = 640.0;

/// One payline segment, projected.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaylineSegment {
    /// Endpoints on the 640x240 slot framebuffer.
    pub a: [f32; 2],
    pub b: [f32; 2],
    /// Packet colour.
    pub rgb: [u8; 3],
    /// GP0 `0x43` carries the semi-transparency bit, so every payline blends.
    pub semi: bool,
    /// Model-space depth of the second endpoint, whose projected depth
    /// retail links the packet by (`payline_ot_depth`).
    pub z: i16,
}

/// Turn projected payline segments into flat one-pixel quads in display
/// space. A zero-length segment produces nothing.
pub fn payline_screen_prims(segments: &[PaylineSegment]) -> Vec<ScreenPrim> {
    payline_screen_prims_at(segments, PSX_DISPLAY_W as u32)
}

/// [`payline_screen_prims`] in a display `display_w` wide. At `640`, the
/// machine's own framebuffer, each segment is the GPU's line between the
/// endpoints' whole pixels (`RTPS` truncates the screen word), stepped by
/// [`payline_line_rule`], and links by its depth among the machine's scene
/// as retail's does: the glass furniture at `z = -800` stands nearer and
/// draws over the lines' ends (the medallions and the lamps), the reels
/// behind them under. The clean stage links its one-pixel quads in the same
/// bucket, so the medallions cover the lines there too.
pub fn payline_screen_prims_at(segments: &[PaylineSegment], display_w: u32) -> Vec<ScreenPrim> {
    if display_w >= SLOT_FRAMEBUFFER_W as u32 {
        let rule = payline_line_rule();
        let px = |p: [f32; 2]| (p[0].floor() as i32, p[1].floor() as i32);
        return segments
            .iter()
            .flat_map(|s| {
                line_run_prims(
                    px(s.a),
                    px(s.b),
                    rule,
                    [s.rgb[0], s.rgb[1], s.rgb[2], 0xFF],
                    s.semi,
                    0,
                    crate::slot_cabinet::scene_depth_ot(f32::from(s.z)),
                )
            })
            .collect();
    }
    let sx = display_w.min(SLOT_FRAMEBUFFER_W as u32) as f32 / SLOT_FRAMEBUFFER_W;
    segments
        .iter()
        .filter_map(|s| {
            let a = (s.a[0] * sx, s.a[1]);
            let b = (s.b[0] * sx, s.b[1]);
            // ABR 0: `0.5 * back + 0.5 * front`, the texpage default the
            // slot overlay's draw environment leaves in place.
            line_quad(
                a,
                b,
                [s.rgb[0], s.rgb[1], s.rgb[2], 0xFF],
                s.semi,
                0,
                crate::slot_cabinet::scene_depth_ot(f32::from(s.z)),
            )
            .map(ScreenPrim::Flat)
        })
        .collect()
}

/// The line walk the paylines take on the 640-wide display: the console's,
/// or the PCSX-Redux software GPU's while the window draws for that
/// emulator's capture (`ui_tint::truncated_rows`, the same switch as its
/// span rules).
pub fn payline_line_rule() -> LineRule {
    if legaia_render_kernels::ui_tint::truncated_rows() {
        LineRule::PcsxReduxWide
    } else {
        LineRule::Console
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_horizontal_segment_is_one_display_pixel_tall_and_half_as_wide() {
        let prims = payline_screen_prims(&[PaylineSegment {
            a: [100.0, 50.0],
            b: [300.0, 50.0],
            rgb: [0x80, 0x80, 0x80],
            semi: true,
            z: -768,
        }]);
        assert_eq!(prims.len(), 1);
        let ScreenPrim::Flat(q) = prims[0] else {
            panic!("flat quad");
        };
        let xs: Vec<i16> = q.xy.iter().map(|c| c.0).collect();
        let ys: Vec<i16> = q.xy.iter().map(|c| c.1).collect();
        assert_eq!(*xs.iter().min().unwrap(), 50);
        assert_eq!(*xs.iter().max().unwrap(), 150);
        assert_eq!(ys.iter().max().unwrap() - ys.iter().min().unwrap(), 1);
        assert!(q.semi_transparent);
        assert_eq!(q.abr_mode, 0);
        // Linked by its depth, behind the glass furniture (z = -800).
        assert_eq!(q.ot_index, crate::slot_cabinet::scene_depth_ot(-768.0));
        assert!(q.ot_index > crate::slot_cabinet::scene_depth_ot(-800.0));
    }

    /// On the 640-wide display a segment is its pixel runs: the endpoints
    /// truncated, both lit, one pixel a column.
    #[test]
    fn on_the_hi_res_display_a_segment_is_the_gpus_line() {
        let prims = payline_screen_prims_at(
            &[PaylineSegment {
                a: [76.19, 70.6],
                b: [430.82, 159.25],
                rgb: [0x80, 0x80, 0x80],
                semi: true,
                z: -768,
            }],
            640,
        );
        let mut cols = 0;
        for p in &prims {
            let ScreenPrim::Flat(q) = p else {
                panic!("flat quad");
            };
            assert_eq!(q.xy[2].1 - q.xy[0].1, 1, "one row");
            assert!(q.semi_transparent);
            cols += q.xy[1].0 - q.xy[0].0;
        }
        assert_eq!(cols, 430 - 76 + 1);
        let ScreenPrim::Flat(first) = prims[0] else {
            unreachable!()
        };
        assert_eq!(first.xy[0], (76, 70));
        // Linked behind the glass furniture (z = -800), which draws over it.
        let glass = crate::slot_cabinet::scene_depth_ot(-800.0);
        assert!(prims.iter().all(|p| p.ot_index() > glass));
    }

    #[test]
    fn a_diagonal_keeps_its_endpoints_and_a_degenerate_one_draws_nothing() {
        let prims = payline_screen_prims(&[
            PaylineSegment {
                a: [0.0, 0.0],
                b: [200.0, 100.0],
                rgb: [0xFF, 0xFF, 0x80],
                semi: true,
                z: -768,
            },
            PaylineSegment {
                a: [7.0, 7.0],
                b: [7.0, 7.0],
                rgb: [0; 3],
                semi: true,
                z: -768,
            },
        ]);
        assert_eq!(prims.len(), 1);
        let ScreenPrim::Flat(q) = prims[0] else {
            panic!("flat quad");
        };
        assert_eq!(q.color, [0xFF, 0xFF, 0x80, 0xFF]);
        let far = q.xy.iter().map(|c| c.0).max().unwrap();
        assert_eq!(far, 100, "x halves onto the 320-wide display");
    }
}

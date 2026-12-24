use super::*;
use legaia_engine_ui::SpriteRequest;
use legaia_engine_ui::sprite_draws_for;
use legaia_engine_ui::text_draws_for;

#[test]
fn letterbox_scale_pillarbox() {
    let (sx, sy) = letterbox_scale(800, 400, 100, 100);
    assert!((sx - 0.5).abs() < 1e-4, "sx={}", sx);
    assert!((sy - 1.0).abs() < 1e-4, "sy={}", sy);
}

#[test]
fn letterbox_scale_letterbox() {
    let (sx, sy) = letterbox_scale(400, 800, 100, 100);
    assert!((sx - 1.0).abs() < 1e-4, "sx={}", sx);
    assert!((sy - 0.5).abs() < 1e-4, "sy={}", sy);
}

#[test]
fn sprite_draws_translate_world_positions_with_anchor() {
    let reqs = vec![
        SpriteRequest {
            world_x: 5,
            world_y: 7,
            atlas_src: (16, 0, 14, 15),
            color: [1.0, 1.0, 1.0, 1.0],
        },
        SpriteRequest {
            world_x: 0,
            world_y: 0,
            atlas_src: (0, 16, 14, 15),
            color: [1.0, 0.0, 0.0, 1.0],
        },
    ];
    let draws = sprite_draws_for(&reqs, (100, 200));
    assert_eq!(draws.len(), 2);
    assert_eq!(draws[0].dst, (105, 207, 14, 15));
    assert_eq!(draws[0].src, (16, 0, 14, 15));
    assert_eq!(draws[1].dst, (100, 200, 14, 15));
    assert_eq!(draws[1].color, [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn text_draws_translate_layout_to_screen_space() {
    let font = legaia_font::synthetic_for_tests();
    let layout = font.layout(b"Ab");
    let pen = (10, 20);
    let color = [1.0, 0.5, 0.25, 1.0];
    let draws = text_draws_for(&layout, pen, color);
    assert_eq!(draws.len(), layout.glyphs.len());
    let g0 = layout.glyphs[0];
    let d0 = draws[0];
    assert_eq!(d0.dst.0, pen.0 + g0.dst_x);
    assert_eq!(d0.dst.1, pen.1 + g0.dst_y);
    assert_eq!(d0.dst.2, g0.width);
    assert_eq!(d0.src, (g0.atlas_x, g0.atlas_y, g0.width, g0.height));
    assert_eq!(d0.color, color);
}

/// A pixel centre on a texel boundary reads one texel whichever triangle of
/// the quad covers it, and the nudge moves no other pixel.
#[test]
fn a_scaled_quads_boundary_pixels_read_one_side() {
    use crate::renderer::texel_tie_nudge;
    for (dst, src) in [
        (56u32, 16u32),
        (54, 12),
        (27, 8),
        (48, 16),
        (15, 16),
        (9, 9),
    ] {
        let tie = texel_tie_nudge(dst, src);
        for px in 0..dst {
            // Twice the centre's texel, in units of `1 / dst`: exact.
            let twice = (2 * px + 1) * src;
            let at = twice as f32 / (2 * dst) as f32;
            let on_boundary = twice.is_multiple_of(2 * dst);
            assert!(!on_boundary || tie > 0.0, "{dst}/{src} pixel {px}");
            if tie > 0.0 {
                // The rounding either triangle can be off by.
                for err in [-5e-5, 5e-5] {
                    let texel = (at - tie + err).floor() as u32;
                    assert_eq!(texel, (twice - 1) / (2 * dst), "{dst}/{src} pixel {px}");
                }
            }
        }
    }
}

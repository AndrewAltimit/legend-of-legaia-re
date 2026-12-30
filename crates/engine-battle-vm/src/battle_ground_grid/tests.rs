use super::*;

#[test]
fn the_base_ramp_constants_decode_to_their_documented_channels() {
    assert_eq!(ambient_base_rgb(AMBIENT_BASE_FLOOR), [0x20; 3]);
    assert_eq!(ambient_base_rgb(AMBIENT_BASE_CEIL), [0x80; 3]);
    assert_eq!(ambient_base_rgb(AMBIENT_BASE_CAST_EXIT), [0x21; 3]);
}

#[test]
fn a_cast_dims_eight_a_vsync_and_the_fight_recovers_two_a_vsync() {
    let mut b = AMBIENT_BASE_CEIL;
    let mut frames = 0;
    while b != AMBIENT_BASE_FLOOR {
        b = ambient_base_step(b, true, 1);
        frames += 1;
        assert!(frames < 100);
    }
    // (0x80 - 0x20) / 8.
    assert_eq!(frames, 12);
    assert_eq!(
        ambient_base_rgb(ambient_base_step(AMBIENT_BASE_CEIL, true, 1)),
        [0x78; 3]
    );
    // The step is `dt`-scaled: a two-vsync frame drops sixteen.
    assert_eq!(
        ambient_base_rgb(ambient_base_step(AMBIENT_BASE_CEIL, true, 2)),
        [0x70; 3]
    );
    let mut frames = 0;
    while b != AMBIENT_BASE_CEIL {
        b = ambient_base_step(b, false, 1);
        frames += 1;
        assert!(frames < 100);
    }
    assert_eq!(frames, 48);
    // The cast exit's odd seed overshoots the ceiling and is clamped.
    let mut b = AMBIENT_BASE_CAST_EXIT;
    for _ in 0..47 {
        b = ambient_base_step(b, false, 1);
    }
    assert_eq!(ambient_base_rgb(b), [0x7F; 3]);
    assert_eq!(ambient_base_step(b, false, 1), AMBIENT_BASE_CEIL);
}

#[test]
fn the_summon_captures_ambients_are_points_on_the_ramp() {
    // `0x606060` / `0x686868` / `0x707070` = base `0x20` / `0x28` /
    // `0x30` plus `0x404040`.
    let mut seen = std::collections::BTreeSet::new();
    let mut b = AMBIENT_BASE_CEIL;
    for _ in 0..20 {
        b = ambient_base_step(b, true, 2);
        seen.insert(battle_ambient_colour(ambient_base_rgb(b))[0]);
    }
    assert!(seen.contains(&0x60) && seen.contains(&0x70));
    let mut b = AMBIENT_BASE_FLOOR;
    b = ambient_base_step(b, false, 2);
    b = ambient_base_step(b, false, 2);
    assert_eq!(battle_ambient_colour(ambient_base_rgb(b)), [0x68; 3]);
}

#[test]
fn the_store_skips_only_on_the_floor_under_the_two_latches() {
    assert!(!ambient_store_skipped([0x20; 3], 1, 0));
    assert!(ambient_store_skipped([0x20; 3], 2, 0));
    assert!(ambient_store_skipped([0x20; 3], 0, 1));
    assert!(!ambient_store_skipped([0x21; 3], 2, 1));
}

#[test]
fn origin_is_x_centred_and_z_biased_one_cell() {
    // The 28x28 grid the live battle capture reports.
    assert_eq!(grid_origin(28, 28), (-7168, -7680));
    // X is symmetric about zero; Z is a whole cell further out.
    let (x, z) = grid_origin(28, 28);
    assert_eq!(z, x - CELL_PITCH);
}

#[test]
fn odd_cell_counts_round_toward_zero_like_an_sra() {
    // `sra` of a positive halfword truncates, so 29 and 28 share an origin.
    assert_eq!(grid_origin(29, 29), grid_origin(28, 28));
}

#[test]
fn probe_points_sit_a_half_step_inside_the_cell() {
    let (x0, z0) = grid_origin(4, 4);
    assert_eq!(probe_point(4, 4, 0, 0), (x0 + 0x100, z0 + 0x100));
    assert_eq!(probe_point(4, 4, 3, 2), (x0 + 0x700, z0 + 0x500));
}

#[test]
fn depth_classes_split_at_the_two_documented_bounds() {
    assert_eq!(classify_cell(-NEAR_BIAS), CellVis::Behind);
    assert_eq!(classify_cell(-NEAR_BIAS - 1), CellVis::Behind);
    assert_eq!(classify_cell(-NEAR_BIAS + 1), CellVis::Visible);
    // The far test is on the biased depth, so the world-space cutoff is
    // FAR_LIMIT - NEAR_BIAS = 0x6500.
    assert_eq!(classify_cell(0x6500), CellVis::Visible);
    assert_eq!(classify_cell(0x6501), CellVis::Far);
    assert_eq!(CellVis::Behind.as_byte(), -1);
    assert_eq!(CellVis::Far.as_byte(), 0);
    assert_eq!(CellVis::Visible.as_byte(), 1);
}

#[test]
fn implied_y_is_zero_for_the_positive_half_and_minus_one_for_the_other() {
    assert_eq!(implied_y(0), 0);
    assert_eq!(implied_y(0x7FFF), 0);
    assert_eq!(implied_y(-1), -1);
    assert_eq!(implied_y(-0x7000), -1);
}

#[test]
fn lattice_is_three_by_three_at_the_sub_step() {
    let l = cell_lattice(4, 4, 1, 1);
    let (x0, z0) = grid_origin(4, 4);
    assert_eq!(l[0][0], (x0 + CELL_PITCH, z0 + CELL_PITCH));
    assert_eq!(l[0][2], (x0 + CELL_PITCH + 0x200, z0 + CELL_PITCH));
    assert_eq!(l[2][2], (x0 + CELL_PITCH + 0x200, z0 + CELL_PITCH + 0x200));
    // Middle samples are the sub-step, i.e. the shared edge of the 2x2.
    assert_eq!(l[1][1], (x0 + CELL_PITCH + 0x100, z0 + CELL_PITCH + 0x100));
}

#[test]
fn screen_reject_is_an_aabb_overlap_with_the_viewport() {
    let on = [(10, 10), (60, 10), (10, 60), (60, 60)];
    assert!(quad_on_screen(on));
    // Entirely off the left edge.
    let left = [(-40, 10), (-1, 10), (-40, 60), (-1, 60)];
    assert!(!quad_on_screen(left));
    // Entirely below the bottom edge.
    let below = [(10, 240), (60, 240), (10, 300), (60, 300)];
    assert!(!quad_on_screen(below));
    // Entirely off the right edge.
    let right = [(320, 10), (400, 10), (320, 60), (400, 60)];
    assert!(!quad_on_screen(right));
    // Straddling: one corner inside is enough.
    let straddle = [(-40, -40), (10, -40), (-40, 10), (10, 10)];
    assert!(quad_on_screen(straddle));
}

#[test]
fn sub_tiles_tile_the_window_without_gaps_or_overlap() {
    let mut covered = std::collections::HashSet::new();
    for i in 0..SUB_QUADS_PER_CELL {
        let uv = sub_tile_uv(i);
        // Each tile is 0x20 wide and tall, expressed as inclusive bounds.
        assert_eq!(uv[1].0 - uv[0].0, 0x1F);
        assert_eq!(uv[2].1 - uv[0].1, 0x1F);
        for u in uv[0].0..=uv[1].0 {
            for v in uv[0].1..=uv[2].1 {
                assert!(covered.insert((u, v)), "texel ({u},{v}) claimed twice");
            }
        }
    }
    assert_eq!(covered.len(), 64 * 64, "the 64x64 window is fully covered");
    assert!(covered.iter().all(|&(u, v)| u >= 0xC0 && v >= 0xC0));
}

#[test]
fn sub_tile_order_follows_the_sub_quad_scan_order() {
    assert_eq!(sub_tile_index(0, 0), 0);
    assert_eq!(sub_tile_index(0, 1), 1);
    assert_eq!(sub_tile_index(1, 0), 2);
    assert_eq!(sub_tile_index(1, 1), 3);
    // u rises with the column, v with the row.
    assert!(sub_tile_uv(1)[0].0 > sub_tile_uv(0)[0].0);
    assert_eq!(sub_tile_uv(1)[0].1, sub_tile_uv(0)[0].1);
    assert!(sub_tile_uv(2)[0].1 > sub_tile_uv(0)[0].1);
    assert_eq!(sub_tile_uv(2)[0].0, sub_tile_uv(0)[0].0);
}

#[test]
fn sub_quads_partition_the_lattice() {
    let mut seen = std::collections::HashSet::new();
    for r in 0..2 {
        for c in 0..2 {
            for idx in sub_quad_lattice(r, c) {
                assert!(idx.0 < 3 && idx.1 < 3);
                seen.insert(idx);
            }
        }
    }
    assert_eq!(seen.len(), 9, "all nine lattice points are used");
}

/// The `DPCS` kernel, as this crate's test-local mirror of
/// `engine_render::psx_light::depth_cue` (extrapolate, then clamp -
/// the GTE's colour-FIFO saturation).
fn dpcs(c: f32, fc: f32, ir0: f32) -> f32 {
    (c + (fc - c) * ir0).clamp(0.0, 255.0)
}

#[test]
fn ir0_is_sz_over_four_on_the_gte_scale() {
    assert_eq!(grid_ir0_raw(0), 0);
    assert_eq!(grid_ir0_raw(0x1000), 0x400);
    // Full blend at SZ = 0x4000...
    assert_eq!(grid_ir0_raw(GRID_IR0_FULL_DEPTH), GRID_IR0_ONE);
    assert!((grid_ir0(GRID_IR0_FULL_DEPTH) - 1.0).abs() < 1e-6);
    // ...and deliberately unsaturated past it, like the mtc2 load.
    assert!(grid_ir0_raw(0x6500) > GRID_IR0_ONE);
    assert!((grid_ir0(0x6500) - (0x6500 as f32 / 0x4000 as f32)).abs() < 1e-3);
}

#[test]
fn cue_ramp_constants_reproduce_the_per_vertex_law() {
    // The linear ramp a host stages - ir0(z) = clamp(z / far_z, 0, 1)
    // * max_ir0 - must equal SZ >> 2 (as a fraction of 0x1000) for every
    // SZ the FIFO holds.
    let far_z = grid_cue_far_z();
    let max = grid_cue_max_ir0();
    assert!(max > 1.0, "the grid's cue extrapolates past the far colour");
    for z in (0..=GRID_CUE_FAR_Z).step_by(0x100) {
        let ramp = (z as f32 / far_z).clamp(0.0, 1.0) * max;
        let law = grid_ir0(z & !0x3); // the srl truncates the low bits
        assert!(
            (ramp - law).abs() < 1.5e-3,
            "z={z:#x}: ramp {ramp} != law {law}"
        );
    }
    // A cell the far cull keeps has corners past the cull's own depth, and
    // the ramp must not have ended there: the horizon row of a map01 fight
    // (near 0x60, far 0x3E) carries 0x2A at SZ 25776 and 0x28 at SZ 26800.
    const { assert!(GRID_CUE_FAR_Z > FAR_LIMIT + 2 * CELL_PITCH) };
    let cued = |sz: i32| {
        let ir0 = ((sz as f32 / far_z).clamp(0.0, 1.0) * max * 4096.0) as i32;
        ((0x60 << 4) + (((0x3E - 0x60) * 16 * ir0) >> 12)) >> 4
    };
    assert_eq!(cued(25776), 0x2A);
    assert_eq!(cued(26800), 0x28);
}

#[test]
fn far_colour_arms_reproduce_the_captured_values() {
    // Settled captures: indoor (Queen Bee / Gimard, town01 stages) and
    // outdoor (vs Gobu Gobu, stage id 0x55 = map01).
    assert_eq!(
        grid_far_colour(GRID_FAR_BASE_NEUTRAL, false),
        GRID_FAR_INDOOR
    );
    assert_eq!(
        grid_far_colour(GRID_FAR_BASE_NEUTRAL, true),
        GRID_FAR_OUTDOOR
    );
    // The battle-intro fade sample: the same indoor arm over the
    // ramping base (captured (6,6,6) at base 0x0C0C0C, frame 1).
    assert_eq!(grid_far_colour([0x0C; 3], false), [0x06; 3]);
}

#[test]
fn dpcs_at_the_captured_far_colours_pins_the_drawn_packet_colour() {
    // The grid quads' pre-cue colour is the settled battle ambient
    // (`RGBC` <- `0x1F800398` <- `0x8007B7B0`), not the neutral `0x80`.
    let near = GRID_RGBC_SETTLED[0] as f32;
    // Indoor: full blend lands exactly on the far colour...
    assert_eq!(dpcs(near, 0x40 as f32, 1.0), 0x40 as f32);
    // ...and the far cull edge extrapolates past it to black
    // (SZ = 0x6500, IR0 ~ 1.58).
    assert_eq!(dpcs(near, 0x40 as f32, grid_ir0(0x6500)), 0.0);
    // Outdoor: brightens toward 0xFE and saturates just past full
    // blend rather than overshooting.
    assert_eq!(dpcs(near, 0xFE as f32, 1.0), 0xFE as f32);
    assert_eq!(dpcs(near, 0xFE as f32, grid_ir0(0x6500)), 255.0);
    // ir0 = 0 is the identity - the near edge draws the ambient.
    assert_eq!(dpcs(near, 0x40 as f32, 0.0), near);
}

#[test]
fn the_ambient_is_the_base_lifted_by_0x40() {
    assert_eq!(
        battle_ambient_colour(GRID_FAR_BASE_NEUTRAL),
        GRID_RGBC_SETTLED
    );
    // The intro ramp sample base (0x0C0C0C) and a saturating channel.
    assert_eq!(battle_ambient_colour([0x0C; 3]), [0x4C; 3]);
    assert_eq!(battle_ambient_colour([0xF0, 0, 0x80]), [0xFF, 0x40, 0xC0]);
}

#[test]
fn outdoor_table_parses_and_classifies() {
    let mut scus = vec![0u8; OUTDOOR_CUE_TABLE_SCUS_OFFSET + 16];
    scus[OUTDOOR_CUE_TABLE_SCUS_OFFSET..OUTDOOR_CUE_TABLE_SCUS_OFFSET + 6]
        .copy_from_slice(&[0x55, 0x00, 0x9E, 0x00, 0x00, 0x00]);
    let t = OutdoorCueTable::from_scus(&scus).expect("table");
    assert_eq!(t.ids(), &[0x55, 0x9E]);
    assert!(t.contains_runtime_id(0x55));
    assert!(!t.contains_runtime_id(0x15));
    // PROT keying: runtime id + 3 (0x55 -> PROT 88 = map01's stage).
    assert!(t.contains_prot_index(88));
    assert!(!t.contains_prot_index(24)); // 0x15 + 3, the Queen Bee stage
    assert_eq!(t.far_colour_for_prot_index(88), GRID_FAR_OUTDOOR);
    assert_eq!(t.far_colour_for_prot_index(24), GRID_FAR_INDOOR);
    // Unterminated / short buffers refuse rather than fabricate.
    assert!(OutdoorCueTable::from_scus(&[0u8; 16]).is_none());
    let junk = vec![0x11u8; OUTDOOR_CUE_TABLE_SCUS_OFFSET + 4096];
    assert!(OutdoorCueTable::from_scus(&junk).is_none());
}

#[test]
fn classify_walks_row_major_and_counts_the_emitted_quads() {
    // A projector that only keeps the second row in range.
    let (_, z_min) = grid_origin(4, 3);
    let grid = GroundGrid::classify(4, 3, |_x, z| {
        if z == z_min + SUB_STEP + CELL_PITCH {
            0x1000
        } else {
            -0x8000
        }
    });
    assert_eq!(grid.vis.len(), 12);
    assert_eq!(grid.visible_cells(), 4);
    assert_eq!(grid.max_quads(), 16);
    for col in 0..4 {
        assert_eq!(grid.cell(col, 1), Some(1));
        assert_eq!(grid.cell(col, 0), Some(-1));
    }
    assert_eq!(grid.cell(4, 0), None);
}

/// The settled battle framing: eye `0x1333` behind a focus at the origin,
/// no pitch.
fn settled_pose(yaw: f32) -> legaia_engine_camera::projection::BattleCamPose {
    legaia_engine_camera::projection::BattleCamPose {
        pitch: 0.0,
        yaw,
        tr: [0.0, 1280.0, 4915.0],
        focus: [0.0; 3],
        roll: 0.0,
    }
}

#[test]
fn the_cell_mask_keeps_the_cells_in_front_and_drops_the_rest() {
    let mask = cell_mask(&settled_pose(0.0), 4.0, 28, 28);
    assert_eq!(mask.len(), 28 * 28);
    let kept = mask.iter().filter(|&&k| k).count();
    assert!(kept > 0 && kept < mask.len(), "{kept}");
    // The cell under the focus is in shot.
    let (col, row) = (14, 15);
    assert!(mask[row * 28 + col]);
    // A full turn of the camera keeps the same cells; a half turn keeps
    // another set.
    assert_eq!(cell_mask(&settled_pose(4096.0), 4.0, 28, 28), mask);
    assert_ne!(cell_mask(&settled_pose(2048.0), 4.0, 28, 28), mask);
}

#[test]
fn masked_indices_keep_whole_cells_in_order() {
    let indices: Vec<u32> = (0..3 * INDICES_PER_CELL as u32).collect();
    let out = masked_indices(&indices, &[true, false, true]);
    assert_eq!(out.len(), 2 * INDICES_PER_CELL);
    assert_eq!(out[INDICES_PER_CELL], 2 * INDICES_PER_CELL as u32);
    // An empty mask keeps every cell.
    assert_eq!(masked_indices(&indices, &[]), indices);
}

/// The backdrop's colour word carries `0x40` / `0x48` in its top byte, so the
/// dispatcher raises the weight's low bit (`0x800433CC`): a pair at rest is
/// cued at `IR0 = 1`, and a ramped one keeps its own odd or even step.
#[test]
fn the_backdrop_is_cued_with_the_low_bit_raised() {
    assert_eq!(backdrop_draw_ir0(0), 1);
    assert_eq!(backdrop_draw_ir0(0x40), 0x41);
    assert_eq!(backdrop_draw_ir0(0x41), 0x41);
    assert_eq!(backdrop_draw_ir0(0xC00), 0xC01);
}

/// The grid stands at the focus rounded up to a whole cell: the stored word
/// is the focus negated, its low nine bits ride the translation
/// (`0x800270C8..0x800270E8`). The two load-window states hold the words
/// `35 / -63` and `38 / -64` with `0x1F80030C` at `35, 0, 449`: a cell along
/// Z, none along X.
#[test]
fn the_grid_follows_the_focus_a_whole_cell_at_a_time() {
    assert_eq!(grid_focus_shift([-35.0, 0.0, 63.0]), (0, 0, 512));
    assert_eq!(grid_focus_shift([-38.0, 0.0, 64.0]), (0, 0, 512));
    assert_eq!(grid_focus_shift([0.0, 0.0, 0.0]), (0, 0, 0));
    assert_eq!(grid_focus_shift([600.0, 0.0, -600.0]), (1024, 0, -512));
    // The stored word's low bits plus the focus are the shift exactly.
    for f in [-1000i32, -513, -512, -1, 1, 511, 512, 1500] {
        let (s, _, _) = grid_focus_shift([f as f32, 0.0, 0.0]);
        assert_eq!(s, ((-f) & 0x1FF) + f, "focus {f}");
    }
}

/// The render pass's focus vector carries no Y (`sh zero,0x66(s1)` at
/// `0x800270CC`), so the grid stands at the focus height: the whole stored
/// word, not a cell of it, and the mask follows it.
#[test]
fn the_grid_stands_at_the_focus_height() {
    assert_eq!(grid_focus_shift([0.0, -12.0, 0.0]), (0, -12, 0));
    assert_eq!(grid_focus_shift([63.0, 700.0, -638.0]), (512, 700, -512));
    // A floor lifted with the focus is the unlifted floor under a camera
    // whose focus is lowered by as much.
    let pose = settled_pose(0.3);
    for lift in [-1500, -12, 700, 3000] {
        let lowered = legaia_engine_camera::projection::BattleCamPose {
            focus: [pose.focus[0], pose.focus[1] - lift as f32, pose.focus[2]],
            ..pose
        };
        assert_eq!(
            cell_mask_shifted(&pose, 4.0, 28, 28, 0, (0, lift, 0)),
            cell_mask(&lowered, 4.0, 28, 28),
            "lift {lift}"
        );
    }
    assert_ne!(
        cell_mask_shifted(&pose, 4.0, 28, 28, 0, (0, 3000, 0)),
        cell_mask(&pose, 4.0, 28, 28)
    );
}

/// A zero shift is the unshifted mask, and a whole-cell shift along the
/// view moves which cells are kept.
#[test]
fn the_shifted_mask_projects_the_shifted_cells() {
    let pose = settled_pose(0.0);
    assert_eq!(
        cell_mask_shifted(&pose, 4.0, 28, 28, 0, (0, 0, 0)),
        cell_mask(&pose, 4.0, 28, 28)
    );
    assert_ne!(
        cell_mask_shifted(&pose, 4.0, 28, 28, 0, (0, 0, 2048)),
        cell_mask(&pose, 4.0, 28, 28)
    );
}

/// The census walks the cells the emitter finds: it loads no matrix, so its
/// culls run under the render pass's shifted one, and the count is the
/// shifted mask's at 4:3, not the unshifted grid's.
#[test]
fn the_census_counts_the_cells_standing_at_the_focus() {
    for focus in [[0.0, 0.0, 0.0], [-35.0, 0.0, 63.0], [600.0, 0.0, -600.0]] {
        let pose = legaia_engine_camera::projection::BattleCamPose {
            focus,
            ..settled_pose(0.3)
        };
        let shifted = cell_mask_shifted(&pose, 4.0, 28, 28, 0, grid_focus_shift(focus));
        assert_eq!(
            grid_walk(&pose, 4.0, 28, 28).kept,
            shifted.iter().filter(|&&k| k).count(),
            "focus {focus:?}"
        );
    }
}

/// The walk projects a corner once for the cells that share it, and takes the
/// class off the depth alone: the kept cells and the cycles are those of each
/// cell on its own.
#[test]
fn the_walk_is_each_cell_on_its_own() {
    let mut in_range = 0;
    for n in 0..240i32 {
        // Whole angles and words stand at the GTE's precision; every fifth pose
        // is one between two ticks.
        let part = if n % 5 == 0 { 0.375 } else { 0.0 };
        let pose = legaia_engine_camera::projection::BattleCamPose {
            pitch: (n * 37 % 500) as f32,
            yaw: (n * 613 % 4096) as f32 + part,
            roll: if n % 7 == 0 { 90.0 } else { 0.0 },
            tr: [
                0.0,
                (n * 131 % 2600) as f32,
                (600 + n * 997 % 14_000) as f32,
            ],
            focus: [(n * 211 % 1800 - 900) as f32, 0.0, (n * 97 % 900) as f32],
        };
        for (w, h) in [(28, 28), (5, 9)] {
            let camera = GridCamera::new(&pose, 4.0, grid_focus_shift(pose.focus));
            let mut plain = GridWalk::open(h);
            for (row, col) in (0..i32::from(h)).flat_map(|r| (0..i32::from(w)).map(move |c| (r, c)))
            {
                let (x, z) = probe_point(w, h, col, row);
                let ir3 = camera.view(x, z)[2].clamp(-32768.0, 32767.0);
                plain.cell(classify_cell(ir3.floor() as i32), || {
                    in_range += 1;
                    let l = cell_lattice(w, h, col, row);
                    [l[0][0], l[0][2], l[2][0], l[2][2]].map(|p| camera.sxy(p))
                });
            }
            assert_eq!(grid_walk(&pose, 4.0, w, h), plain, "{pose:?} {w}x{h}");
        }
    }
    assert!(in_range > 20_000, "{in_range}");
}

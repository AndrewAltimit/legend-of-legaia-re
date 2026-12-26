use super::*;

// ---- PSX dithering ----

#[test]
fn dither_matrix_is_balanced_4x4() {
    // The 16 offsets span the documented [-4, +3] range and (being a
    // balanced ordered-dither pattern) sum to a small bias near zero.
    let m = psx_dither::DITHER_MATRIX;
    assert_eq!(m.len(), 16);
    assert_eq!(*m.iter().min().unwrap(), -4);
    assert_eq!(*m.iter().max().unwrap(), 3);
    assert_eq!(m.iter().sum::<i32>(), -8);
}

#[test]
fn dither_component_quantizes_to_5bit_expanded() {
    // Every output is a 5-bit value re-expanded by bit-replication:
    // (c5 << 3) | (c5 >> 2). Check the endpoints and that all outputs
    // belong to that 32-value set regardless of pixel / input.
    let valid: std::collections::HashSet<u8> =
        (0..32).map(|c5| ((c5 << 3) | (c5 >> 2)) as u8).collect();
    for c8 in 0..=255i32 {
        for y in 0..4u32 {
            for x in 0..4u32 {
                let out = psx_dither::dither_component(c8, x, y);
                assert!(valid.contains(&out), "c8={c8} -> {out} not a 5-bit level");
            }
        }
    }
    // Black stays black, white stays white (no offset escapes the clamp).
    assert_eq!(psx_dither::dither_component(0, 1, 1), 0);
    assert_eq!(psx_dither::dither_component(255, 1, 1), 255);
}

#[test]
fn dither_varies_across_the_4x4_cell() {
    // A mid-grey that sits between two 5-bit levels must resolve to
    // different quantized values across the dither cell - that spatial
    // variation IS the dithering. Pick a value off the 5-bit grid.
    let c8 = 134; // straddles the 5-bit boundary at 136 (134-4=130, 134+3=137)
    let mut seen = std::collections::HashSet::new();
    for y in 0..4u32 {
        for x in 0..4u32 {
            seen.insert(psx_dither::dither_component(c8, x, y));
        }
    }
    assert!(seen.len() >= 2, "dither produced no spatial variation");
}

#[test]
fn dither_rgb_disabled_path_is_identity_in_shader_only() {
    // The CPU helper always dithers; the *shader* gates on enable. Here
    // we just confirm the CPU triple path stays in range and quantizes.
    let out = psx_dither::dither_rgb([0.5, 0.25, 1.0], 2, 3);
    for c in out {
        assert!((0.0..=1.0).contains(&c));
    }
}

/// Every shaded 3D shader (with the dither helper prepended) must parse
/// and pass naga validation - this is the GPU-free guard that the WGSL
/// edits are well-formed, since the render pipelines can't build in CI.
#[test]
fn psx_shaders_parse_and_validate() {
    use wgpu::naga;
    let sources = [
        ("mesh", compose_psx_shader(MESH_SHADER_SRC)),
        (
            "textured_mesh",
            compose_psx_shader(TEXTURED_MESH_SHADER_SRC),
        ),
        ("vram_mesh", compose_psx_shader(VRAM_MESH_SHADER_SRC)),
        ("color_mesh", compose_psx_shader(COLOR_MESH_SHADER_SRC)),
        // Scene-pipeline variants: same bodies with the REAL point-light
        // layer (group-2 lights + shadow bindings) in place of the stub.
        (
            "scene_vram_mesh",
            compose_scene_lit_shader(VRAM_MESH_SHADER_SRC),
        ),
        (
            "scene_color_mesh",
            compose_scene_lit_shader(COLOR_MESH_SHADER_SRC),
        ),
        // Depth-only shadow pass (vertex stage only).
        ("shadow", SHADOW_MESH_SHADER_SRC.to_string()),
        ("glow", GLOW_SHADER_SRC.to_string()),
        // Screen-space 2D overlay pass (POLY_FT4 + flat quads). No dither
        // helper - it samples raw VRAM texels and modulates in NDC.
        ("screen_overlay", screen_overlay_shader_src()),
    ];
    for (name, src) in sources {
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("{name} shader failed to parse: {e:?}"));
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        validator
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name} shader failed to validate: {e:?}"));
    }
}

/// The VRAM-mesh and colour-mesh shaders must expose the blend-pass
/// entry points the semi-transparency pipelines compile against.
#[test]
fn vram_shader_has_blend_entry_points() {
    for entry in [
        "fs_main",
        "fs_blend_half",
        "fs_blend",
        "fs_blend_sub",
        "fs_blend_quarter",
    ] {
        assert!(
            VRAM_MESH_SHADER_SRC.contains(&format!("fn {entry}(")),
            "vram shader missing entry point {entry}"
        );
        assert!(
            COLOR_MESH_SHADER_SRC.contains(&format!("fn {entry}(")),
            "color mesh shader missing entry point {entry}"
        );
    }
}

/// Semi-transparency (ABE) blending is gated on `flags.y` (the `set_semi_blend`
/// toggle, default on), NOT on `psx_params.z` (the `psx_mode` UV-snap flag).
/// This decoupling is what lets field water / glass / effects blend in the
/// clean render without pulling in the strict-PS1 vertex jitter + dither. If a
/// refactor re-couples them, the shipped port draws ABE prims opaque again (the
/// harsh "solid water" fountain), so guard the gate at the source level - the
/// GPU-free companion to the naga-validation test.
#[test]
fn semi_transparency_defer_is_gated_on_flags_y_not_psx_mode() {
    // The STP / ABE defer that hands blended fragments to the blend pass keys
    // off flags.y in both shaders.
    assert!(
        VRAM_MESH_SHADER_SRC
            .contains("u.flags.y >= 0.5 && ((tsb & 0x8000u) != 0u || u.flags.y >= 1.5)"),
        "vram shader: semi-transparency defer must gate on flags.y"
    );
    assert!(
        COLOR_MESH_SHADER_SRC
            .contains("u.flags.y >= 0.5 && ((in.blend & 0x8000u) != 0u || u.flags.y >= 1.5)"),
        "color mesh shader: semi-transparency defer must gate on flags.y"
    );
    // And it must NOT ride the psx_params.z (UV-snap) flag any more - that flag
    // stays reserved for the vertex snap so the two can be toggled apart.
    assert!(
        !VRAM_MESH_SHADER_SRC.contains("psx_params.z >= 0.5 && (tsb & 0x8000u)"),
        "vram shader: semi defer must not re-couple to psx_params.z"
    );
    assert!(
        !COLOR_MESH_SHADER_SRC.contains("psx_params.z >= 0.5 && (in.blend & 0x8000u)"),
        "color mesh shader: semi defer must not re-couple to psx_params.z"
    );
    // The vertex-snap gate itself still uses psx_params.z (unchanged).
    assert!(
        VRAM_MESH_SHADER_SRC.contains("psx_params.z >= 0.5"),
        "vram shader: UV-snap gate should still read psx_params.z"
    );
}

#[test]
fn psx_blend_semi_bit_matches_tmd_packing() {
    // `legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT` packs the prim ABE
    // flag into TSB bit 15; the renderer-side mirror must agree (the
    // crates deliberately don't depend on each other).
    assert_eq!(psx_blend::TSB_SEMI_TRANSPARENT_BIT, 0x8000);
    assert!(psx_blend::prim_semi_transparent(0x8000));
    assert!(psx_blend::prim_semi_transparent(0x801A));
    assert!(!psx_blend::prim_semi_transparent(0x001A));
    assert!(!psx_blend::prim_semi_transparent(0x7FFF));
}

#[test]
fn psx_blend_abr_mode_extracts_tsb_bits_5_6() {
    for mode in 0u16..4 {
        // ABR sits in bits 5..=6, independent of page / depth bits.
        assert_eq!(psx_blend::abr_mode(mode << 5), mode as u8);
        assert_eq!(psx_blend::abr_mode(0x8F1F | (mode << 5)), mode as u8);
    }
}

#[test]
fn psx_blend_src_scale_halves_mode_0_and_quarters_mode_3() {
    assert_eq!(psx_blend::src_shader_scale(0), 0.5);
    assert_eq!(psx_blend::src_shader_scale(1), 1.0);
    assert_eq!(psx_blend::src_shader_scale(2), 1.0);
    assert_eq!(psx_blend::src_shader_scale(3), 0.25);
}

/// Evaluate one wgpu blend factor as used by [`psx_blend::blend_state`]
/// (none of the selected factors depend on the source/dest colour).
fn eval_factor(f: wgpu::BlendFactor) -> f32 {
    match f {
        wgpu::BlendFactor::One => 1.0,
        wgpu::BlendFactor::Zero => 0.0,
        wgpu::BlendFactor::Constant => psx_blend::MODE0_BLEND_CONSTANT as f32,
        other => panic!("unexpected blend factor {other:?}"),
    }
}

/// Fixed-function blend evaluator: `op(src*src_factor, dst*dst_factor)`
/// clamped to the normalized target range, exactly what the GPU ROP does.
fn eval_blend(comp: wgpu::BlendComponent, dst: f32, src: f32) -> f32 {
    let s = src * eval_factor(comp.src_factor);
    let d = dst * eval_factor(comp.dst_factor);
    let v = match comp.operation {
        wgpu::BlendOperation::Add => d + s,
        wgpu::BlendOperation::ReverseSubtract => d - s,
        other => panic!("unexpected blend op {other:?}"),
    };
    v.clamp(0.0, 1.0)
}

/// blend_state(mode) + the shader-side foreground pre-scale must
/// reproduce the PSX equations (0.5B+0.5F / B+F / B-F / B+0.25F)
/// for every ABR mode, including the clamped corners.
#[test]
fn psx_blend_states_reproduce_psx_equations() {
    let samples = [
        (0.0f32, 0.0f32),
        (0.25, 0.5),
        (0.5, 0.25),
        (1.0, 1.0), // clamps modes 1 and 0's unclamped sum
        (0.1, 0.9), // clamps mode 2 (B - F < 0)
        (0.75, 0.75),
    ];
    for mode in 0u8..4 {
        let state = psx_blend::blend_state(mode);
        // Alpha always replaces - the surface alpha is unused.
        assert_eq!(state.alpha.src_factor, wgpu::BlendFactor::One);
        assert_eq!(state.alpha.dst_factor, wgpu::BlendFactor::Zero);
        assert_eq!(state.alpha.operation, wgpu::BlendOperation::Add);
        for (b, f) in samples {
            // The blend-pass fragment shader outputs F * src_shader_scale.
            let shader_out = f * psx_blend::src_shader_scale(mode);
            let got = eval_blend(state.color, b, shader_out);
            let want = psx_blend::blend_apply(mode, b, f);
            assert!(
                (got - want).abs() < 1e-6,
                "mode {mode} B={b} F={f}: pipeline gives {got}, PSX wants {want}"
            );
        }
    }
}

/// Per-corner positions for `n` triangles: triangle `k` sits at
/// `z = zs[k]` with corners spread in x so its centroid is
/// `(1, 0, zs[k])`.
fn tri_positions(zs: &[f32]) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    for &z in zs {
        out.push([0.0, 0.0, z]);
        out.push([1.0, 0.0, z]);
        out.push([2.0, 0.0, z]);
    }
    out
}

/// The corner record [`tri_positions`] gives a lone triangle at `z`: its
/// three corners, the third repeated.
fn tri_corners(z: f32) -> [[f32; 3]; 4] {
    [[0.0, 0.0, z], [1.0, 0.0, z], [2.0, 0.0, z], [2.0, 0.0, z]]
}

/// MVP whose clip-space `w` row maps `w = z + d` - a minimal
/// perspective-like matrix that makes depth keys easy to predict.
fn z_to_w_mvp(d: f32) -> Mat4 {
    Mat4::from_cols(
        glam::Vec4::new(1.0, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 1.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, 1.0, 1.0),
        glam::Vec4::new(0.0, 0.0, 0.0, d),
    )
}

#[test]
fn psx_blend_append_semi_tail_buckets_per_mode() {
    // 4 prims x 3 per-corner verts: opaque, semi ABR 0, semi ABR 2,
    // semi ABR 3 (in that order).
    let semi = psx_blend::TSB_SEMI_TRANSPARENT_BIT;
    let mut cba_tsb = Vec::new();
    for tsb in [0x001Au16, semi, semi | (2 << 5), semi | (3 << 5)] {
        cba_tsb.extend_from_slice(&[[0u16, tsb]; 3]);
    }
    let indices: Vec<u32> = (0..12).collect();
    let positions = tri_positions(&[1.0, 2.0, 3.0, 4.0]);
    let (out, ranges, prims) = psx_blend::append_semi_tail(&indices, &cba_tsb, &positions, &[]);
    // Original indices untouched at the front (the opaque pass range).
    assert_eq!(&out[..12], indices.as_slice());
    // Tail: 3 semi triangles bucketed per ABR mode, mode 1 empty.
    assert_eq!(ranges[0], (12, 3));
    assert_eq!(ranges[1], (15, 0));
    assert_eq!(ranges[2], (15, 3));
    assert_eq!(ranges[3], (18, 3));
    assert_eq!(&out[12..15], &[3, 4, 5]);
    assert_eq!(&out[15..18], &[6, 7, 8]);
    assert_eq!(&out[18..21], &[9, 10, 11]);
    assert_eq!(out.len(), 21);
    // Per-prim metadata: original mesh order (not bucket order), each
    // pointing at its slot in the mode tail, centroid = corner average.
    assert_eq!(
        prims,
        vec![
            psx_blend::SemiPrim {
                corners: tri_corners(2.0),
                corner_count: 3,
                links_at_mean: false,
                ordinal: 1,
                mode: 0,
                first_index: 12,
                wraps: false,
            },
            psx_blend::SemiPrim {
                corners: tri_corners(3.0),
                corner_count: 3,
                links_at_mean: false,
                ordinal: 2,
                mode: 2,
                first_index: 15,
                wraps: false,
            },
            psx_blend::SemiPrim {
                corners: tri_corners(4.0),
                corner_count: 3,
                links_at_mean: false,
                ordinal: 3,
                mode: 3,
                first_index: 18,
                wraps: false,
            },
        ]
    );
}

#[test]
fn psx_blend_append_semi_tail_same_mode_prims_get_distinct_tail_slots() {
    // 3 semi prims all on ABR mode 0: their tail triangles must land at
    // consecutive first_index slots (12, 15, 18), in mesh order.
    let semi = psx_blend::TSB_SEMI_TRANSPARENT_BIT;
    let cba_tsb = vec![[0u16, semi]; 9];
    let indices: Vec<u32> = (0..9).collect();
    let positions = tri_positions(&[5.0, 6.0, 7.0]);
    let (out, ranges, prims) = psx_blend::append_semi_tail(&indices, &cba_tsb, &positions, &[]);
    assert_eq!(out.len(), 18);
    assert_eq!(ranges[0], (9, 9));
    let firsts: Vec<u32> = prims.iter().map(|p| p.first_index).collect();
    assert_eq!(firsts, vec![9, 12, 15]);
    let zs: Vec<f32> = prims.iter().map(|p| p.corners[0][2]).collect();
    assert_eq!(zs, vec![5.0, 6.0, 7.0]);
    // Each prim's tail slot holds its own triangle's indices.
    assert_eq!(&out[9..12], &[0, 1, 2]);
    assert_eq!(&out[12..15], &[3, 4, 5]);
    assert_eq!(&out[15..18], &[6, 7, 8]);
}

#[test]
fn psx_blend_append_semi_tail_all_opaque_is_identity() {
    let cba_tsb = vec![[0u16, 0x001Au16]; 6];
    let indices: Vec<u32> = vec![0, 1, 2, 3, 4, 5];
    let positions = tri_positions(&[1.0, 2.0]);
    let (out, ranges, prims) = psx_blend::append_semi_tail(&indices, &cba_tsb, &positions, &[]);
    assert_eq!(out, indices);
    assert_eq!(ranges, [(6, 0); 4]);
    assert!(prims.is_empty());
}

/// The per-prim depth key must follow the renderer's existing depth
/// convention: the clip-space `w` of a point under the draw MVP. For
/// the model origin that is exactly `mvp.w_axis.w` (the old per-draw
/// key), and by linearity the centroid's key equals the average of the
/// corner keys (PSX OT avg-Z binning).
#[test]
fn psx_blend_prim_depth_key_matches_origin_and_vertex_average() {
    let mvp = Mat4::from_cols(
        glam::Vec4::new(0.5, 1.0, -2.0, 0.25),
        glam::Vec4::new(3.0, -1.5, 0.5, -1.0),
        glam::Vec4::new(0.0, 2.0, 1.0, 4.0),
        glam::Vec4::new(7.0, -3.0, 2.0, 11.0),
    );
    // Origin key = w_axis.w, the previous per-draw ordering key.
    assert_eq!(psx_blend::prim_depth_key(&mvp, [0.0; 3]), mvp.w_axis.w);
    let corners = [[1.0f32, 2.0, 3.0], [-4.0, 0.5, 2.0], [6.0, -1.0, 7.0]];
    let centroid = [
        (corners[0][0] + corners[1][0] + corners[2][0]) / 3.0,
        (corners[0][1] + corners[1][1] + corners[2][1]) / 3.0,
        (corners[0][2] + corners[1][2] + corners[2][2]) / 3.0,
    ];
    let avg_of_keys = corners
        .iter()
        .map(|&c| {
            let v = mvp * glam::Vec4::new(c[0], c[1], c[2], 1.0);
            v.w
        })
        .sum::<f32>()
        / 3.0;
    let key = psx_blend::prim_depth_key(&mvp, centroid);
    assert!(
        (key - avg_of_keys).abs() < 1e-4,
        "centroid key {key} != avg of corner keys {avg_of_keys}"
    );
    // And the key really is the clip w of the centroid.
    let clip = mvp * glam::Vec4::new(centroid[0], centroid[1], centroid[2], 1.0);
    assert!((key - clip.w).abs() < 1e-5);
}

/// Two overlapping draws whose semi prims interleave in depth: the
/// sorted blend list must be globally back-to-front per PRIM, an order
/// no per-draw sort can produce.
#[test]
fn psx_blend_list_orders_prims_back_to_front_across_draws() {
    let semi = psx_blend::TSB_SEMI_TRANSPARENT_BIT;
    // Draw A (textured): two mode-0 semi prims at view depths 5 and 25.
    let cba_tsb = vec![[0u16, semi]; 6];
    let idx: Vec<u32> = (0..6).collect();
    let (_, _, prims_a) =
        psx_blend::append_semi_tail(&idx, &cba_tsb, &tri_positions(&[5.0, 25.0]), &[]);
    // Draw B (untextured): two mode-0 semi prims at view depths 11
    // and 19 - interleaving with A's.
    let blend = vec![psx_blend::pack_blend_word(true, 0); 6];
    let (_, _, prims_b) =
        psx_blend::append_semi_tail_words(&idx, &blend, &tri_positions(&[11.0, 19.0]), &[]);
    let mvp = z_to_w_mvp(0.0);
    let mut list = Vec::new();
    psx_blend::push_draw_prims(&mut list, false, 0, &mvp, &prims_a);
    psx_blend::push_draw_prims(&mut list, true, 1, &mvp, &prims_b);
    psx_blend::sort_blend_list(&mut list);
    // Globally far-to-near: 25 (A), 19 (B), 11 (B), 5 (A).
    let got: Vec<(bool, u32, f32)> = list
        .iter()
        .map(|e| (e.untextured, e.draw_index, e.key))
        .collect();
    assert_eq!(
        got,
        vec![
            (false, 0, 25.0),
            (true, 1, 19.0),
            (true, 1, 11.0),
            (false, 0, 5.0),
        ]
    );
    // Keys are strictly non-increasing = back-to-front per prim.
    assert!(list.windows(2).all(|w| w[0].key >= w[1].key));
    // A per-draw key (the draw origin, w_axis.w = 0 for both) could
    // never interleave these - the per-prim keys are what separate them.
    // NaN keys still sort deterministically (farthest first).
    let mut with_nan = list.clone();
    with_nan.push(psx_blend::BlendListEntry {
        key: f32::NAN,
        seq: 99,
        untextured: false,
        draw_index: 7,
        mode: 0,
        first_index: 0,
        count: 3,
        wraps: false,
    });
    psx_blend::sort_blend_list(&mut with_nan);
    assert_eq!(with_nan[0].draw_index, 7);
}

/// Equal depth keys = one ordering-table bucket. Retail OT buckets are
/// LIFO (`AddPrim` prepends, `DrawOTag` walks head-first), so within a
/// bucket later-submitted prims draw FIRST.
#[test]
fn psx_blend_list_equal_depth_bucket_is_lifo() {
    let semi = psx_blend::TSB_SEMI_TRANSPARENT_BIT;
    let cba_tsb = vec![[0u16, semi]; 6];
    let idx: Vec<u32> = (0..6).collect();
    // Both draws' prims all sit at the same depth (z = 8).
    let (_, _, prims) =
        psx_blend::append_semi_tail(&idx, &cba_tsb, &tri_positions(&[8.0, 8.0]), &[]);
    let mvp = z_to_w_mvp(0.0);
    let mut list = Vec::new();
    psx_blend::push_draw_prims(&mut list, false, 0, &mvp, &prims);
    psx_blend::push_draw_prims(&mut list, false, 1, &mvp, &prims);
    psx_blend::sort_blend_list(&mut list);
    // 4 entries, all key 8: submission order was seq 0,1 (draw 0) then
    // seq 2,3 (draw 1); LIFO draws seq 3,2,1,0.
    let seqs: Vec<u32> = list.iter().map(|e| e.seq).collect();
    assert_eq!(seqs, vec![3, 2, 1, 0]);
    let draws: Vec<u32> = list.iter().map(|e| e.draw_index).collect();
    assert_eq!(draws, vec![1, 1, 0, 0]);
}

/// Drawn by entry, the list keys a primitive at its integer ordering-table
/// entry and draws one entry's last-linked first, by the draw's place in the
/// link order, not its place in the list. A quad's two triangles stay
/// together in index order.
#[test]
fn a_linked_blend_list_draws_an_entry_last_linked_first() {
    let semi = psx_blend::TSB_SEMI_TRANSPARENT_BIT;
    // A quad, its corners `z` deep.
    let quad = |z: f32| {
        let positions = [[0.0, 0.0, z], [1.0, 0.0, z], [0.0, 1.0, z], [1.0, 1.0, z]];
        let idx = [0u32, 1, 2, 1, 3, 2];
        let plan = legaia_render_kernels::prim_near_reject::prim_corner_plan(4, &idx);
        psx_blend::append_semi_tail(&idx, &[[0u16, semi]; 4], &positions, &plan).2
    };
    let link = |base| psx_blend::LinkDraw {
        base,
        deeper: 0,
        far_corner: false,
        sz_per_w: 1.0,
        ot_shift: 2,
    };
    let mvp = z_to_w_mvp(0.0);
    let mut list = Vec::new();
    // Entry 2 spans `32..48`: the deeper mean of the two was linked first.
    psx_blend::push_linked_draw_prims(&mut list, false, 0, &mvp, &quad(33.0), &link(7));
    psx_blend::push_linked_draw_prims(&mut list, false, 1, &mvp, &quad(47.0), &link(3));
    psx_blend::push_linked_draw_prims(&mut list, false, 2, &mvp, &quad(48.0), &link(0));
    psx_blend::sort_blend_list(&mut list);
    let got: Vec<(u32, u32)> = list.iter().map(|e| (e.draw_index, e.first_index)).collect();
    assert_eq!(got, [(2, 6), (2, 9), (0, 6), (0, 9), (1, 6), (1, 9)]);
}

/// Sorted-run coalescing: consecutive entries from the same draw +
/// mode with contiguous tail triangles merge into one indexed draw;
/// any change of draw, mode, or contiguity splits the run.
#[test]
fn psx_blend_coalesce_merges_contiguous_tail_runs() {
    let semi = psx_blend::TSB_SEMI_TRANSPARENT_BIT;
    // One draw, 3 mode-0 semi prims at strictly descending depth so the
    // sort keeps tail order and the runs stay contiguous, plus a
    // mode-2 prim in between depths that splits the run.
    let cba_tsb = vec![
        [0u16, semi],
        [0, semi],
        [0, semi],
        [0, semi],
        [0, semi],
        [0, semi],
        [0, semi | (2 << 5)],
        [0, semi | (2 << 5)],
        [0, semi | (2 << 5)],
        [0, semi],
        [0, semi],
        [0, semi],
    ];
    let idx: Vec<u32> = (0..12).collect();
    // Depths: 40, 30, (mode 2) 20, 10.
    let (_, ranges, prims) = psx_blend::append_semi_tail(
        &idx,
        &cba_tsb,
        &tri_positions(&[40.0, 30.0, 20.0, 10.0]),
        &[],
    );
    // Mode-0 tail holds prims 0,1,3; mode-2 tail holds prim 2.
    assert_eq!(ranges[0], (12, 9));
    assert_eq!(ranges[2], (21, 3));
    let mvp = z_to_w_mvp(0.0);
    let mut list = Vec::new();
    psx_blend::push_draw_prims(&mut list, false, 0, &mvp, &prims);
    psx_blend::sort_blend_list(&mut list);
    let mut runs: Vec<(u8, u32, u32)> = Vec::new();
    psx_blend::coalesce_sorted(&list, |head, start, count| {
        runs.push((head.mode, start, count));
    });
    // 40 + 30 are contiguous mode-0 tail slots (12, 15) -> one run of
    // 6 indices; then the mode-2 prim at 20 (tail 21); then the last
    // mode-0 prim at 10 (tail 18, not contiguous with the first run).
    assert_eq!(runs, vec![(0, 12, 6), (2, 21, 3), (0, 18, 3)]);
}

/// Coalescing never merges across draw boundaries even when tail
/// indices happen to line up.
#[test]
fn psx_blend_coalesce_splits_on_draw_change() {
    let entries = [
        psx_blend::BlendListEntry {
            key: 9.0,
            seq: 0,
            untextured: false,
            draw_index: 0,
            mode: 0,
            first_index: 12,
            count: 3,
            wraps: false,
        },
        psx_blend::BlendListEntry {
            key: 8.0,
            seq: 1,
            untextured: false,
            draw_index: 1,
            mode: 0,
            first_index: 15,
            count: 3,
            wraps: false,
        },
        psx_blend::BlendListEntry {
            key: 7.0,
            seq: 2,
            untextured: true,
            draw_index: 1,
            mode: 0,
            first_index: 18,
            count: 3,
            wraps: false,
        },
    ];
    let mut runs = Vec::new();
    psx_blend::coalesce_sorted(&entries, |head, start, count| {
        runs.push((head.untextured, head.draw_index, start, count));
    });
    assert_eq!(
        runs,
        vec![(false, 0, 12, 3), (false, 1, 15, 3), (true, 1, 18, 3)]
    );
}

/// `pack_blend_word` must round-trip through the extractors the blend
/// pass uses, and must agree bit-for-bit with the TSB packing the
/// textured path rides (ABE bit 15, ABR bits 5..=6).
#[test]
fn psx_blend_pack_blend_word_round_trips() {
    for abr in 0u8..4 {
        let semi = psx_blend::pack_blend_word(true, abr);
        assert!(psx_blend::prim_semi_transparent(semi));
        assert_eq!(psx_blend::abr_mode(semi), abr);
        assert_eq!(semi, 0x8000 | ((abr as u16) << 5));
        let opaque = psx_blend::pack_blend_word(false, abr);
        assert!(!psx_blend::prim_semi_transparent(opaque));
        assert_eq!(psx_blend::abr_mode(opaque), abr);
    }
    // Out-of-range ABR is masked to 2 bits.
    assert_eq!(psx_blend::abr_mode(psx_blend::pack_blend_word(true, 7)), 3);
}

/// The word-slice variant (untextured colour-mesh path) must bucket
/// identically to `append_semi_tail` given equivalent per-vertex words.
#[test]
fn psx_blend_append_semi_tail_words_buckets_per_mode() {
    // 4 prims x 3 per-corner verts: opaque, semi ABR 0, semi ABR 2,
    // semi ABR 3 (in that order) - the colour-mesh packing of the
    // textured test's TSB values.
    let mut blend = Vec::new();
    for (abe, abr) in [(false, 0u8), (true, 0), (true, 2), (true, 3)] {
        blend.extend_from_slice(&[psx_blend::pack_blend_word(abe, abr); 3]);
    }
    let indices: Vec<u32> = (0..12).collect();
    let positions = tri_positions(&[1.0, 2.0, 3.0, 4.0]);
    let (out, ranges, prims) = psx_blend::append_semi_tail_words(&indices, &blend, &positions, &[]);
    // Original indices untouched at the front (the opaque pass range).
    assert_eq!(&out[..12], indices.as_slice());
    assert_eq!(ranges[0], (12, 3));
    assert_eq!(ranges[1], (15, 0));
    assert_eq!(ranges[2], (15, 3));
    assert_eq!(ranges[3], (18, 3));
    assert_eq!(&out[12..15], &[3, 4, 5]);
    assert_eq!(&out[15..18], &[6, 7, 8]);
    assert_eq!(&out[18..21], &[9, 10, 11]);

    // Cross-check against the textured-path partitioner on the same data.
    let cba_tsb: Vec<[u16; 2]> = blend.iter().map(|&w| [0u16, w]).collect();
    let (out_tsb, ranges_tsb, prims_tsb) =
        psx_blend::append_semi_tail(&indices, &cba_tsb, &positions, &[]);
    assert_eq!(out, out_tsb);
    assert_eq!(ranges, ranges_tsb);
    assert_eq!(prims, prims_tsb);
}

#[test]
fn psx_blend_append_semi_tail_words_all_opaque_is_identity() {
    let blend = vec![psx_blend::pack_blend_word(false, 1); 6];
    let indices: Vec<u32> = vec![0, 1, 2, 3, 4, 5];
    let positions = tri_positions(&[1.0, 2.0]);
    let (out, ranges, prims) = psx_blend::append_semi_tail_words(&indices, &blend, &positions, &[]);
    assert_eq!(out, indices);
    assert_eq!(ranges, [(6, 0); 4]);
    assert!(prims.is_empty());
}

/// Two prims at one depth reached through two matrix chains share a
/// bucket: the key is snapped to a whole `SZ`, so a thousandth of float
/// noise does not reorder them, and the bucket's LIFO order puts the first
/// submitted on top (`opdeene`'s caption face over its shadow).
#[test]
fn psx_blend_snapped_keys_share_a_bucket() {
    assert_eq!(psx_blend::snap_depth_key(791.999), 792.0);
    assert_eq!(psx_blend::snap_depth_key(792.0), 792.0);
    assert_eq!(psx_blend::snap_depth_key(10.6), 11.0);
    assert!(psx_blend::snap_depth_key(f32::NAN).is_nan());
    let entry = |key: f32, seq: u32, mode: u8| psx_blend::BlendListEntry {
        key: psx_blend::snap_depth_key(key),
        seq,
        untextured: false,
        draw_index: seq,
        mode,
        first_index: seq * 3,
        count: 3,
        wraps: false,
    };
    // Face (additive) first, shadow (subtractive) second, the shadow's key
    // a hair nearer.
    let mut list = vec![entry(792.0, 0, 1), entry(791.999, 1, 2)];
    psx_blend::sort_blend_list(&mut list);
    let order: Vec<u8> = list.iter().map(|e| e.mode).collect();
    assert_eq!(order, vec![2, 1], "shadow first, face on top");
}

#[test]
fn hybrid_tsb_reduces_to_the_colour_mesh_blend_word() {
    // An opaque prim stays opaque; an ABE prim with TSB 0 (`pack_tsb_semi(0, true)`) is the word
    // `tmd_to_color_mesh` emits; the Baka afterimage's rewritten TSB (ABE +
    // ABR 1 over a texpage) keeps ABE and ABR and drops the page bits. A
    // Gouraud packet keeps its kind, which dithers a fill of one colour, and a
    // face of a two-sided pair its tag.
    let words = psx_blend::blend_words_of_tsb(&[
        [0x1234, 0x0017],
        [0, psx_blend::TSB_SEMI_TRANSPARENT_BIT],
        [0, 0x8000 | (1 << 5) | 0x0017],
        [0, psx_blend::BLEND_GOURAUD_BIT],
        [
            0,
            psx_blend::BLEND_GOURAUD_BIT | psx_blend::TSB_SEMI_TRANSPARENT_BIT,
        ],
        [psx_blend::CBA_DOUBLE_SIDED_BIT | 0x1234, 0],
    ]);
    assert_eq!(
        words,
        vec![
            0,
            psx_blend::pack_blend_word(true, 0),
            psx_blend::pack_blend_word(true, 1),
            psx_blend::BLEND_GOURAUD_BIT,
            psx_blend::BLEND_GOURAUD_BIT | psx_blend::pack_blend_word(true, 0),
            // `legaia_tmd::mesh::BLEND_DOUBLE_SIDED_BIT`.
            0x4000,
        ]
    );
}

/// A draw whose colour word forces ABE blends its whole opaque range as one
/// run in the forced mode (`FUN_80043390` ORs the word's top byte into every
/// packet), keyed at its centre among the other semi prims.
#[test]
fn a_forced_draw_blends_its_whole_range_in_one_run() {
    let mvp = glam::Mat4::IDENTITY;
    let mut list = Vec::new();
    psx_blend::push_forced_draw(&mut list, false, 2, &mvp, [0.0, 0.0, 5.0], 3, 36);
    psx_blend::push_forced_draw(&mut list, true, 0, &mvp, [0.0, 0.0, 1.0], 1, 0);
    assert_eq!(list.len(), 1, "an empty mesh pushes nothing");
    let mut runs = Vec::new();
    psx_blend::coalesce_sorted(&list, |head, start, count| {
        runs.push((head.draw_index, head.mode, start, count));
    });
    assert_eq!(runs, vec![(2, 3, 0, 36)]);
}

/// One channel through [`psx_blend::blend_state`] on an 8-bit UNORM target in
/// PSX mode: the blender's float sum rounded to the nearest level, the way
/// the target stores it. `term` is the shader's foreground term in levels.
fn psx_target_blend(mode: u8, b8: u8, term: f32) -> u8 {
    let c = psx_blend::blend_state(mode).color;
    let k = psx_blend::MODE0_PSX_BLEND_CONSTANT as f32;
    let fac = |x: wgpu::BlendFactor| match x {
        wgpu::BlendFactor::One => 1.0,
        wgpu::BlendFactor::Constant => k,
        other => panic!("unexpected blend factor {other:?}"),
    };
    let (b, f) = (f32::from(b8) / 255.0, term / 255.0);
    let v = match c.operation {
        wgpu::BlendOperation::Add => b * fac(c.dst_factor) + f * fac(c.src_factor),
        wgpu::BlendOperation::ReverseSubtract => b * fac(c.dst_factor) - f * fac(c.src_factor),
        other => panic!("unexpected blend op {other:?}"),
    };
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Every 8-bit level a PSX-mode framebuffer channel can hold for a 5-bit
/// value `b5`: the dither's `(b5 << 3) | (b5 >> 2)` and every low-bits
/// remainder a blend leaves, `8 * b5 ..= 8 * b5 + 7`.
fn bin_levels(b5: u8) -> impl Iterator<Item = u8> {
    (0u8..8).map(move |x| b5 * 8 + x)
}

/// The console rule: each mode's term over every background level of every
/// 5-bit bin lands in the bin of the GPU's own 5-bit result, and stays a
/// level the next blend can read as that bin.
#[test]
fn psx_mode_blend_terms_land_the_gpus_5_bit_result() {
    for mode in 0u8..4 {
        for b5 in 0u8..32 {
            for b8 in bin_levels(b5) {
                for f5 in 0u8..32 {
                    let out = psx_target_blend(mode, b8, psx_blend::gpu_term(mode, f5));
                    let want = psx_blend::gpu_blend5(mode, b5, f5);
                    assert_eq!(
                        out >> 3,
                        want,
                        "mode {mode} B={b8} (b5 {b5}) F5={f5}: target holds {out}"
                    );
                }
            }
        }
    }
}

/// The PCSX-Redux rule: the flat term halves (mode 0) or quarters (mode 3)
/// each side before the sum, and the dithered term reproduces that
/// emulator's 8-bit sum and its round-up dither, at every offset.
#[test]
fn psx_mode_blend_terms_land_the_pcsx_redux_result() {
    for mode in 0u8..4 {
        for b5 in 0u8..32 {
            for b8 in bin_levels(b5) {
                for f5 in 0u8..32 {
                    let out = psx_target_blend(mode, b8, psx_blend::pcsx_flat_term(mode, f5));
                    assert_eq!(
                        out >> 3,
                        psx_blend::pcsx_blend5(mode, b5, f5),
                        "flat mode {mode} B={b8} F5={f5}"
                    );
                }
                for m8 in 0u16..=psx_blend::PCSX_MODULATE_MAX {
                    for d in 0u8..8 {
                        let term = psx_blend::pcsx_dithered_term(mode, m8, d);
                        let out = psx_target_blend(mode, b8, term);
                        assert_eq!(
                            out >> 3,
                            psx_blend::pcsx_dithered5(mode, b5, m8, d),
                            "dithered mode {mode} B={b8} m8={m8} d={d}"
                        );
                    }
                }
            }
        }
    }
}

/// The dance hall's drop shadow (renderer.md, the field drop shadow): a
/// `POLY_FT4` of grey `3` over a floor at `3`, ABR `0`. The console averages
/// (`3`), and so does the PCSX-Redux software GPU on a textured polygon's
/// pixel pairs (`getTextureTransColShade32`); its halving rule (`2`) is the
/// sprites' and the untextured polygons'.
#[test]
fn the_drop_shadow_blob_leaves_a_floor_at_3_where_it_was() {
    assert_eq!(psx_blend::gpu_blend5(0, 3, 3), 3);
    assert_eq!(psx_blend::pcsx_blend5(0, 3, 3), 2);
    // Grey 3 as the dither writes it, `(3 << 3) | (3 >> 2)`.
    let floor = 24;
    assert_eq!(
        psx_target_blend(0, floor, psx_blend::gpu_term(0, 3)) >> 3,
        3
    );
    assert_eq!(
        psx_target_blend(0, floor, psx_blend::pcsx_flat_term(0, 3)) >> 3,
        2
    );
}

/// The 15-bit scanout reads every level of a 5-bit bin as the dither's
/// expansion of that bin, so a blended channel and an opaque one holding the
/// same 5-bit value present alike.
#[test]
fn the_15_bit_scanout_reads_a_bin_as_its_expansion() {
    for b5 in 0u8..32 {
        let e8 = (b5 << 3) | (b5 >> 2);
        for v in bin_levels(b5) {
            assert_eq!(psx_blend::scanout15(v), e8);
        }
    }
}

/// The play page's screen-primitive fragment shader (`FS_SCREEN_PRIM` in
/// `play-app.js`), which carries the blend half's 5-bit terms, compiles: the
/// page has no other gate on it before a browser runs it.
#[test]
fn the_page_screen_primitive_shader_parses() {
    use super::page_glsl::{es300_to_450, parse_glsl, template};
    let consts = screen_prim_page_consts();
    let src = es300_to_450(&template(&consts, "FS_SCREEN_PRIM"));
    let module = parse_glsl(&src, naga::ShaderStage::Fragment);
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("FS_SCREEN_PRIM does not validate: {e:?}"));
}

/// The constants `FS_SCREEN_PRIM` interpolates: `play-app.js`'s own over
/// `webgl-shaders.js`'s, both classic scripts sharing the page's global scope
/// (the dither matrix and `glslFloat` live in the latter).
fn screen_prim_page_consts() -> std::collections::HashMap<String, super::page_glsl::JsConst> {
    use super::page_glsl::{js_consts, site_js};
    let mut consts = js_consts(&site_js("webgl-shaders.js"));
    consts.extend(js_consts(&site_js("play-app.js")));
    consts
}

/// A Gouraud screen quad's opaque write is one rule on both hosts: the native
/// overlay shader's `fs_opaque` and the play page's `FS_SCREEN_PRIM`, each
/// evaluated at every cell of the 4x4 dither matrix for an untextured
/// `POLY_G4` and a textured `POLY_GT4`, with the rule bits the shared kernel
/// stamps (`screen_prim::psx_rule_flags`) and without them. The page's
/// framebuffer rows run bottom-up, so its `gl_FragCoord.y` is the native row
/// flipped through `u_fb_h`.
#[test]
fn both_hosts_dither_a_gouraud_screen_quads_opaque_write_alike() {
    use super::page_glsl::{es300_to_450, parse_glsl, parse_wgsl, template};
    use super::shader_eval::{Machine, Val};
    use legaia_render_kernels::screen_prim::QuadPacket;
    use legaia_render_kernels::screen_prim::{
        FLAG_GOURAUD, FLAG_TEXTURED, PsxScreenRule, dithers_opaque_write, psx_rule_flags,
    };
    let native = parse_wgsl(&screen_overlay_shader_src());
    let page = parse_glsl(
        &es300_to_450(&template(&screen_prim_page_consts(), "FS_SCREEN_PRIM")),
        naga::ShaderStage::Fragment,
    );
    const FB_H: f32 = 240.0;
    // A 15-bpp texel (tsb depth 2) for the textured case, STP clear.
    const TEXEL: u32 = 0x1A6B;
    let fetch = || Box::new(|_: &str, _: i32, _: i32| [TEXEL, 0, 0, 0]);
    let mut dithered_somewhere = false;
    for textured in [false, true] {
        for rule in [
            psx_rule_flags(PsxScreenRule::Gpu, true),
            psx_rule_flags(PsxScreenRule::Gpu, false),
        ] {
            let flags = FLAG_GOURAUD | rule | if textured { FLAG_TEXTURED } else { 0 };
            // Textured: a `/128` factor; untextured: a straight colour, a dim
            // band-wash shade whose bin the dither moves.
            let colors: &[[f32; 4]] = if textured {
                &[[0.75, 1.0, 1.25, 1.0], [0.3, 0.55, 0.9, 1.0]]
            } else {
                &[
                    [10.0 / 255.0, 5.0 / 255.0, 13.0 / 255.0, 1.0],
                    [0.5, 0.25, 0.8, 1.0],
                ]
            };
            for &color in colors {
                for y in 0..4u32 {
                    for x in 0..4u32 {
                        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                        let mut m = Machine::new(&native, fetch());
                        // Read on every path, used on none of these: a texel a pixel.
                        m.gradients
                            .insert("uv".into(), (vec![1.0, 0.0], vec![0.0, 1.0]));
                        let f = m.function("fs_opaque");
                        let names = m.struct_member_names(f.arguments[0].ty);
                        let arg = Val::Struct(
                            names
                                .iter()
                                .map(|n| match n.as_str() {
                                    "clip_pos" => Val::f(&[px, py, 1.0, 1.0]),
                                    "uv" => Val::f(&[3.0, 5.0]),
                                    "cba_tsb" => Val::u(&[0, 2 << 7]),
                                    "color" => Val::f(&color),
                                    "flags" => Val::u(&[flags]),
                                    // No packet: the host's own values.
                                    "pkt_n" => Val::u(&[0]),
                                    "pkt_r" | "pkt_g" | "pkt_b" => Val::u(&[0; 4]),
                                    n if n.starts_with("pkt_") => Val::f(&[0.0; 4]),
                                    "first_corner" => Val::f(&[1.0]),
                                    other => panic!("unstaged overlay input {other}"),
                                })
                                .collect(),
                        );
                        let out = m.call(f, vec![arg]).expect("no discard").expect("colour");
                        let want = out.floats()[..3].to_vec();

                        let mut m = Machine::new(&page, fetch());
                        m.set_uniform("u_stp_pass", Val::I(vec![0]));
                        m.set_uniform("u_semi_mode", Val::I(vec![-1]));
                        m.set_uniform("u_fb_h", Val::f(&[FB_H]));
                        m.set_global("gl_FragCoord", Val::f(&[px, FB_H - py, 0.5, 1.0]));
                        m.set_global("v_uv", Val::f(&[3.0, 5.0]));
                        m.set_global("v_cba_tsb", Val::u(&[0, 2 << 7]));
                        m.set_global("v_color", Val::f(&color));
                        m.set_global("v_flags", Val::u(&[flags]));
                        stage_page_packet(&mut m, &QuadPacket::default());
                        let main = m.function("main");
                        m.call(main, Vec::new()).expect("no discard");
                        let got = &m.global("o_color").floats()[..3];
                        for k in 0..3 {
                            assert!(
                                (got[k] - want[k]).abs() < 1e-5,
                                "textured {textured} flags {flags:#x} colour {color:?} at \
                                 ({x}, {y}) lane {k}: page {} != native {}",
                                got[k],
                                want[k]
                            );
                        }
                        if dithers_opaque_write(flags) {
                            let c8 = (color[0] * 255.0 + 0.001).floor();
                            dithered_somewhere |= !textured && (want[0] * 255.0 - c8).abs() > 0.5;
                        }
                    }
                }
            }
        }
    }
    assert!(dithered_somewhere, "the dither moved no untextured channel");
}

/// The page's flat inputs of a screen quad's packet.
fn stage_page_packet(
    m: &mut super::shader_eval::Machine,
    q: &legaia_render_kernels::screen_prim::QuadPacket,
) {
    use super::shader_eval::Val;
    let i = |v: [i16; 4]| Val::I(v.iter().map(|&c| i32::from(c)).collect());
    let b = |v: [u8; 4]| Val::u(&v.map(u32::from));
    m.set_global("v_pkt_x", i(q.x));
    m.set_global("v_pkt_y", i(q.y));
    m.set_global("v_pkt_u", b(q.u));
    m.set_global("v_pkt_v", b(q.v));
    m.set_global("v_pkt_r", b(q.r));
    m.set_global("v_pkt_g", b(q.g));
    m.set_global("v_pkt_b", b(q.b));
    m.set_global("v_pkt_n", Val::u(&[q.n]));
}

/// A clean frame's quad reads its own texels alone on both hosts: a pixel
/// centre on the quad's edge interpolates to a hair before its first texel or
/// onto the one past its last.
#[test]
fn both_hosts_keep_a_screen_quad_on_its_own_texels() {
    use super::page_glsl::{es300_to_450, parse_glsl, parse_wgsl, template};
    use super::shader_eval::{ImageFetch, Machine, Val};
    use legaia_render_kernels::screen_prim::{
        FLAG_TEXTURED, PACKET_TEXEL_CLAMP, ScreenVertex, texel_bounds,
    };
    let native = parse_wgsl(&crate::shaders::screen_overlay_shader_src());
    let page = parse_glsl(
        &es300_to_450(&template(&screen_prim_page_consts(), "FS_SCREEN_PRIM")),
        naga::ShaderStage::Fragment,
    );
    // A 15-bpp page whose texel is its own row in green and column in red.
    let fetch = || -> Box<ImageFetch> {
        Box::new(|_, x, y| [0x8000 | (y as u32 & 31) << 5 | (x as u32 & 31), 0, 0, 0])
    };
    let quad: Vec<ScreenVertex> = [[8.0, 16.0], [24.0, 16.0], [8.0, 24.0], [24.0, 24.0]]
        .into_iter()
        .map(|uv| ScreenVertex {
            pos: [0.0; 2],
            uv,
            cba_tsb: [0, 2 << 7],
            color: [1.0; 4],
            flags: FLAG_TEXTURED,
            depth: 0.0,
        })
        .collect();
    let q = texel_bounds(&quad, PACKET_TEXEL_CLAMP);
    for (uv, texel) in [
        ([7.99, 15.99], [8, 16]),
        ([8.0, 16.0], [8, 16]),
        ([15.5, 20.5], [15, 20]),
        ([23.99, 23.99], [23, 23]),
        ([24.0, 24.0], [23, 23]),
    ] {
        let mut m = Machine::new(&native, fetch());
        m.gradients
            .insert("uv".into(), (vec![0.2, 0.0], vec![0.0, 0.2]));
        let f = m.function("fs_opaque");
        let names = m.struct_member_names(f.arguments[0].ty);
        let lanes = |v: [u8; 4]| Val::f(&v.map(f32::from));
        let arg = Val::Struct(
            names
                .iter()
                .map(|n| match n.as_str() {
                    "clip_pos" => Val::f(&[4.5, 4.5, 1.0, 1.0]),
                    "uv" => Val::f(&uv),
                    "cba_tsb" => Val::u(&[0, 2 << 7]),
                    "color" => Val::f(&[1.0; 4]),
                    "flags" => Val::u(&[FLAG_TEXTURED]),
                    "pkt_n" => Val::u(&[q.n]),
                    "pkt_u" => lanes(q.u),
                    "pkt_v" => lanes(q.v),
                    "pkt_r" | "pkt_g" | "pkt_b" => Val::u(&[0; 4]),
                    n if n.starts_with("pkt_") => Val::f(&[0.0; 4]),
                    "first_corner" => Val::f(&[1.0]),
                    other => panic!("unstaged overlay input {other}"),
                })
                .collect(),
        );
        let window = m.call(f, vec![arg]).expect("no discard").expect("colour");

        let mut m = Machine::new(&page, fetch());
        m.set_uniform("u_stp_pass", Val::I(vec![0]));
        m.set_uniform("u_semi_mode", Val::I(vec![-1]));
        m.set_uniform("u_fb_h", Val::f(&[240.0]));
        m.set_global("gl_FragCoord", Val::f(&[4.5, 4.5, 0.5, 1.0]));
        m.set_global("v_uv", Val::f(&uv));
        m.set_global("v_cba_tsb", Val::u(&[0, 2 << 7]));
        m.set_global("v_color", Val::f(&[1.0; 4]));
        m.set_global("v_flags", Val::u(&[FLAG_TEXTURED]));
        stage_page_packet(&mut m, &q);
        let main = m.function("main");
        m.call(main, Vec::new()).expect("no discard");
        for (host, c) in [("window", window), ("page", m.global("o_color").clone())] {
            let read = [0, 1].map(|k| (c.floats()[k] * 31.0).round() as i32);
            assert_eq!(read, texel, "{host} at {uv:?}");
        }
    }
}

/// Both hosts run the GPU's integer interpolation over a screen quad's packet:
/// the native overlay's `gpu_fragment` (its console arm) and the page's
/// `gpuFragment` hand the rest of the shader the same texel and colour at every
/// pixel of quads whose ramps the GPU's truncated quotients move off the exact
/// plane.
#[test]
fn both_hosts_interpolate_a_screen_packet_alike() {
    use super::page_glsl::{es300_to_450, parse_glsl, parse_wgsl, template};
    use super::shader_eval::{Machine, Val};
    use legaia_render_kernels::screen_prim::{
        FLAG_GOURAUD, FLAG_TEXTURED, PsxScreenRule, QuadPacket, psx_rule_flags,
    };
    const FB_H: f32 = 240.0;
    let native = parse_wgsl(&crate::shaders::screen_overlay_shader_src());
    let page = parse_glsl(
        &es300_to_450(&template(&screen_prim_page_consts(), "FS_SCREEN_PRIM")),
        naga::ShaderStage::Fragment,
    );
    let fetch = || -> Box<super::shader_eval::ImageFetch> { Box::new(|_, _, _| [0; 4]) };
    let quads = [
        // The cast wash's band, and a scaled, skewed sheet.
        QuadPacket {
            x: [0, 319, 0, 319],
            y: [3, 3, 67, 67],
            u: [0, 255, 0, 255],
            v: [10, 10, 11, 11],
            r: [13, 13, 90, 90],
            g: [0, 0, 77, 77],
            b: [43, 43, 5, 5],
            n: 4,
        },
        QuadPacket {
            x: [20, 181, 33, 160],
            y: [40, 52, 133, 121],
            u: [63, 0, 63, 0],
            v: [0, 0, 127, 127],
            r: [128, 64, 200, 0],
            g: [128, 3, 9, 255],
            b: [0, 31, 64, 128],
            n: 4,
        },
        // A scaled popup digit, whose shared edge runs through pixels.
        QuadPacket {
            x: [40, 58, 40, 58],
            y: [60, 60, 78, 78],
            u: [0, 24, 0, 24],
            v: [8, 8, 32, 32],
            r: [128; 4],
            g: [128, 90, 60, 30],
            b: [0, 31, 64, 128],
            n: 4,
        },
        // A folded one: `v0` and `v3` on one side of `v1`-`v2`.
        QuadPacket {
            x: [60, 200, 70, 90],
            y: [50, 60, 180, 70],
            u: [0, 200, 10, 90],
            v: [0, 20, 220, 100],
            r: [128, 64, 200, 0],
            g: [128, 3, 9, 255],
            b: [0, 31, 64, 128],
            n: 4,
        },
    ];
    // The whole stage sampled, and every pixel of the digit's diagonal.
    let pixels = (0..240)
        .map(|k| (k * 37 % 320, k * 53 % 240))
        .chain((0..18).map(|k| (40 + k, 78 - k)))
        .collect::<Vec<_>>();
    for (q, first_corner) in quads.into_iter().flat_map(|q| [(q, 1.0), (q, 0.0)]) {
        for textured in [true, false] {
            let flags = FLAG_GOURAUD
                | psx_rule_flags(PsxScreenRule::Gpu, true)
                | if textured { FLAG_TEXTURED } else { 0 };
            for &(x, y) in &pixels {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let mut m = Machine::new(&native, fetch());
                // Read on every path, used on none of these: a texel a pixel.
                m.gradients
                    .insert("uv".into(), (vec![1.0, 0.0], vec![0.0, 1.0]));
                let f = m.function("gpu_fragment");
                let names = m.struct_member_names(f.arguments[0].ty);
                let fl = |v: [u8; 4]| Val::f(&v.map(f32::from));
                let by = |v: [u8; 4]| Val::u(&v.map(u32::from));
                let arg = Val::Struct(
                    names
                        .iter()
                        .map(|n| match n.as_str() {
                            "clip_pos" => Val::f(&[px, py, 1.0, 1.0]),
                            "uv" => Val::f(&[0.0, 0.0]),
                            "cba_tsb" => Val::u(&[0, 0]),
                            "color" => Val::f(&[0.0, 0.0, 0.0, 1.0]),
                            "flags" => Val::u(&[flags]),
                            "pkt_x" => Val::f(&q.x.map(f32::from)),
                            "pkt_y" => Val::f(&q.y.map(f32::from)),
                            "pkt_u" => fl(q.u),
                            "pkt_v" => fl(q.v),
                            "pkt_r" => by(q.r),
                            "pkt_g" => by(q.g),
                            "pkt_b" => by(q.b),
                            "pkt_n" => Val::u(&[q.n]),
                            // Read on a folded quad alone.
                            "first_corner" => Val::f(&[first_corner]),
                            other => panic!("unstaged overlay input {other}"),
                        })
                        .collect(),
                );
                // The opaque run's pixel pairs are PCSX-Redux's: under the
                // console's rule the flag changes nothing.
                let run = |opaque| vec![arg.clone(), Val::B(vec![opaque])];
                let Some(Val::Struct(out)) = m.call(f, run(true)).expect("no discard") else {
                    panic!("gpu_fragment returns the fragment");
                };
                let Some(Val::Struct(blended)) = m.call(f, run(false)).expect("no discard") else {
                    panic!("gpu_fragment returns the fragment");
                };
                for (a, b) in out
                    .iter()
                    .zip(&blended)
                    .filter(|(a, _)| matches!(a, Val::F(_)))
                {
                    assert_eq!(a.floats(), b.floats(), "textured {textured} at ({x}, {y})");
                }
                let lane = |n: &str| out[names.iter().position(|m| m == n).unwrap()].floats();

                let mut m = Machine::new(&page, fetch());
                m.set_uniform("u_fb_h", Val::f(&[FB_H]));
                m.set_uniform("u_flip_y", Val::f(&[1.0]));
                m.set_global("gl_FragCoord", Val::f(&[px, FB_H - py, 0.5, 1.0]));
                m.set_global("v_uv", Val::f(&[0.0, 0.0]));
                m.set_global("v_color", Val::f(&[0.0, 0.0, 0.0, 1.0]));
                m.set_global("v_flags", Val::u(&[flags]));
                m.set_global("v_first_corner", Val::f(&[first_corner]));
                stage_page_packet(&mut m, &q);
                let f = m.function("gpuFragment");
                m.call(f, Vec::new()).expect("no discard");
                assert_eq!(
                    (m.global("g_uv").floats(), m.global("g_color").floats()),
                    (lane("uv"), lane("color")),
                    "textured {textured} at ({x}, {y})"
                );
            }
        }
    }
}

/// Both hosts read PSX mode's frame out as the same 15-bit framebuffer: the
/// native window's `fs_scanout15` (the blit shader) and the play page's PSX
/// target copy (`FS` in `webgl-psx-target.js`, `u_scanout15` set), each
/// evaluated on every byte of every channel, against
/// [`psx_blend::scanout15`]. With the flag clear the page copies the byte
/// as it stands.
#[test]
fn both_hosts_scan_out_the_15_bit_frame_alike() {
    use super::page_glsl::{es300_to_450, js_consts, parse_glsl, parse_wgsl, site_js, template};
    use super::shader_eval::{Machine, Val};
    let native = parse_wgsl(crate::shaders::SHADER_SRC);
    let consts = js_consts(&site_js("webgl-psx-target.js"));
    let page = parse_glsl(
        &es300_to_450(&template(&consts, "FS")),
        naga::ShaderStage::Fragment,
    );
    let level = |v: u8| f32::from(v) / 255.0;
    for v in 0u8..=255 {
        // One channel at `v`, the other two at neighbours, so a lane mix-up shows.
        let px = [
            level(v),
            level(v.wrapping_add(85)),
            level(v.wrapping_add(170)),
        ];
        let want: Vec<f32> = px
            .iter()
            .map(|&c| level(psx_blend::scanout15((c * 255.0).round() as u8)))
            .collect();

        let mut m = Machine::new(&native, Box::new(|_, _, _| [0; 4]));
        m.sample = Some(Box::new(move |name, _, _, _| {
            assert_eq!(name, "t_diffuse");
            [px[0], px[1], px[2], 1.0]
        }));
        let f = m.function("fs_scanout15");
        let names = m.struct_member_names(f.arguments[0].ty);
        let arg = Val::Struct(
            names
                .iter()
                .map(|n| match n.as_str() {
                    "position" => Val::f(&[0.5, 0.5, 0.0, 1.0]),
                    "uv" => Val::f(&[0.5, 0.5]),
                    other => panic!("unstaged blit input {other}"),
                })
                .collect(),
        );
        let out = m.call(f, vec![arg]).expect("no discard").expect("colour");
        let got = &out.floats()[..3];
        for k in 0..3 {
            assert!(
                (got[k] - want[k]).abs() < 1e-5,
                "native scanout of {v} lane {k}: {} != {}",
                got[k],
                want[k]
            );
        }

        for scanout in [1, 0] {
            let mut m = Machine::new(&page, Box::new(|_, _, _| [0; 4]));
            m.fetch_f = Some(Box::new(move |name, _, _| {
                assert_eq!(name, "u_frame");
                [px[0], px[1], px[2], 1.0]
            }));
            m.set_uniform("u_scanout15", Val::I(vec![scanout]));
            m.set_global("gl_FragCoord", Val::f(&[0.5, 0.5, 0.5, 1.0]));
            let main = m.function("main");
            m.call(main, Vec::new()).expect("no discard");
            let got = &m.global("o").floats()[..3];
            for k in 0..3 {
                let w = if scanout == 1 { want[k] } else { px[k] };
                assert!(
                    (got[k] - w).abs() < 1e-5,
                    "page copy (scanout {scanout}) of {v} lane {k}: {} != {w}",
                    got[k]
                );
            }
        }
    }
}

/// A split quad keys both triangles on the quad's `AVSZ4` mean, not each
/// triangle's centroid. The case is Mystic Shield's pit: a fan quad whose
/// first and third corners are the fan's centre (depth `100`) and whose
/// other two are the near rim (`40`). Its one real triangle's centroid is
/// `60`, in front of a smoke sprite at `65`; the quad's mean is `70`, behind
/// it, which is where retail links it, so the smoke blends after the pit.
#[test]
fn psx_blend_split_quad_keys_on_the_quad_mean() {
    let semi = psx_blend::TSB_SEMI_TRANSPARENT_BIT | (2 << 5);
    let positions = vec![
        [0.0, 0.0, 100.0],
        [-1.0, 0.0, 40.0],
        [0.0, 0.0, 100.0],
        [1.0, 0.0, 40.0],
        // The smoke sprite, a lone additive triangle.
        [0.0, 1.0, 65.0],
        [1.0, 1.0, 65.0],
        [0.0, 2.0, 65.0],
    ];
    let mut cba_tsb = vec![[0u16, semi]; 4];
    cba_tsb.extend([[0u16, psx_blend::TSB_SEMI_TRANSPARENT_BIT | (1 << 5)]; 3]);
    let indices = vec![0, 1, 2, 1, 3, 2, 4, 5, 6];
    let plan = legaia_render_kernels::prim_near_reject::prim_corner_plan(positions.len(), &indices);
    let (_, _, prims) = psx_blend::append_semi_tail(&indices, &cba_tsb, &positions, &plan);
    assert_eq!(
        prims.iter().map(|p| p.corner_count).collect::<Vec<_>>(),
        [4, 4, 3]
    );
    let mvp = z_to_w_mvp(0.0);
    let keys: Vec<f32> = prims.iter().map(|p| p.depth_key(&mvp)).collect();
    assert_eq!(keys, [70.0, 70.0, 65.0]);
    let mut list = Vec::new();
    psx_blend::push_draw_prims(&mut list, false, 0, &mvp, &prims);
    psx_blend::sort_blend_list(&mut list);
    // Far to near: the pit's two halves, then the smoke over them.
    assert_eq!(list.iter().map(|e| e.mode).collect::<Vec<_>>(), [2, 2, 1]);
    // Without the plan each half keys on its own centroid: the real
    // triangle (rim, rim, centre) at 60, in front of the smoke.
    let (_, _, lone) = psx_blend::append_semi_tail(&indices, &cba_tsb, &positions, &[]);
    assert_eq!(lone[1].depth_key(&mvp), 60.0);
}

/// Each corner's depth floors at `0` before the mean, as the GTE saturates
/// `SZ`: a corner behind the eye pulls the key no nearer than the eye.
#[test]
fn psx_blend_semi_key_floors_each_corner_at_zero() {
    let prim = psx_blend::SemiPrim {
        corners: [
            [0.0, 0.0, -60.0],
            [1.0, 0.0, 20.0],
            [0.0, 1.0, 40.0],
            [1.0, 1.0, 60.0],
        ],
        corner_count: 4,
        links_at_mean: false,
        ordinal: 0,
        mode: 1,
        first_index: 0,
        wraps: false,
    };
    assert_eq!(prim.depth_key(&z_to_w_mvp(0.0)), 30.0);
}

/// `minigame_muscle_dome_retail_title`'s course card: the knockout pass
/// (white texel `31`, packet colour `26` on its row) takes `(6, 7, 7)` off
/// the wall's `(11, 9, 8)` in the PCSX-Redux capture, red truncating and
/// green / blue rounding up (`ot-soft` reproduces the frame to the pixel).
#[test]
fn pcsx_undithered_subtract_rounds_green_and_blue_up() {
    assert_eq!(psx_blend::pcsx_sub_term([31; 3], [26; 3]), [6, 7, 7]);
    // A whole product subtracts the same on every channel.
    assert_eq!(psx_blend::pcsx_sub_term([31; 3], [128; 3]), [31, 31, 31]);
    assert_eq!(psx_blend::pcsx_sub_term([0; 3], [26; 3]), [0, 0, 0]);
}

/// A far-corner draw's light-source Gouraud prim still links at its mean; the
/// flat light-source row and the baked Gouraud row link at the corner.
#[test]
fn psx_blend_lit_gouraud_prim_links_at_its_mean() {
    use legaia_render_kernels::prim_near_reject::ot_entry;
    let depths = [600.0, 700.0, 1400.0];
    let positions = depths.map(|z| [0.0, 0.0, z]);
    let mut mvp = glam::Mat4::IDENTITY;
    mvp.z_axis.w = 1.0;
    mvp.w_axis.w = 0.0;
    let draw = psx_blend::LinkDraw {
        base: 0,
        deeper: 0,
        far_corner: true,
        sz_per_w: 1.0,
        ot_shift: 2,
    };
    let semi = psx_blend::TSB_SEMI_TRANSPARENT_BIT;
    let (lit, gouraud) = (psx_blend::TSB_LIT_ROW_BIT, psx_blend::TSB_GOURAUD_BIT);
    for (row, far) in [(lit | gouraud, false), (lit, true), (gouraud, true)] {
        let ct = [[0, semi | row]; 3];
        let (_, _, prims) = psx_blend::append_semi_tail(&[0, 1, 2], &ct, &positions, &[]);
        assert_eq!(
            prims[0].link_entry(&mvp, &draw),
            ot_entry(&depths, far, 1.0, 2)
        );
    }
    assert_ne!(
        ot_entry(&depths, false, 1.0, 2),
        ot_entry(&depths, true, 1.0, 2)
    );
}

use super::*;
use crate::parse;

/// Same synthetic pyramid as the parser test: 4-vert base + apex,
/// 4 triangles + 1 quad. Build the bytes inline so the test doesn't
/// reach into the parser test module.
fn synth_pyramid_tmd() -> Vec<u8> {
    let mut buf = Vec::new();
    // Header
    buf.extend_from_slice(&0x8000_0002u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&1u32.to_le_bytes());
    // Object table: prims start at offset 28 (right after table), then
    // verts. Synthetic prim section has 1 group of 4 FT3 prims (count=4
    // flags=0x20 olen=7 ilen=5) for 8 + 4*20 = 88 bytes, plus a 20-byte
    // footer slot, plus a 4-byte terminator = 112 bytes total.
    let prim_top: u32 = 28;
    let prim_size: u32 = 8 + (4 + 1) * 20 + 4; // 112
    let vert_top: u32 = prim_top + prim_size; // 140
    buf.extend_from_slice(&vert_top.to_le_bytes()); // vert_top
    buf.extend_from_slice(&5u32.to_le_bytes()); // n_vert
    buf.extend_from_slice(&0u32.to_le_bytes()); // normal_top
    buf.extend_from_slice(&0u32.to_le_bytes()); // n_normal
    buf.extend_from_slice(&prim_top.to_le_bytes()); // prim_top
    buf.extend_from_slice(&4u32.to_le_bytes()); // n_primitive
    buf.extend_from_slice(&0i32.to_le_bytes()); // scale
    // Group header: count=4 flags=0x20 olen=7 ilen=5 flag=1 mode=0x27
    buf.extend_from_slice(&4u16.to_le_bytes());
    buf.extend_from_slice(&0x0020u16.to_le_bytes());
    buf.extend_from_slice(&[7, 5, 1, 0x27]);
    // 4 prims of 20 bytes each, vertex indices at byte offset 14 (raw
    // byte-offset = array_idx * 8). Apex-fan: (4,0,1) (4,1,2) (4,2,3) (4,3,0)
    let fan: [(u16, u16, u16); 4] = [(4, 0, 1), (4, 1, 2), (4, 2, 3), (4, 3, 0)];
    for (a, b, c) in fan {
        let mut prim = vec![0u8; 20];
        prim[14..16].copy_from_slice(&(a * 8).to_le_bytes());
        prim[16..18].copy_from_slice(&(b * 8).to_le_bytes());
        prim[18..20].copy_from_slice(&(c * 8).to_le_bytes());
        buf.extend_from_slice(&prim);
    }
    // Footer slot (one extra prim-stride of zeros).
    buf.extend_from_slice(&[0u8; 20]);
    // Terminator u32.
    buf.extend_from_slice(&0u32.to_le_bytes());
    // Vertices: 4 base @ y=85, apex at (0, -170, 0).
    let verts = [
        (64i16, 85i16, 0i16),
        (0, 85, -64),
        (-64, 85, 0),
        (0, 85, 64),
        (0, -170, 0),
    ];
    for (x, y, z) in verts {
        buf.extend_from_slice(&x.to_le_bytes());
        buf.extend_from_slice(&y.to_le_bytes());
        buf.extend_from_slice(&z.to_le_bytes());
        buf.extend_from_slice(&0i16.to_le_bytes());
    }
    buf
}

/// One untextured gouraud triangle (`G3`, flags 0x1D): 3 colour words at
/// the prim start, then 3 vertex indices. Exercises the colour-mesh path.
fn synth_untextured_g3_tmd() -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(&0x8000_0002u32.to_le_bytes()); // magic
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&1u32.to_le_bytes()); // 1 object
    let prim_top: u32 = 28;
    let prim_size: u32 = 8 + (1 + 1) * 20 + 4; // 1 prim + footer + terminator
    let vert_top: u32 = prim_top + prim_size;
    buf.extend_from_slice(&vert_top.to_le_bytes()); // vert_top
    buf.extend_from_slice(&3u32.to_le_bytes()); // n_vert
    buf.extend_from_slice(&0u32.to_le_bytes()); // normal_top
    buf.extend_from_slice(&0u32.to_le_bytes()); // n_normal
    buf.extend_from_slice(&prim_top.to_le_bytes()); // prim_top
    buf.extend_from_slice(&1u32.to_le_bytes()); // n_primitive
    buf.extend_from_slice(&0i32.to_le_bytes()); // scale
    // Group: count=1 flags=0x1D (G3) olen=5 ilen=5 flag=0 mode=0x31.
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&0x001Du16.to_le_bytes());
    buf.extend_from_slice(&[5, 5, 0, 0x31]);
    // Prim: [0..4) red, [4..8) green, [8..12) blue, [12..18) verts 0,1,2.
    let mut prim = vec![0u8; 20];
    prim[0..4].copy_from_slice(&[0xFF, 0x00, 0x00, 0x34]);
    prim[4..8].copy_from_slice(&[0x00, 0xFF, 0x00, 0x34]);
    prim[8..12].copy_from_slice(&[0x00, 0x00, 0xFF, 0x34]);
    for (i, &raw) in [0u16, 8, 16].iter().enumerate() {
        prim[12 + i * 2..14 + i * 2].copy_from_slice(&raw.to_le_bytes());
    }
    buf.extend_from_slice(&prim);
    buf.extend_from_slice(&[0u8; 20]); // footer slot
    buf.extend_from_slice(&0u32.to_le_bytes()); // terminator
    for (x, y, z) in [(0i16, 0i16, 0i16), (64, 0, 0), (0, 64, 0)] {
        buf.extend_from_slice(&x.to_le_bytes());
        buf.extend_from_slice(&y.to_le_bytes());
        buf.extend_from_slice(&z.to_le_bytes());
        buf.extend_from_slice(&0i16.to_le_bytes());
    }
    buf
}

#[test]
fn color_mesh_from_untextured_prim() {
    let buf = synth_untextured_g3_tmd();
    let tmd = parse(&buf).unwrap();
    let cm = tmd_to_color_mesh(&tmd, &buf);
    assert!(!cm.is_empty());
    assert_eq!(cm.positions.len(), 3);
    assert_eq!(cm.indices, vec![0, 1, 2]);
    // Per-vertex gouraud colours (RGB, code byte dropped).
    assert_eq!(cm.colors, vec![[0xFF, 0, 0], [0, 0xFF, 0], [0, 0, 0xFF]]);
    // The textured VRAM builder drops this prim (no UVs) -> empty mesh,
    // which is exactly why the colour path exists.
    let vm = tmd_to_vram_mesh(&tmd, &buf);
    assert!(vm.indices.is_empty());
}

#[test]
fn untextured_half_is_found_by_its_headers_and_carries_the_textured_abr() {
    let g3 = synth_untextured_g3_tmd();
    let tmd = parse(&g3).unwrap();
    assert!(has_untextured_prims(&tmd, &g3));
    // No textured prim: the register keeps the draw environment's mode 0.
    assert_eq!(textured_abr(&tmd, &g3), 0);
    let ft3 = synth_pyramid_tmd();
    let pyramid = parse(&ft3).unwrap();
    assert!(!has_untextured_prims(&pyramid, &ft3));
    let first = crate::legaia_prims::iter_groups_lenient(
        &ft3,
        pyramid.objects[0].primitives_byte_offset,
        pyramid.objects[0].primitives_byte_size,
    )[0]
    .prims[0]
        .tsb;
    assert_eq!(textured_abr(&pyramid, &ft3), ((first >> 5) & 3) as u8);
    let mut words = vec![0x8000u16, 0x0000];
    carry_untextured_abr(&mut words, 1);
    assert_eq!(words, vec![0x8020, 0x0020]);
    carry_untextured_abr(&mut words, 3);
    assert_eq!(
        words,
        vec![0x8060, 0x0060],
        "a carry replaces the mode, keeps ABE"
    );
}

#[test]
fn color_mesh_skips_textured_prims() {
    // The FT3 pyramid is all textured -> the colour mesh is empty.
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();
    assert!(tmd_to_color_mesh(&tmd, &buf).is_empty());
}

#[test]
fn pyramid_to_mesh() {
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();
    let mesh = tmd_to_mesh(&tmd, &buf);
    assert_eq!(mesh.vertex_count(), 5);
    assert_eq!(mesh.triangle_count(), 4); // 4 FT3 fan tris
    assert_eq!(mesh.indices.len(), 12);
    // Apex (vertex 4) is in every triangle.
    for tri in mesh.indices.as_chunks::<3>().0 {
        assert!(tri.contains(&4u32), "expected apex (4) in tri {:?}", tri);
    }
}

#[test]
fn aabb_pyramid() {
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();
    let mesh = tmd_to_mesh(&tmd, &buf);
    let (lo, hi) = mesh.aabb();
    assert_eq!(lo, [-64.0, -170.0, -64.0]);
    assert_eq!(hi, [64.0, 85.0, 64.0]);
}

#[test]
fn vram_mesh_pyramid_has_per_corner_verts() {
    // Synth pyramid prims are FT3 (flags=0x20) - the parser decodes a
    // texture block with all-zero UVs/CBA/TSB. tmd_to_vram_mesh emits
    // 4 prims × 3 corners = 12 verts, one per (prim, corner) pair.
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();
    let vmesh = tmd_to_vram_mesh(&tmd, &buf);
    assert_eq!(vmesh.positions.len(), 12);
    assert_eq!(vmesh.uvs.len(), 12);
    assert_eq!(vmesh.cba_tsb.len(), 12);
    assert_eq!(vmesh.indices.len(), 12);
    assert_eq!(vmesh.triangle_count(), 4);
    // The fixture group's mode byte is 0x27 (ABE set), so the builder
    // packs the semi-transparency enable into TSB bit 15 on top of the
    // all-zero on-disc CBA/TSB.
    for ct in &vmesh.cba_tsb {
        assert_eq!(*ct, [0, TSB_SEMI_TRANSPARENT_BIT]);
    }
}

#[test]
fn pack_tsb_semi_packs_bit15_only() {
    // Sets the bit when ABE is on, leaves decode fields alone.
    assert_eq!(pack_tsb_semi(0x001A, true), 0x801A);
    assert_eq!(pack_tsb_semi(0x001A, false), 0x001A);
    // Clears on-disc garbage in bit 15 when ABE is off.
    assert_eq!(pack_tsb_semi(0x801A, false), 0x001A);
    // All used TSB fields (bits 0..=8) survive the round trip.
    assert_eq!(pack_tsb_semi(0x01FF, true) & 0x01FF, 0x01FF);
}

/// A Gouraud-shaped group is tagged for the instrument that dithers by packet
/// kind, a flat quad for the one that walks it, and on-disc bits under either
/// tag are dropped.
#[test]
fn the_tsb_word_carries_the_packet_shape() {
    use crate::descriptor::PacketShape as S;
    assert_eq!(
        shape_tsb_word(0x001A, false, Some(S::Gt3)),
        0x001A | TSB_GOURAUD_BIT
    );
    assert_eq!(
        shape_tsb_word(0x001A, true, Some(S::Gt4)),
        0x801A | TSB_GOURAUD_BIT
    );
    assert_eq!(
        shape_tsb_word(0x001A, false, Some(S::Ft4)),
        0x001A | TSB_FLAT_QUAD_BIT
    );
    assert_eq!(shape_tsb_word(0x441A, false, Some(S::Ft3)), 0x001A);
    assert_eq!(shape_tsb_word(0x441A, false, None), 0x001A);
}

#[test]
fn empty_object_produces_empty_mesh() {
    let mut buf = Vec::new();
    buf.extend_from_slice(&0x8000_0002u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    let tmd = parse(&buf).unwrap();
    let mesh = tmd_to_mesh(&tmd, &buf);
    assert_eq!(mesh.vertex_count(), 0);
    assert_eq!(mesh.triangle_count(), 0);
}

#[test]
fn posed_mesh_applies_translation_per_bone() {
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();

    // Shift object 0 by (+100, +200, +300).
    let offset: [i16; 3] = [100, 200, 300];
    let no_rot: [i16; 3] = [0, 0, 0];
    let bone_offsets = [(offset, no_rot)];

    let unposed = tmd_to_vram_mesh(&tmd, &buf);
    let posed = tmd_to_vram_mesh_posed(&tmd, &buf, &bone_offsets);

    assert_eq!(
        unposed.positions.len(),
        posed.positions.len(),
        "vertex count should match between posed and unposed"
    );

    for (u, p) in unposed.positions.iter().zip(posed.positions.iter()) {
        assert!(
            (p[0] - u[0] - 100.0).abs() < 0.5,
            "x should shift by 100: unposed={}, posed={}",
            u[0],
            p[0]
        );
        assert!(
            (p[1] - u[1] - 200.0).abs() < 0.5,
            "y should shift by 200: unposed={}, posed={}",
            u[1],
            p[1]
        );
        assert!(
            (p[2] - u[2] - 300.0).abs() < 0.5,
            "z should shift by 300: unposed={}, posed={}",
            u[2],
            p[2]
        );
    }
}

#[test]
fn posed_mesh_zero_offset_matches_unposed() {
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();
    let bone_offsets = [([0i16; 3], [0i16; 3])];

    let unposed = tmd_to_vram_mesh(&tmd, &buf);
    let posed = tmd_to_vram_mesh_posed(&tmd, &buf, &bone_offsets);

    for (u, p) in unposed.positions.iter().zip(posed.positions.iter()) {
        assert_eq!(u, p, "zero offset should not move vertices");
    }
}

#[test]
fn rot_zyx_identity_and_axis_quarter_turns() {
    let id = rot_zyx([3.0, 5.0, 7.0], 1.0, 0.0, 1.0, 0.0, 1.0, 0.0);
    assert_eq!(id, [3.0, 5.0, 7.0], "all-zero angles = identity");

    // 90 deg about Z (cz=0, sz=1): (x,y,z) -> (-y, x, z).
    let rz = rot_zyx([1.0, 0.0, 0.0], 1.0, 0.0, 1.0, 0.0, 0.0, 1.0);
    assert!((rz[0] - 0.0).abs() < 1e-5 && (rz[1] - 1.0).abs() < 1e-5 && rz[2].abs() < 1e-5);

    // 90 deg about X (cx=0, sx=1): (x,y,z) -> (x, -z, y).
    let rx = rot_zyx([0.0, 1.0, 0.0], 0.0, 1.0, 1.0, 0.0, 1.0, 0.0);
    assert!(rx[0].abs() < 1e-5 && rx[1].abs() < 1e-5 && (rx[2] - 1.0).abs() < 1e-5);
}

#[test]
fn posed_rot_zero_rotation_matches_translation_posed() {
    // With zero rotation the rigid-transform builder must reduce exactly to
    // the translation-only builder (so battle posing and field posing agree
    // at the rest orientation).
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();
    let bone = [([100i16, 200, 300], [0i16; 3])];

    let t_only = tmd_to_vram_mesh_posed(&tmd, &buf, &bone);
    let rigid = tmd_to_vram_mesh_posed_rot(&tmd, &buf, &bone);

    assert_eq!(t_only.positions.len(), rigid.positions.len());
    for (a, b) in t_only.positions.iter().zip(rigid.positions.iter()) {
        for k in 0..3 {
            assert!((a[k] - b[k]).abs() < 1e-3, "{a:?} vs {b:?}");
        }
    }
}

#[test]
fn posed_rot_quarter_turn_z_rotates_the_aabb() {
    // A 90-deg Z turn (rz = 4096/4 = 1024) maps (x,y,z) -> (-y, x, z), so
    // the pyramid's tall -Y apex swings onto +X. Check the posed AABB.
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();
    let bone = [([0i16; 3], [0i16, 0, 1024])];
    let posed = tmd_to_vram_mesh_posed_rot(&tmd, &buf, &bone);
    let (lo, hi) = posed.aabb();
    // verts rotate to x in [-85,170], y in [-64,64], z in [-64,64].
    assert!((lo[0] - -85.0).abs() < 0.5, "lo.x {}", lo[0]);
    assert!((hi[0] - 170.0).abs() < 0.5, "hi.x {}", hi[0]);
    assert!(
        (lo[1] - -64.0).abs() < 0.5 && (hi[1] - 64.0).abs() < 0.5,
        "y {lo:?} {hi:?}"
    );
}

#[test]
fn posed_mesh_empty_offsets_matches_unposed() {
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();

    let unposed = tmd_to_vram_mesh(&tmd, &buf);
    let posed = tmd_to_vram_mesh_posed(&tmd, &buf, &[]);

    for (u, p) in unposed.positions.iter().zip(posed.positions.iter()) {
        assert_eq!(u, p, "empty offsets should not move vertices");
    }
}

#[test]
fn append_scaled_half_turn_keeps_winding_and_mirrors_positions() {
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();
    let base = tmd_to_vram_mesh(&tmd, &buf);
    let mut both = base.clone();
    both.append_scaled(&base, [-1.0, 1.0, -1.0]);

    let n = base.positions.len();
    assert_eq!(both.positions.len(), 2 * n);
    assert_eq!(both.indices.len(), 2 * base.indices.len());
    assert_eq!(both.uvs.len(), both.positions.len());
    assert_eq!(both.cba_tsb.len(), both.positions.len());
    assert_eq!(both.colors.len(), both.positions.len());
    assert_eq!(both.normals.len(), both.positions.len());
    for (i, p) in base.positions.iter().enumerate() {
        assert_eq!(both.positions[n + i], [-p[0], p[1], -p[2]]);
    }
    // Determinant +1: corner order is preserved.
    let k = base.indices.len();
    for (i, t) in base.indices.as_chunks::<3>().0.iter().enumerate() {
        assert_eq!(
            &both.indices[k + i * 3..k + i * 3 + 3],
            &[t[0] + n as u32, t[1] + n as u32, t[2] + n as u32]
        );
    }
}

#[test]
fn append_scaled_mirror_reverses_winding() {
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();
    let base = tmd_to_vram_mesh(&tmd, &buf);
    let mut both = base.clone();
    both.append_scaled(&base, [-1.0, 1.0, 1.0]);

    let n = base.positions.len() as u32;
    let k = base.indices.len();
    // Determinant -1: corners 1 and 2 swap so the copy still faces out.
    for (i, t) in base.indices.as_chunks::<3>().0.iter().enumerate() {
        assert_eq!(
            &both.indices[k + i * 3..k + i * 3 + 3],
            &[t[0] + n, t[2] + n, t[1] + n]
        );
    }
    for (i, nrm) in base.normals.iter().enumerate() {
        assert_eq!(
            both.normals[base.positions.len() + i],
            [nrm[0], -nrm[1], -nrm[2]]
        );
    }
}

#[test]
fn basic_mesh_append_scaled_offsets_indices() {
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();
    let base = tmd_to_mesh(&tmd, &buf);
    let mut both = base.clone();
    both.append_scaled(&base, [-1.0, 1.0, -1.0]);
    assert_eq!(both.vertex_count(), 2 * base.vertex_count());
    assert_eq!(both.triangle_count(), 2 * base.triangle_count());
    let n = base.positions.len();
    for (i, p) in base.positions.iter().enumerate() {
        assert_eq!(both.positions[n + i], [-p[0], p[1], -p[2]]);
    }
}

#[test]
fn lit_mask_separates_lit_rows_from_a_baked_neutral_word() {
    // Baked row (flags 0x20, FT3 with a leading colour word): author the
    // word at exactly 0x80 so the colour alone reads like a lit row's fill.
    let mut baked = synth_pyramid_tmd();
    for p in 0..4 {
        let at = 12 + 28 + 8 + p * 20; // object table at 12, prim_top 28 past it
        baked[at..at + 4].copy_from_slice(&[0x80, 0x80, 0x80, 0x24]);
    }
    let tmd = parse(&baked).unwrap();
    let (m, lit) = tmd_to_vram_mesh_filtered_lit(&tmd, &baked, |_, _, _| true);
    assert_eq!(lit.len(), m.positions.len());
    assert!(!lit.is_empty());
    assert!(m.colors.iter().all(|c| *c == [0x80; 3]));
    assert!(lit.iter().all(|l| !l), "a baked 0x80 word is not a lit row");

    // The same prims on descriptor row 0 (flags 0x10): the light-source row,
    // whose texture block starts at offset 0 and which carries no colour.
    let mut lit_rows = synth_pyramid_tmd();
    lit_rows[42..44].copy_from_slice(&0x0010u16.to_le_bytes());
    let tmd = parse(&lit_rows).unwrap();
    let (m, lit) = tmd_to_vram_mesh_filtered_lit(&tmd, &lit_rows, |_, _, _| true);
    assert_eq!(lit.len(), m.positions.len());
    assert!(!lit.is_empty());
    assert!(m.colors.iter().all(|c| *c == [0x80; 3]));
    assert!(lit.iter().all(|l| *l));

    // The plain builder is the same mesh without the mask.
    let plain = tmd_to_vram_mesh_filtered(&tmd, &lit_rows, |_, _, _| true);
    assert_eq!(plain.positions, m.positions);
    assert_eq!(plain.colors, m.colors);
}

#[test]
fn posed_with_places_each_vertex_from_its_object_and_raw_corner() {
    // The placement hook sees each emitted vertex's object index and raw
    // TMD corner, in the rigid builder's emit order, and nothing else of
    // the mesh moves.
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();
    let bone = [([10i16, 20, 30], [0i16, 512, 0])];
    let rigid = tmd_to_vram_mesh_posed_rot(&tmd, &buf, &bone);
    let placed = tmd_to_vram_mesh_posed_with(&tmd, &buf, &bone, &|o, v| {
        [
            o as f32 * 1000.0 + f32::from(v[0]),
            f32::from(v[1]),
            f32::from(v[2]),
        ]
    });
    assert_eq!(rigid.positions.len(), placed.positions.len());
    assert_eq!(rigid.uvs, placed.uvs);
    assert_eq!(rigid.indices, placed.indices);
    let raw: Vec<[f32; 3]> = tmd_to_vram_mesh_posed_rot(&tmd, &buf, &[([0; 3], [0; 3])]).positions;
    assert_eq!(raw, placed.positions);
    let colour = tmd_to_color_mesh_posed_with(&tmd, &buf, &bone, &|_, v| {
        [f32::from(v[0]), f32::from(v[1]), f32::from(v[2])]
    });
    assert_eq!(
        colour.positions,
        tmd_to_color_mesh_posed_rot(&tmd, &buf, &[([0; 3], [0; 3])]).positions
    );
}

#[test]
fn posed_placement_re_places_to_the_builders_bits() {
    // A kept placement, re-placed frame after frame, holds exactly what the
    // two posed builders emit for the same hook: positions, normals, and
    // every attribute read off the TMD alone.
    for buf in [synth_pyramid_tmd(), synth_untextured_g3_tmd()] {
        let tmd = parse(&buf).unwrap();
        let bone = [([10i16, 20, 30], [0i16, 512, 0])];
        let mut kept = PosedPlacement::new(&tmd, &buf, &bone);
        for k in [0.0f32, 1.5, -7.25] {
            let hook = |o: usize, v: [i16; 3]| {
                [
                    o as f32 * 1000.0 + f32::from(v[0]) * 1.1 + k,
                    f32::from(v[1]) - k * 3.0,
                    f32::from(v[2]) / 3.0 + k,
                ]
            };
            kept.place(&hook);
            let vram = tmd_to_vram_mesh_posed_with(&tmd, &buf, &bone, &hook);
            let color = tmd_to_color_mesh_posed_with(&tmd, &buf, &bone, &hook);
            let bits = |p: &[[f32; 3]]| -> Vec<[u32; 3]> {
                p.iter().map(|c| c.map(f32::to_bits)).collect()
            };
            assert_eq!(bits(&kept.vram.positions), bits(&vram.positions));
            assert_eq!(bits(&kept.vram.normals), bits(&vram.normals));
            assert_eq!(kept.vram.uvs, vram.uvs);
            assert_eq!(kept.vram.cba_tsb, vram.cba_tsb);
            assert_eq!(kept.vram.colors, vram.colors);
            assert_eq!(kept.vram.indices, vram.indices);
            assert_eq!(bits(&kept.color.positions), bits(&color.positions));
            assert_eq!(kept.color.colors, color.colors);
            assert_eq!(kept.color.indices, color.indices);
            assert_eq!(kept.color.blend, color.blend);
        }
        assert!(!kept.vram.positions.is_empty() || !kept.color.positions.is_empty());
    }
}

/// An untextured group's blend word names its packet kind: the shaders dither a
/// Gouraud fill and truncate a flat one, whatever the corner colours hold.
#[test]
fn a_fill_groups_blend_word_names_its_packet_kind() {
    use crate::descriptor::Descriptor;
    let (mut flat, mut gouraud) = (0, 0);
    for desc in (0..0x40).filter_map(Descriptor::for_flags) {
        if desc.packet_shape.is_textured() {
            continue;
        }
        for abe in [false, true] {
            let w = fill_blend_word(abe, Some(desc));
            assert_eq!(w & TSB_SEMI_TRANSPARENT_BIT != 0, abe);
            assert_eq!(w & BLEND_GOURAUD_BIT != 0, desc.packet_shape.is_gouraud());
        }
        if desc.packet_shape.is_gouraud() {
            gouraud += 1;
        } else {
            flat += 1;
        }
    }
    assert!(flat > 0 && gouraud > 0);
}

/// The table renderer's fan re-cuts each quad along `v0 - v3`, the second
/// triangle on corners of its own, and leaves the triangles around it alone.
#[test]
fn a_quad_fans_from_its_first_corner() {
    // A triangle, a quad, a triangle over ten corners.
    let mut idx = vec![0, 1, 2, 3, 4, 5, 4, 6, 5, 7, 8, 9];
    let mut next = 10;
    let mut copies = Vec::new();
    let n = fan_quads_from_first_corner(&mut idx, |v| {
        copies.push(v);
        next += 1;
        next - 1
    });
    assert_eq!(n, 1);
    assert_eq!(copies, vec![3, 6]);
    assert_eq!(idx, vec![0, 1, 2, 3, 4, 6, 10, 11, 5, 7, 8, 9]);
    // Two triangles that each push their own corners are not a quad.
    let mut own = vec![0, 1, 2, 3, 4, 5];
    assert_eq!(fan_quads_from_first_corner(&mut own, |v| v), 0);
    assert_eq!(own, vec![0, 1, 2, 3, 4, 5]);
}

/// A hybrid mesh's untextured Gouraud vertices carry the colour mesh's packet
/// tag, its textured vertices do not (bit 12 of a textured prim is the
/// lit-window tag).
#[test]
fn a_hybrid_meshs_gouraud_fills_carry_the_packet_tag() {
    let g3 = synth_untextured_g3_tmd();
    let tmd = parse(&g3).unwrap();
    let (mesh, _, shading) = tmd_to_vram_mesh_field_hybrid(&tmd, &g3);
    assert!(!mesh.cba_tsb.is_empty() && shading.textured.iter().all(|&t| t == 0));
    for ct in &mesh.cba_tsb {
        assert_eq!(ct[1] & BLEND_GOURAUD_BIT, BLEND_GOURAUD_BIT);
    }
    let words = tmd_to_color_mesh(&tmd, &g3).blend;
    assert!(words.iter().all(|w| w & BLEND_GOURAUD_BIT != 0));

    let ft3 = synth_pyramid_tmd();
    let (mesh, _, shading) = tmd_to_vram_mesh_field_hybrid(&parse(&ft3).unwrap(), &ft3);
    assert!(shading.textured.iter().all(|&t| t == 1));
    assert!(mesh.cba_tsb.iter().all(|ct| ct[1] & BLEND_GOURAUD_BIT == 0));
}

#[test]
fn the_hybrid_walk_places_each_half_in_one_count() {
    // An all-textured body: every textured primitive in walk order, no
    // untextured half.
    let ft3 = synth_pyramid_tmd();
    let pyramid = parse(&ft3).unwrap();
    let (t, c, total) = hybrid_link_walk(&pyramid, &ft3);
    assert_eq!(t, vec![0, 1, 2, 3]);
    assert!(c.is_empty());
    assert_eq!(total, 4);
    assert_eq!(tmd_to_vram_mesh(&pyramid, &ft3).indices.len(), 3 * t.len());
    // An all-untextured one: the colour half takes the places.
    let g3 = synth_untextured_g3_tmd();
    let tri = parse(&g3).unwrap();
    let (t, c, total) = hybrid_link_walk(&tri, &g3);
    assert!(t.is_empty());
    assert_eq!(c, vec![0]);
    assert_eq!(total, 1);
    assert_eq!(tmd_to_color_mesh(&tri, &g3).indices.len(), 3 * c.len());
}

/// A primitive the texture filter drops takes no place, so the `i`-th place
/// is the built mesh's `i`-th primitive.
#[test]
fn a_filtered_walk_skips_the_dropped_primitives() {
    let ft3 = synth_pyramid_tmd();
    let tmd = parse(&ft3).unwrap();
    let mut n = 0;
    let (t, _, total) = hybrid_link_walk_filtered(&tmd, &ft3, |_, _, _| {
        n += 1;
        n != 2
    });
    assert_eq!((t, total), (vec![0, 1, 2], 3));
    let mut n = 0;
    let (mesh, _) = tmd_to_vram_mesh_filtered_lit_vertices(&tmd, &ft3, |_, _, _| {
        n += 1;
        n != 2
    });
    assert_eq!(mesh.indices.len(), 3 * 3);
}

/// A battle body links its objects channel by channel, so an object stored
/// second and drawn first takes the first places.
#[test]
fn the_hybrid_walk_follows_the_channels() {
    let g3 = synth_untextured_g3_tmd();
    let mut two = parse(&g3).unwrap();
    two.objects.push(two.objects[0].clone());
    assert_eq!(hybrid_link_walk(&two, &g3).1, [0, 1]);
    let (_, c, total) = hybrid_link_walk_in(&two, &g3, Some(&[1, 0]));
    assert_eq!((c, total), (vec![1, 0], 2));
}

/// A sheet drawn from both sides has no smoothed normal, posed or not: its two
/// faces cancel, and the shader falls back to the facet.
#[test]
fn a_posed_two_sided_sheet_has_no_smooth_normal() {
    let corners = [[0.0, 0.0, 0.0], [371.0, 12.0, 5.0], [40.0, 533.0, 90.0f32]];
    for step in 0..64 {
        let (sin, cos) = (step as f32 * 0.37).sin_cos();
        let posed = corners.map(|[x, y, z]| {
            [
                x * cos - y * sin + 1234.5,
                x * sin + y * cos - 77.25,
                z + 3.3,
            ]
        });
        let positions: Vec<[f32; 3]> = posed.iter().chain(&posed).copied().collect();
        // The far side starts at another corner, as a retail pair's does.
        let normals = compute_smooth_normals(&positions, &[0, 1, 2, 4, 3, 5]);
        assert!(
            normals.iter().all(|n| *n == [0.0; 3]),
            "{step}: {normals:?}"
        );
    }
}

#[test]
fn a_build_without_normals_is_the_filtered_build_otherwise() {
    let buf = synth_pyramid_tmd();
    let tmd = parse(&buf).unwrap();
    let want = tmd_to_vram_mesh(&tmd, &buf);
    let got = tmd_to_vram_mesh_filtered_no_normals(&tmd, &buf, |_, _, _| true);
    assert!(!got.indices.is_empty() && got.normals.is_empty());
    assert_eq!(got.positions, want.positions);
    assert_eq!(got.indices, want.indices);
    assert_eq!(got.uvs, want.uvs);
    assert_eq!(got.cba_tsb, want.cba_tsb);
    assert_eq!(got.colors, want.colors);
}

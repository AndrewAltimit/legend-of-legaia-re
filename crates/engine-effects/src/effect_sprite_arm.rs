//! The render dispatcher's `0x4000` **sprite arm** as a per-frame mesh, for
//! every move-VM part that becomes a draw-kind-4 sprite node (move-VM op
//! `0x23`): battle summon / move-FX / effect-script scenes and the field's
//! ambient parts.
//!
//! `FUN_8001ADA4` case 4 (`actor[+0x56] == 4`) builds its node's geometry
//! into the scratch block `*(0x8007B85C) + 0x5DC00` and points every slot of
//! the actor's model list `+0x44` at it (`0x8001B08C..0x8001B0B4`); with
//! `+0x9E & 0x4000` the builder is `FUN_8002A5A4` (`jal` at `0x8001B0E8`),
//! one textured quad ([`crate::baka_impact_fx::sprite_arm_quad`]). The case
//! then falls into the ordinary model draw at `0x8001B160`, so the quad is
//! drawn exactly like a mesh part: scaled by `+0x72 / 0x1000` when that is
//! not `0x1000` (`0x8001B240..0x8001B2C4`), turned by the rotation banks,
//! and handed to the prim dispatcher with the colour word `+0x74` and level
//! `+0x78` - the ABE bit and ABR mode ORed into the packet, the packet
//! colour depth-cued toward the word's far colour
//! ([`legaia_render_kernels::sprite_arm::ColourWord`]).
//!
//! Unlike the `0x2000` ribbon arm, whose builder is battle-overlay code, the
//! sprite arm is SCUS-resident, so it draws in every mode.
//!
//! PORT: FUN_8001ADA4 (case 4's `0x4000` arm, `0x8001B0B8..0x8001B0EC`: the
//! builder call on the node's own `+0x9C` block, then the model-list draw)

use legaia_engine_vm::move_vm::ActorState;

use legaia_render_kernels::sprite_arm::{ColourWord, sprite_arm_quad};

/// The draw-kind-4 render mode (`actor[+0x56]`) the dispatcher's case 4
/// tests.
pub const DRAW_KIND_MULTI: u16 = 4;

/// `actor[+0x9E]` bit selecting the sprite arm.
pub const SPRITE_ARM_BIT: u16 = 0x4000;

/// Whether a part's state is a live sprite-arm node.
pub fn is_sprite_arm(s: &ActorState) -> bool {
    s.move_substate == DRAW_KIND_MULTI as i16 && s.field_9e & SPRITE_ARM_BIT != 0
}

/// The bytes the sprite-arm builder `FUN_8002A5A4` stores into the scratch
/// block for node `s` (out = the block's start, `+0x9E` the mode, `+0x9C`
/// the parameter block): the object header, four corners on the plane
/// `mode & 3` picks, one `GT4` (shape `(mode >> 3) & 7 == 0`) or `FT4`
/// packet with its group header, and twenty zero words after it. `None` off
/// the sprite arm, and for plane `3`, which leaves the three component
/// pointers in whatever registers the caller held (`0x8002A630`).
pub fn sprite_arm_image(s: &ActorState) -> Option<crate::effect_default_arm::ScratchImage> {
    let mut m = crate::effect_default_arm::ScratchImage::default();
    sprite_arm_image_for_actor_into(s, &mut m)?;
    Some(m)
}

/// [`sprite_arm_image`] into a reused image ([`sprite_arm_image_into`]):
/// the scratch block's list walk runs this one.
///
/// PORT: FUN_8002A5A4
pub fn sprite_arm_image_for_actor_into(
    s: &ActorState,
    m: &mut crate::effect_default_arm::ScratchImage,
) -> Option<()> {
    if !is_sprite_arm(s) {
        return None;
    }
    let mode = u32::from(s.field_9e);
    let src = |o: usize| u32::from(s.actor_u16(0x9C + o));
    sprite_arm_image_into(
        mode,
        &src,
        crate::effect_default_arm::SCRATCH_OFFSET + 0x8000_0000,
        m,
    )
}

/// [`sprite_arm_image`] on raw arguments: `mode` (`a1`), the parameter
/// block's halfwords (`src(off)` = `lhu off(a3)`) and the block's address
/// `out_va` (the header's pointers are absolute).
pub fn sprite_arm_image_of(
    mode: u32,
    src: &dyn Fn(usize) -> u32,
    out_va: u32,
) -> Option<crate::effect_default_arm::ScratchImage> {
    let mut m = crate::effect_default_arm::ScratchImage::default();
    sprite_arm_image_into(mode, src, out_va, &mut m)?;
    Some(m)
}

/// [`sprite_arm_image_of`] into `m`, which it clears first and whose storage
/// it reuses: the frame's list walk runs it once per sprite-arm node
/// ([`crate::effect_default_arm::DefaultArmScratch::walk_node`]). `None`
/// leaves `m` holding a partial image the caller must not store.
pub fn sprite_arm_image_into(
    mode: u32,
    src: &dyn Fn(usize) -> u32,
    out_va: u32,
    m: &mut crate::effect_default_arm::ScratchImage,
) -> Option<()> {
    m.clear();
    // 0x8002A5C4..0x8002A5F0: the header, one primitive over four vertices.
    let (vtop, prims) = (0x28u32, 0x48u32);
    // The largest image: a `GT4` packet after the group header, then the
    // twenty zero words.
    m.reserve((prims + 8 + 0x24 + 0x50) as usize);
    m.sw(0, 0);
    m.sw(4, 0);
    m.sw(8, 0);
    m.sw(0xC + 0x14, 1);
    m.sw(0xC + 4, 4);
    m.sw(0xC, out_va.wrapping_add(vtop));
    m.sw(0xC + 0xC, 0);
    m.sw(0xC + 0x10, out_va.wrapping_add(prims));
    // 0x8002A618..0x8002A670: the plane's component pointers (a2, t3, t2).
    let (pa, pb, pc) = match mode & 3 {
        0 => (vtop, vtop + 2, vtop + 4),
        1 => (vtop, vtop + 4, vtop + 2),
        2 => (vtop + 4, vtop + 2, vtop),
        _ => return None,
    };
    let half = |v: u32| {
        let v = i32::from(v as u16 as i16);
        (v + ((v as u32 >> 31) as i32)) >> 1
    };
    let (w, h) = (half(src(0x18)), half(src(0x1A)));
    let (nw, nh) = (w.wrapping_neg() as u32, h.wrapping_neg() as u32);
    let (w, h) = (w as u32, h as u32);
    for (k, (a, b)) in [(nw, nh), (w, nh), (nw, h), (w, h)].into_iter().enumerate() {
        let o = k as u32 * 8;
        m.sh(pa + o, a);
        m.sh(pb + o, b);
        m.sh(pc + o, 0);
    }
    // 0x8002A6CC..: the group header and the packet.
    m.sh(prims, 1);
    let t0 = prims + 8;
    let (tpage, clut) = (src(0x14), src(0x16));
    let (u0, v0, u1, v1) = (src(0xC), src(0xE), src(0x10), src(0x12));
    let uv0 = (clut << 16).wrapping_add(v0 << 8).wrapping_add(u0);
    let uv1 = (tpage << 16).wrapping_add(v0 << 8).wrapping_add(u1);
    let uv23 = ((v1 << 8).wrapping_add(u0)).wrapping_add(((v1 << 8).wrapping_add(u1)) << 16);
    let colour = |cmd: u32| ((src(4) | (src(6) << 16)) & 0xFF_FFFF).wrapping_add(cmd);
    let end = if (mode >> 3) & 7 == 0 {
        m.sh(prims + 2, 0x26);
        m.sb(prims + 5, 9);
        m.sb(prims + 7, 0x3C);
        let c = colour(0x3C00_0000);
        for o in [0, 4, 8, 0xC] {
            m.sw(t0 + o, c);
        }
        m.sw(t0 + 0x10, uv0);
        m.sw(t0 + 0x14, uv1);
        m.sw(t0 + 0x18, uv23);
        m.sw(t0 + 0x1C, 0x0008_0000);
        m.sw(t0 + 0x20, 0x0018_0010);
        t0 + 0x24
    } else {
        m.sh(prims + 2, 0x22);
        m.sb(prims + 5, 6);
        m.sb(prims + 7, 0x2C);
        m.sw(t0, colour(0x2C00_0000));
        m.sw(t0 + 4, uv0);
        m.sw(t0 + 8, uv1);
        m.sw(t0 + 0xC, uv23);
        m.sw(t0 + 0x10, 0x0008_0000);
        m.sw(t0 + 0x14, 0x0018_0010);
        t0 + 0x18
    };
    // 0x8002A858..0x8002A86C: twenty zero words.
    for k in 0..20 {
        m.sw(end + k * 4, 0);
    }
    Some(())
}

/// Whether the prim dispatcher draws the node's quad through handler bank
/// 3's split leaf: the colour word's mode bit `0x20` selects bank 3
/// (`FUN_80043390`), and bank 3 swaps only the gouraud-textured quad leaf
/// (kind 19, `FUN_80045BB4`) - a flat `FT4` takes bank 1's leaf whole.
fn splits_into_gt3s(
    quad: &legaia_render_kernels::sprite_arm::SpriteArmQuad,
    colour: &ColourWord,
) -> bool {
    colour.split_quads && quad.gouraud
}

/// Whether a sprite-arm node's quad draws as bank 3's sixteen `GT3`s, which
/// link on `AVSZ3` (the host's tessellated link offset).
pub fn sprite_arm_tessellated(s: &ActorState) -> bool {
    is_sprite_arm(s)
        && sprite_arm_quad(s.field_9e, s).is_some_and(|q| splits_into_gt3s(&q, &ColourWord::of(s)))
}

/// The node's quad as a local-space VRAM mesh (one quad, two triangles; or
/// sixteen triangles when the colour word routes it to bank 3's split leaf),
/// already scaled by `+0x72 / 0x1000`, with the colour word applied to the
/// packet colour and the TSB word. `None` for a state that is not a
/// sprite-arm node or whose plane selector is the uninitialised mode `3`.
pub fn sprite_arm_vram_mesh(s: &ActorState) -> Option<legaia_tmd::mesh::VramMesh> {
    if !is_sprite_arm(s) {
        return None;
    }
    let quad = sprite_arm_quad(s.field_9e, s)?;
    let colour = ColourWord::of(s);
    let rgb = colour.cue(quad.rgb);
    // A draw-time packet, not a resident TMD word: the prologue grade's
    // packet rewrite never reaches it (`TSB_RUNTIME_PACKET_BIT`).
    // A `GT4` (or bank 3's `GT3`s) carries one colour on every corner, so
    // it is tagged Gouraud for the dither the shaders cannot read off it
    // (`TSB_GOURAUD_BIT`). An `FT4` is tagged as one (`TSB_FLAT_QUAD_BIT`):
    // PCSX-Redux walks it whole, where the console splits both.
    let tsb = {
        let t = quad.tpage | (u16::from(colour.abr) << 5);
        let kind = if quad.gouraud {
            legaia_tmd::mesh::TSB_GOURAUD_BIT
        } else {
            legaia_tmd::mesh::TSB_FLAT_QUAD_BIT
        };
        legaia_tmd::mesh::pack_tsb_semi(t, colour.semi)
            | legaia_tmd::mesh::TSB_RUNTIME_PACKET_BIT
            | kind
    };
    let k = f32::from(s.field_72) / 4096.0;
    if splits_into_gt3s(&quad, &colour) {
        // Handler bank 3's gouraud-textured quad leaf `FUN_80045BB4`: the
        // quad goes out as sixteen `GT3`s, each cued per vertex.
        use legaia_render_kernels::sprite_arm::{SplitVertex, subdivide_quad_quad_wound};
        let corners = std::array::from_fn(|c| SplitVertex {
            pos: quad.verts[c],
            rgb: quad.rgb,
            uv: quad.uvs[c],
        });
        let tris = subdivide_quad_quad_wound(corners);
        let mut mesh = legaia_tmd::mesh::VramMesh {
            positions: Vec::with_capacity(tris.len() * 3),
            uvs: Vec::with_capacity(tris.len() * 3),
            cba_tsb: Vec::with_capacity(tris.len() * 3),
            indices: Vec::with_capacity(tris.len() * 3),
            normals: vec![[0.0; 3]; tris.len() * 3],
            colors: Vec::with_capacity(tris.len() * 3),
        };
        for v in tris.into_iter().flatten() {
            mesh.indices.push(mesh.positions.len() as u32);
            mesh.positions.push(v.pos.map(|c| f32::from(c) * k));
            mesh.uvs.push(v.uv);
            mesh.cba_tsb.push([quad.clut, tsb]);
            mesh.colors.push(colour.cue(v.rgb));
        }
        return Some(mesh);
    }
    let mut mesh = legaia_tmd::mesh::VramMesh {
        positions: Vec::with_capacity(4),
        uvs: Vec::with_capacity(4),
        cba_tsb: Vec::with_capacity(4),
        indices: vec![0, 1, 2, 2, 1, 3],
        normals: vec![[0.0; 3]; 4],
        colors: vec![rgb; 4],
    };
    for (v, uv) in quad.verts.iter().zip(quad.uvs) {
        mesh.positions.push(v.map(|c| f32::from(c) * k));
        mesh.uvs.push(uv);
        mesh.cba_tsb.push([quad.clut, tsb]);
    }
    Some(mesh)
}

thread_local! {
    /// Sheets the frame before is through with ([`reuse_sheet`]).
    static SHEETS: std::cell::RefCell<Vec<legaia_tmd::mesh::VramMesh>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Sheets kept for the next frame at most, and the corners of the largest
/// kept: a quad split into sixteen triangles.
const SHEETS_KEPT: usize = 256;
const SHEET_CORNERS: usize = 48;

/// Give back the mesh of a [`sprite_arm_draws`] draw a host has uploaded: a
/// keyframe-mesh node's sheets are copied into these from then on. The mist
/// on the overworld is some forty sheets, rebuilt every frame.
pub fn reuse_sheet(mesh: legaia_tmd::mesh::VramMesh) {
    if (1..=SHEET_CORNERS).contains(&mesh.positions.capacity()) {
        SHEETS.with_borrow_mut(|kept| {
            if kept.len() < SHEETS_KEPT {
                kept.push(mesh);
            }
        });
    }
}

/// A copy of `sheet`, in the storage of one given back if there is one.
fn sheet_like(sheet: &legaia_tmd::mesh::VramMesh) -> legaia_tmd::mesh::VramMesh {
    let mut m = SHEETS.with_borrow_mut(Vec::pop).unwrap_or_default();
    // Every field named, so that a new one is not left as the last user had it.
    let legaia_tmd::mesh::VramMesh {
        positions,
        uvs,
        cba_tsb,
        indices,
        normals,
        colors,
    } = &mut m;
    positions.clone_from(&sheet.positions);
    uvs.clone_from(&sheet.uvs);
    cba_tsb.clone_from(&sheet.cba_tsb);
    indices.clone_from(&sheet.indices);
    normals.clone_from(&sheet.normals);
    colors.clone_from(&sheet.colors);
    m
}

/// The sprite-arm draw of a part, in the same `(world_pos, rot)` form a
/// ribbon or a mesh part takes ([`crate::effect_ribbon::RibbonDraw`]).
///
/// The node's matrix is its rotation banks `+0x24 / +0x26 / +0x28` alone
/// (`FUN_80026988` on `actor + 0x24`); `+0x22` is not a rotation here - on a
/// keyframe-pose node it is the blend cursor.
///
/// This is the single-quad draw of a node on the ordinary model path. A node
/// in the keyframe-mesh mode draws one quad per posed part instead
/// ([`sprite_arm_draws`]).
pub fn sprite_arm_draw(s: &ActorState) -> Option<crate::effect_ribbon::RibbonDraw> {
    sprite_arm_draw_row(s, Default::default())
}

/// [`sprite_arm_draw`] under the deformation-table row the part's `+0x6D`
/// names ([`crate::part_shatter::shatter_part_mesh_row`]).
pub fn sprite_arm_draw_row(
    s: &ActorState,
    row: legaia_render_kernels::shatter::ShatterRow,
) -> Option<crate::effect_ribbon::RibbonDraw> {
    let mut mesh = sprite_arm_vram_mesh(s)?;
    // The model draw's `+0x7A` gate ([`crate::part_shatter`]).
    crate::part_shatter::apply_part_shatter_row(
        &mut mesh,
        crate::part_shatter::part_shatter_word(s),
        row,
    );
    Some(crate::effect_ribbon::RibbonDraw {
        pose: None,
        builder: crate::effect_ribbon::Kind4Builder::Sprite,
        mesh,
        build_cycles: 0,
        node: None,
        world_pos: [s.world_x as f32, s.world_y as f32, s.world_z as f32],
        rot: crate::effect_ribbon::node_rotation(s),
        flags_52: s.field_52,
        single_sided: !legaia_render_kernels::sprite_arm::ColourWord::of(s).double_sided
            && crate::part_shatter::part_shatter_word(s) == 0,
        tessellated: sprite_arm_tessellated(s)
            && crate::part_shatter::part_shatter_word(s) == 0
            && s.field_42 == 0,
        near_buckets: crate::effect_ribbon::links_near_buckets(s.flags),
        off_screen_test: legaia_render_kernels::sprite_arm::ColourWord::of(s).quads_off_screen,
        // A split quad's sixteen pieces link on their own means; an unsplit
        // one reaches a leaf that tests the word's `0x10000000`.
        far_corner: legaia_render_kernels::sprite_arm::ColourWord::of(s).far_corner
            && !sprite_arm_tessellated(s)
            && crate::effect_ribbon::node_reaches_dispatcher(s),
        object_effect_kind: s.field_42,
        object_effect_scale: f32::from(s.field_72) / 4096.0,
        near_reject_depth: crate::effect_ribbon::node_near_reject_depth(s),
        shattered: crate::part_shatter::part_shatter_word(s) != 0,
        shard_off: crate::part_shatter::shard_offset(
            crate::part_shatter::part_shatter_word(s),
            row,
        ),
    })
}

/// Every quad a sprite-arm node draws.
///
/// Case 4 points **every** slot of the node's model list at the one built
/// quad (`0x8001B08C..0x8001B0B4`), and on falling into the model draw it
/// tests `+0x5A == 6` (`0x8001B160`): a node in the keyframe-mesh mode -
/// seated by move-VM op `0x3C`, which also sets the list's count - is drawn
/// by the animated renderer `FUN_8001B964` with `+0x4C` as its clip, so slot
/// `i` is the quad posed by part `i`'s blended keyframe
/// ([`legaia_engine_vm::move_vm::keyframe_pose_entries`], decoded as
/// `FUN_8001BE80` does): rotated `Rz * Ry * Rx` about its own centre, then
/// translated, all under the node's render scale. `map01`'s mist puffs are
/// this shape - eight sheets per node, spread across the ridge line by the
/// keyframes, where the ordinary path would stack them on the node.
///
/// A keyframe-mesh node without a seated pose block draws nothing (retail's
/// renderer refuses a clip whose part count is not the list's), nor does one
/// at render scale `0`. Any other
/// sprite-arm node is the one quad of [`sprite_arm_draw`].
///
/// PORT: FUN_8001ADA4 (`0x8001B160..0x8001B19C`, the `+0x5A == 6` hand-off
/// to the animated renderer)
/// PORT: FUN_8001B964 (the per-part pose of a sprite-arm node's slots)
pub fn sprite_arm_draws(s: &ActorState) -> Vec<crate::effect_ribbon::RibbonDraw> {
    sprite_arm_draws_row(s, Default::default())
}

/// [`sprite_arm_draws`] under the deformation-table row the part's `+0x6D`
/// names.
pub fn sprite_arm_draws_row(
    s: &ActorState,
    row: legaia_render_kernels::shatter::ShatterRow,
) -> Vec<crate::effect_ribbon::RibbonDraw> {
    let Some(mut base) = sprite_arm_draw_row(s, row) else {
        return Vec::new();
    };
    if s.move_submode != 6 {
        return vec![base];
    }
    // The animated renderer draws nothing at render scale `0`
    // (`beq v0,zero` at `0x8001B9A0`, past every part).
    if s.field_72 == 0 {
        return Vec::new();
    }
    const A: f32 = std::f32::consts::TAU / 4096.0;
    let k = f32::from(s.field_72) / 4096.0;
    // One copy of the rest corners, shared by every posed object.
    let rest: std::sync::Arc<[[f32; 3]]> = base.mesh.positions.as_slice().into();
    let sheet = std::mem::take(&mut base.mesh);
    let draws = legaia_engine_vm::move_vm::keyframe_pose_entries(s)
        .iter()
        .map(|entry| {
            let t = legaia_actor_formats::player_anm::BoneTransform::decode(entry);
            let (sx, cx) = ((t.r_x as f32) * A).sin_cos();
            let (sy, cy) = ((t.r_y as f32) * A).sin_cos();
            let (sz, cz) = ((t.r_z as f32) * A).sin_cos();
            let mut d = base.clone();
            d.mesh = sheet_like(&sheet);
            d.pose = Some(crate::effect_ribbon::ObjectPose {
                entry: (
                    [t.t_x as i16, t.t_y as i16, t.t_z as i16],
                    [t.r_x as i16, t.r_y as i16, t.r_z as i16],
                ),
                rest: rest.clone(),
            });
            for p in &mut d.mesh.positions {
                let [x, y, z] = *p;
                // Rx, then Ry, then Rz (the product `Rz * Ry * Rx`).
                let (y, z) = (y * cx - z * sx, y * sx + z * cx);
                let (x, z) = (x * cy + z * sy, -x * sy + z * cy);
                let (x, y) = (x * cz - y * sz, x * sz + y * cz);
                *p = [
                    x + t.t_x as f32 * k,
                    y + t.t_y as f32 * k,
                    z + t.t_z as f32 * k,
                ];
            }
            d
        })
        .collect();
    reuse_sheet(sheet);
    draws
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node() -> ActorState {
        let mut s = ActorState {
            move_substate: DRAW_KIND_MULTI as i16,
            field_9e: SPRITE_ARM_BIT, // plane XY
            field_72: 0x2000,
            // ABE on, ABR 1, black far colour, no cue.
            field_74: 0xC100_0000,
            field_78: 0,
            ..Default::default()
        };
        s.set_actor_u16(0xB4, 0x40); // w
        s.set_actor_u16(0xB6, 0x20); // h
        s.set_actor_u16(0xA8, 0x10); // u0
        s.set_actor_u16(0xAA, 0x20); // v0
        s.set_actor_u16(0xAC, 0x2F); // u1
        s.set_actor_u16(0xAE, 0x3F); // v1
        s.set_actor_u16(0xB0, 0x0015); // tpage
        s.set_actor_u16(0xB2, 0x7DC0); // clut
        s.set_actor_u32(0xA0, 0x0080_8080);
        s
    }

    /// Op `2F 15` raises `0x00800000` on the node, which the render dispatcher
    /// reads as ten entries nearer whatever the node draws.
    #[test]
    fn a_node_with_the_near_bit_links_ten_buckets_nearer() {
        let mut s = node();
        s.flags = 0x0004_4880;
        assert!(!sprite_arm_draw(&s).unwrap().near_buckets);
        s.flags |= 0x0080_0000;
        assert!(sprite_arm_draw(&s).unwrap().near_buckets);
    }

    #[test]
    fn a_sprite_arm_node_draws_one_scaled_blended_quad() {
        let m = sprite_arm_vram_mesh(&node()).expect("a sprite-arm node");
        assert_eq!(m.indices, vec![0, 1, 2, 2, 1, 3]);
        // `(∓w/2, ∓h/2)` at +0x72 = 2.0.
        assert_eq!(m.positions[0], [-64.0, -32.0, 0.0]);
        assert_eq!(m.positions[3], [64.0, 32.0, 0.0]);
        assert_eq!(m.uvs[0], [0x10, 0x20]);
        assert_eq!(m.uvs[3], [0x2F, 0x3F]);
        let [cba, tsb] = m.cba_tsb[0];
        assert_eq!(cba, 0x7DC0);
        assert_eq!(tsb & 0x7F, 0x15 | (1 << 5), "ABR 1 ORed into the tpage");
        assert_ne!(
            tsb & legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT,
            0,
            "ABE on"
        );
        assert_ne!(
            tsb & legaia_tmd::mesh::TSB_RUNTIME_PACKET_BIT,
            0,
            "a draw-time packet, outside the prologue grade's TMD-word rewrite"
        );
        // `+0x78` bit 0 is forced on a non-zero mode byte, so the cue moves
        // the colour by less than one step toward black.
        assert_eq!(m.colors[0], [0x7F, 0x7F, 0x7F]);
    }

    /// PROT 0920's storm clouds (`0x801F8244..0x801F8304`): colour word
    /// `0xE9000000`, whose mode bit `0x20` sends the gouraud quad through
    /// bank 3's split leaf as sixteen `GT3`s; a flat quad (`+0x9E` texture
    /// mode non-zero) keeps bank 1's one `FT4`.
    #[test]
    fn a_bank_3_colour_word_splits_the_gouraud_quad_into_sixteen_gt3s() {
        let mut s = node();
        s.field_74 = 0xE900_0000;
        let m = sprite_arm_vram_mesh(&s).expect("a sprite-arm node");
        assert_eq!(m.indices.len(), 16 * 3);
        assert_eq!(m.positions.len(), 16 * 3);
        // The first triangle is centre / centre-corner-0 midpoint / ...
        assert_eq!(m.positions[0], [0.0, 0.0, 0.0]);
        assert!(sprite_arm_draw(&s).unwrap().tessellated);
        // One colour on every corner, still a Gouraud packet: tagged for the
        // dither the shader cannot read off a zero colour derivative.
        assert!(
            m.cba_tsb
                .iter()
                .all(|ct| ct[1] & legaia_tmd::mesh::TSB_GOURAUD_BIT != 0)
        );
        let mut flat = s.clone();
        flat.field_9e |= 1 << 3;
        let m = sprite_arm_vram_mesh(&flat).expect("a sprite-arm node");
        assert_eq!(m.indices, vec![0, 1, 2, 2, 1, 3]);
        assert_eq!(
            m.cba_tsb[0][1] & legaia_tmd::mesh::TSB_GOURAUD_BIT,
            0,
            "an FT4"
        );
        assert_ne!(
            m.cba_tsb[0][1] & legaia_tmd::mesh::TSB_FLAT_QUAD_BIT,
            0,
            "tagged for the PCSX-Redux quad walk"
        );
        assert!(!sprite_arm_draw(&flat).unwrap().tessellated);
        assert!(!sprite_arm_draw(&node()).unwrap().tessellated);
    }

    #[test]
    fn a_keyframe_pose_node_draws_one_quad_per_posed_part() {
        let mut s = node();
        s.field_72 = 0x1000;
        assert_eq!(sprite_arm_draws(&s).len(), 1, "the ordinary path");
        s.move_submode = 6;
        assert!(
            sprite_arm_draws(&s).is_empty(),
            "mode 6 without a pose block draws nothing"
        );
        // Two parts, X = -256 and +128, no rotation.
        s.keyframe_pose = vec![
            [0, 0, 0, -256, 0, 64, 0, 0, 0, -256, 0, 64],
            [0, 0, 0, 128, 0, 0, 0, 0, 0, 128, 0, 0],
        ];
        let d = sprite_arm_draws(&s);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].mesh.positions[0], [-256.0 - 32.0, -16.0, 64.0]);
        assert_eq!(d[1].mesh.positions[3], [128.0 + 32.0, 16.0, 0.0]);
        // The node's own matrix is its rotation banks; the blend cursor
        // `+0x22` is not a rotation.
        s.y_rot = 0x400;
        assert_eq!(d[0].rot, sprite_arm_draws(&s)[0].rot);
    }

    #[test]
    fn only_the_0x4000_arm_of_draw_kind_4_is_a_sprite() {
        let mut s = node();
        s.field_9e = 0x2000;
        assert!(sprite_arm_vram_mesh(&s).is_none(), "the ribbon arm");
        s.field_9e = 0;
        assert!(sprite_arm_vram_mesh(&s).is_none(), "the default arm");
        let mut s = node();
        s.move_substate = 5;
        assert!(sprite_arm_vram_mesh(&s).is_none(), "not draw kind 4");
        let mut s = node();
        s.field_9e = SPRITE_ARM_BIT | 3;
        assert!(
            sprite_arm_vram_mesh(&s).is_none(),
            "plane 3 is uninitialised"
        );
    }
}

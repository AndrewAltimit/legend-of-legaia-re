//! The move-VM actor's draw words, decoded the way the render dispatcher
//! reads them: the `+0x74` colour word with its `+0x78` depth-cue level
//! ([`ColourWord`]) and the `0x4000` sprite arm's one textured quad
//! ([`sprite_arm_quad`]).
//!
//! Every surface that draws a move-VM part reads these two - the summon
//! scene graph and the effect arms in `engine-effects`, the Baka Fighter
//! impact effect in `engine-minigames` - so they sit here, beside the prim
//! dispatcher ([`crate::prim_dispatch`]) that consumes the colour word.

use legaia_engine_vm::move_vm::ActorState;

/// The colour word `+0x74` and depth-cue level `+0x78` the draw hands the
/// prim dispatcher `FUN_80043390`, decoded the way that routine decodes
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColourWord {
    /// Bit 31 - the GP0 ABE bit the dispatcher ORs into every packet
    /// (`srl s6,a1,0x1f; sll s6,s6,0x19` at `0x80043510`).
    pub semi: bool,
    /// `(a1 >> 24) & 3` - the ABR mode ORed into the packets' tpage bits
    /// (`0x80043504..0x8004350C`).
    pub abr: u8,
    /// The low 24 bits - the GTE far colour the depth cue blends toward
    /// (`ctc2` into `RFC/GFC/BFC` at `0x800434C8..0x800434D0`).
    pub far: [u8; 3],
    /// The depth-cue level, `IR0` for every fog-bank prim (`lwc2 t0,
    /// -0x2DC(t2)` in the bank handlers) - `+0x78`, with bit 0 forced when
    /// the mode byte is non-zero (`ori a2,a2,1` at `0x800433CC`). The
    /// dispatcher stores it unclamped (`sw a2,-0x2DC(t2)` at `0x800433F0`),
    /// so a level of `0x1000` under a non-zero mode byte loads `0x1001`: one
    /// step past the far colour, which takes every channel baked brighter
    /// than it one unit below it ([`Self::cue`]).
    pub ir0: u16,
    /// Mode bit `0x20` (`lui s1,0x2000` / `and` at `0x800434EC..0x800434F0`):
    /// the dispatcher selects handler bank 3 (`ori s2,s2,0xF0`), whose
    /// gouraud-textured quad leaf `FUN_80045BB4` (kind 19) draws each quad as
    /// sixteen `POLY_GT3`s instead of one `GT4` ([`subdivide_quad`]). Bank 3
    /// shares every other kind's leaf with bank 1.
    pub split_quads: bool,
    /// Mode bit `0x08` (word bit `0x08000000`): the dispatcher lowers the
    /// `NCLIP` area mask to `0x7FFFFFFF` (`0x80043520..0x80043540`), so no
    /// packet is rejected by its winding and the mesh draws both sides.
    pub double_sided: bool,
    /// Mode bit `0x10` (word bit `0x10000000`), on a word that reaches a
    /// depth-cued bank. The dispatcher stages the word's top byte at
    /// `0x1F800043` (`sb s6,-0x2D1(t2)` at `0x800433D8`) and forces the
    /// level's bit 0 for any non-zero mode byte (`ori a2,a2,1` at
    /// `0x800433CC`), so such a word always takes bank 1, 2 or 3; the cued
    /// leaves test the byte's `0x10` (`lb s3,-0x2D1(t2)` / `andi s3,s3,0x10`,
    /// `0x80045280..0x8004528C` in `FUN_80045194`) and link the primitive at
    /// its farthest corner's `SZ` instead of the `AVSZ` mean. Bank 3's
    /// sixteen-way quad leaf `FUN_80045BB4` makes no such test
    /// ([`Self::links_at_far_corner`]).
    pub far_corner: bool,
    /// Mode bit `0x40` (word bit `0x40000000`): the gouraud-textured quad
    /// leaves (`0x80045584`, `0x80045988`) run the off-screen test
    /// `FUN_80044798` and drop a quad with every corner past one edge, as the
    /// triangle leaves do under any word. No pixel shows it, but the dropped
    /// packet costs the GPU nothing and leaves the draw mode alone: Scale
    /// Lizard's rocks draw under `0x48000000`.
    pub quads_off_screen: bool,
}

impl ColourWord {
    /// Decode the part's `+0x74` word and `+0x78` level.
    ///
    /// The low-bit raise is the dispatcher's alone (`0x800433CC`), and two
    /// kinds of node never reach it. The model draw hands a node with `+0x42`
    /// raised to the table renderer `FUN_8002735C` (`bne s7,zero` at
    /// `0x8001B454`, the call at `0x8001B594`) and one with a deformation
    /// weight `+0x7A` to its sibling `FUN_80029888` (`0x8001B464`, the call at
    /// `0x8001B560`). Both load `IR0` from their level argument as it came
    /// (`sw a2,0x160(sp)` / `lwc2 IR0,0x160(sp)` at `0x80027390` /
    /// `0x80027564`; `sw a2,0xa8(sp)` / `lwc2 IR0,0xa8(sp)` at `0x800298CC` /
    /// `0x80029B90`), so such a node at level `0` draws its baked colours
    /// uncued.
    pub fn of(st: &ActorState) -> Self {
        let mut word = Self::from_words(st.field_74, st.field_78);
        if st.field_42 != 0 || st.field_7a != 0 {
            word.ir0 = st.field_78;
        }
        word
    }

    /// Decode a raw `+0x74` colour word `w` and `+0x78` level `level` - for
    /// a caller that holds the two words without a move-VM actor (the Baka
    /// Fighter afterimage, whose spawn writes them directly).
    pub fn from_words(w: u32, level: u16) -> Self {
        let mode = (w >> 24) as u8;
        let mut ir0 = level;
        if mode != 0 {
            ir0 |= 1;
        }
        ColourWord {
            semi: w >> 31 != 0,
            abr: mode & 3,
            far: [w as u8, (w >> 8) as u8, (w >> 16) as u8],
            ir0,
            split_quads: mode & 0x20 != 0,
            double_sided: mode & 0x08 != 0,
            far_corner: mode & 0x10 != 0,
            quads_off_screen: mode & 0x40 != 0,
        }
    }

    /// Whether the draw's primitives link at their farthest corner
    /// ([`Self::far_corner`]): every cued leaf tests the bit but bank 3's
    /// split quad leaf `FUN_80045BB4`, whose sixteen `GT3`s each link on their
    /// own `AVSZ3`.
    pub fn links_at_far_corner(&self) -> bool {
        self.far_corner && !self.split_quads
    }

    /// A packet colour after the depth cue: `c + (far - c) * IR0 >> 12`
    /// per channel (the GTE `DPCS` the fog banks run, exact: with the far
    /// colour at `byte << 4` the GTE's `c << 16 + (far - (c << 4)) * IR0`
    /// shifted down by `16` is this floor). `IR0` is the register's signed
    /// halfword (`lwc2` sign-extends it).
    pub fn cue(&self, c: [u8; 3]) -> [u8; 3] {
        let ir0 = i32::from(self.ir0 as i16);
        std::array::from_fn(|k| {
            let (c, f) = (i32::from(c[k]), i32::from(self.far[k]));
            (c + (((f - c) * ir0) >> 12)).clamp(0, 255) as u8
        })
    }
}

/// One vertex of a quad the bank-3 leaf splits: position, colour, texel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitVertex {
    pub pos: [i16; 3],
    pub rgb: [u8; 3],
    pub uv: [u8; 2],
}

/// PORT: FUN_80045BB4 - the bank-3 `GT4` leaf's split of one quad (corners
/// in packet order `0..3`, triangles `(0, 1, 2)` / `(2, 1, 3)`) into sixteen
/// triangles, as vertex triples in emit order.
///
/// The leaf averages the four corners into a centre (`0x80045D04..
/// 0x80045DDC`: positions `sra 2` of the summed halfwords, colour and UV
/// bytes `srl 2` of their sums), then for each of the four rim edges forms
/// the triangle centre / corner / next corner (`0x80045E0C..0x80045E6C`, the
/// corner pointer wrapping back by `0x40` on the last edge) and splits it at
/// its three edge midpoints (`0x80045E7C..0x80045F44`): colours as
/// `((a & 0xFEFEFE) >> 1) + ((b & 0xFEFEFE) >> 1)`, texels as the `srl 1` of
/// the byte sum and positions as the `sra 1` of the halfword sum. The packed
/// byte table it stages at `-0x2B4(t2)` picks each sub-triangle's three of
/// the six points: `(0, 3, 5)`, `(1, 3, 4)`, `(2, 4, 5)`, `(3, 4, 5)` - three
/// corner triangles and the middle one. Each goes out as one `POLY_GT3`
/// (code `0x34`, `0x80045DE4`); the depth cue then runs per vertex (`DPCT`
/// at `0x80045F68`) exactly as on an unsplit packet, so a caller cues the
/// returned colours itself. What the split changes on screen is the affine
/// texture map: sixteen small triangles follow the perspective far more
/// closely than one large quad.
pub fn subdivide_quad(c: [SplitVertex; 4]) -> Vec<[SplitVertex; 3]> {
    let centre = SplitVertex {
        pos: std::array::from_fn(|k| {
            (c.iter().map(|v| i32::from(v.pos[k])).sum::<i32>() >> 2) as i16
        }),
        rgb: std::array::from_fn(|k| {
            (c.iter().map(|v| u32::from(v.rgb[k])).sum::<u32>() >> 2) as u8
        }),
        uv: std::array::from_fn(|k| (c.iter().map(|v| u32::from(v.uv[k])).sum::<u32>() >> 2) as u8),
    };
    let mid = |a: SplitVertex, b: SplitVertex| SplitVertex {
        pos: std::array::from_fn(|k| ((i32::from(a.pos[k]) + i32::from(b.pos[k])) >> 1) as i16),
        rgb: std::array::from_fn(|k| (a.rgb[k] >> 1) + (b.rgb[k] >> 1)),
        uv: std::array::from_fn(|k| ((u32::from(a.uv[k]) + u32::from(b.uv[k])) >> 1) as u8),
    };
    // The quad's rim in winding order: packet corners 0, 1, 3, 2.
    let rim = [c[0], c[1], c[3], c[2]];
    let mut out = Vec::with_capacity(16);
    for e in 0..4 {
        // Points 0..2 the triangle's corners, 3..5 its edge midpoints.
        let (p0, p1, p2) = (centre, rim[e], rim[(e + 1) % 4]);
        let (p3, p4, p5) = (mid(p0, p1), mid(p1, p2), mid(p0, p2));
        out.push([p0, p3, p5]);
        out.push([p1, p3, p4]);
        out.push([p2, p4, p5]);
        out.push([p3, p4, p5]);
    }
    out
}

/// [`subdivide_quad`]'s sixteen triangles, each wound as the whole quad is.
///
/// The leaf culls once, on the quad: it runs `NCLIP` over packet corners
/// `0..2` (`cop2 0x1400006` at `0x80045C38`) and splits only a quad that
/// passes, so its sub-triangles are never culled one by one. Read as
/// triangles in their emit order, the rim triangles `(1, 3, 4)` and
/// `(2, 4, 5)` of every edge wind against the quad, and a host that culls
/// per triangle drops them: a single-sided split quad drew as its inner
/// diamond (Puera's card, arms 4 and 5 of `0x94`). Swapping a triangle's last
/// two corners changes neither its pixels nor its interpolation, so a host
/// that culls per triangle culls these exactly as the leaf culls the quad.
pub fn subdivide_quad_quad_wound(c: [SplitVertex; 4]) -> Vec<[SplitVertex; 3]> {
    let f = |v: &SplitVertex| v.pos.map(i64::from);
    let normal = |a: [i64; 3], b: [i64; 3], d: [i64; 3]| {
        let (u, v) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [d[0] - a[0], d[1] - a[1], d[2] - a[2]],
        );
        [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]
    };
    let quad = normal(f(&c[0]), f(&c[1]), f(&c[2]));
    subdivide_quad(c)
        .into_iter()
        .map(|mut t| {
            let n = normal(f(&t[0]), f(&t[1]), f(&t[2]));
            if n[0] * quad[0] + n[1] * quad[1] + n[2] * quad[2] < 0 {
                t.swap(1, 2);
            }
            t
        })
        .collect()
}

/// One quad the `0x4000` sprite arm builds, in the part's model space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpriteArmQuad {
    /// The four vertices, packet order `0..3` (the index words
    /// `0x00080000` / `0x00180010`).
    pub verts: [[i16; 3]; 4],
    /// Each vertex's texel.
    pub uvs: [[u8; 2]; 4],
    /// The CLUT word (hi half of the first UV word).
    pub clut: u16,
    /// The tpage word (hi half of the second UV word).
    pub tpage: u16,
    /// The packet colour (`+0xA0`'s low 24 bits).
    pub rgb: [u8; 3],
    /// `GT4` (`0x3C`) when `(mode >> 3) & 7 == 0`, else `FT4` (`0x2C`). The
    /// four colours are one word either way.
    pub gouraud: bool,
}

/// PORT: FUN_8002A5A4 - the render dispatcher's `0x4000` **sprite arm**:
/// one textured quad out of a draw-kind-4 node's `+0x9C` block.
///
/// `mode` is `+0x9E`; its low two bits pick the plane - `0` puts the quad in
/// XY, `1` in XZ, `2` in ZY - with the vertices at `(∓w/2, ∓h/2)` in packet
/// order (`w = +0xB4`, `h = +0xB6`, each halved toward zero -
/// `srl 0x1f; addu; sra 1`). Mode `3` reaches the vertex stores through
/// three pointers no arm initialised (`0x8002A628` falls to `0x8002A67C`
/// with `a2` still the call's count argument), so it returns `None` rather
/// than inventing a plane. The UV words are built with an **unmasked**
/// `addu` chain - `(clut << 16) + (v0 << 8) + u0`, `(tpage << 16) + (v0 << 8)
/// + u1`, `((v1 << 8) + u0) + (((v1 << 8) + u1) << 16)` - so a halfword past
/// `0xFF` carries into the byte above it, and that is what the GPU reads;
/// the port packs and unpacks the same words. `u0 = +0xA8`, `v0 = +0xAA`,
/// `u1 = +0xAC`, `v1 = +0xAE`, `tpage = +0xB0`, `clut = +0xB2`.
pub fn sprite_arm_quad(mode: u16, st: &ActorState) -> Option<SpriteArmQuad> {
    let half =
        |v: i16| -> i16 { ((i32::from(v) + ((i32::from(v) as u32 >> 31) as i32)) >> 1) as i16 };
    let hw = half(st.actor_u16(0xB4) as i16);
    let hh = half(st.actor_u16(0xB6) as i16);
    let corners = [(-hw, -hh), (hw, -hh), (-hw, hh), (hw, hh)];
    let verts = match mode & 3 {
        0 => corners.map(|(a, b)| [a, b, 0]),
        1 => corners.map(|(a, b)| [a, 0, b]),
        2 => corners.map(|(a, b)| [0, b, a]),
        _ => return None,
    };
    let u0 = u32::from(st.actor_u16(0xA8));
    let v0 = u32::from(st.actor_u16(0xAA));
    let u1 = u32::from(st.actor_u16(0xAC));
    let v1 = u32::from(st.actor_u16(0xAE));
    let tpage = u32::from(st.actor_u16(0xB0));
    let clut = u32::from(st.actor_u16(0xB2));
    let w1 = (clut << 16).wrapping_add(v0 << 8).wrapping_add(u0);
    let w2 = (tpage << 16).wrapping_add(v0 << 8).wrapping_add(u1);
    let w3 = ((v1 << 8).wrapping_add(u0)).wrapping_add(((v1 << 8).wrapping_add(u1)) << 16);
    let uv = |w: u32| [w as u8, (w >> 8) as u8];
    let colour = st.actor_u32(0xA0);
    Some(SpriteArmQuad {
        verts,
        uvs: [uv(w1), uv(w2), uv(w3), uv(w3 >> 16)],
        clut: (w1 >> 16) as u16,
        tpage: (w2 >> 16) as u16,
        rgb: [colour as u8, (colour >> 8) as u8, (colour >> 16) as u8],
        gouraud: (mode >> 3) & 7 == 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_uv_words_carry_like_the_addu_chain() {
        let mut st = ActorState::new();
        st.set_actor_u16(0xB4, 0x20);
        st.set_actor_u16(0xB6, 0x20);
        st.set_actor_u16(0xA8, 0x100); // u0 past a byte: carries into v
        st.set_actor_u16(0xAA, 0x20);
        st.set_actor_u16(0xAC, 0x11F);
        st.set_actor_u16(0xAE, 0x3F);
        st.set_actor_u16(0xB0, 0x15);
        st.set_actor_u16(0xB2, 0x7DC0);
        let q = sprite_arm_quad(0, &st).unwrap();
        assert_eq!(q.uvs[0], [0x00, 0x21]);
        assert_eq!(q.uvs[1], [0x1F, 0x21]);
        assert_eq!(q.uvs[2], [0x00, 0x40]);
        assert_eq!(q.uvs[3], [0x1F, 0x40]);
        assert!(sprite_arm_quad(3, &st).is_none(), "mode 3 has no plane");
        assert_eq!(sprite_arm_quad(1, &st).unwrap().verts[0], [-0x10, 0, -0x10]);
        assert_eq!(sprite_arm_quad(2, &st).unwrap().verts[1], [0, -0x10, 0x10]);
    }

    #[test]
    fn the_depth_cue_lerps_toward_the_far_colour() {
        let c = ColourWord {
            semi: true,
            abr: 1,
            far: [0, 0, 0],
            ir0: 0x800,
            split_quads: false,
            double_sided: false,
            far_corner: false,
            quads_off_screen: false,
        };
        assert_eq!(c.cue([0x80, 0x40, 0xFF]), [0x40, 0x20, 0x7F]);
    }

    /// A full level under a non-zero mode byte loads `0x1001`: a channel
    /// baked brighter than the far colour lands one unit below it, one baked
    /// darker on it; a zero mode byte keeps `0x1000` and lands on it.
    #[test]
    fn a_mode_byte_lifts_a_full_level_one_step_past_the_far_colour() {
        let raised = ColourWord::from_words(0x8020_2020, 0x1000);
        assert_eq!(raised.ir0, 0x1001);
        assert_eq!(raised.cue([0x80, 0x10, 0x20]), [0x1F, 0x20, 0x20]);
        let plain = ColourWord::from_words(0x0020_2020, 0x1000);
        assert_eq!(plain.ir0, 0x1000);
        assert_eq!(plain.cue([0x80, 0x10, 0x20]), [0x20, 0x20, 0x20]);
    }

    /// Scale Lizard's rock word turns the quads' off-screen test on; a
    /// kind-19 quad under Kemaro's floor word runs it too, a bare double-sided
    /// word does not.
    #[test]
    fn the_0x40_bit_turns_the_quads_off_screen_test_on() {
        let on = |w: u32| ColourWord::from_words(w, 0).quads_off_screen;
        assert!(on(0x4800_0000) && on(0x6800_0000));
        assert!(!on(0x0800_0000) && !on(0x877F_7F7F));
    }

    /// The raise is the dispatcher's: a node the model draw hands to a table
    /// renderer (`+0x42` raised, or a deformation weight `+0x7A`) keeps its
    /// level, so Kemaro's floor (`0x68000000`, level `0`) draws its baked
    /// rows as they are where a dispatched node loses a unit a channel.
    #[test]
    fn a_table_renderer_node_keeps_its_level_unraised() {
        let mut st = ActorState::new();
        st.field_74 = 0x6800_0000;
        st.field_78 = 0;
        assert_eq!(ColourWord::of(&st).ir0, 1);
        assert_eq!(
            ColourWord::of(&st).cue([0x30, 0x44, 0x80]),
            [0x2F, 0x43, 0x7F]
        );
        st.field_42 = 1;
        assert_eq!(ColourWord::of(&st).ir0, 0);
        assert_eq!(
            ColourWord::of(&st).cue([0x30, 0x44, 0x80]),
            [0x30, 0x44, 0x80]
        );
        st.field_42 = 0;
        st.field_7a = 0x100;
        assert_eq!(ColourWord::of(&st).ir0, 0);
        // The rest of the word decodes alike.
        assert!(ColourWord::of(&st).split_quads && ColourWord::of(&st).double_sided);
    }

    /// Inferno's wall `0x58000000` links at its farthest corner; its floor's
    /// `0x78000080` takes bank 3's split leaf, which links each piece at its
    /// own mean; a word without `0x10` (`0xC9000000`) never does.
    #[test]
    fn the_far_corner_bit_reaches_the_cued_leaves_only() {
        assert!(ColourWord::from_words(0x5800_0000, 0).links_at_far_corner());
        let floor = ColourWord::from_words(0x7800_0080, 0x1000);
        assert!(floor.far_corner && !floor.links_at_far_corner());
        assert!(!ColourWord::from_words(0xC900_0000, 0x1000).links_at_far_corner());
    }

    /// Every split triangle winds as the quad it came from.
    #[test]
    fn a_split_quad_s_triangles_keep_the_quad_s_winding() {
        let v = |x: i16, y: i16| SplitVertex {
            pos: [x, y, 0],
            rgb: [0x80; 3],
            uv: [0, 0],
        };
        let c = [v(-64, -64), v(64, -64), v(-64, 64), v(64, 64)];
        let z = |t: &[SplitVertex; 3]| {
            let (a, b, d) = (t[0].pos, t[1].pos, t[2].pos);
            (i32::from(b[0]) - i32::from(a[0])) * (i32::from(d[1]) - i32::from(a[1]))
                - (i32::from(b[1]) - i32::from(a[1])) * (i32::from(d[0]) - i32::from(a[0]))
        };
        let raw = subdivide_quad(c);
        assert!(
            raw.iter().any(|t| z(t) < 0),
            "the emit order mixes windings"
        );
        let wound = subdivide_quad_quad_wound(c);
        assert_eq!(wound.len(), 16);
        assert!(wound.iter().all(|t| z(t) > 0));
    }

    fn sv(x: i16, z: i16, g: u8, u: u8, v: u8) -> SplitVertex {
        SplitVertex {
            pos: [x, 0, z],
            rgb: [g, g, g],
            uv: [u, v],
        }
    }

    /// One quad through the leaf's arithmetic: the centre is the `>> 2` of
    /// the corner sums, each midpoint the `>> 1` of its pair (colours with
    /// each half's low bit dropped first), sixteen triangles tiling the quad.
    #[test]
    fn a_bank_3_quad_splits_into_sixteen_interpolated_triangles() {
        let q = [
            sv(0, 0, 0x00, 0, 0),
            sv(64, 0, 0x41, 63, 0),
            sv(0, 65, 0x41, 0, 63),
            sv(64, 65, 0x81, 63, 63),
        ];
        let t = subdivide_quad(q);
        assert_eq!(t.len(), 16);
        // Centre: positions and bytes `>> 2` of the corner sums.
        let c = t[0][0];
        assert_eq!(c.pos, [32, 0, 32]);
        assert_eq!(c.rgb, [((0x41u32 + 0x41 + 0x81) >> 2) as u8; 3]);
        assert_eq!(c.uv, [31, 31]);
        // Edge 0 (centre, corner 0, corner 1): point 3 = mid(centre, corner 0).
        assert_eq!(t[0][1].pos, [16, 0, 16]);
        assert_eq!(t[0][1].uv, [15, 15]);
        assert_eq!(t[0][1].rgb, [c.rgb[0] >> 1; 3]);
        // Point 4 of edge 0: the rim midpoint of corners 0 and 1.
        assert_eq!(t[1][2].pos, [32, 0, 0]);
        assert_eq!(t[1][2].uv, [31, 0]);
        assert_eq!(t[1][2].rgb, [0x41 >> 1; 3]);
        // Edge 2 runs corner 3 -> corner 2: each half drops its low bit.
        assert_eq!(t[9][2].rgb, [(0x81 >> 1) + (0x41 >> 1); 3]);
        assert_eq!(t[9][2].pos, [32, 0, 65]);
        // The sixteen triangles tile the quad (truncated centre aside).
        let area: i32 = t
            .iter()
            .map(|[a, b, c]| {
                let (ax, az) = (i32::from(a.pos[0]), i32::from(a.pos[2]));
                ((i32::from(b.pos[0]) - ax) * (i32::from(c.pos[2]) - az)
                    - (i32::from(c.pos[0]) - ax) * (i32::from(b.pos[2]) - az))
                    .abs()
            })
            .sum();
        assert!((area - 2 * 64 * 65).abs() <= 16, "{area}");
    }
}

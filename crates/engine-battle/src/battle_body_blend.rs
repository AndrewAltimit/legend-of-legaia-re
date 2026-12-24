//! A battle body's **whole-mesh semi-transparency**: the colour word's mode
//! byte applied to every prim the body draws.
//!
//! The battle per-actor draw hands each object's prims to the dispatcher
//! `FUN_80043390` with the render node's colour word `+0x74`, and the
//! dispatcher ORs that word's ABE bit into every packet's command
//! (`srl s6,a1,0x1f; sll s6,s6,0x19` at `0x80043510`) and its ABR mode
//! `(a1 >> 24) & 3` into the packets' tpage bits (`0x80043504..0x8004350C`).
//! So a body whose word raises bit 31 - the near-camera ghost pass
//! `FUN_8004DC68` (`0x83000000`, ABR 3 `B + F/4`) or the capture / defeat
//! fade (`0x81000000`, ABR 1 `B + F`) - draws every prim semi-transparent
//! with that equation, and the GPU still honours each texel's STP bit (an
//! STP-free texel draws opaque inside a semi prim).
//!
//! Both hosts already run the PSX per-prim semi path off the TSB word each
//! vertex carries (ABE in bit 15, ABR in bits 5..6), so the port applies the
//! rule where retail does, to the prims: [`apply_body_blend`] rewrites the
//! body's TSB words, and the ordinary opaque / blend passes do the rest.
//!
//! A body whose node raises `+0x42` draws through the table renderer
//! `FUN_8002735C` instead, which replaces the page's rule rather than ORing
//! it ([`table_page_word`], [`apply_table_body_blend`]).
//!
//! REF: FUN_80043390 (the ABE / ABR OR into each packet), FUN_8004DC68

/// The `IR0` the prim leaves cue with for a draw's colour word and weight
/// (`+0x74` / `+0x78`): `FUN_80043390` raises the weight's low bit whenever the
/// word's mode byte is non-zero (`srl s7,a1,0x18` / `ori a2,a2,0x1`,
/// `0x800433C0..0x800433CC`).
// PORT: FUN_80043390 (the weight's low bit)
pub fn draw_word_ir0(word: u32, weight: u16) -> u16 {
    weight | u16::from(word >> 24 != 0)
}

/// The colour word's semi-transparency: `Some(abr)` when bit 31 (ABE) is
/// set, with the ABR mode from bits 24..25; `None` for an opaque body.
pub fn draw_colour_semi_mode(word: u32) -> Option<u8> {
    (word & 0x8000_0000 != 0).then_some(((word >> 24) & 3) as u8)
}

/// Apply a body's semi-transparency to its per-vertex `[cba, tsb]` words:
/// with `Some(abr)` every TSB gets the ABE enable (bit 15) and `abr` ORed
/// into its ABR field, as `FUN_80043390` ORs the mode into each packet's
/// tpage; `None` leaves the words untouched.
pub fn apply_body_blend(cba_tsb: &mut [[u16; 2]], mode: Option<u8>) {
    let Some(abr) = mode else {
        return;
    };
    for ct in cba_tsb {
        ct[1] = legaia_tmd::mesh::pack_tsb_semi(ct[1] | (u16::from(abr & 3) << 5), true);
    }
}

/// [`apply_body_blend`] for an untextured colour mesh's blend words
/// (`legaia_tmd::mesh::ColorMesh::blend`, the ABE bit 15 / ABR bits 5..=6
/// packing): with `Some(abr)` every word gets the ABE enable and `abr` ORed
/// into the ABR it already carries. The untextured leaves take only the
/// word's ABE (`0x800449B8`); their mode is the texpage register the body's
/// textured packets left, each carrying the TMD's ABR with the word's ORed
/// in, which the mesh builder seats in the word
/// (`legaia_tmd::mesh::carry_untextured_abr`) and this ORs over.
pub fn apply_body_blend_words(blend: &mut [u16], mode: Option<u8>) {
    let Some(abr) = mode else {
        return;
    };
    for b in blend {
        *b |= legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT | (u16::from(abr & 3) << 5);
    }
}

/// The command byte the table renderer `FUN_8002735C` gives every packet of
/// a body drawn under colour word `word`: the group's mode byte (header byte
/// `7`) with bits `0` and `3` dropped (`andi 0xf6`, modulated triangles: the
/// renderer fans each quad into two), and the semi-transparency bit `0x02`
/// raised when the word's bit 31 is (`bgez` at `0x80027490`, `ori 0x2` at
/// `0x80027498`).
// PORT: FUN_8002735C (0x80027480..0x800274B0, the packet command)
pub fn table_packet_code(mode: u8, word: u32) -> u8 {
    (mode & 0xF6) | if word & 0x8000_0000 != 0 { 2 } else { 0 }
}

/// The page word the table renderer's packets carry. Unlike the dispatcher,
/// which ORs the word's ABR over the primitive's, the table renderer
/// **replaces** it: the clip `FUN_80027F00` keeps the primitive's page bits
/// `0x19F` (`andi v1,v1,0x19f` at `0x80028114`) and ORs the row's halfword
/// `+6` over them (`0x80028118..0x80028124`), which the renderer sets to the
/// word's `((word >> 24) & 3) << 5` under bit 31 and to `0` otherwise
/// (`0x800274A0..0x800274B0`). So a semi-transparent group drawn this way
/// blends at `B/2 + F/2` unless the word names another rule.
// PORT: FUN_80027F00 (0x8002810C..0x80028124, the page word), FUN_8002735C (0x800274A0..0x800274B0)
pub fn table_page_word(tpage: u16, word: u32) -> u16 {
    (tpage & 0x19F) | table_abr(word) << 5
}

fn table_abr(word: u32) -> u16 {
    if word & 0x8000_0000 != 0 {
        ((word >> 24) & 3) as u16
    } else {
        0
    }
}

/// [`table_packet_code`] and [`table_page_word`] on a body's per-vertex
/// `[cba, tsb]` words, for a body drawn through the table renderer (its node's
/// `+0x42` raised): the ABR field takes the word's rule or `0`, and the word's
/// bit 31 raises the ABE (bit 15) over the group's. The port's tag bits
/// above the page (`0x0200..0x4000`) stay; they carry no GPU state.
pub fn apply_table_body_blend(cba_tsb: &mut [[u16; 2]], word: u32) {
    for ct in cba_tsb {
        ct[1] = table_blend_word(ct[1], word);
    }
}

/// [`apply_table_body_blend`] for an untextured colour mesh's blend words:
/// its packets take the ABE the same way, and draw under the texpage the
/// body's textured packets left, whose ABR the table renderer set.
pub fn apply_table_body_blend_words(blend: &mut [u16], word: u32) {
    for b in blend {
        *b = table_blend_word(*b, word);
    }
}

fn table_blend_word(tsb: u16, word: u32) -> u16 {
    // The page bits take the renderer's rule; the ABE is the packet code's
    // semi-transparency bit, the group's raised or the word's bit 31.
    let group_semi = if tsb & legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT != 0 {
        2
    } else {
        0
    };
    let semi = table_packet_code(group_semi, word) & 2 != 0;
    (tsb & !0x1FF & !legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT)
        | table_page_word(tsb & 0x1FF, word)
        | if semi {
            legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT
        } else {
            0
        }
}

/// Whether the colour word selects handler bank 2 (bit `0x04000000`,
/// `FUN_80043390`): the near-camera ghost pass and the after-image walk both
/// raise it, and the bank's textured leaves write flat packets, one colour
/// for the primitive (`POLY_FT3` / `POLY_FT4`, codes `0x24` / `0x2C`, at
/// `0x800457C4` / `0x80045988`).
pub fn draw_colour_flat_bank(word: u32) -> bool {
    word & 0x0400_0000 != 0
}

/// Take a bank-2 body's packets for flat ones: tag the quads `FT4`
/// ([`legaia_tmd::mesh::TSB_FLAT_QUAD_BIT`]), which the PCSX-Redux instrument
/// walks whole where it splits a `GT4`. A Gouraud group keeps its own tag
/// ([`legaia_tmd::mesh::TSB_GOURAUD_BIT`]) beside it: the flat tag outranks it
/// for the packet's kind, and the pair names the leaf, whose winding test
/// differs.
pub fn apply_flat_bank(cba_tsb: &mut [[u16; 2]]) {
    for ct in cba_tsb {
        ct[1] |= legaia_tmd::mesh::TSB_FLAT_QUAD_BIT;
    }
}

/// Give a bank-2 body's every corner the colour its packet carries: the
/// bank's textured leaves write one colour word per primitive, the record's
/// first (`lw s7,0x0(a1)` at `0x80045988`, cued by `DPCS` and stored as the
/// `POLY_FT4`'s word at `0x80045B58..0x80045B78`; the triangle leaf
/// `0x800457C4` likewise), so a Gouraud primitive draws flat in its first
/// corner's colour. `colours` holds one entry per vertex of the triangle list
/// `indices`, a quad split `[0,1,2, 1,3,2]` as the mesh builders split it
/// ([`legaia_render_kernels::prim_near_reject::prim_corner_plan`] groups it
/// back); a vertex shared between primitives keeps its own colour.
///
/// Only the bank's textured leaves do this. Its table row holds bank 1's
/// `0x800448B0` / `0x80044A3C` / `0x80044FDC` / `0x80045194` for the untextured
/// kinds, so a body's `F*` / `G*` half keeps every corner's colour
/// (`spirit_gala`: Gala's one `G4` in the table of his near-camera ghost).
pub fn apply_flat_bank_colours<T: Copy>(colours: &mut [T], indices: &[u32]) {
    apply_flat_bank_colours_where(colours, indices, |_| true);
}

/// [`apply_flat_bank_colours`] over the `[r, g, b, a]` stream of a mesh that
/// holds both halves of a body, the alpha's upper half marking a textured
/// corner (the play page's battle meshes): the untextured primitives keep
/// their corners.
pub fn apply_flat_bank_rgba(rgba: &mut [[u8; 4]], indices: &[u32]) {
    apply_flat_bank_colours_where(rgba, indices, |c| c[3] >= 0x80);
}

fn apply_flat_bank_colours_where<T: Copy>(
    colours: &mut [T],
    indices: &[u32],
    textured: impl Fn(&T) -> bool,
) {
    use legaia_render_kernels::prim_near_reject::{PrimPlanScratch, prim_corner_plan_into};
    use std::cell::RefCell;
    // A ghost body flattens every frame it is near the eye; the plan's buffers
    // stay with the thread so the pass allocates nothing once warm.
    thread_local! {
        static SCRATCH: RefCell<(Vec<[u32; 5]>, PrimPlanScratch)> = RefCell::default();
    }
    SCRATCH.with_borrow_mut(|(plan, scratch)| {
        prim_corner_plan_into(colours.len(), indices, plan, scratch);
        flatten(colours, plan, textured);
    });
}

fn flatten<T: Copy>(colours: &mut [T], plan: &[[u32; 5]], textured: impl Fn(&T) -> bool) {
    // In place: the plan marks only the corners of primitives that own every
    // corner alone, and such a primitive's first corner plans to itself, so
    // no corner that is read as a first corner is ever written.
    for (v, rec) in plan.iter().enumerate() {
        if rec[4] != 0
            && let Some(&first) = colours.get(rec[0] as usize)
            && textured(&first)
            && let Some(c) = colours.get_mut(v)
        {
            *c = first;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untextured_words_take_abe_and_or_the_mode() {
        // A Songi word (TMD ABR 1) under the capture fade (ABR 1) and the
        // near-camera pass (ABR 3).
        let mut w = vec![1u16 << 5; 3];
        apply_body_blend_words(&mut w, None);
        assert_eq!(w, vec![0x20; 3], "an opaque body leaves the words");
        apply_body_blend_words(&mut w, Some(1));
        assert!(w.iter().all(|&b| b == 0x8020));
        apply_body_blend_words(&mut w, Some(3));
        assert!(w.iter().all(|&b| b == 0x8060));
    }

    #[test]
    fn a_bank_2_word_draws_flat_packets() {
        // The near-camera ghost's `0x87FF2020` and the after-image walk's
        // `0x85..` carry the bank bit; the capture fade's word does not.
        assert!(draw_colour_flat_bank(0x87FF_2020));
        assert!(draw_colour_flat_bank(0x8500_0000));
        assert!(!draw_colour_flat_bank(0x8100_4020));
        let g = legaia_tmd::mesh::TSB_GOURAUD_BIT;
        let mut ct = [[0x7980, 0x8035 | g], [0x7980, 0x0015]];
        apply_flat_bank(&mut ct);
        let q = legaia_tmd::mesh::TSB_FLAT_QUAD_BIT;
        assert_eq!(ct, [[0x7980, 0x8035 | g | q], [0x7980, 0x0015 | q]]);
    }

    #[test]
    fn a_bank_2_primitive_draws_in_its_first_corners_colour() {
        // A Gouraud quad `[88, 128, 88, 128]` (Gala's near panel) and a
        // triangle `[96, 128, 104]`: each corner takes corner 0's word.
        let mut c = [
            [88u8; 3], [128; 3], [88; 3], [128; 3], [96; 3], [128; 3], [104; 3],
        ];
        apply_flat_bank_colours(&mut c, &[0, 1, 2, 1, 3, 2, 4, 5, 6]);
        assert_eq!(
            c,
            [
                [88; 3], [88; 3], [88; 3], [88; 3], [96; 3], [96; 3], [96; 3]
            ]
        );
    }

    #[test]
    fn a_bank_2_fill_keeps_its_corners() {
        let tex = |v| [v, v, v, 0xFF];
        let fill = |v| [v, v, v, 0];
        let mut c = [tex(9), tex(8), tex(7), fill(0x35), fill(0x3B), fill(0x20)];
        apply_flat_bank_rgba(&mut c, &[0, 1, 2, 3, 4, 5]);
        assert_eq!(
            c,
            [tex(9), tex(9), tex(9), fill(0x35), fill(0x3B), fill(0x20)]
        );
    }

    #[test]
    fn the_ghost_and_fade_words_raise_their_equations() {
        // FUN_8004DC68's ghost bits and the capture fade's top byte.
        assert_eq!(draw_colour_semi_mode(0x8300_0000), Some(3));
        assert_eq!(draw_colour_semi_mode(0x8100_4020), Some(1));
        assert_eq!(draw_colour_semi_mode(0x0300_0000), None, "no ABE");
        assert_eq!(draw_colour_semi_mode(0x2008_0200), None, "neutral");
    }

    #[test]
    fn the_table_renderer_replaces_the_pages_rule() {
        // A semi group's page with ABR 2: opaque word -> ABR 0, the fade's
        // `0x81` -> ABR 1, the ghost's `0x83` -> ABR 3; ABE from the group
        // or the word.
        let mut ct = [[0x7DC0, 0x8055], [0x7DC1, 0x0015]];
        apply_table_body_blend(&mut ct, 0x0000_4020);
        assert_eq!(ct, [[0x7DC0, 0x8015], [0x7DC1, 0x0015]]);
        apply_table_body_blend(&mut ct, 0x8100_4020);
        assert_eq!(ct, [[0x7DC0, 0x8035], [0x7DC1, 0x8035]]);
        assert_eq!(table_page_word(0x0255, 0x8300_0000), 0x0075);
        assert_eq!(table_page_word(0x0255, 0x0300_0000), 0x0015);
        assert_eq!(table_packet_code(0x3E, 0), 0x36);
        assert_eq!(table_packet_code(0x3C, 0x8000_0000), 0x36);
    }

    #[test]
    fn apply_body_blend_ors_abe_and_abr_into_every_tsb() {
        let mut ct = [[0x7DC0, 0x0015], [0x7DC1, 0x0035]];
        apply_body_blend(&mut ct, None);
        assert_eq!(ct, [[0x7DC0, 0x0015], [0x7DC1, 0x0035]]);
        apply_body_blend(&mut ct, Some(3));
        assert_eq!(ct[0], [0x7DC0, 0x8015 | (3 << 5)]);
        // An ABR already on the page stays ORed, as retail's OR leaves it.
        assert_eq!(ct[1], [0x7DC1, 0x8035 | (3 << 5)]);
    }
}

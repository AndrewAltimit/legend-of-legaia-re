//! How a minigame surface's triangles link in PSX mode.
//!
//! A surface is one vertex buffer whose index list runs in retail's link
//! order. Its runs ([`VenueRunSpan`]) say where each stretch of it links, so
//! both hosts cut the same draws out of it.

use std::ops::Range;

/// Tag the two faces of every sheet a body models twice, once a side, on the
/// CBA words of `mesh` (`legaia_tmd::mesh::CBA_DOUBLE_SIDED_BIT`).
///
/// Retail's `NCLIP` draws the face turned to the camera. A clean frame draws a
/// venue's bodies with no winding test and one depth for both faces, so
/// whichever the mesh lists first covered the other; the shaders drop the far
/// face of a tagged pair. PSX mode tests every primitive itself, and lets the
/// ones retail draws from both sides through, so its hosts take the words
/// through [`untagged`].
pub fn mark_twins(mesh: &mut legaia_tmd::mesh::VramMesh) {
    legaia_tmd::mesh::mark_double_sided_pairs(mesh);
}

/// A vertex's words without [`mark_twins`]' tag.
pub fn untagged([cba, tsb]: [u16; 2]) -> [u16; 2] {
    [cba & !legaia_tmd::mesh::CBA_DOUBLE_SIDED_BIT, tsb]
}

/// Where a run's primitives link in PSX mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VenueLink {
    /// At their corners' mean.
    Mean,
    /// Ten buckets nearer than that: an actor whose `+0x10` carries a bit of
    /// `0x80800000` (`FUN_8001ADA4` at `0x8001B204..0x8001B21C`).
    Near,
    /// At their farthest corner: a colour word with `0x10000000`
    /// (`FUN_80045194` at `0x800452AC..0x800452F8`).
    FarCorner,
    /// At the table's deep end, behind everything else of the frame.
    DeepEnd,
}

/// A run of a surface's triangles, as ranges of its index list and of the
/// list's textured and untextured triangles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VenueRunSpan {
    pub link: VenueLink,
    /// Both faces draw: a colour word with `0x08000000`, whose `NCLIP` mask
    /// `FUN_80043390` lowers (`0x80043520..0x80043540`), or packets no `NCLIP`
    /// judges. The back faces of any other run are not drawn.
    pub both_sides: bool,
    pub whole: Range<usize>,
    pub textured: Range<usize>,
    pub untextured: Range<usize>,
}

impl VenueRunSpan {
    /// The runs of `indices`, cut where each run's triangle count (third)
    /// says, with the textured / untextured split `textured` reports per triangle.
    pub fn cut(
        indices: &[u32],
        runs: &[(VenueLink, bool, usize)],
        textured: impl Fn(&[u32; 3]) -> bool,
    ) -> Vec<Self> {
        let mut tris = indices.as_chunks::<3>().0.iter();
        let (mut whole, mut tex, mut untex) = (0, 0, 0);
        runs.iter()
            .map(|&(link, both_sides, n)| {
                let from = (whole, tex, untex);
                for t in tris.by_ref().take(n) {
                    whole += 3;
                    *(if textured(t) { &mut tex } else { &mut untex }) += 3;
                }
                Self {
                    link,
                    both_sides,
                    whole: from.0..whole,
                    textured: from.1..tex,
                    untextured: from.2..untex,
                }
            })
            .collect()
    }

    /// The runs as the play page takes them: `[first index, index count,
    /// link]` each, the link `0` mean, `1` near, `2` deep end, `3` farthest
    /// corner, plus `4` for both sides.
    pub fn words(runs: &[Self]) -> Vec<u32> {
        runs.iter()
            .flat_map(|r| {
                [
                    r.whole.start as u32,
                    r.whole.len() as u32,
                    match r.link {
                        VenueLink::Mean => 0,
                        VenueLink::Near => 1,
                        VenueLink::DeepEnd => 2,
                        VenueLink::FarCorner => 3,
                    } + u32::from(r.both_sides) * 4,
                ]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three runs over five triangles, vertices under `10` textured.
    #[test]
    fn runs_cut_each_half_at_its_own_place() {
        let indices = [0, 1, 2, 10, 11, 12, 3, 4, 5, 13, 14, 15, 6, 7, 8];
        let runs = VenueRunSpan::cut(
            &indices,
            &[
                (VenueLink::DeepEnd, true, 1),
                (VenueLink::Near, false, 2),
                (VenueLink::FarCorner, true, 2),
            ],
            |t| t[0] < 10,
        );
        let spans: Vec<_> = runs
            .iter()
            .map(|r| (r.whole.clone(), r.textured.clone(), r.untextured.clone()))
            .collect();
        assert_eq!(
            spans,
            [(0..3, 0..3, 0..0), (3..9, 3..6, 0..3), (9..15, 6..9, 3..6)]
        );
        assert_eq!(VenueRunSpan::words(&runs), [0, 3, 6, 3, 6, 1, 9, 6, 7]);
    }
}

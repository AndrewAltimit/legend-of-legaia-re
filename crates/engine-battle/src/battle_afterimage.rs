//! Battle **arts after-image ghosts** - the mesh trail a Super / Miracle Art
//! dash leaves behind the character.
//!
//! PORT: FUN_80049348 (the per-actor arts after-image walk)
//!
//! Retail redraws the actor's own mesh at poses from a few frames ago. The
//! SCUS anim tick `FUN_80047430` keeps a 32-deep per-actor history ring -
//! position (`actor[+0x4C]`, 8-byte stride), anim cursor (`+0x17A`),
//! committed clip record (`+0x234`) and committed anim id (`+0x1FB`), all
//! shifted down one slot per frame with slot 0 taking the live values
//! (`0x80047E58..0x80047F0C`). The after-image walk `FUN_80049348` (run from
//! the per-actor battle draw tick `FUN_800480D8`) then draws **two** ghosts
//! from that ring:
//!
//! * **Spacing**: `step = 8 / actor[+0x21D]` (floored at 1; doubled for a
//!   monster seat), ghosts at ring depths `step` and `2 * step`
//!   (`0x800493F0..0x8004943C`) - so the trail stretches exactly when the
//!   arts slow-motion drops the rate.
//! * **Gate**: a ghost draws only when the ring's anim id at that depth is
//!   `> 0x10` (`0x80049458..0x80049464`). For a party member the committed
//!   art-clip slot is `0x11` precisely when the staged id was `0x10` or
//!   `0x1A` (`anim_vm::resolve_staged_anim`) - i.e. the Super / Miracle
//!   **SpecialStarter** dash; an ordinary art materialises at slot `0x10`
//!   and leaves the 2D weapon-trail streak instead. For a monster the ring
//!   id is the committed record's `+0x77` byte `+ 0x10`, or `0x11` when
//!   its `+0x87` solo byte is `1` (`0x80048044..0x80048060`) - a data law
//!   ([`monster_ring_id`]): on the disc only the solo / special entries
//!   qualify and no idle entry does, so an idle or walking monster never
//!   ghosts.
//! * **Colour**: the ghost is the body's **texture modulated by the ghost
//!   colour, added over the frame**. The walk writes the render node's
//!   colour word `+0x74 = rgb | 0x85000000` and weight `+0x78 = 0x1000`
//!   (`0x800493D8`, `0x800494A4..0x800494C4`) and calls the ordinary object
//!   draw. The draw wrapper `FUN_80043390` decodes the mode byte: bit
//!   `0x80` sets the GP0 ABE (semi-transparent) command bit, low bits
//!   `0x01` = ABR mode 1 (additive), bit `0x04` selects prim bank 2
//!   (`0xA0`, `0x800434D8..0x800434E8`). That bank shares the tint bank's
//!   handlers for kinds 12..=17 and swaps kinds 18 / 19 for single-colour
//!   ones (`0x800457C4`, `0x80045988`): its kind 18 runs one DPCS on the
//!   prim's colour word and writes a `0x24` `POLY_FT3` (`0x800458E0`). The
//!   packets stay textured; at weight `0x1000` the DPCS output is the far
//!   colour, the ghost RGB, so the GPU draws `texel * rgb / 128`. The base
//!   RGB is per-character (SCUS table `0x80076908`, indexed by character id;
//!   monsters share `0x80076914`), and each drawn ghost then steps the word
//!   down by `0x101010` (`0x80049520..0x80049530`) so the older ghost is
//!   dimmer. The ghost's table base moves `+0x50` bytes, twenty buckets deeper than the
//!   live body (`FUN_80048A08`, the `+0x10` bit-`0x800000` arms), so it
//!   draws behind it.
//!
//! This module is the renderer-free kernel: the schedule, gate and colour
//! law. `legaia_engine_world_views::battle_draws::battle_ghost_draws` binds it to the live pose history; each
//! host draws the returned poses as additive copies of the actor's textured
//! mesh, the ghost colour staged as a full-weight depth cue
//! ([`ghost_far_colour`], [`GHOST_ABR`]).

use legaia_engine_battle_vm::short_list::ShortList;

/// Depth of the retail history ring (`0x1F` shifts + slot 0).
pub const HISTORY_DEPTH: usize = 32;

/// Number of ghosts one walk draws (loop `i = step; i < 2*step + 1;
/// i += step`).
pub const GHOST_COUNT: usize = 2;

/// Per-character ghost base colours `[r, g, b]` - the SCUS word table at
/// `0x80076908`, indexed `character_id - 1` (1 = Vahn, 2 = Noa, 3 = Gala;
/// `FUN_80049348` `0x8004939C..0x800493C4`). Byte order per the render
/// node's colour word: R = byte 0.
pub const GHOST_COLOR_PARTY: [[u8; 3]; 3] = [
    [0x60, 0x30, 0x30], // Vahn - red
    [0x30, 0x60, 0x30], // Noa - green
    [0x30, 0x30, 0x60], // Gala - blue
];

/// Monster ghost base colour (`DAT_80076914`, `0x800493C8..0x800493D4`).
pub const GHOST_COLOR_MONSTER: [u8; 3] = [0x50, 0x50, 0x30];

/// Per-drawn-ghost colour decay (`colour - 0x101010`, `0x80049520`).
pub const GHOST_COLOR_DECAY: u8 = 0x10;

/// The ghost word's blend rule: mode byte `0x85`, ABR bits `1` - `B + F`
/// (`lui v0,0x8100` at `0x800494AC`).
pub const GHOST_ABR: u8 = 1;

/// The bits the walk ORs over the base colour word for a ghost's draw:
/// `0x81000000` (ABE, ABR 1) at `0x800494AC` and `0x04000000` (prim bank 2)
/// at `0x800494B4`, stored to the node's `+0x74` at `0x800494C4`.
pub const GHOST_WORD_MODE: u32 = 0x8500_0000;

/// The ghost's draw word: the per-character base word (SCUS `0x80076908`,
/// top byte clear in every row) stepped down per drawn ghost, with
/// [`GHOST_WORD_MODE`] ORed over it. The draw wrapper `FUN_80043390` reads
/// its winding rule from this word as from a live body's
/// (`0x80043520..0x80043540`): with bit `0x08000000` clear the prim leaves
/// skip a back-facing primitive (`bltz` on the masked `NCLIP` at
/// `0x8004586C`), so a ghost is single-sided.
pub fn ghost_draw_word(color: [u8; 3]) -> u32 {
    u32::from(color[0]) | (u32::from(color[1]) << 8) | (u32::from(color[2]) << 16) | GHOST_WORD_MODE
}

/// A ghost colour as the hosts' per-draw cue far colour (display `0..1`).
/// The walk stores weight `0x1000` (`0x800493D8`), so the DPCS output - the
/// packet's modulation colour - is this colour whatever the prim baked, and
/// the textured pipeline's `texel * colour / 128` does the rest.
pub fn ghost_far_colour(color: [u8; 3]) -> [f32; 3] {
    color.map(|c| f32::from(c) / 255.0)
}

/// A ghost's cue weight as the hosts' `DrawCue.max_ir0`: the walk's `0x1000`,
/// and with `gte` (PSX mode, whose cue runs at the GTE's precision) the `0x1001`
/// the prim dispatcher makes of it for a word with a mode byte
/// ([`crate::battle_body_blend::draw_word_ir0`]). The extra step takes one unit
/// off every channel the prim baked brighter than the ghost: a `0x20` ghost's
/// packets carry `0x1F`.
///
/// A `shattered` ghost goes through `FUN_80029888`, which loads the weight as
/// `FUN_80048A08` passes it, so its shards carry the ghost colour whole.
pub fn ghost_ir0(gte: bool, shattered: bool) -> f32 {
    const WEIGHT: u16 = 0x1000;
    let w = if gte && !shattered {
        crate::battle_body_blend::draw_word_ir0(GHOST_WORD_MODE, WEIGHT)
    } else {
        WEIGHT
    };
    f32::from(w) / 4096.0
}

/// Ring-id threshold: a ghost draws only for history ids **greater than**
/// `0x10` (`sltiu 0x11` at `0x80049460`).
pub const GHOST_RING_ID_MIN: u8 = 0x11;

/// The ring-id bias the anim tick adds to a monster record's `+0x77` byte
/// (`addiu v0,v0,0x10` at `0x8004805C`).
pub const MONSTER_RING_ID_BIAS: u8 = 0x10;

/// The ring id a monster record with `+0x87 == 1` gets regardless of its
/// `+0x77` byte (`li v0,0x11` in the delay slot at `0x80048050`).
pub const MONSTER_RING_ID_FLAGGED: u8 = 0x11;

/// The history-ring anim id the anim tick stamps for a **monster** seat
/// this frame (`FUN_80047430` `0x80048044..0x80048060`): `record[+0x77] +
/// 0x10` (an 8-bit add - the `sb` truncates), or `0x11` when the record's
/// `+0x87` byte is exactly `1`. Both bytes are the committed clip record's
/// own; the engine reads them off the playing clip
/// (`MonsterAnimation::attach_key` / `MonsterAnimation::ring_flag`).
///
/// This is a **data** law: whether a monster ghosts is decided by the disc
/// bytes of the clip it is playing, never by what the engine's staging
/// state happens to look like (the disc census is
/// `tests/battle_afterimage_gate_real.rs`).
pub fn monster_ring_id(attach_key: u8, flag_87: u8) -> u8 {
    if flag_87 == 1 {
        MONSTER_RING_ID_FLAGGED
    } else {
        attach_key.wrapping_add(MONSTER_RING_ID_BIAS)
    }
}

/// The history-ring anim id for a **party** seat: the committed dynamic
/// slot byte `+0x1D9` copied verbatim (`0x80047FCC..0x80047FD4`).
pub fn party_ring_id(committed_anim: u8) -> u8 {
    committed_anim
}

/// The ghost walk's gate on one ring entry (`0x80049458..0x80049464`):
/// `id >= 0x11`.
pub fn ghost_eligible(ring_id: u8) -> bool {
    ring_id >= GHOST_RING_ID_MIN
}

/// The ring depths the walk samples for an actor: `step` and `2 * step`
/// with `step = 8 / rate` (floored at 1 - retail floors the quotient's zero
/// case at `0x80049410`), doubled for a monster seat (`0x8004941C..
/// 0x80049428`). A monster at rate `1` samples depth `32`, one past the
/// ring: retail reads the bytes after it (`+0x21B` as the id), which is no
/// history, so a binding answers it ineligible.
///
/// Rate `0` samples nothing. The divide has no guard (`div zero,v0,v1` at
/// `0x800493F8`, no `break`), and the R3000's quotient for `8 / 0` is all
/// ones, so `step` is `-1` (`-2` for a monster) and the loop's unsigned
/// bound `2 * step + 1` is not above it: the walk draws no ghost.
pub fn ghost_depths(rate: u8, monster: bool) -> Option<[usize; 2]> {
    if rate == 0 {
        return None;
    }
    let mut step = (8 / rate as usize).max(1);
    if monster {
        step *= 2;
    }
    Some([step, 2 * step])
}

/// One planned ghost draw.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GhostPlan {
    /// History-ring depth in frames (1 = last frame).
    pub depth: usize,
    /// Flat additive RGB for this ghost.
    pub color: [u8; 3],
}

/// Plan the walk for one actor: sample the two scheduled depths, keep the
/// ones whose history entry is ghost-eligible, and apply the per-drawn-ghost
/// colour decay (the decay steps only when a ghost is actually drawn -
/// retail decrements the live colour word inside the draw arm).
pub fn plan_ghosts(
    rate: u8,
    monster: bool,
    base: [u8; 3],
    mut eligible: impl FnMut(usize) -> bool,
) -> ShortList<GhostPlan, GHOST_COUNT> {
    let mut out = ShortList::default();
    let mut color = base;
    for depth in ghost_depths(rate, monster).into_iter().flatten() {
        if !eligible(depth) {
            continue;
        }
        out.push(GhostPlan { depth, color });
        // `(word & 0xFFFFFF) + 0xFFEFEFF0` (`0x80049514..0x80049530`): one
        // 24-bit subtract of `0x101010`, a byte below `0x10` borrowing from
        // the next.
        let word = u32::from(color[0]) | u32::from(color[1]) << 8 | u32::from(color[2]) << 16;
        let word = word.wrapping_sub(u32::from(GHOST_COLOR_DECAY) * 0x01_0101) & 0xFF_FFFF;
        color = [word as u8, (word >> 8) as u8, (word >> 16) as u8];
    }
    out
}

/// Centre of projection (the camera eye) of a perspective view-projection
/// matrix, in the matrix's own input space. `vp` is column-major
/// (`vp[col * 4 + row]`). Returns `None` for a singular / orthographic
/// matrix (no finite eye).
///
/// The eye is the unique input point the projection collapses: rows 0, 1
/// and 3 of `vp` all evaluate to zero on `(eye, 1)` (screen centre and
/// `w = 0`), which is a 3x3 linear solve.
pub fn camera_eye_from_vp(vp: &[f32; 16]) -> Option<[f32; 3]> {
    let at = |r: usize, c: usize| vp[c * 4 + r];
    // Rows 0, 1, 3 as [a b c | d] with a*x + b*y + c*z + d = 0.
    let rows = [0usize, 1, 3].map(|r| [at(r, 0), at(r, 1), at(r, 2), at(r, 3)]);
    let m = &rows;
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if det.abs() < 1e-12 {
        return None;
    }
    // Cramer's rule on A * eye = -d.
    let rhs = [-m[0][3], -m[1][3], -m[2][3]];
    let col = |k: usize| {
        let mut a = [[0.0f32; 3]; 3];
        for (i, row) in m.iter().enumerate() {
            for j in 0..3 {
                a[i][j] = if j == k { rhs[i] } else { row[j] };
            }
        }
        (a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
            - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]))
            / det
    };
    Some([col(0), col(1), col(2)])
}

/// A battle body's (or its ghost's) retail position `(x, y, z)` (Y-down,
/// height `+0x36` positive into the floor) as the translation the hosts'
/// battle placement composes: the frame flip `F = diag(1, -1, 1)` on it.
/// The battle camera ends in `F` and the placement model flips only the
/// mesh, so `T(F pos)` is what puts the body back at its retail height; a
/// bare `T(pos)` draws any non-zero height upside down. The eye a host reads
/// off its camera (`camera_eye_from_vp`) is in this same frame, so the ghost
/// push takes positions from here too.
pub fn placement_pos(pos: [f32; 3]) -> [f32; 3] {
    [pos[0], -pos[1], pos[2]]
}

/// The uniform scale-about-the-eye factor that parks a ghost **behind** the
/// live body along its own camera rays (`>= 1`; `1.0` = no push needed).
///
/// Retail draws each ghost `0x50` OT buckets deeper than the body
/// (`FUN_80048A08`), which under the console's painter ordering means the
/// body covers the coincident screen area **regardless of true depth** -
/// including the attack camera's behind-the-attacker framings, where the
/// trailing ghost is genuinely *nearer* the camera than the body. A
/// depth-buffer host cannot reproduce that with any compare function or
/// fixed offset; scaling the ghost uniformly about the eye keeps its screen
/// silhouette exactly (every vertex slides along its own ray) while placing
/// it `margin` world units beyond the body's distance, so the body's depth
/// always wins where they overlap and only the separated trail shows.
pub fn ghost_eye_push_scale(
    eye: [f32; 3],
    ghost_pos: [f32; 3],
    body_pos: [f32; 3],
    margin: f32,
) -> f32 {
    let dist = |p: [f32; 3]| {
        let d = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    };
    let d_ghost = dist(ghost_pos).max(1.0);
    let d_body = dist(body_pos);
    ((d_body + margin) / d_ghost).max(1.0)
}

/// The default [`ghost_eye_push_scale`] margin, in raw actor-space world
/// units: comfortably past a battle mesh's camera-facing extent (a few
/// hundred units) so the ghost's own front surface clears the body's.
pub const GHOST_EYE_PUSH_MARGIN: f32 = 400.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// The walk's draw word is the base RGB with `0x85` over it: ABE, ABR 1,
    /// prim bank 2 - and never the double-sided bit `0x08000000`, whatever
    /// the colour (`0x800494AC..0x800494C4`).
    #[test]
    fn the_ghost_draw_word_is_semi_bank_2_and_single_sided() {
        assert_eq!(ghost_draw_word([0x60, 0x30, 0x30]), 0x8530_3060);
        for c in [GHOST_COLOR_PARTY[0], GHOST_COLOR_MONSTER, [0xFF; 3]] {
            assert_eq!(ghost_draw_word(c) & 0x0800_0000, 0);
            assert_eq!(ghost_draw_word(c) >> 24, 0x85);
        }
    }

    /// The prim dispatcher's extra step is not the shatter renderer's: a
    /// broken ghost cues at the stored weight in both modes.
    #[test]
    fn a_shattered_ghost_cues_at_the_stored_weight() {
        assert_eq!(ghost_ir0(true, false), 4097.0 / 4096.0);
        assert_eq!(ghost_ir0(true, true), 1.0);
        assert_eq!(ghost_ir0(false, false), 1.0);
        assert_eq!(ghost_ir0(false, true), 1.0);
    }

    /// A body sunk into the floor (`+0x36 > 0`, retail Y-down) is placed
    /// below the battle camera's floor plane, a raised one above; the
    /// ground plane and X / Z pass through.
    #[test]
    fn placement_flips_only_the_height() {
        assert_eq!(placement_pos([675.0, 183.0, 623.0]), [675.0, -183.0, 623.0]);
        assert_eq!(placement_pos([-40.0, -300.0, 12.0]), [-40.0, 300.0, 12.0]);
        assert_eq!(placement_pos([5.0, 0.0, -5.0])[1], 0.0);
    }

    /// A synthetic perspective vp (translate-then-project) hands its eye
    /// back through the row solve.
    #[test]
    fn camera_eye_recovers_from_a_synthetic_perspective() {
        // View: translate the eye (10, -20, 30) to the origin, look down +z.
        // Projection: x' = x, y' = y, z' = z, w' = z (a bare pinhole).
        let (ex, ey, ez) = (10.0f32, -20.0, 30.0);
        // Column-major: col*4 + row.
        let mut vp = [0.0f32; 16];
        vp[0] = 1.0; // x row
        vp[5] = 1.0; // y row
        vp[10] = 1.0; // z row
        vp[11] = 1.0; // w row = z_view
        // Translation column (col 3): view = world - eye.
        vp[12] = -ex;
        vp[13] = -ey;
        vp[14] = -ez;
        vp[15] = -ez; // w row's constant: w = z - ez
        let eye = camera_eye_from_vp(&vp).expect("perspective has an eye");
        assert!((eye[0] - ex).abs() < 1e-3, "{eye:?}");
        assert!((eye[1] - ey).abs() < 1e-3, "{eye:?}");
        assert!((eye[2] - ez).abs() < 1e-3, "{eye:?}");
    }

    /// An orthographic matrix (constant w row) has no eye.
    #[test]
    fn camera_eye_rejects_an_orthographic_matrix() {
        let mut vp = [0.0f32; 16];
        vp[0] = 1.0;
        vp[5] = 1.0;
        vp[10] = 1.0;
        vp[15] = 1.0; // w = 1 always
        assert_eq!(camera_eye_from_vp(&vp), None);
    }

    /// A ghost nearer the camera than the body gets pushed past it; a ghost
    /// already beyond the body + margin is left alone.
    #[test]
    fn eye_push_parks_a_near_ghost_behind_the_body() {
        let eye = [0.0, 0.0, -1000.0];
        let body = [0.0, 0.0, 600.0]; // 1600 from the eye
        let near_ghost = [0.0, 0.0, 200.0]; // 1200 from the eye
        let k = ghost_eye_push_scale(eye, near_ghost, body, 400.0);
        assert!((k - 2000.0 / 1200.0).abs() < 1e-4, "k={k}");
        // Pushed distance = body distance + margin.
        assert!((k * 1200.0 - 2000.0).abs() < 1e-2);
        let far_ghost = [0.0, 0.0, 2000.0]; // 3000 from the eye, past margin
        assert_eq!(ghost_eye_push_scale(eye, far_ghost, body, 400.0), 1.0);
    }

    #[test]
    fn normal_rate_ghosts_trail_one_and_two_frames() {
        assert_eq!(ghost_depths(8, false), Some([1, 2]));
        // Monster seats double the spacing.
        assert_eq!(ghost_depths(8, true), Some([2, 4]));
    }

    #[test]
    fn slow_motion_stretches_the_trail() {
        assert_eq!(ghost_depths(4, false), Some([2, 4]));
        assert_eq!(ghost_depths(2, false), Some([4, 8]));
        // The starter's quarter-speed actor: depths 4 and 8 - the deep
        // dash trail.
        assert_eq!(ghost_depths(2, true), Some([8, 16]));
    }

    #[test]
    fn a_frozen_actor_draws_no_ghost() {
        assert!(ghost_depths(0, false).is_none());
        assert!(ghost_depths(0, true).is_none());
        assert!(plan_ghosts(0, true, GHOST_COLOR_MONSTER, |_| true).is_empty());
    }

    #[test]
    fn a_monster_at_rate_one_samples_past_the_ring() {
        assert_eq!(ghost_depths(1, true), Some([16, HISTORY_DEPTH]));
    }

    #[test]
    fn plan_keeps_only_eligible_depths_and_decays_per_drawn_ghost() {
        // Both eligible: second ghost is one decay step dimmer.
        let plans = plan_ghosts(8, false, [0x60, 0x30, 0x30], |_| true);
        assert_eq!(
            *plans,
            [
                GhostPlan {
                    depth: 1,
                    color: [0x60, 0x30, 0x30]
                },
                GhostPlan {
                    depth: 2,
                    color: [0x50, 0x20, 0x20]
                },
            ]
        );
        // First depth ineligible: the drawn ghost still gets the base
        // colour (the decay follows draws, not depths).
        let plans = plan_ghosts(8, false, [0x60, 0x30, 0x30], |d| d == 2);
        assert_eq!(
            *plans,
            [GhostPlan {
                depth: 2,
                color: [0x60, 0x30, 0x30]
            }]
        );
        // None eligible: no ghosts.
        assert!(plan_ghosts(8, false, GHOST_COLOR_MONSTER, |_| false).is_empty());
    }
}

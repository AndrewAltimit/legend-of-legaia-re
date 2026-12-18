//! Weapon-trail trigger + sweep/band schedule - the simulation half of the
//! swept `POLY_G4` weapon trail ordinary arts swings leave behind a party
//! character's blade.
//!
//! PORT: FUN_8005112C (per-character signature-clip trigger)
//! PORT: FUN_80048310 (sweep schedule + band colour ladder; the projected
//! quad emission half is `legaia_render_kernels::battle_trail`)
//!
//! # The retail chain
//!
//! The per-actor battle draw tick (`FUN_800480D8`) calls the trigger
//! `FUN_8005112C` for a party seat whose FX colour word is armed. The
//! trigger fires only while the **committed action record's `+0x77`
//! identity byte** (the same byte the equipment attach scan matches - see
//! `legaia_actor_formats::monster_archive::MonsterAnimation::attach_key`) equals a
//! per-character constant, i.e. only during that character's hand-picked
//! swing clips. It then calls the sweep driver `FUN_80048310` with a
//! **base object index**, a point count of `3` and an RGB tint.
//!
//! The driver saves the anim cursor `actor[+0x68]`, and up to 16 times:
//! re-decodes the pose at the current cursor (`FUN_8004998C`), copies the
//! three control points' decoded positions (object origins `base..base+3`
//! out of the pose pool), and rewinds the cursor by `2 * record[+0x78]` -
//! i.e. **two display frames per sweep step** (`FUN_80047430` advances
//! `rate` per frame). The rewind stops at the start of the clip. With at
//! least two captured steps it emits gouraud bands between consecutive
//! steps ([`band_schedule`]) through the GTE quad emitter `FUN_800485BC`.
//!
//! # Engine mapping
//!
//! [`sweep_cursors`] is the capture walk: the node cursors the driver
//! decodes at, newest first. The host side
//! (`engine-world-views::battle_draws::battle_weapon_trail_draws`) decodes
//! the playing clip at each of them, as the driver does. The walk is in
//! clip time, not in frames: under the arts' slow motion the anim tick
//! moves the cursor less per frame while the rewind stays `2 * record[+0x78]`
//! a step, so the trail spans the same stretch of the swing at any rate, and
//! it ends at the clip's first keyframe whatever played before it.

/// Number of control points every retail trigger passes (`a2 = 3` at all
/// four `FUN_8005112C` call sites). The emitter's scratch fits 4.
pub const TRAIL_POINTS: usize = 3;

/// Sweep-step budget (`slti v0,s0,0x10` at `0x80048360`).
pub const MAX_SWEEP_STEPS: usize = 16;

/// The node cursors (12.4, sixteenths of a keyframe) the sweep driver
/// decodes the pose at, newest first: the live cursor `+0x68`, then one
/// `2 * record[+0x78]` rewind a step for as long as the cursor stays above
/// zero, at most [`MAX_SWEEP_STEPS`] (`0x80048348..0x80048408`). A cursor at
/// or below zero captures nothing (`blez` at `0x80048350`), so a clip's
/// first frame draws no trail. The subtraction is the routine's 16-bit one.
pub fn sweep_cursors(cursor: i16, clip_rate: u8) -> Vec<i16> {
    let mut out = Vec::new();
    let mut c = cursor;
    while c > 0 && out.len() < MAX_SWEEP_STEPS {
        out.push(c);
        c = c.wrapping_sub(2 * i16::from(clip_rate));
    }
    out
}

/// One row of the retail trigger table (`FUN_8005112C`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrailTrigger {
    /// Roster character id in retail's `DAT_8007BD10` space
    /// (1 = Vahn, 2 = Noa, 3 = Gala).
    pub character_id: u8,
    /// The committed record's `+0x77` identity byte that fires this row.
    pub attach_key: u8,
    /// First control-point object index (the weapon bone chain; the trail
    /// reads objects `base_part .. base_part + TRAIL_POINTS`).
    pub base_part: usize,
    /// Trail tint `[r, g, b]` (the retail `0x00RRGGBB` word split).
    pub rgb: [u8; 3],
}

/// The four retail trigger rows, verbatim from the `FUN_8005112C` ladder:
/// Vahn fires on clip `0x29` (base object `0x0C`, red `0x802040`), Noa on
/// `0x1E` (base `0x04`, pale green `0x80FFC0`) and `0x2A` (base `0x0A`,
/// green `0x208040`), Gala on `0x64` (base `0x06`, blue `0x204080`).
pub const TRAIL_TRIGGERS: [TrailTrigger; 4] = [
    TrailTrigger {
        character_id: 1,
        attach_key: 0x29,
        base_part: 0x0C,
        rgb: [0x80, 0x20, 0x40],
    },
    TrailTrigger {
        character_id: 2,
        attach_key: 0x1E,
        base_part: 0x04,
        rgb: [0x80, 0xFF, 0xC0],
    },
    TrailTrigger {
        character_id: 2,
        attach_key: 0x2A,
        base_part: 0x0A,
        rgb: [0x20, 0x80, 0x40],
    },
    TrailTrigger {
        character_id: 3,
        attach_key: 0x64,
        base_part: 0x06,
        rgb: [0x20, 0x40, 0x80],
    },
];

/// Look up the trigger row for a character playing a clip with the given
/// `+0x77` identity byte. `None` = no trail this clip (the common case).
pub fn trail_trigger(character_id: u8, attach_key: u8) -> Option<&'static TrailTrigger> {
    TRAIL_TRIGGERS
        .iter()
        .find(|t| t.character_id == character_id && t.attach_key == attach_key)
}

/// One gouraud band between sweep steps `seg` and `seg + 1`: the leading
/// edge (step `seg`) draws `lead`, the trailing edge `tail`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrailBand {
    pub seg: usize,
    pub lead: [u8; 3],
    pub tail: [u8; 3],
}

/// The retail band emission order for a sweep of `steps` captured poses
/// (`FUN_80048310` `0x80048418..0x8004858C`), `rgb` = the trigger tint.
/// Empty below two steps (`slti v0,s0,0x2` at `0x8004840C`).
///
/// With `n = steps - 1` segments, retail emits - in this order, all
/// semi-transparent so they stack additively:
///
/// 1. segment 0 white -> `0x808080` (the hot leading edge),
/// 2. segment 1 `0x7F7F7F` -> black,
/// 3. every segment `k` in `0..n` with the tint faded linearly along the
///    sweep: `rgb * (n-k)/n -> rgb * (n-k-1)/n` (per channel, truncating
///    division - the exact `mult`/`divu` ladder at `0x8004847C..0x80048534`).
///
/// The segment-1 band is emitted for a two-step sweep too, where step 2 was
/// not captured by this call: the emitter reads what an earlier sweep left
/// in the scratch at `0x801C8DA0`, which no sweep clears. A caller hands that
/// step in ([`super::weapon_trail_prims`]'s `stale`).
pub fn band_schedule(steps: usize, rgb: [u8; 3]) -> Vec<TrailBand> {
    if steps < 2 {
        return Vec::new();
    }
    let n = steps - 1;
    let mut out = Vec::with_capacity(n + 2);
    out.push(TrailBand {
        seg: 0,
        lead: [0xFF; 3],
        tail: [0x80; 3],
    });
    out.push(TrailBand {
        seg: 1,
        lead: [0x7F; 3],
        tail: [0x00; 3],
    });
    let scale = |m: usize| rgb.map(|c| ((c as usize * m) / n) as u8);
    for k in 0..n {
        out.push(TrailBand {
            seg: k,
            lead: scale(n - k),
            tail: scale(n - k - 1),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trigger_table_is_the_fun_8005112c_ladder() {
        // Vahn's single row.
        let v = trail_trigger(1, 0x29).expect("Vahn 0x29");
        assert_eq!((v.base_part, v.rgb), (0x0C, [0x80, 0x20, 0x40]));
        // Noa has two rows - the 0x1E arm is a plain `jal` (not a tail
        // call), so both clips fire independently.
        let n1 = trail_trigger(2, 0x1E).expect("Noa 0x1E");
        assert_eq!((n1.base_part, n1.rgb), (0x04, [0x80, 0xFF, 0xC0]));
        let n2 = trail_trigger(2, 0x2A).expect("Noa 0x2A");
        assert_eq!((n2.base_part, n2.rgb), (0x0A, [0x20, 0x80, 0x40]));
        let g = trail_trigger(3, 0x64).expect("Gala 0x64");
        assert_eq!((g.base_part, g.rgb), (0x06, [0x20, 0x40, 0x80]));
        // No cross-talk: another character's clip id fires nothing.
        assert!(trail_trigger(1, 0x1E).is_none());
        assert!(trail_trigger(3, 0x29).is_none());
        // Terra (4) has no arm in the ladder.
        assert!(trail_trigger(4, 0x29).is_none());
    }

    #[test]
    fn a_short_sweep_emits_nothing() {
        assert!(band_schedule(0, [0x80, 0x20, 0x40]).is_empty());
        assert!(band_schedule(1, [0x80, 0x20, 0x40]).is_empty());
    }

    #[test]
    fn a_two_step_sweep_is_both_lead_bands_plus_one_tint_band() {
        let bands = band_schedule(2, [0x80, 0x20, 0x40]);
        assert_eq!(
            bands,
            vec![
                TrailBand {
                    seg: 0,
                    lead: [0xFF; 3],
                    tail: [0x80; 3]
                },
                // The second lead band, onto the scratch's stale step 2.
                TrailBand {
                    seg: 1,
                    lead: [0x7F; 3],
                    tail: [0; 3]
                },
                // n = 1: the tint band runs full tint -> zero.
                TrailBand {
                    seg: 0,
                    lead: [0x80, 0x20, 0x40],
                    tail: [0, 0, 0]
                },
            ]
        );
    }

    #[test]
    fn the_full_ladder_fades_the_tint_linearly_along_the_sweep() {
        let rgb = [0x80, 0x40, 0x20];
        let bands = band_schedule(5, rgb);
        // Two lead bands + n = 4 tint bands.
        assert_eq!(bands.len(), 6);
        assert_eq!(bands[0].seg, 0);
        assert_eq!(bands[1].seg, 1);
        // Tint bands cover segments 0..4, newest first and brightest first.
        let tint = &bands[2..];
        for (k, b) in tint.iter().enumerate() {
            assert_eq!(b.seg, k);
            let m = 4 - k;
            assert_eq!(b.lead, rgb.map(|c| ((c as usize * m) / 4) as u8));
            assert_eq!(b.tail, rgb.map(|c| ((c as usize * (m - 1)) / 4) as u8));
        }
        // The oldest band's far edge fades to black - the trail vanishes
        // rather than ending on a hard edge.
        assert_eq!(tint[3].tail, [0, 0, 0]);
        assert_eq!(tint[0].lead, rgb);
    }
}

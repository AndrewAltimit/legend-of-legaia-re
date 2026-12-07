//! Where a skipped cast lands: the point of each slot-B module's own phase
//! machine a little ahead of the hit (or heal, buff, status) its outcome
//! shows with.
//!
//! A port enhancement with no retail counterpart (`legaia_engine_battle_loop::cast_pace`).
//! A point is an arm of the module phase `ctx+0x279` and the vsyncs run in
//! it, never a time from the cast's start: what is ahead of the arm (the
//! side-band read, the caster's walk-in, a creature's clip) is as long as the
//! fight makes it, while the arms that lead into a hit count their own word
//! down, the same length whoever casts. Each row sits about
//! [`SKIP_LEAD_VSYNCS`] ahead of the hit arm's damage store
//! (`cast_module_camera::ModuleProfile::hit_arm` for a summon, the body's
//! wrapper site for a capture-class cast). A module that strikes several
//! times lands ahead of its last strike, or of the first strike of a closing
//! flurry, so the numerals that make up the final total are seen.
//!
//! `crates/web-play/tests/cast_pace_page.rs` casts every row and measures the
//! lead.

/// How far ahead of the damage store a row sits, in vsyncs: enough for the
/// picture to come back and the strike to be read as one.
pub const SKIP_LEAD_VSYNCS: u16 = 72;

/// A landing point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkipPoint {
    /// The module phase to land in.
    pub arm: u8,
    /// Vsyncs run in that phase before the landing. A phase that ends sooner
    /// lands as it ends.
    pub after: u16,
}

/// What the player may do to a cast's pace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastPacing {
    /// Speed up, and skip to the point.
    Skippable(SkipPoint),
    /// Speed up only: the hit comes too soon after the cast opens for a skip
    /// to save anything.
    SpeedOnly,
}

/// `(action id, arm, vsyncs into it)`.
#[rustfmt::skip]
const SKIP_POINTS: &[(u8, u8, u16)] = &[
    // Player Seru magic and the summons, PROT 0903..0934.
    (0x81, 11, 0),    // Gimard: the walk-in is the whole lead
    (0x82, 10, 0),    // Theeder: ahead of the sweeping ray
    (0x83, 9, 40),    // Vera: the heal
    (0x84, 13, 187),  // Gizam
    (0x85, 13, 90),   // Nighto: the fatal / confuse verdict
    (0x86, 10, 36),   // Zenoir: the finisher
    (0x87, 12, 187),  // Viguro
    (0x88, 9, 44),    // Swordie: the four slashes
    (0x89, 9, 186),   // Orb: the heal
    (0x8A, 17, 0),    // Freed
    (0x8B, 19, 60),   // Nova
    (0x8C, 13, 44),   // Gola Gola
    (0x8D, 12, 130),  // Mushura: the end of the chase
    (0x8E, 17, 10),   // Aluru
    (0x8F, 13, 0),    // Barra
    (0x90, 18, 58),   // Kemaro
    (0x91, 7, 58),    // Spoon: the heal
    (0x92, 9, 59),    // Slippery
    (0x93, 10, 60),   // Iota
    (0x94, 23, 121),  // Puera
    (0x95, 21, 122),  // Gilium
    (0x96, 10, 122),  // Ultimate Rave
    (0x97, 8, 122),   // the Spikefish flute
    (0x99, 26, 59),   // Juggernaut: the last blow
    (0x9A, 19, 26),   // Palma: the last blow
    (0x9B, 18, 56),   // Mule: the last blow
    (0x9C, 10, 249),  // Horn: the heal
    (0x9D, 29, 0),    // Jedo: ahead of the body's shatter, which leads the HP store
    (0x9E, 21, 0),    // Meta: the last blow
    (0x9F, 18, 88),   // Terra: the last blow
    (0xA0, 24, 34),   // Ozma: the last three of the closing four
    // Enemy specials, PROT 0935..0966.
    (0x36, 8, 24),
    (0x37, 3, 54),
    (0x3C, 2, 56),
    (0x40, 2, 120),
    (0x4A, 5, 56),
    (0x4B, 6, 120),
    (0x4C, 6, 28),
    (0x4E, 2, 57),
    (0x4F, 3, 24),
    (0x50, 2, 184),
    (0x52, 2, 184),
    (0x53, 2, 120),
    (0x54, 5, 54),
    (0x55, 2, 184),
    (0x56, 7, 24),
    (0x57, 2, 120),
    (0x58, 3, 54),
    (0x59, 3, 56),
    (0x5B, 4, 56),
    (0x5C, 5, 9),
    (0x60, 2, 186),
    (0x6E, 4, 54),
    (0x6F, 3, 56),
    (0x70, 3, 24),
    (0x71, 2, 54),
    (0x72, 2, 56),
    (0x73, 3, 56),
    (0x75, 2, 183),
    (0x77, 4, 246),
    (0x79, 22, 30),   // Blazing Slash: the end of its closing nine
    (0x7A, 15, 165),  // Megaton Press: the end of its ten stamps
    (0x7B, 7, 26),
    (0xA1, 3, 311),
    (0xA6, 5, 56),
    (0xA7, 2, 120),
    (0xAA, 4, 312),
    (0xAB, 9, 58),
    (0xAC, 5, 120),
    (0xAD, 26, 54),
    (0xAE, 2, 180),
    (0xB0, 54, 40),
    (0xB1, 54, 40),
    (0xB2, 54, 40),
    (0xB3, 13, 72),
    (0xB4, 3, 311),
    (0xB5, 2, 56),
    (0xB6, 10, 120),
    (0xB7, 3, 58),
    (0xB8, 4, 120),
    (0xB9, 2, 54),
    (0xBA, 2, 56),
];

/// Modules that show their victims' end ahead of the HP store, by the point it
/// is on screen: Jedo's bodies burst on arm 30's entry, 256 vsyncs before the
/// store, and nothing follows but shards and white.
const SHOWN_POINTS: &[(u8, u8, u16)] = &[(0x9D, 30, 0)];

/// Where `spell`'s module has shown its outcome, when that is not the HP
/// store.
pub fn shown_point(spell: u8) -> Option<SkipPoint> {
    SHOWN_POINTS
        .iter()
        .find(|p| p.0 == spell)
        .map(|&(_, arm, after)| SkipPoint { arm, after })
}

/// Modules whose effect covers a felled victim long past the blow, by the
/// point the body comes into view: Aluru's beam holds for three seconds, and
/// the body drops to the ground in the dark after it.
const FALL_POINTS: &[(u8, u8, u16)] = &[(0x8E, 20, 85)];

/// Where `spell`'s module shows a victim's fall, when that is not at the
/// blow.
pub fn fall_point(spell: u8) -> Option<SkipPoint> {
    FALL_POINTS
        .iter()
        .find(|p| p.0 == spell)
        .map(|&(_, arm, after)| SkipPoint { arm, after })
}

/// Capture-class casts whose hit follows the cast's opening within about two
/// seconds, or that are over in four: Steal, Rolling Flare, Power Charge's
/// two halves, the Blade Breath cell and Element Change.
const SPEED_ONLY: &[u8] = &[0x51, 0x5A, 0x5D, 0x5E, 0xA2, 0xA3, 0xA4, 0xA5, 0xAF];

/// The pacing cast `spell` takes, or `None` for a cast that takes none: an
/// id with no module, and the two modules the player answers with the pad,
/// Fatal Decision (`0x5F`: the confirm button stops the wheel) and Death Game
/// (`0x76`: it picks the card), whose prompts must run at their own speed.
pub fn cast_pacing(spell: u8) -> Option<CastPacing> {
    if let Some(&(_, arm, after)) = SKIP_POINTS.iter().find(|p| p.0 == spell) {
        return Some(CastPacing::Skippable(SkipPoint { arm, after }));
    }
    SPEED_ONLY.contains(&spell).then_some(CastPacing::SpeedOnly)
}

/// Every action id [`cast_pacing`] names, in table order.
pub fn paced_casts() -> impl Iterator<Item = u8> {
    SKIP_POINTS
        .iter()
        .map(|p| p.0)
        .chain(SPEED_ONLY.iter().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cast_has_one_row_and_the_pad_driven_modules_none() {
        let mut ids: Vec<u8> = paced_casts().collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n);
        assert_eq!(cast_pacing(0x5F), None);
        assert_eq!(cast_pacing(0x76), None);
        for spell in (0x81..=0xA0u8).filter(|&s| s != 0x98) {
            assert!(
                matches!(cast_pacing(spell), Some(CastPacing::Skippable(_))),
                "{spell:#04x}"
            );
        }
    }

    /// A summon lands no later than the arm its outcome lands in.
    #[test]
    fn a_summon_lands_ahead_of_its_hit_arm() {
        for spell in (0x81..=0xA0u8).filter(|&s| s != 0x98) {
            let Some(CastPacing::Skippable(p)) = cast_pacing(spell) else {
                panic!("{spell:#04x}");
            };
            let entry = 903 + u32::from(spell - 0x81);
            let hit = crate::cast_module_camera::module_profile(entry)
                .and_then(|m| m.hit_arm)
                .expect("hit arm");
            assert!(p.arm <= hit, "{spell:#04x}: {p:?} past hit arm {hit}");
        }
    }
}

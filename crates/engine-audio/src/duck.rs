//! The battle audio **duck** - the live audio level `_DAT_8007B910` both play
//! hosts ramp and re-apply to the BGM sequencer.
//!
//! The action SM sets a target (`ref * 75 / 100` under a summon / capture,
//! `ref` again in the Done band's `0x51` arm) and the level steps toward it,
//! one unit a vsync down and two back up; each step re-applies the level halved
//! ([`ducked_master_vol`]), the `SsSeqSetVol` re-apply that takes the cell
//! into the 0..127 domain - and, through `FUN_80067E9C`, re-volumes the
//! notes already sounding ([`crate::Sequencer::set_master_vol`]).
//!
//! One kernel for both hosts, because the two copies disagreed by omission in
//! the same place: each re-applied the volume only while the level was
//! **moving**, so a track attached after the ramp had settled - a battle theme
//! change, a sting under a held summon duck - kept the undiminished master
//! volume until the next target change. Retail applies the live level to a
//! source as it attaches it (`FUN_80026478` hands `_DAT_8007B910 >> 1` to the
//! level primitive `FUN_8002657C`), so a held duck is re-applied every frame
//! here ([`duck_apply`]) rather than only on a step.
//!
//! REF: FUN_80026478, FUN_8002657C, FUN_8001FFA4

/// `_DAT_8007B910`'s reference value (`0xD7`, seeded by the cold reset
/// `FUN_8001FFA4`): the un-ducked level the `0x51` arm ramps back to.
pub const DUCK_LEVEL_REF: u8 = 0xD7;

/// The duck target for `pct` percent of the reference level, retail's floor
/// (`0xD7 * 75 / 100 = 161`). Percentages above 100 clamp.
pub fn duck_target_for_pct(pct: u8) -> u8 {
    duck_target_for_pct_of(DUCK_LEVEL_REF, pct)
}

/// The duck target for `pct` percent of `reference` - the player's
/// **configured** level `_DAT_8008457C`, which a save carries and the cold
/// reset seeds [`DUCK_LEVEL_REF`]. Retail's arms take their percentage of
/// that word, not of the constant, and the MAN loader rests the live level
/// on it (`_DAT_8007B910 = _DAT_8008457C` in `FUN_8003AEB0`), so a host
/// holding a loaded save's level ducks from - and returns to - that level.
pub fn duck_target_for_pct_of(reference: u8, pct: u8) -> u8 {
    let pct = u32::from(pct.min(100));
    (u32::from(reference) * pct / 100) as u8
}

/// A configured-level word (`i32` in the save window) as the `u8` level the
/// duck ramps in: retail's cell is a byte-range value (`0xD7` at boot), so a
/// word outside `0..=255` clamps.
pub fn reference_level(word: i32) -> u8 {
    word.clamp(0, 255) as u8
}

/// What the level gains per vsync on the way back up: the Done band's `0x51`
/// arm adds twice the frame step (`lbu v0,0x7f(a2)` / `sll v0,v0,1` /
/// `addu` at `0x801E5F98..0x801E5FA8`) and clamps at the reference
/// (`0x801E5FB0..0x801E5FBC`).
pub const DUCK_RISE_PER_VSYNC: u8 = 2;
/// What it loses per vsync going down: the summon and capture arms subtract
/// the frame step once.
pub const DUCK_FALL_PER_VSYNC: u8 = 1;

/// One vsync of the ramp: step `level` toward `target`, down
/// [`DUCK_FALL_PER_VSYNC`] or up [`DUCK_RISE_PER_VSYNC`], never past it.
/// Returns whether it moved.
pub fn step_duck(level: &mut u8, target: u8) -> bool {
    if *level == target {
        return false;
    }
    *level = if *level < target {
        level.saturating_add(DUCK_RISE_PER_VSYNC).min(target)
    } else {
        level.saturating_sub(DUCK_FALL_PER_VSYNC).max(target)
    };
    true
}

/// The sequencer master volume the level stands for.
///
/// Retail does not scale: every site that turns an audio level into a
/// sequence volume halves the level word (`(level << 15) >> 16`, or a plain
/// `sra 1` - `FUN_80026478`, `FUN_80019898`, `FUN_800243F0`) and hands the
/// result to `SsSeqSetVol` as is, which is where the BGM's resting `107`
/// (`0xD7 >> 1`) comes from. So the level loses its low bit before anything
/// else: a level of `210` plays at `105`, where `107 * 210 / 215` would floor
/// to `104`. Across the library's mednafen states taken under a summon duck,
/// every BGM record's `+0x58` equals the applied level halved.
///
/// `master` rescales that for a host whose base volume is not the retail
/// `107` (`master * (level >> 1) / 107`, floored); at the retail base it is
/// exactly `level >> 1` (a "75%" duck hands a 107 master `80`, a 100 master
/// `74`).
pub fn ducked_master_vol(master: u8, level: u8) -> u8 {
    let half = u32::from(level >> 1);
    let ref_half = u32::from(DUCK_LEVEL_REF >> 1);
    (u32::from(master) * half / ref_half).min(127) as u8
}

/// The volume a host hands the live sequencer this frame, or `None` when
/// there is nothing to do: a step always re-applies, and so does a level that
/// **rests** below the reference, so a track attached under a settled duck
/// is brought down on its first frame instead of playing at full volume.
pub fn duck_apply(moved: bool, master: u8, level: u8) -> Option<u8> {
    (moved || level != DUCK_LEVEL_REF).then(|| ducked_master_vol(master, level))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_settled_duck_keeps_re_applying_and_full_level_does_not() {
        let target = duck_target_for_pct(75);
        let mut level = DUCK_LEVEL_REF;
        let mut steps = 0;
        while step_duck(&mut level, target) {
            steps += 1;
        }
        assert_eq!(steps, u32::from(DUCK_LEVEL_REF - target));
        // Settled: no step, but the held level still owes the sequencer its
        // volume - a track attached now starts at 100 and must come down.
        assert!(!step_duck(&mut level, target));
        assert_eq!(duck_apply(false, 100, level), Some(74));
        // At the reference with no step there is nothing to re-apply.
        assert_eq!(duck_apply(false, 100, DUCK_LEVEL_REF), None);
        assert_eq!(duck_apply(true, 100, DUCK_LEVEL_REF), Some(100));
    }

    /// The applied level against the BGM record's sequence volume in the
    /// library's summon-duck mednafen states: retail halves the level, so an
    /// even level does not lose a unit to a `107 / 215` floor.
    #[test]
    fn the_retail_master_is_the_level_halved() {
        for (level, vol) in [
            (215, 107),
            (213, 106),
            (210, 105),
            (207, 103),
            (195, 97),
            (193, 96),
            (190, 95),
            (161, 80),
        ] {
            assert_eq!(ducked_master_vol(107, level), vol, "level {level}");
        }
    }

    #[test]
    fn the_target_is_retails_floor_and_clamps() {
        assert_eq!(duck_target_for_pct(75), 161);
        assert_eq!(duck_target_for_pct(250), DUCK_LEVEL_REF);
        assert_eq!(ducked_master_vol(100, 161), 74);
    }

    #[test]
    fn a_configured_reference_scales_the_target_and_the_resting_volume() {
        // The cold-reset reference reproduces the constant path exactly.
        assert_eq!(
            duck_target_for_pct_of(DUCK_LEVEL_REF, 75),
            duck_target_for_pct(75)
        );
        // A save carrying a lower configured level rests the BGM below the
        // unity master and ducks from there.
        let r = reference_level(0x6B);
        assert_eq!(duck_target_for_pct_of(r, 100), 0x6B);
        assert_eq!(duck_target_for_pct_of(r, 75), 0x50);
        assert_eq!(ducked_master_vol(100, r), 49);
        assert_eq!(reference_level(-4), 0);
        assert_eq!(reference_level(0x1FF), 255);
    }
}

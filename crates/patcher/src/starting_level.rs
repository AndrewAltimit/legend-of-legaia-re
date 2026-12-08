//! Starting-level randomization: begin a New Game with the starting party
//! already at a chosen level instead of level 1.
//!
//! A vanilla New Game seeds the party at level 1. The seed routine `FUN_800560B4`
//! initialises these progression fields per roster record (offsets relative to the
//! `0x414`-byte record at `0x80084708 + n*0x414`, pinned from live captures + the
//! cheat database - see [`legaia_game_tables::new_game`]):
//!
//! - **`+0x130`** - the **displayed combat level**, read directly (it is *not*
//!   re-derived from cumulative experience at a New Game - confirmed live: a record
//!   with level-10 experience + stats but `+0x130 == 1` still shows "LV 1"). The
//!   high byte `+0x131` is a second seeded byte that nothing on the disc reads. `FUN_800560B4`'s **record-init
//!   loop** stamps `+0x130 = 1` / `+0x131 = 1` for *every* party record.
//! - **stats** - eight `u16`s copied from the per-record starting-party template
//!   ([`legaia_game_tables::new_game::PARTY_TEMPLATE_VA`], level-1 values) into each live
//!   record by that same loop.
//! - **`+0x0`** - current cumulative experience (the "Max Exp" cheat target), left
//!   `0` at a New Game; **`+0x4`** - the *next-level* XP threshold, seeded per
//!   character to its level-1→2 value (the literal at
//!   [`legaia_game_tables::new_game::STARTING_XP_SEED_VA`]).
//!
//! Because the loop stamps `+0x130` for all four roster slots, the randomizer makes
//! the whole *starting roster* coherent at level `N` with same-size in-place
//! `SCUS_942.54` edits (an earlier version stamped the level for every slot but only
//! seeded slot 0's stats + experience, so Noa/Gala showed level `N` with level-1
//! stats - and, later, level-`N` stats but a `0` experience readout and a stale
//! level-1 next-level threshold):
//!
//! 1. **Displayed level** - rewrite the loop's level literal to `(1 << 8) | N` and
//!    its first store to a `sh`, so the loop writes `+0x130 = N` (keeping the
//!    write-only `+0x131 = 1`) into every party record.
//! 2. **Stats** - overwrite each growth-capable slot's eight `u16` template stats
//!    with that character's level-`N` values, accumulating the deterministic
//!    (jitter-free) per-level growth gains from `FUN_801E9504`'s curves
//!    ([`legaia_game_tables::level_up_tables`]) on top of the level-1 template. The growth
//!    table covers [`GROWTH_CHAR_COUNT`] characters (Vahn / Noa / Gala); the 4th
//!    template slot (Terra) has no growth curve, so it keeps its base template stats
//!    (Terra is a scripted guest who re-scales on her late join, so this is moot).
//! 3. **Experience + next threshold** - seed **each growth-capable slot's** `+0x0` to
//!    an in-band level-`N` value (the midpoint of `reach(N)..reach(N+1)`) and its
//!    `+0x4` to `reach(N+1)`, so every character's "exp / next" status readout and
//!    level-up progression are coherent - not just the lead's. The threshold rides in
//!    a single `$v0` (the [`legaia_game_tables::new_game::STARTING_XP_SEED_VA`] literal) that
//!    the seed routine stores to all three `+0x4` cells; the randomizer drops the two
//!    intervening per-character reloads ([`legaia_game_tables::new_game::CURRENT_XP_STORE_VA`]
//!    / [`legaia_game_tables::new_game::NOA_XP_STORE_VA`]) and the redundant `lui` at
//!    [`legaia_game_tables::new_game::GALA_XP_STORE_VA`], repurposing those three slots as
//!    `sw $t0, <+0x0>($s0)` experience stores (one per growth slot). Dropping the
//!    reloads means all three `+0x4` cells take the same `reach(N+1)`; the per-slot
//!    `FUN_801E9504` correction (Noa −, Gala +, ≤2 % near these levels) is re-applied
//!    by the applier on each character's first post-seed level-up. (Terra's `+0x4`
//!    seed is also dropped - its store slot becomes the `$t0` preload - which is moot,
//!    as she re-scales on her late join.)
//!
//! Both XP values are single `addiu` 16-bit immediates, which caps the level at
//! [`MAX_STARTING_LEVEL`] (where `reach(N+1)` still fits a positive `imm16`).

#[cfg(doc)]
use legaia_game_tables::level_up_tables::GROWTH_CHAR_COUNT;
use legaia_game_tables::new_game::STAT_COUNT;
pub use legaia_game_tables::starting_level::{
    DEFAULT_STARTING_LEVEL, MAX_STARTING_LEVEL, MIN_STARTING_LEVEL, StartingLevelPlan, is_active,
    plan,
};

/// Encode the next-level threshold into the 4 bytes of the `addiu $v0, $zero, imm`
/// literal at [`legaia_game_tables::new_game::STARTING_XP_SEED_VA`] (the `+0x4` seed). The
/// instruction is `0x2402_0000 | imm16`; the whole word is returned so the patcher
/// writes a complete instruction.
pub fn next_threshold_instruction(next_threshold: u16) -> [u8; 4] {
    (0x2402_0000u32 | next_threshold as u32).to_le_bytes()
}

/// Encode the current-experience preload `addiu $t0, $zero, imm` written at
/// [`legaia_game_tables::new_game::CURRENT_XP_PRELOAD_VA`] (repurposing the slot-3 / Terra
/// `+0x4` store). `$t0` then holds the value the [`current_xp_store_instruction`]
/// writes to slot 0's `+0x0` cumulative-experience cell. `$t0` = register 8, so the
/// opcode/rt nibble is `0x2408`.
pub fn current_xp_preload_instruction(current_xp: u16) -> [u8; 4] {
    (0x2408_0000u32 | current_xp as u32).to_le_bytes()
}

/// Encode `sw $t0, record_offset($s0)` - store the preloaded current-experience value
/// (`$t0`) into a live record's `+0x0` cumulative-experience cell. `record_offset` is
/// the SC-relative byte offset of that record's `+0x0`
/// ([`legaia_game_tables::new_game::live_record_xp_offset`]: Vahn `0x5c8`, Noa `0x9dc`, Gala
/// `0xdf0`). `$s0` is the SC base. Opcode `sw` = `0x2b`, base `$s0` = reg 16, rt `$t0`
/// = reg 8, giving the word `0xAE08_0000 | record_offset`.
pub fn cumulative_xp_store_instruction(record_offset: u16) -> [u8; 4] {
    (0xAE08_0000u32 | record_offset as u32).to_le_bytes()
}

/// The fixed `sw $t0, 0x5c8($s0)` instruction written at
/// [`legaia_game_tables::new_game::CURRENT_XP_STORE_VA`] - stores the preloaded experience
/// value (`$t0`) to party slot 0's `+0x0` cumulative-experience cell (replacing the
/// vanilla slot-1 / Noa `addiu $v0, $zero, 0x66` threshold literal). `$s0` is the SC
/// base, so slot-0 record `+0x0` is at `$s0 + 0x5c8`. Thin wrapper over
/// [`cumulative_xp_store_instruction`] for slot 0.
pub fn current_xp_store_instruction() -> [u8; 4] {
    cumulative_xp_store_instruction(legaia_game_tables::new_game::live_record_xp_offset(0))
}

/// Encode the loop's level literal `addiu $v0, $zero, (1 << 8) | level` written at
/// [`legaia_game_tables::new_game::LEVEL_SEED_VA`]. Packed so the [`level_store_instruction`]
/// `sh` sets the record's displayed-level cell `+0x130 = level` (low byte) and the
/// write-only byte `+0x131 = 1` (high byte) in one halfword store.
pub fn level_literal_instruction(level: u8) -> [u8; 4] {
    (0x2402_0000u32 | 0x0100u32 | level as u32).to_le_bytes()
}

/// The fixed `sh $v0, 0x6f8($s0)` instruction written at
/// [`legaia_game_tables::new_game::LEVEL_STORE_VA`] - stores the packed `[level, 1]`
/// halfword to the record's `+0x130`/`+0x131` cells (replacing the vanilla
/// `sb $v0, 0x6f9($s0)`).
pub fn level_store_instruction() -> [u8; 4] {
    0xA602_06F8u32.to_le_bytes()
}

/// A `nop`, written at [`legaia_game_tables::new_game::LEVEL_STORE_REDUNDANT_VA`] - the
/// vanilla second level store, made redundant by the `sh` above.
pub fn nop_instruction() -> [u8; 4] {
    [0; 4]
}

/// Encode the level-`N` stats into the 16 bytes of slot 0's template stat block
/// (`STAT_COUNT` little-endian `u16`s, in template order).
pub fn stat_block(stats: &[u16; STAT_COUNT]) -> [u8; STAT_COUNT * 2] {
    let mut out = [0u8; STAT_COUNT * 2];
    for (i, s) in stats.iter().enumerate() {
        out[i * 2..i * 2 + 2].copy_from_slice(&s.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_predicate() {
        assert!(!is_active(0));
        assert!(!is_active(1));
        assert!(is_active(MIN_STARTING_LEVEL));
        assert!(is_active(DEFAULT_STARTING_LEVEL));
        assert!(is_active(MAX_STARTING_LEVEL));
        assert!(!is_active(MAX_STARTING_LEVEL + 1));
    }

    #[test]
    fn next_threshold_instruction_keeps_the_opcode() {
        // addiu $v0, $zero, 0x258d  (a representative level-10-ish threshold)
        assert_eq!(
            next_threshold_instruction(0x258d),
            0x2402_258du32.to_le_bytes()
        );
        // The opcode/rt nibble is preserved for any immediate.
        for imm in [0u16, 1, 0x79, 0x2bbb, 0x7fff] {
            let w = u32::from_le_bytes(next_threshold_instruction(imm));
            assert_eq!(w >> 16, 0x2402, "addiu $v0, $zero stays intact");
            assert_eq!(w & 0xffff, imm as u32);
        }
    }

    #[test]
    fn current_xp_preload_targets_t0() {
        // addiu $t0, $zero, imm  (rt = register 8 = $t0).
        for imm in [0u16, 1, 0x2589, 0x7fff] {
            let w = u32::from_le_bytes(current_xp_preload_instruction(imm));
            assert_eq!(w >> 16, 0x2408, "addiu $t0, $zero stays intact");
            assert_eq!(w & 0xffff, imm as u32);
        }
    }

    #[test]
    fn current_xp_store_encoding() {
        // sw $t0, 0x5c8($s0): opcode 0x2b, base 16 ($s0), rt 8 ($t0), record +0x0.
        let sw = u32::from_le_bytes(current_xp_store_instruction());
        assert_eq!(sw >> 26, 0x2b, "sw opcode");
        assert_eq!((sw >> 21) & 0x1f, 16, "base = $s0");
        assert_eq!((sw >> 16) & 0x1f, 8, "rt = $t0");
        assert_eq!(sw & 0xffff, 0x5c8, "record +0x0");
    }

    #[test]
    fn cumulative_xp_store_keeps_sw_t0_shape_for_every_slot() {
        // Each growth-capable slot's `+0x0` store is `sw $t0, off($s0)` - only the
        // SC-relative offset varies (Vahn 0x5c8, Noa 0x9dc, Gala 0xdf0).
        for slot in 0..3 {
            let off = legaia_game_tables::new_game::live_record_xp_offset(slot);
            let sw = u32::from_le_bytes(cumulative_xp_store_instruction(off));
            assert_eq!(sw >> 26, 0x2b, "sw opcode");
            assert_eq!((sw >> 21) & 0x1f, 16, "base = $s0");
            assert_eq!((sw >> 16) & 0x1f, 8, "rt = $t0");
            assert_eq!(sw & 0xffff, off as u32, "record +0x0 offset");
        }
        // The exact words the patcher writes at the three repurposed sites.
        assert_eq!(
            cumulative_xp_store_instruction(0x5c8),
            0xAE08_05C8u32.to_le_bytes()
        );
        assert_eq!(
            cumulative_xp_store_instruction(0x9dc),
            0xAE08_09DCu32.to_le_bytes()
        );
        assert_eq!(
            cumulative_xp_store_instruction(0xdf0),
            0xAE08_0DF0u32.to_le_bytes()
        );
    }

    #[test]
    fn stat_block_is_little_endian_in_order() {
        let stats = [0x0102u16, 0x0304, 0, 0, 0, 0, 0, 0x0a0b];
        let b = stat_block(&stats);
        assert_eq!(&b[0..2], &[0x02, 0x01]);
        assert_eq!(&b[2..4], &[0x04, 0x03]);
        assert_eq!(&b[14..16], &[0x0b, 0x0a]);
    }

    #[test]
    fn plan_rejects_out_of_range_levels() {
        // No SCUS needed: the range guard fires first.
        assert!(plan(&[], 1).is_err());
        assert!(plan(&[], MAX_STARTING_LEVEL + 1).is_err());
    }
}

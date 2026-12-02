//! Repair a casino coin bank that a Delilas Challenge clear pushed out of
//! range.
//!
//! An earlier build of the patcher's Delilas Challenge paid a pointer into
//! the coins: the course's between-round tally screen read roster 0's name
//! pointer `0x801CE864` as its score, and the settle then added the course's
//! 5000 and banked the lot into the coin bank (SC block `+0x464`, RAM
//! `0x800845A4`). The bank grew by exactly [`DELILAS_COIN_OVERFLOW`]
//! (2,149,383,148), which takes any bank under 9,999,999 past `i32::MAX`.
//! The game's own 9,999,999 clamp is a signed compare, so a bank it reads as
//! negative never clamps and never climbs back
//! (`docs/tooling/randomizer-delilas.md`).
//!
//! [`plan_coin_repair`] reads one SC block's bank and decides:
//!
//! - in range (`0..=9,999,999`): nothing to do;
//! - out of range, and taking the bogus pointer payout
//!   ([`DELILAS_POINTER_PAYOUT`]) off explains it: take it off, which leaves
//!   the coins the player had plus the 5000 the clear was meant to pay
//!   (clamped to the cap, as retail would have);
//! - out of range otherwise: clamp to 9,999,999, which is what retail's
//!   clamp does for every bank above the cap.
//!
//! The rule is the whole module: the site's save editor
//! (`crates/web-save-editor`) raises an out-of-range bank as a warning and
//! applies [`plan_coin_fix`] when the player presses its fix, through the
//! [`crate::emu`] container layer and the block-checksum restamp every
//! `write_retail_*` writer performs.

use crate::card::read_retail_coins;

/// The casino coin bank's ceiling: retail's banking routine `FUN_80026018`
/// clamps to it.
pub const RETAIL_COIN_CAP: u32 = 9_999_999;

/// The bogus part of a broken Delilas Challenge clear: the roster name
/// pointer `0x801CE864` the between-round tally paid as a score.
pub const DELILAS_POINTER_PAYOUT: u32 = 0x801C_E864;

/// Everything one broken Delilas Challenge clear added to the coin bank:
/// [`DELILAS_POINTER_PAYOUT`] plus the course's 5000.
pub const DELILAS_COIN_OVERFLOW: u32 = DELILAS_POINTER_PAYOUT + 5000;

/// How [`plan_coin_repair`] fixes a bank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoinFixKind {
    /// The pointer payout came off; the clear's 5000 stays.
    Subtracted,
    /// The bank was out of range in a way the overflow does not explain;
    /// clamped to [`RETAIL_COIN_CAP`].
    Clamped,
}

/// A planned coin-bank repair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoinFix {
    /// The bank as stored.
    pub before: u32,
    /// The bank after the repair.
    pub after: u32,
    /// How it was fixed.
    pub kind: CoinFixKind,
}

/// Decide what a bank of `coins` needs; `None` when it is in range.
pub fn plan_coin_fix(coins: u32) -> Option<CoinFix> {
    if coins <= RETAIL_COIN_CAP {
        return None;
    }
    // What the player had plus the 5000 - one 5000 over the cap at most,
    // which retail's clamp would have cut back to the cap.
    let kept = coins.wrapping_sub(DELILAS_POINTER_PAYOUT);
    let (after, kind) = if kept <= RETAIL_COIN_CAP + 5000 {
        (kept.min(RETAIL_COIN_CAP), CoinFixKind::Subtracted)
    } else {
        (RETAIL_COIN_CAP, CoinFixKind::Clamped)
    };
    Some(CoinFix {
        before: coins,
        after,
        kind,
    })
}

/// Plan the repair of one retail SC block's coin bank; `None` when the bank
/// is in range or the block is too small to hold it.
pub fn plan_coin_repair(sc_block: &[u8]) -> Option<CoinFix> {
    plan_coin_fix(read_retail_coins(sc_block)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::{BLOCK_SIZE, RETAIL_COINS_OFFSET};

    #[test]
    fn in_range_banks_are_left_alone() {
        for coins in [0, 1234, RETAIL_COIN_CAP] {
            assert_eq!(plan_coin_fix(coins), None, "{coins}");
        }
    }

    #[test]
    fn one_broken_clear_comes_off_exactly() {
        for had in [0u32, 1234, 40_000, RETAIL_COIN_CAP - 5000] {
            let stored = had.wrapping_add(DELILAS_COIN_OVERFLOW);
            assert!(stored as i32 <= 0 || stored > RETAIL_COIN_CAP);
            assert_eq!(
                plan_coin_fix(stored),
                Some(CoinFix {
                    before: stored,
                    after: had + 5000,
                    kind: CoinFixKind::Subtracted
                }),
                "{had}"
            );
        }
        // A bank already at the cap keeps the cap, as retail's clamp would.
        let stored = RETAIL_COIN_CAP.wrapping_add(DELILAS_COIN_OVERFLOW);
        assert_eq!(
            plan_coin_fix(stored).map(|f| f.after),
            Some(RETAIL_COIN_CAP)
        );
        // The overflow is the roster pointer plus the course's 5000.
        assert_eq!(DELILAS_COIN_OVERFLOW, 2_149_383_148);
    }

    #[test]
    fn other_out_of_range_banks_clamp_to_the_cap() {
        for stored in [RETAIL_COIN_CAP + 1, 0x7FFF_FFFF, 0xFFFF_FFFF] {
            let fix = plan_coin_fix(stored).expect("out of range");
            assert_eq!(fix.after, RETAIL_COIN_CAP, "{stored:#x}");
            assert_eq!(fix.kind, CoinFixKind::Clamped);
        }
    }

    #[test]
    fn a_block_plan_reads_the_coin_word() {
        let mut sc = vec![0u8; BLOCK_SIZE];
        let broken = 50u32.wrapping_add(DELILAS_COIN_OVERFLOW);
        sc[RETAIL_COINS_OFFSET..RETAIL_COINS_OFFSET + 4].copy_from_slice(&broken.to_le_bytes());
        assert_eq!(plan_coin_repair(&sc).map(|f| f.after), Some(5050));
        assert_eq!(plan_coin_repair(&sc[..RETAIL_COINS_OFFSET]), None);
    }
}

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
//! [`repair_container`] applies that to every Legaia save in a card image or
//! save file the [`crate::emu`] layer accepts, restamping each changed
//! block's checksum (retail's loader shows a stale one as "Damaged data.").
//! Only the coin word and the checksum word change.

use anyhow::Result;

use crate::card::{read_retail_coins, write_retail_coins};
use crate::emu;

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

/// One save's line in a container report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveCoinReport {
    /// The save's first block (1-based; `1` for a single-save file).
    pub block: u8,
    /// The save's product code, as the directory frame names it.
    pub product_code: String,
    /// The bank as stored (`None` for a save that is not a Legaia SC block).
    pub coins: Option<u32>,
    /// The repair, when the bank needs one.
    pub fix: Option<CoinFix>,
}

/// Find every Legaia save in `bytes` (a raw `.mcr` / `.mcd` / `.srm` card, a
/// DexDrive `.gme` or a single-save `.mcs`) and repair each out-of-range coin
/// bank in place when `apply` is set; with `apply` unset it only reports.
/// Every other byte of the container is left as it was.
pub fn repair_container(bytes: &mut [u8], apply: bool) -> Result<Vec<SaveCoinReport>> {
    let view = emu::detect(bytes)?;
    let mut out = Vec::new();
    for save in view.saves(bytes)? {
        let legaia = save.product_code.contains("SCUS-94254") && save.has_sc_magic;
        let mut report = SaveCoinReport {
            block: save.block,
            product_code: save.product_code.clone(),
            coins: None,
            fix: None,
        };
        if legaia && let Some(sc) = view.sc_block_mut(bytes, save.block) {
            report.coins = read_retail_coins(sc);
            report.fix = plan_coin_repair(sc);
            if let (true, Some(fix)) = (apply, report.fix) {
                write_retail_coins(sc, fix.after)?;
            }
        }
        out.push(report);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::{
        BLOCK_SIZE, RETAIL_BLOCK_CHECKSUM_OFFSET, RETAIL_COINS_OFFSET, SAVE_BLOCK_MAGIC,
        formatted_card_image, restamp_sc_block_checksum, sc_block_checksum_valid,
    };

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

    /// A formatted card with one Legaia save at block `block` holding
    /// `coins`, its checksum stamped, and pattern bytes elsewhere in the block.
    fn card_with_save(block: u8, coins: u32) -> Vec<u8> {
        let mut card = formatted_card_image();
        crate::emu::detect(&card)
            .unwrap()
            .claim_block(&mut card, block, "BASCUS-94254LEGAIA00")
            .unwrap();
        // The directory frame's XOR covers the claimed frame.
        let f = crate::card::DIR_FRAME_SIZE * block as usize;
        card[f + 0x7F] = card[f..f + 0x7F].iter().fold(0u8, |a, &b| a ^ b);
        let off = BLOCK_SIZE * block as usize;
        let sc = &mut card[off..off + BLOCK_SIZE];
        for (i, b) in sc.iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(29) ^ 0x5A;
        }
        sc[..2].copy_from_slice(&SAVE_BLOCK_MAGIC);
        sc[RETAIL_COINS_OFFSET..RETAIL_COINS_OFFSET + 4].copy_from_slice(&coins.to_le_bytes());
        restamp_sc_block_checksum(sc);
        card
    }

    #[test]
    fn a_card_is_reported_then_repaired_touching_two_words() {
        let broken = 1234u32.wrapping_add(DELILAS_COIN_OVERFLOW);
        let card = card_with_save(2, broken);

        // Dry run: reports, changes nothing.
        let mut dry = card.clone();
        let report = repair_container(&mut dry, false).unwrap();
        assert_eq!(dry, card, "a dry run writes nothing");
        let legaia: Vec<_> = report.iter().filter(|r| r.coins.is_some()).collect();
        assert_eq!(legaia.len(), 1);
        assert_eq!(legaia[0].block, 2);
        assert_eq!(legaia[0].coins, Some(broken));
        assert_eq!(legaia[0].fix.map(|f| f.after), Some(1234 + 5000));

        // Apply: the coin word and the block checksum change, nothing else.
        let mut fixed = card.clone();
        repair_container(&mut fixed, true).unwrap();
        let block = 2 * BLOCK_SIZE;
        assert!(sc_block_checksum_valid(&fixed[block..block + BLOCK_SIZE]));
        assert_eq!(
            read_retail_coins(&fixed[block..block + BLOCK_SIZE]),
            Some(1234 + 5000)
        );
        let changed: Vec<usize> = card
            .iter()
            .zip(&fixed)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect();
        let coin = block + RETAIL_COINS_OFFSET;
        let ck = block + RETAIL_BLOCK_CHECKSUM_OFFSET;
        assert!(
            changed
                .iter()
                .all(|&i| (coin..coin + 4).contains(&i) || (ck..ck + 4).contains(&i)),
            "only the coin and checksum words move: {changed:?}"
        );

        // A second pass has nothing left to do.
        let again = repair_container(&mut fixed, true).unwrap();
        assert!(again.iter().all(|r| r.fix.is_none()));
    }

    #[test]
    fn a_healthy_card_passes_through_unchanged() {
        let card = card_with_save(1, 777);
        let mut out = card.clone();
        let report = repair_container(&mut out, true).unwrap();
        assert_eq!(out, card);
        assert!(report.iter().all(|r| r.fix.is_none()));
    }

    #[test]
    fn a_single_save_file_is_repaired_too() {
        let card = card_with_save(1, 50u32.wrapping_add(DELILAS_COIN_OVERFLOW));
        // `.mcs`: the save's directory frame, then its block.
        let f = crate::card::DIR_FRAME_SIZE;
        let mut mcs = card[f..2 * f].to_vec();
        mcs.extend_from_slice(&card[BLOCK_SIZE..2 * BLOCK_SIZE]);
        repair_container(&mut mcs, true).unwrap();
        let sc = &mcs[f..f + BLOCK_SIZE];
        assert_eq!(read_retail_coins(sc), Some(5050));
        assert!(sc_block_checksum_valid(sc));
    }
}

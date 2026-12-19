//! The equipment bonus table (`DAT_80074F68`) redealt whole: the plan the
//! disc patcher writes into `SCUS_942.54` and the engine's run rules read in
//! its place, so one seed gives both the same gear.
//!
//! Only the rows `EquipStatTable::redealable_rows` (in `legaia-game-tables`)
//! names take part. A row no item reaches is never handed to one, so it cannot
//! give a real item a junk stat tuple or an empty owner mask; a Ra-Seru
//! stage's row stays too, since Meta, Terra and Ozma are not gear. The stat pass ([`crate::equip_bonus`]) and the
//! owner pass ([`crate::equip_mask`]) move disjoint bytes and group by the
//! `+7` byte neither touches, so either order gives the same table.

use crate::drops::DropMode;

/// Which parts of the bonus rows a redeal moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EquipRedeal {
    /// The `+0..+4` stat tuples, within each slot category.
    pub bonuses: bool,
    /// The `+6` equip-character masks, within each slot category.
    pub owners: bool,
}

impl EquipRedeal {
    /// Whether the redeal moves anything.
    pub fn any(self) -> bool {
        self.bonuses || self.owners
    }
}

/// `rows` (the table's 8-byte records in row order) with `what` redealt from
/// `seed`; `used[i]` says whether row `i` takes part.
/// Rows past `used` take no part. Deterministic in its inputs.
pub fn redeal_rows(
    rows: &[[u8; 8]],
    used: &[bool],
    seed: u64,
    mode: DropMode,
    what: EquipRedeal,
) -> Vec<[u8; 8]> {
    let mut out = rows.to_vec();
    let members: Vec<usize> = (0..rows.len())
        .filter(|&i| used.get(i).copied().unwrap_or(false))
        .collect();
    if members.is_empty() || !what.any() {
        return out;
    }
    let mut sub: Vec<[u8; 8]> = members.iter().map(|&i| rows[i]).collect();
    if what.bonuses {
        sub = crate::equip_bonus::plan_bonus_shuffle(&sub, seed, mode);
    }
    if what.owners {
        sub = crate::equip_mask::plan_mask_shuffle(&sub, seed, mode);
    }
    for (k, &i) in members.iter().enumerate() {
        out[i] = sub[k];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<[u8; 8]> {
        vec![
            [0, 50, 0, 0, 0, 0x40, 1, 0x40],
            [0, 0, 30, 20, 0, 0x40, 7, 0x00],
            [0, 20, 0, 0, 0, 0x40, 2, 0x40],
            [9, 9, 9, 9, 9, 0x40, 0, 0x40],
            [0, 0, 10, 5, 0, 0x40, 4, 0x00],
            [0, 30, 0, 0, 0, 0x40, 4, 0x40],
        ]
    }

    /// The two passes commute, an unused row never moves, and nothing moves
    /// with both parts off.
    #[test]
    fn the_passes_commute_and_an_unused_row_stays() {
        let r = rows();
        let used = [true, true, true, false, true, true];
        let both = EquipRedeal {
            bonuses: true,
            owners: true,
        };
        let all = redeal_rows(&r, &used, 0xBEEF, DropMode::Shuffle, both);
        assert_eq!(all[3], r[3]);
        let stats = redeal_rows(
            &r,
            &used,
            0xBEEF,
            DropMode::Shuffle,
            EquipRedeal {
                bonuses: true,
                owners: false,
            },
        );
        let owners_after = redeal_rows(
            &stats,
            &used,
            0xBEEF,
            DropMode::Shuffle,
            EquipRedeal {
                bonuses: false,
                owners: true,
            },
        );
        assert_eq!(all, owners_after);
        assert_eq!(
            redeal_rows(&r, &used, 1, DropMode::Shuffle, EquipRedeal::default()),
            r
        );
    }
}

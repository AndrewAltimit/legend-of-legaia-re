//! A monster seat's display name, retail's actor `+0x1BC`: the archive name
//! with the instance letter the seat installer appends.

use super::*;

impl World {
    /// The display name of the monster in actor `slot`, behind `pc` party
    /// seats. A seat with no catalog record reads `M<n>`.
    pub fn battle_monster_name(&self, slot: u8, pc: usize) -> String {
        let def = self
            .actors
            .get(usize::from(slot))
            .and_then(|a| a.battle_monster_id)
            .and_then(|id| self.tables.monster_catalog.get(id));
        let Some(name) = def.map(|d| d.name.clone()) else {
            return format!("M{}", usize::from(slot).saturating_sub(pc) + 1);
        };
        let Some(ordinal) = usize::from(slot).checked_sub(pc) else {
            return name;
        };
        match seat_letters(self, pc).get(ordinal).copied().flatten() {
            Some(letter) => format!("{name} {}", letter as char),
            None => name,
        }
    }
}

/// The instance letter each monster seat's display name `+0x1BC` carries
/// (`Skeleton A`, `Gilium Lv3 A`), over the seated slots dead or alive, so a
/// twin dying does not re-letter the survivor.
///
/// The seat installer walks back to the nearest earlier seat of the same
/// monster id (`0x80055000..0x80055144`). If neither name is lettered yet the
/// newcomer takes `B` and the earlier one `A` - except during an action,
/// when the earlier name is left as it is. Past that the newcomer takes the
/// earlier letter plus one. Seat `4` returns before any of it
/// (`0x80054D60`).
///
/// REF: FUN_80054CB0, FUN_801F78B8
fn seat_letters(
    world: &World,
    pc: usize,
) -> [Option<u8>; legaia_engine_battle::target_picker::FORMATION_SLOTS] {
    use legaia_engine_battle_vm::battle_action::SplitName;
    const SLOTS: usize = legaia_engine_battle::target_picker::FORMATION_SLOTS;
    let seat = |i: usize| {
        let a = world.actors.get(pc + i).filter(|a| a.battle.max_hp != 0)?;
        Some((a.battle_monster_id?, a.battle.split_name))
    };
    let mut letters = [None; SLOTS];
    for i in 1..SLOTS {
        let Some((id, split)) = seat(i) else {
            continue;
        };
        let Some(j) = (0..i).rev().find(|&j| seat(j).is_some_and(|s| s.0 == id)) else {
            continue;
        };
        if letters[j].is_none() {
            match split {
                SplitName::Formation => letters[j] = Some(b'A'),
                SplitName::Divided => {}
                // Cut back to the plain name's length.
                SplitName::Cloned => continue,
            }
        }
        letters[i] = Some(letters[j].map_or(b'B', |l| l + 1));
    }
    letters
}

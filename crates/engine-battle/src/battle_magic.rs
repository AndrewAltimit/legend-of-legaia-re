//! Player-driven battle Magic submenu.
//!
//! Sibling of [`crate::battle_input::BattleCommandSession`] for the **Magic**
//! command. Where the command session resolves to a physical strike, the spell
//! session lists the active caster's learned spells (MP-gated), opens a
//! [`crate::target_picker::TargetPickerSession`] matched to the spell's
//! [`crate::spells::SpellTarget`] shape, and resolves to a `(spell_id, target)`
//! the live loop casts via [`crate::spells::cast_spell`] and folds into world
//! state, then cycles the turn at `EndOfAction` (a cast is the actor's whole
//! turn - no strike fires).
//!
//! The World owns the session (not the command session) because building the
//! spell list needs the caster's learned-spell list + live MP, and resolving
//! the cast needs the live actor table. The session itself is renderer- and
//! world-agnostic: hosts drive it a frame at a time with edge-triggered input
//! and rebuild the `party` / `monsters` slot state from the live actor table.

use crate::spells::{SpellCatalog, SpellTarget};
use crate::target_picker::{
    CursorRow, PickerInput, PickerOutcome, STEP_CANCEL_HOLD_FRAMES, SlotState, TargetKind,
    TargetPickerSession,
};

/// Map a spell's [`SpellTarget`] shape onto the target-picker kind.
pub fn target_kind_for(target: SpellTarget) -> TargetKind {
    match target {
        SpellTarget::OneAlly => TargetKind::SingleAllyOrSelf,
        SpellTarget::AllAllies => TargetKind::AllAllies,
        SpellTarget::OneEnemy => TargetKind::SingleEnemy,
        SpellTarget::AllEnemies => TargetKind::AllEnemies,
        SpellTarget::SelfOnly => TargetKind::Self_,
    }
}

/// One selectable spell row in the battle Magic menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellRow {
    pub id: u8,
    pub name: String,
    pub mp_cost: u8,
    /// `true` when the caster's live MP covers `mp_cost`.
    pub affordable: bool,
}

/// Owned projection of the open battle Magic window for the windowed
/// surface both hosts draw (`legaia_engine_ui::battle_item_ui`'s spell
/// window, retail state `0x46`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BattleSpellMenuModel {
    /// `(name, affordable, ra_seru)` per row, in list order.
    pub rows: Vec<(String, bool, bool)>,
    /// Per row, the operand of the `0xCE` element-plate escape the retail
    /// name string opens with (`SpellEntry::icon`); `None` without the disc
    /// spell table. Parallel to [`Self::rows`].
    pub icons: Vec<Option<u8>>,
    /// Row under the hand.
    pub cursor: Option<usize>,
    /// The highlighted spell's info-window lines.
    pub description: Vec<String>,
    /// The highlighted spell's level and effective MP cost.
    pub level_mp: Option<(u8, u16)>,
    /// The two tabs' labels off the disc (placement records `0x64` and
    /// `0x1F`), `None` without its tables.
    pub tab_labels: Option<[String; 2]>,
}

/// Sub-phase of the battle Magic submenu.
#[derive(Debug, Clone)]
pub enum SpellPhase {
    /// Browsing the learned-spell list. `cursor` indexes
    /// [`BattleSpellSession::spells`].
    Select { cursor: u8 },
    /// A spell is chosen; picking its target.
    Targeting {
        spell_id: u8,
        picker: TargetPickerSession,
    },
    /// An all-enemies / all-allies spell is chosen and waits for its
    /// confirm: retail's `0x5E` / `0x67` (`0x801D28C0`, `0x801D2EF4`). The
    /// window's commit seats the sweep target byte (`9` / `8`) and leaves no
    /// cursor, but the surface still reads the confirm and cancel masks: the
    /// confirm commits, the cancel goes back to the list.
    SweepConfirm { spell_id: u8, row: CursorRow },
    /// Resolved: the live loop should cast `spell_id` against the target.
    Confirmed {
        spell_id: u8,
        target_row: CursorRow,
        target_slot: u8,
    },
    /// Backed out of the spell list (Circle from the top level, or no spell
    /// could resolve a target) - the live loop reopens the command menu.
    Aborted,
}

/// Per-frame, edge-triggered pad bundle for the spell session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BattleSpellInput {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    /// Confirm (Cross).
    pub cross: bool,
    /// Cancel / back (Circle).
    pub circle: bool,
    /// The Battle Command option's cross-button entry (`_DAT_800846C8 != 0`).
    /// Under the default directional entry an Up or Down with no side
    /// direction commits a target sub-cursor as the confirm mask does.
    pub cross_entry: bool,
}

/// One caster's spell-selection session, driven a frame at a time.
#[derive(Debug, Clone)]
pub struct BattleSpellSession {
    /// Actor-table index of the casting party member.
    pub actor: u8,
    /// Party-row index (0..=2) of the caster - the target picker uses it to
    /// skip-self on ally-targeting spells.
    pub party_slot: u8,
    /// The caster's learned spells resolved against the catalog, in list order.
    pub spells: Vec<SpellRow>,
    pub phase: SpellPhase,
}

/// Outcome of a resolved [`BattleSpellSession`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellResolution {
    /// The player confirmed a cast.
    Confirmed {
        spell_id: u8,
        target_row: CursorRow,
        target_slot: u8,
    },
    /// The player backed out; the live loop reopens the command menu.
    Aborted,
}

/// Rows on one page of the battle spell list: the list kernel's `visible`
/// for the magic window, which shares the item window's rect.
pub const BATTLE_SPELL_LIST_ROWS: usize = 8;

impl BattleSpellSession {
    /// The pad press that moves the list's hand one step toward row `row`
    /// under the list kernel's law - Right / Left to reach its page, then
    /// Down inside it - or `None` when the hand is on it (or the list is not
    /// up). For a scripted hand: Down alone never leaves a page.
    pub fn browse_pad_toward(&self, row: usize) -> Option<u16> {
        use legaia_engine_system::input::PadButton;
        let SpellPhase::Select { cursor } = self.phase else {
            return None;
        };
        let cursor = usize::from(cursor);
        if cursor == row || row >= self.spells.len() {
            return None;
        }
        let rows = BATTLE_SPELL_LIST_ROWS;
        let pad = match (row / rows).cmp(&(cursor / rows)) {
            std::cmp::Ordering::Greater => PadButton::Right,
            std::cmp::Ordering::Less => PadButton::Left,
            std::cmp::Ordering::Equal => PadButton::Down,
        };
        Some(pad.mask())
    }

    /// Build from the caster's learned spells. `learned` is the spell-id list;
    /// `catalog` resolves names + MP cost; `caster_mp` greys out unaffordable
    /// rows. `ability_bits` is the caster's character-record ability bitmask
    /// (the MP-saver accessory bits Half `0x20` / Quarter `0x10`): each row's
    /// displayed cost and affordability are computed against the **effective**
    /// cost the cast actually charges
    /// ([`legaia_engine_battle_vm::battle_formulas::mp_cost_after_ability_bits`]),
    /// so an MP-saver lets the caster select a spell whose raw cost exceeds
    /// their MP - matching `World::cast_spell_on_slots`. The cursor starts on
    /// row 0, greyed or not, as retail's does. Spell ids
    /// missing from the catalog are dropped.
    pub fn new(
        actor: u8,
        party_slot: u8,
        learned: &[u8],
        catalog: &SpellCatalog,
        caster_mp: u16,
        ability_bits: u32,
    ) -> Self {
        let spells: Vec<SpellRow> = learned
            .iter()
            .filter_map(|id| {
                let def = catalog.get(*id)?;
                let cost = crate::spells::caster_mp_cost(def, ability_bits);
                Some(SpellRow {
                    id: *id,
                    name: def.name.clone(),
                    mp_cost: cost.min(u8::MAX as u16) as u8,
                    affordable: caster_mp >= cost,
                })
            })
            .collect();
        // The window opens on row 0, greyed or not: the ring's Magic arm
        // runs sub-draw step 7, a type-3 record, which zeroes the list
        // kernel's selection and scroll words (`0x8007BB98` / `0x8007BB90`,
        // `0x801D4C1C..0x801D4C28`) before the window's list is built
        // (`FUN_80030104` seats the node from them).
        Self {
            actor,
            party_slot,
            spells,
            phase: SpellPhase::Select { cursor: 0 },
        }
    }

    /// The spell row currently under the select cursor, or `None` once the
    /// session has left the spell list.
    pub fn menu_spell(&self) -> Option<&SpellRow> {
        match self.phase {
            SpellPhase::Select { cursor } => self.spells.get(cursor as usize),
            _ => None,
        }
    }

    /// The active target picker, while one is open.
    pub fn picker(&self) -> Option<&TargetPickerSession> {
        match &self.phase {
            SpellPhase::Targeting { picker, .. } => Some(picker),
            _ => None,
        }
    }

    /// The resolved cast / abort, or `None` while still selecting.
    pub fn resolved(&self) -> Option<SpellResolution> {
        match &self.phase {
            SpellPhase::Confirmed {
                spell_id,
                target_row,
                target_slot,
            } => Some(SpellResolution::Confirmed {
                spell_id: *spell_id,
                target_row: *target_row,
                target_slot: *target_slot,
            }),
            SpellPhase::Aborted => Some(SpellResolution::Aborted),
            _ => None,
        }
    }

    /// Advance one frame. `party` / `monsters` describe slot occupancy + alive
    /// state for the target picker (rebuilt by the host from the live actor
    /// table each frame). A no-op once the session has resolved.
    pub fn input(
        &mut self,
        ev: BattleSpellInput,
        catalog: &SpellCatalog,
        party: [SlotState; 3],
        monsters: [SlotState; 5],
    ) {
        // Take ownership of the phase so the borrow checker lets us read
        // `self.spells` / `self.party_slot` while computing the next phase.
        match std::mem::replace(&mut self.phase, SpellPhase::Aborted) {
            SpellPhase::Select { cursor } => {
                self.phase = step_select(
                    cursor,
                    ev,
                    self.party_slot,
                    &self.spells,
                    catalog,
                    party,
                    monsters,
                );
            }
            SpellPhase::Targeting {
                spell_id,
                mut picker,
            } => {
                step_sub_cursor(&mut picker, ev, party);
                self.phase = match picker.outcome() {
                    Some(PickerOutcome::Single { slot, row }) => SpellPhase::Confirmed {
                        spell_id,
                        target_row: row,
                        target_slot: slot,
                    },
                    Some(PickerOutcome::Sweep { row }) => SpellPhase::Confirmed {
                        spell_id,
                        target_row: row,
                        target_slot: 0,
                    },
                    // Backing out of targeting reopens the spell list on
                    // row 0: the cancel runs step `0x1A` / `0x1C`, type-3
                    // records that zero the kernel's words as step 7 does.
                    Some(PickerOutcome::Cancelled) => SpellPhase::Select { cursor: 0 },
                    Some(PickerOutcome::NoCandidates) => SpellPhase::Aborted,
                    None => SpellPhase::Targeting { spell_id, picker },
                };
            }
            // The all-target surfaces: the cancel mask is tested first
            // (`beq s4,zero` / `and v0,s2,v0` on `0x800846D4` at
            // `0x801D28C0..0x801D28D4`), then the confirm, which an Up or
            // Down stands in for under the directional entry
            // (`0x801D2978..0x801D29B0`, `0x801D2F9C..0x801D2FD4`).
            SpellPhase::SweepConfirm { spell_id, row } => {
                self.phase = if ev.circle {
                    // Step `0x1A` / `0x1C`: back on row 0.
                    SpellPhase::Select { cursor: 0 }
                } else if ev.cross || vertical_commit(ev) {
                    SpellPhase::Confirmed {
                        spell_id,
                        target_row: row,
                        target_slot: 0,
                    }
                } else {
                    SpellPhase::SweepConfirm { spell_id, row }
                };
            }
            other => self.phase = other,
        }
    }
}

/// Whether an Up or Down stands in for the confirm mask on a target
/// sub-cursor: under the directional entry, with no side direction held
/// (`andi v0,s2,0x5000` / `andi v0,s2,0xa000` / `_DAT_800846C8 == 0`).
pub fn vertical_commit(ev: BattleSpellInput) -> bool {
    !ev.cross_entry && (ev.up || ev.down) && !(ev.left || ev.right)
}

/// One frame of a one-target sub-cursor, in retail's test order. The enemy
/// cursor (`0x5C`, `0x801D2590..0x801D26EC`) tests Right, then Left, each
/// stepping the ring and ending the frame only when the target moved, then
/// the confirm (or an Up / Down, [`vertical_commit`]), then the cancel,
/// which a step that moved leaves unread for [`STEP_CANCEL_HOLD_FRAMES`]. The
/// party cursor (`0x65`, `0x801D2B3C..0x801D2DB0`) tests the cancel first,
/// then Left and Right, which step the seat over the whole seated party
/// ([`TargetPickerSession::step_party_seat`]; not with a party of one), then
/// the confirm, which takes the seat as it stands.
///
/// PORT: FUN_801D0748 (states `0x5C` / `0x65`)
fn step_sub_cursor(picker: &mut TargetPickerSession, ev: BattleSpellInput, party: [SlotState; 3]) {
    let side = |left: bool, right: bool| PickerInput {
        left,
        right,
        ..PickerInput::default()
    };
    let commit = ev.cross || vertical_commit(ev);
    match picker.state() {
        crate::target_picker::PickerState::Cursor {
            row: CursorRow::Enemy,
            ..
        } => {
            picker.cancel_hold = picker.cancel_hold.saturating_sub(1);
            let at = picker.state();
            if ev.right {
                picker.input(side(false, true));
            }
            if picker.state() == at && ev.left {
                picker.input(side(true, false));
            }
            if picker.state() != at {
                picker.cancel_hold = STEP_CANCEL_HOLD_FRAMES;
            } else {
                if commit {
                    picker.input(PickerInput {
                        cross: true,
                        ..PickerInput::default()
                    });
                } else if ev.circle && picker.cancel_hold == 0 {
                    picker.input(PickerInput {
                        circle: true,
                        ..PickerInput::default()
                    });
                }
            }
        }
        crate::target_picker::PickerState::Cursor {
            row: CursorRow::Ally,
            ..
        } => {
            let seated = party.iter().filter(|s| s.present).count() as u8;
            if ev.circle {
                picker.input(PickerInput {
                    circle: true,
                    ..PickerInput::default()
                });
            } else if seated != 1 && ev.left {
                picker.step_party_seat(1, seated);
            } else if seated != 1 && ev.right {
                picker.step_party_seat(-1, seated);
            } else if commit {
                picker.commit_party_seat();
            }
        }
        crate::target_picker::PickerState::Done(_) => {}
    }
}

/// One frame of the spell-select list. Up/Down move the cursor (wrapping);
/// Cross on an affordable spell opens its target picker (immediate kinds fold
/// in-line); Circle backs out (`Aborted`). Unaffordable / unknown spells bounce
/// with no state change.
#[allow(clippy::too_many_arguments)]
fn step_select(
    cursor: u8,
    ev: BattleSpellInput,
    party_slot: u8,
    spells: &[SpellRow],
    catalog: &SpellCatalog,
    party: [SlotState; 3],
    monsters: [SlotState; 5],
) -> SpellPhase {
    let n = spells.len();
    if n == 0 {
        // Empty spell list: retail's window is a text panel, whose caption
        // arm takes the confirm or the cancel mask as a cancel (cue `0x37`,
        // list mode `3`; `FUN_80035CB8`, `0x80035CD4..0x80035D54`), so
        // either press backs out; otherwise hold the (empty) list.
        // REF: FUN_80035CB8
        if ev.circle || ev.cross {
            return SpellPhase::Aborted;
        }
        return SpellPhase::Select { cursor: 0 };
    }
    let mut cursor = (cursor as usize).min(n - 1);
    if ev.up {
        cursor = (cursor + n - 1) % n;
    } else if ev.down {
        cursor = (cursor + 1) % n;
    }
    if ev.circle {
        return SpellPhase::Aborted;
    }
    if ev.cross {
        let row = &spells[cursor];
        if row.affordable
            && let Some(def) = catalog.get(row.id)
        {
            let kind = target_kind_for(def.target);
            let picker = TargetPickerSession::new(kind, party_slot, party, monsters);
            // Immediate kinds (sweep / self / no-candidates) resolve in the
            // constructor; fold that here so we don't stall a frame.
            if let Some(outcome) = picker.outcome() {
                return match outcome {
                    // An all-target spell stands on its confirm surface
                    // (`0x5E` / `0x67`) rather than casting on the list's
                    // press: the window's commit only raises the state
                    // (`0x801D1CDC..0x801D1D04`, `0x801D1D48..0x801D1D7C`).
                    PickerOutcome::Sweep { row: r }
                        if matches!(kind, TargetKind::AllEnemies | TargetKind::AllAllies) =>
                    {
                        SpellPhase::SweepConfirm {
                            spell_id: row.id,
                            row: r,
                        }
                    }
                    PickerOutcome::Single { slot, row: r } => SpellPhase::Confirmed {
                        spell_id: row.id,
                        target_row: r,
                        target_slot: slot,
                    },
                    PickerOutcome::Sweep { row: r } => SpellPhase::Confirmed {
                        spell_id: row.id,
                        target_row: r,
                        target_slot: 0,
                    },
                    PickerOutcome::NoCandidates => SpellPhase::Aborted,
                    PickerOutcome::Cancelled => SpellPhase::Select {
                        cursor: cursor as u8,
                    },
                };
            }
            return SpellPhase::Targeting {
                spell_id: row.id,
                picker,
            };
        }
    }
    SpellPhase::Select {
        cursor: cursor as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spells::SpellCatalog;

    fn alive(present: bool) -> SlotState {
        SlotState::alive(present, true)
    }
    fn party3() -> [SlotState; 3] {
        [alive(true), alive(true), alive(true)]
    }
    fn one_monster() -> [SlotState; 5] {
        [
            alive(true),
            SlotState::default(),
            SlotState::default(),
            SlotState::default(),
            SlotState::default(),
        ]
    }
    fn press(b: &str) -> BattleSpellInput {
        BattleSpellInput {
            up: b == "U",
            down: b == "D",
            cross: b == "c",
            circle: b == "o",
            ..Default::default()
        }
    }

    #[test]
    fn affordability_follows_the_caster_mp() {
        let cat = SpellCatalog::vanilla();
        // Heal (0x10, cost 4) and Flame (0x20, cost 5). With 4 MP only Heal is
        // affordable -> cursor on row 0.
        let s = BattleSpellSession::new(0, 0, &[0x10, 0x20], &cat, 4, 0);
        assert_eq!(s.menu_spell().map(|r| r.id), Some(0x10));
        assert!(s.spells[0].affordable);
        assert!(!s.spells[1].affordable);
    }

    #[test]
    fn confirm_offensive_spell_then_target_resolves() {
        let cat = SpellCatalog::vanilla();
        // Flame (0x20) is single-enemy; with enough MP it opens a cursor on the
        // lone monster, then Cross confirms.
        let mut s = BattleSpellSession::new(0, 0, &[0x20], &cat, 50, 0);
        s.input(press("c"), &cat, party3(), one_monster());
        assert!(matches!(s.phase, SpellPhase::Targeting { .. }));
        s.input(press("c"), &cat, party3(), one_monster());
        assert_eq!(
            s.resolved(),
            Some(SpellResolution::Confirmed {
                spell_id: 0x20,
                target_row: CursorRow::Enemy,
                target_slot: 0,
            })
        );
    }

    #[test]
    fn heal_all_waits_on_its_confirm_surface() {
        let cat = SpellCatalog::vanilla();
        // Heal All (0x11) is AllAllies -> sweep, no cursor; the list's Cross
        // raises the all-allies surface (retail `0x67`) and a second Cross
        // casts.
        let mut s = BattleSpellSession::new(0, 0, &[0x11], &cat, 50, 0);
        s.input(press("c"), &cat, party3(), one_monster());
        assert!(matches!(
            s.phase,
            SpellPhase::SweepConfirm {
                spell_id: 0x11,
                row: CursorRow::Ally
            }
        ));
        assert!(s.resolved().is_none());
        s.input(press(""), &cat, party3(), one_monster());
        assert!(s.resolved().is_none());
        s.input(press("c"), &cat, party3(), one_monster());
        assert!(matches!(
            s.resolved(),
            Some(SpellResolution::Confirmed { spell_id: 0x11, .. })
        ));
    }

    /// The cancel runs step `0x1A` / `0x1C`, whose type-3 record zeroes the
    /// list kernel's selection: the list reopens on row 0.
    #[test]
    fn a_sweep_surface_cancels_back_to_row_zero() {
        let cat = SpellCatalog::vanilla();
        let mut s = BattleSpellSession::new(0, 0, &[0x10, 0x11], &cat, 50, 0);
        s.input(press("D"), &cat, party3(), one_monster());
        s.input(press("c"), &cat, party3(), one_monster());
        assert!(matches!(s.phase, SpellPhase::SweepConfirm { .. }));
        s.input(press("o"), &cat, party3(), one_monster());
        assert!(matches!(s.phase, SpellPhase::Select { cursor: 0 }));
    }

    /// Step 7 zeroes the kernel's selection before the list is built: the
    /// window opens on row 0 even when that row is greyed.
    #[test]
    fn the_list_opens_on_row_zero_greyed_or_not() {
        let cat = SpellCatalog::vanilla();
        // Flame (0x20, cost 5) then Heal (0x10, cost 4): with 4 MP row 0 is
        // greyed and the hand still rests on it.
        let s = BattleSpellSession::new(0, 0, &[0x20, 0x10], &cat, 4, 0);
        assert!(!s.spells[0].affordable);
        assert!(matches!(s.phase, SpellPhase::Select { cursor: 0 }));
    }

    #[test]
    fn circle_from_spell_list_aborts() {
        let cat = SpellCatalog::vanilla();
        let mut s = BattleSpellSession::new(0, 0, &[0x10], &cat, 50, 0);
        s.input(press("o"), &cat, party3(), one_monster());
        assert_eq!(s.resolved(), Some(SpellResolution::Aborted));
    }

    #[test]
    fn unaffordable_spell_does_not_open_target() {
        let cat = SpellCatalog::vanilla();
        // Only Mega Heal (0x12, cost 12); caster has 3 MP -> not affordable.
        let mut s = BattleSpellSession::new(0, 0, &[0x12], &cat, 3, 0);
        assert!(!s.spells[0].affordable);
        s.input(press("c"), &cat, party3(), one_monster());
        // Stayed in the list (no target picker, no resolution).
        assert!(matches!(s.phase, SpellPhase::Select { .. }));
        assert!(s.resolved().is_none());
    }

    /// An MP-saver accessory (Half bit `0x20`) halves the displayed cost and
    /// makes a spell whose RAW cost exceeds the caster's MP affordable - the
    /// same reduced cost `World::cast_spell_on_slots` charges. Without the bit
    /// the spell is unaffordable; with it, both the displayed cost and the
    /// affordability flip.
    #[test]
    fn mp_saver_ability_bit_makes_pricey_spell_affordable() {
        let cat = SpellCatalog::vanilla();
        // Mega Heal (0x12, raw cost 12); caster has 7 MP.
        let raw = BattleSpellSession::new(0, 0, &[0x12], &cat, 7, 0);
        assert_eq!(raw.spells[0].mp_cost, 12);
        assert!(!raw.spells[0].affordable, "raw 12 MP > 7 MP -> blocked");

        // Half bit 0x20: effective cost 12 - (12 >> 1) = 6, now within 7 MP.
        let half = BattleSpellSession::new(0, 0, &[0x12], &cat, 7, 0x20);
        assert_eq!(
            half.spells[0].mp_cost, 6,
            "displayed cost reflects the charge"
        );
        assert!(
            half.spells[0].affordable,
            "an MP-saver makes the spell selectable"
        );
        assert_eq!(half.menu_spell().map(|r| r.id), Some(0x12));
    }
}

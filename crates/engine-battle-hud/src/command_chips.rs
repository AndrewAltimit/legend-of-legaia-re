//! Battle command chips (party and Muscle Dome), the commit log and the combo
//! style.

use super::*;

use legaia_engine_battle_menus::battle_input::{BattleCommandChips, CommandChipPhase};

/// The chip a cluster draws **highlighted**, given the session's cursor:
/// `Some(cursor)` under the Battle Command option's cross-button value,
/// `None` under its default, the directional buttons.
///
/// Retail's highlight exists only on the cross-button entry. The menu SM's
/// pre-dispatch block runs when `_DAT_800846C8 != 0` and `ctx[+0x275] != 0`
/// (`FUN_801D0748`, `0x801D07FC..0x801D0AC0`); on a direction press it
/// stores the arm's mask in `ctx[+0x880]`, stamps that arm's text actor
/// `+0x1D = 2` and every other arm's `1` (`0x801D0850..0x801D089C`) - frame
/// styles, the gold plate run against the blue one. With the option clear
/// the block is skipped, every arm keeps its record's style `1`, and a
/// direction press commits its arm on the press. Both hosts feed this to
/// `engine-ui::battle_command_ui::BattleCommandMenuFrame::cursor`.
///
/// REF: FUN_801D0748
pub fn battle_chip_highlight(
    world: &legaia_engine_core::world::World,
    cursor: usize,
) -> Option<usize> {
    use legaia_engine_system::option_values::BattleCommandOpt;
    // The confirm's exit twin of the left chip (record `0x12`) ships frame
    // style `2` under either option.
    if crate::plaques::commit_exit(world).is_some() {
        return Some(0);
    }
    (world.toggles.battle_command == BattleCommandOpt::CrossButton).then_some(cursor)
}

/// Whether a message box is up over the fight, which hides the command
/// chrome: the plates, their labels and the submenu windows alike.
///
/// Not `World::dialogue_owns_input`: that one also counts a field record
/// parked on its own box, and a fight a script opened keeps such a record
/// waiting for the field with no box on the battle's screen.
pub fn battle_box_up(world: &legaia_engine_core::world::World) -> bool {
    world.dialog.current.is_some() || world.dialog.inline.is_some()
}

/// The chip cluster this frame draws, or `None` when no command prompt
/// owns the frame (a submenu, an arts session or a dialogue box wins).
///
/// One projector for both hosts, so the two cannot disagree about whether
/// the menu is up or what its right arm says: the ring's element chip is
/// [`battle_magic_chip`] - the member's Ra-Seru name or `-` - not a fixed
/// word.
pub fn battle_command_chips(
    world: &legaia_engine_core::world::World,
) -> Option<BattleCommandChips> {
    use legaia_engine_battle_menus::battle_input::{
        AttackMode, BattleCommand, CommandPhase, CommitChoice, RoundChoice,
    };
    use legaia_ui_formats::battle_ui_strings::BattleUiLabel;
    if world.mode == legaia_engine_mode::mode::SceneMode::MuscleDome {
        return dome_command_chips(world);
    }
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle {
        return None;
    }
    // No prompt under the battle-entry sweep ([`crate::battle_hud_phase`]).
    if world.battle.battle_entry_sweeping() {
        return None;
    }
    if battle_box_up(world) {
        return None;
    }
    if world.battle.arts_input_active()
        || world.battle.arts_menu.is_some()
        || world.battle.spell_menu.is_some()
        || world.battle.item_menu.is_some()
    {
        return None;
    }
    // The confirm's chips leaving off both edges as the round starts
    // ([`legaia_engine_battle_loop::battle_state::CommitExit`]): records
    // `0x12` (the record-`0x10` word, `Begin` or `Escape`) and `0x14`
    // (`Reselect`), seated on the confirm's own pair.
    if let Some(x) = crate::plaques::commit_exit(world) {
        let label = |disc: BattleUiLabel, fallback: &'static str| {
            let s = world.battle.ui_strings.get(disc).filter(|s| !s.is_empty());
            (s.unwrap_or(fallback).to_string(), true)
        };
        let left = if x.escape {
            label(BattleUiLabel::CommitEscape, "Escape")
        } else {
            label(BattleUiLabel::CommitBegin, CommitChoice::Begin.label())
        };
        return Some(BattleCommandChips {
            chips: vec![
                left,
                label(BattleUiLabel::Reselect, CommitChoice::Reselect.label()),
            ],
            cursor: 0,
            phase: CommandChipPhase::CommitConfirm,
        });
    }
    let cmd = world.battle.command.as_ref()?;
    let no_escape = world.battle.no_escape;
    let chip = |label: &str, enabled: bool| (label.to_string(), enabled);
    // A chip's word is the disc's (`BattleUiStrings`): the records point at
    // SCUS and overlay labels, which a PAL disc or a language pack carries in
    // its own language. The port's English word stands in without a disc.
    let word = |label: Option<BattleUiLabel>, fallback: &str| -> String {
        label.map_or_else(|| fallback.to_string(), |l| battle_word(world, l, fallback))
    };
    match cmd.phase {
        // Both round-prompt chips always carry their word. The records are
        // static SCUS labels (`0x8007B688` / `0x8007B684`) and the flow SM
        // `FUN_801D0748` never reads the no-escape byte `ctx[+0x287]` - its
        // only readers are the escape roll, the monster flee roll and the
        // action SM - so a boss fight's prompt reads `Begin | Run` exactly
        // as a random encounter's does (the Gaza fight's capture, whose
        // `ctx[+0x287]` is `4`). The refusal is the roll's, not the chip's.
        CommandPhase::RoundPrompt { cursor } => Some(BattleCommandChips {
            chips: RoundChoice::PROMPT
                .iter()
                .map(|c| {
                    let disc = match c {
                        RoundChoice::Begin => BattleUiLabel::Begin,
                        RoundChoice::Run => BattleUiLabel::Run,
                    };
                    (word(Some(disc), c.label()), true)
                })
                .collect(),
            cursor: cursor as usize,
            phase: CommandChipPhase::RoundPrompt,
        }),
        CommandPhase::Menu { cursor } => Some(BattleCommandChips {
            chips: BattleCommand::MENU
                .iter()
                .map(|c| match c {
                    BattleCommand::Magic => battle_magic_chip(world, cmd.party_slot),
                    _ => (ring_word(world, *c), c.available(no_escape)),
                })
                .collect(),
            cursor: cursor as usize,
            phase: CommandChipPhase::CommandRing,
        }),
        CommandPhase::AttackMode { cursor } => Some(BattleCommandChips {
            chips: AttackMode::PROMPT
                .iter()
                .map(|m| (attack_mode_word(world, *m), true))
                .collect(),
            cursor: cursor as usize,
            phase: CommandChipPhase::AttackMode,
        }),
        // The left chip's word is the one the round prompt's `Begin` arm
        // stamped into record `0x10` from the overlay pool (`0x801D1060`);
        // the right chip's is record `0x13`'s SCUS pointer. Both off the disc.
        CommandPhase::CommitConfirm { cursor } => Some(BattleCommandChips {
            chips: CommitChoice::PROMPT
                .iter()
                .map(|c| {
                    let disc = match c {
                        CommitChoice::Begin => BattleUiLabel::CommitBegin,
                        CommitChoice::Reselect => BattleUiLabel::Reselect,
                    };
                    let label = world
                        .battle
                        .ui_strings
                        .get(disc)
                        .filter(|s| !s.is_empty())
                        .unwrap_or(c.label());
                    chip(label, true)
                })
                .collect(),
            cursor: cursor as usize,
            phase: CommandChipPhase::CommitConfirm,
        }),
        // The flee confirm's left chip is the same record `0x10`, whose word
        // the round prompt's `Run` arm stamps with the pool's `Escape`
        // (`0x801D10D8`); the seats are the commit confirm's.
        CommandPhase::RunConfirm { cursor } => {
            let label = |disc: BattleUiLabel, fallback: &'static str| {
                let s = world.battle.ui_strings.get(disc).filter(|s| !s.is_empty());
                chip(s.unwrap_or(fallback), true)
            };
            Some(BattleCommandChips {
                chips: vec![
                    label(BattleUiLabel::CommitEscape, "Escape"),
                    label(BattleUiLabel::Reselect, CommitChoice::Reselect.label()),
                ],
                cursor: cursor as usize,
                phase: CommandChipPhase::CommitConfirm,
            })
        }
        _ => None,
    }
}

/// The Muscle Dome leg's command cluster, through the same projection the
/// battle's takes: the dome's command flow runs the battle's own command
/// session (`muscle_dome::DomeMenu`), and the labels come off the same
/// sources - the ring's right arm is the lead's Ra-Seru name (or `-` for a
/// fighter carrying none, `FUN_801D8DE8` record `0xA`), and the confirm pair
/// is the disc's `Begin` / `Reselect`.
pub(super) fn dome_command_chips(
    world: &legaia_engine_core::world::World,
) -> Option<BattleCommandChips> {
    use legaia_engine_battle_menus::battle_input::{BattleCommand, CommitChoice};
    use legaia_ui_formats::battle_ui_strings::BattleUiLabel;
    let s = world.minigames.muscle_dome.as_ref()?;
    if battle_box_up(world) {
        return None;
    }
    let char_id = world.party_roster_slot(0) as u8 + 1;
    let idx = if s.ring(0).has_raseru && (1..=3).contains(&char_id) {
        char_id
    } else {
        4
    };
    let raseru = world
        .battle
        .ui_strings
        .raseru_label(idx)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            if idx == 4 {
                "-".to_string()
            } else {
                BattleCommand::Magic.label().to_string()
            }
        });
    let label = |which: BattleUiLabel, fallback: CommitChoice| {
        world
            .battle
            .ui_strings
            .get(which)
            .filter(|l| !l.is_empty())
            .unwrap_or(fallback.label())
            .to_string()
    };
    let begin = label(BattleUiLabel::CommitBegin, CommitChoice::Begin);
    let reselect = label(BattleUiLabel::Reselect, CommitChoice::Reselect);
    s.command_chips(&raseru, [&begin, &reselect])
}

use legaia_engine_battle_vm::battle_commit_log::{CommitLogRow, CommitLogTarget};

/// The commit-log rows retail shows this frame, row 0 first.
///
/// Retail keeps the log up on the ring through the whole command phase and
/// **launches** it - slides it one display width off the left edge - when the
/// member leaves the ring for a sub-screen, sliding it back when they return
/// (`legaia_engine_battle_vm::battle_commit_log::LogLaunch`, carried per row as
/// `slide_x`). The round's Begin is not a launch: the log leaves with the
/// command phase. A row belongs to each member the command
/// cursor has already walked past: every member ahead of the one entering a
/// command, and every committed member once the `Begin | Reselect` screen
/// (`0x6E`) is up. A member the `Reselect` step lands back on has its row
/// taken down (case `0x21` parks it at `x = 328`), which the "ahead of the
/// member entering" rule reproduces.
///
/// Every row's sources are read off the commit arms (`FUN_801D388C` cases
/// `0xE` / `0x20` Attack, `0x11` / `0x23` Spirit, `0x15` / `0x22` Magic and
/// Item); an Art commits through the ring's `Attack` chip. A Magic or Item
/// row logs the spell or item name the target sub-cursor staged into record
/// `0x3B` ([`log::RECORD_COMMIT_NAME`]) and the target plaque, which an
/// all-target cursor swaps for the `All` labels (`0x801D4404..0x801D4438`).
pub fn battle_commit_log(world: &legaia_engine_core::world::World) -> Vec<CommitLogRow> {
    use legaia_engine_battle::target_picker::CursorRow;
    use legaia_engine_battle_loop::round_flow::{PendingPartyAction, RoundPhase};
    use legaia_engine_battle_menus::battle_input::CommandPhase;
    use legaia_engine_battle_vm::battle_commit_log as log;
    use legaia_ui_formats::battle_ui_strings::BattleUiLabel;
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle
        || world.battle.round_flow.phase != RoundPhase::Command
    {
        return Vec::new();
    }
    // An outbound launch that has landed has the log off the left edge.
    // The confirm's exit sends the log one display width left on mode `1`
    // (records `0x2B..` of step `0x24`, seat B to seat A), every committed
    // member's row with it.
    let exit = crate::plaques::commit_exit(world);
    let slide_x = match exit.map(|x| x.glide).or(world.battle.commit_log_launch) {
        Some(l) if l.gone() => return Vec::new(),
        Some(l) => l.x_offset(),
        None => 0,
    };
    let pc = party_count(world) as u8;
    let confirm = exit.is_some()
        || world
            .battle
            .command
            .as_ref()
            .is_some_and(|c| matches!(c.phase, CommandPhase::CommitConfirm { .. }));
    let entering = world.battle_ctx.active_actor;
    let label = |disc: BattleUiLabel, fallback: &str| -> String {
        world
            .battle
            .ui_strings
            .get(disc)
            .filter(|s| !s.is_empty())
            .unwrap_or(fallback)
            .to_string()
    };
    let slot_target = |row: CursorRow, slot: u8| -> CommitLogTarget {
        let abs = match row {
            CursorRow::Enemy => pc.saturating_add(slot),
            CursorRow::Ally => slot,
        };
        CommitLogTarget::Single(actor_name(world, abs))
    };
    let mut rows = Vec::new();
    for slot in 0..pc {
        if !confirm && slot >= entering {
            break;
        }
        let Some(Some(action)) = world.battle.round_flow.pending.get(usize::from(slot)) else {
            continue;
        };
        let (command, command_record, target) = match action {
            PendingPartyAction::Attack { target } => (
                label(BattleUiLabel::Attack, "Attack"),
                log::RECORD_CHIP_ATTACK,
                CommitLogTarget::Single(actor_name(world, *target)),
            ),
            PendingPartyAction::Art {
                target_row,
                target_slot,
                ..
            } => (
                label(BattleUiLabel::Attack, "Attack"),
                log::RECORD_CHIP_ATTACK,
                slot_target(*target_row, *target_slot),
            ),
            PendingPartyAction::Spell {
                spell_id,
                target_row,
                target_slot,
            } => {
                use legaia_engine_battle::spells::SpellTarget;
                let target = match world.tables.spell_catalog.get(*spell_id).map(|d| d.target) {
                    Some(SpellTarget::AllEnemies) => CommitLogTarget::AllEnemies,
                    Some(SpellTarget::AllAllies) => CommitLogTarget::AllAllies,
                    _ => slot_target(*target_row, *target_slot),
                };
                (
                    crate::chrome::spell_tab_label(world, *spell_id).unwrap_or_default(),
                    log::RECORD_COMMIT_NAME,
                    target,
                )
            }
            PendingPartyAction::Item {
                item_id,
                used_slots,
            } => {
                let catalog = &world.tables.item_catalog;
                let target = if catalog.is_all_party(*item_id) {
                    if catalog.is_enemy_side(*item_id) {
                        CommitLogTarget::AllEnemies
                    } else {
                        CommitLogTarget::AllAllies
                    }
                } else {
                    match used_slots.first() {
                        Some(&abs) => CommitLogTarget::Single(actor_name(world, abs)),
                        None => CommitLogTarget::None,
                    }
                };
                let name = world
                    .item_display_name(*item_id)
                    .or_else(|| catalog.get(*item_id).map(|e| e.name.to_string()))
                    .unwrap_or_default();
                (name, log::RECORD_COMMIT_NAME, target)
            }
            PendingPartyAction::Spirit => (
                label(BattleUiLabel::Spirit, "Spirit"),
                log::RECORD_CHIP_SPIRIT,
                CommitLogTarget::None,
            ),
            // `Run` begins the round at once and `StandBy` is no command:
            // neither reaches a logged commit.
            PendingPartyAction::Run | PendingPartyAction::StandBy => continue,
        };
        // A single monster target's column is the target-select record's
        // string, the display name escape and all (`FUN_801D5718`).
        let target_abs = match action {
            PendingPartyAction::Attack { target } => Some(*target),
            PendingPartyAction::Item { used_slots, .. }
                if matches!(target, CommitLogTarget::Single(_)) =>
            {
                used_slots.first().copied()
            }
            PendingPartyAction::Art {
                target_row,
                target_slot,
                ..
            }
            | PendingPartyAction::Spell {
                target_row,
                target_slot,
                ..
            } if matches!(target, CommitLogTarget::Single(_)) => Some(match target_row {
                CursorRow::Enemy => pc.saturating_add(*target_slot),
                CursorRow::Ally => *target_slot,
            }),
            _ => None,
        };
        let target_badge = target_abs
            .filter(|&abs| abs >= pc)
            .and_then(|abs| crate::plaques::monster_element_badge(world, abs));
        let side_label = match target {
            CommitLogTarget::AllEnemies => world.battle.ui_strings.whole_side(true),
            CommitLogTarget::AllAllies => world.battle.ui_strings.whole_side(false),
            _ => None,
        }
        .map(|l| (l.text.clone(), l.width as u16));
        rows.push(CommitLogRow {
            name: party_member_name(world, slot),
            command,
            command_record,
            target,
            side_label,
            target_badge,
            slide_x,
            slide_y: [0; 3],
        });
    }
    // The Begin confirm's exit glides each element toward its own seat A,
    // which is off the rest row for the latest row and, with two rows, the
    // first (`log::commit_exit_seats`); the rows' `y` does not hang on the
    // widths.
    if let Some(glide) = exit.map(|x| x.glide) {
        let commits: Vec<log::LogCommit> = rows.iter().map(|r| r.commit(|_| 0)).collect();
        let layout = log::commit_log_layout(&commits);
        for ((row, rest), seats) in rows
            .iter_mut()
            .zip(&layout)
            .zip(log::commit_exit_seats(&layout))
        {
            for k in 0..3 {
                row.slide_y[k] = glide.covered(seats[k].1 - rest[k].y);
            }
        }
    }
    rows
}

/// The combo cluster style the action in flight draws its hits in, or
/// `None` outside an action: a physical / arts chain counts `HIT` +
/// `TOTAL` (`player_steal_skeleton_banner`), a cast, item or spirit action
/// shows `DAMAGE` (`battle_gimard_tail_fire_a`). Capture-graded: the two
/// styles are read off those frames' display lists, not off a dispatch.
///
/// A cast or item aimed party-wide (`+0x1DD == 8`) opens none. The cluster
/// opens on the readout flag `DAT_8007B64C`, and the finisher `FUN_801DDB30`
/// raises it - and adds the hit to the damage word `_DAT_8007BD14` the
/// `0x51` close re-opens it on - only for a slot target (`sltiu v0,v1,7` at
/// `0x801DE370`) or the every-enemy code `9` from a party or creature
/// attacker (`0x801DE3B8..0x801DE428`); the party-wide code falls past both.
/// A monster's party sweep (Neo Star Slash, Doomsday) lands its hits with
/// no cluster.
pub fn battle_combo_style(world: &legaia_engine_core::world::World) -> Option<ComboStyle> {
    use legaia_engine_battle_vm::battle_action::ActionCategory;
    // The dome's play-out tally rides the status rows, not the battle
    // popup stream this cluster counts.
    if battle_hud_phase(world) != BattleHudPhase::Action
        || world.mode == legaia_engine_mode::mode::SceneMode::MuscleDome
        // A counterattack's strikes run under the monster's seeded HUD,
        // which opened no cluster ([`legaia_engine_battle_loop::battle_state::BattleState::counter_hud`]).
        || world.battle.counter_hud.is_some()
    {
        return None;
    }
    let a = world.battle_ctx.active_actor;
    let actor = world.actors.get(a as usize)?;
    let cat = actor.battle.action_category;
    // A lone survivor's cast keeps the seed's code for this as well: the
    // recording of Caruban's Fire Breath on a solo Vahn holds the panels through
    // both hits and raises no readout, with `+0x1DD` rewritten to his slot.
    let party_wide = actor.battle.seed_party_wide
        || actor.battle.active_target
            == legaia_engine_battle_vm::battle_cue_group::TARGET_PARTY_WIDE;
    if party_wide
        && (cat == ActionCategory::Magic.as_byte() || cat == ActionCategory::Item.as_byte())
    {
        return None;
    }
    // The Point Card throws its numeral itself (`FUN_801F44A0` from the
    // applier's class-`0x0E` arm) and never reaches the finisher, so its
    // strike opens no readout either.
    if cat == ActionCategory::Item.as_byte()
        && actor.battle.params[0] == legaia_engine_battle_vm::battle_action::POINT_CARD_ID
    {
        return None;
    }
    if cat == ActionCategory::Attack.as_byte() || cat == ActionCategory::TacticalArts.as_byte() {
        Some(ComboStyle::HitTotal)
    } else if cat == ActionCategory::Magic.as_byte()
        || cat == ActionCategory::Item.as_byte()
        || cat == ActionCategory::Spirit.as_byte()
    {
        Some(ComboStyle::Damage)
    } else {
        None
    }
}

/// A chip cluster on its way off the screen: the chips (`cursor` the chip
/// on the gold plate, `usize::MAX` for none), each chip's offset from its
/// seat this frame, and the chips the step does not re-raise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeavingCommandChips {
    pub chips: BattleCommandChips,
    pub offsets: [(i32, i32); 4],
    /// How far each chip's off-stage seat stands from its seat
    /// ([`crate::ChipSlide::off`]).
    pub off: [i32; 4],
    pub hidden: [bool; 4],
}

/// The cluster a sub-draw step sends off the screen while the next surface
/// comes up, or `None`.
///
/// A step that leaves a cluster's surface hard-resets the handle list and
/// re-raises the arms it sends off on their rest seat, gliding them to the
/// off-screen one: the ring's arms off the right edge as a window, the arts
/// entry, the attack-mode prompt or the target cursor opens (steps 5, 7, 9,
/// `0x2A`, `0x30`, and step 2 back to the round prompt), `Auto` / `Command`
/// as the prompt hands on (`0x2B`, `0x2C`, `0x2D`), and the confirm chips'
/// exit twins (records `0x11` / `0x15`) as the flee or commit confirm hands
/// back (steps 4, `0x21`, `0x28`). The arm the player chose is not among
/// them - its own record carries it onto the breadcrumb trail - nor is any
/// arm the step leaves out, which the reset took.
///
/// The round prompt's pair leaves by halves: `Run` off the right edge as the
/// ring opens (record 5, step 1) and `Begin` off the left as the flee confirm
/// does (record 2, step 3), each on its blue plate while the other walks up
/// to the tab seat.
///
/// REF: FUN_801D388C, FUN_801D8DE8
pub fn battle_leaving_command_chips(
    world: &legaia_engine_core::world::World,
) -> Option<LeavingCommandChips> {
    use legaia_engine_battle_menus::battle_input::{AttackMode, BattleCommand, CommitChoice};
    use legaia_ui_formats::battle_ui_strings::BattleUiLabel;
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle || battle_box_up(world) {
        return None;
    }
    if let Some(chips) = round_prompt_leaving(world) {
        return Some(chips);
    }
    let (step, _, _) = world.battle.surface_glide()?;
    // Each chip's records, the gold-plate twin second: the step re-raises
    // the arm the player pressed as its twin.
    type Leaving = ([(i32, i32); 4], [i32; 4], [bool; 4], Option<usize>);
    let leaving = |records: [&[u8]; 4]| -> Option<Leaving> {
        let mut offsets = [(0, 0); 4];
        let mut off = [0; 4];
        let mut hidden = [true; 4];
        let mut gold = None;
        for (i, recs) in records.into_iter().enumerate() {
            for (k, &r) in recs.iter().enumerate() {
                if crate::surface_record_leaving(world, r)
                    && let Some(o) = crate::surface_record_offset(world, r)
                {
                    offsets[i] = o;
                    off[i] = crate::surface_record_off_seat(world, r).map_or(0, |o| o.0);
                    hidden[i] = false;
                    if k == 1 {
                        gold = Some(i);
                    }
                }
            }
        }
        hidden
            .contains(&false)
            .then_some((offsets, off, hidden, gold))
    };
    let drawn = battle_command_chips(world).map(|c| c.phase);
    let label = |disc: BattleUiLabel, fallback: &'static str| {
        let s = world.battle.ui_strings.get(disc).filter(|s| !s.is_empty());
        (s.unwrap_or(fallback).to_string(), true)
    };
    // The ring's arms, Item / Attack / magic / Spirit (records 8 / 9 / `0xA`
    // / `0xB`).
    if drawn != Some(CommandChipPhase::CommandRing)
        && let Some((offsets, off, hidden, _)) = leaving([&[0x08], &[0x09], &[0x0A], &[0x0B]])
    {
        let no_escape = world.battle.no_escape;
        let slot = command_entry_actor(world)?;
        return Some(LeavingCommandChips {
            chips: BattleCommandChips {
                chips: BattleCommand::MENU
                    .iter()
                    .map(|c| match c {
                        BattleCommand::Magic => battle_magic_chip(world, slot),
                        _ => (ring_word(world, *c), c.available(no_escape)),
                    })
                    .collect(),
                cursor: usize::MAX,
                phase: CommandChipPhase::CommandRing,
            },
            offsets,
            off,
            hidden,
        });
    }
    // `Auto` / `Command` (records `0x55` / `0x54`; the pressed one leaves
    // as its gold twin, `0x57` / `0x56`, frame style `2`).
    if drawn != Some(CommandChipPhase::AttackMode)
        && let Some((offsets, off, hidden, gold)) =
            leaving([&[0x55, 0x57], &[0x54, 0x56], &[], &[]])
    {
        return Some(LeavingCommandChips {
            chips: BattleCommandChips {
                chips: AttackMode::PROMPT
                    .iter()
                    .map(|m| (attack_mode_word(world, *m), true))
                    .collect(),
                cursor: gold.unwrap_or(usize::MAX),
                phase: CommandChipPhase::AttackMode,
            },
            offsets,
            off,
            hidden,
        });
    }
    // The confirm's exit twins (records `0x11` / `0x15`): `Escape` back from
    // the flee confirm (step 4), `Begin` back from the commit confirm.
    if let Some((offsets, off, hidden, _)) = leaving([&[0x11], &[0x15], &[], &[]]) {
        let left = if step == 4 {
            label(BattleUiLabel::CommitEscape, "Escape")
        } else {
            label(BattleUiLabel::CommitBegin, CommitChoice::Begin.label())
        };
        return Some(LeavingCommandChips {
            chips: BattleCommandChips {
                chips: vec![
                    left,
                    label(BattleUiLabel::Reselect, CommitChoice::Reselect.label()),
                ],
                cursor: usize::MAX,
                phase: CommandChipPhase::CommitConfirm,
            },
            offsets,
            off,
            hidden,
        });
    }
    None
}

/// The round prompt's chip the ring (step 1) or the flee confirm (step 3)
/// sends off the screen as it opens.
fn round_prompt_leaving(world: &legaia_engine_core::world::World) -> Option<LeavingCommandChips> {
    use legaia_engine_battle_menus::battle_input::RoundChoice;
    use legaia_ui_formats::battle_ui_strings::BattleUiLabel;
    let (chip, record, glide) = match crate::plaques::ring_open_glide(world) {
        Some(g) => (1, 0x05, g),
        None => (0, 0x02, crate::plaques::run_confirm_glide(world)?),
    };
    let (a, b) = legaia_engine_battle::battle_hud_state::placement_seats(record)?;
    let mut out = LeavingCommandChips {
        chips: BattleCommandChips {
            chips: RoundChoice::PROMPT
                .iter()
                .map(|c| {
                    let disc = match c {
                        RoundChoice::Begin => BattleUiLabel::Begin,
                        RoundChoice::Run => BattleUiLabel::Run,
                    };
                    (battle_word(world, disc, c.label()), true)
                })
                .collect(),
            cursor: usize::MAX,
            phase: CommandChipPhase::RoundPrompt,
        },
        offsets: [(0, 0); 4],
        off: [0; 4],
        hidden: [true; 4],
    };
    out.offsets[chip].0 = crate::plaques::exit_offset(glide, a.0, b.0);
    out.off[chip] = b.0 - a.0;
    out.hidden[chip] = false;
    Some(out)
}

/// The disc's word for a battle label, or `fallback` (the port's English
/// word) when the disc's strings are not installed or carry none.
pub fn battle_word(
    world: &legaia_engine_core::world::World,
    label: legaia_ui_formats::battle_ui_strings::BattleUiLabel,
    fallback: &str,
) -> String {
    world
        .battle
        .ui_strings
        .get(label)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

/// A ring chip's word: the disc's label for the arms that have one.
fn ring_word(
    world: &legaia_engine_core::world::World,
    command: legaia_engine_battle_menus::battle_input::BattleCommand,
) -> String {
    use legaia_engine_battle_menus::battle_input::BattleCommand;
    use legaia_ui_formats::battle_ui_strings::BattleUiLabel;
    let disc = match command {
        BattleCommand::Attack => BattleUiLabel::Attack,
        BattleCommand::Item => BattleUiLabel::Item,
        BattleCommand::Spirit => BattleUiLabel::Spirit,
        BattleCommand::Run => BattleUiLabel::Run,
        _ => return command.label().to_string(),
    };
    battle_word(world, disc, command.label())
}

/// An attack-mode chip's word (`Auto` / `Command`), off the disc.
fn attack_mode_word(
    world: &legaia_engine_core::world::World,
    mode: legaia_engine_battle_menus::battle_input::AttackMode,
) -> String {
    use legaia_engine_battle_menus::battle_input::AttackMode;
    use legaia_ui_formats::battle_ui_strings::BattleUiLabel;
    let disc = match mode {
        AttackMode::Auto => BattleUiLabel::Auto,
        AttackMode::Command => BattleUiLabel::Command,
    };
    battle_word(world, disc, mode.label())
}

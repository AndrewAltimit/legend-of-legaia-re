//! The dome's **command flow** - the battle's own selection screens, run
//! over a [`MuscleDomeSession`].
//!
//! A dome round is an ordinary battle round (`FUN_801D0748`, the battle
//! overlay's round driver), so its selection is the battle's, screen for
//! screen: the command ring (`ctx+6 = 0x28`), the `Auto | Command` prompt
//! (`0x78`), the direction entry (`0x50`) and its review (`0x5A`), the
//! Ra-Seru list (`0x46`) and the `Begin | Reselect` confirm (`0x6E`). The
//! port already models every one of those for the regular battle:
//! [`BattleCommandSession`] runs the ring, the attack-mode prompt and the
//! commit confirm, and [`ArtsCommandInputSession`] the entry and its review.
//! [`DomeMenu`] holds whichever of them owns the pad, so a dome selection is
//! driven by the same step functions a battle selection is - and the HUD
//! projects it through the same chip clusters and arts-input chrome
//! (`legaia_engine_battle_hud::battle_command_chips`,
//! `legaia_engine_core::world::World::arts_input_view`).
//!
//! What the session itself still owns is the dome bookkeeping those screens
//! write into: the fighter's queue / budget / spent triple
//! (`actor+0x1DF`, `ctx+0x6DC`, `ctx+0x6D8`), which the entry session is
//! mirrored into after every press, the cast the Ra-Seru list commits, and
//! the Auto state - the saved command strings the entry opens over and the
//! review writes back, and the flag the round's rebuild reads (`auto.rs`).
//!
//! Disclosed host models, each where the port has nothing to run:
//!
//! * **Item** refuses. The ring's Item arm opens the battle item window; the
//!   dome session carries no bag, so the press is refused like a forbidden
//!   chip (every dome course's special word forbids items anyway).
//! * **Spirit** commits an empty string: the session has no guard stance or
//!   Spirit charge to apply, so the fighter simply does not swing.

use super::*;
use crate::battle_input::{
    BattleCommand, BattleCommandInput, BattleCommandSession, CommandPhase, Resolution,
};
use legaia_engine_battle::arts_command_input::{
    ARTS_LIST_ROWS_PER_PAGE, ArtsCommandInputSession, ArtsCommandPad, ArtsInputResolution,
};
use legaia_engine_battle::target_picker::SlotState;

/// Which selection screen owns the dome fighter's pad.
#[derive(Debug, Clone)]
pub enum DomeMenu {
    /// The command ring (`0x28`), the `Auto | Command` prompt (`0x78`) or
    /// the `Begin | Reselect` confirm (`0x6E`) - the battle's own session.
    Command(BattleCommandSession),
    /// The direction entry (`0x50`) and its review (`0x5A`) - the battle's
    /// own arts-entry session.
    Input(ArtsCommandInputSession),
    /// The Ra-Seru list (`0x46`), over [`MuscleDomeSession::spell_rows`].
    Magic,
}

impl Default for DomeMenu {
    /// Every turn opens on the round prompt: the round driver's turn-top arm
    /// `0x14` is the only writer of `0x1E` and stores it unconditionally
    /// (`0x801D0ED4`), and the dome round is that driver.
    fn default() -> Self {
        DomeMenu::Command(BattleCommandSession::new_round_open(0, 0, false))
    }
}

/// What one frame of the command flow did - the cue a host plays for it.
///
/// The dome's command flow is the battle's own `FUN_801D0748`, so each event
/// is one of its cue sites: `FUN_8004FCC8(0x21)` for [`Self::Confirm`],
/// [`Self::Fight`] and [`Self::Run`], `0x22` for [`Self::Cursor`], `0x23` for
/// [`Self::Refused`] and [`Self::Back`]; the Ra-Seru list is a kind-4 list
/// window whose kernel `FUN_80032A44` writes its own words
/// ([`Self::ListStep`], [`Self::Buzz`], [`Self::ListCancel`]). The press table
/// is `docs/subsystems/audio/sfx-battle-blips.md`, "Every press, surface by surface".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomeMenuEvent {
    /// Nothing changed, or a change retail sounds nothing for (the Triangle
    /// arts list).
    Idle,
    /// A cursor moved without committing anything.
    Cursor,
    /// Something was taken: a direction, a pick, a commit.
    Confirm,
    /// The press was refused (a forbidden chip, a rotted limb).
    Refused,
    /// A cancel that steps back a surface: the ring to the round prompt,
    /// the entry's last arrow, the review to its prompt, `Reselect`.
    Back,
    /// A step in the Ra-Seru list: the kernel queues it on every Up / Down.
    ListStep,
    /// A confirm on a greyed Ra-Seru row.
    Buzz,
    /// A cancel out of the Ra-Seru list.
    ListCancel,
    /// `Begin` was taken: both fighters' selections are closed and the turn
    /// is ready to resolve.
    Fight,
    /// `Run` was taken on the round prompt: the fighter flees the leg, which
    /// gives the contest up (the host reports the leg as ran).
    Run,
}

/// The ring seat of a [`DomeRingChip`] in [`BattleCommand::MENU`] order.
fn ring_cursor(chip: DomeRingChip) -> u8 {
    match chip {
        DomeRingChip::Item => 0,
        DomeRingChip::Attack => 1,
        DomeRingChip::RaSeru => 2,
        DomeRingChip::Spirit => 3,
    }
}

fn ring_at(cursor: u8) -> BattleCommandSession {
    let mut s = BattleCommandSession::new(0, 0);
    s.phase = CommandPhase::Menu { cursor };
    s
}

fn command_cursor(phase: &CommandPhase) -> Option<u8> {
    match phase {
        CommandPhase::RoundPrompt { cursor }
        | CommandPhase::Menu { cursor }
        | CommandPhase::AttackMode { cursor }
        | CommandPhase::RunConfirm { cursor }
        | CommandPhase::CommitConfirm { cursor } => Some(*cursor),
        _ => None,
    }
}

impl MuscleDomeSession {
    /// The screen that owns the player's pad.
    pub fn menu(&self) -> &DomeMenu {
        &self.menu
    }

    /// The slot occupancy the battle's target picker reads: the fighter
    /// alone on the party row, the opponent alone on the monster row.
    fn picker_rows(&self) -> ([SlotState; 3], [SlotState; 5]) {
        let empty = SlotState::alive(false, false);
        (
            [SlotState::alive(true, self.f[0].hp > 0), empty, empty],
            [
                SlotState::alive(true, self.f[1].hp > 0),
                empty,
                empty,
                empty,
                empty,
            ],
        )
    }

    /// The four per-direction entry costs in the entry session's order
    /// (Left, Right, Down, Up = command ids `0xC..=0xF`), off the fighter's
    /// dealt hand.
    fn entry_costs(&self) -> [u16; 4] {
        let mut costs = [legaia_engine_battle::arts_command_input::FAVORED_COST; 4];
        for card in &self.f[0].hand {
            if let Some(cmd) = dome_command_of_action_byte(card.command_id) {
                costs[usize::from(cmd.as_byte() - 1)] = card.cost;
            }
        }
        costs
    }

    /// Pages of the entry screen's Triangle arts list, five rows a page:
    /// the fighter's learned arts when the host named them
    /// ([`Self::set_arts_list_owner`]), else its art catalog.
    pub fn arts_list_pages(&self) -> u8 {
        let rows = match self.list_owner {
            Some((_, learned)) => usize::from(learned),
            None => self.art_catalog[0].len(),
        };
        rows.div_ceil(ARTS_LIST_ROWS_PER_PAGE).min(u8::MAX as usize) as u8
    }

    /// Open the direction entry over the fighter's live budget, preseeded
    /// with the saved command string the opening `FUN_801DA34C` loads
    /// (`0x801D1734`): its pennants stand on the bar until the first press,
    /// and a bare confirm replays it.
    fn open_entry(&self) -> ArtsCommandInputSession {
        let entry = ArtsCommandInputSession::new(
            0,
            0,
            self.f[0].budget,
            self.entry_costs(),
            self.arts_list_pages(),
        )
        .with_preseed(self.auto_preseed());
        match self.list_owner {
            Some((_, learned)) => entry.with_list_rows(learned),
            None => entry,
        }
    }

    /// Mirror the entry session's buffer into the fighter's queue / budget /
    /// spent triple - the retail state both screens write
    /// (`actor+0x1DF`, `ctx+0x6DC`, `ctx+0x6D8`).
    fn sync_entry(&mut self) {
        let DomeMenu::Input(entry) = &self.menu else {
            return;
        };
        let string: &[u8] = entry.committed_string();
        let queue: Vec<u8> = string
            .iter()
            .take(QUEUE_CAP)
            .map(|b| b + HAND_COMMAND_BASE)
            .collect();
        let spent: u16 = if entry.replay {
            entry.preseed_spent.iter().sum()
        } else {
            entry.spent.iter().sum()
        };
        let f = &mut self.f[0];
        f.queue = queue;
        f.spent = spent;
        f.budget = f.budget_pool.saturating_sub(spent);
    }

    /// `Auto` on the attack-mode prompt: the flow goes straight to the queue
    /// review (`0x78 -> 0x5A`, flag `1` at `0x801D17D0`) over the string the
    /// Attack confirm loaded - the review's pennants are the saved string's,
    /// and its confirm commits that string as a replay does.
    fn open_auto_review(&mut self) {
        let f = &mut self.f[0];
        f.queue.clear();
        f.budget = f.budget_pool;
        f.spent = 0;
        self.auto.flag = true;
        // The gauge build cuts the loaded string at the first command a full
        // pool cannot pay (`ArtsCommandInputSession::with_preseed`).
        let mut entry = self.open_entry();
        entry.replay = true;
        entry.phase = legaia_engine_battle::arts_command_input::ArtsInputPhase::Review;
        self.menu = DomeMenu::Input(entry);
        self.sync_entry();
    }

    /// The `Begin | Reselect` confirm, raised after the fighter's commit.
    fn raise_commit_confirm(&mut self) {
        self.menu = DomeMenu::Command(BattleCommandSession::new_commit_confirm(0, 0));
    }

    /// One frame of edge-triggered pad through the command flow - the one
    /// selection surface every dome host drives.
    ///
    /// Retail runs these screens in `FUN_801D0748`'s phases `0x28` / `0x78`
    /// / `0x50` / `0x5A` / `0x46` / `0x6E`; the step rules are the battle
    /// sessions' ([`BattleCommandSession::input`],
    /// [`ArtsCommandInputSession::input`]), so the dome cannot grow an input
    /// rule the battle does not have.
    ///
    /// REF: FUN_801d0748 (the command flow; the per-screen step functions
    /// carry the port tags)
    pub fn select_input(&mut self, pad: DomeSelectPad) -> DomeMenuEvent {
        if self.phase != MusclePhase::Select || self.intro_up() {
            return DomeMenuEvent::Idle;
        }
        match std::mem::take(&mut self.menu) {
            DomeMenu::Command(cmd) => self.command_step(cmd, pad),
            DomeMenu::Input(entry) => self.entry_step(entry, pad),
            DomeMenu::Magic => self.magic_step(pad),
        }
    }

    fn command_step(&mut self, mut cmd: BattleCommandSession, pad: DomeSelectPad) -> DomeMenuEvent {
        // The ring's arm clears the Auto flag every frame it is up
        // (`0x801D11A8`).
        if matches!(cmd.phase, CommandPhase::Menu { .. }) {
            self.clear_auto_flag();
        }
        let before = command_cursor(&cmd.phase);
        let before_screen = std::mem::discriminant(&cmd.phase);
        let was_ring = matches!(cmd.phase, CommandPhase::Menu { .. });
        let was_prompt = matches!(cmd.phase, CommandPhase::RoundPrompt { .. });
        let was_attack_mode = matches!(cmd.phase, CommandPhase::AttackMode { .. });
        let (party, monsters) = self.picker_rows();
        cmd.input(
            BattleCommandInput {
                up: pad.up,
                down: pad.down,
                left: pad.left,
                right: pad.right,
                cross: pad.confirm,
                circle: pad.cancel,
                select_attack: pad.select_attack,
                gates: Default::default(),
                cross_entry: false,
            },
            party,
            monsters,
        );
        // Every arm the Attack chip opens (the prompt, or the option word's
        // straight-to-entry / straight-to-strike shortcuts) is refused while
        // the chip is - retail's arm tests the Rot limbs before it moves.
        let attack_arm = was_ring
            && (matches!(cmd.phase, CommandPhase::AttackMode { .. })
                || matches!(cmd.resolved(), Some(Resolution::OpenArtsMenu))
                || matches!(
                    cmd.resolved(),
                    Some(Resolution::Confirmed {
                        command: BattleCommand::Attack,
                        ..
                    })
                ));
        if attack_arm && !self.chip_enabled(0, DomeRingChip::Attack) {
            self.menu = DomeMenu::Command(ring_at(ring_cursor(DomeRingChip::Attack)));
            return DomeMenuEvent::Refused;
        }
        // `Auto` on the attack-mode prompt runs straight into the review
        // (`0x78 -> 0x5A`): the dome fields one opponent and retail opens no
        // target cursor there, so a picker the battle session opens is taken
        // as the pick.
        if was_attack_mode
            && matches!(
                cmd.phase,
                CommandPhase::Targeting {
                    command: BattleCommand::Attack,
                    ..
                }
            )
        {
            self.open_auto_review();
            return DomeMenuEvent::Confirm;
        }
        if was_prompt && matches!(cmd.phase, CommandPhase::Menu { .. }) {
            // Begin: the ring opens with its highlight on the Left arm - the
            // turn-top arm seeds `ctx[+0x880] = 0x8000` before the prompt
            // (`0x801D0ECC`), and the prompt's Begin keeps it.
            self.menu = DomeMenu::Command(ring_at(ring_cursor(DomeRingChip::Attack)));
            return DomeMenuEvent::Confirm;
        }
        match cmd.resolved() {
            None => {
                let screen_changed = std::mem::discriminant(&cmd.phase) != before_screen;
                let moved = command_cursor(&cmd.phase) != before;
                // A surface left for the one before it is a cancel (the flee
                // confirm's `0x801D1130`, the attack-mode prompt's tail
                // `0x801D2968`); any other change of surface is a commit
                // (the prompt's Escape through `0x801D20D4`, the Attack arm's
                // `0x801D15D0`).
                let back = matches!(
                    cmd.phase,
                    CommandPhase::RoundPrompt { .. } | CommandPhase::Menu { .. }
                );
                self.menu = DomeMenu::Command(cmd);
                if screen_changed && back {
                    DomeMenuEvent::Back
                } else if screen_changed {
                    DomeMenuEvent::Confirm
                } else if moved {
                    DomeMenuEvent::Cursor
                } else {
                    DomeMenuEvent::Idle
                }
            }
            Some(Resolution::OpenItemMenu) => {
                self.menu = DomeMenu::Command(ring_at(ring_cursor(DomeRingChip::Item)));
                DomeMenuEvent::Refused
            }
            Some(Resolution::OpenSpellMenu) => match self.open_magic(0) {
                Ok(()) => {
                    self.menu = DomeMenu::Magic;
                    DomeMenuEvent::Confirm
                }
                Err(_) => {
                    self.menu = DomeMenu::Command(ring_at(ring_cursor(DomeRingChip::RaSeru)));
                    DomeMenuEvent::Refused
                }
            },
            Some(Resolution::OpenArtsMenu) => {
                // `Command` lowers the Auto flag (`0x801D1760`).
                self.clear_auto_flag();
                self.menu = DomeMenu::Input(self.open_entry());
                DomeMenuEvent::Confirm
            }
            Some(Resolution::Confirmed { .. }) => {
                // Auto: the review shows the saved string and the flag goes
                // up (`0x801D17D0`); the round rebuilds the queue at Begin.
                self.open_auto_review();
                DomeMenuEvent::Confirm
            }
            Some(Resolution::SpiritGuard) => {
                self.raise_commit_confirm();
                DomeMenuEvent::Confirm
            }
            Some(Resolution::BeginRound) => {
                // The opponent's pick: the battle's monster AI when the host
                // installed its record, else the greedy stand-in.
                self.opponent_commit();
                // The round's state `0x00` runs `FUN_801F0450`, which
                // rebuilds a flagged Attack seat's queue.
                self.run_auto_rebuild();
                self.end_selection();
                self.menu = DomeMenu::default();
                DomeMenuEvent::Fight
            }
            Some(Resolution::Reselect) => {
                // Retail's `0x6E` Reselect steps back to the last member's
                // ring with its string thrown away; the dome fields one.
                // `FUN_8004FCC8(0x23)` at `0x801D3054`.
                self.reset_selection(0);
                self.menu = DomeMenu::Command(ring_at(ring_cursor(DomeRingChip::Attack)));
                DomeMenuEvent::Back
            }
            // Cancel on the ring steps back to the round prompt: the dome
            // fields one member, so the first member's step-back is the
            // only one there is (`0x28`'s cancel arm, `0x801D11B4`).
            Some(Resolution::StepBack) => {
                self.menu = DomeMenu::default();
                // Through the shared tail `0x801D2968`.
                DomeMenuEvent::Back
            }
            // Run on the prompt. Inside a contest the round driver's `0xFE`
            // arm turns a party Run into the arena's "ran" outcome
            // (`_DAT_80084448 = 4`, `0x801D3228..0x801D328C`, behind the
            // sub-id test at `0x801D322C`), which settles the contest as a
            // give-up. The escape roll itself is not modelled: the leg ends.
            Some(Resolution::RunAway) => {
                self.menu = DomeMenu::default();
                DomeMenuEvent::Run
            }
            // An abort has no target to miss: the ring stays up.
            Some(Resolution::Aborted) => {
                self.menu = DomeMenu::Command(ring_at(before.unwrap_or(1)));
                DomeMenuEvent::Idle
            }
        }
    }

    fn entry_step(
        &mut self,
        mut entry: ArtsCommandInputSession,
        pad: DomeSelectPad,
    ) -> DomeMenuEvent {
        let (party, monsters) = self.picker_rows();
        let before = (entry.buffer.len(), entry.list_page, entry.pool);
        let reviewing = matches!(
            entry.phase,
            legaia_engine_battle::arts_command_input::ArtsInputPhase::Review
        );
        // The review's cancel arm reads the Auto flag (`0x801D23A0`): set,
        // it returns to the `Auto | Command` prompt rather than the entry.
        if reviewing && pad.cancel && self.auto_flag() {
            self.clear_auto_flag();
            self.f[0].queue.clear();
            self.f[0].budget = self.f[0].budget_pool;
            self.f[0].spent = 0;
            let mut cmd = BattleCommandSession::new(0, 0);
            cmd.phase = CommandPhase::AttackMode { cursor: 0 };
            self.menu = DomeMenu::Command(cmd);
            // The cursor's cancel, `FUN_8004FCC8(0x23)` at `0x801D2320`.
            return DomeMenuEvent::Back;
        }
        // A rotted limb's arrow is refused with `FUN_8004FCC8(0x23)` before
        // it reaches the gauge (`0x801D1E60..0x801D1F7C`), as in battle.
        let entering = matches!(
            entry.phase,
            legaia_engine_battle::arts_command_input::ArtsInputPhase::Entering
        );
        let mut pad = pad;
        if entering {
            use legaia_engine_battle::arts_command_input::rot_blocks;
            let status = self.ring(0).status;
            let mut refused = false;
            for (pressed, cmd) in [
                (&mut pad.left, legaia_art::Command::Left),
                (&mut pad.up, legaia_art::Command::Up),
                (&mut pad.down, legaia_art::Command::Down),
                (&mut pad.right, legaia_art::Command::Right),
            ] {
                if *pressed && rot_blocks(status, cmd) {
                    *pressed = false;
                    refused = true;
                }
            }
            if refused {
                self.menu = DomeMenu::Input(entry);
                return DomeMenuEvent::Refused;
            }
        }
        entry.input(
            ArtsCommandPad {
                up: pad.up,
                down: pad.down,
                left: pad.left,
                right: pad.right,
                cross: pad.confirm,
                circle: pad.cancel,
                triangle: pad.triangle,
                window_dirs: false,
            },
            party,
            monsters,
        );
        // The review's commit opens the battle's target cursor; the dome
        // fields one opponent, and the captured dome chain runs the review
        // (`0x5A`) straight into the Begin | Reselect confirm (`0x6E`), so a
        // cursor that opens is taken as the commit.
        let targeting = matches!(
            entry.phase,
            legaia_engine_battle::arts_command_input::ArtsInputPhase::Targeting { .. }
        );
        match entry.resolved() {
            _ if targeting => {
                self.menu = DomeMenu::Input(entry);
                self.sync_entry();
                self.save_auto_string();
                self.raise_commit_confirm();
                DomeMenuEvent::Confirm
            }
            Some(ArtsInputResolution::Confirmed { .. }) => {
                self.menu = DomeMenu::Input(entry);
                self.sync_entry();
                // The review confirm writes the string back into the
                // fighter's band (`FUN_801DA59C` at `0x801D22BC`).
                self.save_auto_string();
                self.raise_commit_confirm();
                DomeMenuEvent::Confirm
            }
            Some(ArtsInputResolution::Aborted) => {
                // An empty entry backs out to the attack-mode prompt
                // (`0x801D219C`), its `Command` chip under the cursor.
                self.f[0].queue.clear();
                self.f[0].budget = self.f[0].budget_pool;
                self.f[0].spent = 0;
                let mut cmd = BattleCommandSession::new(0, 0);
                cmd.phase = CommandPhase::AttackMode { cursor: 1 };
                self.menu = DomeMenu::Command(cmd);
                // The entry's cancel, `FUN_8004FCC8(0x23)` at `0x801D2104`.
                DomeMenuEvent::Back
            }
            None => {
                let pressed_dir = pad.up || pad.down || pad.left || pad.right;
                let after = (entry.buffer.len(), entry.list_page, entry.pool);
                let to_review = !reviewing
                    && matches!(
                        entry.phase,
                        legaia_engine_battle::arts_command_input::ArtsInputPhase::Review
                    );
                self.menu = DomeMenu::Input(entry);
                self.sync_entry();
                // An arrow the entry takes sounds the commit whether or not
                // the gauge pays it: HUD step `0xB` returns ahead of its
                // append and the tail `0x801D20D4` still runs
                // (`0x801D1F80..0x801D1F98`). A rotted limb's arrow was
                // refused above. The Triangle list calls no cue routine.
                if after.0 > before.0 || to_review || (pressed_dir && !reviewing) {
                    DomeMenuEvent::Confirm
                } else if after.0 < before.0 {
                    // The cancel drops the last arrow (`0x801D2104`).
                    DomeMenuEvent::Back
                } else {
                    DomeMenuEvent::Idle
                }
            }
        }
    }

    fn magic_step(&mut self, pad: DomeSelectPad) -> DomeMenuEvent {
        if pad.cancel {
            self.close_magic();
            self.menu = DomeMenu::Command(ring_at(ring_cursor(DomeRingChip::RaSeru)));
            // The list kernel's cancel word `0x37` (`0x80032D74`).
            return DomeMenuEvent::ListCancel;
        }
        self.menu = DomeMenu::Magic;
        let mut moved = false;
        if pad.up {
            self.move_magic_cursor(0, -1);
            moved = true;
        }
        if pad.down {
            self.move_magic_cursor(0, 1);
            moved = true;
        }
        if pad.confirm {
            // A refusal leaves the list open, which is retail's answer to an
            // unaffordable pick (`0x8007BB94` is cleared and the arm returns
            // without committing).
            return match self.confirm_magic(0) {
                Ok(_) => {
                    self.raise_commit_confirm();
                    DomeMenuEvent::Confirm
                }
                // A row the list build greyed: the kernel's `0x23`
                // (`0x80032D0C`).
                Err(_) => DomeMenuEvent::Buzz,
            };
        }
        // The kernel queues the step on every Up / Down (`0x80032C74`).
        if moved {
            DomeMenuEvent::ListStep
        } else {
            DomeMenuEvent::Idle
        }
    }

    /// The press a scripted driver makes to play the player's selection
    /// through the command flow: the ring's Attack arm, the prompt's
    /// `Command` chip, the cheapest still-affordable direction until the
    /// entry auto-ends, then confirm through the review and `Begin`. `None`
    /// outside the selection. Harnesses (the world-tick oracles, the soak
    /// and replay drivers) share it so none of them encodes the screen order
    /// on its own.
    pub fn scripted_press(&self) -> Option<legaia_engine_system::input::PadButton> {
        use legaia_engine_system::input::PadButton;
        if self.phase != MusclePhase::Select || self.intro_up() {
            return None;
        }
        Some(match &self.menu {
            DomeMenu::Command(c) => match c.phase {
                CommandPhase::Menu { .. } => PadButton::Left,
                CommandPhase::AttackMode { .. } => PadButton::Right,
                _ => PadButton::Cross,
            },
            DomeMenu::Input(_) => {
                let pick = (0..HAND_SLOTS)
                    .filter(|&c| self.can_commit(0, c))
                    .min_by_key(|&c| self.f[0].hand[c].cost);
                match pick.map(|c| self.f[0].hand[c].command_id) {
                    Some(0x0C) => PadButton::Left,
                    Some(0x0D) => PadButton::Right,
                    Some(0x0E) => PadButton::Down,
                    Some(_) => PadButton::Up,
                    None => PadButton::Cross,
                }
            }
            DomeMenu::Magic => PadButton::Circle,
        })
    }

    /// The entry screen's view, while the direction entry or its review owns
    /// the pad - the snapshot the shared arts-input chrome draws from
    /// (`legaia_engine_core::world::World::arts_input_view` hands it to the hosts during a
    /// dome leg).
    pub fn arts_input_view(
        &self,
    ) -> Option<legaia_engine_battle::arts_command_input::ArtsInputView<'_>> {
        let DomeMenu::Input(s) = &self.menu else {
            return None;
        };
        if self.phase != MusclePhase::Select {
            return None;
        }
        Some(legaia_engine_battle::arts_command_input::ArtsInputView {
            buffer: &s.buffer,
            spent: &s.spent,
            pennants: s.bar_commands(),
            pennant_spent: s.bar_spent(),
            pool: s.pool,
            pool_max: s.pool_max,
            costs: s.costs,
            // The dome capture's chips read the plain direction words.
            chip_icons: legaia_engine_battle::arts_command_input::PLAIN_CHIP_ICONS,
            // The right-hand plate reads the fighter's Spirit gauge, which
            // never moves during entry.
            plate_value: self.spirit(0).min(100) as u8,
            list_page: s.list_page,
            list_pages: s.list_pages,
            list_slide: s.list_slide,
            phase: (&s.phase).into(),
            status: self.ring(0).status,
            pennant_glides: &s.pennant_glides,
            pennant_retreat: s.pennant_retreat.as_ref(),
            chip_slide: s.chip_slide,
            chip_exit: s.chip_exit,
            plate_dx: s.plate_dx(),
        })
    }

    /// The command cluster this frame draws for the player, as the battle's
    /// chip projection: `(label, enabled)` per chip in seat order, the
    /// cursor, and the cluster. `None` while the entry or the Ra-Seru list
    /// owns the pad, or outside the selection.
    ///
    /// `raseru_label` is the ring's right-arm word - the fighter's Ra-Seru
    /// name, or `-` for a fighter carrying none (`FUN_801D8DE8` record
    /// `0xA`); `confirm_labels` the disc's `Begin` / `Reselect` words.
    pub fn command_chips(
        &self,
        raseru_label: &str,
        confirm_labels: [&str; 2],
    ) -> Option<crate::battle_input::BattleCommandChips> {
        use crate::battle_input::AttackMode;
        use crate::battle_input::{BattleCommandChips, CommandChipPhase};
        if self.phase != MusclePhase::Select || self.intro_up() {
            return None;
        }
        let DomeMenu::Command(cmd) = &self.menu else {
            return None;
        };
        let chip = |label: &str, enabled: bool| (label.to_string(), enabled);
        match cmd.phase {
            CommandPhase::RoundPrompt { cursor } => Some(BattleCommandChips {
                chips: crate::battle_input::RoundChoice::PROMPT
                    .iter()
                    .map(|c| chip(c.label(), true))
                    .collect(),
                cursor: usize::from(cursor),
                phase: CommandChipPhase::RoundPrompt,
            }),
            CommandPhase::Menu { cursor } => Some(BattleCommandChips {
                chips: DomeRingChip::RING
                    .iter()
                    .map(|c| {
                        let label = match c {
                            DomeRingChip::Item => BattleCommand::Item.label(),
                            DomeRingChip::Attack => BattleCommand::Attack.label(),
                            DomeRingChip::RaSeru => raseru_label,
                            DomeRingChip::Spirit => BattleCommand::Spirit.label(),
                        };
                        chip(label, self.chip_enabled(0, *c))
                    })
                    .collect(),
                cursor: usize::from(cursor),
                phase: CommandChipPhase::CommandRing,
            }),
            CommandPhase::AttackMode { cursor } => Some(BattleCommandChips {
                chips: AttackMode::PROMPT
                    .iter()
                    .map(|m| chip(m.label(), true))
                    .collect(),
                cursor: usize::from(cursor),
                phase: CommandChipPhase::AttackMode,
            }),
            CommandPhase::CommitConfirm { cursor } => Some(BattleCommandChips {
                chips: confirm_labels.iter().map(|l| chip(l, true)).collect(),
                cursor: usize::from(cursor),
                phase: CommandChipPhase::CommitConfirm,
            }),
            CommandPhase::RunConfirm { cursor } => Some(BattleCommandChips {
                chips: vec![chip("Escape", true), chip(confirm_labels[1], true)],
                cursor: usize::from(cursor),
                phase: CommandChipPhase::CommitConfirm,
            }),
            _ => None,
        }
    }

    /// The marks the ring wears this frame (only while the ring is up), in
    /// the battle's [`RingMarks`](legaia_engine_battle_vm::battle_party_panel::RingMarks)
    /// shape so the shared chip builder draws them.
    pub fn ring_marks(&self) -> legaia_engine_battle_vm::battle_party_panel::RingMarks {
        let ring_up = self.phase == MusclePhase::Select
            && matches!(&self.menu, DomeMenu::Command(c) if matches!(c.phase, CommandPhase::Menu { .. }));
        if !ring_up {
            return Default::default();
        }
        let mark = |c| self.chip_mark(0, c);
        legaia_engine_battle_vm::battle_party_panel::RingMarks {
            item_forbidden: mark(DomeRingChip::Item) == Some(ChipMark::Forbidden),
            raseru_forbidden: mark(DomeRingChip::RaSeru) == Some(ChipMark::Forbidden),
            attack_rotted: mark(DomeRingChip::Attack) == Some(ChipMark::Blocked),
            magic_cursed: mark(DomeRingChip::RaSeru) == Some(ChipMark::Sealed),
        }
    }
}

/// The action-byte base of the four direction commands: entry byte `n`
/// (`Command::as_byte`, Left = 1) is command id `0xB + n`.
const HAND_COMMAND_BASE: u8 = legaia_minigame_formats::muscle_dome::HAND_COMMAND_MIN - 1;

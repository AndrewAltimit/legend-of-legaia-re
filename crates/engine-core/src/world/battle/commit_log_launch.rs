//! The commit log's **launch** - the log sliding off the left edge when the
//! member entering a command leaves the ring for a sub-screen, and back when
//! they return. The kernel is `legaia_engine_battle_vm::battle_commit_log::LogLaunch`
//! (the step table, the mode per step and the glide it runs); this module is
//! where the engine's command flow raises it.
//!
//! The engine's command surfaces are not retail's flow steps one for one, so
//! the raise sites are the engine transitions that stand for them:
//!
//! * ring -> the `Auto` / `Command` prompt (retail step `0x2A`), ring ->
//!   target cursor under the `Automatic` option (`0x30`), ring -> arts entry
//!   under the `Command` option (`0x09`), ring -> item window (`0x05`), ring
//!   -> magic window (`0x07`): **outbound**;
//! * the prompt or the attack target cursor cancelled back to the ring
//!   (`0x2B`, `0x31`), and a sub-screen backed out of onto the ring (`0x08`
//!   for the magic window; the item window and arts entry take the same
//!   return here by inference - their own cancel steps are not in the
//!   command SM's call list): **inbound**.
//!
//! A commit clears the launch: the next member's ring opens with the log at
//! rest, re-landed by the commit arms. Retail's Begin confirm is not a launch
//! (its tail-table entry is the plain exit), and the log leaves with the
//! round as before.

use super::*;

/// Placement record 7 - the active-actor readout bar.
const READOUT_BAR_ELEMENT: u8 = 7;

/// Placement record 76 - the name label under an action.
const MOVE_NAME_ELEMENT: u8 = 0x4C;

/// Placement record 6 - the first roster panel; the teardown's close of it
/// drags `0x4E` / `0x4F` with it (`0x801E6194..0x801E61B0`).
const ROSTER_PANEL_ELEMENT: u8 = 6;

impl World {
    /// Whether the acting member's cast stood its targets in a row: the
    /// teardown then closes the row's own records and jumps the target
    /// plaque's launch (`0x801E6248..0x801E630C`, past `0x801E6344`).
    // REF: FUN_801E295C
    fn acting_cast_opened_a_row(&self) -> bool {
        let seat = self.battle_ctx.active_actor;
        seat < self.party.party_count
            && self.actors.get(usize::from(seat)).is_some_and(|a| {
                a.battle.action_category
                    == legaia_engine_battle_vm::battle_action::ActionCategory::Magic.as_byte()
                    && legaia_engine_battle_vm::battle_cue_group::ROW_PLATE_SPELL_IDS
                        .contains(&a.battle.params[0])
            })
    }

    /// Note a HUD element raise for the two action plates that glide in:
    /// `FUN_801D8DE8(0x44 | 0x51, 0)` from the action seed's banner plan
    /// starts that plate's glide from seat A.
    pub(crate) fn note_action_plate_raise(&mut self, element: u8, mode: u8) {
        use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
        use legaia_engine_battle_vm::battle_cue_group::{HUD_CASTER_BANNER, HUD_TARGET_BANNER};
        if mode & 1 != 0 {
            // The Done band's teardown. The actor plaque's unload
            // (`li a0,0x44` at `0x801E61FC`) is issued for every category
            // but Run and stands for the list wipe ahead of it
            // (`FUN_801D99BC`, `0x801E6170`): the target plaque is gone
            // unless the sweep that follows re-spawns it on its closing
            // glide (`FUN_801D8DE8(0x51, 1)`, `0x801E6344`).
            if element == HUD_CASTER_BANNER {
                self.battle.action_hud_wiped = true;
                self.battle.landed_banner = None;
                self.battle.target_plaque_glide = None;
                self.battle.target_plaque_close_seat = None;
            } else if element == HUD_TARGET_BANNER
                && self.battle.action_hud_wiped
                && !self.acting_cast_opened_a_row()
            {
                self.battle.target_plaque_glide = Some(LogLaunch::new(true));
                // The record keeps the name it closes on: the actor's
                // target, or the seat it opened on under a row code.
                let opened = self.battle.target_plaque_seat;
                self.battle.target_plaque_close_seat = self
                    .actors
                    .get(usize::from(self.battle_ctx.active_actor))
                    .map(|a| match a.battle.active_target {
                        t if t >= 8 => opened.unwrap_or(t),
                        t => t,
                    });
            }
            // The message bar a module or the steal left in `ctx[+0x18]`:
            // the teardown's first unload (`lbu v0,0x7(s5)` /
            // `jal 0x801D8DE8` / `li a1,0x1` at `0x801E6178..0x801E618C`)
            // spawns it at seat B and glides it down to seat A with its line
            // still on it, the pass the Done countdown first reads under
            // `0xC`. `World::tick_steal_caption` retires it once landed.
            if element == legaia_overlay_images::cast_presentation::MESSAGE_BAR_ELEMENT
                && self.battle.steal_caption.is_some()
                && !self.battle.message_bar_glide.is_some_and(|g| g.inbound)
            {
                self.battle.message_bar_glide = Some(LogLaunch::new(true));
            }
            self.note_action_hud_close(element);
            return;
        }
        if element == HUD_CASTER_BANNER {
            // A new action's seed: whatever cleared the last target plate's
            // content is behind it.
            self.battle.action_plaque_glide = Some(LogLaunch::new(false));
            self.battle.target_plaque_seat = None;
            self.battle.target_plate_cleared = false;
            self.battle.action_hud_wiped = false;
            self.battle.counter_hud = None;
            self.battle.item_move_label = None;
            self.battle.spirit_cast_label = None;
            // A module's panel raise belongs to the action that made it.
            self.battle.action_panels_glide = None;
            // The seed's own record-7 open (`0x801E2F24..0x801E2F44`): the
            // Attack arm and the Magic arm past its item-class branch fall
            // into `sltiu v0,t2,3` on the target and raise the bar for a
            // party target with mode `0`. The engine's seed reports only the
            // banner plan, so the raise is taken here, on the same edge.
            self.battle.readout_bar_glide = self
                .seed_raises_readout_bar()
                .then(|| LogLaunch::new(false));
        } else if element == ROSTER_PANEL_ELEMENT {
            // The panels' mode-`0` raise: the seed's plate routine for a
            // monster's party-wide action (`jal 0x801D8DE8` with `a0 = 6`,
            // `a1 = 0` at `0x801E7058..0x801E7060`) or the item band's `0x3E`
            // arm (`0x801E4054..0x801E405C`). Records `0x4E` / `0x4F` follow
            // on the same pass and ride the one glide.
            self.battle.action_panels_glide = Some(LogLaunch::new(false));
        } else if element == MOVE_NAME_ELEMENT {
            // The label's own open: no commit has touched this one yet.
            self.battle.cast_label_commit = None;
            self.battle.item_move_label = self
                .actors
                .get(usize::from(self.battle_ctx.active_actor))
                .filter(|a| {
                    a.battle.action_category
                        == legaia_engine_battle_vm::battle_action::ActionCategory::Item.as_byte()
                })
                .map(|a| a.battle.params[0]);
            // The same pass under a monster's Magic action (`0x801E3DC8`).
            let caster = self.battle_ctx.active_actor;
            self.battle.spirit_cast_label = self
                .actors
                .get(usize::from(caster))
                .filter(|a| {
                    caster >= self.party.party_count
                        && self.battle_ctx.action_state
                            == legaia_engine_battle_vm::battle_action::ActionState::SpiritPreArm
                                .as_byte()
                        && a.battle.action_category
                            == legaia_engine_battle_vm::battle_action::ActionCategory::Magic
                                .as_byte()
                })
                .map(|a| a.battle.params[0]);
        } else if element == READOUT_BAR_ELEMENT {
            self.battle.readout_bar_glide = Some(LogLaunch::new(false));
        } else if element == legaia_engine_battle_vm::battle_action::SPIRIT_AP_BAR_ELEMENT {
            // The Spirit arm's raise of the AP bar and, on the same pass,
            // the AP plate (`0x801E2FD4` / `0x801E2FE0`): one glide.
            self.battle.spirit_gauge_glide = Some(LogLaunch::new(false));
        } else if element == HUD_TARGET_BANNER {
            self.battle.target_plaque_glide = Some(LogLaunch::new(false));
            // The record holds the name it opens on: the target seat's, or
            // for the every-enemy code `9` the lone survivor's the census
            // latched in `ctx[+0x24B]` (`li v0,0x9` / `lbu v0,0x24b(a0)` /
            // the name pointer `actor_table[+0x24B] + 0x1BC` into the
            // record, `0x801E6FC8..0x801E7008`).
            let lone = self.battle_ctx.item_target_b;
            self.battle.target_plaque_seat = self
                .actors
                .get(usize::from(self.battle_ctx.active_actor))
                .map(|a| match a.battle.active_target {
                    9 if lone != 0 => lone,
                    t => t,
                });
            self.battle.target_plate_cleared = false;
            self.battle.action_hud_wiped = false;
        }
    }

    /// The seat the action plaque (record `0x44`) names: the one the action
    /// seed ran for. A counterattack's swap (`0x801E3664..0x801E36DC`) hands
    /// `ctx[+0x13]` to the counterer without a seed and writes no plate, so
    /// the plate goes on naming the attacker, which the swap aims the
    /// counterer at.
    pub fn action_plaque_seat(&self) -> u8 {
        self.battle
            .counter_hud
            .and_then(|c| self.actors.get(usize::from(c)))
            .map_or(self.battle_ctx.active_actor, |a| a.battle.active_target)
    }

    /// Note one element of the Done band's teardown that leaves on a closing
    /// glide ([`legaia_engine_battle_loop::battle_state::ActionHudClose`]):
    /// `FUN_801D8DE8(id, 1)` re-spawns it at seat B and glides it to seat A.
    /// Every call of one teardown lands on the same pass, so they share one
    /// launch; a launch already under way belongs to an earlier action.
    ///
    /// PORT: FUN_801E295C (`0x801E6178..0x801E6204`, the closing half)
    pub(in crate::world) fn note_action_hud_close(&mut self, element: u8) {
        use legaia_engine_battle_loop::battle_state::ActionHudClose;
        use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
        use legaia_engine_battle_vm::battle_cue_group::HUD_CASTER_BANNER;
        let actor = self.battle_ctx.active_actor;
        let plate = self.action_plaque_seat();
        let fresh = self
            .battle
            .action_hud_close
            .is_none_or(|c| c.glide.elapsed != 0);
        if fresh {
            self.battle.action_hud_close = Some(ActionHudClose {
                glide: LogLaunch::new(true),
                plaque: None,
                bar: None,
                panels: false,
                spirit: None,
            });
        }
        let Some(c) = self.battle.action_hud_close.as_mut() else {
            return;
        };
        match element {
            HUD_CASTER_BANNER => c.plaque = Some(plate),
            READOUT_BAR_ELEMENT => c.bar = Some(self.battle_ctx.readout_bar_member),
            ROSTER_PANEL_ELEMENT => c.panels = true,
            legaia_engine_battle_vm::battle_action::SPIRIT_AP_BAR_ELEMENT => c.spirit = Some(actor),
            _ => {}
        }
    }

    /// Whether the action seed opens record 7 for its target: an Attack or a
    /// Magic action aimed at a party seat. The Magic arm's item-class branch
    /// (spell class `< 0x14` with id `< 0x65`, `0x801E2EEC..0x801E2EF8`)
    /// leaves for `0x3C` instead, whose own open (the acting member's,
    /// [`READOUT_BAR_ELEMENT`] through the host) restarts the glide; this
    /// test does not tell the branch apart, so such a cast starts the glide
    /// at the seed and again at `0x3C`.
    fn seed_raises_readout_bar(&self) -> bool {
        use legaia_engine_battle_vm::battle_action::ActionCategory;
        let a = self.battle_ctx.active_actor;
        let Some(actor) = self.actors.get(usize::from(a)) else {
            return false;
        };
        let cat = actor.battle.action_category;
        (cat == ActionCategory::Attack.as_byte() || cat == ActionCategory::Magic.as_byte())
            && actor.battle.active_target < self.party.party_count
    }

    /// Seat the HUD widget glide whose retail record lands on `target` at
    /// `elapsed` - the record's `+0x04` / `+0x06` target seat names the
    /// widget: `(16, 12)` the actor plaque (record `0x44`), `(16, 192)` the
    /// readout bar (record 7), any other seat on the bar's row the target
    /// plaque (record `0x51`, `x = 304 - w`); the round prompt's chips land
    /// on `(104, 86)` / `(180, 86)` (records 0 / 3) and its panels on row
    /// `168` at any `x` but the combo cluster's `168` (records 6 / `0x4E` /
    /// `0x4F`, re-seated per party size); the ring's arms land on
    /// `(160 | 248, 64)` / `(204, 32 | 96)` (records 9 / `0x0A` / 8 /
    /// `0x0B`), its plaque on `(68, 12)` (record `0x1A`) and its AP plate on
    /// `(208, 172)` (record `0x52`); the Done band's closing glides land
    /// on `(16, -26)`, `(x, 234)` and `(328, 172)`
    /// ([`legaia_engine_battle_loop::battle_state::ActionHudClose`]). Returns whether a glide the
    /// engine holds took the seat. The retail-compare capture seats this
    /// from a capture whose glides were in flight; no game path calls it.
    pub fn seat_battle_hud_glide(&mut self, target: [i16; 2], elapsed: u8) -> bool {
        // A Spirit turn raises no readout bar and no ring: its AP bar and AP
        // plate are the records landing on the bar's seat and the ring
        // plate's.
        let spirit = self.spirit_gauge_view().is_some();
        // The confirm chips' exit twins (records `0x12` / `0x14`, seat B off
        // the left and right edges): drained with the handle list once the
        // round starts, so a capture past the `0xFE` arm seats them afresh.
        // Outside the stepper's return, like the hold they share.
        if matches!(target, [-56 | 328, 86]) {
            let x = self.battle.commit_exit.get_or_insert(
                legaia_engine_battle_loop::battle_state::CommitExit {
                    glide: legaia_engine_battle_vm::battle_commit_log::LogLaunch::new(false),
                    escape: false,
                },
            );
            x.glide.elapsed = elapsed.min(x.glide.total);
            return true;
        }
        let glide = match target {
            // The Done band's closing glides (mode `1`, seat B back to seat
            // A): the actor plaque leaving through the top edge, the bar,
            // the AP bar or the roster panels through the bottom one, the AP
            // plate off the right. The struck monster's plaque, right of the
            // panels, rides its own launch.
            [x, 234] if x > 216 => self.battle.target_plaque_glide.as_mut(),
            [16, -26] | [_, 234] | [328, 172] => {
                self.battle.action_hud_close.as_mut().map(|c| &mut c.glide)
            }
            // The combo cluster's own close (`FUN_801D8DE8(0x50, 1)` at
            // `0x801E6360`) is the host's.
            [328, 168] => None,
            [16, 12] => self.battle.action_plaque_glide.as_mut(),
            [16, 192] | [208, 172] if spirit => Some(self.battle.spirit_gauge_glide.get_or_insert(
                legaia_engine_battle_vm::battle_commit_log::LogLaunch::new(false),
            )),
            // The message bar takes the readout bar's seat (record 91 over
            // record 7) while a caption is up.
            [16, 192] if self.battle.steal_caption.is_some() => {
                self.battle.message_bar_glide.as_mut()
            }
            [16, 192] => self.battle.readout_bar_glide.as_mut(),
            [_, 192] => self.battle.target_plaque_glide.as_mut(),
            [104 | 180, 86] => self.battle.round_prompt_glide.as_mut(),
            [160 | 248, 64] | [204, 32 | 96] | [68, 12] | [208, 172] => {
                self.battle.ring_open_glide.as_mut()
            }
            // The commit log's exit (records `0x2B..` on mode `1`, one
            // display width left of their rest seats on row `168`) is drawn
            // off the confirm's exit glide.
            [x, 168] if x < 0 => None,
            // The roster panels' raise inside an action (records 6 /
            // `0x4E` / `0x4F`, seat B on row `168`), when an opener raised
            // them on this replay too; outside one the row is the round
            // prompt's.
            [x, 168]
                if x != 168
                    && self.battle.command.is_none()
                    && self.battle.action_panels_glide.is_some() =>
            {
                self.battle.action_panels_glide.as_mut()
            }
            [x, 168] if x != 168 => self.battle.round_prompt_glide.as_mut(),
            _ => None,
        };
        let Some(g) = glide else {
            return false;
        };
        g.elapsed = elapsed.min(g.total);
        // The port's stepper leaves the closing launch out of its return
        // (`BattleState::step_action_plate_glides`).
        if matches!(target, [16, -26] | [_, 234] | [328, 172]) {
            return true;
        }
        // What the stepper returned on the pass the capture froze.
        let ret = if g.settled() {
            0
        } else {
            g.total - g.elapsed + 1
        };
        self.battle.widget_glide_return = ret;
        true
    }

    /// Stand the Done band's closing glides on what a retail capture's
    /// glide table holds: the closing records' target seats name the
    /// elements (`(16, -26)` the actor plaque, `(328, 172)` the AP plate and
    /// with it the AP bar on `(16, 234)`, otherwise `(16, 234)` the readout
    /// bar, the leftmost `(x, 234)` at `x <= 114` the roster panels, and one
    /// right of the third panel's `216` the struck monster's plaque, whose
    /// cap ends at `312`), `actor` the finished actor (`ctx[+0x13]`),
    /// `member` the bar's member (`ctx[+0x20]`) and `struck` the finished
    /// actor's target, the plaque's name. The
    /// replay reaches the capture's `0x0A` on its own history, whose last
    /// action need not be retail's. No game path calls it.
    pub fn seat_battle_hud_close(
        &mut self,
        actor: u8,
        member: u8,
        struck: Option<u8>,
        targets: &[[i16; 2]],
    ) {
        use legaia_engine_battle_loop::battle_state::ActionHudClose;
        use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
        let spirit = targets.contains(&[328, 172]);
        let plaque = targets.contains(&[16, -26]);
        let bottom = targets.contains(&[16, 234]);
        let panels = targets
            .iter()
            .any(|t| t[1] == 234 && t[0] <= 114 && t[0] != 16);
        if targets.iter().any(|t| t[1] == 234 && t[0] > 216) {
            self.battle.action_hud_wiped = true;
            self.battle.target_plaque_glide = Some(LogLaunch::new(true));
            self.battle.target_plaque_close_seat = struck;
        }
        if !(spirit || plaque || bottom || panels) {
            return;
        }
        let glide = self
            .battle
            .action_hud_close
            .map_or(LogLaunch::new(true), |c| c.glide);
        self.battle.action_hud_close = Some(ActionHudClose {
            glide,
            plaque: plaque.then_some(actor),
            bar: (bottom && !spirit).then_some(member),
            panels,
            spirit: spirit.then_some(actor),
        });
    }

    /// A press is parked only while the stepper's return is under this
    /// (`sltiu v0,s0,0x6` at `0x801D0B3C` / `0x801D0B58`): the last passes
    /// of a glide and the pass it lands on.
    pub(crate) const GLIDE_PAD_BUFFER_BELOW: u8 = 6;

    /// The menu SM's pre-dispatch gate: whether this tick's pass leaves
    /// without running a command state.
    ///
    /// `FUN_801D0748` calls the glide stepper ahead of its state switch
    /// (`jal 0x801D9BBC` at `0x801D0B2C`) and, on a non-zero return, stores
    /// it in `ctx[+0x6B2]` and exits (`0x801D0B9C..0x801D0BA4`) - no state
    /// arm runs, so nothing reads the pad and the state's own draws (the
    /// D-pad glyph) are not issued. On the way out it parks the pad word:
    ///
    /// ```text
    /// if ret < 6 && s2 != 0 && ctx[+0x884] == 0 && _DAT_800846C8 == 0 {
    ///     ctx[+0x884] = s2                    ; 0x801D0B5C..0x801D0B98
    /// }
    /// ```
    ///
    /// `_DAT_800846C8` is the Battle Command option, so only the
    /// directional-buttons entry parks a press. The first pass with a zero
    /// return then takes one more exit when a stage module is paged in
    /// (`ctx[+0x6B2] != 0` and stage id `_DAT_8007B64A != 0`,
    /// `0x801D0BA8..0x801D0BCC`), clearing the latch.
    ///
    /// The parked word is consumed by [`Self::take_command_pad_buffer`].
    /// `s2` carries the pump's 32-vsync held window as well as the edge
    /// ([`Self::battle_command_held_repeat`]). The same exit under
    /// `ctx[+0x26A] != 0` (`0x801D0B4C..0x801D0B54`) has no port: the byte is
    /// up only for a kind-`0x11` widget node, and no window makes one.
    ///
    /// PORT: FUN_801D0748 (`0x801D0B2C..0x801D0BCC`)
    pub(in crate::world) fn battle_command_glide_gate(&mut self) -> bool {
        use legaia_engine_system::option_values::BattleCommandOpt;
        let ret = self.battle.widget_glide_return;
        // Between passes the gate stands on the pass's answer (the stepper's
        // return has not moved), and a glide a surface raised since that pass
        // holds it as the next pass's stepper will. A press still parks.
        let pass = self.battle.pass_step() != 0;
        if !pass && !self.battle.menu_gate_held && !self.battle.tracked_glide_in_flight() {
            return false;
        }
        if !pass {
            let pressed = self.battle_command_s2() != 0;
            if ret != 0
                && ret < Self::GLIDE_PAD_BUFFER_BELOW
                && pressed
                && self.battle.command_pad_buffer.is_none()
                && self.toggles.battle_command == BattleCommandOpt::DirectionalButtons
            {
                self.battle.command_pad_buffer = Some(self.battle_command_pad_edges());
            }
            return true;
        }
        let held = self.battle_command_glide_gate_pass(ret);
        self.battle.menu_gate_held = held;
        held
    }

    /// [`Self::battle_command_glide_gate`] on a tick that runs the menu SM's
    /// pass.
    fn battle_command_glide_gate_pass(&mut self, ret: u8) -> bool {
        use legaia_engine_system::option_values::BattleCommandOpt;
        if ret != 0 {
            let pressed = self.battle_command_s2() != 0;
            if ret < Self::GLIDE_PAD_BUFFER_BELOW
                && pressed
                && self.battle.command_pad_buffer.is_none()
                && self.toggles.battle_command == BattleCommandOpt::DirectionalButtons
            {
                self.battle.command_pad_buffer = Some(self.battle_command_pad_edges());
            }
            self.battle.widget_glide_latch = ret;
            return true;
        }
        if self.battle.widget_glide_latch != 0 {
            self.battle.widget_glide_latch = 0;
            if self.battle.stage_id != 0 {
                return true;
            }
        }
        false
    }

    /// The buttons the pad pump's 32-vsync held window (`_DAT_8007B938`,
    /// [`legaia_engine_system::retail_pad::RetailPadState::held_32`]) adds
    /// to this tick's command-flow pad word, in the engine's raw layout.
    ///
    /// Without the cross-button entry `FUN_801D0748` builds its pad word as
    /// `s2 = _DAT_8007B874 | _DAT_8007B938` (`0x801D0B0C..0x801D0B20`; the
    /// cross-button entry's walk at `0x801D07FC..0x801D080C` reads the same
    /// pair), so a button held across the whole window reads as pressed on
    /// every pass. The flow runs once a battle frame and the engine once a
    /// vsync, so the window counts on the tick that opens a frame only, and
    /// a held button repeats at the pass rate as retail's does. A PCSX-Redux
    /// run from `gaza2_card_first_menu` holding Left: the round prompt takes
    /// Begin on the press, then the ring's Attack and the prompt's `Auto`
    /// about 33 vsyncs in; held in the arts entry it records one Left a pass
    /// (every 3 vsyncs) until the pool is spent.
    ///
    /// PORT: FUN_801D0748 (`0x801D0B0C..0x801D0B20`)
    pub(in crate::world) fn battle_command_held_repeat(&self) -> u16 {
        let pass_tick = !self.toggles.battle_sm_frame_cadence
            || self
                .battle
                .frame_clock
                .ticks_into_frame(self.clock.display_frames)
                == 0;
        if pass_tick {
            self.input.retail_pad().held_32 as u16
        } else {
            0
        }
    }

    /// This tick's command-flow pad word `s2`: the newly pressed buttons plus
    /// the held window ([`Self::battle_command_held_repeat`]), raw layout.
    pub(in crate::world) fn battle_command_s2(&self) -> u16 {
        (self.input.pad() & !self.input.pad_prev()) | self.battle_command_held_repeat()
    }

    /// This tick's command pad word, as the session's input bundle.
    pub(in crate::world) fn battle_command_pad_edges(
        &self,
    ) -> legaia_engine_battle_menus::battle_input::BattleCommandInput {
        use legaia_engine_system::input::PadButton;
        let s2 = legaia_engine_system::pad::fold_mask_buttons(self.battle_command_s2());
        let on = |b: PadButton| s2 & b.mask() != 0;
        legaia_engine_battle_menus::battle_input::BattleCommandInput {
            up: on(PadButton::Up),
            down: on(PadButton::Down),
            left: on(PadButton::Left),
            right: on(PadButton::Right),
            cross: on(PadButton::Cross),
            circle: on(PadButton::Circle),
            // The ring's Attack arm reads the option word with the pad.
            select_attack: self.toggles.select_attack,
            // The ring's refusals are filled where the ring reads the word.
            gates: Default::default(),
            cross_entry: self.toggles.battle_command
                == legaia_engine_system::option_values::BattleCommandOpt::CrossButton,
        }
    }

    /// The pad word a dispatched pass reads: this tick's edges, or the
    /// parked press when the tick has none. The park is emptied either way
    /// (`bne s2,zero` at `0x801D0C1C`, `move s2,v0` at `0x801D0C3C`,
    /// `sw zero,0x884(v1)` at `0x801D0C58`).
    ///
    /// PORT: FUN_801D0748 (`0x801D0C1C..0x801D0C58`)
    pub(in crate::world) fn take_command_pad_buffer(
        &mut self,
    ) -> legaia_engine_battle_menus::battle_input::BattleCommandInput {
        let live = self.battle_command_pad_edges();
        let parked = self.battle.command_pad_buffer.take();
        let pressed = self.battle_command_s2() != 0;
        match parked {
            Some(p) if !pressed => legaia_engine_battle_menus::battle_input::BattleCommandInput {
                select_attack: live.select_attack,
                ..p
            },
            _ => live,
        }
    }

    /// Raise the launch a command-session frame implies, from the phase it
    /// was on before the frame and the one it is on after.
    pub(in crate::world) fn launch_commit_log_for(
        &mut self,
        before: &legaia_engine_battle_menus::battle_input::CommandPhase,
        after: &legaia_engine_battle_menus::battle_input::CommandPhase,
    ) {
        use legaia_engine_battle_menus::battle_input::{BattleCommand, CommandPhase as P};
        let leaves_ring = matches!(before, P::Menu { .. })
            && matches!(
                after,
                P::AttackMode { .. }
                    | P::Targeting {
                        command: BattleCommand::Attack,
                        ..
                    }
                    | P::OpenArtsMenu
                    | P::OpenItemMenu
                    | P::OpenSpellMenu
            );
        let returns_to_ring = matches!(
            before,
            P::AttackMode { .. }
                | P::Targeting {
                    command: BattleCommand::Attack,
                    ..
                }
        ) && matches!(after, P::Menu { .. });
        if leaves_ring {
            self.battle.launch_commit_log(false);
        } else if returns_to_ring {
            self.battle.launch_commit_log(true);
        }
    }
}

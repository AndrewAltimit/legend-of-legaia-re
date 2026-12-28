//! Inline-dialogue driving: start / step / drive, and the talk-facing legs.

use super::*;

impl World {
    /// Begin running an inline interaction script through the field VM (the
    /// faithful dialogue path - see [`legaia_engine_field::inline_dialogue`]). `inline` is the
    /// actor's interaction-script bytes (e.g. [`DialogRequest::inline`]), which
    /// begin at the first `0x1F` text segment. Replaces any running script.
    pub fn start_inline_dialogue(&mut self, inline: Vec<u8>) {
        self.dialog.inline =
            Some(legaia_engine_field::inline_dialogue::InlineDialogue::from_inline(inline));
    }

    /// Start the inline-script runner on a full interaction record, executing the
    /// prologue from `entry_pc` (the record's `script_pc0`) before the first text
    /// segment at `first_segment`. The prologue's `SysFlag.Test`/`JmpRel` chain
    /// selects which segment the box opens at per story state; if it can't reach a
    /// segment the runner falls back to `first_segment`. See
    /// [`legaia_engine_field::inline_dialogue::InlineDialogue::with_prologue`].
    pub fn start_inline_dialogue_with_prologue(
        &mut self,
        body: Vec<u8>,
        entry_pc: usize,
        first_segment: usize,
    ) {
        self.dialog.inline = Some(
            legaia_engine_field::inline_dialogue::InlineDialogue::with_prologue(
                std::sync::Arc::new(body),
                entry_pc,
                first_segment,
            ),
        );
    }

    /// Advance the running inline interaction script one tick. Between text
    /// boxes the field VM executes the control bytecode (prologue story-flag
    /// tests, `SET`/`CLEAR` flag ops, scene changes) through the World host; at
    /// each `0x1F` segment it opens / ticks a dialog box. `confirm` dismisses the
    /// current box, or commits a menu choice - applying that option's relative
    /// jump (`FUN_80038050`) and handing the branch to the VM so its side
    /// effects run before the reply. `up`/`down` move a menu cursor. No-op when
    /// no inline dialogue is running.
    // PORT: FUN_80039B7C
    // REF: FUN_80038050 (the option-jump apply is delegated to OwnedDialogPanel::confirm_menu)
    // REF: FUN_8003CF7C (the inline fast-forward loop below runs the
    //      run-to-next-text helper's stops - `byte & 0x7F < 0x20`, the raw
    //      `0x21` execute-then-stop, the stalled PC - fused with the SM's box
    //      decisions; the helper's own port is
    //      `inline_dialogue::run_to_next_text`)
    pub fn step_inline_dialogue(&mut self, confirm: bool, up: bool, down: bool) {
        // The talker is walked behind the submode driver, so its record reads
        // the driver's `1` on the pass that wrote it.
        let screen = &mut self.field_vm.submode_screen;
        if self.dialog.inline.is_some()
            && screen.owner == crate::field_submode_screen::Op49ParkOwner::FieldScript
        {
            screen.retired_this_pass = false;
        }
        let talker = self
            .dialog
            .inline
            .as_ref()
            .filter(|id| !id.done && id.prop_anchor.is_none())
            .and_then(|id| id.npc_slot);
        self.noting_flags_ahead_of(talker, |w| w.step_talk_frame(confirm, up, down));
        // The record's `0x21` writes the saved heading back inside the SM,
        // and the kernel behind it takes a turn the record left in flight on
        // from there: `bubu1` `P1[2]` ends on `CC 19 85 00 00 1A`, and its
        // jogger looks at her partner on the frame the talk closes.
        // REF: FUN_80039B7C (0x80039EBC), FUN_8003BC08 (0x8003BD34..0x8003BD50)
        if let Some(slot) = self
            .dialog
            .inline
            .as_ref()
            .filter(|id| id.done && id.prop_anchor.is_none())
            .and_then(|id| id.own_turn)
            && self
                .npcs
                .facing_save
                .is_some_and(|(saved, _)| saved == slot)
        {
            self.release_talk_facing();
            self.step_talker_turn(slot);
            return;
        }
        if let Some(slot) = self.own_talk_turn_slot() {
            self.step_talker_turn(slot);
        }
    }

    /// Run a slice of placement `owner`'s record, keeping the system-flag
    /// bank it found for the streams the actor walk reaches ahead of it
    /// ([`FieldNpcState::flags_ahead_of_talker`]).
    ///
    /// [`FieldNpcState::flags_ahead_of_talker`]: crate::world::FieldNpcState::flags_ahead_of_talker
    // REF: FUN_80039B7C, FUN_8002519C
    pub(in crate::world) fn noting_flags_ahead_of(
        &mut self,
        owner: Option<u8>,
        slice: impl FnOnce(&mut Self),
    ) {
        let before = owner.map(|slot| (slot, self.flags.system_flags.clone()));
        slice(self);
        if let Some(noted) = before.filter(|(_, bank)| *bank != self.flags.system_flags) {
            self.npcs.flags_ahead_of_talker = Some(noted);
        }
    }

    /// The walk-kernel visit of the talker's own turn
    /// ([`InlineDialogue::own_turn`]). The talker's actor tick runs the dialog
    /// SM and then the kernel, so the step follows the slice and whatever a
    /// `4A` there added to the `+0x54` the two share. While the talk holds
    /// the turn the field tick leaves the leg to this visit.
    ///
    /// [`InlineDialogue::own_turn`]: legaia_engine_field::inline_dialogue::InlineDialogue::own_turn
    // REF: FUN_8003BC08 (0x8003BD34..0x8003BD50), FUN_8003774C (cases 0x38 / 0x4C)
    fn step_talker_turn(&mut self, slot: u8) {
        let grid = self.clock.script_frame_delta();
        if grid == 0 {
            return;
        }
        let landed = if let Some(mut leg) = self.npcs.rotate_legs.remove(&slot) {
            leg.state.speed = grid;
            let done = self.step_npc_rotate_leg(&mut leg);
            if !done {
                self.npcs.rotate_legs.insert(slot, leg);
            }
            done
        } else if let Some(mut ramp) = self.npcs.face_legs.remove(&slot) {
            let done = self.step_npc_face_leg_by(slot, &mut ramp, grid);
            if !done {
                self.npcs.face_legs.insert(slot, ramp);
            }
            done
        } else {
            false
        };
        if landed {
            self.land_npc_leg(slot);
            if let Some(c) = self
                .field_vm
                .channels
                .iter_mut()
                .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
            {
                c.ctx.flags &= !0x400;
            }
        }
    }

    /// The placement whose own turn a running talk steps
    /// ([`Self::step_talker_turn`]).
    fn own_talk_turn_slot(&self) -> Option<u8> {
        self.dialog
            .inline
            .as_ref()
            .filter(|id| !id.done && id.prop_anchor.is_none())
            .and_then(|id| id.own_turn)
    }

    fn step_talk_frame(&mut self, confirm: bool, up: bool, down: bool) {
        use legaia_engine_field::inline_dialogue::INLINE_DIALOGUE_STEP_BUDGET;
        let Some(mut id) = self.dialog.inline.take() else {
            return;
        };
        if id.done {
            self.dialog.inline = Some(id);
            return;
        }
        // The cross-context clip cursors advance once per frame. The field
        // frame does it in `tick_prop_interactions`; a host that drives only
        // the conversation (the disc oracles, the browser dialogue path) never
        // reaches that call, so the bank arbitrates and exactly one of the two
        // ticks. Runs before the slice below for the same reason retail's
        // actor tick runs before the dialog SM: the spin must see the latch the
        // clip earned on *this* frame, not last frame's.
        let grid = self.clock.script_frame_delta();
        self.props.bank.tick_actor_clips_for_frame_scaled(grid);
        // The halt window a talk's `CC F8 85` acquire opened: one walk-kernel
        // visit a frame on the player's face-the-speaker turn, closing the
        // window on its terminal frame. The acquire's own frame took its
        // first visit inside the slice below (retail's actor tick runs the
        // dialog SM and then, same visit, the walk kernel).
        let had_face_ramp = id.face_ramp.is_some();
        self.step_talk_face_ramp(&mut id);
        let face_ramp_landed = had_face_ramp && id.face_ramp.is_none();
        if face_ramp_landed && self.clock.game_tick_live {
            self.npcs.talk_player_landed = Some(self.frame);
        }
        // A player leg the record armed (`C7 F8 <tx> <tz> <mode>` walk,
        // `C1 F8 ..` glide, `B8 F8 <op0> <op1>` budgeted turn): the walk
        // kernel plays it on the player one frame per visit while the record
        // runs on. The arms advance the caller for every target
        // (`li s7,3` at `0x801DEF00`, `li s7,4` at `0x801DF030`); a player
        // target raises the caller's `0x400` as well, which refuses only the
        // ops that test it (`player_leg` in the loop below).
        // REF: FUN_801DE840 (0x801DEE90..0x801DEF24, 0x801DEFC0..0x801DF054), FUN_8003774C (cases 0x38 / 0x47)
        let had_player_leg = id.player_leg_in_flight();
        let mut player_leg = self.step_talk_player_legs(&mut id);
        // The kernel runs after the slice, so a landing zeroes the caller's
        // `+0x54` behind whatever wait the slice counted (`0x80038020`).
        let mut player_leg_landed =
            face_ramp_landed || (had_player_leg && !id.player_leg_in_flight());
        // A box held for its press's own frame only (`HeldBox`) is gone by
        // the next pager call: the idle state after the dispatch clears it.
        if crate::world::narration::pager_draws_anew(&self.clock)
            && id.held_box.as_ref().is_some_and(|h| !h.until_next_line)
        {
            id.held_box = None;
        }

        // A box dismissed on this tick: the talk goes on in the same frame.
        let mut dismissed = false;
        // A box is open: tick the typewriter + route input.
        if let Some(panel) = id.panel.as_mut() {
            // The player's pad, unless the automatic press is counting.
            let live = legaia_engine_dialog::dialog::pager_reads_pad(self.dialog.auto_press);
            if panel.menu_active() && live {
                // The pager's cursor handler cues once when the cursor ends
                // the frame somewhere else (`0x801D9508..0x801D9514`).
                if panel.step_picker_cursor(up, down) {
                    self.push_sfx_cue(legaia_engine_dialog::dialog::PICKER_MOVE_CUE);
                }
            }
            // Whether the menu was already open BEFORE this frame's typewriter
            // tick. A prompt whose last row finishes typing on a frame the
            // confirm button is down must not commit on that same frame: the
            // player has not seen the options yet, and a held or mashed
            // confirm would silently pick option 0 - which on Tetsu's Rim Elm
            // record ("I want to hear about Biron") re-enters the same speech
            // and reads as an inescapable loop. Retail opens the picker in one
            // dialog-SM state (`0x11` / `0x12`, the box geometry animates first)
            // and reads the choice in the next, so the commit is always at
            // least one frame behind the open.
            let menu_was_open = panel.menu_active();
            // The pager runs once a game frame: a frame that outlasts its step
            // credits no pager call on the vsyncs past it (`FrameClock::frame_credited`).
            // A press over a typing page is this call's own
            // (`OwnedDialogPanel::confirm_while_typing`).
            // On retail's pad pipeline the press is the frame's edge word,
            // which the pager reads inside its call; the immediate pad keeps
            // the press for the call after, the frame the pipeline costs.
            let frame_pad = !self.toggles.immediate_pad && self.clock.game_tick_live;
            // A call the pager's rest returns on reads no press.
            let confirm = confirm && !self.dialog.pager_rest_blocks;
            let typed = confirm && live && frame_pad && panel.confirm_while_typing();
            // The pager is a list-0 actor: its call is the game frame's
            // (`pager_call_on_game_frame`).
            crate::world::narration::pager_call_on_game_frame(&self.toggles, &self.clock, panel);
            if self.clock.frame_credited && !self.dialog.pager_rest_blocks {
                panel.tick_at_auto_drawn(
                    self.clock.frame_step,
                    &mut self.dialog.auto_press,
                    &mut self.dialog.cursor_sprites,
                    confirm && live && !typed,
                    !frame_pad,
                );
            }
            // The pager's automatic press (`_DAT_80073F00`, op `4C 89`) is a
            // confirm the player did not make.
            // A press on the call that stored the wait was the typing
            // arm's (`OwnedDialogPanel::take_wait_entered`).
            let entered = panel.take_wait_entered() && frame_pad;
            let confirm = (confirm && live && !typed && !entered) || panel.take_auto_press();
            if confirm {
                if panel.menu_active() && (!menu_was_open || !panel.picker_takes_input()) {
                    // The menu opened this frame, or still slides in: show it,
                    // commit once the pager reads the choice (`dialog_picker_slide`).
                } else if panel.menu_active() {
                    // Commit the choice: apply the option's relative jump and
                    // resume the VM at the branch handler (its flag-sets /
                    // scene-change run before the reply box). A user choice is
                    // progress - clear the wrap map so menu records that
                    // re-emit their menu by jumping back still cycle.
                    self.push_sfx_cue(legaia_engine_dialog::dialog::PICKER_CONFIRM_CUE);
                    let choice = panel.picker_cursor();
                    let target = panel.picker().and_then(|pk| pk.jump_target(choice));
                    id.last_choice = Some(choice);
                    self.expansion_observe_choice(&id.bytecode, choice);
                    // A user choice is progress: clear the wrap map so a
                    // branch that jumps back over PCs this talk already ran
                    // is not read as a loop. A branch whose reply box is
                    // followed by the jump back (the izumi book-menu shape)
                    // ends the talk parked on that jump instead, and the next
                    // talk re-opens the menu - pinned by
                    // `a_menu_reply_parks_on_its_jump_back_and_the_next_talk_reopens_the_menu`.
                    id.visited.iter_mut().for_each(|v| *v = false);
                    match target {
                        Some(t) => id.pc = t,
                        None => id.done = true,
                    }
                    // The commit's own pager call goes on drawing the prompt's
                    // box (state `0` / `3` / `6` / `9`), and a `0x24`
                    // continuation keeps it up through the branch's opcodes.
                    // REF: FUN_801D84D0 (0x801D9530..0x801D95A4)
                    let continuation = panel.picker().map(|pk| pk.continuation);
                    let held = HeldBox::after_picker_commit(panel, continuation);
                    self.dialog.touch_hold = legaia_engine_field::dialog_state::TEXT_TOUCH_HOLD;
                    self.dialog.close_box(&held);
                    id.held_box = Some(held);
                    id.panel = None;
                    // The commit stores `0` / `3` / `6` / `9` like a page's
                    // press, so the dialog SM takes the chosen option's jump
                    // (`FUN_80038050`'s `0x27..0x2A` arm, a continue) and
                    // runs the branch's ops in the same call: `doman`'s quiz
                    // rings the record's `0x206` on the confirm's vsync.
                    // REF: FUN_80039B7C (0x80039BB4..0x80039BCC, 0x80039C84..0x80039C8C)
                    dismissed = true;
                } else if panel.is_done() {
                    // Plain box dismissed: the SM walks the cursor past the
                    // shown text (`legaia_mes::dialog_box::shown_text_end`),
                    // and the byte it stops on decides whether the talk goes
                    // on (`FUN_80038050`).
                    id.pc = legaia_mes::dialog_box::shown_text_end(&panel.bytes, panel.pc);
                    let post = panel.bytes.get(id.pc).map(|b| b & 0x7F);
                    let held = HeldBox::after_press(panel, post);
                    self.dialog.touch_hold = legaia_engine_field::dialog_state::TEXT_TOUCH_HOLD;
                    self.dialog.close_box(&held);
                    id.held_box = Some(held);
                    id.panel = None;
                    end_talk_at_post_box_byte(&mut id);
                    dismissed = true;
                } else if panel.is_waiting_for_input() {
                    // Page break inside a multi-page conversation (`0x24` /
                    // `0x48` / implicit next lead): turn the page in the same
                    // panel instead of tearing the window down. Mark the new
                    // page's row leads in the wrap map so a tail that jumps
                    // back onto one of them still reads as a wrap.
                    if frame_pad {
                        panel.advance_page_in_call(self.clock.frame_step);
                    } else {
                        panel.advance_page();
                    }
                    if panel.is_done() {
                        id.pc = legaia_mes::dialog_box::shown_text_end(&panel.bytes, panel.pc);
                        let post = panel.bytes.get(id.pc).map(|b| b & 0x7F);
                        let held = HeldBox::after_press(panel, post);
                        self.dialog.touch_hold = legaia_engine_field::dialog_state::TEXT_TOUCH_HOLD;
                        self.dialog.close_box(&held);
                        id.held_box = Some(held);
                        id.panel = None;
                        end_talk_at_post_box_byte(&mut id);
                        dismissed = true;
                    } else {
                        for lead in panel.row_leads() {
                            if lead < id.visited.len() {
                                id.visited[lead] = true;
                            }
                        }
                    }
                } else {
                    // Still typing or scrolling: the pager's skip latch
                    // completes the page (`legaia_engine_dialog::dialog_window`).
                    if !panel.opening_call_now() {
                        panel.confirm_while_typing();
                    }
                }
            }
            // The SM that sees the box done runs on into the record's ops in
            // the same call (the prop runner's note,
            // `World::step_prop_interaction`); a talk the byte after the box
            // ends goes through the next call's end path as before.
            // REF: FUN_80039B7C (0x80039C5C..0x80039C8C, 0x80039D64..0x80039E14)
            if !(dismissed && !id.done) {
                self.dialog.inline = Some(id);
                return;
            }
        }

        // The dialog SM runs from the talker's actor tick, once per game
        // frame (`FrameClock::script_slice_due`): between two game frames
        // the record's ops wait. The box above reads the pad every vsync.
        // REF: FUN_8002519C, FUN_80039B7C
        if !self.clock.script_slice_due() {
            self.dialog.inline = Some(id);
            return;
        }

        // No box open: step the VM until the next text segment or an end.
        // Expose the record's NPC slot so the host's `0x4C 0x51` NPC-run hook
        // can route the prologue's walk ops to the interacted actor.
        self.dialog.stepping_inline_npc = id.npc_slot;
        self.dialog.stepping_inline = true;
        // A talk runs on the touched actor's own context (retail's dialog SM
        // `FUN_80039B7C` dispatches the actor's record against its own
        // record), so its own-context `2B` / `2C` / `2D` ops read and write
        // the actor's `+0x62` anim-control word - the word its clip cursor
        // ticks under. That is what plays a treasure chest's lid once
        // (`2C 01` unhold, `2B 03` clamp, `2D 08` wait for the end latch)
        // before its item box opens. Bridged in for the slice, written back
        // after it.
        let npc_flag_slot = id
            .npc_slot
            .filter(|_| id.prop_anchor.is_none())
            .filter(|&slot| self.npc_clip_cursor_bound(slot));
        let npc_clip_bound = npc_flag_slot.is_some();
        if let Some(slot) = npc_flag_slot
            && let Some(ch) = self
                .field_vm
                .channels
                .iter()
                .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
        {
            id.ctx.local_flags = ch.ctx.local_flags;
        }
        let mut host = FieldHostImpl { world: self };
        let mut budget = INLINE_DIALOGUE_STEP_BUDGET;
        while budget > 0 {
            budget -= 1;
            let b = id.bytecode.get(id.pc).copied().unwrap_or(0);
            // The talker's own turn in flight (see `InlineDialogue::own_turn`).
            // The dispatcher's halted-target test is on the extended-op path
            // only (`0x801DE88C` branches a plain op past it), so plain ops and
            // text leads run; an op aimed at the talker by its own id waits, as
            // does another halt-acquire on it. A `4A` here counts on the same
            // `+0x54` as the leg, so the turn runs twice as fast, and the
            // terminal frame zeroes the wait (`0x80037FFC`). A retail capture
            // of `town01` `P1[46]+0x69` (`4C 85 1C 00 F8`, `4A 20 00`) lands
            // the turn at +12 vsyncs and opens the box at +44. A wait that
            // ends first zeroes the turn's count the same way
            // (`super::wait_on_leg_count`).
            // REF: FUN_801DE840 (0x801DE88C, 0x801DE90C..0x801DE944), FUN_8003774C
            if let Some(slot) = id.own_turn {
                let npcs = &mut host.world.npcs;
                if npcs.face_legs.contains_key(&slot)
                    || npcs.glide_legs.contains_key(&slot)
                    || npcs.rotate_legs.contains_key(&slot)
                {
                    let on_self = b & 0x80 != 0
                        && vm::field::peek_extended(&id.bytecode, id.pc).is_some_and(|t| {
                            let view = host.world.channel_view();
                            legaia_engine_field::field_channels::resolve_target(view, t)
                                .is_some_and(|ci| {
                                    !view[ci].object_bind && view[ci].placement_index as u8 == slot
                                })
                        });
                    let re_acquire = matches!(b, 0x37 | 0x38 | 0x41 | 0x43 | 0x47)
                        || legaia_engine_field::inline_dialogue::TalkFaceRamp::from_own_acquire(
                            &id.bytecode,
                            id.pc,
                        )
                        .is_some();
                    // `33 0A` spins on the bit the leg holds (`0x801DEE2C..`).
                    let spins = b == 0x33 && id.bytecode.get(id.pc + 1) == Some(&0x0A);
                    if on_self || re_acquire || spins {
                        break;
                    }
                    if b == 0x4A {
                        let delta = host.world.clock.script_frame_delta();
                        let target = id
                            .bytecode
                            .get(id.pc + 1..id.pc + 3)
                            .map_or(0, |t| u16::from_le_bytes([t[0], t[1]]));
                        let npcs = &mut host.world.npcs;
                        let count = npcs
                            .face_legs
                            .get_mut(&slot)
                            .map(|ramp| &mut ramp.accum)
                            .or(npcs
                                .rotate_legs
                                .get_mut(&slot)
                                .map(|leg| &mut leg.state.op_accum))
                            .or(npcs
                                .glide_legs
                                .get_mut(&slot)
                                .map(|leg| &mut leg.state.op_accum));
                        if let Some(count) = count {
                            id.ctx.wait_accum = *count as i16;
                            *count = super::wait_on_leg_count(*count, delta, target);
                        }
                    }
                } else {
                    id.own_turn = None;
                    id.ctx.flags &= !0x400;
                    id.ctx.wait_accum = 0;
                }
            }
            // A player leg in flight holds the player's `0x400` and the
            // talker's own. The dispatcher refuses an extended op aimed at
            // either, the halt-acquire arms refuse the talker's own next leg,
            // and `33 0A` spins on the bit; plain ops, text and ops aimed at
            // anyone else run on. `doman` `P1[15]` turns Vahn
            // (`B8 F8 85 0F`) and seats its two helpers in the same frame,
            // and walks all three at once. The record's end waits for the
            // landing, since the runner carries the leg.
            // The face-at acquire of the player (`CC F8 85|8E|8F`) raises both
            // bits too (`0x801E21B4..0x801E21CC`): `tunnelc` `P1[4]` (Xain)
            // turns Vahn over `0C` frames and its next op names Xain himself
            // (`AC 0C 07`), so his clip waits for the turn. That turn outlives
            // the talk on the player's own tick, so the end does not wait.
            // REF: FUN_801DE840 (0x801DE88C, 0x801DE90C..0x801DE944, 0x801DEEB0..0x801DEED8,
            // 0x801E21B4..0x801E21CC)
            if player_leg || id.face_ramp.is_some() {
                let refused = b & 0x80 != 0
                    && vm::field::peek_extended(&id.bytecode, id.pc).is_some_and(|t| {
                        t == legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET
                            || (id.npc_slot.is_some()
                                && id.prop_anchor.is_none()
                                && host.world.placement_slot_for_target(t) == id.npc_slot)
                    })
                    && !(b == 0xB2 && id.bytecode.get(id.pc + 2) == Some(&0x0A));
                let own_leg = matches!(b, 0x37 | 0x41 | 0x47)
                    || (b == 0x38
                        && id
                            .bytecode
                            .get(id.pc + 2)
                            .is_some_and(|&op1| op1 & 0x7F != 0))
                    || legaia_engine_field::inline_dialogue::TalkFaceRamp::from_own_acquire(
                        &id.bytecode,
                        id.pc,
                    )
                    .is_some();
                let spins = b == 0x33 && id.bytecode.get(id.pc + 1) == Some(&0x0A);
                let ends = player_leg && (b == 0x21 || (b & 0x7F < 0x20 && b != 0x1F));
                if refused || own_leg || spins || ends {
                    break;
                }
            }
            // A crawl in the talk (`4C 80 N` on the talker, `CC <tt> 80 N` on
            // another context): the op's arm halt-acquires its target and
            // allocates the roller `FUN_80037174` over the `N` pages that
            // follow, and the record walks on past them
            // (`0x801E1ECC..0x801E1FBC`). The read-a-letter talks (`bylon`
            // `P1[47]`, `dolk` `P1[27]`, `retock` `P1[33]`) dim the screen,
            // roll the letter and wait for it on `33 0A`, the bit the roller
            // clears as it retires its last page. Stepped as a plain op the
            // child records went to the actor pool, no roller rolled, and the
            // talk ended on the halt-bit test with the dim left up.
            // REF: FUN_801DE840 (0x801E1ECC..0x801E1FBC), FUN_80037174
            if let Some(block) = legaia_scene_formats::cutscene_text::crawl_at(&id.bytecode, id.pc)
            {
                // One roller at a time: a crawl still scrolling holds the
                // next one at its op.
                if host.world.cutscene_narration_active() {
                    break;
                }
                if id.pc < id.visited.len() {
                    id.visited[id.pc] = true;
                }
                if let Some(seed) = host
                    .world
                    .cutscene
                    .narration_seed
                    .config_op_before(&id.bytecode, id.pc)
                {
                    host.world.cutscene.narration_seed = seed;
                }
                let pages = block
                    .pages
                    .iter()
                    .map(|p| host.world.narration_page_text(&p.raw))
                    .collect();
                host.world.open_cutscene_narration_on(pages, block.target);
                if block.target == legaia_scene_formats::cutscene_text::OWN_CONTEXT_CRAWL {
                    id.ctx.flags |= 0x400;
                }
                id.crawl = Some(block.target);
                id.pc = block.byte_span().1;
                continue;
            }
            // The halt-bit test the crawl's opener waits on: parked while the
            // roller runs, through once it has retired its last page.
            if let Some(target) = id.crawl {
                let waits = if target == legaia_scene_formats::cutscene_text::OWN_CONTEXT_CRAWL {
                    b == 0x33 && id.bytecode.get(id.pc + 1) == Some(&0x0A)
                } else {
                    b == 0xB3
                        && id.bytecode.get(id.pc + 1) == Some(&target)
                        && id.bytecode.get(id.pc + 2) == Some(&0x0A)
                };
                if !host.world.cutscene_narration_active() {
                    // The retirement frees the talker's own context; a
                    // channel target is freed by the world's release.
                    if target == legaia_scene_formats::cutscene_text::OWN_CONTEXT_CRAWL {
                        id.ctx.flags &= !0x400;
                    }
                    id.crawl = None;
                } else if waits {
                    break;
                }
            }
            // Retail SM transition test: a byte with `& 0x7F < 0x20` is a text
            // lead (`0x1F`) or a terminator (`0x00..0x1E`), not an opcode.
            if b & 0x7F < 0x20 {
                if b == 0x1F {
                    // Reached a text segment. A prologue (if any) selected it, so
                    // retire the fallback and open the box here.
                    id.fallback_segment_pc = None;
                    // Mark the segment's own PC as executed. Text segments used
                    // to be left unmarked - only opcode bytes were - and that
                    // made the pass-end detector below structurally unable to
                    // fire on the commonest retail shape: a conversation whose
                    // tail jumps **back onto a text segment**. Rim Elm alone has
                    // four such placements, and each one replayed its line
                    // without limit, which is what an unescapable looping NPC
                    // conversation is. The check needs "have I shown this box
                    // already", and a box is identified by its `0x1F` PC.
                    if id.pc < id.visited.len() {
                        id.visited[id.pc] = true;
                    }
                    // Same name-escape resolution as the prop-interaction and
                    // cutscene panels; this is the main NPC-talk path.
                    // The next line loads into the pager (state `4` -> `5`),
                    // which takes over a held box's rows.
                    // A line reached in its press's own call has drawn
                    // nothing yet: the pager's call ahead of it drew the box
                    // the press dispatched, which stays up for that frame.
                    let held = id.held_box.take();
                    id.held_box = held.clone().filter(|h| dismissed && !h.until_next_line);
                    let mut panel = legaia_engine_field::inline_dialogue::HeldBox::next_line_panel(
                        held,
                        &id.bytecode,
                        id.pc,
                    );
                    panel.substitutions = host.world.dialog_substitutions(&id.bytecode);
                    host.world.apply_dialog_window_format(&mut panel);
                    host.world.seat_opening_pager_call(&mut panel);
                    // The SM's state-1 arm: a context on a text byte snaps
                    // its talker toward the player.
                    // REF: FUN_80039B7C (`0x80039F38..0x80039F80`)
                    if let Some(slot) = id.npc_slot.filter(|_| id.prop_anchor.is_none()) {
                        host.world.snap_talker_to_player(slot);
                    }
                    // The panel types the whole packed box (up to 3 rows), so
                    // every row lead counts as shown for the wrap detector,
                    // not just the first.
                    for lead in panel.row_leads() {
                        if lead < id.visited.len() {
                            id.visited[lead] = true;
                        }
                    }
                    id.panel = Some(panel);
                    break;
                }
                // A non-`0x1F` terminator before any box opened: if a prologue
                // fallback is pending, resume at the first segment (so the box
                // still shows); otherwise the conversation ends.
                if !id.resumed
                    && let Some(fb) = id.fallback_segment_pc.take()
                {
                    id.pc = fb;
                    continue;
                }
                id.done = true;
                break;
            }
            if id.pc < id.visited.len() {
                if !id.visited[id.pc] && std::env::var_os("LEGAIA_DIAG_TIMELINE").is_some() {
                    eprintln!(
                        "DIAG talk: world frame {} pc {:#06x} bytes {:02x?}",
                        host.world.frame,
                        id.pc,
                        &id.bytecode[id.pc..(id.pc + 8).min(id.bytecode.len())]
                    );
                }
                id.visited[id.pc] = true;
            }
            // An op-`0x45` beat in the talk: a CONFIGURE (`op0 & 0xC0 == 0`)
            // stages the talk's own shot, an APPLY (`0xC0`) hands it back.
            // `town0c` P1[24], Mei meeting Noa, frames the room from beside
            // the bed with three snaps and a glide inside the talk.
            if b & 0x7F == 0x45 {
                let op0_at = id.pc + if b & 0x80 != 0 { 2 } else { 1 };
                match id.bytecode.get(op0_at).map(|op0| op0 & 0xC0) {
                    Some(0x00) => id.staged_shot = true,
                    Some(0xC0) => id.staged_shot = false,
                    _ => {}
                }
            }
            // The `0x80`-prefix target byte, when this op carries one. Retail
            // resolves it through `FUN_8003C83C` to *another actor's* record -
            // `0xF8` to the live player (`_DAT_8007C364`), anything else by an
            // actor-list walk on `ctx[+0x50]` - and then runs the op against
            // that record's words, not the dispatching one's.
            // The talker naming itself on a clip or clip-word op (`A2 18 10`,
            // `AD 18 08` from flat `0x18`) resolves to the record's own actor,
            // so it is the plain op: the clip binds on the placement's own
            // cursor and the end latch is that clip's.
            let named = (b & 0x80 != 0)
                .then(|| vm::field::peek_extended(&id.bytecode, id.pc))
                .flatten();
            let own_named_clip = npc_clip_bound
                && matches!(b, 0xA2 | 0xAB..=0xAD)
                && named.and_then(|t| host.world.placement_slot_for_target(t)) == npc_flag_slot;
            let ext_target = named.filter(|_| !own_named_clip);
            // A record spawn (`44`) or a mode-24 door warp (`3E` with
            // `op0 >= 100`) is the pass's effect: the raw `0x21` after it is
            // the real end, never a prologue that failed to reach its box.
            // Each casino seat (`koin1` P1[51..=56]) warps with no box and
            // parks on the `21` at `+0x78`; the system script's loop then
            // re-engages it (`B1 3F..44 08` off flags `0x433..0x435` /
            // `0x4B6..0x4B8`), resuming at `+0x79`: the wash clear
            // (`34 01 FF FF FF 00 00`, `34 01 00 00 00 1E 00`) and the
            // stand-up. Falling back to the first segment there opened the
            // cabinet's refusal line over a field still under the
            // subtractive white wash - a black screen behind a "You don't
            // have any tokens" box after every exit.
            if b == 0x44 || (b == 0x3E && id.bytecode.get(id.pc + 1).is_some_and(|&op0| op0 >= 100))
            {
                id.spawned = true;
            }
            // Inside a halt window the player carries `0x400`, and the
            // dispatcher's halted-target early-out (`0x801DE90C..0x801DE940`)
            // returns an extended op aimed at it at its own PC: the dialog SM
            // sees a PC that did not move and retries next frame.
            if id.face_ramp.is_some()
                && ext_target == Some(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET)
            {
                break;
            }
            // The talker's own face-at (`4C 85|8E|8F <lo> <hi> <bind>`, no
            // target byte): retail's acquire arm resolves the context itself
            // (`s5 = ctx`), raises the talker's own `0x400` and advances by
            // five (`0x801E2148..0x801E21DC`); the talker's actor tick then
            // runs the walk kernel's FaceTarget leg (`0x8003BD44..0x8003BD50`),
            // whose terminal frame clears the bit (`0x80038004`). The leg is
            // armed here so the talker turns, and the op runs on the stand-in
            // context below, which takes the bit; `InlineDialogue::own_turn`
            // holds the record until the leg lands (the hold at the top of
            // this loop). `rayman` `P1[6]` (Kina) turns this way before her
            // "Follow me!" beat.
            // REF: FUN_801DE840 (0x801E2148..0x801E21DC), FUN_8003774C, FUN_8003BC08
            if let Some(slot) = host.world.dialog.stepping_inline_npc
                && let Some(ramp) =
                    legaia_engine_field::inline_dialogue::TalkFaceRamp::from_own_acquire(
                        &id.bytecode,
                        id.pc,
                    )
            {
                host.world.npcs.rotate_legs.remove(&slot);
                host.world.npcs.face_legs.insert(slot, ramp);
                id.ctx.wait_accum = 0;
                id.own_turn = Some(slot);
            }
            // The talker's own budgeted turn (`38 <op0> <op1>`, no target
            // byte, `op1 & 0x7F != 0`): the halt-acquire arm raises the
            // context's own `0x400` and advances by three (`li s7,3` at
            // `0x801DEEFC`), and the walk kernel's RotateToAngle leg turns
            // the talker until its terminal frame clears the bit; meanwhile
            // the dispatcher prologue refuses the context's every op. Run on
            // the stand-in context, the bit had nothing to clear it and the
            // record's `33 0A` verify behind the op ended the talk: Terra's
            // last cave01 talk (`P1[2]` `+0x15A2`, `38 02 16` / `33 0A`)
            // stopped there, short of the `50 13` join and `51 69`.
            // REF: FUN_801DE840 (case 0x38, 0x801DEEFC), FUN_8003774C (case 0x38)
            if b == 0x38
                && let Some(slot) = host.world.dialog.stepping_inline_npc
                && let (Some(&op0), Some(&op1)) =
                    (id.bytecode.get(id.pc + 1), id.bytecode.get(id.pc + 2))
                && op1 & 0x7F != 0
            {
                id.pc += 3;
                id.park_frames = 0;
                host.world.arm_npc_rotate_leg(slot, op0, op1);
                id.ctx.flags |= 0x400;
                id.ctx.wait_accum = 0;
                id.own_turn = Some(slot);
                continue;
            }
            // A halt-acquire of a placement (`CC <id> 85|8E|8F <lo> <hi>
            // <bind>`): the target's walk kernel turns it toward the bind
            // while the talk runs on past the op, as in a cutscene record
            // (`World::face_leg_npc`). Run on the stand-in context it turned
            // nobody: the talk's "Noa looks at Vahn" beats stood still.
            // REF: FUN_801DE840 (0x801E2148..0x801E21DC), FUN_8003774C (the 0x4C arm)
            // A cross-context `B8 <id> ..` turn lands on `<id>` the same way;
            // stepped on the talk's context it turned the talker instead.
            // The player's own legs (`C7 F8 ..` walk-to-tile, `B8 F8 ..`
            // turn): `FUN_8003C83C` resolves `0xF8` to the player, so the
            // walk kernel moves and turns the player while the record runs
            // on. Stepped on the talker's context instead, the
            // player stayed wherever the touch found them and the casino
            // seats (`koin1` P1[51..=56]: walk to the stool tile, turn to
            // the cabinet, `A2 F8 05` sit) played the sit clip off the
            // stool.
            // REF: FUN_801DE840 (0x801DEE90..0x801DEF24, 0x801DEFC0..0x801DF054)
            if ext_target == Some(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET)
                && let Some(next_pc) = host.world.arm_talk_player_leg(&mut id)
            {
                if id.pc < id.visited.len() {
                    id.visited[id.pc] = true;
                }
                id.pc = next_pc;
                id.park_frames = 0;
                if id.player_leg_in_flight() {
                    // The arm zeroes the caller's `+0x54` (`0x801DEF0C`).
                    id.ctx.wait_accum = 0;
                    player_leg = true;
                    // The kernel takes the leg's first step in the arming
                    // frame.
                    if host.world.clock.game_tick_live && host.world.clock.script_frame_delta() > 0
                    {
                        host.world.step_talk_player_legs(&mut id);
                        player_leg_landed |= !id.player_leg_in_flight();
                    }
                }
                continue;
            }
            // A placement the talk set walking carries `0x400` until the
            // kernel lands it, and the dispatcher prologue returns any
            // cross-context op aimed at it at its own PC: the talk retries
            // next frame. `town0c` `P1[21]` (the queen-bee beat) sends
            // `C1 3B 02 46` then `C1 3B 02 41`, and the second leg starts
            // where the first one landed. A turn the talk set going holds
            // its placement the same way: the halt-acquire arm of `B8 <id>`
            // and the `CC <id> 85` face-at raise the same `0x400`.
            // REF: FUN_801DE840 (0x801DE90C..0x801DE944)
            // The halt-clear `B2 <id> 0A` is the op's one carve-out
            // (`0x801DE90C..0x801DE944`).
            let halt_clear = b == 0xB2 && id.bytecode.get(id.pc + 2) == Some(&0x0A);
            let walking_target = ext_target
                .and_then(|t| host.world.placement_slot_for_target(t))
                .filter(|slot| !halt_clear && host.world.npc_leg_in_flight(*slot));
            if walking_target.is_some() {
                break;
            }
            // The talker naming itself (`B8 18 82 14` from flat `0x18`) turns
            // on its own `+0x54`, which a `4A` behind it shares.
            if b == 0xB8
                && let Some(slot) = host.world.dialog.stepping_inline_npc
                && ext_target.and_then(|t| host.world.placement_slot_for_target(t)) == Some(slot)
                && let (Some(&op0), Some(&op1)) =
                    (id.bytecode.get(id.pc + 2), id.bytecode.get(id.pc + 3))
                && op1 & 0x7F != 0
            {
                if id.pc < id.visited.len() {
                    id.visited[id.pc] = true;
                }
                id.pc += 4;
                id.park_frames = 0;
                host.world.arm_npc_rotate_leg(slot, op0, op1);
                id.ctx.flags |= 0x400;
                id.ctx.wait_accum = 0;
                id.own_turn = Some(slot);
                continue;
            }
            // So does its own-id face-at: `jiji` `P1[1]` (flat `0xC`) runs
            // `CC 0C 85 1E 00 F8` / `4A 2D 00`, and retail opens the box 60
            // vsyncs after the acquire, not 76.
            if b == 0xCC
                && let Some(slot) = host.world.dialog.stepping_inline_npc
                && ext_target.and_then(|t| host.world.placement_slot_for_target(t)) == Some(slot)
                && let Some((_, ramp)) =
                    legaia_engine_field::inline_dialogue::TalkFaceRamp::from_npc_acquire(
                        &id.bytecode,
                        id.pc,
                    )
            {
                if id.pc < id.visited.len() {
                    id.visited[id.pc] = true;
                }
                id.pc += 6;
                id.park_frames = 0;
                host.world.npcs.rotate_legs.remove(&slot);
                host.world.npcs.face_legs.insert(slot, ramp);
                id.ctx.flags |= 0x400;
                id.ctx.wait_accum = 0;
                id.own_turn = Some(slot);
                continue;
            }
            if let Some(next_pc) = host.world.run_placement_facing_op(&id.bytecode, id.pc) {
                if id.pc < id.visited.len() {
                    id.visited[id.pc] = true;
                }
                id.pc = next_pc;
                id.park_frames = 0;
                continue;
            }
            // A compass walk aimed at a placement (`B7` / `C1 <id> b0 b1`):
            // the arm seats the op on the target's `+0x94`, raises its
            // `0x400` and advances the record past the op (`s7 = 3` plus the
            // target byte). Run on
            // the talk's stand-in context it walked nobody.
            // REF: FUN_801DE840 (0x801DEE90..0x801DEF1C), FUN_8003774C (the 0x37 / 0x41 arm)
            if matches!(b, 0xB7 | 0xC1)
                && let Some(slot) = ext_target.and_then(|t| host.world.placement_slot_for_target(t))
                && let Some((body0, body1, rate)) =
                    super::field_channels::compass_walk_operands(&id.bytecode, id.pc)
            {
                host.world.arm_npc_compass_leg(slot, body0, body1, rate);
                if host.world.dialog.stepping_inline_npc == Some(slot) {
                    id.ctx.flags |= 0x400;
                    id.ctx.wait_accum = 0;
                    id.own_turn = Some(slot);
                }
                if id.pc < id.visited.len() {
                    id.visited[id.pc] = true;
                }
                id.pc += 4;
                id.park_frames = 0;
                continue;
            }
            // A walk-to-tile aimed at a placement (`C7 <id> <tx> <tz> <mode>`):
            // the walk kernel moves the TARGET toward the tile and the record
            // runs on past the op (`s7 = 4` in the delay slot at `0x801DF030`;
            // as for every target). On the talk's stand-in
            // context it walked nobody: `rayman`'s and `doman`'s talks stage
            // their helpers this way.
            // REF: FUN_801DE840 (0x801DEFC0..0x801DF054), FUN_8003774C (case 0x47)
            if b == 0xC7
                && ext_target.is_some()
                && let Some(next_pc) = host.world.run_placement_motion_op(&id.bytecode, id.pc)
            {
                if id.pc < id.visited.len() {
                    id.visited[id.pc] = true;
                }
                id.pc = next_pc;
                id.park_frames = 0;
                continue;
            }
            // A cross-context `B1` / `B2 <id> <bit>`: the dispatcher prologue
            // swaps the resolved actor into `s5`, so the write lands on the
            // TARGET's `+0x10`. The class bits are read off that word every
            // frame (`0x20000000` the height law, `0x200000` the shadow drop,
            // `0x1000000` the clip bank), and raising bit 8 engages the target
            // the same way the system script's write does. Run on the talk's
            // stand-in context it reached nobody: `bubu1`'s and `balden`'s
            // talks hide their helpers and hand the scene over this way. The
            // retire (bit 3) is `field_step_routed`'s and the halt bit (bit
            // 10) stays with the stand-in; a talker naming itself keeps its
            // own context.
            // REF: FUN_801DE840 (cases 0x31 / 0x32, 0x801DE894..0x801DE8B4), FUN_8003C83C
            if matches!(b, 0xB1 | 0xB2)
                && let Some(target) = ext_target
                && let Some(&bit) = id.bytecode.get(id.pc + 2)
                && !matches!(bit & 0x1F, 3 | 0xA)
                && host.world.placement_slot_for_target(target)
                    != host.world.dialog.stepping_inline_npc
                && host.world.poke_channel_cflag(b, target, bit & 0x1F)
            {
                // Handing the scene to another context is the pass's effect,
                // like a record spawn: the raw `0x21` after it is the real
                // end, not a prologue that failed to reach its box. `uru`'s
                // sleepers (`P1[7..=14]`) tick a counter, raise `B1 2E 08`
                // and end, and the spirit `P1[25]` speaks; falling back to
                // the talker's first segment opened the sleeper's own line
                // over the spirit's.
                if b == 0xB1
                    && bit & 0x1F == 8
                    && host.world.placement_slot_for_target(target).is_some()
                {
                    id.spawned = true;
                }
                if id.pc < id.visited.len() {
                    id.visited[id.pc] = true;
                }
                id.pc += 3;
                id.park_frames = 0;
                continue;
            }
            // `A2 <target> <clip>` - a cross-context ExecMove. Retail writes
            // the target's `+0x5C` and calls the anim tick, which re-points its
            // `+0x4C` clip pointer and zeroes its cursor; the port binds the
            // target's clip cursor in the bank, which is what the following
            // `AC <target> 08` / `AD <target> 08` end-latch spin then waits on.
            // For the player the windowed / browser hosts additionally draw the
            // gesture off `World::locomotion.player_move_cues` (moves 1/2 are the
            // locomotion clips their own controller already animates).
            if (b & 0x7F) == 0x22
                && let Some(target) = ext_target
                && let Some(&move_id) = id.bytecode.get(id.pc + 2)
            {
                if target == legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET {
                    let was = host.world.props.bank.actor_clip(target).map(|a| a.anim_id);
                    host.world.bind_player_script_clip(move_id);
                    // The op's own consumer call (`jal 0x800204F8` at
                    // `0x801DEAB4`) re-points the clip and steps it, and the
                    // player's tick ran ahead of the touched record in the
                    // frame's walk: the poked clip takes this frame's step
                    // at the op. `retock`'s innkeeper nods the player with
                    // `A2 F8 04` and retail's cursor reads `16` (rate `8`,
                    // step `2`) on the op's frame, so the `AD F8 08` spin
                    // behind it releases seven frames later, not eight.
                    // REF: FUN_801DE840 (0x801DEAAC..0x801DEAB4), FUN_800204F8
                    let grid = host.world.clock.script_frame_delta();
                    if host.world.clock.game_tick_live
                        && grid > 0
                        && was != Some(move_id)
                        && let Some(a) = host.world.props.bank.actor_clip_mut(target)
                    {
                        a.tick_scaled(grid);
                    }
                    // The drawn clip takes the same consumer call, as a
                    // spawned record's poke does (`World::step_spawned_slice`).
                    host.world.clear_player_clip_end_latch();
                    let pick = host.world.field_player_script_clip(move_id);
                    host.world.seat_player_poked_party_clip(&pick);
                } else {
                    let fallback = host.world.player_clip_frames_hint();
                    host.world
                        .props
                        .bank
                        .bind_actor_clip(target, move_id, fallback);
                }
            }
            // Bind the poked actor's `+0x62` into the executing context for the
            // clip-control ops, and mirror it back after - the same discipline
            // `World::step_prop_interaction` runs a prop's whole record under,
            // narrowed to the one word a cross-context op reaches. Without it a
            // conversation's `AC F8 08` would clear a latch on the NPC record's
            // own flag word and its `AD F8 08` would wait on a bit nothing
            // writes.
            //
            // A field NPC never poked with a clip gets its cursor on first use
            // ([`legaia_engine_scene::field_env::PropAnimBank::actor_clip_or_live`]). Any
            // other target the port has no cursor for falls through to the
            // record's own word - the op has to land somewhere, and the
            // spin's timeout net covers the rest.
            // A cross-context morph op on another placement (`CB <id> ..`
            // arming its VDF lanes, and the `AB` / `AC` / `AD <id>` envelope
            // bits `10..=15` of its `+0x62` once it carries a morph): the
            // dispatcher prologue swaps the resolved actor into `s5`, so the
            // arm writes the TARGET's lanes, gate and envelope word, and the
            // ramp envelope that raises ADVANCE (`0x800`) reads them there.
            // Run on the talk's stand-in, the lanes went nowhere and the
            // `AD <id> 0B` spin waited on a bit nothing raises: `ropeway`'s
            // ruins report (`P1[45]`) parked on its first page wait until
            // the spin net ended it, with the player still on the vision
            // seat and the record's `A3 F8 A2 DD` walk-back unrun.
            // REF: FUN_801DE840 (0x801DE894..0x801DE8B4, the op-0x4B arm
            // 0x801E0820..0x801E08C0), FUN_80020740, FUN_8003C83C
            let morph_target = host
                .world
                .talk_morph_word_channel(&id.bytecode, id.pc)
                .filter(|&ci| {
                    let c = &host.world.field_vm.channels[ci];
                    c.object_bind
                        || Some(c.placement_index)
                            != host.world.dialog.stepping_inline_npc.map(usize::from)
                });
            // An actor-word op aimed at a **placed object** (a partition-0
            // door or prop) lands on that object's words, as the prop runner
            // and the spawned-record slice step it: its clip-control word
            // `+0x62` (`AB` / `AC` / `AD`, `CC <id> 35|36`), its rate `+0x6A`
            // (`CC <id> 41`) and the clip-cursor test `CC <id> 8C` (`+0x68`).
            // `bylon`'s West Voz monk (`P1[33]`, engaged by the hall door
            // `P0[19]`'s `B1 44 08`) tests the door's cursor with
            // `CC 13 8C 06 00` and, while the door stands shut, swings it
            // (`AC 13 07`, `AC 13 01`, `AB 13 03`, `B1 13 00`), sets `0x2A0`
            // and waits on `P0[15]`'s end latch (`AD 0F 08`). Stepped on the
            // talker's context, the test read the monk's own idle clip -
            // mostly off frame 0, so the talk ended at the `21` without
            // `0x2A0` and every push into the door re-engaged him - and when
            // it did take the skip the door dropped its collision but never
            // swung, and the talk parked on a latch nothing raised.
            // REF: FUN_801DE840 (0x801DE894..0x801DE8B4, 0x801E23EC), FUN_8003C83C, FUN_800204F8
            let object_target = ext_target
                .filter(|_| morph_target.is_none())
                .filter(|_| {
                    crate::world::prop_interact::is_talk_object_word_op(&id.bytecode, id.pc)
                })
                .and_then(|t| host.world.cross_context_object_prop(t));
            // A clip-word op on another placement whose clip the world plays
            // moves that actor's own `+0x62`, and an `AD <id> 08` waits on
            // the latch its own clip raises. The bank's stand-in cursor
            // skips a re-bind of the id it holds, while op `0x22` always
            // restarts (`+0x5E = 0xFFFE`, `0x801DEAAC`): the Genesis Tree
            // talk (`vozz` `P1[7]`) takes actor `6` from party clip `9` to
            // scene clip `9` (`B2 06 18`, `A2 06 09`), and on the stand-in
            // its gesture was over as it began, then took twice its length
            // on the way back.
            // REF: FUN_801DE840 (0x801DEA9C..0x801DEAB8), FUN_800204F8
            let clip_word_target = (matches!(b, 0xAB..=0xAD)
                && morph_target.is_none()
                && object_target.is_none())
            .then(|| crate::world::prop_interact::npc_word_op_slot(host.world, &id.bytecode, id.pc))
            .flatten()
            .filter(|&slot| Some(slot) != id.npc_slot && host.world.npc_clip_cursor_bound(slot));
            let mut saved_local_flags = id.ctx.local_flags;
            let bound = ext_target
                .filter(|_| morph_target.is_none() && object_target.is_none())
                .filter(|_| clip_word_target.is_none())
                .filter(|_| matches!(b & 0x7F, 0x2B..=0x2D))
                .filter(|&target| {
                    let hint = host.world.player_clip_frames_hint();
                    let flags = if target == legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET {
                        Some(host.world.props.bank.player_clip(hint).flags)
                    } else if let Some(live) = host.world.npc_live_clip_for_target(target) {
                        // A field NPC never poked with a clip: its own
                        // looping cursor stands in, as the player's does.
                        Some(
                            host.world
                                .props
                                .bank
                                .actor_clip_or_live(target, live, hint)
                                .flags,
                        )
                    } else {
                        host.world.props.bank.actor_clip(target).map(|a| a.flags)
                    };
                    match flags {
                        Some(f) => {
                            id.ctx.local_flags = f;
                            true
                        }
                        None => false,
                    }
                });
            // A cross-context HALT-ACQUIRE (`4C 85` / `4C 8E` / `4C 8F` behind
            // an `0x80` target byte) suspends the TARGET, and for the player
            // target also the calling record, then advances the caller by its
            // width (the arm `0x801E2148..0x801E21DC`, jump-table `0x801CEF48`
            // entries `5` / `0xE` / `0xF`; `s7 = 0` is the refusal,
            // `beqz s7` at `0x801E21D0`, taken for a target already carrying
            // `0x400` while the scene word `*(_DAT_801C6EA4) + 8` is `0`,
            // `0x801E2168..0x801E218C`). The runner hands the op the record's
            // own context as a stand-in for the target, so the halt bit the
            // acquire sets lands on the stand-in, and the dispatcher's
            // halted-target early-out (`0x801DE90C..0x801DE940`: an extended
            // op whose target carries `+0x10 & 0x400` returns at its own PC
            // unless that scene word is non-zero or the caller's `+0x50` is
            // `0xFB`) would then turn every later cross-context op of the talk into a
            // `Halt` - `retock`'s innkeeper opens with `CC F8 85` and never
            // reached its gold gate. Retail's halt is a window, not a stall:
            // the acquire's bytes are also a walk-kernel FaceTarget leg on the
            // player, and the leg's terminal frame clears both `0x400` bits
            // (`FUN_8003774C`, `0x80038004` / `0x80038028`; captured 18 vsyncs
            // after the acquire). The runner therefore keeps the caller's own
            // halt state across the op and carries the window as
            // `InlineDialogue::face_ramp`. A talk's later re-acquire of the
            // same target is not an end: the capture shows the next talk's
            // acquire succeeding.
            let caller_halt =
                ext_target.map(|_| (id.ctx.flags & 0x400, id.ctx.saved_pc, id.ctx.wait_accum));
            // The bit that refuses an extended op is the resolved target's
            // (`lw v0,0x10(s5)` at `0x801DE90C`), so the talker's own halt
            // does not stop an op that names someone else: `town0c`'s Mei
            // turns to Vahn (`CC 3C 85`) and poses Noa (`AC 26 07`) while she
            // turns.
            let own_halt = caller_halt
                .filter(|_| {
                    ext_target.and_then(|t| host.world.placement_slot_for_target(t)) != id.npc_slot
                })
                .map_or(0, |(halt, ..)| halt);
            id.ctx.flags &= !own_halt;
            // A player seat (`A3 F8 x z` MOVE_TO, `CC F8 51 x z ..` run) or a
            // player box test (`CD F8 ..` BBOX_TEST): `FUN_8003C83C` resolves
            // `0xF8` to the player object, so the op runs with the PLAYER as
            // its context - the seat takes the player arm (`0x801DEC7C`
            // compares the context pointer against `_DAT_8007C364`) and the
            // box test reads the player's `+0x14` / `+0x18`. Stepped on the
            // talker's own context, the seat moved nobody and the box tested
            // where the talker stands. `town0b` P1[37], the night-before
            // talk, closes with `A3 F8 20 63` - it puts Vahn on `(32, 99)`,
            // the walled-in tile of the P2[8] walk-on that stages the village
            // gathering, then ends the interaction (`21`), and the crossing
            // fires on the first unlocked frame. The elder's P1[55] then
            // opens every talk with `CD F8 1E 5B 21 5C`: only a player
            // standing in `[30..33, 91..92]` reaches the arm that sets
            // `0x141` and leaves for `map01`. The cutscene timeline and the
            // prop runner already take the seat arm.
            // REF: FUN_8003C83C, FUN_801DE840 (0x23 / 4C 51 / 4D arms)
            let op = b & 0x7F;
            let player_seat = ext_target
                == Some(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET)
                && (op == 0x23
                    || op == 0x4D
                    || (op == 0x4C && id.bytecode.get(id.pc + 2) == Some(&0x51)));
            // A run aimed at ANOTHER actor (`CC <id> 51 x z ..`) walks that
            // actor, not the talker: `town0b` P1[55]'s first talk sends
            // placement `0x2A` home with `CC 2A 51 27 28`, and routing it to
            // the talker walked the village elder out of the room the next
            // beat needs him in. An id no placement channel carries moves
            // nobody.
            // REF: FUN_8003C83C
            let run_target =
                (op == 0x4C && id.bytecode.get(id.pc + 2) == Some(&0x51) && !player_seat)
                    .then_some(ext_target)
                    .flatten()
                    .filter(|&t| t != 0xFB);
            // A seat aimed at ANOTHER actor (`A3 <id> x z`) from a talker
            // whose own context carries the party-bank class bit (`31 18` in
            // its prologue): the port reads the player arm off that bit when
            // no channel is stepping, so run on the talker's context the
            // seat moved the PLAYER. Retail takes the player arm on an
            // identity compare of the resolved context against the player
            // (`bne s5,v0` at `0x801DEC7C`), which a companion's record
            // fails. `vozz` P1[1] parks its two helper actors with
            // `A3 06 7F 7F` / `A3 07 7F 7F`, and the player went to the
            // off-map hide tile with them.
            // REF: FUN_8003C83C, FUN_801DE840 (0x23 arm, 0x801DEC7C)
            let other_seat = (op == 0x23
                && !player_seat
                && id.ctx.flags & legaia_engine_field::field_player_clip::PARTY_BANK_FLAG != 0)
                .then_some(ext_target)
                .flatten();
            // A re-seat aimed at another placement (`CC <id> C3`): the
            // teleport reads the TARGET's `+0x50` to find its own record, so
            // it runs on that placement's context, as the prop runner steps
            // it. Run on the talker's stand-in it re-seated the talker:
            // `town01`'s blackboard tour (`P1[51]`) parks the villagers
            // around the map with `CC <id> 51 7F 7F` and brings them back
            // with `CC <id> C3`.
            // REF: FUN_8003C83C, FUN_801DE840 (nibble C sub 3, 0x801E2700..0x801E282C)
            let reseat = (op == 0x4C && id.bytecode.get(id.pc + 2) == Some(&0xC3))
                .then(|| {
                    crate::world::prop_interact::npc_word_op_slot(host.world, &id.bytecode, id.pc)
                })
                .flatten();
            let talker = host.world.dialog.stepping_inline_npc;
            // A `CC <id> ..` sub-op on another placement's actor - its scale,
            // rate, height, tilt, look turn, heading, model, tint, clip
            // words, or a copy of the player's spot - runs on that
            // placement's context: the dispatcher prologue swaps the
            // resolved actor into `s5` before the arm runs. `town0b`
            // `P1[55]`'s first talk turns and raises placement `0x26` with
            // `CC 26 45 ..` / `CC 26 42 ..`; stepped on the talk's context
            // the talker took both.
            // REF: FUN_801DE840 (0x801DE894..0x801DE8B4), FUN_8003C83C
            let actor_target = (op == 0x4C
                && run_target.is_none()
                && !player_seat
                && id
                    .bytecode
                    .get(id.pc + 2)
                    .is_some_and(|&sub| crate::world::prop_interact::is_resolved_actor_4c(sub)))
            .then(|| crate::world::prop_interact::npc_word_op_slot(host.world, &id.bytecode, id.pc))
            .flatten()
            .filter(|&slot| Some(slot) != talker);
            // A seat aimed at another placement (`A3 <id> x z`) lands on its
            // `+0x14` / `+0x18`, as the prop runner steps it; on the talker's
            // stand-in the actor stayed put. `town01`'s blackboard tour
            // parks villagers with `A3 <id> 7F 7F` and `town0c` / `tunnelc` /
            // `balden` place helpers for the next beat.
            // REF: FUN_801DE840 (0x23 arm, 0x801DEC7C / 0x801DECAC), FUN_8003C83C
            // `B4 <id> ..` lights and ambient installs are the same shape:
            // the arm works off the swapped-in `s5`. `jagaroom` `P1[8]`,
            // `nilboa` `P1[6]` and `noaru` `P1[6]` stage them on their helpers.
            // So is a box test on another placement (`CD <id> ..`): the `0x4D`
            // arm reads `s5`'s `+0x14` / `+0x18`, the named actor where it
            // stands, not the talker's.
            // REF: FUN_801DE840 (case 0x4D)
            let seat_target = (matches!(op, 0x23 | 0x34 | 0x4D) && !player_seat)
                .then(|| {
                    crate::world::prop_interact::npc_word_op_slot(host.world, &id.bytecode, id.pc)
                })
                .flatten()
                .filter(|&slot| Some(slot) != talker);
            // `CC <id> A0|A1` skips on a bit of the TARGET's `+0x10` / `+0x62`
            // (`retock` P1[46] pairs `B1 0D 00` with `CC 0D A0 00 05 00`): the
            // test reads the channel the `B1` above just wrote, placed object
            // or placement. Its own halt bit is not the test's business.
            // REF: FUN_801DE840 (0x801E2568)
            let target_word_test = (op == 0x4C
                && matches!(id.bytecode.get(id.pc + 2), Some(&0xA0 | &0xA1)))
            .then_some(ext_target)
            .flatten()
            .filter(|&t| t != 0xFB && t != legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET)
            .and_then(|t| {
                legaia_engine_field::field_channels::resolve_target(
                    &host.world.field_vm.channels,
                    t,
                )
            });
            // A clip aimed at another placement (`A2 <id> <clip>`) re-points
            // THAT actor's clip (`FUN_80024E08` on `s5`), as the prop runner
            // and a cutscene record step it. Run on the talk's stand-in, the
            // talk timed the clip on a cursor nobody draws and the named NPC
            // never moved: `bubu1` `P1[22]`'s talk plays its helper's
            // gestures (`A2 4F 09`, `A2 4F 17`, each with `AD 4F 08` behind
            // it) and `doman` `P1[15]` its colleague's (`A2 1F 08`).
            // REF: FUN_801DE840 (0x801DE998..0x801DEAB8), FUN_80024E08, FUN_8003C83C
            let clip_target = (b == 0xA2)
                .then(|| {
                    crate::world::prop_interact::npc_word_op_slot(host.world, &id.bytecode, id.pc)
                })
                .flatten()
                .filter(|&slot| Some(slot) != talker);
            // An actor-word op aimed at a placed object that the prop-word set
            // above does not carry - its clip (`A2 <id>`), height, scale or
            // tilt (`CC <id> 40..44`), model (`CC <id> 50`) - runs on the
            // object's own context, whose words its draw reads. `suimon`'s
            // Water Gate talk (`P1[4]`) plays the gate's clip with `A2 00 02`
            // and lowers the five sluice objects with `CC 05..09 42 ..`;
            // stepped on the talker's stand-in, none of them moved.
            // REF: FUN_801DE840 (0x801DE894..0x801DE8B4), FUN_8003C83C
            let object_channel_target = ext_target
                .filter(|_| morph_target.is_none() && object_target.is_none())
                .filter(|_| {
                    crate::world::is_resolved_actor_word_op(&id.bytecode, id.pc)
                        // The seat `CC <id> 51 x z ..` on an object, as the
                        // system script steps it: `town0b` `P1[36]` seats
                        // object 8 with `CC 08 51 1C ..`.
                        || (b == 0xCC && id.bytecode.get(id.pc + 2) == Some(&0x51))
                })
                .and_then(|t| {
                    legaia_engine_field::field_channels::resolve_target(
                        &host.world.field_vm.channels,
                        t,
                    )
                })
                .filter(|&ci| host.world.field_vm.channels[ci].object_bind);
            // The talker's own actor words (`4C 40..45`, `48`, `50`, the
            // ambient install `34 3x`), plain or behind its own id: the talk
            // and the placement are one retail context, so the arm writes the
            // talker's actor - the look turn its head buffer, the scale and
            // tilt words its draw reads, the model its mesh. On the stand-in
            // they reached nobody, and the look turn - its key read off the
            // party-bank bit when no channel steps - turned the player's head
            // instead: `bubu1`'s talks turn their speakers with
            // `CC 1E 45 ..` / `CC 2D 45 ..`. The clip-control word, the rate
            // and the clip keep the stand-in, which the slice bridges.
            // REF: FUN_801DE840 (0x801DE894..0x801DE8B4, the nibble-4 arms), FUN_8003C83C
            let talker_channel = talker.and_then(|slot| {
                host.world
                    .field_vm
                    .channels
                    .iter()
                    .position(|c| !c.object_bind && c.placement_index == usize::from(slot))
            });
            let own_actor_op = talker_channel
                .filter(|_| id.prop_anchor.is_none())
                .filter(|_| match ext_target {
                    None => true,
                    Some(t) => {
                        legaia_engine_field::field_channels::resolve_target(
                            &host.world.field_vm.channels,
                            t,
                        ) == talker_channel
                    }
                })
                .filter(|_| is_talker_actor_word_op(&id.bytecode, id.pc));
            // The NPC's own leg holds its halt bit: the op waits at the
            // dispatcher's halted-target early-out until the kernel lands it.
            // REF: FUN_801DE840 (0x801DE90C..0x801DE944)
            if let Some(slot) = actor_target.or(seat_target).or(clip_target)
                && host.world.npc_leg_in_flight(slot)
            {
                break;
            }
            if let Some(t) = run_target {
                let view = host.world.channel_view();
                host.world.dialog.stepping_inline_npc =
                    legaia_engine_field::field_channels::resolve_target(view, t)
                        .map(|ci| &view[ci])
                        .filter(|ch| !ch.object_bind)
                        .and_then(|ch| u8::try_from(ch.placement_index).ok());
            }
            let step = if player_seat {
                let (px, pz) = host
                    .world
                    .player_actor_slot
                    .and_then(|slot| host.world.actors.get(usize::from(slot)))
                    .map_or((0, 0), |a| (a.move_state.world_x, a.move_state.world_z));
                let mut player_ctx = legaia_engine_vm::field::FieldCtx {
                    script_id: u16::from(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET),
                    flags: 0x0100_0000,
                    world_x: px as u16,
                    world_z: pz as u16,
                    ..Default::default()
                };
                let r = vm::field::step(&mut host, &mut player_ctx, &id.bytecode, id.pc);
                if let Some(slot) = host.world.player_actor_slot
                    && let Some((x, z)) = host
                        .world
                        .actors
                        .get(usize::from(slot))
                        .map(|a| (a.move_state.world_x, a.move_state.world_z))
                {
                    let y = host
                        .world
                        .sample_field_floor_height(i32::from(x), i32::from(z))
                        as i16;
                    if let Some(a) = host.world.actors.get_mut(usize::from(slot)) {
                        a.move_state.world_y = y;
                    }
                }
                r
            } else if let Some(ci) = morph_target {
                crate::world::npc_morph::step_channel_morph_op(&mut host, &mut id, ci)
            } else if let Some(key) = object_target {
                let mut target_ctx = host.world.object_prop_ctx(key);
                host.world.field_vm.executing_object = u16::try_from(key).ok();
                let r = vm::field::step_with_caller(
                    &mut host,
                    &mut target_ctx,
                    &mut id.ctx,
                    false,
                    &id.bytecode,
                    id.pc,
                );
                host.world.field_vm.executing_object = None;
                host.world.store_object_prop_ctx(key, &target_ctx);
                r
            } else if let Some(ci) = object_channel_target {
                let caller = id.ctx.script_id;
                crate::world::step_on_resolved_channel(&mut host, ci, caller, &id.bytecode, id.pc)
            } else if let Some(ci) = own_actor_op {
                let caller = id.ctx.script_id;
                crate::world::step_on_resolved_channel(&mut host, ci, caller, &id.bytecode, id.pc)
            } else if let Some(slot) = reseat
                .or(actor_target)
                .or(seat_target)
                .or(clip_target)
                .or(clip_word_target)
            {
                host.world.dialog.stepping_inline_npc = None;
                crate::world::prop_interact::step_npc_word_op(&mut host, &mut id, slot)
            } else if let Some(ci) = target_word_test {
                let saved = (id.ctx.flags, id.ctx.local_flags);
                let c = &host.world.field_vm.channels[ci].ctx;
                id.ctx.flags = c.flags & !0x400;
                id.ctx.local_flags = c.local_flags;
                let r = field_step_routed(&mut host, &mut id.ctx, &id.bytecode, id.pc);
                (id.ctx.flags, id.ctx.local_flags) = saved;
                r
            } else if let Some(t) = other_seat {
                let mut other = id.ctx.clone();
                other.flags &= !legaia_engine_field::field_player_clip::PARTY_BANK_FLAG;
                let r = vm::field::step(&mut host, &mut other, &id.bytecode, id.pc);
                // The seat lands on the placement the id names, when it
                // names one; an id no channel carries moves nobody.
                let view = host.world.channel_view();
                let seated = legaia_engine_field::field_channels::resolve_target(view, t)
                    .map(|ci| &view[ci])
                    .filter(|ch| !ch.object_bind)
                    .and_then(|ch| u8::try_from(ch.placement_index).ok());
                if let Some(slot) = seated
                    && let Some(pos) = host.world.npcs.positions.get_mut(&slot)
                {
                    *pos = (other.world_x as i16, other.world_z as i16);
                    host.world.npcs.motions.remove(&slot);
                }
                r
            } else {
                // A talk runs on the touched actor's context, so a plain
                // `22 <clip>` plays the clip on that actor (`FUN_80024E08`):
                // Terra's legs through `cave01` P1[2]'s `22 09` walk-off.
                host.world.note_route_fallthrough(
                    crate::world::route_census::RouteRunner::Talk,
                    id.npc_slot.map(u16::from),
                    &id.bytecode,
                    id.pc,
                );
                // `A2 <own id> <clip>` is the same op behind the talker's id.
                let own_clip = id.prop_anchor.is_none()
                    && (b == 0x22
                        || (b == 0xA2 && own_named_clip)
                        || (b == 0xA2
                            && talker_channel.is_some()
                            && ext_target.and_then(|t| {
                                legaia_engine_field::field_channels::resolve_target(
                                    &host.world.field_vm.channels,
                                    t,
                                )
                            }) == talker_channel));
                if own_clip {
                    host.world.field_vm.executing_channel = id.npc_slot;
                }
                // A run aimed at another actor takes the NPC arm whatever the
                // talker's class: retail splits the player arm off on an
                // identity compare of the resolved actor against the player
                // (`0x801E1954`), which a companion fails. The port reads the
                // player arm off the party-bank bit of the stepped context, so
                // a talker carrying that bit seated the PLAYER on the
                // companion's tile: `vozz` `P1[7]`, the Genesis Tree's
                // revival, puts Vahn on `(103, 100)` with `A3 F8 67 64` and
                // then seats Noa and Gala with `CC 06 51 6B 62 83 09` /
                // `CC 07 51 69 60 84 10`, and Vahn ended on Gala's tile while
                // Gala stood in front of Noa. The bit is the talker's own, so
                // it comes back after the op; the seat writes the target's.
                // REF: FUN_8003C83C, FUN_801DE840 (0x801E1828..0x801E1954)
                let party = legaia_engine_field::field_player_clip::PARTY_BANK_FLAG;
                let talker_class = run_target.map(|_| id.ctx.flags & party);
                if talker_class.is_some() {
                    id.ctx.flags &= !party;
                }
                let r = field_step_routed(&mut host, &mut id.ctx, &id.bytecode, id.pc);
                if let Some(bit) = talker_class {
                    id.ctx.flags = (id.ctx.flags & !party) | bit;
                }
                if own_clip {
                    host.world.field_vm.executing_channel = None;
                }
                r
            };
            host.world.dialog.stepping_inline_npc = talker;
            // The talker's own seat (`23 x z`, no target byte): the talk and
            // the placement are one retail context, and a context that is
            // not the player takes the `0x801DECAC` arm - the seat lands on
            // the talker's own actor. Stepped on the stand-in context alone,
            // the tile went nowhere: Terra's cave01 hand-off (`P1[2]`
            // `+0x14B6`, `23 47 43`) left her where the talk's walk had
            // stopped, short of the `(71, 67)` spot her next stage talks from.
            // REF: FUN_801DE840 (0x23 arm, 0x801DEC7C / 0x801DECAC)
            // The talker's own clip rate (`4C 41 ..`, or `CC <own id> 41 ..`)
            // is its actor's `+0x6A`, which the clip tick steps its cursor by
            // every frame (`World::tick_npc_clips` reads the channel's copy).
            // The stand-in keeps the rate for the talk's own clip binds; the
            // channel takes it so a clip already playing slows or speeds up:
            // `doman` `P1[15]` (`CC 18 41 10 ..`), `koin3` `P1[25]` and
            // `ropeway2` `P1[33]` (`4C 41 10 ..`).
            // REF: FUN_801DE840 (the nibble-4 sub-1 arm), FUN_800204F8
            if op == 0x4C
                && id.bytecode.get(id.pc + if b & 0x80 != 0 { 2 } else { 1 }) == Some(&0x41)
                && matches!(step, FieldStepResult::Advance { .. })
                && id.prop_anchor.is_none()
                && let Some(ci) = talker_channel
                && (ext_target.is_none()
                    || ext_target.and_then(|t| {
                        legaia_engine_field::field_channels::resolve_target(
                            &host.world.field_vm.channels,
                            t,
                        )
                    }) == Some(ci))
            {
                host.world.field_vm.channels[ci].ctx.field_6a = id.ctx.field_6a;
            }
            // `A3 <own id> x z` is the same seat behind the talker's id
            // (`balden` `P1[61]`'s `A3 54 61 0F`).
            if op == 0x23
                && (ext_target.is_none()
                    || (other_seat.is_none()
                        && ext_target.and_then(|t| {
                            legaia_engine_field::field_channels::resolve_target(
                                &host.world.field_vm.channels,
                                t,
                            )
                        }) == talker_channel
                        && talker_channel.is_some()))
                && let Some(slot) = talker
                && matches!(step, FieldStepResult::Advance { .. })
                && !host.world.field_vm.entry_prerun
            {
                let pos = (id.ctx.world_x as i16, id.ctx.world_z as i16);
                host.world.npcs.motions.remove(&slot);
                host.world.npcs.glide_legs.remove(&slot);
                if let Some(p) = host.world.npcs.positions.get_mut(&slot) {
                    *p = pos;
                }
                if let Some(c) = host
                    .world
                    .field_vm
                    .channels
                    .iter_mut()
                    .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
                {
                    c.ctx.world_x = id.ctx.world_x;
                    c.ctx.world_z = id.ctx.world_z;
                }
            }
            if let Some((halt, saved_pc, wait_accum)) = caller_halt
                && halt == own_halt
                && id.ctx.flags & 0x400 != 0
            {
                id.ctx.flags &= !0x400;
                id.ctx.saved_pc = saved_pc;
                id.ctx.wait_accum = wait_accum;
                // The halt does not vanish, it moves: a `CC F8 85|8E|8F`
                // acquire hands the player the walk kernel's FaceTarget leg,
                // and that leg's terminal frame is what clears both bits
                // (`0x80038004` / `0x80038028`). The runner models the window
                // on `face_ramp` rather than on the stand-in context.
                if let Some(ramp) = legaia_engine_field::inline_dialogue::TalkFaceRamp::from_acquire(
                    &id.bytecode,
                    id.pc,
                ) {
                    id.face_ramp = Some(ramp);
                    host.world.step_talk_face_ramp(&mut id);
                }
            }
            id.ctx.flags |= own_halt;
            if let Some(target) = bound
                && let Some(actor) = host.world.props.bank.actor_clip_mut(target)
            {
                actor.flags = id.ctx.local_flags;
                if target == legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET {
                    // The body's clip obeys the bits the talk just wrote.
                    host.world.mirror_player_clip_control(id.ctx.local_flags);
                }
                // A placement's `+0x62` is its channel's word, which its clip
                // tick reads every frame (`World::tick_npc_clips`): the bit the
                // op moved lands there too, or the clip a talk's `A2 <id>`
                // binds plays under whatever the word held before (`balden`'s
                // talks clamp their speakers' clips with `AB <id> 01` first).
                // On the talker's own word the bridged stand-in takes it.
                // REF: FUN_801DE840 (cases 0x2B / 0x2C), FUN_800204F8
                if matches!(b & 0x7F, 0x2B | 0x2C)
                    && let Some(&bit) = id.bytecode.get(id.pc + 2)
                    && let Some(ci) = legaia_engine_field::field_channels::resolve_target(
                        &host.world.field_vm.channels,
                        target,
                    )
                    && !host.world.field_vm.channels[ci].object_bind
                    && let Some(mask) = 1u16.checked_shl(u32::from(bit & 0x1F))
                {
                    let apply = |w: u16| {
                        if b & 0x7F == 0x2B {
                            w | mask
                        } else {
                            w & !mask
                        }
                    };
                    let word = &mut host.world.field_vm.channels[ci].ctx.local_flags;
                    *word = apply(*word);
                    if Some(ci) == talker_channel {
                        saved_local_flags = apply(saved_local_flags);
                    }
                }
                id.ctx.local_flags = saved_local_flags;
            }
            match step {
                // A backward Advance onto an already-executed PC with no box
                // parked in between is the record looping over its own ops.
                // Retail ends a talk earlier, at the dismissed box's parking
                // byte (`end_talk_at_post_box_byte`); this is the port's net
                // for a loop that shows no box. End the conversation like a
                // Halt would; the wrap map is cleared on picker commits.
                FieldStepResult::Advance { next_pc }
                    if next_pc <= id.pc && id.visited.get(next_pc).copied().unwrap_or(false) =>
                {
                    if let Some(fb) = id.fallback_segment_pc.take() {
                        id.pc = fb;
                        continue;
                    }
                    id.done = true;
                    break;
                }
                FieldStepResult::Advance { next_pc } => {
                    id.pc = next_pc;
                    // The record moved, so whatever spin it was parked on has
                    // fallen through: the park counter starts again from the
                    // next one.
                    id.park_frames = 0;
                    // Retail's run-to-next-text helper breaks after executing
                    // a raw `0x21` byte and returns it (`FUN_8003CF7C`
                    // `if (bVar1 == 0x21) break`); the dialog SM reads that
                    // as conversation end. Raw compare only - an extended
                    // `0xA1` NOP runs through like any other op.
                    if b == 0x21 {
                        if !id.spawned
                            && !id.resumed
                            && let Some(fb) = id.fallback_segment_pc.take()
                        {
                            id.pc = fb;
                            continue;
                        }
                        id.done = true;
                        break;
                    }
                }
                FieldStepResult::Yield { resume_pc } => {
                    let op_pc = id.pc;
                    id.pc = resume_pc;
                    // The talker's own glide-step (`37` / `41` / `47` with no
                    // target byte) parks the record (`+0x10 |= 0x400`) and
                    // hands the step to the walk kernel, whose terminal frame
                    // clears the bit again (`FUN_8003774C`, the 0x37 / 0x41
                    // arm). A compass walk is played on the talker as a
                    // placement leg, and the record holds on `own_turn` until
                    // it lands (the hold at the top of this loop). Left
                    // unwalked, the bit never cleared and every later
                    // cross-context op of the talk took the dispatcher's
                    // halted-target early-out and ended the conversation:
                    // Xain's second stage (`tunnelc` P1[4], `41 07 C1` then
                    // `AC 0C 08`) ended there, before the picker that raises
                    // `0x325` and the fight behind it. A step with no talker
                    // slot to walk (or a `47` walk-to-tile) is taken as done.
                    // REF: FUN_801DE840 (0x801DE90C..0x801DE944), FUN_8003774C (the 0x37 / 0x41 arm)
                    if matches!(b, 0x37 | 0x41 | 0x47) {
                        match (
                            host.world.dialog.stepping_inline_npc,
                            super::field_channels::compass_walk_operands(&id.bytecode, op_pc),
                        ) {
                            (Some(slot), Some((body0, body1, rate))) => {
                                host.world.npcs.glide_legs.insert(
                                    slot,
                                    legaia_engine_field::cutscene_timeline::TimelineNpcGlide {
                                        slot,
                                        state: legaia_engine_motion_vm::motion_vm::MotionState::default(),
                                        body0,
                                        body1,
                                        rate,
                                        frames: 0,
                                    },
                                );
                                id.own_turn = Some(slot);
                            }
                            _ => id.ctx.flags &= !0x400,
                        }
                    }
                }
                // op-0x4A WAIT_FRAMES halts at its own PC every tick until its
                // frame target elapses (`ctx.wait_accum` accumulates one
                // `frame_delta` per `step`, and `id.ctx` persists across ticks).
                // Persist the PC and resume next tick instead of ending, so
                // option effects scripted *behind* a wait still run - the Rim
                // Elm spar's `3E FF 04` battle install sits behind a
                // `WaitFrames 16`. A wait before the talk's first box parks
                // the same way: retail's runner has no notion of a prologue,
                // and falling back to the record's first segment there
                // replayed the wrong speech - `town0b` P1[55]'s gathering
                // arm (`+0xE14`) waits eight frames before its first box,
                // and the fallback re-ran the pre-gathering speech in its
                // place, so the arm that sets `0x141` never ran.
                FieldStepResult::Halt { final_pc } if (b & 0x7F) == 0x4A => {
                    id.pc = final_pc;
                    break;
                }
                // `4C CD` holds while the camera mover's glide is in flight:
                // the same timed park.
                FieldStepResult::Halt { final_pc }
                    if (b & 0x7F) == 0x4C && id.bytecode.get(id.pc + 1) == Some(&0xCD) =>
                {
                    id.pc = final_pc;
                    break;
                }
                // `4C C5` / `4C C6` hold while a system flag is clear / set,
                // and what flips it is a move-VM part the talk spawned
                // (`2F 1C` / `2F 1D` in a stager record, ticked by the frame
                // tail): park and re-test next frame. Ending the talk here
                // re-ran it from its first op - `town0b` P1[55]'s gathering
                // parks on `4C C6 56 05` until its fade part clears `0x556`.
                // REF: FUN_801DE840 (`0x801E2894` / `0x801E28B0`)
                FieldStepResult::Halt { final_pc }
                    if (b & 0x7F) == 0x4C
                        && matches!(id.bytecode.get(id.pc + 1), Some(&(0xC5 | 0xC6))) =>
                {
                    id.pc = final_pc;
                    break;
                }
                // A cross-context CFLAG_TST (`B3 <id> <bit>`) waits on
                // another actor's context word - `town01` P1[32] closes its
                // spar setup with `C1 44 02` (park actor `0x44`) and then
                // `B3 44 0A`, the halt-bit verify. The runner has no
                // resolved context word to read it from, and the engine's
                // cross-context pokes complete synchronously, so it steps
                // past by width as the cutscene timeline does; ending the
                // talk there left the player on the seat the talk had just
                // made, a walled-in tile, with the rest of the
                // choreography unrun.
                // REF: FUN_8003C83C
                FieldStepResult::Halt { final_pc }
                    if (b & 0x7F) == 0x33 && ext_target.is_some() && final_pc == id.pc =>
                {
                    id.pc = final_pc + 3;
                    id.park_frames = 0;
                }
                // op-0x2D LFLAG_TST is a **spin**, not an end. The bit it
                // tests is in the clip-control word `actor+0x62`, and bit 8
                // (`0x0100`) is the "end" flag the actor's anim tick
                // (`FUN_800204F8`) latches when the clip cursor reaches an
                // end - so the retail idiom `A2 F8 <clip>` / `AC F8 08` /
                // `AD F8 08` is "play it, clear the latch, wait for it". The
                // dialog SM returns and re-enters per frame until the latch
                // lands; ending the conversation here instead is what left
                // every scripted gesture beat unreachable, the innkeeper's
                // among them (`docs/subsystems/inn.md`).
                //
                // So: park, and re-test next frame. The runner writes nothing -
                // the bit it is waiting on belongs to the poked actor's clip
                // cursor, and `PropAnim::tick` is what sets it
                // (`World::step_inline_dialogue` runs that tick at the top of
                // the frame, exactly as retail's actor tick precedes the dialog
                // SM). `INLINE_SPIN_PARK_TIMEOUT` stays as a net for a spin
                // whose target the port cannot resolve to a cursor at all; a
                // resolved one drains in the clip's own frame count.
                //
                // REF: FUN_800204F8 (the anim tick that owns the latch)
                // REF: FUN_80039B7C (the dialog SM's per-frame re-entry)
                // A prologue run (a box not yet opened) parks on the same
                // spin when it waits on the end latch of the actor's own
                // bound clip: the chest's lid plays out before its box, it
                // does not fall through to the first segment. So does one
                // whose cross-context target resolved to a ticking cursor:
                // the Genesis Tree talk (`vozz` P1[7]) plays the player's
                // reach (`A2 F8 01` / `AD F8 08`) before its first box, and
                // falling through skipped the `0x00B` raise behind it.
                // A placed object's clip is such a cursor too: `retock`
                // `P1[46]` slides its shutter open and shut again
                // (`AD 0D 08` on `P0[13]`) before its first line.
                FieldStepResult::Halt { final_pc }
                    if (b & 0x7F) == 0x2D
                        && (id.fallback_segment_pc.is_none()
                            || bound.is_some()
                            || morph_target.is_some()
                            || object_target.is_some()
                            || clip_word_target.is_some()
                            || (npc_clip_bound
                                && ext_target.is_none()
                                && id.bytecode.get(final_pc + 1 + usize::from(b >> 7))
                                    == Some(&8))) =>
                {
                    id.park_frames = id.park_frames.saturating_add(1);
                    id.pc = final_pc;
                    if id.park_frames
                        > legaia_engine_field::inline_dialogue::INLINE_SPIN_PARK_TIMEOUT
                    {
                        id.done = true;
                    }
                    break;
                }
                // The same wait in a lead whose talker the port holds no clip
                // cursor for (a placement on the party clip bank, `31 18`):
                // nothing ticks toward the latch, but in retail it always
                // lands - the anim tick raises it when the bound clip runs
                // out - and the record goes on from the op behind the wait.
                // The lead's fallback to its first text segment skipped
                // everything between the two: `vozz` P1[1] gives item `0xAA`
                // and raises `0x079` there, after `2C 08` / `2D 08`. The
                // wait is taken as a clip of no length.
                // REF: FUN_800204F8
                FieldStepResult::Halt { final_pc }
                    if (b & 0x7F) == 0x2D
                        && ext_target.is_none()
                        && id.fallback_segment_pc.is_some()
                        && id.bytecode.get(final_pc + 1) == Some(&8) =>
                {
                    if final_pc < id.visited.len() {
                        id.visited[final_pc] = true;
                    }
                    id.pc = final_pc + 2;
                    id.park_frames = 0;
                }
                // A merchant's op `0x49` sub-0 under its open shop: the
                // record parks on the op, as every context that reaches it
                // does - retail re-runs the instruction each frame while the
                // park word `_DAT_8007B450` is up and takes the Done edge
                // (`sw zero,-0x4bb0(s0)`, then the advance) once the menu
                // overlay has closed. Ending the talk here instead left the
                // shop's arm standing with nothing to resume it, so the next
                // talk to reach a shop op took that stale Done edge and
                // walked past its own shop: every second visit to a counter
                // opened nothing.
                //
                // The op's Armed arm does not look at the sub-op: any park
                // word that is neither `0` nor `1` returns the unchanged PC
                // (`bne v0,zero` at `0x801E097C`). The casino prize counter
                // (sub-7, `koin1` / `balden`) is the same host-closed screen
                // as the gold shop and parks the same way, and so does any
                // sub-screen of the op's own: `doman` P1[18]'s `49 02` code
                // lock, whose talk goes on to act on the code and send Dr.
                // Usha's assistants away (`A3 1F 7F 7F`). The pass the screen
                // retires on still reads Armed, so the record holds through
                // it too: ending there cut the attendant's thanks off the
                // casino's coin counter (`koin1` P1[4]).
                //
                // A save point's `49 01` parks the same way: the op's arm is
                // a scripted menu press, so no screen of the op's own opens,
                // and the park holds until the pause menu's close writes the
                // Done sentinel (`World::release_menu_entry_context_park`).
                // Ending the talk at the press instead left that Done with no
                // context to take it, and the next talk to reach an op `0x49`
                // read it as its own: the Rim Elm Variety Store's kid
                // (`town0c` P1[42]), talked to after the village's save point
                // (P1[44]), skipped his shop and went straight to his
                // thank-you line.
                // REF: FUN_801DE840 (op `0x49`'s Armed / Done arms), FUN_801F159C (retire arm)
                FieldStepResult::Halt { final_pc }
                    if (b & 0x7F) == 0x49
                        && (host.world.shops.shop_armed
                            || host.world.shops.prize_exchange_armed
                            || host.world.field_vm.submode_screen.is_open()
                            || host
                                .world
                                .field_vm
                                .submode_screen
                                .is_retiring_for(host.world.op49_park_owner())
                            || host.world.menu_press_park_live()) =>
                {
                    id.pc = final_pc;
                    break;
                }
                // Op `0x35` held by the swap poller - a sub-op `0xA` commit
                // before bit 3, a sub-op 9 behind a walk in flight - re-runs
                // its own PC (`0x801DEE4C`) until the walk lets it through:
                // a timed park like the others. Ending the talk here dropped
                // everything a cutscene talk does after its commit (`rayman`
                // P1[44..46] raise `0x1FD`..`0x1FF` behind theirs).
                // REF: FUN_801DE840 (`0x801E0238`, `0x801E0288`)
                FieldStepResult::Halt { final_pc } if (b & 0x7F) == 0x35 => {
                    id.pc = final_pc;
                    break;
                }
                // Op `0x36` holds the same way: `36 FF FF` while the drive
                // word `_DAT_8007BC20` is up (a field XA one-shot still
                // reading, `0x801E02F0..0x801E0308`), and sub-ops `0` / `1` /
                // `2` and the XA arm while the side-band request pair is
                // unsettled (`0x801E0340`, `0x801E037C`, `0x801E03A8`,
                // `0x801E040C`) - each re-runs its own PC next frame.
                // REF: FUN_801DE840 (op `0x36`)
                FieldStepResult::Halt { final_pc } if (b & 0x7F) == 0x36 => {
                    id.pc = final_pc;
                    break;
                }
                // `4C C9` holds the same way while a BGM swap is in flight
                // (`0x801E2920`).
                // `4C 53` / `4C 54` poll the staged mode switch
                // `FUN_801D65D8` and re-run their own PC while it is in
                // flight (the wait join at `0x801E28C4`, `0x801DEE4C`): a
                // timed park too, three frames for a switch. `town01`
                // P1[51], the panoramic map in the Genesis Tree garden,
                // raises the screen tint and then waits on `4C 53` before
                // it seats the overview; ending the talk at the poll left
                // the screen dark with nothing to lift it.
                // REF: FUN_801DE840 (`0x801E1AF8`, `0x801E1B0C`), FUN_801D65D8
                FieldStepResult::Halt { final_pc }
                    if (b & 0x7F) == 0x4C
                        && matches!(
                            id.bytecode
                                .get(final_pc + if b & 0x80 != 0 { 2 } else { 1 }),
                            Some(&(0x53 | 0x54 | 0xC9))
                        ) =>
                {
                    id.pc = final_pc;
                    break;
                }
                // Any other halt/hold, an unhandled op, or an end: stop.
                // (Unlike the cutscene timeline the runner does not force-
                // advance past these - an inline script that can't proceed
                // ends.) While a prologue is still running (no box opened yet),
                // a halt means the prologue can't proceed - fall back to the
                // first segment so the dialogue is never worse than truncation.
                FieldStepResult::Halt { .. }
                | FieldStepResult::Pending { .. }
                | FieldStepResult::Unknown { .. } => {
                    if let Some(fb) = id.fallback_segment_pc.take() {
                        id.pc = fb;
                        continue;
                    }
                    id.done = true;
                    break;
                }
            }
        }
        self.dialog.stepping_inline_npc = None;
        self.dialog.stepping_inline = false;
        if player_leg_landed {
            id.ctx.wait_accum = 0;
        }
        if let Some(slot) = npc_flag_slot
            && let Some(ch) = self
                .field_vm
                .channels
                .iter_mut()
                .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
        {
            ch.ctx.local_flags = id.ctx.local_flags;
        }
        // The talk runs on its own copy of the context; a `31 03` in the
        // record retires the actor it speaks for (`cave01` P1[9] after the
        // pickup: `39 A3`, `50 74`, `31 03`).
        if id.ctx.flags & legaia_engine_field::field_channels::CONTEXT_RETIRE_BIT != 0
            && let Some(slot) = id.npc_slot.filter(|_| id.prop_anchor.is_none())
            && let Some(ch) = self
                .field_vm
                .channels
                .iter_mut()
                .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
        {
            ch.ctx.flags |= legaia_engine_field::field_channels::CONTEXT_RETIRE_BIT;
        }
        if id.done {
            self.restore_owed_player_scale(&id.bytecode, id.pc, &id.visited);
        }
        self.dialog.inline = Some(id);
    }

    /// One walk-kernel visit on a talk's halt window
    /// ([`legaia_engine_field::inline_dialogue::TalkFaceRamp`]): turn the player toward the
    /// actor the acquire names and, on the leg's terminal frame, close the
    /// window. No-op without a window.
    ///
    /// The face-at operand is an actor bind (`+0x50`), and the walk kernel
    /// resolves it the way every cross-context id resolves: the actor-list
    /// node whose `+0x50` equals it (`lhu v0,0x50(v1)` at `0x80037E88`), so the
    /// port resolves it through the scene's channel set, not through the
    /// conversation. The two differ often: of the disc's clean-decoded
    /// `CC F8 85|8E|8F` acquires, 40 of the 146 in placement records name an
    /// actor other than the record's own (often the neighbouring placement,
    /// sometimes a second actor the same talk turns to), and
    /// the 24 in object records and 861 in cutscene records have no own
    /// actor at all (`crates/engine-scene/tests/talk_face_acquire_bind_disc.rs`).
    /// A bind the channel set cannot resolve falls back to the conversation's
    /// own placement; a window with no player or nothing to face closes at
    /// once rather than holding the talk's player-targeted ops.
    ///
    /// REF: FUN_8003774C (the kernel visit), FUN_8003BC08 (visits it on `0x400`)
    /// One walk-kernel visit of a cutscene record's player face-at leg
    /// (`CutsceneTimeline::player_face`): turn the player toward the actor
    /// bind the acquire names. Returns `true` on the terminal frame, or when
    /// there is no player or nothing the bind resolves to (the leg then
    /// closes at once rather than holding the record).
    ///
    /// REF: FUN_8003774C (the 0x4C arm)
    pub fn step_player_face_leg(
        &mut self,
        ramp: &mut legaia_engine_field::inline_dialogue::TalkFaceRamp,
    ) -> bool {
        let speed = self.clock.display_frame_step.max(1);
        self.step_player_face_leg_by(ramp, speed)
    }

    /// [`Self::step_player_face_leg`] spending `speed` vsyncs of the leg: a
    /// cutscene record's legs advance one game frame at a time, by the
    /// frame step (`DAT_1F800393`).
    pub fn step_player_face_leg_by(
        &mut self,
        ramp: &mut legaia_engine_field::inline_dialogue::TalkFaceRamp,
        speed: u16,
    ) -> bool {
        let target = self.player_face_target(ramp.program[4]);
        let player = self
            .player_actor_slot
            .and_then(|slot| self.actors.get(usize::from(slot)))
            .map(|a| {
                (
                    a.move_state.world_x,
                    a.move_state.world_z,
                    a.move_state.render_26,
                )
            });
        let (Some((tx, tz)), Some((px, pz, yaw))) = (target, player) else {
            return true;
        };
        let (yaw, done) = ramp.step(px, pz, yaw as u16, tx, tz, speed);
        if let Some(slot) = self.player_actor_slot
            && let Some(actor) = self.actors.get_mut(usize::from(slot))
        {
            actor.move_state.render_26 = yaw as i16;
        }
        done
    }

    /// One walk-kernel visit of an NPC face-at leg
    /// ([`legaia_engine_field::cutscene_timeline::CutsceneTimeline::npc_faces`]): turn
    /// placement `slot` toward the actor the bind names - the player for
    /// `0xF8`. Returns `true` on the terminal frame, or when the NPC has no
    /// position or the bind resolves to nothing (the leg then ends at once).
    ///
    /// REF: FUN_8003774C (the 0x4C arm: `0xF8` resolves to `_DAT_8007C364`)
    pub fn step_npc_face_leg(
        &mut self,
        slot: u8,
        ramp: &mut legaia_engine_field::inline_dialogue::TalkFaceRamp,
    ) -> bool {
        let speed = self.clock.display_frame_step.max(1);
        self.step_npc_face_leg_by(slot, ramp, speed)
    }

    /// [`Self::step_npc_face_leg`] spending `speed` vsyncs of the leg (see
    /// [`Self::step_player_face_leg_by`]).
    pub fn step_npc_face_leg_by(
        &mut self,
        slot: u8,
        ramp: &mut legaia_engine_field::inline_dialogue::TalkFaceRamp,
        speed: u16,
    ) -> bool {
        self.step_npc_face_leg_toward(slot, ramp, speed, None)
    }

    /// [`Self::step_npc_face_leg_by`] with the bind read at `seat` when
    /// given: where it stood before a step the port took ahead of the
    /// turner's.
    pub(crate) fn step_npc_face_leg_toward(
        &mut self,
        slot: u8,
        ramp: &mut legaia_engine_field::inline_dialogue::TalkFaceRamp,
        speed: u16,
        seat: Option<(i16, i16)>,
    ) -> bool {
        let bind = ramp.program[4];
        let target = if let Some(seat) = seat {
            Some(seat)
        } else if bind == 0xF8 {
            self.player_actor_slot
                .and_then(|s| self.actors.get(usize::from(s)))
                .map(|a| (a.move_state.world_x, a.move_state.world_z))
        } else {
            // A bind an arc carries is read after the frame's arc walk
            // ([`Self::arced_seat_after_walk`]).
            self.talk_face_bind_slot(bind)
                .and_then(|s| {
                    self.arced_seat_after_walk(
                        legaia_engine_field::field_script_actor_state::ScriptActorRef::Npc(s),
                    )
                })
                .or_else(|| self.talk_face_target(bind))
        };
        let (Some((tx, tz)), Some((x, z))) = (target, self.placement_seat(slot)) else {
            return true;
        };
        // A never-posed NPC stands at the retail spawn default `0` (engine
        // `0x800`).
        let yaw = self.npcs.headings.get(&slot).copied().unwrap_or(0x800);
        let before = *ramp;
        let (new_yaw, done) = ramp.step(x, z, yaw as u16, tx, tz, speed);
        self.set_timeline_facing(Some(slot), new_yaw as i16);
        if bind != 0xF8
            && let Some(b) = self.talk_face_bind_slot(bind)
            && b != slot
            && (self.npcs.motions.contains_key(&b) || self.npcs.ambient.contains_key(&b))
            && self.actor_list_key(b) < self.actor_list_key(slot)
        {
            self.npcs
                .face_reaims
                .push(crate::world::field_npc_state::FaceReaim {
                    slot,
                    yaw: yaw as u16,
                    ramp: before,
                    speed,
                    frame: self.clock.display_frames,
                });
        }
        done
    }

    /// The face-at steps of this game frame whose bind walks ahead of the
    /// turner, stepped again on the bind's moved seat.
    ///
    /// `FUN_8003BC08` visits each actor of the list `FUN_8002519C` walks
    /// once a game frame and runs both halves on that actor's node: the walk
    /// kernel `FUN_8003774C` on a `0x400` halt (a face-at or a walk-to-tile
    /// leg) and the scripted-motion stream `FUN_80038158` (`jal` at
    /// `0x8003BD98`). A bind ahead of the turner in the list has therefore
    /// taken its step before the turner's kernel reads its `+0x14` /
    /// `+0x18`. The port steps the face-at legs ahead of the walk-to-tile
    /// legs and the streams, so this repeats each such step from the leg's
    /// state before it, once both have run. `kor5` `P2[3]` walks flat 14
    /// (`C7 0E 9E 5D 33`) and turns flat 23 onto it (`CC 17 85 14 00 0E`),
    /// both seated earlier in the record, 14 first: retail's turn lands on
    /// `0x7AF`, the bearing to the walker's seat of the same frame, where
    /// the bearing a frame behind lands on `0x800`. A bind behind the turner
    /// keeps the earlier read (`tunnelc` `P2[14]`).
    ///
    /// REF: FUN_8002519C, FUN_8003BC08, FUN_8003774C (the 0x4C and 0x47 arms), FUN_80038158
    pub(crate) fn aim_face_legs_after_streams(&mut self) {
        let frame = self.clock.display_frames;
        for r in std::mem::take(&mut self.npcs.face_reaims) {
            if r.frame != frame {
                continue;
            }
            let bind = r.ramp.program[4];
            let target = self
                .talk_face_bind_slot(bind)
                .and_then(|s| {
                    self.arced_seat_after_walk(
                        legaia_engine_field::field_script_actor_state::ScriptActorRef::Npc(s),
                    )
                })
                .or_else(|| self.talk_face_target(bind));
            let (Some((tx, tz)), Some((x, z))) = (target, self.placement_seat(r.slot)) else {
                continue;
            };
            let mut ramp = r.ramp;
            let (yaw, _) = ramp.step(x, z, r.yaw, tx, tz, r.speed);
            self.set_timeline_facing(Some(r.slot), yaw as i16);
        }
    }

    /// Arm a compass-walk leg (`B7` / `C1 <id> b0 b1`) on placement `slot`
    /// from a talk or prop record: the arm seats the op on the target's
    /// `+0x94`, raises its `0x400` and advances the caller past the op; the
    /// walk kernel takes the leg's first step in the arming frame, after the
    /// caller's slice, and the rest on the field tick
    /// ([`Self::tick_field_npc_face_legs`]).
    ///
    /// REF: FUN_801DE840 (0x801DEE90..0x801DEF1C), FUN_8003774C (the 0x37 / 0x41 arm)
    pub(crate) fn arm_npc_compass_leg(&mut self, slot: u8, body0: u8, body1: u8, rate: i32) {
        self.npcs.motions.remove(&slot);
        let mut leg = legaia_engine_field::cutscene_timeline::TimelineNpcGlide {
            slot,
            state: legaia_engine_motion_vm::motion_vm::MotionState::default(),
            body0,
            body1,
            rate,
            frames: 0,
        };
        let grid = self.clock.script_frame_delta();
        if grid > 0 && self.clock.game_tick_live {
            leg.state.speed = grid;
            if !self.step_npc_glide(&mut leg) {
                self.land_npc_leg(slot);
            } else {
                self.npcs.glide_legs.insert(slot, leg);
            }
        } else {
            self.npcs.glide_legs.insert(slot, leg);
        }
    }

    /// A motion op a prop record aims at a placement, run on that placement:
    /// a turn or face-at ([`Self::run_placement_facing_op`]), a compass walk
    /// (`B7` / `C1 <id> b0 b1`, [`Self::arm_npc_compass_leg`]) or a
    /// walk-to-tile (`C7 <id> <tx> <tz> <mode>`, the walk kernel's `0x47`
    /// leg at the mode's speed and approach; the hide tile `(127, 127)`
    /// seats at once). Each raises the target's halt and advances the
    /// caller past the op. Returns
    /// the PC past the op, or `None` when the op is none of these or the
    /// target is not a placement.
    ///
    /// REF: FUN_801DE840 (0x801DEE90..0x801DEF24, 0x801DEFC0..0x801DF054), FUN_8003774C (cases 0x37 / 0x38 / 0x41 / 0x47 / 0x4C)
    pub(crate) fn run_placement_motion_op(&mut self, bc: &[u8], pc: usize) -> Option<usize> {
        let op = *bc.get(pc)?;
        if op & 0x80 == 0 {
            return None;
        }
        let slot = self.placement_slot_for_target(*bc.get(pc + 1)?)?;
        match op & 0x7F {
            0x38 | 0x4C => self.run_placement_facing_op(bc, pc),
            0x37 | 0x41 => {
                let (body0, body1, rate) = super::field_channels::compass_walk_operands(bc, pc)?;
                self.arm_npc_compass_leg(slot, body0, body1, rate);
                Some(pc + 4)
            }
            0x47 => {
                let (b0, b1, b2) = (*bc.get(pc + 2)?, *bc.get(pc + 3)?, *bc.get(pc + 4)?);
                let decode = |b: u8| -> i16 {
                    i16::from(b & 0x7F) * 0x80 + 0x40 + if b & 0x80 != 0 { 0x40 } else { 0 }
                };
                let (tx, tz) = (decode(b0), decode(b1));
                self.npcs.glide_legs.remove(&slot);
                if (b0 & 0x7F, b1 & 0x7F)
                    == legaia_engine_field::man_field_scripts::PARKED_SENTINEL_TILE
                {
                    let hide = legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;
                    self.npcs.motions.remove(&slot);
                    self.npcs.positions.insert(slot, (hide, hide));
                } else if self.start_field_npc_motion(slot, tx, tz) {
                    if let Some(m) = self.npcs.motions.get_mut(&slot) {
                        m.state.speed = crate::world::field_npc_walk_step_speed(0x80, b2 & 7);
                        m.state.approach = b2 >> 4;
                    }
                } else {
                    self.npcs.positions.insert(slot, (tx, tz));
                }
                Some(pc + 5)
            }
            _ => None,
        }
    }

    /// Whether placement `slot` carries a leg the walk kernel has not landed
    /// yet - a compass walk, a turn, a face-at or a walk-to-tile - or landed
    /// one on the current game frame. A cross-context op aimed at it waits at
    /// the dispatcher's halted-target early-out until then.
    ///
    /// REF: FUN_801DE840 (0x801DE90C..0x801DE944), FUN_8003774C
    pub(crate) fn npc_leg_in_flight(&self, slot: u8) -> bool {
        let n = &self.npcs;
        n.glide_legs.contains_key(&slot)
            || n.rotate_legs.contains_key(&slot)
            || n.face_legs.contains_key(&slot)
            || n.motions.contains_key(&slot)
            || (self.leg_landed_this_frame(slot) && !self.passed_by_talker(slot))
    }

    /// Whether placement `slot` carries a compass walk, a turn or a face-at
    /// that no running record steps ([`Self::tick_field_npc_face_legs`] does),
    /// or landed one on the current game frame.
    ///
    /// REF: FUN_801DE840 (0x801DE90C..0x801DE944), FUN_8003774C
    pub(crate) fn npc_standing_leg(&self, slot: u8) -> bool {
        let n = &self.npcs;
        n.glide_legs.contains_key(&slot)
            || n.rotate_legs.contains_key(&slot)
            || n.face_legs.contains_key(&slot)
            || self.leg_landed_this_frame(slot)
    }

    /// Whether the actor walk has ticked placement `slot` ahead of the talk
    /// whose record is stepping now: placements tick in spawn order, so one
    /// spawned before the talker lands its leg ahead of the talker's dialog
    /// SM in the same frame, and an op aimed at it runs on that frame.
    ///
    /// REF: FUN_8002519C, FUN_8003BC08
    pub(crate) fn passed_by_talker(&self, slot: u8) -> bool {
        self.dialog.stepping_inline
            && self
                .dialog
                .stepping_inline_npc
                .is_some_and(|talker| slot < talker)
    }

    /// The placement slot a cross-context target byte names: the channel
    /// whose script id is `t` (`FUN_8003C83C`), when it is a placement - not
    /// the player (`0xF8`), the system channel (`0xFB`) or an object bind.
    pub(crate) fn placement_slot_for_target(&self, t: u8) -> Option<u8> {
        if t == 0xF8 || t == 0xFB {
            return None;
        }
        let view = self.channel_view();
        legaia_engine_field::field_channels::resolve_target(view, t)
            .map(|ci| &view[ci])
            .filter(|ch| !ch.object_bind)
            .and_then(|ch| u8::try_from(ch.placement_index).ok())
    }

    /// Where the placement a cross-context target byte names stands
    /// ([`Self::placement_slot_for_target`]), or `None` when `t` names no
    /// placement.
    pub fn npc_position_for_target(&self, t: u8) -> Option<(i16, i16)> {
        let slot = self.placement_slot_for_target(t)?;
        self.npcs.positions.get(&slot).copied()
    }

    /// The clip (`+0x5C`) and cursor (`+0x68`) of the actor a cross-context
    /// target byte names, which a record's `AD <t> 08` end-latch spin waits
    /// on: a placement's world-owned cursor, else the clip a script poked on
    /// an object bind. `None` when `t` names neither, or no clip is bound.
    ///
    /// REF: FUN_800204F8
    pub fn npc_clip_for_target(&self, t: u8) -> Option<(u8, i16)> {
        self.placement_slot_for_target(t)
            .and_then(|slot| self.npcs.clip_cursors.get(&slot))
            .or_else(|| self.props.bank.actor_clip(t))
            .map(|c| (c.anim_id, c.cursor))
    }

    /// How far the compass-walk leg (`B7` / `C1 <t> b0 b1`) a script armed on
    /// the placement target byte `t` names has run: the spent units the walk
    /// kernel keeps on the actor's `+0x54` (one per vsync, the frame step a
    /// tick). `None` while no such leg is live - before the arm, or after
    /// the landing clears the halt. Searches the talk runner's legs, the
    /// modal timeline's and every concurrent helper's.
    ///
    /// REF: FUN_8003774C (the 0x37 / 0x41 arm)
    pub fn npc_compass_walk_accum(&self, t: u8) -> Option<u16> {
        let slot = self.placement_slot_for_target(t)?;
        let in_timeline = |tl: &legaia_engine_field::cutscene_timeline::CutsceneTimeline| {
            tl.npc_glides
                .iter()
                .find(|g| g.slot == slot)
                .map(|g| g.state.op_accum)
        };
        self.npcs
            .glide_legs
            .get(&slot)
            .map(|g| g.state.op_accum)
            .or_else(|| self.cutscene.timeline.as_ref().and_then(in_timeline))
            .or_else(|| self.field_vm.helper_contexts.iter().find_map(in_timeline))
    }

    /// How far the FaceTarget leg (`CC <t> 85|8E|8F`) on the placement target
    /// byte `t` names has run: the budget frames the walk kernel keeps on the
    /// actor's `+0x54` (the frame step a tick, the arming frame's included).
    /// `None` while no such leg is live - before the arm, or after its
    /// terminal frame. Searches the same legs [`Self::npc_face_leg_in_flight`]
    /// does.
    ///
    /// REF: FUN_8003774C (the 0x4C arm)
    pub fn npc_face_leg_accum(&self, t: u8) -> Option<u16> {
        let slot = self.placement_slot_for_target(t)?;
        let in_timeline = |tl: &legaia_engine_field::cutscene_timeline::CutsceneTimeline| {
            tl.npc_faces
                .iter()
                .find(|f| f.slot == slot)
                .map(|f| f.ramp.accum)
        };
        self.npcs
            .face_legs
            .get(&slot)
            .map(|r| r.accum)
            .or_else(|| self.cutscene.timeline.as_ref().and_then(in_timeline))
            .or_else(|| self.field_vm.helper_contexts.iter().find_map(in_timeline))
    }

    /// Whether the placement a cross-context target byte names still turns
    /// on a FaceTarget leg (`4C 85` / `8E` / `8F`), from a cutscene record or
    /// any other context: retail holds its `0x400` until the leg's terminal
    /// frame (`FUN_8003774C`, `0x80038004`).
    pub fn npc_face_leg_in_flight(&self, t: u8) -> bool {
        let Some(slot) = self.placement_slot_for_target(t) else {
            return false;
        };
        let in_timeline = |tl: &legaia_engine_field::cutscene_timeline::CutsceneTimeline| {
            tl.npc_faces.iter().any(|f| f.slot == slot)
        };
        self.npcs.face_legs.contains_key(&slot)
            || self.cutscene.timeline.as_ref().is_some_and(in_timeline)
            || self.field_vm.helper_contexts.iter().any(in_timeline)
    }

    /// Whether the acquire guard refuses the facing op at `pc` for a caller
    /// the prologue's halted-target test lets through (the system script):
    /// the op acquires (a `B8 <id>` turn whose budget `op1 & 0x7F` is not
    /// zero, `0x801DEE58..0x801DEE64`; `CC <id> 85|8E|8F`), its placement
    /// target's halt is up and the spawn bracket is down
    /// (`0x801DEEB0..0x801DEED8`, `0x801E2168..0x801E2190`). The port keeps a
    /// placement's halt as its channel's `0x400` or its in-flight leg
    /// ([`Self::npc_leg_in_flight`], which counts a leg landed this game
    /// frame, as retail's bit stands until the target's own tick). The
    /// guard's other clause, a target running no script, does not arise:
    /// every placement runs a record (`+0x94 = -1` from `0x8003A464`).
    ///
    /// REF: FUN_801DE840 (0x801DEE90..0x801DEED8, 0x801E2148..0x801E2190)
    pub fn facing_acquire_refused(&self, bc: &[u8], pc: usize) -> bool {
        let (Some(&op), Some(&t)) = (bc.get(pc), bc.get(pc + 1)) else {
            return false;
        };
        let acquires = op & 0x80 != 0
            && match op & 0x7F {
                0x38 => bc.get(pc + 3).is_some_and(|op1| op1 & 0x7F != 0),
                0x4C => matches!(bc.get(pc + 2), Some(&(0x85 | 0x8E | 0x8F))),
                _ => false,
            };
        if !acquires || self.field_vm.entry_prerun || self.field_vm.object_prerun {
            return false;
        }
        let Some(slot) = self.placement_slot_for_target(t) else {
            return false;
        };
        let held = self
            .field_vm
            .channels
            .iter()
            .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
            .is_some_and(|c| c.ctx.is_halted());
        held || self.npc_leg_in_flight(slot)
    }

    /// A facing op aimed at another placement from a context that is not a
    /// cutscene timeline (the scene's system script, a talk record):
    /// `B8 <id> <op0> <op1>` - the compass write, or with a budget the
    /// `0x38` RotateToAngle leg - and `CC <id> 85|8E|8F <lo> <hi> <bind>`,
    /// the FaceTarget leg. `FUN_8003C83C` resolves `<id>` to that actor, so
    /// the op turns it, not the context running the op, and for a
    /// placement target both arms advance the caller (`0x801DEEFC`,
    /// `0x801E21B8`). Returns the PC past the op, or `None` when the op is
    /// not one of these or the target is not a placement. `rikuroa`'s entry
    /// script stands two of its chests with `B8 21 84 00` / `B8 23 84 00`.
    ///
    /// REF: FUN_801DE840 (case 0x38, 0x801E2148..0x801E21DC), FUN_8003C83C
    pub fn run_placement_facing_op(&mut self, bc: &[u8], pc: usize) -> Option<usize> {
        let op = *bc.get(pc)?;
        if op & 0x80 == 0 {
            return None;
        }
        let slot = self.placement_slot_for_target(*bc.get(pc + 1)?)?;
        match op & 0x7F {
            0x38 => {
                let (op0, op1) = (*bc.get(pc + 2)?, *bc.get(pc + 3)?);
                self.face_npc_by_cam_cfg(slot, op0, op1);
                Some(pc + 4)
            }
            0x4C => {
                let (_, ramp) =
                    legaia_engine_field::inline_dialogue::TalkFaceRamp::from_npc_acquire(bc, pc)?;
                self.face_leg_npc(slot, ramp);
                Some(pc + 6)
            }
            _ => None,
        }
    }

    /// Op `0x38`'s turn landed on placement `slot`: with a zero budget
    /// (`op1 & 0x7F == 0`) the instant compass write, otherwise the walk
    /// kernel's RotateToAngle leg, its first frame now and the rest on the
    /// field tick ([`Self::tick_field_npc_face_legs`]). A new leg replaces
    /// one the actor had in flight. Returns whether a leg is now in flight.
    ///
    /// REF: FUN_801DE840 (case 0x38), FUN_8003774C (case 0x38)
    pub(crate) fn face_npc_by_cam_cfg(&mut self, slot: u8, op0: u8, op1: u8) -> bool {
        self.npcs.face_legs.remove(&slot);
        self.npcs.rotate_legs.remove(&slot);
        if op1 & 0x7F == 0 {
            if let Some(h) =
                legaia_engine_field::man_field_scripts::facing_index_to_engine_heading(op0 & 0xF)
            {
                self.npcs.headings.insert(slot, h);
            }
            return false;
        }
        let cur = self.npcs.headings.get(&slot).copied().unwrap_or(0x800);
        let grid = self.clock.script_frame_delta();
        let mut leg = legaia_engine_field::cutscene_timeline::TimelineFacing {
            slot: Some(slot),
            state: legaia_engine_motion_vm::motion_vm::MotionState {
                yaw: (cur as u16) & 0x0FFF,
                speed: grid,
                ..Default::default()
            },
            program: [0x38, op0, op1],
            frames: 0,
        };
        if grid == 0 || !self.step_npc_rotate_leg(&mut leg) {
            self.npcs.rotate_legs.insert(slot, leg);
            true
        } else {
            self.land_npc_leg(slot);
            false
        }
    }

    /// Arm the walk kernel's RotateToAngle leg for a placement's own or
    /// cross-context budgeted op-`0x38` turn, stepped from the next field
    /// tick ([`Self::tick_field_npc_face_legs`]), whose landing clears the
    /// context's `0x400`. A new leg replaces one the actor had in flight.
    ///
    /// REF: FUN_801DE840 (case 0x38), FUN_8003774C (case 0x38)
    pub(crate) fn arm_npc_rotate_leg(&mut self, slot: u8, op0: u8, op1: u8) {
        self.npcs.face_legs.remove(&slot);
        let cur = self.npcs.headings.get(&slot).copied().unwrap_or(0x800);
        self.npcs.rotate_legs.insert(
            slot,
            legaia_engine_field::cutscene_timeline::TimelineFacing {
                slot: Some(slot),
                state: legaia_engine_motion_vm::motion_vm::MotionState {
                    yaw: (cur as u16) & 0x0FFF,
                    speed: self.clock.script_frame_delta(),
                    ..Default::default()
                },
                program: [0x38, op0, op1],
                frames: 0,
            },
        );
    }

    /// The leg a re-run spawn section's `37` / `41` / `38` at `pc` leaves on
    /// placement `slot` (op `4C C3`): armed only, for the actor's next tick
    /// to step off the seat the section has just written.
    pub(crate) fn arm_reseat_leg(&mut self, slot: u8, bc: &[u8], pc: usize) {
        use crate::world::narration::field_channels::{compass_walk_operands, rotate_operands};
        if let Some((body0, body1, rate)) = compass_walk_operands(bc, pc) {
            self.npcs.glide_legs.insert(
                slot,
                legaia_engine_field::cutscene_timeline::TimelineNpcGlide {
                    slot,
                    state: legaia_engine_motion_vm::motion_vm::MotionState::default(),
                    body0,
                    body1,
                    rate,
                    frames: 0,
                },
            );
        } else if let Some((op0, op1)) = rotate_operands(bc, pc) {
            self.arm_npc_rotate_leg(slot, op0, op1);
        }
    }

    /// Capture alignment: stand placement `flat`'s actor (`+0x50`) on a
    /// budgeted op-`0x38` turn with `spent` frames of it already run
    /// (`+0x54`), under its halt bit, as a retail state saved mid-turn holds
    /// it. `false` when no placement channel answers `flat`.
    pub fn seed_npc_turn(&mut self, flat: u16, op0: u8, op1: u8, spent: u16) -> bool {
        let Some(c) = self
            .field_vm
            .channels
            .iter_mut()
            .find(|c| !c.object_bind && c.ctx.script_id == flat)
        else {
            return false;
        };
        let Ok(slot) = u8::try_from(c.placement_index) else {
            return false;
        };
        c.ctx.flags |= 0x400;
        self.arm_npc_rotate_leg(slot, op0, op1);
        if let Some(leg) = self.npcs.rotate_legs.get_mut(&slot) {
            leg.state.op_accum = spent;
        }
        true
    }

    /// Capture alignment: put placement `flat`'s compass walk `spent` units
    /// in at `pos`, as a retail state saved mid-walk holds it. Only a leg the
    /// port has in flight with the same operands moves; `false` when none
    /// does.
    pub fn seat_npc_walk_leg(
        &mut self,
        flat: u16,
        body: (u8, u8),
        spent: u16,
        pos: (i16, i16),
    ) -> bool {
        let Some(slot) = self
            .field_vm
            .channels
            .iter()
            .find(|c| !c.object_bind && c.ctx.script_id == flat)
            .and_then(|c| u8::try_from(c.placement_index).ok())
        else {
            return false;
        };
        let Some(leg) = self
            .cutscene
            .timeline
            .iter_mut()
            .chain(self.field_vm.helper_contexts.iter_mut())
            .flat_map(|tl| tl.npc_glides.iter_mut())
            .chain(self.npcs.glide_legs.values_mut())
            .find(|g| g.slot == slot && (g.body0, g.body1) == body)
        else {
            return false;
        };
        leg.state.op_accum = spent;
        self.npcs.positions.insert(slot, pos);
        self.npcs.glide_from.remove(&slot);
        true
    }

    /// Arm the player leg a talk record's cross-context op on the player
    /// names, when it names one: `C7 F8 <tx> <tz> <mode>` (op `0x47`
    /// walk-to-tile) or `B8 F8 <op0> <op1>` (op `0x38`; a zero budget is the
    /// instant compass write, any other the RotateToAngle ramp). Returns the
    /// PC past the op, with [`InlineDialogue::player_walk`] /
    /// [`InlineDialogue::player_turn`] set when a leg is now in flight, or
    /// `None` when the op is neither. The leg's first frame runs on the
    /// next visit ([`Self::step_talk_player_legs`]), as the walk kernel
    /// runs after the dispatcher in retail's actor tick.
    ///
    /// The tile decode is the `0x47` arm's (`0x80037B84..0x80037C04`): tile
    /// `* 0x80 + 0x40`, a set high bit moving the target to the tile's far
    /// edge (`+ 0x80`). The parked sentinel tile `(0x7F, 0x7F)` arms nothing.
    ///
    /// [`InlineDialogue::player_walk`]: legaia_engine_field::inline_dialogue::InlineDialogue::player_walk
    /// [`InlineDialogue::player_turn`]: legaia_engine_field::inline_dialogue::InlineDialogue::player_turn
    // PORT: FUN_8003774C (case 0x47 target decode)
    // REF: FUN_801DE840 (0x801DEE90..0x801DEF24, 0x801DEFC0..0x801DF054)
    pub(crate) fn arm_talk_player_leg(
        &mut self,
        id: &mut legaia_engine_field::inline_dialogue::InlineDialogue,
    ) -> Option<usize> {
        let bc = &id.bytecode;
        let pc = id.pc;
        match *bc.get(pc)? {
            0xC7 => {
                let (b0, b1, b2) = (*bc.get(pc + 2)?, *bc.get(pc + 3)?, *bc.get(pc + 4)?);
                if (b0 & 0x7F, b1 & 0x7F)
                    != legaia_engine_field::man_field_scripts::PARKED_SENTINEL_TILE
                {
                    let decode = |b: u8| -> i16 {
                        i16::from(b & 0x7F) * 0x80 + if b & 0x80 != 0 { 0x80 } else { 0x40 }
                    };
                    id.player_walk = Some(legaia_engine_field::inline_dialogue::PropPlayerWalk {
                        target: (decode(b0), decode(b1)),
                        speed: crate::world::field_npc_walk_step_speed(0x80, b2 & 7),
                        approach: b2 >> 4,
                        frames: 0,
                    });
                }
                Some(pc + 5)
            }
            0xB8 => {
                let (op0, op1) = (*bc.get(pc + 2)?, *bc.get(pc + 3)?);
                if op1 & 0x7F == 0 {
                    if let Some(h) =
                        legaia_engine_field::man_field_scripts::facing_index_to_engine_heading(
                            op0 & 0xF,
                        )
                    {
                        self.set_timeline_facing(None, h);
                    }
                } else {
                    let cur = self.timeline_facing(None).unwrap_or(0x800);
                    id.player_turn = Some(legaia_engine_field::cutscene_timeline::TimelineFacing {
                        slot: None,
                        state: legaia_engine_motion_vm::motion_vm::MotionState {
                            yaw: (cur as u16) & 0x0FFF,
                            speed: 1,
                            ..Default::default()
                        },
                        program: [0x38, op0, op1],
                        frames: 0,
                    });
                }
                Some(pc + 4)
            }
            // A compass walk on the player (`B7` / `C1 F8 <b0> <b1>`): the arm
            // seats the op on the player's `+0x94` and raises its `0x400`,
            // and the talk's next op aimed at the player waits until the walk
            // kernel lands the glide. Stepped on the
            // talk's stand-in, the player never moved and the talk ran on:
            // `bubu1` `P1[7]` / `P1[22]` and `doman` `P1[15]` step Vahn
            // aside this way.
            // REF: FUN_801DE840 (0x801DEE90..0x801DEF1C), FUN_8003774C (the 0x37 / 0x41 arm)
            op @ (0xB7 | 0xC1) => {
                let (body0, body1) = (*bc.get(pc + 2)?, *bc.get(pc + 3)?);
                id.player_glide = Some(
                    legaia_engine_field::cutscene_timeline::TimelinePlayerGlide {
                        state: legaia_engine_motion_vm::motion_vm::MotionState {
                            speed: 1,
                            ..Default::default()
                        },
                        body0,
                        body1,
                        rate: if op == 0xB7 { 0x80 } else { 0x40 },
                        resume_pc: pc + 4,
                        frames: 0,
                    },
                );
                Some(pc + 4)
            }
            _ => None,
        }
    }

    /// One walk-kernel visit of the player legs a talk record armed
    /// ([`Self::arm_talk_player_leg`]): the walk first, then the turn the
    /// record reaches after it. `true` while a leg holds the player: in
    /// flight, and through the rest of the game frame it lands on.
    // REF: FUN_8003774C (cases 0x38 / 0x47)
    pub(super) fn step_talk_player_legs(
        &mut self,
        id: &mut legaia_engine_field::inline_dialogue::InlineDialogue,
    ) -> bool {
        // The talk's legs advance on the game-frame grid, as a record's do:
        // the walk kernel spends the frame step once a game frame and
        // nothing between (`FUN_8003774C`, `lbu s2,0x393` at `0x80037864`).
        let grid = self.clock.script_frame_delta();
        // A leg that landed holds the talk through the rest of its game
        // frame: the kernel ran after the talk's slice on that frame.
        if let Some(t) = self.npcs.talk_player_landed {
            if t == self.frame || grid == 0 {
                return true;
            }
            self.npcs.talk_player_landed = None;
        }
        let any_leg =
            id.player_walk.is_some() || id.player_turn.is_some() || id.player_glide.is_some();
        if grid == 0 && any_leg {
            return true;
        }
        let had_leg = any_leg;
        if let Some(mut glide) = id.player_glide.take() {
            glide.state.speed = grid;
            if self.step_player_glide(&mut glide) {
                id.player_glide = Some(glide);
                return true;
            }
        }
        if let Some(mut walk) = id.player_walk.take() {
            walk.frames += 1;
            let arrived = self.step_player_walk_leg(walk.target, walk.speed, grid, walk.approach);
            if !arrived && walk.frames < WALK_PARK_TIMEOUT {
                id.player_walk = Some(walk);
                return true;
            }
        }
        if let Some(mut leg) = id.player_turn.take()
            && {
                leg.state.speed = grid;
                !self.step_npc_rotate_leg(&mut leg)
            }
        {
            id.player_turn = Some(leg);
            return true;
        }
        if had_leg && self.clock.game_tick_live {
            self.npcs.talk_player_landed = Some(self.frame);
            return true;
        }
        false
    }

    /// Note that a free-standing leg on placement `slot` landed this tick
    /// ([`crate::world::FieldNpcState::landed_ticks`]); a no-op while the
    /// game-tick clock is down, where every tick is a frame.
    pub(crate) fn land_npc_leg(&mut self, slot: u8) {
        if self.clock.game_tick_live {
            self.npcs.landed_ticks.insert(slot, self.frame);
        }
    }

    /// Whether a leg on placement `slot` landed on the current game frame:
    /// this tick, or an earlier one with no game frame since. Retail's
    /// kernel lands it after the slice of the context that armed it, so the
    /// next op aimed at the placement runs on the following game frame.
    pub(crate) fn leg_landed_this_frame(&self, slot: u8) -> bool {
        self.npcs
            .landed_ticks
            .get(&slot)
            .is_some_and(|&t| t == self.frame || self.clock.script_frame_delta() == 0)
    }

    /// One frame of a free-standing `0x38` rotate leg; `true` once it snaps.
    pub(crate) fn step_npc_rotate_leg(
        &mut self,
        leg: &mut legaia_engine_field::cutscene_timeline::TimelineFacing,
    ) -> bool {
        leg.frames += 1;
        let r = legaia_engine_motion_vm::motion_vm::step(
            &mut leg.state,
            legaia_engine_motion_vm::motion_vm::MotionTarget::default(),
            &leg.program,
        );
        if leg.state.yaw_written {
            self.set_timeline_facing(leg.slot, leg.state.yaw as i16);
        }
        r == legaia_engine_motion_vm::motion_vm::StepResult::Done || leg.frames >= WALK_PARK_TIMEOUT
    }

    /// Arm a free-standing NPC face-at leg (a talk record's
    /// `CC <id> 85|8E|8F ..`): its first frame now, the rest on the field
    /// tick ([`Self::tick_field_npc_face_legs`]). A new leg replaces one the
    /// actor had in flight - retail overwrites `+0x94`.
    ///
    /// The leg is the target's: its own actor tick visits the walk kernel
    /// while the halt bit the acquire raised is up (`FUN_8003BC08`). The
    /// actor walk `FUN_8002519C` ticks the placements in spawn order, so a
    /// talk record that turns a placement spawned **before** its talker has
    /// already passed it this frame, and the turn's first step is the next
    /// frame's. `casino`'s ticket-counter talk runs `CC 10 85 14 00 F8` on
    /// the placement ahead of its speaker: retail turns it from the frame
    /// after the touch, where the port turned it on the touch's frame.
    ///
    /// REF: FUN_8002519C, FUN_8003BC08, FUN_8003774C (the 0x4C arm)
    pub fn face_leg_npc(
        &mut self,
        slot: u8,
        mut ramp: legaia_engine_field::inline_dialogue::TalkFaceRamp,
    ) {
        self.npcs.face_legs.remove(&slot);
        self.npcs.rotate_legs.remove(&slot);
        let grid = if self.passed_by_talker(slot) {
            0
        } else {
            self.clock.script_frame_delta()
        };
        if grid == 0 || !self.step_npc_face_leg_by(slot, &mut ramp, grid) {
            self.npcs.face_legs.insert(slot, ramp);
        } else {
            self.land_npc_leg(slot);
        }
    }

    /// One walk-kernel frame of every free-standing NPC face-at, rotate and
    /// compass-walk leg.
    /// REF: FUN_8003774C (the 0x4C arm), FUN_8003BC08
    pub(crate) fn tick_field_npc_face_legs(&mut self) {
        // Legs a record that ended this tick handed over have had this
        // frame's step on the record's own frame.
        let handed = std::mem::take(&mut self.npcs.glide_legs_handed);
        // On the game-frame grid: a vsync between two game frames moves no
        // leg, and a game frame spends the frame step.
        let grid = self.clock.script_frame_delta();
        if grid == 0 {
            return;
        }
        // A turn lands as a face leg does: the kernel's shared epilogue
        // clears the context's halt bit.
        // REF: FUN_8003774C (case 0x38)
        let own = self.own_talk_turn_slot();
        for (slot, mut leg) in std::mem::take(&mut self.npcs.rotate_legs) {
            if own == Some(slot) {
                self.npcs.rotate_legs.insert(slot, leg);
                continue;
            }
            leg.state.speed = grid;
            if !self.step_npc_rotate_leg(&mut leg) {
                self.npcs.rotate_legs.insert(slot, leg);
            } else {
                self.land_npc_leg(slot);
                if let Some(c) = self
                    .field_vm
                    .channels
                    .iter_mut()
                    .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
                {
                    c.ctx.flags &= !0x400;
                }
            }
        }
        // Face-at legs and compass walks step in actor-list order: the walk
        // kernel runs on each actor's own node of the list `FUN_8002519C`
        // walks, so a turner ahead of a walking bind reads where the bind
        // stood last frame (`World::actor_list_key`).
        // REF: FUN_8002519C, FUN_8003BC08, FUN_8003774C
        // A compass walk a placement's load-frame slice armed: the kernel
        // spends the tick's frame step (`DAT_1F800393`) against the leg's
        // budget and, on landing, clears the context's halt bit `0x400` and
        // its `+0x54` cursor (the shared epilogue), so the record can be
        // poked again.
        // REF: FUN_8003BC08 (the 0x400 kernel visit), FUN_8003774C (the 0x37 / 0x41 arm)
        let mut order: Vec<(bool, u8)> = self
            .npcs
            .face_legs
            .keys()
            .map(|&s| (true, s))
            .chain(self.npcs.glide_legs.keys().map(|&s| (false, s)))
            .collect();
        order.sort_by_key(|&(face, slot)| (self.actor_list_key(slot), !face));
        let mut faces = std::mem::take(&mut self.npcs.face_legs);
        let mut glides = std::mem::take(&mut self.npcs.glide_legs);
        for (is_face, slot) in order {
            if is_face {
                let Some(mut ramp) = faces.remove(&slot) else {
                    continue;
                };
                if own == Some(slot) {
                    self.npcs.face_legs.insert(slot, ramp);
                    continue;
                }
                // The `0x4C` arm's terminal frame clears the turning actor's
                // halt bit `0x400` (`0x80038004`), which the acquire raised on
                // its context, so the placement's record can run again.
                // REF: FUN_8003774C (0x80038004)
                if !self.step_npc_face_leg_by(slot, &mut ramp, grid) {
                    self.npcs.face_legs.insert(slot, ramp);
                } else {
                    self.land_npc_leg(slot);
                    if let Some(c) = self
                        .field_vm
                        .channels
                        .iter_mut()
                        .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
                    {
                        c.ctx.flags &= !0x400;
                    }
                }
                continue;
            }
            let Some(mut leg) = glides.remove(&slot) else {
                continue;
            };
            if handed.contains(&slot) {
                self.npcs.glide_legs.insert(slot, leg);
                continue;
            }
            leg.state.speed = grid;
            if self.step_npc_glide(&mut leg) {
                self.npcs.glide_legs.insert(slot, leg);
                continue;
            }
            self.land_npc_leg(slot);
            let pos = self.npcs.positions.get(&slot).copied();
            if let Some(c) = self
                .field_vm
                .channels
                .iter_mut()
                .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
            {
                c.ctx.flags &= !0x400;
                if let Some((x, z)) = pos {
                    c.ctx.world_x = x as u16;
                    c.ctx.world_z = z as u16;
                }
            }
        }
    }

    pub fn step_talk_face_ramp(
        &mut self,
        id: &mut legaia_engine_field::inline_dialogue::InlineDialogue,
    ) {
        let Some(mut ramp) = id.face_ramp else {
            return;
        };
        let target = self.player_face_target(ramp.program[4]).or_else(|| {
            id.npc_slot
                .and_then(|slot| self.npcs.positions.get(&slot).copied())
        });
        let player = self
            .player_actor_slot
            .and_then(|slot| self.actors.get(usize::from(slot)))
            .map(|a| {
                (
                    a.move_state.world_x,
                    a.move_state.world_z,
                    a.move_state.render_26,
                )
            });
        let (Some((tx, tz)), Some((px, pz, yaw))) = (target, player) else {
            id.face_ramp = None;
            return;
        };
        let speed = self.clock.script_frame_delta();
        if speed == 0 {
            return;
        }
        let (yaw, done) = ramp.step(px, pz, yaw as u16, tx, tz, speed);
        if let Some(slot) = self.player_actor_slot
            && let Some(actor) = self.actors.get_mut(usize::from(slot))
        {
            actor.move_state.render_26 = yaw as i16;
        }
        id.face_ramp = if done { None } else { Some(ramp) };
    }

    /// Where placement `slot` stands: its surfaced position, or the seat its
    /// own context holds. A placement with no text and no prologue seat that
    /// moved it never gets a surfaced position, yet retail's actor stands
    /// there all the same and its face-at legs run: `jagaroom` `P1[2..=7]`,
    /// the statues turned onto the centre by `CC <id> 85 00 00 26`.
    pub(super) fn placement_seat(&self, slot: u8) -> Option<(i16, i16)> {
        self.npcs.positions.get(&slot).copied().or_else(|| {
            self.channel_view()
                .iter()
                .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
                .map(|c| (c.ctx.world_x as i16, c.ctx.world_z as i16))
        })
    }

    /// Where the actor a talk's face-at bind names stands: the channel whose
    /// script id (`+0x50`) equals `bind` (`FUN_8003C83C`'s list walk) - a
    /// placement's live position, or an object-bind context's own seat.
    /// `None` for the specials and for an id no channel carries.
    // REF: FUN_8003C83C (the id resolve the kernel's FaceTarget arm shares)
    pub(super) fn talk_face_target(&self, bind: u8) -> Option<(i16, i16)> {
        let view = self.channel_view();
        let ch = &view[legaia_engine_field::field_channels::resolve_target(view, bind)?];
        let own = (ch.ctx.world_x as i16, ch.ctx.world_z as i16);
        if ch.object_bind {
            return Some(own);
        }
        let slot = u8::try_from(ch.placement_index).ok()?;
        Some(self.npcs.positions.get(&slot).copied().unwrap_or(own))
    }

    /// [`Self::talk_face_target`] for the player's own leg: his node sits on
    /// list `_DAT_8007C34C`, which the walk makes before the placements'
    /// `_DAT_8007C354`, so his kernel reads a compass-walking bind where it
    /// stood before this frame's step. `town01`'s player turning to the
    /// villager walking up to him (flat `70`, `4` a frame) lands on the
    /// bearing of the frame before.
    ///
    /// REF: FUN_8002519C, FUN_8003BC08, FUN_8003774C (0x80037EB4..0x80037EC4)
    fn player_face_target(&self, bind: u8) -> Option<(i16, i16)> {
        let frame = self.clock.display_frames;
        self.talk_face_bind_slot(bind)
            .and_then(|slot| self.npcs.glide_from.get(&slot))
            .filter(|&&(at, ..)| at == frame)
            .map(|&(_, x, z)| (x, z))
            .or_else(|| self.talk_face_target(bind))
    }

    /// The placement slot a face-at bind names, when it names a placement
    /// ([`Self::talk_face_target`]'s resolve).
    // REF: FUN_8003C83C
    pub(super) fn talk_face_bind_slot(&self, bind: u8) -> Option<u8> {
        let view = self.channel_view();
        let ch = &view[legaia_engine_field::field_channels::resolve_target(view, bind)?];
        if ch.object_bind {
            return None;
        }
        u8::try_from(ch.placement_index).ok()
    }

    /// Live-loop bridge for the inline-script runner: when [`crate::world::WorldToggles::use_vm_dialogue`]
    /// is set, this starts the runner the frame a field dialogue opens (from
    /// [`legaia_engine_field::dialog_state::DialogState::current`]'s inline buffer), steps it from the current pad
    /// edges (Cross/Circle = confirm, Up/Down = menu cursor), and tears it down
    /// (clearing `current_dialog`) when the conversation ends. No-op when the
    /// flag is off (an expansion pack's line excepted), so the default
    /// simplified path is untouched.
    pub fn drive_inline_dialogue(&mut self) {
        // An expansion pack's line has no simplified twin: it is compiled
        // inline-script bytes (`World::expansion_say`) and only this runner
        // pages it, so it steps whatever the toggle says. Without this a
        // `--simple-dialogue` window, or any driver that leaves the toggle
        // off, parks on the pack's first line forever.
        let pack_line = self
            .dialog
            .inline
            .as_ref()
            .is_some_and(|d| self.expansion.quests.dialog.is_pending_run(&d.bytecode));
        if !self.toggles.use_vm_dialogue && !pack_line {
            return;
        }
        // A prop-bound record run (door / cupboard) is stepped by its own
        // driver ([`Self::step_prop_interaction`]) with prop-actor bridging;
        // stepping it here too would double-run its VM slices.
        if self
            .dialog
            .inline
            .as_ref()
            .is_some_and(|id| id.prop_anchor.is_some())
        {
            return;
        }
        // A speaker its proxy handed the talk to behind its own visit waits
        // for the next game frame.
        if let Some((t, _)) = self.npcs.talk_handed_at {
            if t == self.frame || self.clock.script_frame_delta() == 0 {
                return;
            }
            self.npcs.talk_handed_at = None;
        }
        let touched_now = self.dialog.inline.is_none();
        // Start the runner the frame a dialogue request appears. When the opened
        // NPC carries a prologue record, run it from the entry PC so the
        // interaction prologue (segment selection) executes; otherwise start at
        // the first segment from the request's inline buffer.
        if self.dialog.inline.is_none() {
            if let Some(prologue) = self.dialog.active_inline_prologue.take() {
                let mut runner =
                    legaia_engine_field::inline_dialogue::InlineDialogue::with_prologue(
                        std::sync::Arc::new(prologue.body),
                        prologue.entry_pc,
                        prologue.first_segment,
                    );
                // A live cursor runs as the dialog SM runs it: an executed
                // `0x21` before any box ends the talk (see
                // `InlineDialogPrologue::resume`).
                runner.resumed = prologue.resume;
                runner.npc_slot = self.dialog.active_inline_slot.take();
                self.dialog.inline = Some(runner);
            } else if let Some(req) = self.dialog.current.as_ref() {
                if !req.inline.is_empty() {
                    let slot = self.dialog.active_inline_slot.take();
                    self.start_inline_dialogue(req.inline.clone());
                    if let Some(runner) = self.dialog.inline.as_mut() {
                        runner.npc_slot = slot;
                    }
                } else {
                    return;
                }
            } else {
                return;
            }
        }
        let confirm = self.input.confirm_pressed() || self.input.cancel_pressed();
        let up = self.input.just_pressed(input::PadButton::Up);
        let down = self.input.just_pressed(input::PadButton::Down);
        // A clip the slice binds on a placement linked behind the talker takes
        // that placement's own tick later in the same walk, as well as the
        // bind's step.
        let talker = self.dialog.inline.as_ref().and_then(|d| d.npc_slot);
        self.npcs.owed_frame_ticks = Some(Default::default());
        self.step_inline_dialogue(confirm, up, down);
        let owed = self.npcs.owed_frame_ticks.take().unwrap_or_default();
        self.tick_owed_clips_behind(talker, owed);
        if self.dialog.inline.as_ref().is_some_and(|d| d.is_done()) {
            // A record that ends on the touch's own frame (`44 <record>`,
            // `21`: `jiji` `P1[6]`, `town0d` `P1[2]`) still had the player
            // engaged from his node to its own, so the streams ahead of it
            // stand this frame (`World::ambient_engage_release_held`).
            // REF: FUN_801D5B5C, FUN_80039B7C (0x80039EE8..0x80039F14)
            if touched_now && let Some(slot) = talker {
                self.npcs.ambient_engaged = true;
                self.npcs.ambient_engage_owner =
                    Some(crate::world::AmbientEngageOwner::Placement(slot));
            }
            // A talk that ended on a parking post-box byte leaves the actor's
            // cursor there (retail `actor[+0x9E]`), and the next talk on the
            // same actor resumes from it - `retock`'s innkeeper re-enters
            // through its `26` loop-back and its acquire.
            if let Some(id) = self.dialog.inline.as_ref()
                && let (Some(pc), Some(slot)) = (id.parked_pc, id.npc_slot)
                && let Some(rec) = self.npcs.dialog_prologue.get_mut(&slot)
            {
                rec.entry_pc = pc;
                rec.resume = true;
                // One retail cursor: an engagement of the context
                // (`B1 <id> 08`, the interaction timeline) resumes here too.
                if let Some(c) = self
                    .field_vm
                    .channels
                    .iter_mut()
                    .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
                {
                    c.pc = pc;
                }
            }
            // A talk that ended on an executed raw `0x21` leaves the actor's
            // own context there too: the talk and the placement are one
            // retail context (`actor[+0x9E]`), and an engagement of that
            // context (`B1 <id> 08`) resumes past the `0x21`. Xain's fight
            // (`tunnelc` P1[4]: `3E FF 0A`, `21`) is staged from a talk, and
            // the system script's post-battle engagement runs the scene after
            // it (`+0xC45`, which sets `0x1D5`).
            if let Some(id) = self.dialog.inline.as_ref()
                && id.parked_pc.is_none()
                && let Some(slot) = id.npc_slot
                && id.pc > 0
                && id.bytecode.get(id.pc - 1) == Some(&0x21)
                && id.visited.get(id.pc - 1).copied().unwrap_or(false)
            {
                if let Some(c) = self
                    .field_vm
                    .channels
                    .iter_mut()
                    .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
                {
                    c.pc = id.pc;
                }
                // ...and the next talk resumes there too: the dialog SM
                // stores the forwarded PC before it tests for the `0x21`
                // (`sh a1,0x9e(s2)` in the delay slot at `0x80039E24`).
                // Restarting at the interaction entry instead re-ran a
                // chest's grant on every touch: `39 <item>`, `50 <flag>`,
                // `21` is where its talk ends, and the `26` to the
                // "treasure chest is empty!" loop sits behind it.
                // REF: FUN_80039B7C
                if let Some(rec) = self.npcs.dialog_prologue.get_mut(&slot)
                    && id.pc < rec.body.len()
                {
                    rec.entry_pc = id.pc;
                    rec.resume = true;
                }
            }
            self.dialog.inline = None;
            self.dialog.current = None;
            // Drop the interaction's staging slots with it. They are consumed
            // by `take()` when the runner starts, so a leftover is always a
            // *second* arm of the same interaction - and this function's own
            // start arm would then relaunch the conversation on the next
            // frame, with no input, forever. The probe no longer re-arms them
            // mid-conversation (see `tick_field_interaction_probe`); clearing
            // here makes the restart unrepresentable rather than merely
            // unreachable, because any future caller of
            // `trigger_field_interact` would otherwise re-open the same trap.
            self.dialog.active_inline_prologue = None;
            self.dialog.active_inline_slot = None;
            self.pending_field_events
                .push(legaia_engine_field::field_events::FieldEvent::DialogDismissed);
        }
    }
}

/// The talker's own actor-word ops a talk steps on the talker's channel
/// context rather than on its stand-in: the nibble-4 words (`4C 40` scale,
/// `42` height, `43` / `44` tilt, `45` look, `48` heading), the model set
/// `4C 50`, the height law `4C D9` / `DA`, the ambient install `34 3x` and
/// the morph lanes `4B`. The clip-control word, the rate `4C 41`, the clip
/// `22` and the cursor ops stay on the stand-in, which the talk slice bridges
/// to the placement.
///
/// The morph arm writes the resolved actor's lanes, and the stand-in is no
/// actor: `vozz` `P1[7]`, the Genesis Tree's revival, re-arms the tree's own
/// four lanes with `CB 0B 04 02 ..` (rise `0x199`, fall `0x0B` / `0x11` /
/// `0x22` / `0x22`) before it primes the envelope. On the stand-in the arm
/// went nowhere and the prime ran the prologue's `0x1000` rates, so the
/// withered tree dropped to the grown one in four frames where retail grows
/// it over some five hundred.
/// REF: FUN_801DE840 (the op-`0x4B` arm `0x801E0820..0x801E08C0`), FUN_80020740
fn is_talker_actor_word_op(bytecode: &[u8], pc: usize) -> bool {
    let Some(&b) = bytecode.get(pc) else {
        return false;
    };
    let sub = bytecode
        .get(pc + if b & 0x80 != 0 { 2 } else { 1 })
        .copied();
    match b & 0x7F {
        0x34 => sub.is_some_and(|s| s >> 4 == 3),
        0x4C => matches!(sub, Some(0x40 | 0x42..=0x45 | 0x48 | 0x50 | 0xD9 | 0xDA)),
        // The class bit `0x400000` (`31 16` / `32 16`): the dialog SM's exit
        // tests it on the talker's own `+0x10` to decide the heading restore
        // (`0x80039CD8`, `0x80039EAC`), so a talk that raises or drops it
        // writes the talker's word, not the stand-in's.
        0x31 | 0x32 => sub == Some(0x16),
        0x4B => true,
        _ => false,
    }
}

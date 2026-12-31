//! Field-host bodies for the BGM op and the op-`0x36` sound-cue op.

use super::*;

impl FieldHostImpl<'_> {
    pub(super) fn bgm(&mut self, mut text_id: u16, sub_op: u8) {
        // Free-roam picker staging: a park start inside the entry window
        // plays the track the picked scene's arrival inherits
        // (`FieldVmState::picker_bgm_inherit`), the music retail's own door
        // would have brought; a real start first wins and drops it.
        if matches!(sub_op, 1 | 9) && self.in_free_roam_entry_window() {
            if text_id == crate::world::BGM_PARK_SENTINEL {
                if let Some(id) = self.world.field_vm.picker_bgm_inherit.take() {
                    text_id = id;
                }
            } else if self.world.field_vm.picker_bgm_inherit.take().is_some() {
                self.world.field_vm.picker_start_kept = true;
            }
        }
        // Sub-ops 1 (start) and 9 (start behind a load barrier) are the only
        // writers of the track id `_DAT_8007BAC8` (`0x801E012C`,
        // `0x801E0254`). The other sub-ops are control words - pause (2, 3),
        // re-attach (4, `0x801E0180`), volume, commit - that leave the id
        // alone, so none of them clears `current_bgm` either.
        // Pause bit 1 of `_DAT_8007B750`: raised by 2 / 3, ended by a plain
        // start (`0x801E0104..0x801E0114`), the re-attach and the commit. A
        // held start leaves it: sub-op 9 ORs bit 0 in and nothing else
        // (`0x801E024C..0x801E0260`), so a slot paused before the select stays
        // paused through the walk.
        match sub_op {
            2 | 3 => self.world.audio.bgm_script_paused = true,
            1 | 4 | 0xA => self.world.audio.bgm_script_paused = false,
            _ => {}
        }
        // Sub-op 2's stop rewinds the score whole, where the pause keeps it.
        // REF: FUN_800266E0
        if sub_op == 2 {
            self.world.audio.bgm_slot_stops = self.world.audio.bgm_slot_stops.wrapping_add(1);
            if self.world.field_bgm_source_open() {
                self.world.note_field_bgm_stopped();
            }
        }
        // The stop (sub-op 2's `FUN_800266E0`), the replay (sub-op 4's
        // `FUN_80026478`) and the commit (sub-op `0xA`'s `FUN_800266E0`)
        // each disarm a timed release (`sw zero,0x808(gp)` at `0x800266F4` /
        // `0x800264A0`): a `9 · 5 · 0xA` whose commit comes first never
        // stops the track it attaches. The pause (sub-op 3, `FUN_80026740`)
        // leaves it armed.
        if matches!(sub_op, 2 | 4 | 0xA) {
            self.world.disarm_sound_release();
        }
        // Sub-op 4 replays the slot's score from its top (`FUN_80026478` at
        // `0x801E0180` resets the read cursor and sets the play flag), and
        // the call runs inside the op, on the frame whose tick runs the
        // record: `bubu2` `P2[2]`'s replay at vsync `5109` restarts a score
        // its fade had stopped at `4554`.
        // REF: FUN_80026478
        if sub_op == 4 {
            self.world.audio.bgm_replays = self.world.audio.bgm_replays.wrapping_add(1);
            self.world.note_field_bgm_replayed();
        }
        // Sound-flag bit 2 up - raised by sub-op 6 and not yet cleared by the
        // field init (`0x801D7348`), or the init's install slice still open
        // over it: the poller copies the requested index onto the loaded one
        // and loads nothing (`0x80024518` -> `0x80024560`). The word takes
        // the id, the slot keeps what it holds, and no commit is owed (the
        // load never runs, so a sub-op 9's bit 0 never meets a settle).
        if matches!(sub_op, 1 | 9)
            && u32::from(text_id) == legaia_engine_system::mode_entry_init::FIELD_BGM_TWO_PART_ID
        {
            self.world.audio.credits_latch = true;
        }
        use legaia_engine_system::sound_state::{BgmRequestHold, bgm_request_hold};
        let hold = bgm_request_hold(
            self.world.audio.keep_audio_across_field_init || self.world.audio.bgm_entry_latch,
            text_id,
        );
        if matches!(sub_op, 1 | 9) && hold == Some(BgmRequestHold::KeepAudio) {
            if text_id == crate::world::BGM_PARK_SENTINEL {
                self.world.audio.bgm_parked_over_track = self.world.field_bgm_source_open();
            }
            self.world.audio.bgm_word_latched |= self.world.audio.current_bgm != Some(text_id);
            self.world.audio.current_bgm = Some(text_id);
            self.world.audio.bgm_swap.cancel();
            self.world.pending_field_events.push(FieldEvent::Bgm {
                text_id,
                sub_op: crate::world::BGM_SUB_OP_ENGINE_LATCH,
            });
            return;
        }
        if sub_op == 1 || sub_op == 9 {
            // A new word outside the field init starts the swap poller's
            // walk: the requested index parts from the loaded one
            // (`0x80024584`) and the install comes a settle and a read later.
            // The same word is no change, and the park sentinel never loads
            // (`0x80024558`). Inside the init the init's own loop runs the
            // poller to completion with the load.
            if self.world.audio.current_bgm != Some(text_id) {
                self.world.audio.bgm_word_latched = false;
            }
            if self.world.audio.current_bgm != Some(text_id)
                && hold != Some(BgmRequestHold::Park)
                && !self.world.audio.bgm_field_init_open
            {
                // The read runs to the stage-3 pass that finds it done; the
                // stage-4 pass, a game frame on, is the one that raises bit 3.
                let step = u16::from(self.world.clock.frame_step.max(1));
                let read = self.world.bgm_swap_read_vsyncs(text_id);
                // A walk past its own stage 2 left the slot closed, unless
                // a sub-op 9 holds the occupant.
                let audio = &self.world.audio;
                self.world.audio.bgm_slot_close_due = sub_op == 1
                    && !audio.start_pending_commit
                    && self.world.field_bgm_source_open()
                    && (!audio.bgm_swap.in_flight() || audio.bgm_slot_close_due);
                self.world.audio.bgm_swap.start(read + step);
                self.world.audio.bgm_install_price_owed = Some(text_id);
                // Stage 2 tears the slot down (`FUN_800266E0` at
                // `0x80024648`) unless a sub-op 9 holds it for the commit.
                if sub_op == 1 {
                    self.world.disarm_sound_release();
                    self.world.audio.bgm_slot_closes =
                        self.world.audio.bgm_slot_closes.wrapping_add(1);
                }
            }
            // The park word ends a walk in flight: the poller copies requested
            // onto loaded and leaves before the stage table (`0x80024558` ->
            // `0x8002458C`), so a later select's barrier has nothing to wait on.
            if hold == Some(BgmRequestHold::Park) {
                // Inside the field init the slot is the one its close left
                // empty: a start ahead of the park in the same slice never
                // loaded. A walk's stage 2 empties it too (`0x80024648`),
                // where no sub-op 9 holds the occupant for a commit.
                let audio = &self.world.audio;
                let emptied = audio.bgm_field_init_open
                    || (audio.bgm_swap_in_flight() && !audio.start_pending_commit());
                self.world.audio.bgm_parked_over_track =
                    !emptied && self.world.field_bgm_source_open();
                self.world.audio.bgm_swap.cancel();
            }
            self.world.audio.current_bgm = Some(text_id);
            // Sub-op 9 also raises the script-owned start bit 0 of
            // `_DAT_8007B750` (`0x801E0260`): the poller holds the outgoing
            // track in the slot until the sub-op 0xA commit.
            if sub_op == 9 {
                self.world.audio.start_pending_commit = true;
            }
        } else if sub_op == 0xA {
            // The commit (`0x801E0264`) sets the release-ack bit 4, on which
            // the poller installs the incoming track and clears bit 0
            // (`0x8002472C`).
            // A commit with a held start releases the slot's occupant
            // (`FUN_800266E0`, then the close `FUN_80026520` at `0x801E029C`):
            // the outgoing score is silent until the install.
            if self.world.audio.start_pending_commit {
                self.world.audio.bgm_slot_stops = self.world.audio.bgm_slot_stops.wrapping_add(1);
                self.world.audio.bgm_fade_vsyncs = 0;
                self.world.audio.bgm_parked_over_track = false;
                // A held select of the track already loaded walks no swap:
                // the slot plays it again from its top at the commit.
                if !self.world.audio.bgm_swap_in_flight() {
                    self.world.audio.bgm_slot_installs =
                        self.world.audio.bgm_slot_installs.wrapping_add(1);
                }
            }
            self.world.audio.start_pending_commit = false;
            // The release closes the slot's occupant (`FUN_80026520` at
            // `0x801E029C`), whose `VSync(0)` holds the frame a vblank.
            self.world.note_field_frame_vsync_wait();
        } else if sub_op == 6 {
            // Sub-6 raises sound-flag bit 2 (`0x801E01D8`): the next field
            // init keeps the audio ([`World::release_field_init_voices`]).
            self.world.audio.keep_audio_across_field_init = true;
        } else if sub_op == 7 {
            // Sub-7 stores the next fight's battle sound set `_DAT_8007B880`
            // and makes no sequencer call: `lbu v1,0x1(s6)` tests the
            // operand's **high** byte (`s6` is the little-endian halfword)
            // against `0xFF` (store `-1`), else the halfword `FUN_8003CE9C`
            // reads, sign-extended, is stored (`0x801E01DC..0x801E0208`).
            // The shipped operands (`0..=8`, `0xFFFF`) read the same either
            // way; `0x00FF` is set 255, not `-1`, and `0x8000..` negative.
            self.world.audio.battle_sound_set = if text_id >> 8 == 0xFF {
                -1
            } else {
                i32::from(text_id as i16)
            };
        } else if sub_op == 5 {
            // Sub-5 is the timed release: retail's handler is
            // `FUN_800267A8(0, s16_operand)` at `0x801E01B4` (the operand is
            // the same `FUN_8003CE9C` read every other sub-op takes), which
            // arms the sound-source auto-release for `operand` vsyncs. The
            // frame-begin tick (`FUN_800267FC`) counts it down and raises
            // `pending_sound_release` on expiry.
            // PORT: FUN_800267A8 (live wiring; the arm record itself is
            // `legaia_engine_system::scus_leaf_kernels::TimedSoundArm`)
            self.world.arm_sound_release(i32::from(text_id));
        }
        // Free-roam picker staging: drop an ENTRY-WINDOW pause. A scene's
        // entry script may park the just-started BGM for a story moment the
        // choreography repairs (town01 `P1[0]` `+0x61`: silent dawn while
        // flag 0x225 is clear, restarted by the opening records' sub-9
        // starts). A picker visit runs no choreography, so the pause would
        // hold forever - the "music dies a second into the scene" report.
        // Pauses issued after the window (dialog / cutscene beats the
        // player triggers) route normally.
        if sub_op == 2 && self.in_free_roam_entry_window() {
            return;
        }
        self.world
            .pending_field_events
            .push(FieldEvent::Bgm { text_id, sub_op });
    }

    /// Op 0x35's re-run barriers against the swap poller's clock (see
    /// `FieldAudioHost::bgm_ready`). Only a walk
    /// this world's clock runs holds a pass: a sub-op `0xA` with no select in
    /// flight would wait on a bit 3 nothing raises, and is let through.
    pub(super) fn bgm_ready(&mut self, sub_op: u8) -> bool {
        let swap = &self.world.audio.bgm_swap;
        match sub_op {
            9 => !swap.in_flight(),
            0xA => !swap.in_flight() || swap.load_settled(),
            _ => true,
        }
    }

    /// A free-roam picker staging's entry window
    /// ([`crate::world::FREE_ROAM_ENTRY_PAUSE_WINDOW`] frames from the
    /// staging).
    fn in_free_roam_entry_window(&self) -> bool {
        self.world.field_vm.free_roam_staging
            && self
                .world
                .clock
                .display_frames
                .saturating_sub(self.world.field_vm.free_roam_entry_frame)
                < crate::world::FREE_ROAM_ENTRY_PAUSE_WINDOW
    }

    pub(super) fn scene_fade(&mut self, op0_word: u16, op1_word: u16) -> SceneFadeResult {
        // Op `0x36` is the sound-cue op, not a fade (the `SceneFade` event
        // name predates the handler being read): retail decodes two s16
        // operands and, when bit 15 of the first is set, runs a five-way
        // sub-switch on its low bits. Two of those sub-ops are the pending-cue
        // ring's producer pair, and the engine models both.
        //
        // * sub-`0` - `FUN_80035B50(arg)` enqueues the cue, parks its slot at
        //   `gp+0x15A` and zeroes that slot's delay word.
        // * sub-`4` - `FUN_80035BAC(arg)` stores `arg` as the parked slot's
        //   delay, i.e. schedules the cue instead of firing it.
        //
        // Two gates ride on top of the sub-switch, both read off
        // `0x801E030C..0x801E0444` and both keyed on the side-band
        // request/acknowledge pair `_DAT_8007BABC` / `_DAT_8007BAA0`
        // (`World::audio.sound_stream`) plus the dev/dual-mode word
        // `_DAT_8007B868` (`World::audio.dual_mode_gate`, `0` in retail):
        //
        // * bit-15 **set**: `_DAT_8007B868 != 0` skips the whole sub-switch
        //   (`bnez v0,0x801DF898` at `0x801E031C`). Subs `0`, `1` and `2`
        //   then consult the pair; subs `3` and `4` do not.
        // * bit-15 **clear**: the pair is a *precondition* on the XA arm
        //   (`bne a0,v0,0x801DEE4C` at `0x801E040C`) which
        //   `_DAT_8007B868 != 0` bypasses (`bnez v0,0x801E0414`).
        //
        // The doc this port was written from said the gate covered subs
        // `0`/`2`/`3` and stopped at the bit-15-set arm; the bytes say subs
        // `0`/`1`/`2` and the bit-15-clear arm, with sub `3` ungated.
        //
        // Both producer calls also cross to the host's audio ring as
        // `SfxRingOp`s (`World::take_sfx_ring_ops`), which is what sounds the
        // cue; the pair above is the engine-core mirror the gates read.
        //
        // PORT: FUN_80035BAC (live wiring; the table itself is
        // `legaia_engine_system::scus_leaf_kernels::SfxCueDelays`)
        // REF: FUN_80035B50
        // REF: FUN_800243F0 (the driver that settles the pair)
        // `0xFFFF` is tested ahead of everything (`0x801E02E4..0x801E0308`):
        // the op waits while the drive word `_DAT_8007BC20` is up - a field
        // XA one-shot still inside its read span - and then advances with
        // no other effect.
        if op0_word == 0xFFFF {
            if self.world.field_xa_busy() && !self.world.audio.replay_xa_spent {
                return SceneFadeResult::Busy;
            }
            self.world
                .pending_field_events
                .push(FieldEvent::SceneFade { op0_word, op1_word });
            return SceneFadeResult::Done;
        }
        let dev_gate = self.world.audio.dual_mode_gate != 0;
        if op0_word & 0x8000 != 0 {
            if dev_gate {
                // Retail never reaches this: the arm is skipped whole and
                // the op advances.
                self.world
                    .pending_field_events
                    .push(FieldEvent::SceneFade { op0_word, op1_word });
                return SceneFadeResult::Done;
            }
            match op0_word & 0x7FFF {
                0 => {
                    if !self.world.audio.sound_stream.is_settled() {
                        return SceneFadeResult::Busy;
                    }
                    // The enqueue writes the slot the cursor names, parks it,
                    // then advances the cursor - so the parked slot stays the
                    // written one until the next enqueue.
                    let slot = self.world.audio.sfx_cue_cursor;
                    self.world.audio.sfx_cue_cursor = self.world.audio.sfx_cue_delays.park(slot);
                    self.world.audio.sfx_parked_slot = slot;
                    // `jal 0x80035B50` with `a0 = (s16)op1_word`
                    // (`0x801E0344..0x801E034C`): the cue id goes to the
                    // host ring.
                    self.world.audio.sfx_ring_ops.push(
                        legaia_engine_system::sound_state::SfxRingOp::Push(op1_word as i16),
                    );
                }
                1 => {
                    // The store only: the acknowledge is the swap poller's,
                    // a CD read later, and the slot-6 latch rises with it
                    // (`World::request_side_band`).
                    if !self.world.request_side_band(i32::from(op1_word as i16)) {
                        return SceneFadeResult::Busy;
                    }
                }
                2 => {
                    if !self.world.audio.sound_stream.is_settled() {
                        return SceneFadeResult::Busy;
                    }
                }
                4 => {
                    let parked = self.world.audio.sfx_parked_slot;
                    self.world
                        .audio
                        .sfx_cue_delays
                        .set_delay(parked, op1_word as i16);
                    self.world.audio.sfx_ring_ops.push(
                        legaia_engine_system::sound_state::SfxRingOp::SetLastDelay(op1_word as i16),
                    );
                }
                // Sub `3` (`FUN_801D8450`) is ungated: it stops the top two
                // voices, closes VAB slot 6 and clears the field-bank latch,
                // so the next field init reloads PROT 0876.
                3 => self.world.release_field_audio(),
                // Every sub `>= 5` advances unconditionally.
                _ => {}
            }
        } else if !dev_gate && !self.world.audio.sound_stream.is_settled() {
            return SceneFadeResult::Busy;
        } else if op0_word & 0x7FFF == 0 {
            // `sel & 0x7FFF == 0` is `FUN_80019794(arg >> 3)`, the seek-ahead
            // to the clip a later one-shot plays (`0x801E0430`): it queues
            // nothing, and its non-zero answer holds the op at its PC
            // (`bnez v0,0x801E3628` at `0x801E0438`) while the starter steps.
            if self.world.field_xa_seek_ahead((op1_word as i16 >> 3) as u8) {
                return SceneFadeResult::Busy;
            }
        } else {
            // The CD-XA arm (`0x801E0420`): `FUN_8003D53C(arg >> 3, arg & 7,
            // sel)`, `arg` the second s16 operand. It lands on the field XA
            // queue both hosts drain (`World::push_field_xa_cue`).
            // REF: FUN_8003D53C
            let arg = op1_word as i16;
            self.world
                .push_field_xa_cue((arg >> 3) as u8, (arg & 7) as u8, op0_word);
        }
        self.world
            .pending_field_events
            .push(FieldEvent::SceneFade { op0_word, op1_word });
        SceneFadeResult::Done
    }
}

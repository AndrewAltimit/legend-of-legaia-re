//! Wiring for the sparring-tutorial prompt machine: the
//! `CommandPhase -> ctx[+0x06]` bridge, the box queue, and the hook points the
//! command flow calls into.
//!
//! [`legaia_engine_battle::battle_tutorial`] is the ported machine; this is what makes it
//! *fire*. Retail's hook key is the command-flow byte `ctx[+0x06]`
//! ([`legaia_engine_battle_menus::battle_flow`]), which the engine has to recompose from its split
//! command session + submenus.
//!
//! ## Frame shape
//!
//! 1. Each time the command flow *changes* the flow state,
//!    [`BattleState::set_battle_flow`] drains the prompts the edge's sub-draw
//!    step frees, clears the one-shot latch and dispatches the hook; the
//!    boxes the `(state, lesson)` cross-product yields register once the
//!    state's glide has landed ([`BattleState::register_due_tutorial_boxes`])
//!    and then stand. None of them holds the battle.
//! 2. A hook that takes the rewind exit reopens the command menu instead of
//!    letting the action through - the wrong-lesson bounce - and arms the
//!    countdown that holds the flow ([`World::sparring_rewind_holds`]).
//! 3. The box queue ([`World::tick_battle_tutorial_boxes`]) carries only the
//!    sparring caption and the battle-open banner, which do park the tick.

use super::*;

use legaia_engine_battle_menus::battle_flow::ActiveTutorialBox;

impl World {
    /// Retail's own sparring-tutorial condition, consumed at battle entry.
    ///
    /// Tests [`legaia_engine_battle::battle_tutorial::TUTORIAL_ARM_FLAG`] in the system-flag
    /// bank and, when it is set, clears it and reports the armed stage. The
    /// clear is what makes the tutorial fire for exactly one battle - the same
    /// `TEST` / `CLEAR` pair the entity SM's battle-entry tail runs before it
    /// writes the stage-id byte `_DAT_8007B64A`.
    ///
    /// The flag itself is set by the field VM executing town01's Tetsu record
    /// (`50 19`, two ops before its `3E FF` battle-entry op), so this needs no
    /// host cooperation: any host that runs the field VM and enters battles
    /// gets the tutorial in the same fight retail does, and no other.
    ///
    /// The tail's arithmetic itself lives in
    /// [`legaia_engine_battle::battle_tutorial::stage_id_at_battle_entry`], which carries the
    /// `PORT` anchor; this is its live consumption site.
    ///
    /// REF: FUN_801DA51C (`0x801DA698..0x801DA6B0`)
    pub fn take_battle_tutorial_arm(&mut self) -> bool {
        use legaia_engine_battle::battle_tutorial::{
            TUTORIAL_ARM_FLAG, TUTORIAL_STAGE_ID, stage_id_at_battle_entry,
        };
        let armed = self.system_flag_test(TUTORIAL_ARM_FLAG);
        // Retail writes the stage id unconditionally (0 in the delay slot) and
        // only overwrites it on the set arm; going through the same resolver
        // keeps the "which stage overlay" question in one place.
        if stage_id_at_battle_entry(armed) != TUTORIAL_STAGE_ID {
            return false;
        }
        self.system_flag_clear(TUTORIAL_ARM_FLAG);
        true
    }

    /// Whether the next [`World::enter_battle`] is the sparring tutorial: the
    /// disc's one-shot arm flag is up (not consumed - the entry consumes it)
    /// or a host forced it with [`BattleState::prime_battle_tutorial`].
    pub fn sparring_fight_pending(&self) -> bool {
        self.battle.tutorial_pending
            || self.system_flag_test(legaia_engine_battle::battle_tutorial::TUTORIAL_ARM_FLAG)
    }

    /// Replay the one-shot system-flag arm the record that enters formation
    /// row `formation_id` raises before its `3E FF <row>` battle-entry op,
    /// for a direct entry into that row (`--battle <row>`), which runs the
    /// entry without the record.
    ///
    /// The disc-side condition is the pairing itself: the scene's own
    /// field-VM script carries a `SET` of
    /// [`legaia_engine_battle::battle_tutorial::TUTORIAL_ARM_FLAG`] within a few coherently
    /// decoded ops of a `3E FF` that enters `formation_id`
    /// ([`Self::scene_battle_entry_arms`], read off the MAN at carrier
    /// install; the shape is [`legaia_engine_field::man_field_scripts::BattleEntryArm`]).
    /// A disc-wide census finds that SET in exactly one record - town01's
    /// sparring record, `50 19` three ops before its `3E FF 04` - so this
    /// raises the flag for the Tetsu fight and for nothing else. Returns
    /// `true` when it armed.
    ///
    /// The faithful path needs none of this: the field VM executing the
    /// record raises the flag itself ([`Self::take_battle_tutorial_arm`]).
    pub fn replay_scripted_battle_arm(&mut self, formation_id: u16) -> bool {
        use legaia_engine_battle::battle_tutorial::TUTORIAL_ARM_FLAG;
        let armed = self
            .scene_battle_entry_arms
            .iter()
            .any(|a| a.flag == TUTORIAL_ARM_FLAG && !a.clears && u16::from(a.row) == formation_id);
        if !armed {
            return false;
        }
        self.system_flag_set(TUTORIAL_ARM_FLAG);
        true
    }

    /// Replay the op-`0x35` BGM words the record that enters formation row
    /// `formation_id` runs before its `3E FF <row>` battle-entry op - its
    /// last track start with the control words after it, then its battle
    /// sound-set selection ([`legaia_engine_field::man_field_scripts::BattleEntryScore`]),
    /// for a direct entry into that row, which runs the entry without the
    /// record.
    ///
    /// Each word goes through the field VM's own op-`0x35` handler, so the
    /// track word, the battle sound set and the host's BGM events are what
    /// the record would have left: `korb3`'s Gaza row starts `2028` and
    /// selects set `-1`, so the fight plays on that theme rather than on the
    /// scene's parked entry track and the default battle theme. A row two
    /// records enter replays the first. Returns `true` when it replayed.
    ///
    /// The faithful path needs none of this: the field VM executing the
    /// record runs the words itself.
    pub fn replay_scripted_battle_score(&mut self, formation_id: u16) -> bool {
        let Some(words) = self
            .scene_battle_entry_scores
            .iter()
            .find(|s| u16::from(s.row) == formation_id)
            .map(|s| s.words.clone())
        else {
            return false;
        };
        self.replay_field_bgm_words(&words);
        true
    }

    /// Whether the flags say the record behind
    /// [`Self::replay_scripted_battle_score`] ran: every system flag it raises
    /// on the way to its entry op is up. A row is not owned by its record: the
    /// same row reached by a random roll has run nothing, and its fight holds
    /// the word the field left.
    pub fn scripted_battle_record_ran(&self, formation_id: u16) -> bool {
        self.scene_battle_entry_scores
            .iter()
            .find(|s| u16::from(s.row) == formation_id)
            .is_none_or(|s| s.raises.iter().all(|&f| self.system_flag_test(f)))
    }

    /// Run op-`0x35` BGM words through the field VM's own handler, in order -
    /// the track word, the battle sound set and the host's BGM events end up
    /// where a record executing those ops would have left them. The replay
    /// primitive behind [`Self::replay_scripted_battle_score`] and the retail
    /// comparison's resume of a spawned record
    /// ([`legaia_engine_field::man_field_scripts::SpawnScore`]).
    pub fn replay_field_bgm_words(&mut self, words: &[(u16, u8)]) {
        let mut host = crate::world::vm_hosts::FieldHostImpl { world: self };
        for &(text_id, sub_op) in words {
            legaia_engine_vm::field::FieldAudioHost::bgm(&mut host, text_id, sub_op);
        }
    }

    /// Stand the side-band request pair on `request`, through the field
    /// VM's own op-`0x36` sub-`1` handler (`36 01 80 lo hi`): the pair, the
    /// bank the hosts stage for it and the slot-6 latch end up where a record
    /// issuing that op would have left them. A pair already acknowledging
    /// `request` is left alone. Returns whether the op ran. The retail
    /// comparison's seat of the request a state was captured under.
    /// Stand the side-band pair apart, as a state captured inside a load
    /// holds it: `acked` is the bank the slot still holds and `requested` the
    /// one on its way. The swap poller's second-slot walk opens on the next
    /// tick from its first stage, whoever stored the request
    /// ([`Self::tick_side_band_load`]); where in its read retail's walk stood
    /// is not seated. The retail comparison's seat for a mid-load capture.
    pub fn seat_side_band_in_flight(&mut self, requested: i32, acked: i32) {
        self.audio.side_band_load.cancel();
        self.audio.sound_stream =
            legaia_engine_system::scus_leaf_kernels::SoundStreamRequest { requested, acked };
    }

    pub fn seat_side_band_request(&mut self, request: i16) -> bool {
        if self.audio.sound_stream.acked == i32::from(request)
            && self.audio.sound_stream.requested == i32::from(request)
        {
            return false;
        }
        let mut host = crate::world::vm_hosts::FieldHostImpl { world: self };
        let ran =
            legaia_engine_vm::field::FieldScreenHost::scene_fade(&mut host, 0x8001, request as u16)
                == legaia_engine_vm::field::SceneFadeResult::Done;
        // The state was captured with the load behind it.
        if ran && self.audio.side_band_load.in_flight() {
            self.land_side_band();
        }
        ran
    }

    /// Age the box queue one frame. Returns `true` when a box is (still) up and
    /// the battle loop must park.
    ///
    /// The queue carries the two battle message boxes that do hold the
    /// flow, neither of them an overlay-967 prompt: the sparring caption,
    /// which any pad press dismisses - retail's `FUN_80056208` phase-1 test
    /// is on the whole packed pad word - and whose side-band tick (running
    /// ahead of this every frame) retires it and opens the round it was
    /// holding back (`world/battle/sideband.rs`); and the battle-open
    /// formation banner, which the intro timer's expiry sweeps. The 967
    /// prompts stand outside the queue
    /// ([`BattleState::register_tutorial_box`]) and hold nothing.
    pub(in crate::world) fn tick_battle_tutorial_boxes(&mut self) -> bool {
        use legaia_engine_system::input::PadButton;

        let Some(group) = self.battle.tutorial_boxes.front().map(|b| b.group) else {
            return false;
        };
        let confirm = self.input.just_pressed(PadButton::Cross);
        let any_press = self.input.pad() & !self.input.pad_prev() != 0;
        // The formation banner has no timer of its own: the intro timer's
        // expiry sweeps it (`BattleState::open_banner_group`).
        let banner = self.battle.open_banner_group;
        for b in self
            .battle
            .tutorial_boxes
            .iter_mut()
            .take_while(|b| b.group == group)
        {
            if !b.waits_for_input && Some(b.group) != banner {
                b.frames_remaining = b.frames_remaining.saturating_sub(1);
            }
        }
        let done = |b: &ActiveTutorialBox| {
            if b.waits_for_input {
                confirm
            } else {
                confirm || (b.any_press_dismisses && any_press) || b.frames_remaining == 0
            }
        };
        // Drop the finished members of the front group only; the ones behind
        // it are a later dispatch and keep their frames.
        let keep_from = self
            .battle
            .tutorial_boxes
            .iter()
            .position(|b| b.group != group)
            .unwrap_or(self.battle.tutorial_boxes.len());
        let mut i = 0;
        let mut end = keep_from;
        while i < end {
            if done(&self.battle.tutorial_boxes[i]) {
                self.battle.tutorial_boxes.remove(i);
                end -= 1;
            } else {
                i += 1;
            }
        }
        true
    }

    /// The sparring hook's hold over the command flow: the wrong-lesson
    /// countdown `ctx[+0x6B4]` that `FUN_801F7628` seeds, during which the
    /// hook raises `ctx[+0x6B0] = 1` (`0x801F7218`) and `FUN_801D0748`
    /// returns at `0x801D0BDC` - after its glide stepper, so the HUD keeps
    /// gliding. The completion's own countdown is the side-band's
    /// (`BattleState::sparring_closing`).
    ///
    /// REF: FUN_801F6B70, FUN_801D0748
    pub(in crate::world) fn sparring_rewind_holds(&self) -> bool {
        self.battle
            .tutorial
            .as_ref()
            .is_some_and(|t| t.countdown > 0 && !t.finished)
    }
}

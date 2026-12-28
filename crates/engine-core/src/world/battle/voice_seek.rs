//! The battle template's seek-ahead selector and the drive the pre-action
//! wait polls.
//!
//! Retail's battle template tick `FUN_8004DA00` runs once a battle frame and,
//! once per action, parks the CD drive on the acting seat's voice file
//! (`FUN_8003EAE4(0, clip)`, `CdlSetloc` + `CdlSeekL`), behind the latch
//! `0x8007BDB0`. The decision is [`legaia_engine_battle_vm::battle_voice::battle_voice_step`];
//! this module runs it on every battle frame against the world, issues its
//! seeks on a modelled drive ([`legaia_engine_battle_vm::battle_cd_drive`],
//! the law the summon arms and the capture band's `0x6F` already wait on),
//! and answers state `0x0A`'s poll `FUN_8003F2B8(1)` off that drive: the
//! state stays while the selector's seek is still in flight.
//!
//! Where the head starts: every initiative pick raises the side-band stage
//! `ctx[+0x276]` and reads the picked seat's slot out of `summon.dat`
//! (`World::seed_sideband_for_pick`), and the selector declines while the
//! stage is up, so its seek normally leaves from the end of the pick's last
//! slot (`World::stand_voice_seek_head_on_sideband`). A battle
//! CD-XA clip started since stands the head at that clip's file.
//!
//! How long a seek takes follows `WorldToggles::battle_cd_timing`, the knob
//! that says whose drive a battle frame runs on: a console's and Mednafen's
//! take the seek law (fitted to Mednafen's CD controller, which no console
//! timing has contradicted); PCSX-Redux's has finished it before `0x0A` polls
//! ([`legaia_engine_battle_vm::battle_cd_drive::PCSX_REDUX_SEEK_VSYNCS`]),
//! and a film's own drive seat (`CastFxState::drive_seek_seat`) overrides
//! either.
//!
//! REF: FUN_8004DA00, FUN_8003EAE4, FUN_8003F2B8

use super::*;
use legaia_engine_battle_vm::battle_cd_drive as cd;
use legaia_engine_battle_vm::battle_voice as bv;

/// The selector's latch value while no seek is owed: `0x8007BDB0 == -1`.
pub(in crate::world) const VOICE_SEEK_IDLE: i32 = bv::NO_CLIP;

/// `0x800787AF`: the per-monster voice-file byte the selector's monster arm
/// seeks (`lbu a1,-0x1(v0)` off `0x800787B0` at `0x8004DC10`), indexed by
/// the seat's formation cell `0x8007BD09[seat]`.
const MONSTER_VOICE_CLIP_VA: u32 = 0x8007_87AF;

/// `0x800754C8`: the spell table, `12` bytes a record, its first byte the
/// class the Magic arm compares against `0x14`.
const SPELL_TABLE_VA: u32 = 0x8007_54C8;

impl World {
    /// One battle frame of the seek-ahead selector: advance the drive to this
    /// vsync, decide, and on an arm latch the clip and send the seek. Returns
    /// the clip sought.
    ///
    /// PORT: FUN_8004DA00 (`0x8004DA00..0x8004DC48`, the world's wiring of the
    /// decision and its `FUN_8003EAE4` seek)
    pub(in crate::world) fn tick_voice_seek_selector(&mut self) -> Option<u8> {
        self.advance_voice_seek_drive();
        // A clip sounding, or a side-band slot being read: the selector's
        // next seek goes out behind a read.
        if self.audio.battle_xa_busy_frames != 0
            || self
                .casting
                .sideband_turn_passes
                .is_some_and(|st| st.issue.is_some())
        {
            self.battle.selector_seek_after_read = true;
        }
        let step = self.voice_seek_step(self.audio.battle_xa_busy_frames != 0);
        match step {
            bv::BattleVoiceStep::Arm { clip } => {
                let sent_at = self.battle.sideband_dropped_in.take();
                self.battle.voice_seek_latch = i32::from(clip);
                // The seek's three commands, each waited out in `CdSync`
                // (`grounded_cost::SELECTOR_SEEK_CYCLES`).
                let cycles = self.selector_seek_cost();
                self.battle.selector_seek_after_read = false;
                if !std::mem::take(&mut self.battle.selector_seek_charged) {
                    self.battle.selector_seek_cycles = cycles;
                }
                if let Some(lba) = cd::clip_lba(u32::from(clip)) {
                    self.battle.voice_seek_drive.seek_seat = self.voice_seek_time_seat();
                    let drive = &mut self.battle.voice_seek_drive;
                    if drive.seek_seat.is_some() {
                        drive.seek(lba);
                    } else {
                        // Retail's selector runs behind the applier's drop, in
                        // the same pass; the port hears of the drop as that
                        // pass ends.
                        let since =
                            sent_at.map_or(0, |at| self.clock.display_frames.saturating_sub(at));
                        drive.busy = (drive.busy + cd::selector_seek_vsyncs(drive.lba, lba))
                            .saturating_sub(since.min(u64::from(u32::MAX)) as u32);
                        drive.lba = lba;
                    }
                }
                Some(clip)
            }
            bv::BattleVoiceStep::ClearLatch => {
                self.battle.voice_seek_latch = VOICE_SEEK_IDLE;
                None
            }
            bv::BattleVoiceStep::Hold => None,
        }
    }

    /// The seek's commands behind a read or behind another seek.
    fn selector_seek_cost(&self) -> u64 {
        let (behind_read, behind_seek) =
            legaia_engine_battle_loop::grounded_cost::SELECTOR_SEEK_CYCLES;
        if self.battle.selector_seek_after_read {
            behind_read
        } else {
            behind_seek
        }
    }

    /// Charge the pass being priced the seek its own selector sends. Retail
    /// runs the selector once a frame, inside the frame's window, so the
    /// first pass no poll loads sends it (`69` hblanks into the
    /// window on a Cyclone recording); the port steps the selector a vsync at a time
    /// and arms behind this pass's push, where the next pass would pay.
    /// Nothing under a clip's polls.
    pub(in crate::world) fn charge_selector_seek_ahead(&mut self) {
        if self.battle.selector_seek_cycles == 0
            && !self.battle.selector_seek_charged
            && matches!(self.voice_seek_step(false), bv::BattleVoiceStep::Arm { .. })
        {
            self.battle.selector_seek_cycles = self.selector_seek_cost();
            self.battle.selector_seek_charged = true;
        }
    }

    /// The selector's decision on the world as it stands, the clip player
    /// `busy` or not.
    ///
    /// REF: FUN_8004DA00
    fn voice_seek_step(&self, busy: bool) -> bv::BattleVoiceStep {
        self.voice_seek_step_at(
            busy,
            if self.battle.end.is_none() {
                0xFF
            } else {
                0xFE
            },
            self.battle.voice_seek_latch,
            // `ctx[+0x26B]` is up only for the win-pose stream, which the
            // battle-end byte already declines.
            self.battle_ctx.menu_open,
            self.voice_seek_phase(),
        )
    }

    /// Where the head stands as a won fight's end signal goes up. The `0x51`
    /// band of the killing action has streamed the pose's own slot, and the
    /// selector has run behind it with every gate open: it left for the file
    /// of the seat the action end's pick drew, or stayed when that seat has
    /// no voice to fetch.
    pub(in crate::world) fn voice_seek_head_at_victory(&self, pose_slot_end: u32) -> u32 {
        match self.voice_seek_step_at(false, 0xFF, VOICE_SEEK_IDLE, 0, 0x51) {
            bv::BattleVoiceStep::Arm { clip } => cd::clip_lba(u32::from(clip)),
            _ => None,
        }
        .unwrap_or(pose_slot_end)
    }

    /// The decision on given gates: the seat, its action and the tables are
    /// the world's.
    fn voice_seek_step_at(
        &self,
        busy: bool,
        stream_gate: u8,
        latch: i32,
        side_band_stage: u8,
        phase: u8,
    ) -> bv::BattleVoiceStep {
        let (retail_seat, seat) = self.voice_seek_seat();
        let party = retail_seat < bv::SEAT_PARTY_COUNT;
        let (class, id) = match seat {
            Some(seat) if party => self.voice_seek_party_action(seat),
            _ => (0, 0),
        };
        let mut party_order = [0u8; 8];
        // An empty monster seat's cell reads `0`.
        let mut monster_index = [0u8; 8];
        let mut spell_class = [0u8; 256];
        let mut spell_known = true;
        if party {
            if let Some(seat) = seat {
                party_order[usize::from(retail_seat)] =
                    self.party_roster_slot(usize::from(seat)) as u8 + 1;
            }
            if class == 2 {
                match self.voice_seek_spell_class(id) {
                    Some(c) => spell_class[usize::from(id)] = c,
                    None => spell_known = false,
                }
            }
        } else if retail_seat == 7 {
            // `0x8007BD09 + 7` is `0x8007BD10`, the party order's first byte:
            // the last monster seat reads seat 0's party slot as its cell.
            monster_index[7] = self.party_roster_slot(0) as u8 + 1;
        } else if let Some(id) = seat
            .and_then(|seat| self.actors.get(usize::from(seat)))
            .and_then(|a| a.battle_monster_id)
        {
            monster_index[usize::from(retail_seat)] = id.min(0xFF) as u8;
        }
        let monster_clips = if party {
            None
        } else {
            self.monster_voice_clips()
        };
        let tables = bv::BattleVoiceTables {
            party_order: &party_order,
            monster_index: &monster_index,
            monster_clips: monster_clips.as_deref().unwrap_or(&[]),
            spell_class: if spell_known { &spell_class } else { &[] },
        };
        bv::battle_voice_step(
            busy,
            stream_gate,
            latch,
            bv::BattleVoiceCtx {
                suppress: 0,
                side_band_stage,
                phase,
                seat: retail_seat,
            },
            bv::BattleVoiceAction { class, id },
            tables,
        )
    }

    /// `ctx[+0x7]` as the selector tests it (`beq v1,0x5a` at `0x8004DA68`).
    /// A round's end stores `0xFF` there and the byte keeps it through the
    /// next round's command band, so the seek for the round's first turn goes
    /// out under the menu. The port's byte rests on `0x5A` through that band.
    fn voice_seek_phase(&self) -> u8 {
        use legaia_engine_battle_loop::round_flow::RoundPhase;
        use legaia_engine_battle_vm::battle_action::ActionState;
        let byte = self.battle_ctx.action_state;
        if self.battle.round_flow.phase == RoundPhase::Command
            && byte == ActionState::EndOfAction.as_byte()
        {
            ActionState::RoundEnd.as_byte()
        } else {
            byte
        }
    }

    /// Whether `FUN_8003F2B8(1)` in state `0x0A` still answers busy: the
    /// selector's seek has not completed.
    pub(in crate::world) fn voice_seek_busy(&self) -> bool {
        let elapsed = self
            .clock
            .display_frames
            .saturating_sub(self.battle.voice_seek_drive_at);
        u64::from(self.battle.voice_seek_drive.busy) > elapsed
    }

    /// The head after a battle CD-XA clip starts reading: its file.
    /// Public for a harness that seats a recording's drive.
    pub fn stand_voice_seek_head_on_clip(&mut self, clip: u32) {
        if let Some(lba) = cd::clip_lba(clip) {
            self.battle.voice_seek_drive = cd::CdDrive::at(lba);
            self.battle.voice_seek_drive_at = self.clock.display_frames;
        }
    }

    /// The head after an initiative pick's side-band read: the end of the last
    /// slot it streams (`44706..44713` on the recordings' `readef` groups).
    pub(in crate::world) fn stand_voice_seek_head_on_sideband(&mut self) {
        use legaia_engine_battle_vm::battle_action as ba;
        let base = self.battle_ctx.summon_frame_idx;
        let slots = u32::from(ba::sideband_slot_count(base));
        self.battle.voice_seek_drive =
            cd::CdDrive::at(ba::sideband_slot_lba(base) + slots * ba::SIDEBAND_SLOT_SECTORS);
        self.battle.voice_seek_drive_at = self.clock.display_frames;
    }

    /// The selector and its drive as a fresh world holds them.
    pub(in crate::world) fn reset_voice_seek(&mut self) {
        self.battle.voice_seek_latch = 0;
        self.battle.voice_seek_drive = cd::CdDrive::at(cd::SIDE_BAND_LBA);
        self.battle.voice_seek_drive_at = 0;
        self.battle.sideband_dropped_in = None;
        self.battle.selector_seek_after_read = false;
        self.battle.selector_seek_cycles = 0;
        self.battle.selector_seek_charged = false;
    }

    /// A harness seat stands `0x0A`'s poll on what the recording's drive had
    /// left: the modelled seek gives way to it.
    pub(in crate::world) fn idle_voice_seek_drive(&mut self) {
        self.battle.voice_seek_drive.busy = 0;
        self.battle.voice_seek_drive_at = self.clock.display_frames;
    }

    /// Stand the head on the voice file the selector seeks for the picked
    /// seat, the seek over and its commands paid: where a capture that opens
    /// past the command band finds the drive.
    pub(in crate::world) fn park_voice_seek_head(&mut self) {
        let after_read = self.battle.selector_seek_after_read;
        self.battle.voice_seek_latch = VOICE_SEEK_IDLE;
        if self.tick_voice_seek_selector().is_some() {
            self.battle.selector_seek_cycles = 0;
            self.battle.selector_seek_after_read = after_read;
            self.idle_voice_seek_drive();
        }
    }

    fn advance_voice_seek_drive(&mut self) {
        let now = self.clock.display_frames;
        let elapsed = now.saturating_sub(self.battle.voice_seek_drive_at);
        let drive = &mut self.battle.voice_seek_drive;
        drive.busy = drive
            .busy
            .saturating_sub(elapsed.min(u64::from(u32::MAX)) as u32);
        self.battle.voice_seek_drive_at = now;
    }

    /// The seek time a drive seat stands in for: a film's own, else
    /// PCSX-Redux's under its CD timing; `None` takes the law.
    fn voice_seek_time_seat(&self) -> Option<u32> {
        use legaia_engine_battle_loop::frame_clock::CdTiming;
        self.casting
            .drive_seek_seat
            .map(u32::from)
            .or(match self.toggles.battle_cd_timing {
                CdTiming::PcsxRedux => Some(cd::PCSX_REDUX_SEEK_VSYNCS),
                CdTiming::Console | CdTiming::Mednafen => None,
            })
    }

    /// `ctx[+0x274]`, the turn picker's last pick, as `(retail seat, engine
    /// seat)`: the parked pick until it dispatches, the acting seat after.
    /// Once every key is spent the pick still draws one of the seven seats
    /// and stores it, so a round's last action leaves a seat of the tie list
    /// there, an empty one (`None`) as likely as any other.
    fn voice_seek_seat(&self) -> (u8, Option<u8>) {
        if let Some(retail) = self.spent_pick_seat() {
            return (retail, self.battle_seat_map().engine(retail));
        }
        let seat = self
            .parked_turn_pick()
            .map_or(self.battle_ctx.active_actor, |(seat, _)| seat);
        (self.retail_actor_category(seat), Some(seat))
    }

    /// A party seat's `+0x1DE` category and `+0x1DF` id as the selector reads
    /// them: retail stamps both at the commit, the port holds the commit in
    /// the round flow until the dispatch, and a delegated (Rage) seat carries
    /// the state-`0x00` fill's Attack.
    ///
    /// The AI companion's action is rolled by the seed pass `0x0C`
    /// (`FUN_801EED1C`, called at `0x801E2C7C`), behind `0x0A`'s seek poll
    /// (`0x801E2B78`). Until then her category is `0`, the selector seeks
    /// nothing and the poll answers on its first pass; the port rolls her
    /// pick at the turn's start.
    fn voice_seek_party_action(&self, seat: u8) -> (u8, u8) {
        use legaia_engine_battle_loop::round_flow::PendingPartyAction as P;
        use legaia_engine_battle_vm::battle_action::{AI_COMPANION_CHAR_ID, ActionState};
        if self.battle_ctx.delegated_seats & (1 << seat) != 0 {
            return (3, 0);
        }
        if self.party_roster_slot(usize::from(seat)) == usize::from(AI_COMPANION_CHAR_ID) - 1
            && self.battle_ctx.action_state < ActionState::ActionSeed.as_byte()
        {
            return (0, 0);
        }
        if let Some(p) = self
            .battle
            .round_flow
            .pending
            .get(usize::from(seat))
            .and_then(Option::as_ref)
        {
            return match p {
                P::Attack { .. } | P::Art { .. } => (3, 0),
                P::Spell { spell_id, .. } => (2, *spell_id),
                P::Item { item_id, .. } => (1, *item_id),
                P::Spirit => (4, 0),
                P::Run => (5, 0),
                P::StandBy => (0, 0),
            };
        }
        self.actors
            .get(usize::from(seat))
            .map_or((0, 0), |a| (a.battle.action_category, a.battle.params[0]))
    }

    /// The spell table's class byte the selector's Magic arm reads
    /// (`0x800754C8 + id * 12`, `0x8004DB30..0x8004DB4C`): the menu tables'
    /// copy, else the resident SCUS's.
    fn voice_seek_spell_class(&self, id: u8) -> Option<u8> {
        self.spell_table_class(id).or_else(|| {
            let scus = self.tables.scus.as_deref()?;
            let va = SPELL_TABLE_VA + u32::from(id) * 12;
            let off = legaia_game_tables::item_names::file_offset_for_va(scus, va)?;
            scus.get(off).copied()
        })
    }

    /// The voice file `0x800787AF` names for the monster in `seat`.
    pub(in crate::world) fn monster_voice_clip(&self, seat: u8) -> Option<u8> {
        let id = self.actors.get(usize::from(seat))?.battle_monster_id?;
        self.monster_voice_clips()?.get(usize::from(id)).copied()
    }

    /// The disc's `0x800787AF` table, read off the resident SCUS.
    fn monster_voice_clips(&self) -> Option<Vec<u8>> {
        let scus = self.tables.scus.as_deref()?;
        let off = legaia_game_tables::item_names::file_offset_for_va(scus, MONSTER_VOICE_CLIP_VA)?;
        scus.get(off..off + 0x100).map(<[u8]>::to_vec)
    }
}

#[cfg(feature = "test-drivers")]
impl World {
    /// One selector pass for the retail-kernel differential: the clip it
    /// sought, if any (the latch is `self.battle.voice_seek_latch`).
    pub fn drive_voice_seek_selector(&mut self) -> Option<u8> {
        self.tick_voice_seek_selector()
    }
}

#[cfg(test)]
mod tests {
    use crate::world::World;
    use crate::world::vm_hosts::BattleHostImpl;
    use legaia_engine_battle_loop::frame_clock::CdTiming;
    use legaia_engine_battle_loop::round_flow::PendingPartyAction;
    use legaia_engine_battle_vm::battle_action::{ActionState as S, BattleActionHost};
    use legaia_engine_battle_vm::battle_cd_drive as cd;

    /// A party seat's Spirit, the head on `summon.dat` after the pick's read,
    /// the selector re-armed, standing in `0x0A`.
    fn pre_action(timing: CdTiming) -> World {
        let mut w = World::new();
        w.toggles.battle_cd_timing = timing;
        w.party.party_count = 1;
        while w.actors.len() < 2 {
            w.actors.push(Default::default());
        }
        w.battle.round_flow.pending[0] = Some(PendingPartyAction::Spirit);
        w.battle_ctx.active_actor = 0;
        w.battle.voice_seek_latch = super::VOICE_SEEK_IDLE;
        w.stand_voice_seek_head_on_sideband();
        w.battle_ctx.action_state = S::PreActionWait.as_byte();
        w
    }

    fn held_vsyncs(w: &mut World) -> u32 {
        let mut n = 0;
        while !(BattleHostImpl { world: w }).previous_action_cleared(1) {
            w.clock.display_frames += 1;
            n += 1;
            assert!(n < 200);
        }
        n
    }

    /// `0x0A` waits out the selector's seek: the law's on a console's (and
    /// Mednafen's) drive, PCSX-Redux's few vsyncs on its own.
    #[test]
    fn the_pre_action_wait_holds_for_the_selectors_seek() {
        let mut w = pre_action(CdTiming::Console);
        let head = w.battle.voice_seek_drive.lba;
        assert_eq!(
            w.tick_voice_seek_selector(),
            Some(0),
            "Spirit seeks (slot - 1) * 2"
        );
        let law = cd::selector_seek_vsyncs(head, cd::clip_lba(0).unwrap());
        assert_eq!(held_vsyncs(&mut w), law);
        // The latch holds: no second seek for the same action.
        assert_eq!(w.tick_voice_seek_selector(), None);
        assert_eq!(w.battle.voice_seek_latch, 0);

        let mut w = pre_action(CdTiming::PcsxRedux);
        assert_eq!(w.tick_voice_seek_selector(), Some(0));
        assert_eq!(held_vsyncs(&mut w), cd::PCSX_REDUX_SEEK_VSYNCS);

        // A raised side-band stage re-arms the latch and seeks nothing.
        let mut w = pre_action(CdTiming::Console);
        w.battle_ctx.menu_open = 1;
        assert_eq!(w.tick_voice_seek_selector(), None);
        assert_eq!(w.battle.voice_seek_latch, super::VOICE_SEEK_IDLE);
        assert_eq!(held_vsyncs(&mut w), 0);
    }

    /// The seek behind a turn pick's read leaves in the pass whose applier
    /// drops the stage, three vsyncs before the port's selector hears of it at
    /// step `2`: the wait is over on the pass `22` vsyncs past that one.
    #[test]
    fn a_seek_behind_the_picks_read_leaves_in_the_dropping_pass() {
        let mut w = pre_action(CdTiming::Mednafen);
        w.clock.display_frames = 103;
        w.battle.sideband_dropped_in = Some(100);
        assert_eq!(w.tick_voice_seek_selector(), Some(0));
        assert_eq!(103 + held_vsyncs(&mut w), 122);
        assert_eq!(w.battle.sideband_dropped_in, None);
        let head = w.battle.voice_seek_drive.lba;
        assert_eq!(Some(head), cd::clip_lba(0), "the head stands on the clip");
    }

    /// A later round's menu stands on the byte the last round left, and the
    /// first turn's seek still goes out under it: the wait is over by the time
    /// the round executes.
    #[test]
    fn a_later_rounds_first_seek_runs_under_the_menu() {
        use legaia_engine_battle_loop::round_flow::RoundPhase;
        let mut w = pre_action(CdTiming::Mednafen);
        w.battle_ctx.action_state = S::EndOfAction.as_byte();
        w.battle.round_flow.phase = RoundPhase::Execute;
        assert_eq!(w.tick_voice_seek_selector(), None, "`0x5A` declines");
        w.battle.round_flow.phase = RoundPhase::Command;
        assert_eq!(w.tick_voice_seek_selector(), Some(0));
        w.clock.display_frames += 60;
        w.battle.round_flow.phase = RoundPhase::Execute;
        w.battle_ctx.action_state = S::PreActionWait.as_byte();
        assert_eq!(held_vsyncs(&mut w), 0);
    }

    /// A harness seat on `0x0A` replaces the modelled seek's remainder.
    #[test]
    fn a_pre_action_seat_replaces_the_modelled_seek() {
        let mut w = pre_action(CdTiming::Mednafen);
        assert_eq!(w.tick_voice_seek_selector(), Some(0));
        w.seat_capture_seek_left(6);
        assert_eq!(held_vsyncs(&mut w), 6);
    }
    /// Terra's turn seeks nothing ahead of its seed pass: her action is rolled
    /// in `0x0C`, so `0x0A` leaves at once and the seek goes out behind it.
    #[test]
    fn the_ai_companions_turn_seeks_behind_its_seed_pass() {
        use legaia_engine_battle_vm::battle_action::AI_COMPANION_CHAR_ID;
        let mut w = pre_action(CdTiming::Console);
        w.battle.round_flow.pending[0] = None;
        w.party.active_party = vec![AI_COMPANION_CHAR_ID - 1];
        w.actors[0].battle.action_category = 3;
        assert_eq!(w.tick_voice_seek_selector(), None);
        assert_eq!(held_vsyncs(&mut w), 0);

        w.battle_ctx.action_state = S::ActionSeed.as_byte();
        assert_eq!(w.tick_voice_seek_selector(), Some(6));
    }
}

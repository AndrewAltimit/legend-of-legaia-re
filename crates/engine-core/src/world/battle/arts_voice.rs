//! The anim commit's two voice sites for a party seat: the SpecialStarter's
//! fanfare and the Tactical-Arts shout. Kernels in
//! [`legaia_engine_battle::arts_voice_cue`]; this is where the commit body
//! (`World::commit_staged_battle_anim_at_boundary`) hands them the world's
//! queue, cursor, latches and `rand()` stream, and where their outputs land:
//! a fanfare id goes through the dispatcher (`World::dispatch_battle_cue`),
//! a shout clip onto the CD-XA cue queue both hosts play, holding the drive
//! busy for its read span as the starter does.

use super::*;

use legaia_engine_battle::arts_voice_cue as avc;

impl World {
    /// The roster id `DAT_8007BD10[seat]` for a party seat (1 Vahn, 2 Noa,
    /// 3 Gala).
    fn arts_voice_char_id(&self, i: usize) -> u8 {
        (self.party_roster_slot(i) as u8).wrapping_add(1)
    }

    /// The SpecialStarter (`0x1A`) commit's voice: the Miracle seat's and the
    /// starter mark's generic line, or the Hyper Art fanfare
    /// ([`avc::starter_commit_voice_ids`]), each through the dispatcher's
    /// CD-XA arm. `stage` is the banner stage the commit found.
    ///
    /// REF: FUN_8004AD80 (`0x8004B74C..0x8004BB44`)
    pub(in crate::world) fn emit_starter_commit_voice(&mut self, i: usize, stage: u8) {
        let char_id = self.arts_voice_char_id(i);
        let seat = self
            .battle_ctx
            .arts_banner_seat_flags
            .get(i)
            .copied()
            .unwrap_or(0)
            != 0;
        let b = &self.actors[i].battle;
        let cursor = usize::from(b.strike_index);
        let mark = cursor
            .checked_sub(1)
            .and_then(|k| b.starter_marks.and_then(|m| m.get(k).copied()));
        let next = b.params.get(cursor).copied().unwrap_or(0);
        let (ids, _) = avc::starter_commit_voice_ids(char_id, seat, mark, stage, next, &mut || {
            self.next_rand()
        });
        let drive = self.arts_voice_drive_before();
        for id in ids {
            log::debug!("battle: SpecialStarter voice cue {id:#05x} (seat {i})");
            self.dispatch_battle_cue(id);
        }
        self.time_arts_voice_seek(i, char_id, drive);
    }

    /// The shout site: on a party commit of a staged id `>= 0x10`, call the
    /// arts-voice selector when the queue says so
    /// ([`avc::shout_call_args`]). The call is recorded on
    /// [`crate::world::AudioState::battle_shout_cues`]; with the selector
    /// tables staged it is resolved here too
    /// ([`avc::select_arts_voice`]) - the clip onto the CD-XA cue queue, a
    /// second-half sound cue through the dispatcher or the funnel.
    ///
    /// `solo_latch` is `ctx[+0x243]` before this commit's own store.
    ///
    /// REF: FUN_8004AD80 (`0x8004BCF0..0x8004BD6C`), FUN_8004C140
    pub(in crate::world) fn emit_commit_arts_shout(&mut self, i: usize, solo_latch: u8) {
        let b = &self.actors[i].battle;
        let Some((action, flag)) =
            avc::shout_call_args(&b.params, b.strike_index, b.action_category, solo_latch)
        else {
            return;
        };
        let char_id = self.arts_voice_char_id(i);
        let Some(cslot) = char_id.checked_sub(1).filter(|&c| c < 3) else {
            return;
        };
        let tables = self.audio.arts_voice_tables.clone();
        let resolved = tables.is_some();
        self.audio
            .battle_shout_cues
            .push(legaia_engine_battle::battle_events::BattleShoutCue {
                cslot,
                action,
                resolved,
            });
        let Some(tables) = tables else {
            return;
        };
        let call = avc::ArtsVoiceCall {
            char_id,
            action,
            flag,
            solo_latch,
            first_enemy: self.formation_slot0_monster_id(),
            caller_seat: self.retail_actor_category(i as u8),
        };
        let mut last = self.audio.arts_voice_last_channel;
        let emits = avc::select_arts_voice(&tables, &call, &mut last, &mut || self.next_rand());
        self.audio.arts_voice_last_channel = last;
        let drive = self.arts_voice_drive_before();
        for emit in emits {
            log::debug!(
                "battle: arts shout char {char_id} action {action:#04x} flag {flag:#04x} -> {emit:?}"
            );
            match emit {
                avc::ArtsVoiceEmit::Clip { slot, channel, dur } => {
                    self.push_battle_xa_cue(legaia_engine_system::sound_state::XaVoiceClip {
                        clip: u32::from(slot),
                        channel: u32::from(channel),
                        duration_sectors: dur,
                    });
                }
                avc::ArtsVoiceEmit::Dispatch(id) => self.dispatch_battle_cue(id),
                avc::ArtsVoiceEmit::Route(id) => {
                    let cat = self.retail_actor_category(self.battle_ctx.active_actor);
                    self.route_battle_cue(id, cat);
                }
            }
        }
        self.time_arts_voice_seek(i, char_id, drive);
    }

    /// The drive as an anim commit's voice site finds it: whether a clip
    /// still holds it, and how many clips the queue held.
    fn arts_voice_drive_before(&self) -> (bool, usize) {
        (
            self.audio.battle_xa_busy_frames != 0,
            self.audio.battle_xa_cues.len(),
        )
    }

    /// Time the seek of a clip a party anim commit's voice site just started
    /// (`FUN_8003D53C` from `FUN_8004AD80`'s two voice sites). The battle
    /// seek-ahead selector parks the idle drive on the acting member's long
    /// bank for an Attack (`FUN_8004DA00`, `(char - 1) * 2` at `0x8004DAFC`),
    /// so a clip from that bank opens its polls at once and any other file
    /// takes PCSX-Redux's seek first
    /// ([`legaia_engine_battle_loop::frame_clock::ARTS_SHOUT_PARKED_POLL_HBLANKS`],
    /// [`legaia_engine_battle_loop::frame_clock::ARTS_SHOUT_SEEK_POLL_HBLANKS`]).
    ///
    /// REF: FUN_8004DA00, FUN_8003D53C
    fn time_arts_voice_seek(&mut self, slot: usize, char_id: u8, (busy, queued): (bool, usize)) {
        use legaia_engine_battle_loop::frame_clock as fc;
        let mednafen = self.toggles.battle_console_frame_cost
            && self.toggles.battle_cd_timing == fc::CdTiming::Mednafen;
        if self.toggles.battle_cd_timing != fc::CdTiming::PcsxRedux && !mednafen {
            return;
        }
        let Some(cue) = self
            .audio
            .battle_xa_cues
            .get(queued..)
            .and_then(|c| c.last())
            .map(|c| (c.clip, c.duration_sectors))
        else {
            return;
        };
        let (clip, duration) = cue;
        if mednafen {
            self.time_mednafen_shout(char_id, clip, duration);
            return;
        }
        let parked = !busy && clip == u32::from(char_id.wrapping_sub(1)) * 2;
        let grounded = self.battle_grounded_in_force() || self.clip_frames_on_grounded_table();
        let wait = if grounded {
            if !parked {
                self.battle.clip_issue_cycles =
                    legaia_engine_battle_loop::grounded_cost::CLIP_SEEK_ISSUE_CYCLES;
            }
            // The commit's `"ME"` decode runs ahead of the voice site, and
            // an art's length moves the seek with it.
            legaia_engine_battle_loop::grounded_cost::shout_read_hblanks(
                slot,
                self.battle.me_decode_cycles,
                parked,
            )
        } else if parked {
            fc::ARTS_SHOUT_PARKED_POLL_HBLANKS
        } else {
            fc::ARTS_SHOUT_SEEK_POLL_HBLANKS
        };
        self.audio.battle_xa_poll_wait = Some(wait);
        // The polls run from the read the seek opens to `14` past the span
        // (`ARTS_SHOUT_READ_TAIL_VSYNCS`), not the cue's span plus the drive
        // word's tail.
        if (self.toggles.battle_arts_shout_cd || self.toggles.battle_arts_shout_window)
            && self.toggles.battle_frame_span_law
        {
            let span = duration.min(u32::from(u16::MAX)) as u16;
            let window = if self.toggles.battle_arts_shout_cd {
                let open = wait.div_ceil(fc::HBLANKS_PER_VSYNC) as u16;
                open.saturating_add(span)
                    .saturating_add(fc::ARTS_SHOUT_READ_TAIL_VSYNCS)
            } else {
                // To the hblank: the window's last vsync is a partial one.
                // The grounded frame cost counts the clip's whole sectors
                // (`fc::arts_shout_sector_window_hblanks`).
                let h = if grounded {
                    let read = wait
                        + legaia_engine_battle_loop::grounded_cost::SHOUT_READ_BEHIND_SEEK_HBLANKS;
                    fc::arts_shout_sector_window_hblanks(read, span)
                } else {
                    fc::arts_shout_window_hblanks(wait, span)
                };
                let vsyncs = h.div_ceil(fc::HBLANKS_PER_VSYNC);
                self.audio.battle_xa_load_short = (vsyncs * fc::HBLANKS_PER_VSYNC - h) as u16;
                vsyncs.min(u32::from(u16::MAX)) as u16
            };
            self.audio.battle_xa_load_frames = window;
            self.audio.battle_xa_retail_left = window;
        }
    }

    /// Time any other clip of the funnel (an item's and a Spirit's voice, a
    /// Heal's line, a melee sting) on PCSX-Redux's drive, as
    /// [`Self::time_arts_voice_seek`] times a shout: one player starts them
    /// all (`FUN_8003D53C`), so the seek, the read behind it and the stop
    /// watch's `Pause` are the shout's. The polls open one seek past the cue,
    /// which is part way into the next pass or two: Amethyst's Heal on a lone
    /// Vahn cues on a step-`2` pass and costs `507` on the next, an item on a
    /// full party cues on a step-`3` pass and spans five vsyncs on the next
    /// and six behind it.
    ///
    /// REF: FUN_8003D53C, FUN_8003D764
    pub(in crate::world) fn time_funnel_clip(&mut self, clip: u32, duration: u32) {
        use legaia_engine_battle_loop::{frame_clock as fc, grounded_cost as gc};
        use legaia_engine_battle_vm::battle_cd_drive as cd;
        if self.toggles.battle_cd_timing != fc::CdTiming::PcsxRedux
            || !self.toggles.battle_frame_span_law
            || !self.toggles.battle_funnel_clip_seek
        {
            return;
        }
        let parked = cd::clip_lba(clip) == Some(self.battle.voice_seek_drive.lba);
        if !parked && (self.battle_grounded_in_force() || self.clip_frames_on_grounded_table()) {
            self.battle.clip_issue_cycles = gc::CLIP_SEEK_ISSUE_CYCLES;
        }
        // A Spirit's stance is committed on the pass that cues its voice: the
        // `"ME"` decode runs ahead of the polls.
        let wait = gc::shout_read_hblanks(0, self.battle.me_decode_cycles, parked);
        let span = duration.min(u32::from(u16::MAX)) as u16;
        let read = wait + gc::SHOUT_READ_BEHIND_SEEK_HBLANKS;
        let h = fc::arts_shout_sector_window_hblanks(read, span);
        let vsyncs = h.div_ceil(fc::HBLANKS_PER_VSYNC);
        self.audio.battle_xa_poll_wait = Some(wait);
        self.audio.battle_xa_load_short = (vsyncs * fc::HBLANKS_PER_VSYNC - h) as u16;
        let window = vsyncs.min(u32::from(u16::MAX)) as u16;
        self.audio.battle_xa_load_frames = window;
        self.audio.battle_xa_retail_left = window;
    }

    /// The vsyncs the clip just started holds the drive word `0x8007BC20` on a
    /// drive that takes time to seek: from the `CdlSetloc` of `FUN_8003D53C`
    /// through the seek in from where the head stands, the clip's sectors and
    /// the `Pause` past its end sector, whose answer lets `FUN_8003EE00` clear
    /// the word (`0x8003EE2C`). The side-band applier restarts its stream
    /// while the word is up (`0x801F12D0..0x801F1300`). A blocked strike's
    /// `38`-vsync grunt holds it `79` vsyncs on two Mednafen step recordings
    /// (`overworld_battle_bg_angle_a`, `minigame_muscle_dome`), and the Done
    /// band behind it lasts `134` and `138` against `82` with no clip.
    ///
    /// REF: FUN_8003D53C, FUN_8003D764, FUN_8003EE00
    pub(in crate::world) fn hold_seeking_drive_word(&mut self, clip: u32) {
        use legaia_engine_battle_loop::frame_clock::CdTiming;
        use legaia_engine_battle_vm::battle_cd_drive as cd;
        let Some(to) = cd::clip_lba(clip) else {
            return;
        };
        if self.toggles.battle_cd_timing == CdTiming::PcsxRedux {
            return;
        }
        let from = self.battle.voice_seek_drive.lba;
        let span = u32::from(self.audio.battle_xa_busy_frames);
        let held = cd::mednafen_clip_word_cycles(from, to, span).div_ceil(cd::CONSOLE_VSYNC_CYCLES);
        self.audio.battle_xa_busy_frames = held.min(u64::from(u16::MAX)) as u16;
    }

    /// Time a summon module's line on PCSX-Redux's drive, as
    /// [`Self::time_arts_voice_seek`] times a shout: the player
    /// `FUN_8003D53C` seeks `clip`'s file from the cue's pass, sends its
    /// `CdlReadS` once the seek answers, and the stop watch `FUN_8003D764`
    /// polls from there to the `Pause` past the clip's end sector. Most
    /// modules park the drive on that file with an arm of their own
    /// (`module_drive_arms`), so the polls load the cue's own pass; where the
    /// module parked another file the seek runs through the next passes. Two
    /// fights' `--cd-trace` recordings of Gimard's `686`-vsync line read
    /// `186211` to `186311` hblanks from `CdlReadS` to `Pause`; the sector law
    /// gives `186394`.
    ///
    /// REF: FUN_8003D53C, FUN_8003D764
    pub(in crate::world) fn time_summon_line(&mut self, clip: u32, span: u16) {
        use legaia_engine_battle_loop::{frame_clock as fc, grounded_cost as gc};
        use legaia_engine_battle_vm::battle_cd_drive as cd;
        let parked = cd::clip_lba(clip) == Some(self.casting.drive.lba);
        let wait = gc::summon_line_read_hblanks(parked);
        // The band's frames are the grounded table's whatever prices the fight.
        if !parked {
            self.battle.clip_issue_cycles = gc::CLIP_SEEK_ISSUE_CYCLES;
        }
        let read = wait + gc::SHOUT_READ_BEHIND_SEEK_HBLANKS;
        let h = fc::arts_shout_sector_window_hblanks(read, span);
        let vsyncs = h.div_ceil(fc::HBLANKS_PER_VSYNC);
        self.audio.battle_xa_frame_load = true;
        self.audio.battle_xa_poll_wait = Some(wait);
        self.audio.battle_xa_load_short = (vsyncs * fc::HBLANKS_PER_VSYNC - h) as u16;
        let window = vsyncs.min(u32::from(u16::MAX)) as u16;
        self.audio.battle_xa_load_frames = window;
        self.audio.battle_xa_retail_left = window;
        self.audio.battle_xa_busy_frames = self.audio.battle_xa_busy_frames.max(window);
    }

    /// [`Self::time_arts_voice_seek`] on Mednafen's drive: the commands that
    /// load the frame open inside the cue's own pass, where the clip's
    /// `CdlSeekL` from the parked bank completes, and end at the `Pause` past
    /// its last sector
    /// (`battle_cd_drive::mednafen_clip_open_cycles`, `mednafen_clip_load_cycles`).
    ///
    /// REF: FUN_8003D53C, FUN_8003D764
    fn time_mednafen_shout(&mut self, char_id: u8, clip: u32, duration: u32) {
        use legaia_engine_battle_loop::frame_clock as fc;
        use legaia_engine_battle_vm::battle_cd_drive as cd;
        let hblanks = |cycles: u64| (cycles * 10 / 21_526) as u32;
        let Some(to) = cd::clip_lba(clip) else {
            return;
        };
        let from = cd::clip_lba(u32::from(char_id.wrapping_sub(1)) * 2).unwrap_or(to);
        let wait = fc::COMMIT_VOICE_HBLANKS
            + u32::from(self.battle.me_decode_work)
            + hblanks(cd::mednafen_clip_open_cycles(from, to));
        // The clip sounds where the drive delivers its first sector, not on
        // the parked drive's mean start: `wait` hblanks into the pass the
        // `CdlSeekL` completes, and the read restarts from there.
        self.audio.battle_xa_start_cycles =
            Some(u64::from(wait) * 21_526 / 10 + cd::MEDNAFEN_CLIP_FIRST_SECTOR_CYCLES);
        let span = duration.min(u32::from(u16::MAX));
        let end = wait + hblanks(cd::mednafen_clip_load_cycles(span));
        let vsyncs = end.div_ceil(fc::HBLANKS_PER_VSYNC);
        self.audio.battle_xa_poll_wait = Some(wait);
        self.audio.battle_xa_load_short = (vsyncs * fc::HBLANKS_PER_VSYNC - end) as u16;
        let window = vsyncs.min(u32::from(u16::MAX)) as u16;
        self.audio.battle_xa_load_frames = window;
        self.audio.battle_xa_retail_left = window;
    }
}

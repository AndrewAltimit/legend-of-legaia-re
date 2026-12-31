//! The pending sound release: arm, take and detach.

use super::*;

impl World {
    /// Arm the timed sound-source auto-release for `deadline` vsyncs
    /// (`gp+0x814`). [`Self::tick`] counts it down by the frame step.
    ///
    /// Retail's arm half writes five `gp` cells, not three: on top of the
    /// timer's armed flag (`gp+0x808`) / deadline (`gp+0x814`) / elapsed
    /// (`gp+0x81C`) it latches the caller's tag (`gp+0x810`) and the live
    /// **audio level** `_DAT_8007B910` (`lw a1,-0x46f0(a1)` at `0x800267B0`
    /// into `gp+0x80C`), then tail-calls the libsnd volume shim
    /// `FUN_80062004(*(i16*)0x80070536, (level << 15) >> 16, deadline | 1)`
    /// (`0x800267E4`). Those two extra cells land in [`crate::world::AudioState::sound_arm`] so a
    /// host driving the shim has the exact arguments. The ramp itself is the
    /// director's (`BgmDirector::timed_release_fade`, the decrescendo on the
    /// field-BGM slot's sequencer).
    ///
    /// PORT: FUN_800267A8
    /// REF: FUN_800267FC, FUN_80062004
    pub fn arm_sound_release(&mut self, deadline_vsyncs: i32) {
        self.audio.sound_release.arm(deadline_vsyncs);
        // The shim's decrescendo: `(level << 15) >> 16` over `deadline | 1`.
        let vol = (self.live_audio_level() << 15) >> 16;
        self.audio.bgm_fade_vsyncs =
            crate::world::field_frame_units::score_fade_vsyncs(deadline_vsyncs, vol);
        self.audio.bgm_fade_period =
            crate::world::field_frame_units::score_fade_steps(deadline_vsyncs, vol);
        self.audio.pending_sound_release = false;
        self.audio.sound_arm = Some(legaia_engine_system::scus_leaf_kernels::TimedSoundArm::arm(
            0,
            // Retail stores the operand as it came (`sw a2,0x814(gp)`): the
            // field op's `s16` may be negative, and the shim then gets
            // `deadline | 1` of that word.
            deadline_vsyncs as u32,
            self.live_audio_level(),
        ));
    }

    /// Vsyncs from the swap poller's stage-2 pass, three game frames behind a
    /// start, to the first stage-3 pass on retail that can find the payload
    /// read done. The poller looks once a game frame, so a recording bounds
    /// the read between two passes. Over the swaps of the recorded field
    /// cutscenes no pass `54` vsyncs in finds it done and every pass `55` or
    /// more in does (`op_newgame`'s word `2054`: not at `53`, done at `55`).
    /// The passes of a frame step of 2 mostly fall on `54` and `56`. The read
    /// takes this long whatever the entry's length, past the 30-vsync settle,
    /// so one constant serves every track.
    ///
    /// The stage word reads `4` once the stage-3 pass has found the read
    /// done; the load-settled bit 3 rises on the stage-4 pass, a game frame
    /// later (`0x800246D0`), so a start's walk runs this plus one frame step
    /// to bit 3. `ropeway` `P2[31]`'s select at vsync `31` reads the word at
    /// `4` on `93`, bit 3 on `95`, and its sub-op `0xA` commits on that frame
    /// (`walk_film.csv`'s `sflags` and `stage`).
    pub const BGM_SWAP_READ_VSYNCS: u16 = 55;

    /// Sectors stage 2 asks for of a track: its `0x34800`-byte window.
    ///
    /// REF: FUN_800243F0 (0x80024678)
    pub const BGM_SWAP_READ_SECTORS: u16 = 0x69;

    /// [`Self::BGM_SWAP_READ_VSYNCS`] on the drive the field runs on: the
    /// read of the track's `104` sectors ([`Self::field_read_vsyncs`]) and
    /// the two vsyncs its poll finds it done behind on a drive that seeks,
    /// which takes `66` to `70`. `text_id` names the track, whose place on the
    /// disc sets the travel.
    pub(crate) fn bgm_swap_read_vsyncs(&mut self, text_id: u16) -> u16 {
        const TRACK_SECTORS: u16 = 104;
        const POLL: u16 = 2;
        let to = legaia_engine_system::music_labels::prot_entry_for_bgm_id(text_id)
            .and_then(|entry| self.sound_entry_lba(entry))
            .unwrap_or(crate::world::battle_prestage::MUSIC_BLOCK_LBA);
        let read = self.field_read_vsyncs(to, TRACK_SECTORS, Self::BGM_SWAP_READ_VSYNCS - POLL);
        read + POLL
    }

    /// One vsync of the swap poller's clock (`FUN_800243F0`, see
    /// [`legaia_engine_system::sound_state::BgmSwapPoller`]): stages `4..=6`
    /// are three passes, one a game frame, from the frame the stage word
    /// first reads `4` to the re-attach. The source opens on the second
    /// (stage 5's install) and plays from the third (stage 6's
    /// `FUN_80026478`): `autorun_bgm_swap_latency.lua` reads the word at `4`
    /// 62 vsyncs after a start, the source open at 66 with its sequence
    /// stopped, and the play flag with the loaded index at 68 or 69. Behind
    /// a commit the same three passes follow the commit's frame (`kor5`
    /// `P2[5]`: the close on vsync 41, the source open on 47, playing on 50
    /// at frame step 3).
    pub(crate) fn tick_bgm_swap(&mut self, vsyncs: u16) {
        let commit_owed = self.audio.start_pending_commit;
        if let Some((_, age)) = self.audio.poller_read.as_mut() {
            *age = age.saturating_add(i32::from(vsyncs));
        }
        self.audio.bgm_swap.tick(vsyncs, commit_owed);
    }

    /// The BGM slot's poller pass on this tick's game frame: stage `6`'s
    /// re-attach once the walk has counted out, and stages `0` and `1` of a
    /// swap in flight wait on `FUN_8003DE7C(1)`, which the battle
    /// pre-stage's read in flight holds busy
    /// ([`legaia_engine_system::sound_state::BgmSwapPoller::drive_pass`]).
    /// The poller runs it ahead of the frame's scripts, from the same call
    /// as the second slot and the pre-stage.
    pub(crate) fn bgm_swap_drive_pass(&mut self) {
        let opens = if self.clock.game_tick_live {
            self.clock.game_tick_fired
        } else {
            self.clock
                .display_frames
                .is_multiple_of(u64::from(self.clock.frame_step.max(1)))
        };
        if !opens {
            return;
        }
        let busy = self.battle_prestage_reading();
        if self.audio.bgm_swap.kicks_next() {
            self.audio.poller_read = Some((Self::BGM_SWAP_READ_SECTORS, 0));
        }
        if self.audio.bgm_swap.drive_pass(busy) {
            self.audio.bgm_install_due = true;
            self.audio.bgm_slot_installs = self.audio.bgm_slot_installs.wrapping_add(1);
            // Stage 6 re-arms the battle pre-stage (`0x800247E4..0x800247EC`).
            self.rearm_battle_prestage();
            // Stage 6's re-attach `FUN_80026478` (skipped under pause bit 1)
            // disarms a timed release.
            if !self.audio.bgm_script_paused {
                self.disarm_sound_release();
            }
        }
    }

    /// A vsync of the swap poller alone, for tests that run no world tick.
    #[cfg(test)]
    pub(crate) fn step_bgm_swap_vsync(&mut self) {
        self.clock.display_frames += 1;
        self.tick_bgm_swap(1);
        self.bgm_swap_drive_pass();
    }

    /// Run the score's volume fade `vsyncs` vblanks on. The score calc steps
    /// it from the vblank handler, so it runs on through a field init, where
    /// no game frame does: `op_newgame`'s fade starts `72` vsyncs ahead of a
    /// load and is over `19` vsyncs into it (`walk_film.csv`'s `f_flags`, bit
    /// `0x20`), while the release it belongs to stands at `74` of its `90`.
    ///
    /// REF: FUN_80062F98, FUN_80062004
    pub fn run_score_fade(&mut self, vsyncs: u16) {
        self.audio.bgm_fade_vsyncs = self.audio.bgm_fade_vsyncs.saturating_sub(vsyncs);
    }

    /// Disarm the timed release, as the BGM slot's stop `FUN_800266E0`
    /// (`sw zero,0x808(gp)` at `0x800266F4`, before its active test) and
    /// re-attach `FUN_80026478` (`0x800264A0`) both do: the deadline is a
    /// release of the occupant it was armed under, and a later track is not
    /// that occupant.
    ///
    /// REF: FUN_800266E0, FUN_80026478
    pub(crate) fn disarm_sound_release(&mut self) {
        self.audio.sound_release.armed = false;
    }

    /// Stand the timed release on a retail state's cells (`gp+0x808` armed,
    /// `+0x814` deadline, `+0x81C` elapsed), for a seed that replayed the
    /// record which armed it. `spent` says retail's release ran out on the
    /// occupant it was armed under (disarmed, the field-BGM source stopped):
    /// one the engine still counts fires now, through the expiry's sub-op 2.
    /// A release retail disarmed another way is disarmed silently; one it
    /// still counts takes its elapsed vsyncs.
    pub fn seat_sound_release(&mut self, armed: bool, deadline: i32, elapsed: i32, spent: bool) {
        if armed {
            self.audio.sound_release.armed = true;
            self.audio.sound_release.deadline = deadline;
            self.audio.sound_release.elapsed = elapsed;
        } else if self.audio.sound_release.armed {
            self.audio.sound_release.armed = false;
            if spent {
                self.audio.pending_sound_release = true;
                self.pending_field_events.push(
                    legaia_engine_field::field_events::FieldEvent::Bgm {
                        text_id: 0,
                        sub_op: 2,
                    },
                );
            }
        }
    }

    /// What installing `stream` costs the frame that runs it: the CPU's work,
    /// and on Mednafen's timing the wait for its slower sound DMA
    /// (`legaia_engine_system::chunk_install`).
    pub fn sound_install_cycles(&self, stream: &[u8]) -> u32 {
        use legaia_engine_battle_loop::frame_clock::CdTiming;
        use legaia_engine_system::chunk_install::{install_cycles, mednafen_transfer_cycles};
        let transfer = if self.toggles.field_cd_timing == CdTiming::Mednafen {
            mednafen_transfer_cycles(stream)
        } else {
            0
        };
        install_cycles(stream) + transfer
    }

    /// The CPU cycles the swap poller's install of the track just started
    /// costs ([`Self::sound_install_cycles`] of its
    /// stream): the host resolves the stream, the frame-cost model prices
    /// the frame that installs it.
    pub fn set_bgm_install_cycles(&mut self, cycles: u32) {
        self.audio.bgm_install_cycles = cycles;
    }

    /// The track word of a start whose install the host has still to price
    /// ([`Self::set_bgm_install_cycles`]), taken once. The swap poller's walk
    /// raises it as it starts, so a host prices the install whether or not
    /// it routes the start into a director: the install is CPU work on the
    /// frame that runs it, sound or no sound.
    pub fn take_bgm_install_price_owed(&mut self) -> Option<u16> {
        self.audio.bgm_install_price_owed.take()
    }

    /// The second-slot bank whose install the host has still to price
    /// ([`Self::set_side_band_install_cycles`]), taken once.
    pub fn take_side_band_install_price_owed(&mut self) -> Option<super::super::SideBandBank> {
        self.audio.side_band_install_price_owed.take()
    }

    /// What stage 4's install of the second slot's bank costs, as
    /// [`Self::set_bgm_install_cycles`] is the track's.
    pub fn set_side_band_install_cycles(&mut self, cycles: u32) {
        self.audio.side_band_install_cycles = cycles;
    }

    /// Price no install for the swap in flight: a harness standing the world
    /// on a state whose own swap had finished, behind a seed that replayed
    /// the start. The next start sets the install's cost again.
    pub fn forgo_bgm_install_price(&mut self) {
        self.audio.bgm_install_cycles = 0;
        self.audio.bgm_install_price_owed = None;
    }

    /// Drain "the swap poller attached the held track" (its stage 6).
    pub fn take_bgm_install_due(&mut self) -> bool {
        std::mem::take(&mut self.audio.bgm_install_due)
    }

    /// Drain the "the sound-release deadline expired" event.
    pub fn take_pending_sound_release(&mut self) -> bool {
        std::mem::take(&mut self.audio.pending_sound_release)
    }

    /// Run the one-shot sound setup `FUN_8002689C`. Returns `true` only on
    /// the first call - retail's `gp+0x804` latch gates every later one out,
    /// which is why the mode-INIT chain can call it freely.
    ///
    /// Nothing is detached: behind the latch retail makes two calls,
    /// the reverb depth `FUN_80065440(0x32, 0x32)` and the master
    /// volume `SsSetMVol` `FUN_80062AA0(0x7F, 0x7F)`. This port models the
    /// latch only; the two writes are left to the audio host's own
    /// defaults. (The function keeps the name an earlier reading gave it.)
    ///
    /// PORT: FUN_8002689c
    pub fn detach_sound(&mut self) -> bool {
        self.audio.sound_detach.detach()
    }
}

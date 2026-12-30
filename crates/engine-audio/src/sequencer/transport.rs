//! Construction, transport control (loop, rewind, stop, pause) and the read-only status of a [`Sequencer`].

use super::*;
use crate::Spu;
use crate::vab_bind::VabBank;
use psx_seq::Seq;

impl Sequencer {
    /// Build a sequencer over a parsed SEQ + an uploaded bank. Resets every
    /// channel to default state.
    pub fn new(seq: Seq, bank: VabBank) -> Self {
        let tempo = if seq.header.tempo_us_per_qn == 0 {
            DEFAULT_TEMPO_US_PER_QN
        } else {
            seq.header.tempo_us_per_qn
        };
        let ppqn = seq.header.ppqn.max(1);
        Self {
            seq,
            bank,
            next: 0,
            accum: 0,
            accum_per_sample: ppqn as u64 * 1_000_000,
            sample_carry: 0.0,
            tempo_us_per_qn: tempo,
            play_us_per_qn: retail_header_play_tempo(tempo, ppqn),
            exact_tempo: false,
            header_tempo: true,
            abs_tick: 0,
            finished: false,
            loop_to: usize::MAX,
            loop_start: None,
            loop_armed: false,
            loop_busy: false,
            loop_repeats: 0,
            pending_loop_forever: false,
            staged_voices: 0,
            external_staged: 0,
            last_flush_staged: 0,
            vsync_note_ons: 0,
            vsync_mixes: 0,
            vsync_bends: 0,
            vsync_note_offs: 0,
            vsync_programs: 0,
            vsync_controls: 0,
            vsync_extra_layers: 0,
            vsync_walks: VoiceWalks::default(),
            channels: [ChannelState::default(); CHANNELS],
            active: Vec::new(),
            master_vol: 127,
            master_vol_dirty: false,
            vol_slide: crate::seq_calc::SeqChannel::default(),
            loop_count: 0,
            voice_prio: [0; crate::spu::NUM_VOICES],
            voice_note: [None; crate::spu::NUM_VOICES],
            voice_age: [0; crate::spu::NUM_VOICES],
            voice_held: 0,
            voice_env: [0; crate::spu::NUM_VOICES],
            voice_env_next: [0; crate::spu::NUM_VOICES],
            silent_ring: [0; SILENT_RING_LEN],
            silent_at: 0,
            voice_keys_seen: [0; crate::spu::NUM_VOICES],
            voices_seen: false,
            flush_pos: 0,
            flush_samples: u64::from(SPU_INTERNAL_RATE / super::vsync_hz()),
            tick_divisor: super::vsync_hz(),
            pending: Vec::new(),
            voice0_adsr2_zeroed: None,
            next_pending_id: 0,
            pump_wait: None,
        }
    }

    /// Set the sequence volume (libsnd `SsSeqSetVol`, the channel record's
    /// `+0x58`/`+0x5A`), 0..=127: folded in per side after the key-on head
    /// chain ([`channel_mix`]). The game's BGM records run at
    /// [`RETAIL_BGM_SEQ_VOL`].
    ///
    /// A change re-volumes the notes already sounding, at the next flush:
    /// retail's set (`FUN_80064890` for a playing slot, and every step of the
    /// `SsSeqSetVol` slide `FUN_8006320C` / `FUN_8006352C`) runs
    /// `FUN_80067E9C`, which stores the new `+0x58` / `+0x5A` and then
    /// recomputes the left / right volume of every voice whose owner key is
    /// the sequence's, staging them for the vsync flush. A held note under a
    /// summon duck therefore follows the duck, not just the notes keyed after
    /// it.
    ///
    /// PORT: FUN_80067E9C (the per-voice re-apply loop, via
    /// [`Self::remix_all`] at the next flush)
    ///
    /// Partial: retail keeps independent left / right sequence volumes, each
    /// clamped to `0x7F` (`+0x58` / `+0x5A`, `0x80067ef0..0x80067f24`); this
    /// keeps one value for both sides.
    pub fn set_master_vol(&mut self, v: u8) {
        let v = v.min(127);
        if v != self.master_vol {
            self.master_vol = v;
            self.master_vol_dirty = true;
        }
    }

    /// Lower the sequence by `amount` over `ticks` vsyncs (`SsSeqSetVol`'s
    /// decrescendo, `FUN_80062004` -> `FUN_80061EDC`): the amount is clamped
    /// to the current volume, and from the next flush on each vsync's
    /// `SsSeqCalc` runs the descending slide `FUN_8006352C`, whose every move
    /// is a sequence-volume set that re-volumes the held notes. A timed
    /// release (op `0x35` sub-op `5`) arms one over its deadline.
    ///
    /// REF: FUN_80061EDC, FUN_8006352C, FUN_80062004
    pub fn set_decrescendo(&mut self, amount: i16, ticks: i32) {
        let v = u16::from(self.master_vol);
        self.vol_slide.vol = (v, v);
        crate::seq_calc::set_decrescendo(&mut self.vol_slide, amount, ticks);
    }

    /// Whether a volume slide is running (flag `0x10` or `0x20`).
    pub fn vol_slide_active(&self) -> bool {
        self.vol_slide.flags & (crate::seq_calc::flag::VOL_UP | crate::seq_calc::flag::VOL_DOWN)
            != 0
    }

    /// One vsync of the volume slides, in `SsSeqCalc`'s order behind the
    /// pump (`FUN_80062F98`: ascending, then descending, both inside the play
    /// arm). A move lands through [`Self::set_master_vol`], as retail's lands
    /// through `FUN_80067E9C`.
    ///
    /// REF: FUN_80062F98
    pub(super) fn tick_vol_slide(&mut self) {
        use crate::seq_calc::{SlideDir, volume_slide_tick};
        if self.finished {
            return;
        }
        for dir in [SlideDir::Up, SlideDir::Down] {
            if self.vol_slide.flags & dir.flag_bit() == 0 {
                continue;
            }
            let v = u16::from(self.master_vol);
            self.vol_slide.vol = (v, v);
            let tick = volume_slide_tick(&mut self.vol_slide, dir, (v, v));
            if let Some((l, r)) = tick.commit {
                // One value for both sides (see `set_master_vol`); a slide
                // moves them together.
                self.set_master_vol(l.max(r).min(0x7F) as u8);
            }
        }
    }

    /// The sequence volume last set ([`Self::set_master_vol`]), `0..=127`.
    pub fn master_vol(&self) -> u8 {
        self.master_vol
    }

    /// Set the external loop fallback: rewinds the event index to `to` when
    /// the SEQ hits end-of-track *and* the stream carried no Loop Start marker.
    /// Pass `usize::MAX` to disable (the default). A counted in-stream loop (CC
    /// 99 value 20, data entry, CC 99 value 30) never reaches end-of-track.
    pub fn set_loop_to(&mut self, to: usize) {
        self.loop_to = to;
    }

    /// Where end-of-track goes: the head of the score, not a loop marker
    /// (`FUN_80063AA8` reloads the cursor from `+0x04`, with `+0x0C` under the
    /// alternate-loop flag no score sets), so the [`Self::set_loop_to`] target,
    /// else `None` (no looping). Bounds-checked against the event count.
    pub(super) fn loop_target(&mut self) -> Option<usize> {
        self.loop_armed = false;
        (self.loop_to != usize::MAX && self.loop_to < self.seq.events.len()).then_some(self.loop_to)
    }

    /// Play the score's exact tempo (`true`) or the tempo retail's driver
    /// actually plays (`false`, the default). Retail does not clock a track
    /// in samples: each tempo set installs an integer budget of tenths of a
    /// tick per vsync (`FUN_80061954`, rounded to nearest), so a track runs
    /// up to a few percent off its written tempo - 80 BPM plays at 80.25,
    /// 23.67 BPM at 23.71. The exact mode is the score as written.
    pub fn set_exact_tempo(&mut self, exact: bool) {
        self.exact_tempo = exact;
        self.reprice_tempo();
    }

    pub(super) fn reprice_tempo(&mut self) {
        let ppqn = self.seq.header.ppqn.max(1);
        self.play_us_per_qn = if self.exact_tempo {
            self.tempo_us_per_qn
        } else if self.header_tempo {
            retail_header_play_tempo(self.tempo_us_per_qn, ppqn)
        } else {
            retail_play_tempo(self.tempo_us_per_qn, ppqn)
        };
    }

    /// Has the sequence completed (no looping)?
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Index into the score's event list of the next event to fire.
    pub fn next_event(&self) -> usize {
        self.next
    }

    /// Tenths of a tick the retail pump still waits before [`Self::next_event`]
    /// fires (retail's `+0x90`); `None` before the pump first runs.
    pub fn pump_wait(&self) -> Option<i64> {
        self.pump_wait
    }

    /// One retail vsync of the sequencer with the sample clock taken out: the
    /// `SsSeqCalc` pump and the key-on flush, nothing rendered. For a caller
    /// that spaces vsyncs itself, as the PCM oracle does to sit on the
    /// console's vsync rate instead of [`FLUSH_SAMPLES`].
    pub fn step_vsync(&mut self, spu: &mut Spu) {
        self.flush_pos = 0;
        self.flush_period(spu);
    }

    /// The note-ons the last vsync's pump fired: the score calc
    /// `FUN_80062F98` runs once a vblank and calls the note trigger
    /// `FUN_80066308` once for each, about `4935` cycles a call on
    /// PCSX-Redux's scale beside its `8068` a vsync (`retail-exec
    /// frame-cost --interrupts` over sixteen field states). The frame-cost
    /// models read it through the hosts (`World::note_score_vsync`).
    ///
    /// REF: FUN_80062F98, FUN_80066308
    pub fn vsync_note_ons(&self) -> u32 {
        self.vsync_note_ons
    }

    /// The channel volume and pan changes the last vsync's pump fired: the
    /// calc's controller dispatch `FUN_8006171C` sends each through
    /// `FUN_80060EBC` / `FUN_80060F8C` to `FUN_8006861C`, which walks the
    /// voice records and re-mixes every voice the channel's program sounds.
    ///
    /// REF: FUN_8006171C, FUN_80060EBC, FUN_80060F8C, FUN_8006861C
    pub fn vsync_mixes(&self) -> u32 {
        self.vsync_mixes
    }

    /// The pitch-bend events the last vsync's pump fired (`FUN_8006166C`
    /// into `FUN_80067C1C`, which re-pitches each of the channel's voices).
    ///
    /// REF: FUN_8006166C, FUN_80067C1C
    pub fn vsync_bends(&self) -> u32 {
        self.vsync_bends
    }

    /// The note-offs the last vsync's pump fired, a note-on of velocity zero
    /// among them: the note handler `FUN_80061B24` hands each to the key-off
    /// `FUN_80067480` for every voice holding the key.
    ///
    /// REF: FUN_80061B24, FUN_80067480
    pub fn vsync_note_offs(&self) -> u32 {
        self.vsync_note_offs
    }

    /// The program changes the last vsync's pump fired (`FUN_80061BF8`).
    ///
    /// REF: FUN_80061BF8
    pub fn vsync_programs(&self) -> u32 {
        self.vsync_programs
    }

    /// The control changes other than channel volume and pan the last
    /// vsync's pump fired (`FUN_8006171C`'s other arms).
    ///
    /// REF: FUN_8006171C
    pub fn vsync_controls(&self) -> u32 {
        self.vsync_controls
    }

    /// The tones the last vsync's note-ons keyed past each note's first: the
    /// note trigger `FUN_80066308` runs the allocation scan `FUN_80066B00`
    /// and the key-on `FUN_80065978` once for every tone of the program that
    /// covers the key (`0x800664F0..0x8006684C`).
    ///
    /// REF: FUN_80066308, FUN_80066B00, FUN_80065978
    pub fn vsync_extra_layers(&self) -> u32 {
        self.vsync_extra_layers
    }

    /// The voice records the last vsync's events touched.
    ///
    /// REF: FUN_80066B00, FUN_8006861C, FUN_80067480
    pub fn vsync_walks(&self) -> VoiceWalks {
        self.vsync_walks
    }

    /// How many voices the last flush with a key-on wrote registers for: what
    /// its KON write trails by ([`Self::flush_key_ons`]).
    pub fn last_flush_staged(&self) -> u32 {
        self.last_flush_staged
    }

    /// Current playhead in PPQN ticks (since start, or since the last loop
    /// rewind).
    pub fn playhead_ticks(&self) -> u64 {
        self.abs_tick
    }

    /// Monotonic count of loop rewinds so far. Increments each time the
    /// sequencer loops back (an in-stream marker, an EOT with a loop target,
    /// or an external [`Self::rewind_to`]). Lets a caller detect loop-backs
    /// robustly - unlike [`Self::playhead_ticks`], which can peak and reset
    /// within one sample on a zero-delta EOT and so hide the boundary.
    pub fn loop_count(&self) -> u64 {
        self.loop_count
    }

    /// Current tempo in BPM.
    pub fn bpm(&self) -> f32 {
        if self.tempo_us_per_qn == 0 {
            0.0
        } else {
            60_000_000.0 / self.tempo_us_per_qn as f32
        }
    }

    /// Active note count (diagnostic).
    pub fn active_notes(&self) -> usize {
        self.active.len()
    }

    /// Key-off every active note and reset the playhead to `to`. Called by
    /// the loop logic and exposed publicly so engines can implement
    /// gameplay-driven loop points.
    pub fn rewind_to(&mut self, to: usize, spu: &mut Spu) {
        self.silence_all(spu);
        self.jump_to(to);
    }

    /// The stop: the notes keyed off and the whole record put back to its
    /// start. `FUN_800641EC` clears the play flags, keys the sequence off,
    /// reloads the pending wait from the score's first delta (`+0x90` from
    /// `+0x84`) and the live tempo from the header's (`+0x94` from `+0x8C`),
    /// and rests every channel on its own number's program, pan `0x40` and
    /// volume `0x7F`. A replay
    /// behind it therefore runs its lead-in at the header's placeholder
    /// tempo, as a first start does: an inn stay (`retock`, track `2015`)
    /// replays its track on vsync 356 and keys the first chord on 372 on
    /// PCSX-Redux, the 16 vsyncs a fresh start takes; left on the body's
    /// tempo the chord came 51 vsyncs in.
    ///
    /// PORT: FUN_800641EC
    /// REF: FUN_800266E0, FUN_80064370
    pub fn restart(&mut self, spu: &mut Spu) {
        self.zero_owned_voices(spu);
        self.rewind_to(0, spu);
        self.tempo_us_per_qn = if self.seq.header.tempo_us_per_qn == 0 {
            DEFAULT_TEMPO_US_PER_QN
        } else {
            self.seq.header.tempo_us_per_qn
        };
        self.header_tempo = true;
        self.channels = std::array::from_fn(|i| ChannelState {
            program: i as u8,
            ..ChannelState::default()
        });
        self.reprice_tempo();
    }

    /// The replay: the read position back on the score's first event and
    /// nothing else. `FUN_800628F0` copies the start (`+0x04`) into the three
    /// cursor words and drops the finished and stopped flags (`0x200`, `0x4`);
    /// it writes neither the pending wait (`+0x90`) nor the live tempo
    /// (`+0x94`), touches no channel and no volume slide, and keys nothing
    /// off. What that leaves depends on what came
    /// before it. Behind a stop ([`Self::restart`]) the record is already at
    /// its start. On a score that is still playing, the event the old
    /// position waited for is replaced by the first one, which fires when
    /// that wait runs out, at the tempo the score had reached, over the notes
    /// it still holds: `jiji` `P2[10]` replays track `2008` on vsync 88 and
    /// PCSX-Redux fires the first event on 125.
    ///
    /// A score that ran out waits one vsync: its stop arm leaves the wait at
    /// the tempo's own budget (`+0x90` from `+0x54`, `FUN_80063AA8`).
    ///
    /// PORT: FUN_800628F0 (mode `1`)
    /// REF: FUN_80026478, FUN_80062880, FUN_80063AA8
    pub fn replay(&mut self) {
        let wait = if self.finished {
            Some(self.retail_budget())
        } else {
            self.pump_wait
        };
        let accum = self.accum;
        self.jump_to(0);
        self.pump_wait = wait;
        self.accum = accum;
    }

    /// Where the pump's clock stands: what a replay keeps
    /// ([`Self::replay`]).
    pub fn pump_clock(&self) -> PumpClock {
        PumpClock {
            wait: self.pump_wait,
            tempo_us_per_qn: self.tempo_us_per_qn,
            header_tempo: self.header_tempo,
        }
    }

    /// Stand the pump's clock on an earlier reading of it
    /// ([`Self::pump_clock`]), for a caller that has run the score ahead.
    pub fn set_pump_clock(&mut self, clock: PumpClock) {
        self.pump_wait = clock.wait;
        self.tempo_us_per_qn = clock.tempo_us_per_qn;
        self.header_tempo = clock.header_tempo;
        self.reprice_tempo();
    }

    /// Move the read position and nothing else: what a loop end does
    /// (`FUN_8006139C` and `FUN_80063AA8`'s restart arm reload the cursor and
    /// leave the voices alone). A note the score holds across the jump keeps
    /// sounding until the next pass's note-off finds it, which 54 of the 73
    /// looping scores do.
    pub(super) fn jump_to(&mut self, to: usize) {
        self.next = to;
        self.pump_wait = None;
        self.accum = 0;
        self.sample_carry = 0.0;
        self.finished = false;
        self.loop_count = self.loop_count.wrapping_add(1);
        // Recompute abs_tick from the rewound position.
        self.abs_tick = self.seq.events[..to.min(self.seq.events.len())]
            .iter()
            .map(|e| e.delta as u64)
            .sum();
    }

    /// Force-stop: key-off every voice and freeze the sequencer. The
    /// sequencer is not destroyed; call `rewind_to(0, spu)` to restart.
    pub fn stop(&mut self, spu: &mut Spu) {
        self.silence_all(spu);
        self.finished = true;
    }

    /// Pause: key-off every sounding note and hold the playhead where it is,
    /// so the next tick after a resume fires the next event rather than
    /// replaying the intro.
    ///
    /// Retail's pause arm (`FUN_800628F0`, mode `0`) only raises the slot's
    /// flag `0x2`; the next per-tick service (`FUN_80062F98`) routes a
    /// flagged slot through `FUN_800638D8`, which kills the channel's notes
    /// and clears the flag. A gate that froze the clock but left the voices
    /// keyed on held whatever was sounding for as long as it stayed shut -
    /// the title theme's last note ringing under the whole attract movie.
    // REF: FUN_800638D8
    ///
    /// The pause's first move is the level: `FUN_80026740` calls
    /// `FUN_8002657C(0, source)`, which sets the playing sequence's volume to
    /// `0` through `FUN_80067E9C`, re-volume of the notes already sounding
    /// included. So the notes cut at once and their release runs unheard. The
    /// sequence's own volume comes back with the next attach; it is left alone
    /// here, and only the voices go silent.
    ///
    /// PORT: FUN_80026740
    /// REF: FUN_8002657C, FUN_80067E9C
    pub fn pause(&mut self, spu: &mut Spu) {
        self.zero_owned_voices(spu);
        self.silence_all(spu);
    }

    /// Close: the sound source's release `FUN_80026520`, which stops the
    /// sequence (`FUN_80064370`, its notes keyed off) and then closes it
    /// (`SsSeqClose`, `FUN_80061D18`). The close's first call is the
    /// sequence-volume walk at level `0` (`FUN_80067E9C(slot, 0, 0)`,
    /// `0x80061D38`), so every voice the sequence owns, a tail already
    /// releasing included, goes to `(0, 0)` with the stop's key-off: the
    /// outgoing score cuts dead at a track change rather than ringing its
    /// releases under the next one. A [`Self::stop`] keys off only, as the
    /// stop alone (`FUN_800266E0`) does.
    ///
    /// PORT: FUN_80026520
    /// REF: FUN_80061D18, FUN_80064370, FUN_80067E9C
    pub fn close(&mut self, spu: &mut Spu) {
        self.zero_owned_voices(spu);
        self.stop(spu);
    }

    /// The voice records this sequence still owns, for the sequence that
    /// opens on its slot next ([`Self::adopt_tail_records`]). Take them after
    /// [`Self::close`]: a closed sequence's records are not cleared.
    pub fn tail_records(&self, spu: &Spu) -> TailRecords {
        let mut out = [None; crate::spu::NUM_VOICES];
        for (voice, slot) in self.voice_note.iter().enumerate() {
            if let Some(n) = slot
                && let Some(stamp) = n.stamp
                && spu
                    .voices
                    .get(voice)
                    .is_some_and(|v| v.key_on_count() == stamp)
            {
                out[voice] = Some(VoiceNote {
                    staged_wheel: None,
                    staged_mix: None,
                    ..*n
                });
            }
        }
        TailRecords(out)
    }

    /// Open on the slot a closed sequence left: its voice records become this
    /// sequence's, and the attach's sequence-volume walk rebuilds them.
    ///
    /// Retail's records are per voice, not per sequence. `SsSeqClose`
    /// (`FUN_80061D18`) puts the owned voices to `(0, 0)` and keys them off
    /// (`FUN_800684CC`) but leaves each record's owner halfword (`+0x10`) as
    /// it stands, and `SsSeqOpen` (`FUN_80062340`) hands the next BGM the
    /// first free slot - the one just closed, so the same owner key. The
    /// re-attach `FUN_80026478` sets the sequence volume (`FUN_8002657C`),
    /// whose walk `FUN_80067E9C` matches records by owner alone and rebuilds
    /// their volume from the record's velocity, keyed pan and tone through
    /// the bank now open on the record's VAB id: the new song's. So an old
    /// note's release still running at the attach sounds again, and the new
    /// song's CC7 / CC10 on the same program moves it (`FUN_8006861C`). A
    /// retail run that pokes track `2020` and then `2001` from
    /// `retock_field_card_boot` shows two of `2020`'s notes (program `0`,
    /// keys `60` / `61`) at `(0, 0)` from the close, their envelopes near
    /// `27000` at the attach `61` vsyncs later, then at `2150` a side three
    /// vsyncs on and ringing about `80` vsyncs into the new song.
    ///
    /// PORT: FUN_80067E9C (its owner match across a close and an open)
    /// REF: FUN_80061D18, FUN_80062340, FUN_80026478
    pub fn adopt_tail_records(&mut self, tails: &TailRecords, spu: &Spu) {
        let mut adopted = false;
        for (voice, rec) in tails.0.iter().enumerate() {
            let Some(n) = rec else { continue };
            if self.voice_note[voice].is_some()
                || !n
                    .stamp
                    .is_some_and(|s| spu.voices.get(voice).is_some_and(|v| v.key_on_count() == s))
            {
                continue;
            }
            self.voice_note[voice] = Some(*n);
            adopted = true;
        }
        if adopted {
            self.master_vol_dirty = true;
        }
    }

    /// Every voice the sequence's records still own to `(0, 0)`: the walk goes
    /// by the voice records, so a tail already releasing goes silent with the
    /// held notes.
    fn zero_owned_voices(&mut self, spu: &mut Spu) {
        self.release_lost_voices(spu);
        for (voice, slot) in self.voice_note.iter().enumerate() {
            if let (Some(stamp), Some(v)) = (slot.and_then(|n| n.stamp), spu.voices.get_mut(voice))
                && v.key_on_count() == stamp
            {
                v.vol_left = 0;
                v.vol_right = 0;
            }
        }
    }

    /// Forget every note whose voice another client has re-keyed since, so
    /// its later note-off, bend or CC does not reach the cue now sounding
    /// there and the allocator no longer counts the voice as the note's.
    pub(super) fn release_lost_voices(&mut self, spu: &Spu) {
        self.active.retain(|n| {
            spu.voices
                .get(n.voice as usize)
                .is_some_and(|v| v.key_on_count() == n.key_on_stamp)
        });
    }

    pub(super) fn silence_all(&mut self, spu: &mut Spu) {
        self.release_lost_voices(spu);
        self.pending.clear();
        self.voice0_adsr2_zeroed = None;
        for note in self.active.drain(..) {
            if (note.voice as usize) < spu.voices.len() {
                spu.voices[note.voice as usize].key_off();
                spu.record_key_off(note.voice as usize);
            }
        }
    }
}

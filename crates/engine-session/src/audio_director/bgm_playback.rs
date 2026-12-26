//! BGM on the director: the duck ramp, the scene bank and the owned-VAB
//! `music_01` start, the side-band tail, and the `BgmDirector` trait the
//! scene host drives.

use super::*;

impl<S: AudioSink> AudioDirector<S> {
    /// Hand over one battle pass's store into the live level
    /// (`BattleEvent::RampAudioLevel`). It lands after the apply of the frame
    /// it was made in ([`Self::level_frame`]).
    pub fn queue_level_ramp(&mut self, ramp: legaia_engine_audio::duck::LevelRamp) {
        self.level_writes.push(ramp);
    }

    /// A field script's level store (op `4C 4D`): `share` of the configured
    /// level in `1/0x1000`, outright, or over `ticks` from the level it finds.
    pub fn script_level(&mut self, share: i32, ticks: u16) {
        use legaia_engine_audio::duck;
        let end = duck::level_for_share(share, self.duck_ref);
        self.level_script = None;
        self.duck_target = end;
        if ticks == 0 {
            self.duck_level = end;
        } else {
            self.level_script = Some((duck::ScriptRamp::new(self.duck_level, end, ticks), true));
        }
    }

    /// Install the configured audio level the duck is a percentage of and
    /// rests on (`World::audio.levels.configured_level`, a loaded save's
    /// `_DAT_8008457C`). Called per frame before [`Self::tick_duck`]; a level
    /// at rest on the old one rests on the new, so a save carrying a lower
    /// level brings the BGM down to it the way retail's next MAN load does.
    pub fn set_duck_reference(&mut self, configured_level: i32) {
        let reference = legaia_engine_audio::duck::reference_level(configured_level);
        let old = std::mem::replace(&mut self.duck_ref, reference);
        if reference != old {
            for v in [&mut self.duck_level, &mut self.duck_target] {
                if *v == old {
                    *v = reference;
                }
            }
        }
    }

    /// One vsync of the live level. `frame` is the step of the game frame
    /// this vsync opens, `None` between two: the opening vsync applies the
    /// level the frame begins with and steps a script's ramp, and any vsync
    /// takes the stores made on it.
    pub fn level_frame(&mut self, frame: Option<u8>) {
        if let Some(step) = frame {
            self.tick_duck();
            if let Some((ramp, held)) = self.level_script.as_mut() {
                // A script's install takes no step on its own frame.
                if !std::mem::take(held) {
                    let (level, done) = ramp.step(step);
                    self.duck_level = level;
                    if done {
                        self.level_script = None;
                    }
                }
            }
        }
        for ramp in std::mem::take(&mut self.level_writes) {
            use legaia_engine_audio::duck::{LevelRamp, duck_target_for_pct_of};
            let (LevelRamp::Lower { pct, .. } | LevelRamp::Raise { pct, .. }) = ramp;
            self.duck_target = duck_target_for_pct_of(self.duck_ref, pct);
            self.duck_level = ramp.store(self.duck_level, self.duck_ref);
        }
    }

    /// Apply the level a frame begins with.
    ///
    /// The order is retail's. The per-frame driver `FUN_8001698C` compares
    /// the cell `_DAT_8007B910` against the last applied level
    /// `DAT_8007B6EC` (`0x80016A1C..0x80016A38`), stores it there and hands
    /// it halved to `FUN_8002614C`, which sets every sound source's volume
    /// through `SsSeqSetVol` - and that re-volumes the notes already
    /// sounding. The action SM steps the cell later in the frame, so the BGM
    /// plays the level one frame back
    /// ([`legaia_engine_audio::duck::ducked_master_vol`] for the halving).
    ///
    /// A level resting below the reference is re-applied every frame too
    /// ([`legaia_engine_audio::duck::duck_apply`]), so a track started under
    /// a settled duck comes down on its first frame - the kernel the page's
    /// `tick_duck` calls.
    ///
    /// PORT: FUN_8001698C (the audio-level apply, `0x80016A04..0x80016A38`)
    pub fn tick_duck(&mut self) {
        use legaia_engine_audio::duck;
        let level = self.duck_level;
        let changed = level != self.duck_applied;
        self.duck_applied = level;
        if let Some(vol) = duck::duck_apply(changed, self.master_vol, level) {
            self.audio.set_sequencer_master_vol(vol);
        }
        if changed {
            self.duck_pack_music();
            // `FUN_8002614C` opens on `SsSetSerialVol(0, 0x3FFF, 0x3FFF)`: a
            // level change lifts the CD input to full under the voice.
            self.audio.with_core(|s| s.raise_cd_volume_to_full());
        }
    }

    /// One front-end frame of the audio level: apply the level the frame
    /// begins with ([`Self::tick_duck`], the frame driver's compare at the
    /// top of the frame), then take `store` as the cell's new value when the
    /// screen writes one - the title's `LaunchFade` stores the level outright
    /// rather than ramping it. The level holds there until
    /// [`Self::rest_audio_level`].
    pub fn front_end_level_frame(&mut self, store: Option<u8>) {
        self.tick_duck();
        if let Some(level) = store {
            self.store_audio_level(level);
        }
    }

    /// Store `level` in the live cell outright (no ramp pulls it back): the
    /// next [`Self::tick_duck`] applies it.
    pub fn store_audio_level(&mut self, level: u8) {
        self.duck_level = level;
        self.duck_target = level;
    }

    /// Rest the live level on the configured one, as the MAN loader does on
    /// every scene load (`_DAT_8007B910 = _DAT_8008457C` in `FUN_8003AEB0`,
    /// `0x8003B6B4`): a level the front end stored (the Load's fade to
    /// silence) does not outlive the field's entry. The next
    /// [`Self::tick_duck`] applies it. Under a held launch the level is the
    /// launch's to fade, and it rests as the hold ends
    /// ([`Self::end_launch_hold`]).
    pub fn rest_audio_level(&mut self) {
        if self.launch_holding() {
            return;
        }
        self.level_script = None;
        self.level_writes.clear();
        self.duck_target = self.duck_ref;
        self.duck_level = self.duck_ref;
    }

    /// The level last applied to the BGM (`DAT_8007B6EC`), one frame behind
    /// [`Self::duck_level`] while the duck ramps.
    pub fn duck_applied(&self) -> u8 {
        self.duck_applied
    }

    /// The live duck level in `_DAT_8007B910` units (for tests / traces).
    pub fn duck_level(&self) -> u8 {
        self.duck_level
    }

    /// The level the last ramp ends on (`duck_level` rests here).
    pub fn duck_target(&self) -> u8 {
        self.duck_target
    }

    /// The side-band bank currently staged, if any.
    pub fn side_band(&self) -> Option<SideBandBank> {
        self.tail.side_band().map(|(k, _)| k)
    }

    /// The tail borrowers' residency model (for tests / traces).
    pub fn bgm_tail(&self) -> &BgmTail<SideBandBank> {
        &self.tail
    }

    /// Replace the active VAB bank. Engines call this once per scene after
    /// resolving the scene's primary VAB entry through
    /// [`legaia_engine_scene_host::scene_host::SceneHost::scene_vab_bytes`]; the bank
    /// is uploaded into the SPU and stored here for subsequent SEQ starts.
    pub fn set_bank(&mut self, bank: VabBank) {
        // A tail borrower the new bank's samples reach is gone with it; one
        // above them stays (retail's resolver closes neither slot).
        self.bank = Some(bank);
        self.reclaim_sfx_region();
        self.observe_track();
    }

    /// Borrow the active bank - useful for tests / inspection.
    pub fn bank(&self) -> Option<&VabBank> {
        self.bank.as_ref()
    }

    /// `true` if a sequencer is attached, paused or not - the track whose
    /// samples the BGM region holds.
    pub fn is_attached(&self) -> bool {
        self.audio.sequencer_progress().is_some()
    }

    /// `true` if a sequencer is currently attached to the audio output.
    pub fn is_playing(&self) -> bool {
        self.audio.sequencer_progress().is_some() && !self.audio.sequencer_paused()
    }

    /// Split a raw `music_01` bank entry (`[chunk][pBAV VAB][pQES SEQ]`),
    /// upload the entry's **own** VAB into the SPU BGM region (capped below
    /// the resident SFX region, or across it for a bank too large for the
    /// BGM region - `legaia_engine_audio::spu_layout`), stash it as the
    /// active bank, and return the SEQ bytes. `None` when the pair is absent
    /// or the VAB header doesn't parse. Every track the field VM starts comes
    /// through here - a scene-local id plays retail's fallback track - so
    /// the track always brings its own instruments.
    fn stage_owned_vab(&mut self, entry_bytes: &[u8]) -> Option<Vec<u8>> {
        // The installer walk's split (type-0 bank, type-2 score), not a
        // magic hunt - see `chunk_install::owned_bank_offsets`.
        let split = legaia_engine_system::chunk_install::owned_bank_offsets(entry_bytes)?;
        let vab_off = split.vab;
        let report = psx_vab::parse(entry_bytes, vab_off).ok()?;
        // Both halves are validated before the SPU is touched - the page's
        // `stage_owned` keeps the same order - so a score that does not parse
        // leaves the playing track's samples where they were.
        let seq_bytes = entry_bytes.get(split.seq..)?;
        Seq::parse(seq_bytes).ok()?;
        let body = &entry_bytes[vab_off..];
        // Into the BGM region, or - for a bank that does not fit it, the
        // ending theme's - from the same base across the SFX region, as
        // retail opens VAB 10 at slot 0's base (`spu_layout`).
        let staged = self
            .audio
            .with_spu(|spu| legaia_engine_audio::spu_layout::upload_owned_bank(spu, &report, body));
        // A tail borrower the new track's samples reach is gone with them.
        self.bank = Some(staged.bank);
        self.reclaim_sfx_region();
        self.observe_track();
        Some(seq_bytes.to_vec())
    }

    fn start_inner(&mut self, bgm_id: u16, seq_bytes: &[u8]) -> Result<()> {
        // A retail score takes the slot from a pack track.
        self.release_pack_music();
        let Some(bank) = self.bank.clone() else {
            log::warn!("AudioDirector::start({bgm_id}) ignored - no VAB bank loaded for scene");
            return Ok(());
        };
        let seq = Seq::parse(seq_bytes).context("parse SEQ for BGM start")?;
        let mut sequencer = Sequencer::new(seq, bank);
        sequencer.set_master_vol(self.master_vol);
        if let Some(loop_to) = self.loop_to {
            sequencer.set_loop_to(loop_to);
        }
        // Retail BGM changes are hard cuts (or short `SsSeqSetVol` ramps), not
        // a serial cross-fade that fades the old track out to silence before
        // the new one is even installed - that swallows the incoming track's
        // intro. Swap immediately so the new track sounds from its first event,
        // with only a brief click-guard fade-in on the SPU master. If nothing
        // is playing, attach directly at full volume.
        //
        // ~2 frames at 60 Hz (44100 / 60 * 2). Long enough to avoid an onset
        // pop, far too short to hide an intro (the old fade held it silent for
        // 22050 samples = 0.5 s).
        const TRANSITION_FADE_IN_SAMPLES: u32 = 1_470;
        if self.audio.sequencer_progress().is_some() && !self.audio.sequencer_paused() {
            self.audio.swap_bgm(sequencer, TRANSITION_FADE_IN_SAMPLES);
        } else {
            self.audio.attach_sequencer(sequencer);
        }
        // Retail's start arm (op 0x35 sub-op 1, `0x801E0104`) clears the
        // pause bit alongside the track select, so a start issued while
        // paused must reopen the sequencer gate too - attaching behind a
        // closed gate leaves the new track silent until an explicit
        // resume/unhalt.
        self.audio.set_sequencer_paused(false);
        self.last_started = Some(bgm_id);
        log::info!("AudioDirector: BGM {bgm_id} started");
        Ok(())
    }
}

impl<S: AudioSink> BgmDirector for AudioDirector<S> {
    fn start(&mut self, bgm_id: u16, seq_bytes: &[u8]) {
        if self
            .hold_for_switch(|| super::scene_switch::HeldCommand::Start(bgm_id, seq_bytes.to_vec()))
        {
            return;
        }
        self.commands.push(super::AudioCommand::BgmStart(bgm_id));
        // Suppress duplicate starts for the same BGM id - the field VM's
        // op 0x35 occasionally re-emits without a state change (we'd lose
        // the playhead by re-attaching).
        if self.last_started == Some(bgm_id)
            && !self.audio.sequencer_paused()
            && self.audio.sequencer_progress().is_some()
        {
            return;
        }
        if let Err(e) = self.start_inner(bgm_id, seq_bytes) {
            log::warn!("AudioDirector::start({bgm_id}) failed: {e:#}");
        }
    }

    fn start_owned_vab(&mut self, bgm_id: u16, entry_bytes: &[u8]) {
        if self.hold_for_switch(|| {
            super::scene_switch::HeldCommand::StartOwned(bgm_id, entry_bytes.to_vec())
        }) {
            return;
        }
        self.commands
            .push(super::AudioCommand::BgmStartOwned(bgm_id));
        // Suppress a redundant re-emit of the same global track (the field VM
        // occasionally re-fires op 0x35): re-uploading the VAB + restarting
        // would drop the playhead.
        if self.last_started == Some(bgm_id)
            && !self.audio.sequencer_paused()
            && self.audio.sequencer_progress().is_some()
        {
            return;
        }
        let Some(seq) = self.stage_owned_vab(entry_bytes) else {
            log::warn!("AudioDirector::start_owned_vab({bgm_id}) - no [VAB][SEQ] pair in entry");
            return;
        };
        if let Err(e) = self.start_inner(bgm_id, &seq) {
            log::warn!("AudioDirector::start_owned_vab({bgm_id}) failed: {e:#}");
        }
    }

    /// The pause state is the output's sequencer gate and nothing else - the
    /// browser twin reads the same bit - so a writer that bypasses the
    /// director (a movie ducking the score, `legaia_engine_system::movie::movie_audio`)
    /// cannot leave a second latch disagreeing with it.
    fn pause(&mut self) {
        if self.hold_for_switch(|| super::scene_switch::HeldCommand::Pause) {
            return;
        }
        self.commands.push(super::AudioCommand::BgmPause);
        self.audio.set_sequencer_paused(true);
        self.audio.with_pcm_bus(|b| b.set_music_paused(true));
    }

    /// Sub-op `2` and a timed release's expiry: the slot's stop, which also
    /// puts the score back at its start, tempo and channels included
    /// ([`legaia_engine_audio::Sequencer::restart`]). The pause above keeps
    /// both.
    ///
    /// REF: FUN_800266E0, FUN_800641EC
    fn stop_source(&mut self) {
        if self.hold_for_switch(|| super::scene_switch::HeldCommand::StopSource) {
            return;
        }
        self.commands.push(super::AudioCommand::BgmPause);
        self.audio.stop_sequencer();
        self.audio.with_pcm_bus(|b| b.set_music_paused(true));
    }

    /// Sub-op `4`: retail's re-attach replays the slot's sequence from its
    /// first event, then the gate opens. Only the read cursor moves
    /// (`FUN_800628F0`), so a score still playing keeps its pending wait, its
    /// tempo and its notes ([`legaia_engine_audio::Sequencer::replay`]).
    ///
    /// The re-attach also re-applies the audio level: `FUN_80026478` ends on
    /// `FUN_8002657C(_DAT_8007B910 >> 1, slot)` (`0x800264F0..0x80026508`),
    /// an `SsSeqSetVol` of the halved level. So a track a timed release
    /// (sub-op `5`) faded to nothing comes back at full volume: `bylon`
    /// `P2[13]` fades the dinner score under "I will tell everyone" and
    /// replays it with `2 · 4` when the hall cheers. Kept at the faded
    /// volume, the replay ran silent to the end of the scene.
    ///
    /// REF: FUN_80026478 (the replay and the level re-apply), FUN_8002657C
    fn resume(&mut self) {
        if self.hold_for_switch(|| super::scene_switch::HeldCommand::Resume) {
            return;
        }
        self.commands.push(super::AudioCommand::BgmResume);
        self.audio.replay_sequencer();
        self.audio
            .set_sequencer_master_vol(legaia_engine_audio::duck::ducked_master_vol(
                self.master_vol,
                self.duck_level,
            ));
        self.audio.set_sequencer_paused(false);
        self.audio.with_pcm_bus(|b| {
            b.rewind_music();
            b.set_music_paused(false);
        });
    }

    /// Detach the track **and reopen the gate**, so a stop issued while
    /// paused leaves nothing closed behind it (the browser play page's `stop`
    /// does the same).
    fn stop(&mut self) {
        if self.hold_for_switch(|| super::scene_switch::HeldCommand::Stop) {
            return;
        }
        self.commands.push(super::AudioCommand::BgmStop);
        self.release_pack_music();
        self.audio.detach_sequencer();
        self.audio.set_sequencer_paused(false);
        self.last_started = None;
    }

    /// Sub-op `0xA` - the unhalt-pause swap-commit (retail `0x801E0264`).
    /// When the pause gate is still closed no start intervened, so the
    /// director is holding the track sub-op 2 paused: release it the way
    /// retail's `FUN_800266E0` + `FUN_80026520` pair detaches and closes
    /// the slot. When a start already landed (the paired sub-op 9 precedes
    /// the commit in script order), the swap is done and the occupant is
    /// the incoming track - leave it alone. Either way the pause gate is
    /// cleared unconditionally, mirroring retail clearing `_DAT_8007B750`
    /// bit 1 on every pass through the arm - without this, a start issued
    /// while paused attaches its sequencer behind a still-closed gate and
    /// the score stays silent after the cutscene.
    fn start_pack_track(
        &mut self,
        bgm_id: u16,
        clip: legaia_engine_expansion::audio::PackClip<'_>,
        fade_frames: u16,
    ) {
        self.start_pack_track_inner(bgm_id, clip, fade_frames);
    }

    fn start_owned_vab_faded(&mut self, bgm_id: u16, entry_bytes: &[u8], fade_frames: u16) {
        if self.hold_for_switch(|| {
            super::scene_switch::HeldCommand::StartOwnedFaded(
                bgm_id,
                entry_bytes.to_vec(),
                fade_frames,
            )
        }) {
            return;
        }
        self.start_owned_vab_faded_inner(bgm_id, entry_bytes, fade_frames);
    }

    /// The field init's close, as retail orders it: the score ramps to
    /// silence (`0x801D6AC0`'s decrescendo, here
    /// [`super::SCENE_SWITCH_FADE_SAMPLES`] since the engine's map read takes
    /// no time), what was sounding is cut, and only then does the next
    /// scene's bank load - its start, its side-band and its cues wait behind
    /// the fade ([`Self::fade_out_for_field_close`]).
    fn close_field_source(&mut self) {
        if self.hold_for_switch(|| super::scene_switch::HeldCommand::Stop) {
            return;
        }
        self.commands.push(super::AudioCommand::BgmStop);
        self.fade_out_for_field_close();
    }

    /// Sub-op `5`'s fade: the live audio level halved, clamped to the
    /// sequence's volume, taken off over `deadline | 1` vsyncs
    /// ([`legaia_engine_audio::Sequencer::set_decrescendo`]).
    fn timed_release_fade(&mut self, deadline: i16) {
        if self.hold_for_switch(|| super::scene_switch::HeldCommand::TimedReleaseFade(deadline)) {
            return;
        }
        let (amount, ticks) = legaia_engine_scene_host::scene_host::timed_release_fade_args(
            i32::from(self.duck_level),
            deadline,
        );
        self.audio.sequencer_decrescendo(amount, ticks);
    }

    fn decrescendo(&mut self, amount: i16, ticks: i32) {
        if self.hold_for_switch(|| super::scene_switch::HeldCommand::Decrescendo(amount, ticks)) {
            return;
        }
        self.audio.sequencer_decrescendo(amount, ticks);
    }

    fn unhalt_pause(&mut self) {
        if self.hold_for_switch(|| super::scene_switch::HeldCommand::UnhaltPause) {
            return;
        }
        self.commands.push(super::AudioCommand::BgmUnhaltPause);
        if self.audio.sequencer_paused() {
            self.audio.detach_sequencer();
            self.last_started = None;
        }
        self.audio.set_sequencer_paused(false);
    }
}

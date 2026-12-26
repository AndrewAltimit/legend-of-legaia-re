//! [`AudioSink`]: the control surface every audio output shares.
//!
//! The native [`crate::AudioOut`] (a cpal stream) and the browser's
//! [`crate::WebAudioOut`] (an `AudioWorkletNode`) both drive one
//! [`StreamResampler`] mix core from their device callback and differ only in
//! how they lock it - a `Mutex` shared with the real-time thread, or a
//! `RefCell` on the page's single thread. Everything a host asks of an output
//! (sequencer attach / swap / pause, XA streams, mute, the SPU itself) is a
//! method on the core, so it is written once here as a provided method over
//! [`AudioSink::with_core`], and a director generic over `AudioSink` runs
//! unchanged on either host.

use anyhow::Result;

use crate::spu::Spu;
use crate::{SequencerProgress, StreamResampler, XaPlayback, sequencer::Sequencer};

/// The config-file volume level (`0..=10`) whose bus gain is unity: the
/// default, which leaves the retail mix bit-identical.
pub const VOLUME_LEVEL_UNITY: u8 = 8;

/// Q1.14 bus gain for a `0..=10` volume level: linear, `level / 8`, so 0 is
/// silent, [`VOLUME_LEVEL_UNITY`] is unity (`0x4000`) and 10 is a 1.25x boost
/// (the mix saturates rather than wraps). Levels above 10 clamp to 10.
pub const fn volume_level_gain(level: u8) -> u16 {
    let level = if level > 10 { 10 } else { level } as u32;
    (level * crate::spu::BUS_GAIN_UNITY as u32 / VOLUME_LEVEL_UNITY as u32) as u16
}

/// The desktop hosts' default master volume, percent of the full mixer
/// output ([`AudioSink::set_master_volume`]): the native play window, the
/// game launcher and Legaia Explorer start here unless the user's saved setting
/// says otherwise. The full mix at 100% was far too loud through a desktop
/// output; the parity oracles never apply a master volume and stay at unity.
pub const DESKTOP_MASTER_VOLUME_DEFAULT: u8 = 25;

/// The master gain for a `0..=100` percent volume (above 100 clamps to 100,
/// the unscaled mix).
pub fn master_volume_gain(percent: u8) -> f32 {
    f32::from(percent.min(100)) / 100.0
}

/// An audio output: anything that owns a [`StreamResampler`] and feeds a
/// device from it. Implementors provide [`Self::with_core`]; every control
/// method is provided on top of it.
pub trait AudioSink {
    /// Run `f` with exclusive access to the mix core, under whatever lock the
    /// output shares with its device callback.
    fn with_core<R>(&self, f: impl FnOnce(&mut StreamResampler) -> R) -> R;

    /// Toggle monaural mode (the retail options screen's "Sound: Stereo /
    /// Monaural" row), exactly as libsnd's `SsSetMono` does: each SPU voice
    /// sounds at the larger of its two volumes on both sides
    /// ([`crate::Spu::mono`]). Nothing else changes - `SsSetMono`
    /// (`FUN_80068C5C`) only raises the flag the voice-volume paths read, so
    /// the CD input (XA voice / FMV audio) stays stereo and the voices' sum
    /// is not averaged. The full downmix is [`Self::set_downmix`].
    fn set_mono(&self, mono: bool) {
        self.with_core(|s| s.spu.mono = mono);
    }

    /// The engine-only full-mono downmix (the options file's `downmix_mono`,
    /// both hosts' settings): the finished mix, XA included, is averaged
    /// into both channels. Independent of [`Self::set_mono`]; off is the
    /// retail output. A one-channel output device is averaged either way.
    fn set_downmix(&self, on: bool) {
        self.with_core(|s| s.downmix = on);
    }

    /// Master mute gate. Every producer (sequencer, SPU voices, XA stream,
    /// fade engine) keeps ticking while muted - only the rendered frames are
    /// zeroed - so unmuting resumes in sync, mid-track.
    fn set_muted(&self, muted: bool) {
        self.with_core(|s| s.muted = muted);
    }

    /// Hold the whole output where it is (the hosts' *Pause when not
    /// focused*): silence, with the sequencer, the SPU, an XA stream and the
    /// fades all stopped, so the music waits for the game instead of playing
    /// on under a held world. Releasing resumes on the same sample.
    fn set_held(&self, held: bool) {
        self.with_core(|s| s.held = held);
    }

    /// A display frame of the game ran `ticks` sim ticks: the score keeps
    /// step with them ([`crate::score_clock`]). Called on every frame, ones
    /// that ran none included. `hold_stalls`: the mix waits when the frames
    /// stop coming; an output mixed on the game's own thread stops with it
    /// and passes `false`.
    fn follow_game(&self, ticks: u32, hold_stalls: bool) {
        let hz = crate::sequencer::vsync_hz();
        self.with_core(|s| {
            if !s.held {
                s.score_clock.frame(ticks, hz, hold_stalls);
            }
        });
    }

    /// The game stands still and its music plays on: stop following it until
    /// the next [`Self::follow_game`].
    fn let_go_of_game(&self) {
        self.with_core(|s| s.score_clock.let_go());
    }

    /// How far the score stands ahead of the game since it started, seconds.
    fn score_lead_secs(&self) -> f64 {
        self.with_core(|s| s.score_clock.lead_secs())
    }

    /// Whether the output is held ([`Self::set_held`]).
    fn is_held(&self) -> bool {
        self.with_core(|s| s.held)
    }

    /// The engine-only BGM / SFX bus volumes (the config file's `bgm_volume`
    /// / `sfx_volume`, each `0..=10`): every sequencer voice is scaled by the
    /// BGM level, every cue voice by the SFX level ([`Spu::bus_gain`] via
    /// [`volume_level_gain`]). The default level 8 is unity - the retail mix.
    /// XA streams (voice / FMV audio) ride neither bus; mute covers them.
    fn set_bus_volumes(&self, bgm_level: u8, sfx_level: u8) {
        self.with_core(|s| {
            s.spu.bus_gain = [volume_level_gain(bgm_level), volume_level_gain(sfx_level)];
        });
    }

    /// The host master volume, `0..=100` percent of the full mix: scales the
    /// finished output, XA voice / FMV audio included, after the downmix.
    /// 100 is the unscaled mix (the output's own default); the desktop hosts
    /// start at [`DESKTOP_MASTER_VOLUME_DEFAULT`].
    fn set_master_volume(&self, percent: u8) {
        let g = master_volume_gain(percent);
        self.with_core(|s| s.master_gain = g);
    }

    /// Route the CD input (the XA stream) into the reverb send - `SPUCNT`
    /// bit 2, which the Baka Fighter and Muscle Dome hub overlays raise
    /// ([`Spu::cd_reverb`]). Off is the default and the rest of the game.
    fn set_cd_reverb(&self, on: bool) {
        self.with_core(|s| s.spu.cd_reverb = on);
    }

    /// Current state of the master mute gate.
    fn is_muted(&self) -> bool {
        self.with_core(|s| s.muted)
    }

    /// Run a closure with mutable access to the SPU model - how the engine
    /// pushes voice attributes, key-on/off masks and sample uploads.
    fn with_spu<R>(&self, f: impl FnOnce(&mut Spu) -> R) -> R {
        self.with_core(|s| f(&mut s.spu))
    }

    /// Install a streaming XA-ADPCM voice, replacing any active stream
    /// without crossfading. The device callback mixes it
    /// into the SPU output at 44.1 kHz; a one-shot stream detaches when its
    /// cursor runs off the end (`looping = true` for BGM).
    ///
    /// `gain` is Q1.14 like SPU voice volumes - `0x4000` is unity.
    fn play_xa(
        &self,
        pcm: Vec<i16>,
        sample_rate: u32,
        channels: psx_xa::Channels,
        looping: bool,
        gain: u16,
    ) {
        self.with_core(|s| {
            s.xa_awaited = None;
            s.xa = Some(XaPlayback {
                pcm,
                sample_rate,
                channels,
                looping,
                gain,
                cursor: 0.0,
                start_delay: 0,
                rate_conv: Default::default(),
            });
        });
    }

    /// Install an arts-voice battle shout with the retail CD/XA scheduling
    /// contract rather than the FMV one-shot one.
    ///
    /// * **Response-presentation delay.** `start_delay_frames` (44.1 kHz SPU
    ///   samples) holds the shout silent before its first audible sample,
    ///   the CD controller's seek/read-to-first-sector latency, so a shout
    ///   requested on the animation-start frame trails the animation.
    /// * **One drive.** A clip requested while another is sounding replaces
    ///   it, as the retail starter re-arms the drive for the new clip.
    fn play_xa_shout(
        &self,
        pcm: Vec<i16>,
        sample_rate: u32,
        channels: psx_xa::Channels,
        gain: u16,
        start_delay_frames: u32,
    ) {
        let shout = XaPlayback {
            pcm,
            sample_rate,
            channels,
            looping: false,
            gain,
            cursor: 0.0,
            start_delay: start_delay_frames,
            rate_conv: Default::default(),
        };
        self.with_core(|s| crate::stage_xa_shout(s, shout));
    }

    /// [`Self::play_xa_shout`] for a clip whose sound is still being read: the
    /// sounding clip stops now, as the starter's seek stops it, and the new
    /// one's clock runs from here until [`Self::land_awaited_xa`] brings it.
    fn await_xa_shout(&self, gain: u16, start_delay_frames: u32) {
        self.with_core(|s| {
            s.xa = None;
            s.xa_awaited = Some(crate::AwaitedXa {
                gain,
                start_delay: start_delay_frames,
                late: 0,
            });
        });
    }

    /// Bring the clip [`Self::await_xa_shout`] is waiting for: it plays from
    /// where it would stand had it been there at the request. `false`, and
    /// nothing plays, when the wait was stopped or another clip took the drive.
    fn land_awaited_xa(&self, pcm: Vec<i16>, sample_rate: u32, channels: psx_xa::Channels) -> bool {
        self.with_core(|s| {
            let Some(w) = s.xa_awaited.take() else {
                return false;
            };
            let mut clip = XaPlayback {
                pcm,
                sample_rate,
                channels,
                looping: false,
                gain: w.gain,
                cursor: 0.0,
                start_delay: w.start_delay,
                rate_conv: Default::default(),
            };
            for _ in 0..w.late {
                if clip.is_done() {
                    break;
                }
                clip.tick_for_spu();
            }
            s.xa = Some(clip);
            true
        })
    }

    /// Decode a buffer of raw XA-ADPCM sound-group bytes (128-byte aligned)
    /// through [`psx_xa::StreamingDecoder`] and stage the PCM as an XA
    /// stream ([`Self::play_xa`]).
    fn play_xa_streaming(
        &self,
        raw_bytes: &[u8],
        sample_rate: u32,
        channels: psx_xa::Channels,
        looping: bool,
        gain: u16,
    ) -> Result<()> {
        let mut decoder = psx_xa::StreamingDecoder::new(psx_xa::DecodeOptions {
            channels,
            sample_rate,
            bits: psx_xa::BitsPerSample::Four,
        });
        let mut pcm = Vec::with_capacity(raw_bytes.len() / 128 * 224);
        decoder.feed(raw_bytes, &mut pcm)?;
        // Trailing partial group bytes are dropped; XA is whole-group aligned.
        self.play_xa(pcm, sample_rate, channels, looping, gain);
        Ok(())
    }

    /// Detach the active XA stream.
    fn stop_xa(&self) {
        self.with_core(|s| {
            s.xa = None;
            s.xa_awaited = None;
        });
    }

    /// Set the active XA stream's gain (the scale [`Self::play_xa`] takes),
    /// for a caller fading a line out. No-op with no stream.
    fn set_xa_gain(&self, gain: u16) {
        self.with_core(|s| {
            if let Some(x) = s.xa.as_mut() {
                x.gain = gain;
            }
        });
    }

    /// `true` while an XA stream is attached and not yet exhausted.
    fn xa_active(&self) -> bool {
        self.with_core(|s| s.xa.as_ref().is_some_and(|x| !x.is_done()))
    }

    /// Playback position of the active XA stream in seconds (`None` with no
    /// stream). The cursor advances inside the device callback at the
    /// device's true rate, so this is a hardware-paced clock a video player
    /// can lock its frame advance to; it pins at the stream duration once a
    /// one-shot runs off the end.
    fn xa_cursor_secs(&self) -> Option<f64> {
        self.with_core(|s| {
            s.xa.as_ref().map(|x| {
                if x.sample_rate == 0 {
                    0.0
                } else {
                    x.cursor / x.sample_rate as f64
                }
            })
        })
    }

    /// Install a sequencer immediately, ticked once per SPU sample. The prior
    /// sequencer's notes are silenced (use [`Self::crossfade_to`] for a
    /// smooth transition).
    fn attach_sequencer(&self, seq: Sequencer) {
        self.with_core(|s| s.attach_sequencer(seq));
    }

    /// Close a score its field-init ramp has already brought to silence,
    /// every voice reset with it and the reverb left to ring out. See
    /// `StreamResampler::close_ramped_down`.
    fn close_ramped_down(&self) {
        self.with_core(|s| s.close_ramped_down());
    }

    /// Detach the active sequencer (if any), closed (`Sequencer::close`: its
    /// notes keyed off, its voices silenced), and cancel any in-progress
    /// crossfade.
    fn detach_sequencer(&self) {
        self.with_core(|s| s.detach_sequencer());
    }

    /// Gate the sequencer tick without detaching it. `true` stops the clock
    /// and keys off its notes, as retail's paused-slot service does
    /// (`FUN_800638D8`); `false` resumes from the playhead.
    fn set_sequencer_paused(&self, paused: bool) {
        self.with_core(|s| s.set_sequencer_paused(paused));
    }

    /// Stop the attached sequencer without detaching it: its notes cut, its
    /// record back at the score's start (tempo and channels included) and the
    /// gate closed. Op-`0x35` sub-op `2` and a timed release's expiry
    /// (`FUN_800266E0` -> `FUN_80064370` -> `FUN_800641EC`).
    fn stop_sequencer(&self) {
        self.with_core(|s| s.stop_sequencer());
    }

    /// Put the attached sequencer's read position back on its first event
    /// (no-op with none), leaving its clock, tempo, channels and notes alone.
    /// Op-`0x35` sub-op `4` (`FUN_80026478` -> `FUN_80062880(id, 1, 1)` ->
    /// `FUN_800628F0`); a director's resume calls it before it opens the gate.
    fn replay_sequencer(&self) {
        self.with_core(|s| s.replay_sequencer());
    }

    /// Whether the sequencer gate is closed ([`Self::set_sequencer_paused`]).
    /// Every BGM director keys its pause state on this one bit, so a movie
    /// that ducks the score and the op-`0x35` pause arms share one latch.
    fn sequencer_paused(&self) -> bool {
        self.with_core(|s| s.sequencer_paused)
    }

    /// Set the attached sequencer's master volume (`SsSeqSetVol`-shaped,
    /// `0..=127`) in place, without restarting it. The battle audio duck
    /// rides this: retail ramps `_DAT_8007B910` and re-applies it through
    /// `FUN_800267A8` -> `FUN_80062004` each frame. A pending cross-fade
    /// target inherits it when it installs.
    fn set_sequencer_master_vol(&self, vol: u8) {
        self.with_core(|s| {
            if let Some(seq) = s.sequencer.as_mut() {
                seq.set_master_vol(vol);
            }
            if let Some(seq) = s.pending_seq.as_mut() {
                seq.set_master_vol(vol);
            }
        });
    }

    /// Arm a decrescendo on the attached sequencer: `amount` units of
    /// sequence volume over `ticks` vsyncs ([`Sequencer::set_decrescendo`]).
    /// No-op with none attached.
    fn sequencer_decrescendo(&self, amount: i16, ticks: i32) {
        self.with_core(|s| {
            if let Some(seq) = s.sequencer.as_mut() {
                seq.set_decrescendo(amount, ticks);
            }
        });
    }

    /// Stage a volume write on `mask`'s voices into the score's next flush: a
    /// positional emitter's per-tick level reaches the SPU through the same
    /// flush that keys the score (`FUN_800657D0` raises the voice's flag), so
    /// the score's key-ons in that flush wait for those voices too
    /// ([`Sequencer::stage_external_voices`]).
    fn stage_bgm_volume_writes(&self, mask: u32) {
        self.with_core(|s| {
            if let Some(seq) = s.sequencer.as_mut() {
                seq.stage_external_voices(mask);
            }
        });
    }

    /// Cross-fade from the current sequencer to `new_seq` over
    /// `fade_samples` SPU-rate (44.1 kHz) samples: the old one fades out,
    /// then `new_seq` swaps in and fades up. With no sequencer playing, or
    /// `fade_samples = 0`, `new_seq` installs immediately at full volume.
    fn crossfade_to(&self, new_seq: Sequencer, fade_samples: u32) {
        self.with_core(|s| s.crossfade_to(new_seq, fade_samples));
    }

    /// Swap the active sequencer for `new_seq` **immediately**, faithful to
    /// retail's hard-cut BGM changes: the outgoing track is closed (its notes
    /// keyed off and its voices put to silence, release tails included, as
    /// retail's source close does) and `new_seq` sounds from its
    /// first event on the next SPU sample - unlike [`Self::crossfade_to`],
    /// whose serial fade holds the incoming intro silent.
    ///
    /// `fade_in_samples` is a short click-guard ramp (a couple of frames at
    /// most) that only rises; `0` is a true hard cut.
    fn swap_bgm(&self, new_seq: Sequencer, fade_in_samples: u32) {
        self.with_core(|s| s.swap_bgm(new_seq, fade_in_samples));
    }

    /// Fade the SPU master to silence over `fade_samples`, then detach the
    /// sequencer and bring the master back to full - a track leaving with
    /// nothing in its place (an expansion pack's music zone handing over to
    /// a pack track). At once with `0` or no sequencer.
    fn fade_out_sequencer(&self, fade_samples: u32) {
        self.with_core(|s| s.fade_out_sequencer(fade_samples));
    }

    /// Fade the SPU and the CD input to silence over `fade_samples`, then cut
    /// what was sounding when the fade began - score, voices, reverb tail,
    /// CD-XA stream - and bring the master back to full. A scene switch the
    /// engine loads instantly runs this before the next scene's bank is
    /// uploaded, so no note of the old scene releases over the new bank's
    /// samples. At once with `0` or nothing sounding. Any attach, swap,
    /// detach or cross-fade issued meanwhile ends the fade first.
    fn fade_to_silence(&self, fade_samples: u32) {
        self.with_core(|s| s.fade_to_silence(fade_samples));
    }

    /// Whether a [`Self::fade_to_silence`] is still ramping.
    fn silence_pending(&self) -> bool {
        self.with_core(|s| s.switch_fade.is_some())
    }

    /// End a [`Self::fade_to_silence`] now, wherever its ramp stands.
    fn finish_silence(&self) {
        self.with_core(|s| s.finish_silence());
    }

    /// Run `f` on the PCM bus ([`crate::pcm_bus`]): an expansion pack's own
    /// music, sounds and ambient loops.
    fn with_pcm_bus<R>(&self, f: impl FnOnce(&mut crate::PcmBus) -> R) -> R {
        self.with_core(|s| f(&mut s.pcm))
    }

    /// Snapshot of the attached sequencer's progress, `None` with none
    /// attached. A duplicate-start guard keys on this: a re-emitted start for
    /// the track already sounding keeps its playhead, but the same id after
    /// the track was detached must restart it.
    fn sequencer_progress(&self) -> Option<SequencerProgress> {
        self.with_core(|s| s.sequencer_progress())
    }
}

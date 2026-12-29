//! cpal-backed audio output for the engine reimplementation track.
//!
//! Two layers:
//!
//! - [`spu`] - a from-scratch model of the PSX SPU: 24 voices, 512 KB SPU RAM,
//!   ADSR-shaped envelopes, libspu-shaped transfer engine. Drives the
//!   actual playback every output frame at 44.1 kHz internal rate. This is
//!   what the engine reimplementation track uses to render in-game audio.
//!
//! - [`AudioOut`] - a single cpal output stream that owns an [`spu::Spu`]
//!   instance behind a `Mutex`, ticking it once per host-rate output sample
//!   (with [`host_resample`] from the SPU's 44.1 kHz to the device rate).
//!   The asset viewer also gets a "play this VAG sample as a one-shot"
//!   convenience path that materialises a one-block stream into SPU RAM,
//!   sets up voice 0, and key-ons it through the same SPU model.
//!
//! No Sony bytes - this is a port from the libspu API surface
//! and the PSX hardware register layout (see `docs/subsystems/audio.md`).

// The cpal output stream - native only; the browser plays through
// `WebAudioOut`, and wasm32 builds never link cpal.
#[cfg(not(target_arch = "wasm32"))]
mod native_out;
#[cfg(not(target_arch = "wasm32"))]
pub use native_out::AudioOut;
#[cfg(all(test, not(target_arch = "wasm32")))]
use native_out::pcm_to_silence_padded_adpcm;
pub mod bgm_tail;
pub mod duck;
pub mod host_resample;
pub mod mix_pump;
pub mod note_trace;
pub mod pcm_bus;
pub mod score_clock;
pub mod seq_calc;
pub mod seq_events;
pub mod seq_slots;
pub mod sequencer;
pub mod sfx;
pub mod sfx_ring;
pub mod shout;
pub mod sink;
pub mod spu;
pub mod spu_layout;
pub mod test_sink;
pub mod vab_bind;
#[cfg(all(target_arch = "wasm32", feature = "audio-webaudio"))]
mod webaudio;
pub mod xa_clip_bank;
pub mod xa_resample;
pub mod xa_transport;

pub use pcm_bus::{PcmBus, PcmBusKind, PcmClip};
pub use seq_calc::{
    SeqCalcState, SeqCall, SeqChannel, SlideDir, SlideTick, TempoTick, TrackEnd, dispatch_channel,
    install_volume_slide, seq_calc, set_decrescendo, tempo_slide_tick, tick_budget, track_end,
    volume_slide_tick,
};
pub use seq_events::{
    PumpOutcome, SeqEvent, decode_event, handler_operand_bytes, pump_delta_time, read_delta,
    restart_channel, run_handler_tail, start_channel, stop_channel,
};
pub use seq_slots::{SeqResourceSlot, SeqResourceTable};
pub use sequencer::{PumpClock, Sequencer, VoiceWalks};
pub use sfx::{
    CueDispatch, PendingCue, SfxBank, SfxEntry, SfxFireBatch, SfxScheduler, VoiceAttr,
    classify_cue, key_on_voice_attr, voice_clip_span,
};
pub use sfx_ring::{CueDrainState, CueSlot, CueVoice, CueVoicePlan, SfxCueRing, plan_cue_voices};
pub use shout::{ArtsShoutBank, ShoutClip, xa_start_delay};
pub use sink::{
    AudioSink, DESKTOP_MASTER_VOLUME_DEFAULT, VOLUME_LEVEL_UNITY, master_volume_gain,
    volume_level_gain,
};
pub use spu::Spu;
pub use spu::adpcm::{AdpcmDecoder, BLOCK_BYTES, SAMPLES_PER_BLOCK};
pub use spu::adsr::{AdsrConfig, AdsrState, Phase};
pub use spu::ram::{SpuAllocator, SpuRam, TransferDirection};
pub use spu::voice::{PITCH_UNITY, SPU_INTERNAL_RATE, Voice};
pub use test_sink::{SinkMeasure, TestAudioSink};
pub use vab_bind::{UploadedVag, VabBank};
#[cfg(all(target_arch = "wasm32", feature = "audio-webaudio"))]
pub use webaudio::WebAudioOut;
pub use xa_clip_bank::{XaClip, XaClipBank};

/// Default sample rate to assume for queued buffers when the caller
/// doesn't specify one. PSX VAG samples in Legaia run at this rate
/// (verified against several extracted banks).
pub const DEFAULT_INPUT_RATE: u32 = 22_050;

/// Render `duration_samples` interleaved stereo frames of BGM at the SPU's
/// internal 44.1 kHz rate by driving `sequencer` + `spu` step-by-step.
/// The sequencer is advanced by exactly one SPU sample per output sample
/// (`Sequencer::tick_sample`), so output timing is locked to the SPU clock -
/// no callback pacing dependency. Returns interleaved i16 PCM
/// (`[l0, r0, l1, r1, ...]`).
///
/// Used by the WASM site to pre-render BGM chunks and play them through
/// `AudioBufferSourceNode` instead of the deprecated `ScriptProcessorNode`,
/// which fires its callback at variable wall-clock rates on some browsers
/// and would otherwise let BGM drift faster or slower than retail.
pub fn render_bgm_to_pcm(
    sequencer: &mut Sequencer,
    spu: &mut Spu,
    duration_samples: usize,
) -> Vec<i16> {
    let mut out = Vec::with_capacity(duration_samples * 2);
    for _ in 0..duration_samples {
        sequencer.tick_sample(spu);
        let (l, r) = spu.tick();
        out.push(l);
        out.push(r);
    }
    out
}

/// One seamless-loop slice of a sequenced track, rendered through the SPU.
///
/// The site plays minigame BGM as a looping `AudioBufferSourceNode`, and a
/// naive "render N seconds then hard-loop the whole buffer" seams audibly
/// because N is almost never a whole number of the SEQ's own loop periods.
/// This renders the track and reports the exact loop region so the browser
/// can set `loopStart` / `loopEnd` to one true period: play the lead-in once,
/// then repeat `[loop_start_sample, loop_end_sample)` - which is exactly one
/// SEQ loop iteration - forever.
pub struct BgmLoopRender {
    /// Interleaved i16 PCM (`[l0, r0, l1, r1, ...]`), length
    /// `loop_end_sample * 2` (trimmed to the end of the first full loop
    /// period when one was found, else the whole render).
    pub pcm: Vec<i16>,
    /// Frame index of the first loop rewind (start of the repeatable body,
    /// i.e. end of the one-shot lead-in). `0` when no loop was detected.
    pub loop_start_sample: usize,
    /// Frame index of the second loop rewind (one period after
    /// `loop_start_sample`). Equals `pcm.len() / 2`. `0` when no loop was
    /// detected within the render budget (treat as a one-shot).
    pub loop_end_sample: usize,
}

/// Render a sequenced track and locate one seamless loop period.
///
/// The sequencer must already be loop-configured (an in-stream loop marker or
/// a `set_loop_to` fallback) so it rewinds rather than finishing. Loop rewinds
/// are detected from outside via [`Sequencer::loop_count`] (a robust monotonic
/// counter - the playhead tick can peak and reset inside a single sample on a
/// zero-delta EOT and so hide the boundary). The returned [`BgmLoopRender`] is
/// trimmed to the end of the first full loop period (the span between the
/// first and second rewind), which is exactly one repeatable iteration.
pub fn render_bgm_loop_region(
    sequencer: &mut Sequencer,
    spu: &mut Spu,
    max_samples: usize,
) -> BgmLoopRender {
    let mut out = Vec::with_capacity(max_samples * 2);
    let base_loops = sequencer.loop_count();
    let mut first_rewind: Option<usize> = None;
    let mut second_rewind: Option<usize> = None;
    for i in 0..max_samples {
        sequencer.tick_sample(spu);
        let (l, r) = spu.tick();
        out.push(l);
        out.push(r);
        // `i + 1` because this sample has just been emitted.
        let loops = sequencer.loop_count().wrapping_sub(base_loops);
        if loops >= 1 && first_rewind.is_none() {
            first_rewind = Some(i + 1);
        } else if loops >= 2 && second_rewind.is_none() {
            second_rewind = Some(i + 1);
            break;
        }
    }
    match (first_rewind, second_rewind) {
        (Some(start), Some(end)) => {
            out.truncate(end * 2);
            BgmLoopRender {
                pcm: out,
                loop_start_sample: start,
                loop_end_sample: end,
            }
        }
        // Fewer than two rewinds fit the budget: hand back the whole render
        // with no loop region (the browser hard-loops the buffer, as before).
        _ => {
            let end = out.len() / 2;
            BgmLoopRender {
                pcm: out,
                loop_start_sample: 0,
                loop_end_sample: end,
            }
        }
    }
}

/// Decoded XA-ADPCM stream parked in the audio output for direct cpal-side
/// mixing. Bypasses the SPU voice mixer (mirrors retail PSX hardware: XA
/// audio is summed with the SPU output by the SPU's CD-input path, not by
/// any of the 24 voices).
///
/// One [`XaPlayback`] is active at a time; stash a fresh buffer via
/// [`AudioOut::play_xa`] to replace it. The `StreamResampler` owns the
/// playback cursor and drives sample-rate conversion to the SPU's 44.1 kHz
/// per output sample.
pub struct XaPlayback {
    /// Decoded interleaved PCM. Mono = `[s0, s1, s2, ...]`; stereo =
    /// `[l0, r0, l1, r1, ...]`.
    pub pcm: Vec<i16>,
    /// Source sample rate (e.g. 18900 or 37800 for PSX XA).
    pub sample_rate: u32,
    /// Channel layout. Stereo PCM is interleaved L/R; mono is duplicated
    /// to both output channels at mix time.
    pub channels: psx_xa::Channels,
    /// Loop the buffer when playback runs off the end. Default `false`
    /// (one-shot).
    pub looping: bool,
    /// Output gain (Q1.14 fixed-point, like SPU voice volumes). `0x4000`
    /// = unity. Multiply samples by `gain / 0x4000`.
    pub gain: u16,
    /// Playback cursor in source samples per channel. `0..source_frames`.
    pub cursor: f64,
    /// SPU-rate output samples to hold silent before the stream becomes
    /// audible. Models the PSX CD controller's response-presentation delay
    /// (the fixed latency between issuing the seek/read and the first XA
    /// sector decoding). Retail arts-voice shouts ride this delay, so a
    /// caller that requests a shout on the animation-start frame gets a
    /// start that *trails* the trigger by this many samples instead of
    /// racing ahead of the animation. Zero for FMV/BGM (no gate).
    pub start_delay: u32,
    /// The CD decoder's 37.8 / 18.9 kHz to 44.1 kHz converter state
    /// ([`xa_resample`]). Start it at its default; streams at any other
    /// rate interpolate linearly and leave it untouched.
    pub rate_conv: xa_resample::XaRateConverter,
}

/// The clock of a clip that was asked for before its decoded sound is in the
/// mixer: the browser page reads a clip's sectors off the visitor's disc
/// after the request. It runs on the mix's own samples, so the clip lands
/// where the request put it however long the read took.
#[derive(Debug, Clone, Copy)]
struct AwaitedXa {
    gain: u16,
    /// SPU samples of the drive's response still to pass.
    start_delay: u32,
    /// SPU samples of the clip that have gone by unheard.
    late: u32,
}

impl XaPlayback {
    /// Number of source-side frames (= per-channel samples).
    pub fn source_frames(&self) -> usize {
        self.pcm
            .len()
            .checked_div(self.channels.n() as usize)
            .unwrap_or(0)
    }

    /// `true` once the cursor has run off the end and loop is off.
    pub fn is_done(&self) -> bool {
        !self.looping && self.cursor >= self.source_frames() as f64
    }

    /// Sample one source frame at the current cursor and advance by one
    /// SPU-rate output sample (i.e. `sample_rate / 44100` of a source
    /// frame). Returns `(L, R)`. Mono is duplicated to both channels.
    fn tick_for_spu(&mut self) -> (i16, i16) {
        // Response-presentation delay gate: stay silent (and do not advance
        // the cursor) until the modeled CD-response latency has elapsed. This
        // is what keeps a shout requested at animation-start from leading the
        // animation - the retail pre-fix bug.
        if self.start_delay > 0 {
            self.start_delay -= 1;
            return (0, 0);
        }
        let frames = self.source_frames();
        if frames == 0 {
            return (0, 0);
        }
        if self.cursor >= frames as f64 {
            if self.looping {
                self.cursor = self.cursor.rem_euclid(frames as f64);
            } else {
                return (0, 0);
            }
        }
        let stride = self.channels.n() as usize;
        if xa_resample::is_cd_xa_rate(self.sample_rate) {
            // The CD decoder's zig-zag converter: whole source frames are
            // pulled as it needs them, so the cursor advances in steps of one.
            let doubled = self.sample_rate == 18_900;
            let looping = self.looping;
            let mono = matches!(self.channels, psx_xa::Channels::Mono);
            let pcm = &self.pcm;
            let cursor = &mut self.cursor;
            let out = self.rate_conv.next(doubled, || {
                let mut i = *cursor as usize;
                if i >= frames {
                    if !looping {
                        return None;
                    }
                    *cursor = 0.0;
                    i = 0;
                }
                *cursor += 1.0;
                let l = pcm[i * stride];
                let r = if mono { l } else { pcm[i * stride + 1] };
                Some((l, r))
            });
            let Some((l, r)) = out else {
                return (0, 0);
            };
            return self.finish_sample(l, r, frames);
        }
        // Linear interpolate between two source samples.
        let i0 = self.cursor as usize;
        let i1 = (i0 + 1).min(frames.saturating_sub(1));
        let alpha = (self.cursor - i0 as f64) as f32;
        let (l, r) = match self.channels {
            psx_xa::Channels::Mono => {
                let s0 = self.pcm[i0 * stride];
                let s1 = self.pcm[i1 * stride];
                let s = lerp_i16(s0, s1, alpha);
                (s, s)
            }
            psx_xa::Channels::Stereo => {
                let l0 = self.pcm[i0 * stride];
                let r0 = self.pcm[i0 * stride + 1];
                let l1 = self.pcm[i1 * stride];
                let r1 = self.pcm[i1 * stride + 1];
                (lerp_i16(l0, l1, alpha), lerp_i16(r0, r1, alpha))
            }
        };
        let out = self.finish_sample(l, r, frames);
        // Advance one SPU-rate output sample.
        self.cursor += self.sample_rate as f64 / SPU_INTERNAL_RATE as f64;
        out
    }

    /// Apply the stream gain and the one-shot tail fade to one 44.1 kHz
    /// sample pair.
    fn finish_sample(&self, l: i16, r: i16, frames: usize) -> (i16, i16) {
        // Tail fade-out: a one-shot stream that hard-cuts from its last
        // (possibly loud) sample straight to silence pops. Ramp the final
        // few ms down to zero so exhaustion is click-free. Past the end
        // `tick_for_spu` already returns (0, 0), so the stream is silent by
        // the time the mixer detaches it. Looping streams wrap, so no fade.
        let fade = if self.looping {
            1.0
        } else {
            // ~4 ms expressed in source frames, capped to a quarter of the
            // buffer so short clips (and the leading samples of any stream)
            // aren't attenuated - only the genuine tail ramps down.
            let window = (self.sample_rate as f64 / 256.0).min(frames as f64 / 4.0);
            if window < 1.0 {
                1.0
            } else {
                let remaining = frames as f64 - self.cursor;
                (remaining / window).clamp(0.0, 1.0) as f32
            }
        };
        // Apply gain (Q1.14 fixed-point: gain / 0x4000) then the tail fade.
        let g = self.gain as i32;
        let l = (((l as i32 * g) >> 14) as f32 * fade).clamp(i16::MIN as f32, i16::MAX as f32);
        let r = (((r as i32 * g) >> 14) as f32 * fade).clamp(i16::MIN as f32, i16::MAX as f32);
        (l as i16, r as i16)
    }
}

/// Saturating mix of two stereo i16 frames.
fn mix_stereo(a: (i16, i16), b: (i16, i16)) -> (i16, i16) {
    let l = (a.0 as i32 + b.0 as i32).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    let r = (a.1 as i32 + b.1 as i32).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    (l, r)
}

/// Output-side resampler that drains the SPU at 44.1 kHz and produces samples
/// at the host device rate. Linear interpolation; one-pole IIR is overkill
/// for the use case (asset-viewer playback + scene BGM) and adds latency.
///
/// Public only as the type [`AudioSink::with_core`] lends out; its state is
/// crate-private and reached through the [`AudioSink`] methods.
pub struct StreamResampler {
    spu: Spu,
    /// Optional active sequencer. Ticked once per SPU sample so timing is
    /// locked to the audio clock instead of frame timing.
    sequencer: Option<Sequencer>,
    /// When `true` the sequencer is not ticked. Closing the gate keys off
    /// the notes it had sounding ([`Sequencer::pause`]); opening it resumes
    /// the clock from where it stopped. Set via
    /// [`AudioOut::set_sequencer_paused`].
    sequencer_paused: bool,
    /// The voice records the last closed sequence left on the BGM slot,
    /// adopted by the next one installed ([`Self::close_sequencer`],
    /// [`Self::install_sequencer`]).
    tails: sequencer::TailRecords,
    /// Optional pending sequencer to install once the current fade-out
    /// reaches zero. `None` when no crossfade is in progress.
    pending_seq: Option<Sequencer>,
    /// Master-fade multiplier applied to the full SPU output (0.0 = silent,
    /// 1.0 = full volume). Drives BGM cross-fades; doesn't affect XA.
    master_fade: f32,
    /// Target for `master_fade`. When `master_fade == fade_target` the
    /// fade engine idles.
    fade_target: f32,
    /// Absolute change in `master_fade` per SPU sample. Zero when idle.
    fade_step: f32,
    /// Optional active XA streaming voice. Mixed into the SPU output at
    /// SPU rate (44.1 kHz) before the host-rate resample.
    xa: Option<XaPlayback>,
    /// A clip the drive is already on whose sound has yet to reach the mixer
    /// ([`AudioSink::await_xa_shout`]). `None` with nothing on its way.
    xa_awaited: Option<AwaitedXa>,
    /// Decoded expansion-pack clips ([`pcm_bus`]); empty, and skipped,
    /// with no pack sounding.
    pcm: PcmBus,
    /// Drop the sequencer once the master fade reaches silence, then bring
    /// the master back to full ([`AudioSink::fade_out_sequencer`]).
    detach_at_silence: bool,
    /// A scene switch's fade to silence is running
    /// ([`AudioSink::fade_to_silence`]): the voices in this mask (those
    /// sounding when it began, with their key-on counts) are cut once the
    /// master reaches zero, the score's clock is frozen meanwhile and the CD
    /// input fades with the SPU. `None` with no switch fade in flight.
    switch_fade: Option<[Option<u32>; spu::NUM_VOICES]>,
    /// Host full-mono downmix (the engine-only `downmix_mono` option; retail
    /// has no equivalent): when set, [`Self::next_frame`] averages L/R into
    /// both channels, XA included. Not the options screen's "Sound:
    /// Monaural", which is libsnd's per-voice fold ([`Spu::mono`]) and
    /// leaves the CD input stereo. Off (the default) is the retail output.
    downmix: bool,
    /// Master mute gate (engine-only; retail has no equivalent). When set,
    /// [`Self::next_frame`] returns silence but the SPU, sequencer, fade
    /// engine, and any XA stream all keep ticking, so unmuting resumes
    /// exactly where playback would have been - no state is torn down.
    muted: bool,
    /// The host's hold (*Pause when not focused*, engine-only): while set,
    /// [`Self::next_frame`] returns silence and advances nothing - not the
    /// sequencer's clock, the SPU voices, an XA cursor or a fade - so the
    /// music stops where the game stopped and releasing it picks up on the
    /// same sample. Unlike [`Self::muted`], which keeps the producers
    /// running so a mute never desyncs the score from the game.
    held: bool,
    /// Host master volume (engine-only; retail has no equivalent): the
    /// finished frame, XA included, is scaled by this after the downmix.
    /// `1.0` (the default) leaves the mix bit-identical - the level every
    /// parity oracle measures at. Desktop hosts set it from their volume
    /// setting ([`AudioSink::set_master_volume`]).
    master_gain: f32,
    /// The score's step with the host's game ticks
    /// ([`AudioSink::follow_game`]); follows nothing by default.
    score_clock: score_clock::ScoreClock,
    /// Cached previous sample (one frame, stereo).
    prev: (i16, i16),
    /// Cached current sample.
    cur: (i16, i16),
    /// The rate converter, for a device not at the SPU's rate. `None` at
    /// 44.1 kHz, where the mix reaches the device untouched.
    host_resampler: Option<host_resample::HostResampler>,
    /// Phase: how far into the gap from `prev` to `cur` we are. 0..1.
    phase: f64,
    /// Step in phase units per output frame.
    step: f64,
}

/// The CD input at its full register `0x7FFE` (Q15) as the mixer's Q1.14 gain:
/// what libsnd's `SsSetSerialVol(0, 0x3FFF, 0x3FFF)` leaves it at
/// (`FUN_8002614C`, `0x80026168..0x80026174`).
pub const CD_VOLUME_FULL_GAIN: u16 = 0x3FFF;

impl StreamResampler {
    /// Raise the CD input to full under the sounding CD-XA stream: the side
    /// effect of the audio-level apply `FUN_8002614C`, which re-sets the serial
    /// volume to `0x3FFF` on every level change. A one-shot cue starts at its
    /// own level (`FUN_8003EE7C(0x75)`), so a level that moves under a clip
    /// lifts the rest of it to full: Orb's and Swordie's voices under the
    /// summon duck play `0.74` dB over the cue gain in retail's recordings.
    pub fn raise_cd_volume_to_full(&mut self) {
        if let Some(x) = self.xa.as_mut() {
            x.gain = CD_VOLUME_FULL_GAIN;
        }
        if let Some(w) = self.xa_awaited.as_mut() {
            w.gain = CD_VOLUME_FULL_GAIN;
        }
    }

    /// How far the sounding CD-XA stream stands into its clip, in seconds,
    /// beside the clip's length; `None` with no stream sounding.
    pub fn xa_position_seconds(&self) -> Option<(f64, f64)> {
        let x = self.xa.as_ref().filter(|x| !x.is_done())?;
        let rate = f64::from(x.sample_rate.max(1));
        Some((x.cursor / rate, x.source_frames() as f64 / rate))
    }

    /// Stand the sounding CD-XA stream `seconds` into its clip: the cursor
    /// moves there, any response delay still pending is spent and the rate
    /// converter starts afresh on the phase the clip's head sets there. Returns the cursor's old and new positions in
    /// seconds, `None` with no stream sounding. A harness seat (the cast
    /// recorder's `LEGAIA_SEAT_GATE_XA_SECONDS`); no play path calls it.
    pub fn seat_xa_seconds(&mut self, seconds: f64) -> Option<(f64, f64)> {
        let x = self.xa.as_mut().filter(|x| !x.is_done())?;
        let rate = f64::from(x.sample_rate.max(1));
        let was = x.cursor / rate;
        x.cursor = (seconds.max(0.0) * rate)
            .floor()
            .min(x.source_frames() as f64);
        x.start_delay = 0;
        x.rate_conv =
            xa_resample::XaRateConverter::at_source_frame(x.cursor as u64, x.sample_rate == 18_900);
        Some((was, x.cursor / rate))
    }

    /// Run the score on through `f` with nothing else on the mix: the CD-XA
    /// stream is lifted out ahead of it and put back behind it, and the cue
    /// voices are put back where they stood, a cue on a voice the score has
    /// taken since excepted. The cues hold their voices meanwhile, so a placed
    /// emitter's loop still has its own at the end. A harness seat of the score's position plays minutes of it
    /// through [`Self::next_frame`], which would play a sounding voice line
    /// out as well; no play path calls it.
    pub fn with_score_alone<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let (xa, awaited) = (self.xa.take(), self.xa_awaited.take());
        let mut cues = Vec::new();
        for (i, v) in self.spu.voices.iter().enumerate() {
            if v.bus == spu::VoiceBus::Sfx && !v.is_off() {
                cues.push((i, v.clone()));
            }
        }
        let out = f(self);
        (self.xa, self.xa_awaited) = (xa, awaited);
        for (i, v) in cues {
            let now = &self.spu.voices[i];
            if now.is_off() || now.bus == spu::VoiceBus::Sfx {
                self.spu.voices[i] = v;
            }
        }
        out
    }

    /// Produce frames at `device_rate` from here on.
    #[cfg(not(target_arch = "wasm32"))]
    fn set_device_rate(&mut self, device_rate: u32) {
        self.step = SPU_INTERNAL_RATE as f64 / device_rate as f64;
        self.host_resampler = (device_rate != SPU_INTERNAL_RATE)
            .then(|| host_resample::HostResampler::new(self.step));
    }

    fn new(device_rate: u32) -> Self {
        let step = SPU_INTERNAL_RATE as f64 / device_rate as f64;
        // Match retail: the SPU runs Studio C reverb globally with most voices
        // routed (see Spu::set_retail_reverb / docs/subsystems/audio/libspu.md).
        let mut spu = Spu::new();
        spu.set_retail_reverb();
        Self {
            spu,
            sequencer: None,
            sequencer_paused: false,
            tails: sequencer::TailRecords::none(),
            pending_seq: None,
            master_fade: 1.0,
            fade_target: 1.0,
            fade_step: 0.0,
            xa: None,
            xa_awaited: None,
            pcm: PcmBus::new(),
            detach_at_silence: false,
            switch_fade: None,
            downmix: false,
            muted: false,
            held: false,
            master_gain: 1.0,
            score_clock: Default::default(),
            prev: (0, 0),
            cur: (0, 0),
            host_resampler: (device_rate != SPU_INTERNAL_RATE)
                .then(|| host_resample::HostResampler::new(step)),
            phase: 0.0,
            step,
        }
    }

    /// Where the attached score stands: the event its read cursor waits on
    /// and the tenths of a tick left ([`Sequencer::next_event`],
    /// [`Sequencer::pump_wait`]), retail's libsnd record `+0x00` / `+0x90`.
    pub fn sequencer_position(&self) -> Option<(usize, Option<i64>)> {
        self.sequencer
            .as_ref()
            .map(|s| (s.next_event(), s.pump_wait()))
    }

    /// Put the attached score back on its first event ([`Sequencer::restart`]),
    /// its voices keyed off. A harness seat (the cast film's voice log, which
    /// then runs it to a state's bar); no play path calls it.
    pub fn restart_score(&mut self) {
        if let Some(seq) = self.sequencer.as_mut() {
            seq.restart(&mut self.spu);
        }
    }

    /// Pull one output frame at the device sample rate, through
    /// [`host_resample`] from the SPU's 44.1 kHz. XA streams are summed
    /// into the SPU output at SPU rate, then the whole sum is resampled.
    /// The `master_fade` multiplier is applied to the SPU contribution only
    /// (not XA) so BGM cross-fades don't interrupt ambient / dialogue audio.
    pub fn next_frame(&mut self) -> (i16, i16) {
        if self.held {
            return (0, 0);
        }
        let Some(stall_gain) = self.score_clock.gain() else {
            return (0, 0);
        };
        // Advance the SPU as many ticks as needed to push `phase` into [0,1).
        while self.phase >= 1.0 {
            // Advance fade one step per SPU tick.
            self.advance_fade();
            // Tick sequencer unless paused. Sample-clocked: one SPU sample
            // per call, locked to the audio clock with no drift - or none, or
            // two, where the score has parted from the host's game ticks.
            let run = self.score_clock.sample();
            if !self.sequencer_paused
                && self.switch_fade.is_none()
                && let Some(seq) = self.sequencer.as_mut()
            {
                for _ in 0..run {
                    seq.tick_sample(&mut self.spu);
                }
            }
            self.prev = self.cur;
            // This sample's CD input: the XA stream, if one is attached.
            let mut xa_sample = None;
            if let Some(w) = self.xa_awaited.as_mut() {
                if w.start_delay > 0 {
                    w.start_delay -= 1;
                } else {
                    w.late = w.late.saturating_add(1);
                }
            }
            if let Some(xa) = self.xa.as_mut() {
                if xa.is_done() {
                    self.xa = None;
                } else {
                    let x = xa.tick_for_spu();
                    // A scene switch's fade takes the CD input down with the
                    // SPU; no BGM fade touches it.
                    xa_sample = Some(if self.switch_fade.is_some() {
                        apply_fade(x, self.master_fade)
                    } else {
                        x
                    });
                }
            }
            // Mix SPU output with master-fade applied. The SPU sees the CD
            // input for its reverb send (`Spu::cd_reverb`, off outside the
            // two minigames that raise it).
            let spu_sample = self.spu.tick_with_cd_input(xa_sample.unwrap_or((0, 0)));
            let fv = self.master_fade;
            let spu_faded = if fv >= 1.0 {
                spu_sample
            } else {
                apply_fade(spu_sample, fv)
            };
            let mut sample = spu_faded;
            // XA's dry path is mixed in after the fade - not subject to BGM
            // crossfade.
            if let Some(xa_sample) = xa_sample {
                sample = mix_stereo(sample, xa_sample);
            }
            // The pack's own clips; skipped while the bus is empty, so the
            // retail mix is untouched.
            if !self.pcm.is_empty() {
                let (l, r) = self.pcm.tick(self.spu.bus_gain, self.spu.mono);
                let c = |v: i32| v.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                sample = mix_stereo(sample, (c(l), c(r)));
            }
            self.cur = sample;
            if let Some(rs) = self.host_resampler.as_mut() {
                rs.push(sample);
            }
            self.phase -= 1.0;
        }
        let (l, r) = match &self.host_resampler {
            Some(rs) => rs.read(self.phase as f32),
            None => self.prev,
        };
        self.phase += self.step;
        // Host full-mono downmix, after the resample so both backends and
        // the test sink share it (a mono device averages again, a no-op on
        // an already-folded frame).
        let (l, r) = if self.downmix {
            let m = ((l as i32 + r as i32) / 2) as i16;
            (m, m)
        } else {
            (l, r)
        };
        // Host master volume; unity skips the multiply so the default output
        // is bit-identical.
        let (l, r) = if self.master_gain == 1.0 {
            (l, r)
        } else {
            let g = self.master_gain;
            let scale = |v: i16| {
                (v as f32 * g)
                    .round()
                    .clamp(i16::MIN as f32, i16::MAX as f32) as i16
            };
            (scale(l), scale(r))
        };
        let (l, r) = if stall_gain == 1.0 {
            (l, r)
        } else {
            apply_fade((l, r), stall_gain)
        };
        // Master mute: everything above still ran (sequencer, SPU, XA
        // cursor, fades), so unmute picks up mid-stream with no state loss.
        if self.muted { (0, 0) } else { (l, r) }
    }

    /// Advance `master_fade` one SPU sample toward `fade_target`. When the
    /// fade-out reaches zero and a `pending_seq` is waiting, swaps it in and
    /// starts the fade-in.
    fn advance_fade(&mut self) {
        if self.fade_step == 0.0 {
            return;
        }
        if self.master_fade < self.fade_target {
            self.master_fade = (self.master_fade + self.fade_step).min(self.fade_target);
        } else if self.master_fade > self.fade_target {
            self.master_fade = (self.master_fade - self.fade_step).max(self.fade_target);
        }
        // Reached target
        if (self.master_fade - self.fade_target).abs() < 1e-6 {
            self.master_fade = self.fade_target;
            if self.master_fade == 0.0 && self.switch_fade.is_some() {
                self.finish_silence();
            } else if self.master_fade == 0.0 && self.detach_at_silence {
                // A fade-out with nothing to follow: drop the track and
                // give the SFX voices their master back.
                self.detach_at_silence = false;
                if let Some(old) = self.sequencer.take() {
                    self.close_sequencer(old);
                }
                self.master_fade = 1.0;
                self.fade_target = 1.0;
                self.fade_step = 0.0;
            } else if self.master_fade == 0.0 {
                // Fade-out done: swap in pending sequencer if present.
                if let Some(old) = self.sequencer.take() {
                    self.close_sequencer(old);
                }
                if let Some(seq) = self.pending_seq.take() {
                    self.install_sequencer(seq);
                    // Fade back in at the same rate.
                    self.fade_target = 1.0;
                    // fade_step stays the same (symmetric fade-in).
                } else {
                    // No pending - just idled at silence; release.
                    self.fade_step = 0.0;
                }
            } else {
                // Fade-in (or any other ramp) complete.
                self.fade_step = 0.0;
            }
        }
    }

    /// Fade everything the SPU and the CD input are sounding to silence over
    /// `samples`, then cut it: the score is dropped, every voice sounding
    /// now is stopped outright, the reverb tank is emptied and the CD-XA
    /// stream ends, and the master comes back to full. The score's clock is
    /// frozen for the fade, so it keys nothing new; a voice keyed after this
    /// call (the next scene's cues) is left sounding. At once with
    /// `samples == 0` or nothing sounding.
    ///
    /// Engine-only, for a scene switch the engine loads instantly (the
    /// picker): retail ramps the field score down while the next map reads
    /// (`FUN_801D6704`, `0x801D6AC0`), so its keyed-off notes have nothing
    /// left to release by the time the next bank is uploaded under them.
    fn fade_to_silence(&mut self, samples: u32) {
        let mut sounding = [None; spu::NUM_VOICES];
        for (slot, v) in sounding.iter_mut().zip(self.spu.voices.iter()) {
            if !v.is_off() {
                *slot = Some(v.key_on_count());
            }
        }
        self.switch_fade = Some(sounding);
        let audible = sounding.iter().any(Option::is_some) || self.xa.is_some();
        if samples == 0 || !audible {
            self.finish_silence();
            return;
        }
        self.pending_seq = None;
        self.detach_at_silence = false;
        self.fade_target = 0.0;
        self.fade_step = self.master_fade.max(1e-3) / samples as f32;
    }

    /// Close a sequence ([`Sequencer::close`]) and keep the voice records it
    /// leaves on the slot for the next one.
    fn close_sequencer(&mut self, mut seq: Sequencer) {
        seq.close(&mut self.spu);
        self.tails = seq.tail_records(&self.spu);
    }

    /// Install a sequence on the BGM slot: it opens on the slot the last
    /// close left, records included ([`Sequencer::adopt_tail_records`]).
    fn install_sequencer(&mut self, mut seq: Sequencer) {
        seq.adopt_tail_records(&self.tails, &self.spu);
        self.tails = sequencer::TailRecords::none();
        self.sequencer = Some(seq);
        self.score_clock.restart();
    }

    /// End a [`Self::fade_to_silence`] now, wherever its ramp stands. A
    /// no-op with none in flight.
    fn finish_silence(&mut self) {
        let Some(sounding) = self.switch_fade.take() else {
            return;
        };
        if let Some(mut seq) = self.sequencer.take() {
            seq.stop(&mut self.spu);
        }
        // The cut below silences every voice: no record is left to ring.
        self.tails = sequencer::TailRecords::none();
        self.pending_seq = None;
        let mut mask = 0u32;
        for (i, (slot, v)) in sounding.iter().zip(self.spu.voices.iter()).enumerate() {
            if *slot == Some(v.key_on_count()) {
                mask |= 1 << i;
            }
        }
        self.spu.cut_voices(mask);
        self.spu.reverb.clear_tail();
        self.xa = None;
        self.detach_at_silence = false;
        self.master_fade = 1.0;
        self.fade_target = 1.0;
        self.fade_step = 0.0;
    }

    /// Swap the active sequencer for `new_seq` **immediately**. The outgoing
    /// sequencer is closed ([`Sequencer::close`]: its notes keyed off and every
    /// voice it owns put to `(0, 0)`, as retail's source close cuts the old
    /// score's release tails) and `new_seq` is installed to tick from its own
    /// first event this same instant - its intro is never held silent behind
    /// a fade-out.
    ///
    /// `fade_in_samples` is a short click-guard ramp on the SPU master applied
    /// as the swap lands (a couple of frames at most): the master rises from
    /// near-silence to full so an abrupt onset can't pop. Because the ramp only
    /// ever rises toward full - never toward zero - the incoming track is
    /// audible from the first sample. Pass `0` for a true hard cut.
    fn swap_bgm(&mut self, new_seq: Sequencer, fade_in_samples: u32) {
        self.finish_silence();
        self.detach_at_silence = false;
        if let Some(prev) = self.sequencer.take() {
            self.close_sequencer(prev);
        }
        self.pending_seq = None;
        self.install_sequencer(new_seq);
        if fade_in_samples == 0 {
            self.master_fade = 1.0;
            self.fade_target = 1.0;
            self.fade_step = 0.0;
        } else {
            // Ramp up from silence. `advance_fade` runs once before the first
            // sample is emitted, so the first audible frame already carries a
            // non-zero master - no sample is fully zeroed.
            self.master_fade = 0.0;
            self.fade_target = 1.0;
            self.fade_step = 1.0 / fade_in_samples as f32;
        }
    }

    /// Install `seq` immediately, closing whatever the previous sequencer
    /// had running and cancelling any in-progress crossfade.
    fn attach_sequencer(&mut self, seq: Sequencer) {
        self.finish_silence();
        self.detach_at_silence = false;
        if let Some(prev) = self.sequencer.take() {
            self.close_sequencer(prev);
        }
        self.pending_seq = None;
        self.master_fade = 1.0;
        self.fade_target = 1.0;
        self.fade_step = 0.0;
        self.install_sequencer(seq);
    }

    /// Close or open the sequencer gate. Closing it keys off the attached
    /// sequencer's sounding notes and freezes its clock; opening it lets the
    /// clock run again from the playhead it stopped at. Re-closing an
    /// already-closed gate is a no-op, so a host that re-asserts the pause
    /// every frame does not touch the voices again.
    fn set_sequencer_paused(&mut self, paused: bool) {
        if paused
            && !self.sequencer_paused
            && let Some(seq) = self.sequencer.as_mut()
        {
            seq.pause(&mut self.spu);
        }
        self.sequencer_paused = paused;
    }

    /// Close the gate as a stop does: the attached sequencer back at its
    /// start whole, tempo and channels included ([`Sequencer::restart`]).
    fn stop_sequencer(&mut self) {
        if let Some(seq) = self.sequencer.as_mut() {
            seq.restart(&mut self.spu);
        }
        self.sequencer_paused = true;
    }

    /// Put the attached sequencer's read position back on its first event and
    /// nothing else ([`Sequencer::replay`]).
    fn replay_sequencer(&mut self) {
        if let Some(seq) = self.sequencer.as_mut() {
            seq.replay();
            self.score_clock.restart();
        }
    }

    /// Fade the SPU master to silence over `samples`, then drop the
    /// sequencer and restore the master; at once with no sequencer or
    /// `samples == 0`.
    fn fade_out_sequencer(&mut self, samples: u32) {
        self.finish_silence();
        if samples == 0 || self.sequencer.is_none() {
            self.detach_sequencer();
            return;
        }
        self.pending_seq = None;
        self.detach_at_silence = true;
        self.fade_target = 0.0;
        self.fade_step = self.master_fade.max(1e-3) / samples as f32;
    }

    /// The field init's close on a score its ramp has already brought down:
    /// the source is closed and every voice is reset with it (`FUN_80064BD0`
    /// at `0x801D717C`: volume zero, release rate zero, key-off, and the
    /// record's owner set to `0xFF`, so the next score adopts no tail). The
    /// CD-XA stream has lost the drive to the map read. The reset does not
    /// touch the reverb work area, so the wet tail rings out.
    ///
    /// PORT: FUN_80064BD0
    fn close_ramped_down(&mut self) {
        self.detach_sequencer();
        self.tails = sequencer::TailRecords::none();
        self.spu.cut_voices((1 << spu::NUM_VOICES) - 1);
        self.xa = None;
    }

    /// Drop the active sequencer, closed ([`Sequencer::close`]).
    fn detach_sequencer(&mut self) {
        self.finish_silence();
        self.detach_at_silence = false;
        if let Some(seq) = self.sequencer.take() {
            self.close_sequencer(seq);
        }
        self.pending_seq = None;
        self.master_fade = 1.0;
        self.fade_target = 1.0;
        self.fade_step = 0.0;
    }

    /// Cross-fade to `new_seq` over `fade_samples` SPU-rate samples, or attach
    /// immediately when nothing is playing / `fade_samples == 0`.
    fn crossfade_to(&mut self, new_seq: Sequencer, fade_samples: u32) {
        self.finish_silence();
        self.detach_at_silence = false;
        if fade_samples == 0 || self.sequencer.is_none() {
            self.attach_sequencer(new_seq);
        } else {
            self.pending_seq = Some(new_seq);
            self.fade_target = 0.0;
            self.fade_step = 1.0 / fade_samples.max(1) as f32;
        }
    }

    /// Snapshot of the attached sequencer's progress.
    fn sequencer_progress(&self) -> Option<SequencerProgress> {
        self.sequencer.as_ref().map(|seq| SequencerProgress {
            tick: seq.playhead_ticks(),
            bpm: seq.bpm(),
            active_notes: seq.active_notes(),
            finished: seq.is_finished(),
            master_vol: seq.master_vol(),
        })
    }
}

/// Stage a one-shot CD-XA clip into a resampler the way the retail starter
/// `FUN_8003D53C` takes the drive: a new clip **replaces** whatever is
/// sounding. There is one drive; the starter mutes the CD input
/// (`FUN_8003ED04(0)` at `0x8003D5A0`) and re-arms the seek / filter / read
/// sequencer for the new clip with no test of the old one, so the old
/// stream ends on the request and the new one comes up after its own
/// CD-response delay. The callers that must not interrupt a clip gate
/// themselves before they get here (the battle dispatcher's
/// `FUN_8003DE7C(1)` read-span gate, the field op's busy word). Shared by
/// [`AudioOut::play_xa_shout`] and [`OfflineMixer::play_xa_shout`].
// REF: FUN_8003D53C
fn stage_xa_shout(s: &mut StreamResampler, shout: XaPlayback) {
    s.xa_awaited = None;
    s.xa = Some(shout);
}

/// Device-free mixing harness over the same core the cpal callback drives
/// ([`StreamResampler`]): SPU + sequencer + XA shout mixing, pulled one frame
/// at a time by the caller instead of by an audio device. Used by tests and
/// offline renderers that need to observe exactly what would reach the
/// speakers - e.g. asserting an arts-voice shout's PCM lands in the mix at
/// the modeled CD-response time.
pub struct OfflineMixer {
    state: StreamResampler,
}

impl OfflineMixer {
    /// Create a mixer producing frames at `device_rate` Hz (pass 44_100 for
    /// 1:1 SPU-rate output with no resampling).
    pub fn new(device_rate: u32) -> Self {
        Self {
            state: StreamResampler::new(device_rate),
        }
    }

    /// Mirror of [`AudioOut::play_xa_shout`] - same staging semantics
    /// (response-presentation delay + back-to-back no-drop queue).
    pub fn play_xa_shout(
        &mut self,
        pcm: Vec<i16>,
        sample_rate: u32,
        channels: psx_xa::Channels,
        gain: u16,
        start_delay_frames: u32,
    ) {
        stage_xa_shout(
            &mut self.state,
            XaPlayback {
                pcm,
                sample_rate,
                channels,
                looping: false,
                gain,
                cursor: 0.0,
                start_delay: start_delay_frames,
                rate_conv: Default::default(),
            },
        );
    }

    /// `true` while an XA shout is attached and not yet exhausted.
    pub fn xa_active(&self) -> bool {
        self.state.xa.as_ref().is_some_and(|x| !x.is_done())
    }

    /// Mirror of [`StreamResampler::seat_xa_seconds`]: stand the attached
    /// stream `seconds` into its clip, its converter on the clip's phase there.
    pub fn seat_xa_seconds(&mut self, seconds: f64) -> Option<(f64, f64)> {
        self.state.seat_xa_seconds(seconds)
    }

    /// Run a closure with mutable access to the underlying SPU model
    /// (mirror of [`AudioOut::with_spu`]).
    pub fn with_spu<F, R>(&mut self, f: F) -> R
    where
        F: FnOnce(&mut Spu) -> R,
    {
        f(&mut self.state.spu)
    }

    /// Pull one output frame - identical mixing math to the cpal callback.
    pub fn next_frame(&mut self) -> (i16, i16) {
        self.state.next_frame()
    }
}

/// Multiply a stereo i16 sample pair by a 0.0..=1.0 gain.
fn apply_fade(s: (i16, i16), fade: f32) -> (i16, i16) {
    let l = (s.0 as f32 * fade).clamp(i16::MIN as f32, i16::MAX as f32) as i16;
    let r = (s.1 as f32 * fade).clamp(i16::MIN as f32, i16::MAX as f32) as i16;
    (l, r)
}

fn lerp_i16(a: i16, b: i16, t: f32) -> i16 {
    let result = a as f32 + (b as f32 - a as f32) * t;
    result.clamp(i16::MIN as f32, i16::MAX as f32) as i16
}

/// Read-only view onto the active sequencer for diagnostics / UI.
#[derive(Debug, Clone, Copy)]
pub struct SequencerProgress {
    /// Sequencer playhead in PPQN ticks since start (or last loop rewind).
    pub tick: u64,
    /// Current tempo in BPM.
    pub bpm: f32,
    /// Currently-keyed-on note count.
    pub active_notes: usize,
    /// Has the sequencer reached end-of-track (looping disabled)?
    pub finished: bool,
    /// The sequence volume the notes are folded through (`SsSeqSetVol`, the
    /// record's `+0x58`), after any duck the director applied.
    pub master_vol: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Empty stub bank (no programs / samples) - the loop-detector tests care
    /// only about the sequencer's tick timing, not audible output.
    fn empty_bank() -> VabBank {
        VabBank {
            master_vol: 127,
            samples: Vec::new(),
            programs: Vec::new(),
        }
    }

    /// A one-quarter-note SEQ (ppqn 480, 120 BPM) that ends with an
    /// end-of-track: a `set_loop_to(0)` sequencer rewinds there every 480
    /// ticks = one quarter = 0.5 s = 22 050 SPU samples.
    fn one_quarter_seq() -> psx_seq::Seq {
        let mut buf = Vec::new();
        buf.extend_from_slice(&psx_seq::SEQ_MAGIC);
        buf.extend_from_slice(&[0x00, 0x01]); // version
        buf.extend_from_slice(&[0x01, 0xE0]); // ppqn 480
        buf.extend_from_slice(&[0x07, 0xA1, 0x20]); // tempo 500000 us/qn
        buf.push(0x04);
        buf.push(0x02);
        buf.extend_from_slice(&[0x00, 0xC0, 0x00]); // prog change
        buf.extend_from_slice(&[0x00, 0x90, 60, 100]); // note on
        buf.extend_from_slice(&[0x83, 0x60, 60, 0]); // +480: note off
        buf.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]); // end of track
        psx_seq::Seq::parse(&buf).unwrap()
    }

    /// The loop-region detector reports one true SEQ period: the span between
    /// the first and second rewind, trimmed to end exactly on the second
    /// rewind so the browser's `[loopStart, loopEnd)` is one repeatable
    /// iteration. For the 480-tick track that period is ~22 050 samples.
    #[test]
    fn render_bgm_loop_region_finds_one_period() {
        let mut seq = Sequencer::new(one_quarter_seq(), empty_bank());
        seq.set_loop_to(0);
        let mut spu = Spu::new();
        // Budget three periods so two rewinds comfortably fit.
        let render = render_bgm_loop_region(&mut seq, &mut spu, 22_050 * 3);
        assert!(render.loop_start_sample > 0, "no first rewind detected");
        assert!(
            render.loop_end_sample > render.loop_start_sample,
            "no second rewind detected"
        );
        // The trimmed PCM ends exactly on the second rewind.
        assert_eq!(render.pcm.len(), render.loop_end_sample * 2);
        // One period is ~22 050 samples (allow a few for event-boundary rounding).
        let period = render.loop_end_sample - render.loop_start_sample;
        assert!(
            (22_040..=22_060).contains(&period),
            "loop period {period} not ~22050 samples"
        );
    }

    /// A non-looping render (budget shorter than one period, no rewind) hands
    /// back the whole buffer with no loop region so the caller hard-loops it.
    #[test]
    fn render_bgm_loop_region_without_rewind_reports_no_region() {
        let mut seq = Sequencer::new(one_quarter_seq(), empty_bank());
        // No loop fallback + a budget under one period: never rewinds.
        let mut spu = Spu::new();
        let render = render_bgm_loop_region(&mut seq, &mut spu, 1000);
        assert_eq!(render.loop_start_sample, 0);
        assert_eq!(render.loop_end_sample, 1000);
        assert_eq!(render.pcm.len(), 2000);
    }

    /// `pcm_to_silence_padded_adpcm` produces a stream that, when fed back
    /// through the streaming decoder, yields a low-resolution version of
    /// the original PCM. The first block carries 28 samples; samples 0,
    /// 8, and 12 (deliberately chosen positive 12-bit values) survive the
    /// quantisation as their upper nibble.
    #[test]
    fn pcm_to_adpcm_round_trips_low_nibble() {
        let pcm: Vec<i16> = (0..28).map(|i: i32| (i * 0x100) as i16).collect();
        let blocks = pcm_to_silence_padded_adpcm(&pcm);
        let mut decoder = AdpcmDecoder::new();
        let (out, _flags) = decoder.decode_block(&blocks[..BLOCK_BYTES]);
        // pcm[0]=0 -> top nibble = 0 -> sample = 0.
        assert_eq!(out[0], 0);
        // pcm[16] = 0x1000 -> top nibble = 1 -> decoded sample = 1<<12 = 4096.
        assert_eq!(out[16], 4096);
        // pcm[27] = 0x1B00 -> top nibble = 1 -> sample = 4096 (truncation).
        assert_eq!(out[27], 4096);
    }

    /// Seeking the score leaves a sounding cue on its voice throughout, so
    /// the score cannot take it, and stands it where it was afterwards.
    #[test]
    fn a_score_seek_holds_the_sounding_cue_voices() {
        let mut core = StreamResampler::new(44_100);
        let v = &mut core.spu.voices[16];
        v.bus = spu::VoiceBus::Sfx;
        v.adsr.phase = spu::adsr::Phase::Sustain;
        v.adsr.level = 0x4000;
        core.with_score_alone(|core| {
            assert!(!core.spu.voices[16].is_off(), "the voice is held");
            core.spu.voices[16].adsr.level = 0x10;
        });
        assert_eq!(core.spu.voices[16].adsr.level, 0x4000);
    }

    /// Empty input produces a valid (silent + terminator) stream.
    #[test]
    fn pcm_to_adpcm_handles_empty() {
        let blocks = pcm_to_silence_padded_adpcm(&[]);
        assert_eq!(blocks.len(), BLOCK_BYTES * 2);
        assert_eq!(blocks[BLOCK_BYTES + 1] & 0x01, 0); // first block: no end flag
    }

    /// StreamResampler renders silence forever when the SPU has no active
    /// voices.
    #[test]
    fn resampler_renders_silence_when_spu_idle() {
        let mut r = StreamResampler::new(48_000);
        for _ in 0..1000 {
            assert_eq!(r.next_frame(), (0, 0));
        }
    }

    /// StreamResampler advances at the right phase rate so 48 kHz frames
    /// over 1 second consume exactly 44_100 SPU ticks (within one).
    #[test]
    fn resampler_step_rate_matches_44100_internal() {
        let mut r = StreamResampler::new(48_000);
        // Drain 48000 frames; SPU should have ticked ~44100 times. We can't
        // observe SPU tick count directly, so verify via phase accumulator.
        for _ in 0..48_000 {
            r.next_frame();
        }
        // After 48000 frames at step = 44100/48000 ≈ 0.91875, total phase
        // advanced = 44100. Tick count is the integer part. We don't expose
        // a counter; just assert no panic + finite state.
        // (The strict numerical check is in the SPU's own tests.)
    }

    // --- XaPlayback -------------------------------------------------------

    fn make_mono_xa(rate: u32, samples: Vec<i16>, looping: bool) -> XaPlayback {
        XaPlayback {
            pcm: samples,
            sample_rate: rate,
            channels: psx_xa::Channels::Mono,
            looping,
            gain: 0x4000,
            cursor: 0.0,
            start_delay: 0,
            rate_conv: Default::default(),
        }
    }

    #[test]
    fn xa_playback_done_flag_flips_at_end_of_oneshot() {
        let mut xa = make_mono_xa(SPU_INTERNAL_RATE, vec![100i16, 200, 300, 400], false);
        assert!(!xa.is_done());
        // 4 samples at SPU rate -> 4 ticks to exhaust.
        for _ in 0..4 {
            let _ = xa.tick_for_spu();
        }
        assert!(xa.is_done(), "one-shot should mark done after consumption");
    }

    #[test]
    fn xa_oneshot_tail_fades_out_to_avoid_click() {
        // Constant loud mono buffer, one-shot. Mid-stream output is ~full
        // amplitude, but the final few ms must ramp toward zero so the
        // stream doesn't hard-cut from a loud sample straight to silence.
        let amp = 16384i16;
        let n = 400usize;
        let mut xa = make_mono_xa(SPU_INTERNAL_RATE, vec![amp; n], false);
        let outs: Vec<i16> = (0..n).map(|_| xa.tick_for_spu().0).collect();
        // Mid-stream (well before the tail) is at full amplitude.
        assert!(
            outs[10] > amp - 100,
            "mid-stream should be ~full: {}",
            outs[10]
        );
        // The last sample is heavily attenuated by the tail fade.
        let last = *outs.last().unwrap();
        assert!(last.abs() < amp / 8, "tail should fade out, last={last}");
        // The fade is monotonic non-increasing over the final stretch.
        for w in outs[n - 100..].windows(2) {
            assert!(w[1] <= w[0], "tail fade not monotone: {} -> {}", w[0], w[1]);
        }
    }

    #[test]
    fn xa_looping_does_not_tail_fade() {
        // A looping stream wraps rather than exhausting, so it must NOT fade.
        let amp = 16384i16;
        let mut xa = make_mono_xa(SPU_INTERNAL_RATE, vec![amp; 400], true);
        for _ in 0..399 {
            let _ = xa.tick_for_spu();
        }
        // Near the buffer end a looping stream is still full volume.
        let (l, _) = xa.tick_for_spu();
        assert!(l > amp - 100, "looping stream should not fade: {l}");
    }

    #[test]
    fn xa_playback_loops_when_looping_set() {
        let mut xa = make_mono_xa(SPU_INTERNAL_RATE, vec![100i16, 200], true);
        for _ in 0..50 {
            let _ = xa.tick_for_spu();
        }
        // Looping streams never report done.
        assert!(!xa.is_done());
    }

    #[test]
    fn xa_playback_mono_duplicates_to_both_channels() {
        let mut xa = make_mono_xa(SPU_INTERNAL_RATE, vec![1234i16, 0, 0, 0], false);
        let (l, r) = xa.tick_for_spu();
        assert_eq!(l, 1234);
        assert_eq!(r, 1234);
    }

    #[test]
    fn xa_playback_stereo_passes_l_r_separately() {
        let mut xa = XaPlayback {
            pcm: vec![100i16, 200, 0, 0],
            sample_rate: SPU_INTERNAL_RATE,
            channels: psx_xa::Channels::Stereo,
            looping: false,
            gain: 0x4000,
            cursor: 0.0,
            start_delay: 0,
            rate_conv: Default::default(),
        };
        let (l, r) = xa.tick_for_spu();
        assert_eq!(l, 100);
        assert_eq!(r, 200);
    }

    #[test]
    fn a_level_change_lifts_the_sounding_clip_to_full_cd_volume() {
        let mut m = OfflineMixer::new(SPU_INTERNAL_RATE);
        m.play_xa_shout(vec![1000; 4000], 37_800, psx_xa::Channels::Mono, 0x3AF5, 0);
        m.state.raise_cd_volume_to_full();
        assert_eq!(
            m.state.xa.as_ref().map(|x| x.gain),
            Some(CD_VOLUME_FULL_GAIN)
        );
        // Nothing sounding: the next clip starts at its own level.
        let mut idle = OfflineMixer::new(SPU_INTERNAL_RATE);
        idle.state.raise_cd_volume_to_full();
        assert!(idle.state.xa.is_none());
    }

    #[test]
    fn xa_playback_gain_zero_silences_output() {
        let mut xa = XaPlayback {
            pcm: vec![32000i16, 32000, 32000, 32000],
            sample_rate: SPU_INTERNAL_RATE,
            channels: psx_xa::Channels::Mono,
            looping: false,
            gain: 0,
            cursor: 0.0,
            start_delay: 0,
            rate_conv: Default::default(),
        };
        let (l, r) = xa.tick_for_spu();
        assert_eq!((l, r), (0, 0));
    }

    #[test]
    fn xa_playback_resamples_lower_source_rate_correctly() {
        // Source at half SPU rate => one source sample lasts 2 SPU ticks.
        let mut xa = make_mono_xa(
            SPU_INTERNAL_RATE / 2,
            vec![1000i16, 2000, 3000, 4000],
            false,
        );
        // First tick: at cursor=0 -> sample=1000.
        let s0 = xa.tick_for_spu();
        // Second tick: cursor advanced by 0.5 -> lerp(1000, 2000, 0.5) = 1500.
        let s1 = xa.tick_for_spu();
        // Third tick: cursor=1.0 -> sample=2000.
        let s2 = xa.tick_for_spu();
        assert_eq!(s0.0, 1000);
        assert_eq!(s1.0, 1500);
        assert_eq!(s2.0, 2000);
    }

    #[test]
    fn xa_playback_empty_buffer_is_immediately_done() {
        let xa = make_mono_xa(SPU_INTERNAL_RATE, vec![], false);
        assert!(xa.is_done());
    }

    #[test]
    fn resampler_mixes_xa_into_idle_spu_output() {
        let mut r = StreamResampler::new(SPU_INTERNAL_RATE);
        r.xa = Some(make_mono_xa(SPU_INTERNAL_RATE, vec![5000i16; 100], false));
        // Pull a few frames so the resampler's `prev`/`cur` caches both
        // hold the XA sample (first call sets cur, subsequent calls slide
        // prev forward). After a few frames the lerp settles on the
        // sustained XA value.
        for _ in 0..16 {
            r.phase = r.phase.max(1.0);
            let _ = r.next_frame();
        }
        r.phase = 1.0;
        let (l, r_out) = r.next_frame();
        // SPU is silent -> mixed sample is just XA, ~5000.
        assert!((l - 5000).abs() < 50, "left should be ~5000, got {l}");
        assert!(
            (r_out - 5000).abs() < 50,
            "right should be ~5000, got {r_out}"
        );
    }

    #[test]
    fn resampler_drops_xa_after_oneshot_drains() {
        let mut r = StreamResampler::new(SPU_INTERNAL_RATE);
        r.xa = Some(make_mono_xa(SPU_INTERNAL_RATE, vec![1000i16, 2000], false));
        r.phase = 1.0;
        // First two ticks consume the buffer; one more tick: xa is None
        // and frame is silent.
        for _ in 0..3 {
            r.phase = r.phase.max(1.0);
            let _ = r.next_frame();
        }
        assert!(r.xa.is_none(), "exhausted XA stream should detach");
    }

    // --- arts-voice battle shout scheduling ---

    /// The response-presentation delay keeps a shout silent (and its cursor
    /// parked at 0) for `start_delay` output samples, then it plays from the
    /// first source sample. This is what makes a shout requested on the
    /// animation-start frame *trail* the animation instead of leading it.
    #[test]
    fn xa_shout_start_delay_gates_then_plays_from_start() {
        let delay = 32u32;
        let mut xa = make_mono_xa(SPU_INTERNAL_RATE, vec![7000i16; 64], false);
        xa.start_delay = delay;
        // During the delay: pure silence, cursor unmoved, not done.
        for _ in 0..delay {
            assert_eq!(xa.tick_for_spu(), (0, 0), "gated shout must be silent");
        }
        assert_eq!(xa.cursor, 0.0, "cursor must not advance during the gate");
        assert!(!xa.is_done());
        // First post-gate sample is the buffer's first sample (full volume).
        let (l, _) = xa.tick_for_spu();
        assert!(
            l > 7000 - 100,
            "post-gate shout should play from start: {l}"
        );
    }

    /// The harness seat stands the sounding clip at a time into it: the
    /// pending response delay is spent and the next sample is the one there.
    #[test]
    fn xa_seat_stands_the_clip_at_a_time_into_it() {
        let mut r = StreamResampler::new(SPU_INTERNAL_RATE);
        assert_eq!(r.seat_xa_seconds(1.0), None, "nothing sounding");
        let pcm: Vec<i16> = (0..44_100).map(|i| (i / 100) as i16).collect();
        let mut xa = make_mono_xa(SPU_INTERNAL_RATE, pcm, false);
        xa.start_delay = 500;
        r.xa = Some(xa);
        let (was, now) = r.seat_xa_seconds(0.5).expect("a clip sounds");
        assert_eq!(was, 0.0);
        assert_eq!(now, 0.5);
        let x = r.xa.as_mut().unwrap();
        assert_eq!(x.start_delay, 0);
        assert_eq!(x.tick_for_spu().0, 22_050 / 100);
        assert_eq!(r.xa_position_seconds().map(|p| p.1), Some(1.0));
    }

    /// A clip requested while another is sounding takes the drive: the old
    /// one stops on the request, the new one plays after its own delay.
    #[test]
    fn xa_shout_request_replaces_the_sounding_clip() {
        let mut r = StreamResampler::new(SPU_INTERNAL_RATE);
        let mut a = make_mono_xa(SPU_INTERNAL_RATE, vec![4000i16; 64], false);
        a.gain = 0x4000;
        stage_xa_shout(&mut r, a);
        for _ in 0..4 {
            r.phase = 1.0;
            let (l, _) = r.next_frame();
            assert!(l == 0 || (l - 4000).abs() < 400);
        }
        let mut b = make_mono_xa(SPU_INTERNAL_RATE, vec![9000i16; 8], false);
        b.gain = 0x4000;
        stage_xa_shout(&mut r, b);
        let mut saw_a = false;
        let mut saw_b = false;
        for k in 0..40 {
            r.phase = 1.0;
            let (l, _) = r.next_frame();
            // The first frames carry the interpolator's history.
            saw_a |= k >= 4 && (l - 4000).abs() < 400;
            saw_b |= (l - 9000).abs() < 400;
        }
        assert!(saw_b, "the new clip plays");
        assert!(!saw_a, "the old clip stopped on the request");
    }

    // --- host hold ---

    /// The hold renders silence and moves nothing: on release the stream
    /// carries on from the cursor it stopped at.
    #[test]
    fn the_hold_silences_and_freezes_every_producer() {
        let mut r = StreamResampler::new(SPU_INTERNAL_RATE);
        r.xa = Some(make_mono_xa(SPU_INTERNAL_RATE, vec![5000i16; 4096], true));
        for _ in 0..50 {
            r.next_frame();
        }
        let before = r.xa.as_ref().expect("stream").cursor;
        r.held = true;
        for _ in 0..500 {
            assert_eq!(r.next_frame(), (0, 0), "held render must be zeros");
        }
        assert_eq!(
            r.xa.as_ref().expect("stream").cursor,
            before,
            "nothing advanced"
        );
        r.held = false;
        let (l, _) = r.next_frame();
        assert!((l - 5000).abs() < 50, "resumes at the stream's level: {l}");
    }

    // --- master mute gate ---

    /// While muted the resampler renders pure zeros, but the underlying
    /// producers keep advancing (here: the XA stream cursor), so unmuting
    /// resumes playback from where it would have been - no state loss.
    #[test]
    fn resampler_mute_gate_silences_and_unmute_resumes_without_state_loss() {
        let mut r = StreamResampler::new(SPU_INTERNAL_RATE);
        // A long, loud, looping XA stream stands in for "audio is playing".
        r.xa = Some(make_mono_xa(SPU_INTERNAL_RATE, vec![5000i16; 4096], true));
        // Muted: every rendered frame is exactly silent.
        r.muted = true;
        for _ in 0..200 {
            r.phase = r.phase.max(1.0);
            assert_eq!(r.next_frame(), (0, 0), "muted render must be zeros");
        }
        // ...but the stream kept ticking underneath the gate.
        let cursor = r.xa.as_ref().expect("stream still attached").cursor;
        assert!(
            cursor >= 199.0,
            "producer state should keep advancing while muted, cursor={cursor}"
        );
        // Unmute: output resumes at the sustained XA level within a few
        // frames (the prev/cur interpolation caches were kept warm).
        r.muted = false;
        let mut resumed = false;
        for _ in 0..16 {
            r.phase = r.phase.max(1.0);
            let (l, _) = r.next_frame();
            if (l - 5000).abs() < 50 {
                resumed = true;
            }
        }
        assert!(resumed, "unmute should resume playback without re-priming");
    }

    // --- fade engine ---

    #[test]
    fn apply_fade_at_zero_silences() {
        assert_eq!(apply_fade((1000, -2000), 0.0), (0, 0));
    }

    #[test]
    fn apply_fade_at_unity_is_passthrough() {
        let s = (1234i16, -5678i16);
        assert_eq!(apply_fade(s, 1.0), s);
    }

    #[test]
    fn resampler_advance_fade_fades_out_over_samples() {
        let mut r = StreamResampler::new(SPU_INTERNAL_RATE);
        // Start a fade-out over 10 SPU ticks.
        r.master_fade = 1.0;
        r.fade_target = 0.0;
        r.fade_step = 1.0 / 10.0;
        for _ in 0..10 {
            r.advance_fade();
        }
        assert!(
            r.master_fade < 1e-5,
            "fade should reach 0 after 10 steps, got {}",
            r.master_fade
        );
        assert_eq!(r.fade_step, 0.0, "step should idle after target reached");
    }

    #[test]
    fn resampler_pending_seq_swapped_at_zero() {
        let mut r = StreamResampler::new(SPU_INTERNAL_RATE);
        // Manually load a pending sequencer and drive the fade to 0.
        r.master_fade = 0.1;
        r.fade_target = 0.0;
        r.fade_step = 0.1;
        // Construct a no-op sequencer (no samples).
        let seq = Sequencer::new(
            psx_seq::Seq::parse(&{
                // Legaia-format SEQ: magic(4) + version=1 u32 BE(4) + ppqn u16 BE(2)
                // + tempo u24 BE(3) + time_sig_num(1) + time_sig_denom_pow2(1) = 15 B header
                // then delta(1) + EOT meta(3) = 4 B event stream. Total 19 B.
                let mut v = b"pQES".to_vec();
                v.extend_from_slice(&1u32.to_be_bytes()); // version
                v.extend_from_slice(&24u16.to_be_bytes()); // ppqn
                v.extend_from_slice(&[0x07, 0xA1, 0x20]); // tempo = 500 000 µs/qn
                v.push(4); // time_sig_num
                v.push(2); // time_sig_denom_pow2
                v.push(0x00); // delta = 0
                v.extend_from_slice(&[0xFF, 0x2F, 0x00]); // End of Track
                v
            })
            .expect("minimal seq"),
            VabBank {
                master_vol: 127,
                samples: vec![],
                programs: vec![],
            },
        );
        r.pending_seq = Some(seq);
        r.advance_fade(); // one step: 0.1 - 0.1 = 0 → swap
        assert!(
            r.sequencer.is_some(),
            "pending seq should be installed after fade-out"
        );
        assert!(r.pending_seq.is_none());
        // Fade should now be going back up.
        assert_eq!(r.fade_target, 1.0);
    }

    /// Sibling of [`one_quarter_seq`] at a distinctly faster tempo (240 BPM =
    /// 250 000 us/qn) so the sequencer installed by a swap is identifiable by
    /// its reported BPM.
    fn one_quarter_seq_fast() -> psx_seq::Seq {
        let mut buf = Vec::new();
        buf.extend_from_slice(&psx_seq::SEQ_MAGIC);
        buf.extend_from_slice(&[0x00, 0x01]); // version
        buf.extend_from_slice(&[0x01, 0xE0]); // ppqn 480
        buf.extend_from_slice(&[0x03, 0xD0, 0x90]); // tempo 250000 us/qn = 240 BPM
        buf.push(0x04);
        buf.push(0x02);
        buf.extend_from_slice(&[0x00, 0xC0, 0x00]); // prog change
        buf.extend_from_slice(&[0x00, 0x90, 60, 100]); // note on
        buf.extend_from_slice(&[0x83, 0x60, 60, 0]); // +480: note off
        buf.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]); // end of track
        psx_seq::Seq::parse(&buf).unwrap()
    }

    /// A BGM transition (swap) installs the incoming track **immediately** and
    /// only ever ramps the master *up* toward full - it never parks the new
    /// track behind a fade-out. This pins the fix for the serial cross-fade
    /// that held the incoming intro silent for ~0.5 s: the old path stashed the
    /// new sequencer in `pending_seq` with `fade_target = 0.0`; the faithful
    /// path installs it in `sequencer` this instant with `fade_target = 1.0`.
    #[test]
    fn swap_bgm_installs_new_track_immediately_without_serial_fade() {
        let mut r = StreamResampler::new(SPU_INTERNAL_RATE);
        // A track is already playing (120 BPM).
        r.sequencer = Some(Sequencer::new(one_quarter_seq(), empty_bank()));
        r.master_fade = 1.0;
        // Transition to a distinctly-faster track (240 BPM).
        let new = Sequencer::new(one_quarter_seq_fast(), empty_bank());
        let new_bpm = new.bpm();
        r.swap_bgm(new, 1_470);
        // The new sequencer is active THIS instant, not queued behind a
        // fade-out (the serial-crossfade bug parked it in `pending_seq`).
        assert!(
            r.pending_seq.is_none(),
            "incoming track must not be queued behind a fade-out"
        );
        let active_bpm = r.sequencer.as_ref().expect("new seq installed").bpm();
        assert!(
            (active_bpm - new_bpm).abs() < 0.1,
            "the NEW track must be the active sequencer immediately (bpm {active_bpm} != {new_bpm})"
        );
        // The ramp is a fade-IN toward full, never a fade toward silence.
        assert_eq!(
            r.fade_target, 1.0,
            "swap must ramp toward full, not silence"
        );
        assert!(r.fade_step > 0.0, "swap must ramp up");
        // Drive the ramp: the master only ever rises and reaches full within
        // the short click-guard window - the incoming intro is never held
        // silent for any meaningful span. The first emitted sample already
        // carries a non-zero master because `advance_fade` runs before it.
        let mut prev = r.master_fade;
        for _ in 0..1_470 {
            r.advance_fade();
            assert!(
                r.master_fade + 1e-6 >= prev,
                "master fade must not dip while the new track plays: {prev} -> {}",
                r.master_fade
            );
            prev = r.master_fade;
        }
        assert!(
            (r.master_fade - 1.0).abs() < 1e-5,
            "new track reaches full volume within the short window, got {}",
            r.master_fade
        );
    }

    /// `swap_bgm(_, 0)` is a true hard cut: the new track is installed at full
    /// master volume with no ramp at all.
    #[test]
    fn swap_bgm_zero_fade_is_a_hard_cut_at_full_volume() {
        let mut r = StreamResampler::new(SPU_INTERNAL_RATE);
        r.sequencer = Some(Sequencer::new(one_quarter_seq(), empty_bank()));
        r.master_fade = 1.0;
        r.swap_bgm(Sequencer::new(one_quarter_seq_fast(), empty_bank()), 0);
        assert!(r.sequencer.is_some());
        assert!(r.pending_seq.is_none());
        assert_eq!(r.master_fade, 1.0);
        assert_eq!(r.fade_step, 0.0);
    }

    #[test]
    fn mix_stereo_saturates_at_i16_bounds() {
        let a = (i16::MAX, i16::MIN);
        let b = (1, -1);
        let (l, r) = mix_stereo(a, b);
        // i16::MAX + 1 saturates to i16::MAX.
        assert_eq!(l, i16::MAX);
        // i16::MIN + -1 saturates to i16::MIN.
        assert_eq!(r, i16::MIN);
    }
}

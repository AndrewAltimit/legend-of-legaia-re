//! The native output stream: [`AudioOut`], one cpal stream driving the shared
//! [`StreamResampler`] mix core. The browser host's twin is
//! [`crate::WebAudioOut`]; both pull frames from the same core.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use super::*;

trait Sample: cpal::Sample + Copy {
    fn from_i16(s: i16) -> Self;
}
impl Sample for f32 {
    fn from_i16(s: i16) -> f32 {
        s as f32 / i16::MAX as f32
    }
}
impl Sample for i16 {
    fn from_i16(s: i16) -> i16 {
        s
    }
}
impl Sample for u16 {
    fn from_i16(s: i16) -> u16 {
        ((s as i32) + 32_768) as u16
    }
}
impl Sample for f64 {
    fn from_i16(s: i16) -> f64 {
        s as f64 / i16::MAX as f64
    }
}
impl Sample for i32 {
    fn from_i16(s: i16) -> i32 {
        (s as i32) << 16
    }
}

/// How long [`AudioOut::recover_device`] leaves between two tries.
const RECOVER_EVERY: Duration = Duration::from_secs(2);

/// The most of one gap between two frames [`AudioOut::recover_device`] mixes.
const UNHEARD_MAX: Duration = Duration::from_millis(100);

/// Audio output handle. Owns the cpal stream + a thread-shared SPU model.
pub struct AudioOut {
    /// `None` for a [`Self::detached`] output: the mix core with no device
    /// pulling frames from it.
    stream: Mutex<Option<cpal::Stream>>,
    /// The device went away under the stream (Android ends one whenever the
    /// sound moves to other speakers or headphones).
    lost: Arc<AtomicBool>,
    /// When [`Self::recover_device`] last tried to open a device.
    tried: Mutex<Option<Instant>>,
    /// While there is no device: when the mix was last run on in its place.
    idle: Mutex<Option<Instant>>,
    /// Shared SPU + resampler state. Locked once per cpal callback.
    pub(crate) state: Arc<Mutex<StreamResampler>>,
    pub device_rate: u32,
    pub channels: u16,
}

impl AudioOut {
    /// Open the default audio output device in the format it prefers:
    /// f32, f64, i16, i32 or u16 (cpal's default config ranks f32 first, then
    /// f64, then the integer widths).
    pub fn new() -> Result<Self> {
        let state = Arc::new(Mutex::new(StreamResampler::new(SPU_INTERNAL_RATE)));
        let lost = Arc::new(AtomicBool::new(false));
        let (stream, device_rate, channels) = Self::open_device(&state, &lost)?;
        Ok(Self {
            stream: Mutex::new(Some(stream)),
            lost,
            tried: Mutex::default(),
            idle: Mutex::default(),
            state,
            device_rate,
            channels,
        })
    }

    /// [`Self::new`], or with no device to open an output that waits for one:
    /// [`Self::recover_device`] opens it once there is.
    pub fn new_or_wait() -> Self {
        Self::new().unwrap_or_else(|e| {
            log::warn!("audio: {e:#}; the sound starts when an output is connected");
            let out = Self::detached(SPU_INTERNAL_RATE);
            out.lost.store(true, Ordering::Relaxed);
            *out.tried.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
            out
        })
    }

    /// Open the default device over `state`, at the device's own rate, and
    /// start it.
    fn open_device(
        state: &Arc<Mutex<StreamResampler>>,
        lost: &Arc<AtomicBool>,
    ) -> Result<(cpal::Stream, u32, u16)> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| anyhow!("no default output device"))?;
        let config = device
            .default_output_config()
            .context("query default output config")?;
        let device_rate = config.sample_rate();
        let channels = config.channels();
        state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set_device_rate(device_rate);

        let format = config.sample_format();
        let config: cpal::StreamConfig = config.into();
        let (state, lost) = (state.clone(), lost.clone());
        let stream = match format {
            cpal::SampleFormat::F32 => {
                Self::build_stream::<f32>(&device, config, state, channels, lost)?
            }
            cpal::SampleFormat::F64 => {
                Self::build_stream::<f64>(&device, config, state, channels, lost)?
            }
            cpal::SampleFormat::I16 => {
                Self::build_stream::<i16>(&device, config, state, channels, lost)?
            }
            cpal::SampleFormat::I32 => {
                Self::build_stream::<i32>(&device, config, state, channels, lost)?
            }
            cpal::SampleFormat::U16 => {
                Self::build_stream::<u16>(&device, config, state, channels, lost)?
            }
            other => return Err(anyhow!("unsupported sample format {:?}", other)),
        };
        stream.play().context("start audio stream")?;
        log::info!(
            "audio: device='{}' rate={} channels={}",
            device
                .description()
                .map(|d| d.name().to_string())
                .unwrap_or_default(),
            device_rate,
            channels
        );
        Ok((stream, device_rate, channels))
    }

    /// Close the device, or open it again: an app in the background makes no
    /// sound and keeps no audio path awake. The mix stands still meanwhile
    /// and goes on from the same sample.
    pub fn set_device_open(&self, open: bool) {
        let mut stream = self.stream.lock().unwrap_or_else(|e| e.into_inner());
        if open == stream.is_some() {
            return;
        }
        *stream = None;
        self.lost.store(false, Ordering::Relaxed);
        if open {
            match Self::open_device(&self.state, &self.lost) {
                Ok((s, _, _)) => *stream = Some(s),
                Err(e) => log::warn!("audio: {e:#}"),
            }
        }
    }

    /// Whether the device went away under an open stream: close and open it.
    pub fn device_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// Go on with the default device once the one in use has gone (headphones
    /// unplugged, a dock left), trying again every two seconds while there is
    /// none. Meanwhile the mix runs on unheard at the wall's pace, so the
    /// score, a voice line and a movie's track stand where the game is when
    /// sound comes back. A host calls it once a frame; `true` when it is.
    pub fn recover_device(&self) -> bool {
        self.recover_with(Instant::now(), || {
            Self::open_device(&self.state, &self.lost).map(|(s, _, _)| s)
        })
    }

    fn recover_with(&self, now: Instant, open: impl FnOnce() -> Result<cpal::Stream>) -> bool {
        if !self.device_lost() {
            return false;
        }
        self.mix_unheard(now);
        let mut tried = self.tried.lock().unwrap_or_else(|e| e.into_inner());
        if tried.is_some_and(|t| now.duration_since(t) < RECOVER_EVERY) {
            return false;
        }
        *tried = Some(now);
        let mut stream = self.stream.lock().unwrap_or_else(|e| e.into_inner());
        *stream = None;
        self.lost.store(false, Ordering::Relaxed);
        match open() {
            Ok(s) => {
                *stream = Some(s);
                *self.idle.lock().unwrap_or_else(|e| e.into_inner()) = None;
                true
            }
            Err(e) => {
                log::debug!("audio: no device to go on with: {e:#}");
                self.lost.store(true, Ordering::Relaxed);
                false
            }
        }
    }

    /// Run the mix over the time since the last call, for nobody. A long gap
    /// between two calls is a stalled host, whose sound would have waited too.
    fn mix_unheard(&self, now: Instant) {
        let mut idle = self.idle.lock().unwrap_or_else(|e| e.into_inner());
        let since = idle.map_or(Duration::ZERO, |t| now.duration_since(t));
        *idle = Some(now);
        let mut s = self.lock();
        let samples = since.min(UNHEARD_MAX).as_secs_f64() / s.step * f64::from(SPU_INTERNAL_RATE);
        for _ in 0..samples.round() as u32 {
            s.next_frame();
        }
    }

    /// The same output with no device: the mix core every control method
    /// drives, and nothing pulling frames from it. For a native host that
    /// runs headless (a parity driver comparing the commands its routing
    /// issues) and must not open the machine's audio device.
    pub fn detached(device_rate: u32) -> Self {
        Self {
            stream: Mutex::new(None),
            lost: Arc::default(),
            tried: Mutex::default(),
            idle: Mutex::default(),
            state: Arc::new(Mutex::new(StreamResampler::new(device_rate))),
            device_rate,
            channels: 2,
        }
    }

    fn build_stream<S>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        state: Arc<Mutex<StreamResampler>>,
        channels: u16,
        lost: Arc<AtomicBool>,
    ) -> Result<cpal::Stream>
    where
        S: cpal::SizedSample + Sample,
    {
        let stream = device.build_output_stream::<S, _, _>(
            config,
            move |out: &mut [S], _: &cpal::OutputCallbackInfo| {
                // Recover from a poisoned lock rather than panicking on the
                // audio thread (matches `AudioOut::lock`); a poisoned guard
                // still yields a usable resampler, just with stale state.
                let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
                let chans = channels as usize;
                let frames = out.len() / chans;
                for f in 0..frames {
                    // The host downmix (`downmix_mono`) is applied inside
                    // `next_frame`, shared with the browser backend.
                    let (l, r) = s.next_frame();
                    // Mono device: average. Stereo+: feed L/R, dup any
                    // surround channels with the dominant side.
                    if chans == 1 {
                        let mono = ((l as i32 + r as i32) / 2) as i16;
                        out[f] = S::from_i16(mono);
                    } else {
                        out[f * chans] = S::from_i16(l);
                        out[f * chans + 1] = S::from_i16(r);
                        for c in 2..chans {
                            let pick = if c % 2 == 0 { l } else { r };
                            out[f * chans + c] = S::from_i16(pick);
                        }
                    }
                }
            },
            move |err| {
                log::error!("audio output error: {err}");
                if matches!(
                    err.kind(),
                    cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::StreamInvalidated
                ) {
                    lost.store(true, Ordering::Relaxed);
                }
            },
            None,
        )?;
        Ok(stream)
    }

    /// Lock the shared state, recovering from poisoning instead of panicking.
    /// The `state` mutex is also held inside the real-time cpal callback, so a
    /// panic while it is held would poison it; recovering keeps a single fault
    /// from cascading into every subsequent lock. On the unpoisoned path this
    /// is identical to `self.state.lock().unwrap()`.
    fn lock(&self) -> std::sync::MutexGuard<'_, StreamResampler> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Convenience: play `pcm` (mono i16, at `input_rate`) as a one-shot.
    /// Synthesises a single SPU-ADPCM-shaped pseudo-block by injecting the
    /// PCM as a "raw" voice that bypasses the ADPCM stage.
    ///
    /// NOTE: this path is for the asset viewer's "preview decoded VAG WAV
    /// without re-encoding" use case. The full SPU mixer is the production
    /// path; see [`AudioSink::with_spu`] for that.
    pub fn play_pcm_mono(&self, pcm: Vec<i16>, input_rate: u32) {
        let mut s = self.lock();
        // Use voice 0 as the dedicated preview slot. Park the PCM at a
        // fixed SPU-RAM region by re-encoding into ADPCM blocks first.
        let blocks = pcm_to_silence_padded_adpcm(&pcm);
        s.spu.ram.write_at(0x1000, &blocks);
        // Pitch: pcm is at `input_rate`, SPU plays at 44_100. step = input/44100.
        let pitch = ((input_rate as u64 * PITCH_UNITY as u64) / SPU_INTERNAL_RATE as u64)
            .min(0x3FFF) as u16;
        {
            let v = &mut s.spu.voices[0];
            v.start_addr = 0x1000;
            v.loop_addr = None;
            v.pitch = pitch.max(1);
            v.vol_left = 0x3FFF;
            v.vol_right = 0x3FFF;
            v.adsr_cfg = AdsrConfig::default();
        }
        // Split borrow: `voices` and `ram` are disjoint fields of `Spu`,
        // so referencing them via the same destructure lets the borrow
        // checker prove no aliasing.
        let spu::Spu {
            ref mut voices,
            ref ram,
            ..
        } = s.spu;
        voices[0].key_on(ram);
    }

    /// Stop the preview voice immediately (voice 0).
    pub fn stop(&self) {
        let mut s = self.lock();
        s.spu.voices[0].key_off();
    }
}

impl AudioSink for AudioOut {
    fn with_core<R>(&self, f: impl FnOnce(&mut StreamResampler) -> R) -> R {
        f(&mut self.lock())
    }
}

/// Convert raw PCM into a stream of "silence-filtered" SPU-ADPCM blocks
/// that decode to (approximately) the original samples.
///
/// The trick: filter=0 / shift=0 / nibble = `(pcm[i] >> 12) & 0xF` decodes
/// (per `psx_xa::F0[0]=0`) to exactly `(nibble_signed << 12)`. So if we
/// encode the top 4 bits of each sample, the decoder reproduces the top
/// 4 bits - a coarse but functional preview. Good enough for "does sample
/// N play and at the right pitch?"
///
/// For full-fidelity playback we'd round-trip through real ADPCM encoding,
/// but that's another module worth of code; preview path keeps it simple.
pub(crate) fn pcm_to_silence_padded_adpcm(pcm: &[i16]) -> Vec<u8> {
    if pcm.is_empty() {
        return vec![0u8; BLOCK_BYTES * 2]; // empty + end block
    }
    let n_full = pcm.len() / SAMPLES_PER_BLOCK;
    let leftover = pcm.len() % SAMPLES_PER_BLOCK;
    let n_blocks = n_full + if leftover > 0 { 1 } else { 0 };
    let mut out = vec![0u8; (n_blocks + 1) * BLOCK_BYTES];

    for b in 0..n_blocks {
        let off = b * BLOCK_BYTES;
        out[off] = 0x00; // filter=0, shift=0
        out[off + 1] = 0x00; // no flags
        for i in 0..SAMPLES_PER_BLOCK {
            let sample_idx = b * SAMPLES_PER_BLOCK + i;
            let s = pcm.get(sample_idx).copied().unwrap_or(0);
            // Quantise to top 4 bits, signed.
            let q = ((s >> 12) & 0xF) as u8;
            let byte_off = off + 2 + (i / 2);
            if i % 2 == 0 {
                out[byte_off] = (out[byte_off] & 0xF0) | q;
            } else {
                out[byte_off] = (out[byte_off] & 0x0F) | (q << 4);
            }
        }
    }
    // Terminator block: end+repeat clear, but flag.end set so voice stops.
    let last = n_blocks * BLOCK_BYTES;
    out[last] = 0x00;
    out[last + 1] = 0x01; // end flag, no repeat
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game started with nothing to play on finds a device plugged in later,
    /// and its mix has kept time until then.
    #[test]
    fn an_output_with_no_device_keeps_time_and_goes_on_trying() {
        let out = AudioOut::detached(44_100);
        out.lost.store(true, Ordering::Relaxed);
        out.play_xa(
            vec![0; 37_800 * 4],
            37_800,
            psx_xa::Channels::Mono,
            false,
            0x4000,
        );
        let start = Instant::now();
        let mut tries = 0;
        for f in 0..180 {
            out.recover_with(start + Duration::from_micros(f * 16_667), || {
                tries += 1;
                Err(anyhow!("none"))
            });
        }
        assert_eq!(tries, 2);
        let secs = out.xa_cursor_secs().expect("still playing");
        assert!((secs - 179.0 / 60.0).abs() < 0.02, "{secs}");
    }

    /// A device that went is looked for again until there is one: the first
    /// failure does not end it, and a frame loop does not try every frame.
    #[test]
    fn a_lost_device_is_tried_again_until_one_opens() {
        let out = AudioOut::detached(44_100);
        let start = Instant::now();
        let tries = |from: u32, to: u32| {
            let n = std::cell::Cell::new(0);
            for f in from..to {
                out.recover_with(start + Duration::from_millis(u64::from(f) * 16), || {
                    n.set(n.get() + 1);
                    Err(anyhow!("none"))
                });
            }
            n.get()
        };
        assert_eq!(tries(0, 600), 0, "nothing to do while the device stands");
        out.lost.store(true, Ordering::Relaxed);
        assert_eq!(tries(600, 1200), 5, "9.6 s of frames");
        assert!(out.device_lost());
    }
}

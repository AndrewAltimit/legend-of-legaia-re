//! From-scratch PSX SPU reverb.
//!
//! Faithful register-driven port of the documented hardware reverb network
//! (the SPU "Reverb Formula": per-22050 Hz-step same-side / different-side
//! IIR reflections, a 4-tap comb early-echo, and two all-pass stages, run
//! over a work buffer at the top of SPU RAM). This replaces the earlier
//! single-tap perceptual delay: the wet tail now has the real comb/all-pass
//! colouration the retail modes produce, so Spirit Arts and echo cues sound
//! like the hardware rather than a flat slap-back.
//!
//! The per-mode register sets are the standard libspu reverb-type presets.
//! Those are public PlayStation hardware-reference constants (the same
//! tables every open SPU emulator ships) - hardware documentation, not Sony
//! game data - so they live in the engine, not behind the disc gate.
//!
//! ## Model boundaries
//!
//! - The hardware runs reverb at 22050 Hz behind a 39-tap half-band FIR on
//!   both sides of the network: the 44.1 kHz send is low-passed and
//!   decimated into the tank, and the tank's output is zero-stuffed back up
//!   to 44.1 kHz through the same kernel ([`RESAMPLE_TAPS`], the published
//!   SPU hardware-reference coefficients). The port runs that filter, so
//!   send content above 11 kHz is removed before the tank instead of folding
//!   back into the audible band, and the wet output is interpolated rather
//!   than held.
//! - Output volume (`vLOUT` / `vROUT`) is not part of the mode preset on
//!   real hardware (libspu sets it separately via `SsUtSetReverbDepth`). The
//!   engine only tracks the mode byte, so a fixed depth is applied; override
//!   it with [`Reverb::set_output_volume`].
//!
//! Set per-voice routing with [`crate::spu::voice::Voice::set_reverb_send`]
//! (libspu `SpuSetVoiceReverb` analogue) and select the active mode via
//! [`super::Spu::set_reverb_mode`]. See `docs/subsystems/audio/libspu.md`.

/// Standard PSX SPU reverb modes. Names + ordering match libspu's
/// `SpuReverbAttr.mode` byte (`SPU_REV_MODE_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReverbMode {
    /// Reverb disabled - voices with `reverb_send` produce no echo.
    Off,
    /// Small room.
    Room,
    /// Studio A (small studio).
    StudioA,
    /// Studio B (medium studio).
    StudioB,
    /// Studio C (large studio).
    StudioC,
    /// Concert hall.
    Hall,
    /// Space echo.
    Space,
    /// Echo (near-infinite feedback).
    Echo,
    /// One-shot delay.
    Delay,
    /// Pipe (half echo).
    Pipe,
}

impl ReverbMode {
    /// Decode from a libspu-style mode byte. Out-of-range values map to
    /// [`ReverbMode::Off`] to keep the engine silent rather than panic.
    pub fn from_byte(b: u8) -> Self {
        match b {
            0 => ReverbMode::Off,
            1 => ReverbMode::Room,
            2 => ReverbMode::StudioA,
            3 => ReverbMode::StudioB,
            4 => ReverbMode::StudioC,
            5 => ReverbMode::Hall,
            6 => ReverbMode::Space,
            7 => ReverbMode::Echo,
            8 => ReverbMode::Delay,
            9 => ReverbMode::Pipe,
            _ => ReverbMode::Off,
        }
    }

    /// The nine non-`Off` reverb modes, in `preset()` index order.
    pub const ALL: [ReverbMode; 9] = [
        ReverbMode::Room,
        ReverbMode::StudioA,
        ReverbMode::StudioB,
        ReverbMode::StudioC,
        ReverbMode::Hall,
        ReverbMode::Space,
        ReverbMode::Echo,
        ReverbMode::Delay,
        ReverbMode::Pipe,
    ];

    /// Identify which standard preset a raw reverb-register block (the 32
    /// SPU registers `0x1F801DC0..0x1F801DFF` in hardware order) corresponds
    /// to. Returns the mode whose preset matches the identity registers
    /// exactly, or `None` if the block matches no standard preset (a
    /// custom/edited reverb or a non-reverb capture). The trailing
    /// `vLIN`/`vRIN` input-volume registers (indices 30/31) are *not* part of
    /// the preset identity - they are set separately by `SsUtSetReverbDepth` -
    /// so they are excluded from the comparison.
    pub fn identify(regs: &[u16; 32]) -> Option<ReverbMode> {
        Self::ALL
            .into_iter()
            .find(|m| m.preset().is_some_and(|p| p.regs[..30] == regs[..30]))
    }

    /// Per-register mismatch count to each preset, for diagnosing a near-miss
    /// when [`Self::identify`] returns `None`. Returns `(mode,
    /// mismatched_register_count)` for every standard preset, sorted
    /// closest-first. Compares the 30 identity registers (excludes
    /// `vLIN`/`vRIN`).
    pub fn closest(regs: &[u16; 32]) -> Vec<(ReverbMode, usize)> {
        let mut v: Vec<(ReverbMode, usize)> = Self::ALL
            .into_iter()
            .filter_map(|m| {
                let p = m.preset()?;
                let n = (0..30).filter(|&i| p.regs[i] != regs[i]).count();
                Some((m, n))
            })
            .collect();
        v.sort_by_key(|&(_, n)| n);
        v
    }

    /// The mode's 32 reverb registers in the SPU's own order
    /// (`0x1F801DC0..0x1F801DFE`) and its work area's length in bytes; `None`
    /// for [`ReverbMode::Off`].
    pub fn registers(self) -> Option<([u16; 32], u32)> {
        self.preset().map(|p| (p.regs, p.size))
    }

    /// Resolve the hardware preset: work-area byte size + the 32 reverb
    /// registers in SPU layout order. `None` for [`ReverbMode::Off`] (the
    /// network is bypassed).
    fn preset(self) -> Option<&'static Preset> {
        let idx = match self {
            ReverbMode::Off => return None,
            ReverbMode::Room => 0,
            ReverbMode::StudioA => 1,
            ReverbMode::StudioB => 2,
            ReverbMode::StudioC => 3,
            ReverbMode::Hall => 4,
            ReverbMode::Space => 5,
            ReverbMode::Echo => 6,
            ReverbMode::Delay => 7,
            ReverbMode::Pipe => 8,
        };
        Some(&PRESETS[idx])
    }
}

/// A reverb preset: SPU-RAM work-area size in bytes + the 32 reverb
/// registers in the hardware's `0x1F801DC0..0x1F801DFE` order (with the two
/// APF displacement registers leading, matching the documented preset rows).
struct Preset {
    /// Work-area size in bytes. `mBASE = 0x80000 - size`.
    size: u32,
    /// `[dAPF1, dAPF2, vIIR, vCOMB1, vCOMB2, vCOMB3, vCOMB4, vWALL, vAPF1,
    /// vAPF2, mLSAME, mRSAME, mLCOMB1, mRCOMB1, mLCOMB2, mRCOMB2, dLSAME,
    /// dRSAME, mLDIFF, mRDIFF, mLCOMB3, mRCOMB3, mLCOMB4, mRCOMB4, dLDIFF,
    /// dRDIFF, mLAPF1, mRAPF1, mLAPF2, mRAPF2, vLIN, vRIN]`. Address-type
    /// registers are in 8-byte units; volume-type registers are signed
    /// Q15 (used `as i16`).
    regs: [u16; 32],
}

// Standard libspu reverb-type presets (public hardware-reference values).
// Order here matches `ReverbMode::preset` indices, NOT the mode byte.
#[rustfmt::skip]
static PRESETS: [Preset; 9] = [
    // Room
    Preset { size: 0x26C0, regs: [
        0x007D, 0x005B, 0x6D80, 0x54B8, 0xBED0, 0x0000, 0x0000, 0xBA80,
        0x5800, 0x5300, 0x04D6, 0x0333, 0x03F0, 0x0227, 0x0374, 0x01EF,
        0x0334, 0x01B5, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000,
        0x0000, 0x0000, 0x01B4, 0x0136, 0x00B8, 0x005C, 0x8000, 0x8000,
    ]},
    // Studio A (small)
    Preset { size: 0x1F40, regs: [
        0x0033, 0x0025, 0x70F0, 0x4FA8, 0xBCE0, 0x4410, 0xC0F0, 0x9C00,
        0x5280, 0x4EC0, 0x03E4, 0x031B, 0x03A4, 0x02AF, 0x0372, 0x0266,
        0x031C, 0x025D, 0x025C, 0x018E, 0x022F, 0x0135, 0x01D2, 0x00B7,
        0x018F, 0x00B5, 0x00B4, 0x0080, 0x004C, 0x0026, 0x8000, 0x8000,
    ]},
    // Studio B (medium)
    Preset { size: 0x4840, regs: [
        0x00B1, 0x007F, 0x70F0, 0x4FA8, 0xBCE0, 0x4510, 0xBEF0, 0xB4C0,
        0x5280, 0x4EC0, 0x0904, 0x076B, 0x0824, 0x065F, 0x07A2, 0x0616,
        0x076C, 0x05ED, 0x05EC, 0x042E, 0x050F, 0x0305, 0x0462, 0x02B7,
        0x042F, 0x0265, 0x0264, 0x01B2, 0x0100, 0x0080, 0x8000, 0x8000,
    ]},
    // Studio C (large)
    Preset { size: 0x6FE0, regs: [
        0x00E3, 0x00A9, 0x6F60, 0x4FA8, 0xBCE0, 0x4510, 0xBEF0, 0xA680,
        0x5680, 0x52C0, 0x0DFB, 0x0B58, 0x0D09, 0x0A3C, 0x0BD9, 0x0973,
        0x0B59, 0x08DA, 0x08D9, 0x05E9, 0x07EC, 0x04B0, 0x06EF, 0x03D2,
        0x05EA, 0x031D, 0x031C, 0x0238, 0x0154, 0x00AA, 0x8000, 0x8000,
    ]},
    // Hall
    Preset { size: 0xADE0, regs: [
        0x01A5, 0x0139, 0x6000, 0x5000, 0x4C00, 0xB800, 0xBC00, 0xC000,
        0x6000, 0x5C00, 0x15BA, 0x11BB, 0x14C2, 0x10BD, 0x11BC, 0x0DC1,
        0x11C0, 0x0DC3, 0x0DC0, 0x09C1, 0x0BC4, 0x07C1, 0x0A00, 0x06CD,
        0x09C2, 0x05C1, 0x05C0, 0x041A, 0x0274, 0x013A, 0x8000, 0x8000,
    ]},
    // Space echo
    Preset { size: 0xF6C0, regs: [
        0x033D, 0x0231, 0x7E00, 0x5000, 0xB400, 0xB000, 0x4C00, 0xB000,
        0x6000, 0x5400, 0x1ED6, 0x1A31, 0x1D14, 0x183B, 0x1BC2, 0x16B2,
        0x1A32, 0x15EF, 0x15EE, 0x1055, 0x1334, 0x0F2D, 0x11F6, 0x0C5D,
        0x1056, 0x0AE1, 0x0AE0, 0x07A2, 0x0464, 0x0232, 0x8000, 0x8000,
    ]},
    // Echo (near-infinite feedback)
    Preset { size: 0x18040, regs: [
        0x0001, 0x0001, 0x7FFF, 0x7FFF, 0x0000, 0x0000, 0x0000, 0x8100,
        0x0000, 0x0000, 0x1FFF, 0x0FFF, 0x1005, 0x0005, 0x0000, 0x0000,
        0x1005, 0x0005, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000,
        0x0000, 0x0000, 0x1004, 0x1002, 0x0004, 0x0002, 0x8000, 0x8000,
    ]},
    // Delay (one-shot echo)
    Preset { size: 0x18040, regs: [
        0x0001, 0x0001, 0x7FFF, 0x7FFF, 0x0000, 0x0000, 0x0000, 0x0000,
        0x0000, 0x0000, 0x1FFF, 0x0FFF, 0x1005, 0x0005, 0x0000, 0x0000,
        0x1005, 0x0005, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000,
        0x0000, 0x0000, 0x1004, 0x1002, 0x0004, 0x0002, 0x8000, 0x8000,
    ]},
    // Pipe (half echo)
    Preset { size: 0x3C00, regs: [
        0x0017, 0x0013, 0x70F0, 0x4FA8, 0xBCE0, 0x4510, 0xBEF0, 0x8500,
        0x5F80, 0x54C0, 0x0371, 0x02AF, 0x02E5, 0x01DF, 0x02B0, 0x01D7,
        0x0358, 0x026A, 0x01D6, 0x011E, 0x012D, 0x00B1, 0x011F, 0x0059,
        0x01A0, 0x00E3, 0x0058, 0x0040, 0x0028, 0x0014, 0x8000, 0x8000,
    ]},
];

// Register indices into `Preset::regs`.
const DAPF1: usize = 0;
const DAPF2: usize = 1;
const VIIR: usize = 2;
const VCOMB1: usize = 3;
const VCOMB2: usize = 4;
const VCOMB3: usize = 5;
const VCOMB4: usize = 6;
const VWALL: usize = 7;
const VAPF1: usize = 8;
const VAPF2: usize = 9;
const MLSAME: usize = 10;
const MRSAME: usize = 11;
const MLCOMB1: usize = 12;
const MRCOMB1: usize = 13;
const MLCOMB2: usize = 14;
const MRCOMB2: usize = 15;
const DLSAME: usize = 16;
const DRSAME: usize = 17;
const MLDIFF: usize = 18;
const MRDIFF: usize = 19;
const MLCOMB3: usize = 20;
const MRCOMB3: usize = 21;
const MLCOMB4: usize = 22;
const MRCOMB4: usize = 23;
const DLDIFF: usize = 24;
const DRDIFF: usize = 25;
const MLAPF1: usize = 26;
const MRAPF1: usize = 27;
const MLAPF2: usize = 28;
const MRAPF2: usize = 29;
const VLIN: usize = 30;
const VRIN: usize = 31;

/// Default reverb output volume (`vLOUT`/`vROUT`) when the host hasn't set a
/// depth. Roughly half-scale Q15 - audible without swamping the dry signal.
const DEFAULT_OUTPUT_VOL: i16 = 0x4000;

/// The depth retail actually runs. `vLOUT` and `vROUT` both read `0x3264`
/// on every frame of a per-vsync PCSX-Redux capture of a town scene (SPU
/// registers `0x1F801D84`/`0x86`), and the same pair comes back from the
/// mednafen save-state corpus. It is *not* part of a reverb mode preset -
/// libspu writes it separately through `SsUtSetReverbDepth` - so matching the
/// Studio C coefficient block says nothing about it.
pub const RETAIL_OUTPUT_VOL: i16 = 0x3264;

/// `(a * vol) / 0x8000`, the SPU's reverb multiply. `vol` is signed Q15, so
/// `0x8000` (= -1.0) inverts phase exactly as the hardware does.
#[inline]
fn rmul(a: i32, vol: u16) -> i32 {
    (a * (vol as i16 as i32)) >> 15
}

/// Saturate an accumulator to the SPU's signed 16-bit range.
#[inline]
fn sat(v: i32) -> i16 {
    v.clamp(i16::MIN as i32, i16::MAX as i32) as i16
}

/// Faithful PSX reverb processor: a recirculating work buffer driven by the
/// active mode's register set.
#[derive(Clone)]
pub struct Reverb {
    pub mode: ReverbMode,
    /// Work buffer, one `i16` per halfword of the mode's work area. Empty
    /// for [`ReverbMode::Off`].
    buf: Vec<i16>,
    /// Work-area size in halfwords (`buf.len()`), cached for the wrap math.
    size_hw: i32,
    /// Current buffer position, a halfword index in `0..size_hw`.
    cur: i32,
    /// Active register set (resolved preset). Empty for `Off`.
    regs: [u16; 32],
    /// Output volume (`vLOUT`/`vROUT`), signed Q15.
    out_vol_l: i16,
    out_vol_r: i16,
    /// 44.1 kHz -> 22.05 kHz decimation toggle.
    run_phase: bool,
    /// 44.1 kHz send history the down-sampling FIR reads, per channel
    /// (`[0]` left, `[1]` right); [`Self::in_pos`] is the oldest sample.
    in_hist: [[i16; RESAMPLE_IN_LEN]; 2],
    /// Write cursor into [`Self::in_hist`].
    in_pos: usize,
    /// 22.05 kHz wet-output history the up-sampling FIR reads.
    out_hist: [[i16; RESAMPLE_OUT_LEN]; 2],
    /// Write cursor into [`Self::out_hist`].
    out_pos: usize,
    /// The buffer cells the last [`Self::tick`] stored, for a caller that
    /// keeps the work area's bytes beside sound RAM
    /// ([`super::ram::TailAlias`]).
    wrote: [usize; 8],
    wrote_len: usize,
}

/// The non-zero even taps of the SPU's reverb resampler, a 39-tap half-band
/// FIR whose odd taps are zero except the centre ([`RESAMPLE_CENTRE`]).
/// Symmetric; with the centre they sum to `0x7FFE`, unity in Q15. Public SPU
/// hardware-reference constants (the "SPU Reverb Formula" resampler table),
/// not game data.
const RESAMPLE_TAPS: [i32; 20] = [
    -0x0001, 0x0002, -0x000A, 0x0023, -0x0067, 0x010A, -0x0268, 0x0534, -0x0B90, 0x2806, 0x2806,
    -0x0B90, 0x0534, -0x0268, 0x010A, -0x0067, 0x0023, -0x000A, 0x0002, -0x0001,
];
/// The centre tap, the one non-zero odd tap of the 39.
const RESAMPLE_CENTRE: i32 = 0x4000;
/// Down-sampler span in 44.1 kHz samples.
pub const RESAMPLE_IN_LEN: usize = 39;
/// Up-sampler span in 22.05 kHz samples (the even taps alone).
pub const RESAMPLE_OUT_LEN: usize = 20;

/// 44.1 -> 22.05 kHz: the 39-tap kernel over the send history, where
/// `hist[(oldest + k) % 39]` is the `k`-th oldest sample.
fn downsample(hist: &[i16; RESAMPLE_IN_LEN], oldest: usize) -> i16 {
    let at = |k: usize| hist[(oldest + k) % RESAMPLE_IN_LEN] as i32;
    let mut acc = RESAMPLE_CENTRE * at(19);
    for (i, &c) in RESAMPLE_TAPS.iter().enumerate() {
        acc += c * at(i * 2);
    }
    sat(acc >> 15)
}

/// 22.05 -> 44.1 kHz over the zero-stuffed stream. The tick that steps the
/// network reads the interpolated phase, where the even taps meet the samples
/// at gain 2, centred between the window's middle two; the tick after it reads
/// the sample phase, where only the centre tap meets a sample and the stuffing
/// gain of 2 makes it unity, so the later of those two passes through.
fn upsample(hist: &[i16; RESAMPLE_OUT_LEN], oldest: usize, interpolate: bool) -> i16 {
    let at = |k: usize| hist[(oldest + k) % RESAMPLE_OUT_LEN] as i32;
    if !interpolate {
        return at(RESAMPLE_OUT_LEN / 2) as i16;
    }
    let mut acc = 0i32;
    for (i, &c) in RESAMPLE_TAPS.iter().enumerate() {
        acc += c * at(i);
    }
    sat(acc >> 14)
}

impl std::fmt::Debug for Reverb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reverb")
            .field("mode", &self.mode)
            .field("size_hw", &self.size_hw)
            .field("cur", &self.cur)
            .finish()
    }
}

impl Reverb {
    pub fn new(mode: ReverbMode) -> Self {
        let mut r = Self {
            mode: ReverbMode::Off,
            buf: Vec::new(),
            size_hw: 0,
            cur: 0,
            regs: [0; 32],
            out_vol_l: DEFAULT_OUTPUT_VOL,
            out_vol_r: DEFAULT_OUTPUT_VOL,
            run_phase: false,
            in_hist: [[0; RESAMPLE_IN_LEN]; 2],
            in_pos: 0,
            out_hist: [[0; RESAMPLE_OUT_LEN]; 2],
            out_pos: 0,
            wrote: [0; 8],
            wrote_len: 0,
        };
        r.set_mode(mode);
        r
    }

    /// Reconfigure the active mode. The work buffer is resized + cleared and
    /// any in-flight wet tail is dropped (matching the retail
    /// `SpuSetReverbModeParam` -> work-area zero-fill).
    pub fn set_mode(&mut self, mode: ReverbMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.cur = 0;
        self.run_phase = false;
        self.in_hist = [[0; RESAMPLE_IN_LEN]; 2];
        self.in_pos = 0;
        self.out_hist = [[0; RESAMPLE_OUT_LEN]; 2];
        self.out_pos = 0;
        match mode.preset() {
            None => {
                self.buf = Vec::new();
                self.size_hw = 0;
                self.regs = [0; 32];
            }
            Some(p) => {
                let size_hw = (p.size / 2) as usize;
                self.buf = vec![0i16; size_hw];
                self.size_hw = size_hw as i32;
                self.regs = p.regs;
            }
        }
    }

    /// Empty the tank and both resampler histories, keeping the mode: the
    /// wet tail of whatever was sent ends here. Engine-only (a scene switch's
    /// cut, [`crate::AudioSink::fade_to_silence`]).
    pub fn clear_tail(&mut self) {
        self.buf.iter_mut().for_each(|h| *h = 0);
        self.in_hist = [[0; RESAMPLE_IN_LEN]; 2];
        self.out_hist = [[0; RESAMPLE_OUT_LEN]; 2];
    }

    /// Override the reverb output volume (`vLOUT`/`vROUT`, signed Q15). The
    /// engine's mode byte doesn't carry depth; the host can set it from the
    /// retail `REVERB_VOL_L/R` registers if it has them.
    pub fn set_output_volume(&mut self, left: i16, right: i16) {
        self.out_vol_l = left;
        self.out_vol_r = right;
    }

    /// Stand the network where a retail capture has it: the tank's bytes (the
    /// work area, from its base), the buffer position, whether the next tick
    /// runs a step, and the two resampler histories, oldest first.
    pub fn resume(
        &mut self,
        tank: &[i16],
        cur: i32,
        steps_next_tick: bool,
        send_hist: [&[i16; RESAMPLE_IN_LEN]; 2],
        wet_hist: [&[i16; RESAMPLE_OUT_LEN]; 2],
    ) {
        let n = self.buf.len().min(tank.len());
        self.buf[..n].copy_from_slice(&tank[..n]);
        self.cur = cur.rem_euclid(self.size_hw.max(1));
        self.run_phase = !steps_next_tick;
        self.in_pos = 0;
        self.out_pos = 0;
        for lr in 0..2 {
            self.in_hist[lr] = *send_hist[lr];
            self.out_hist[lr] = *wet_hist[lr];
        }
    }

    /// Current reverb output volume `(vLOUT, vROUT)` - the depth the host
    /// last installed, or [`RETAIL_OUTPUT_VOL`] / [`DEFAULT_OUTPUT_VOL`].
    pub fn output_volume(&self) -> (i16, i16) {
        (self.out_vol_l, self.out_vol_r)
    }

    /// Work-area base address in SPU-RAM bytes (`mBASE * 8` on hardware):
    /// `0x80000 - size`, since the tank always sits at the top of SPU RAM.
    /// `0` when the mode is [`ReverbMode::Off`] (no work area at all), which
    /// is how retail's `mBASE` reads with reverb disabled.
    pub fn work_area_base_bytes(&self) -> u32 {
        match self.mode.preset() {
            None => 0,
            Some(p) => 0x8_0000u32.saturating_sub(p.size),
        }
    }

    /// Resolve an absolute buffer index from a halfword offset relative to
    /// the current position, wrapped within the work area.
    #[inline]
    fn idx(&self, off_hw: i32) -> usize {
        (self.cur + off_hw).rem_euclid(self.size_hw) as usize
    }

    /// Note that the step stored buffer cell `i` ([`Self::last_writes`]).
    #[inline]
    fn note_write(&mut self, i: usize) {
        if self.wrote_len < self.wrote.len() {
            self.wrote[self.wrote_len] = i;
            self.wrote_len += 1;
        }
    }

    /// The work area, one `i16` a halfword from its base (`mBASE`).
    pub fn work_area(&self) -> &[i16] {
        &self.buf
    }

    /// The cells the last [`Self::tick`] stored, with their values.
    pub fn last_writes(&self) -> impl Iterator<Item = (usize, i16)> + '_ {
        self.wrote[..self.wrote_len]
            .iter()
            .map(|&i| (i, self.buf[i]))
    }

    /// Store bytes into the work area from its base, as a sample transfer
    /// that runs past `mBASE` does: the network then reads them as its own.
    pub fn poke_bytes(&mut self, bytes: &[u8]) {
        for (cell, pair) in self.buf.iter_mut().zip(bytes.as_chunks::<2>().0) {
            *cell = i16::from_le_bytes(*pair);
        }
    }

    /// Register value (8-byte units) as a halfword offset relative to `cur`.
    #[inline]
    fn off(&self, reg: usize) -> i32 {
        self.regs[reg] as i32 * 4
    }

    /// Run one 22.05 kHz reverb step over the work buffer: the left channel's
    /// network, then the right's, on one buffer position. Returns the two
    /// all-pass outputs before the output volume, which [`Self::tick`]
    /// applies after the up-sampler, as the hardware's mix does.
    ///
    /// The arithmetic is the hardware's decomposition, not the textbook
    /// `(a * b) >> 15` formula: every product is taken `>> 14` and each sum
    /// of two halved with `>> 1`, the IIR's `(in - prev) * vIIR + prev` is
    /// split into `in * vIIR + prev * (0x8000 - vIIR)`, and the comb sum stays
    /// an unclamped 32-bit accumulator folded into the first all-pass. The two
    /// agree on any loud signal; they part where the network decays, because
    /// a floored `(-1 * c) >> 15` is `-1` for every positive `c` and the
    /// textbook IIR holds a tank of `-1`s forever, a constant `-1` on the
    /// output. Retail's network reaches `0` (`minigame_muscle_dome`, every
    /// voice silent: mednafen's recording reads exactly `0` from `0.5` s on,
    /// where the textbook network sat on `-1` indefinitely).
    fn step(&mut self, in_l: i16, in_r: i16) -> (i16, i16) {
        /// `(a * b) >> 14`, the network's product.
        #[inline]
        fn m14(a: i32, b: u16) -> i32 {
            (a * (b as i16 as i32)) >> 14
        }
        /// The all-pass coefficient negated, `-0x8000` saturating to `0x7FFF`.
        #[inline]
        fn neg(v: u16) -> u16 {
            if v as i16 == i16::MIN {
                0x7FFF
            } else {
                (v as i16).wrapping_neg() as u16
            }
        }
        /// `prev * (0x8000 - vIIR)`, the IIR's history term; `0x10000` does
        /// not fit the coefficient, so `vIIR = -0x8000` is a 17-bit `-0x10000`.
        #[inline]
        fn iiasm(alpha: u16, prev: i32) -> i32 {
            if alpha as i16 == i16::MIN {
                if prev == i16::MIN as i32 {
                    0
                } else {
                    prev * -0x1_0000
                }
            } else {
                prev * (0x8000 - alpha as i16 as i32)
            }
        }

        let r = self.regs;
        let mut out = [0i16; 2];
        // Per channel: (input, input coefficient, same-side source,
        // different-side source, same / different destinations, the four comb
        // taps, the two all-pass destinations).
        let chans = [
            (
                in_l,
                VLIN,
                DLSAME,
                DRDIFF,
                MLSAME,
                MLDIFF,
                [MLCOMB1, MLCOMB2, MLCOMB3, MLCOMB4],
                MLAPF1,
                MLAPF2,
            ),
            (
                in_r,
                VRIN,
                DRSAME,
                DLDIFF,
                MRSAME,
                MRDIFF,
                [MRCOMB1, MRCOMB2, MRCOMB3, MRCOMB4],
                MRAPF1,
                MRAPF2,
            ),
        ];
        for (lr, &(input, vin, src_a, src_b, dest_a, dest_b, combs, apf1, apf2)) in
            chans.iter().enumerate()
        {
            let rd = |s: &Self, off: i32| s.buf[s.idx(off)] as i32;
            let down = m14(input as i32, r[vin]);
            let in_a = sat((m14(rd(self, self.off(src_a)), r[VWALL]) + down) >> 1) as i32;
            let in_b = sat((m14(rd(self, self.off(src_b)), r[VWALL]) + down) >> 1) as i32;
            let iir_a = sat((m14(in_a, r[VIIR])
                + (iiasm(r[VIIR], rd(self, self.off(dest_a) - 1)) >> 14))
                >> 1);
            let iir_b = sat((m14(in_b, r[VIIR])
                + (iiasm(r[VIIR], rd(self, self.off(dest_b) - 1)) >> 14))
                >> 1);
            let i = self.idx(self.off(dest_a));
            self.buf[i] = iir_a;
            self.note_write(i);
            let i = self.idx(self.off(dest_b));
            self.buf[i] = iir_b;
            self.note_write(i);

            let acc: i32 = combs
                .iter()
                .zip([VCOMB1, VCOMB2, VCOMB3, VCOMB4])
                .map(|(&m, v)| m14(rd(self, self.off(m)), r[v]))
                .sum();
            let fb_a = rd(self, self.off(apf1) - self.regs[DAPF1] as i32 * 4);
            let fb_b = rd(self, self.off(apf2) - self.regs[DAPF2] as i32 * 4);
            let mda = sat((acc + m14(fb_a, neg(r[VAPF1]))) >> 1);
            let mdb = sat(fb_a + ((m14(mda as i32, r[VAPF1]) + m14(fb_b, neg(r[VAPF2]))) >> 1));
            let ivb = sat(fb_b + rmul(mdb as i32, r[VAPF2]));
            let i = self.idx(self.off(apf1));
            self.buf[i] = mda;
            self.note_write(i);
            let i = self.idx(self.off(apf2));
            self.buf[i] = mdb;
            self.note_write(i);
            out[lr] = ivb;
        }

        // Advance the recirculating buffer position.
        self.cur += 1;
        if self.cur >= self.size_hw {
            self.cur = 0;
        }

        (out[0], out[1])
    }

    /// Push one stereo sample of *reverb send* signal into the processor and
    /// pull one stereo sample of *reverb wet* signal out, at the 44.1 kHz
    /// mixer rate. The caller mixes the wet output into the master alongside
    /// the dry signal. The network itself runs at 22.05 kHz behind the
    /// half-band resampler: every call feeds the down-sampler, every other
    /// call steps the network on its output, and every call reads one
    /// up-sampled wet sample.
    pub fn tick(&mut self, send_l: i16, send_r: i16) -> (i16, i16) {
        self.wrote_len = 0;
        if self.size_hw == 0 {
            return (0, 0);
        }
        self.in_hist[0][self.in_pos] = send_l;
        self.in_hist[1][self.in_pos] = send_r;
        self.in_pos = (self.in_pos + 1) % RESAMPLE_IN_LEN;
        self.run_phase = !self.run_phase;
        if self.run_phase {
            let in_l = downsample(&self.in_hist[0], self.in_pos);
            let in_r = downsample(&self.in_hist[1], self.in_pos);
            let (l, r) = self.step(in_l, in_r);
            self.out_hist[0][self.out_pos] = l;
            self.out_hist[1][self.out_pos] = r;
            self.out_pos = (self.out_pos + 1) % RESAMPLE_OUT_LEN;
        }
        // The history holds the network's own samples; the output volume
        // scales what the up-sampler makes of them (mednafen's `RUSB` holds
        // the same, so a resumed history needs no rescale).
        let interpolate = self.run_phase;
        let l = upsample(&self.out_hist[0], self.out_pos, interpolate) as i32;
        let r = upsample(&self.out_hist[1], self.out_pos, interpolate) as i32;
        (
            sat(rmul(l, self.out_vol_l as u16)),
            sat(rmul(r, self.out_vol_r as u16)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Off mode bypasses the network entirely.
    #[test]
    fn off_mode_is_silent() {
        let mut r = Reverb::new(ReverbMode::Off);
        for _ in 0..1000 {
            assert_eq!(r.tick(0x4000, 0x4000), (0, 0));
        }
    }

    /// A tank of `-1` residues with no send decays to silence: the hardware's
    /// `>> 14` / `>> 1` decomposition does not hold the floored `-1` the
    /// textbook `>> 15` reflection keeps forever (`minigame_muscle_dome`'s
    /// recording reads `0` half a second in).
    #[test]
    fn a_residue_tank_decays_to_silence() {
        let mut r = Reverb::new(ReverbMode::StudioC);
        r.set_output_volume(RETAIL_OUTPUT_VOL, RETAIL_OUTPUT_VOL);
        let tank = vec![-1i16; r.buf.len()];
        let send = [[-1i16; RESAMPLE_IN_LEN]; 2];
        let wet = [[-1i16; RESAMPLE_OUT_LEN]; 2];
        r.resume(&tank, 0, true, [&send[0], &send[1]], [&wet[0], &wet[1]]);
        // One second at 44.1 kHz is past the tank's longest tap many times.
        for _ in 0..44_100 {
            r.tick(0, 0);
        }
        for _ in 0..1000 {
            assert_eq!(r.tick(0, 0), (0, 0));
        }
    }

    /// Every preset resolves with a work-area size matching `mBASE`.
    #[test]
    fn presets_are_consistent() {
        for p in PRESETS.iter() {
            // Size is a whole number of halfwords and fits under 0x80000.
            assert_eq!(p.size % 2, 0);
            assert!(p.size < 0x80000);
            // mBASE in 8-byte units * 8 reconstructs the work-area base.
            let mbase = (0x80000 - p.size) / 8;
            assert_eq!(mbase * 8, 0x80000 - p.size);
        }
    }

    /// The tick that steps the network reads the interpolated phase and the tick
    /// after passes a sample through: a sample stepped on tick `t` comes back at
    /// the centre of the window ten steps on, on the tick after that step.
    #[test]
    fn the_up_sampler_passes_samples_on_the_tick_after_a_step() {
        let mut hist = [0i16; RESAMPLE_OUT_LEN];
        hist[RESAMPLE_OUT_LEN / 2] = 1000;
        assert_eq!(upsample(&hist, 0, false), 1000);
        let mut other = [0i16; RESAMPLE_OUT_LEN];
        other[RESAMPLE_OUT_LEN / 2 - 1] = 1000;
        assert_eq!(upsample(&other, 0, false), 0);
    }

    /// `identify` round-trips every preset's own register block to its mode.
    #[test]
    fn identify_round_trips_every_preset() {
        for m in ReverbMode::ALL {
            let regs = m.preset().unwrap().regs;
            assert_eq!(ReverbMode::identify(&regs), Some(m), "{m:?}");
            // `closest` ranks the true preset first with zero mismatches.
            let (best, n) = ReverbMode::closest(&regs)[0];
            assert_eq!(best, m);
            assert_eq!(n, 0);
        }
    }

    /// A register block that matches no preset is unidentified, and `closest`
    /// still ranks something. (Flip one identity register of Studio C.)
    #[test]
    fn identify_rejects_non_preset_block() {
        let mut regs = ReverbMode::StudioC.preset().unwrap().regs;
        regs[10] ^= 0x1; // perturb mLSAME
        assert_eq!(ReverbMode::identify(&regs), None);
        assert_eq!(ReverbMode::closest(&regs)[0], (ReverbMode::StudioC, 1));
    }

    /// The reverb-register block retail installs (captured from real
    /// mednafen save states across field / battle / summon scenes - all
    /// byte-identical) is the Studio C preset. This pins what the live engine
    /// must select to match retail's global reverb. See the C7-REVERB hunt.
    #[test]
    fn retail_reverb_block_is_studio_c() {
        let retail: [u16; 32] = [
            0x00E3, 0x00A9, 0x6F60, 0x4FA8, 0xBCE0, 0x4510, 0xBEF0, 0xA680, 0x5680, 0x52C0, 0x0DFB,
            0x0B58, 0x0D09, 0x0A3C, 0x0BD9, 0x0973, 0x0B59, 0x08DA, 0x08D9, 0x05E9, 0x07EC, 0x04B0,
            0x06EF, 0x03D2, 0x05EA, 0x031D, 0x031C, 0x0238, 0x0154, 0x00AA, 0x8000, 0x8000,
        ];
        assert_eq!(ReverbMode::identify(&retail), Some(ReverbMode::StudioC));
    }

    /// A sustained send produces a non-zero wet tail that stays inside the
    /// SPU's i16 range (no overflow, no silence).
    #[test]
    fn room_produces_bounded_wet_output() {
        let mut r = Reverb::new(ReverbMode::Room);
        let mut saw_output = false;
        // Run ~1 s of 44.1 kHz ticks with a steady drive.
        for _ in 0..44_100 {
            let (l, rr) = r.tick(0x2000, 0x2000);
            assert!((-0x8000..=0x7FFF).contains(&(l as i32)));
            assert!((-0x8000..=0x7FFF).contains(&(rr as i32)));
            if l != 0 || rr != 0 {
                saw_output = true;
            }
        }
        assert!(saw_output, "Room reverb produced no wet output");
    }

    /// An impulse into Hall leaves a decaying tail: energy long after the
    /// input stops is non-zero but bounded (the network recirculates).
    #[test]
    fn hall_impulse_leaves_a_tail() {
        let mut r = Reverb::new(ReverbMode::Hall);
        // One loud impulse, then silence.
        r.tick(0x7FFF, 0x7FFF);
        let mut peak = 0i32;
        for _ in 0..88_200 {
            let (l, rr) = r.tick(0, 0);
            peak = peak.max((l as i32).abs()).max((rr as i32).abs());
        }
        assert!(peak > 0, "Hall reverb produced no tail after an impulse");
    }

    /// The near-infinite Echo preset must stay bounded under a loud impulse
    /// (saturation, not runaway overflow / panic).
    #[test]
    fn echo_preset_stays_bounded() {
        let mut r = Reverb::new(ReverbMode::Echo);
        r.tick(0x7FFF, -0x7FFF);
        for _ in 0..200_000 {
            let (l, rr) = r.tick(0, 0);
            assert!((-0x8000..=0x7FFF).contains(&(l as i32)));
            assert!((-0x8000..=0x7FFF).contains(&(rr as i32)));
        }
    }

    /// Changing mode resizes + clears the buffer, dropping the old tail.
    #[test]
    fn mode_change_resets_buffer() {
        let mut r = Reverb::new(ReverbMode::Hall);
        for _ in 0..1000 {
            r.tick(0x4000, 0x4000);
        }
        r.set_mode(ReverbMode::Room);
        assert!(r.buf.iter().all(|&s| s == 0));
        assert_eq!(r.cur, 0);
    }

    /// The resampler kernel is the half-band one: unity DC gain through both
    /// halves, symmetric, odd taps zero but the centre.
    #[test]
    fn resampler_kernel_is_unity_half_band() {
        let sum: i32 = RESAMPLE_TAPS.iter().sum::<i32>() + RESAMPLE_CENTRE;
        assert_eq!(sum, 0x7FFE);
        for i in 0..10 {
            assert_eq!(RESAMPLE_TAPS[i], RESAMPLE_TAPS[19 - i]);
        }
        // DC through the down-sampler.
        let hist = [0x4000i16; RESAMPLE_IN_LEN];
        assert!((downsample(&hist, 0) as i32 - 0x4000).abs() <= 1);
        // DC through both up-sampler phases. The even taps alone sum to
        // `0x3FFE`, so the interpolated phase reads DC two LSBs low.
        let hist = [0x4000i16; RESAMPLE_OUT_LEN];
        assert_eq!(upsample(&hist, 0, false), 0x4000);
        assert_eq!(upsample(&hist, 0, true), 0x3FFE);
    }

    /// The anti-alias half of the resampler: a send at 3/4 of the 44.1 kHz
    /// Nyquist (16.5 kHz, above the tank's 11.025 kHz Nyquist) is all but
    /// removed before the tank, where plain decimation would fold it to
    /// 5.5 kHz at full level.
    #[test]
    fn downsampler_rejects_content_above_the_tank_nyquist() {
        // Period 8/3 samples: the sequence cos(3 * pi * n / 4).
        let tone: Vec<i16> = (0..400)
            .map(|n| (12000.0 * (3.0 * std::f64::consts::PI * n as f64 / 4.0).cos()) as i16)
            .collect();
        let mut hist = [0i16; RESAMPLE_IN_LEN];
        let mut pos = 0;
        let mut peak_filtered = 0i32;
        let mut peak_decimated = 0i32;
        for (n, &x) in tone.iter().enumerate() {
            hist[pos] = x;
            pos = (pos + 1) % RESAMPLE_IN_LEN;
            if n >= 100 && n % 2 == 0 {
                peak_filtered = peak_filtered.max((downsample(&hist, pos) as i32).abs());
                peak_decimated = peak_decimated.max((x as i32).abs());
            }
        }
        assert!(peak_decimated > 8000, "{peak_decimated}");
        assert!(peak_filtered < 200, "{peak_filtered}");
    }

    #[test]
    fn from_byte_matches_known_modes() {
        assert_eq!(ReverbMode::from_byte(0), ReverbMode::Off);
        assert_eq!(ReverbMode::from_byte(1), ReverbMode::Room);
        assert_eq!(ReverbMode::from_byte(7), ReverbMode::Echo);
        assert_eq!(ReverbMode::from_byte(9), ReverbMode::Pipe);
        // Out of range falls back to Off.
        assert_eq!(ReverbMode::from_byte(0xFF), ReverbMode::Off);
    }
}

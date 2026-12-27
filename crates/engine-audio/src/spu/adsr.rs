//! PSX SPU ADSR envelope state machine.
//!
//! The PSX SPU drives each voice's volume through an Attack-Decay-Sustain-
//! Release envelope. The envelope counter is unsigned 16-bit (0..=0x7FFF
//! peak); each phase advances the counter by an amount derived from a
//! 7-bit "step + shift" rate plus a linear-vs-exponential mode bit.
//!
//! Layout of the two ADSR words (PSX libspu / nocash psx-spx):
//!
//! ```text
//!   ADSR1 (low 16 bits):
//!     bits 15:    attack mode      (0 = linear, 1 = exponential)
//!     bits 14..10: attack shift    (5 bits; larger -> slower)
//!     bits  9..8: attack step      (2 bits; +7 .. +4 added per tick: 7-step)
//!     bits  7..4: decay shift      (4 bits; decay always exponential, step=-8)
//!     bits  3..0: sustain level    (4 bits; (SL+1) << 11 = target counter)
//!
//!   ADSR2 (high 16 bits):
//!     bit 15: sustain mode         (0 = linear, 1 = exponential)
//!     bit 14: sustain direction    (0 = increase, 1 = decrease)
//!     bit 13: reserved
//!     bits 12..8: sustain shift    (5 bits)
//!     bits  7..6: sustain step     (2 bits; +7-step or -8+step depending on dir)
//!     bit  5: release mode         (0 = linear, 1 = exponential)
//!     bits  4..0: release shift    (5 bits)
//! ```
//!
//! Per-step advance, given (mode, shift, step_bits, direction) - the
//! hardware's **cycle-wait** scheme (nocash psx-spx):
//!
//! ```text
//!   cycles = 1 << max(0, shift - 11)
//!   step   = (7 - step_bits) << max(0, 11 - shift)   for increase
//!            (-8 + step_bits) << max(0, 11 - shift)  for decrease
//!   if exponential and increase and counter > 0x6000:  cycles *= 4
//!   if exponential and decrease:  step = (step * counter) >> 15
//!   wait (cycles - 1) ticks, then counter = clamp(counter + step, 0, 0x7FFF)
//! ```
//!
//! Two properties of this scheme are load-bearing and were lost by the
//! earlier "per-tick delta" collapse (`delta = step >> (shift - 11)`,
//! magnitudes only):
//!
//! - a slow rate means a **longer wait**, never a zero step - `step >> 4`
//!   rounding to 0 froze every envelope with `shift >= 15`;
//! - the exponential-decrease scale runs on the **signed** step, and an
//!   arithmetic shift of a negative number floors at -1, so the tail always
//!   reaches 0. On positive magnitudes `(base * level) >> 15` floors at 0,
//!   parking every exponential release at a small nonzero level forever -
//!   which kept the voice busy, leaked the 24-voice pool dry in seconds of
//!   BGM, and silenced every note allocated after that.
//!
//! The increase/decrease distinction is carried by `step_bits` interpretation
//! plus the explicit direction sign (sustain can go either way).
//!
//! The port paces the wait as the hardware's divider does (mednafen's
//! `RunEnvelope` / `CalcVCDelta`, which the library's recordings measure):
//! each tick adds `0x8000 >> (shift - 11)` and the level steps when that
//! carries, the divider zeroed on the carry, at key-on and at key-off. So a
//! phase's first step lands one whole period after the phase starts, not on
//! its first tick, and a tick sounds the level it entered with. The
//! exponential increase past `0x6000` quarters its rate by the step below rate
//! `0x28` and by the divider from `0x2C` (half each between), where psx-spx's
//! `cycles *= 4` holds the full step; rate `0x7C` holds a release outright.
//!
//! Source: this is the standard textbook PSX ADSR formula from the libspu
//! reference and nocash psx-spx; no Sony bytes here. The `crates/vab` parser
//! reads `adsr1`/`adsr2` directly off the VAB tone metadata (which is
//! game-data, not Sony-binary).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Attack,
    Decay,
    Sustain,
    Release,
    Off,
}

#[derive(Debug, Clone, Copy)]
pub struct AdsrConfig {
    pub attack_exp: bool,
    pub attack_shift: u8,
    pub attack_step: u8,
    pub decay_shift: u8,
    pub sustain_level: u16,
    pub sustain_exp: bool,
    pub sustain_decrease: bool,
    pub sustain_shift: u8,
    pub sustain_step: u8,
    pub release_exp: bool,
    pub release_shift: u8,
    /// The raw `(adsr1, adsr2)` words this config was decoded from.
    /// Retained so a note trace can report tone selection in the same
    /// units the retail SPU registers carry (see [`crate::note_trace`]).
    pub raw: (u16, u16),
}

impl AdsrConfig {
    /// Decode from `(adsr1, adsr2)` words as stored in VAB tone metadata.
    pub fn from_words(adsr1: u16, adsr2: u16) -> Self {
        Self {
            attack_exp: (adsr1 >> 15) & 1 != 0,
            attack_shift: ((adsr1 >> 10) & 0x1F) as u8,
            attack_step: ((adsr1 >> 8) & 0x03) as u8,
            decay_shift: ((adsr1 >> 4) & 0x0F) as u8,
            sustain_level: ((adsr1 & 0x0F) + 1) << 11, // 0x0800 .. 0x8000
            sustain_exp: (adsr2 >> 15) & 1 != 0,
            sustain_decrease: (adsr2 >> 14) & 1 != 0,
            sustain_shift: ((adsr2 >> 8) & 0x1F) as u8,
            sustain_step: ((adsr2 >> 6) & 0x03) as u8,
            release_exp: (adsr2 >> 5) & 1 != 0,
            release_shift: (adsr2 & 0x1F) as u8,
            raw: (adsr1, adsr2),
        }
    }
}

impl Default for AdsrConfig {
    fn default() -> Self {
        // Hardware reset: linear-attack-fast, no decay, sustain=peak,
        // linear-release-fast. Matches what an "unconfigured" voice would
        // produce: instant attack, no envelope shaping.
        Self {
            attack_exp: false,
            attack_shift: 0,
            attack_step: 0,
            decay_shift: 0,
            sustain_level: 0x8000,
            sustain_exp: false,
            sustain_decrease: true,
            sustain_shift: 0,
            sustain_step: 0,
            release_exp: false,
            release_shift: 0,
            raw: (0, 0),
        }
    }
}

/// Per-voice ADSR runtime state.
#[derive(Debug, Clone, Copy)]
pub struct AdsrState {
    pub phase: Phase,
    /// Envelope level, 0..=0x7FFF.
    pub level: u16,
    /// The rate divider: every tick adds the phase's increment (`0x8000`
    /// for a full-speed rate, half that for a rate stepping every second
    /// tick, ...) and the level steps when it carries past `0x7FFF`, which
    /// zeroes it. Key-on and key-off zero it too, so a phase's first step
    /// lands one whole period after the phase starts.
    divider: u32,
}

impl Default for AdsrState {
    fn default() -> Self {
        Self {
            phase: Phase::Off,
            level: 0,
            divider: 0,
        }
    }
}

impl AdsrState {
    pub fn key_on(&mut self) {
        self.phase = Phase::Attack;
        self.level = 0;
        self.divider = 0;
    }

    pub fn key_off(&mut self) {
        // libspu KeyOff transitions any phase to Release.
        if self.phase != Phase::Off {
            self.phase = Phase::Release;
            self.divider = 0;
        }
    }

    /// Stand the divider where an emulator's capture has it (`0..0x8000`).
    /// Harness-only: a resumed state's voice, not anything the engine keys.
    pub fn seat_divider(&mut self, divider: u32) {
        self.divider = divider & 0x7FFF;
    }

    /// The step the current phase and level take, and the divider increment
    /// that paces it.
    fn step_spec(&self, cfg: &AdsrConfig) -> EnvStep {
        let speed = |shift: u8, step: u8| (shift << 2) | (step & 3);
        match self.phase {
            Phase::Off => EnvStep {
                step: 0,
                divinco: 0,
            },
            Phase::Attack => vc_delta(
                0x7F,
                speed(cfg.attack_shift, cfg.attack_step),
                cfg.attack_exp,
                false,
                self.level,
            ),
            // Decay is always exponential decrease with step=-8 (step_bits=0).
            Phase::Decay => vc_delta(0x7C, speed(cfg.decay_shift, 0), true, true, self.level),
            Phase::Sustain => vc_delta(
                0x7F,
                speed(cfg.sustain_shift, cfg.sustain_step),
                cfg.sustain_exp,
                cfg.sustain_decrease,
                self.level,
            ),
            Phase::Release => vc_delta(
                0x7C,
                speed(cfg.release_shift, 0),
                cfg.release_exp,
                true,
                self.level,
            ),
        }
    }

    /// Advance the envelope by one sample tick. Returns the level this
    /// sample sounds at, the one the envelope held entering the tick: the
    /// hardware mixes the voice and then steps its envelope.
    pub fn tick(&mut self, cfg: &AdsrConfig) -> u16 {
        if self.phase == Phase::Off {
            self.level = 0;
            return 0;
        }
        let out = self.level;
        if self.phase == Phase::Attack && self.level == 0x7FFF {
            self.phase = Phase::Decay;
        }
        let spec = self.step_spec(cfg);
        // A rate that never carries (`0x7F` on attack and sustain: the
        // increment shifts to zero) holds: a sustain written with it never
        // moves. Every sustaining `0x...5Fxx` tone in the save-state library
        // sits at its decay's end level however long it has rung.
        self.divider += spec.divinco;
        if self.divider & 0x8000 == 0 {
            return out;
        }
        self.divider = 0;
        self.take_step(cfg, spec.step);
        out
    }

    /// Move the level by one `step` and turn the phase where that ends it.
    fn take_step(&mut self, cfg: &AdsrConfig, step: i32) {
        let rising = match self.phase {
            Phase::Attack => true,
            Phase::Sustain => !cfg.sustain_decrease,
            _ => false,
        };
        let next = i32::from(self.level) + step;
        self.level = if next > 0x7FFF {
            if rising { 0x7FFF } else { 0 }
        } else if next < 0 {
            0
        } else {
            next as u16
        };
        match self.phase {
            Phase::Decay => {
                // Decay ends on the step that takes the level below
                // `(SL + 1) * 0x800` (`level >> 11 <= SL`), and the level
                // stays where that step left it - it is not raised to the
                // sustain level. Every sustaining voice in the mednafen
                // save-state library sits one partial step below its
                // `(SL + 1) * 0x800`: `0x7FF7` for SL 15 (one `-8` decay
                // step off the attack peak), `0x3FFF` for SL 7, `0x57FC`
                // for SL 10.
                if u32::from(self.level) < u32::from(cfg.sustain_level) {
                    self.phase = Phase::Sustain;
                }
            }
            Phase::Sustain if cfg.sustain_decrease && self.level == 0 => {
                self.phase = Phase::Off;
            }
            Phase::Release if self.level == 0 => {
                self.phase = Phase::Off;
            }
            _ => {}
        }
    }
}

impl AdsrState {
    /// `n` ticks at once, for a voice nobody listens to: the state after them
    /// is the one `n` calls of [`Self::tick`] leave, reached by going from one
    /// level step to the next instead of a sample at a time.
    pub fn advance(&mut self, cfg: &AdsrConfig, mut n: u32) {
        while n > 0 && self.phase != Phase::Off {
            if self.phase == Phase::Attack && self.level == 0x7FFF {
                self.phase = Phase::Decay;
            }
            // A sustain that rises has nowhere to go from the peak. Its
            // divider is left where it stands: the key-off that ends the
            // phase zeroes it.
            if self.phase == Phase::Sustain && !cfg.sustain_decrease && self.level == 0x7FFF {
                return;
            }
            let phase = self.phase;
            let EnvStep { step, divinco } = self.step_spec(cfg);
            if divinco == 0 {
                return;
            }
            // Every increment is a power of two, so the ticks to the next
            // carry are a shift.
            let shift = divinco.trailing_zeros();
            let ticks = |left: u32| (left + divinco - 1) >> shift;
            let carry = ticks(0x8000 - self.divider);
            if carry > n {
                self.divider += n * divinco;
                return;
            }
            self.divider = 0;
            self.take_step(cfg, step);
            n -= carry;
            // A straight ramp repeats the same step: take all that stay
            // short of the end the phase turns at.
            let straight = match self.phase {
                Phase::Attack => !cfg.attack_exp,
                Phase::Sustain => !cfg.sustain_exp,
                Phase::Release => !cfg.release_exp,
                Phase::Decay | Phase::Off => false,
            };
            if straight && phase == self.phase {
                let level = i32::from(self.level);
                let room = if step < 0 { level - 1 } else { 0x7FFE - level };
                let steps = (n / ticks(0x8000)).min((room.max(0) / step.abs()) as u32);
                self.level = (level + step * steps as i32) as u16;
                n -= steps * ticks(0x8000);
            }
        }
    }
}

/// One envelope step: the **signed** level delta and the divider increment
/// that paces it (`0x8000` steps every tick).
struct EnvStep {
    step: i32,
    divinco: u32,
}

/// The hardware rate resolver for a 7-bit rate `speed` (`shift << 2 | step`).
///
/// The increment is `7 - step` (`-8 + step` decreasing), shifted up by
/// `11 - shift` below shift 11; at and past shift 12 the divider increment
/// halves per shift instead (`cycles = 1 << (shift - 11)` in psx-spx terms).
/// The exponential decrease scales the SIGNED step by the level and floors,
/// so a release tail reaches 0. The exponential increase from `0x6000` up
/// quarters the rate: below rate `0x28` by quartering the step, at `0x28..
/// 0x2B` by halving step and divider increment both, from `0x2C` by
/// quartering the divider increment. A rate that shifts the increment to 0
/// below the phase's `zs` paces at 1 (attack and sustain `0x7F`, decay and
/// release `0x7C` hold exactly). This is mednafen's `CalcVCDelta`, which
/// the library's recordings measure; psx-spx writes the same rates as a
/// cycle count and a `* 4` on the exponential increase past `0x6000`.
fn vc_delta(zs: u8, speed: u8, log: bool, dec: bool, level: u16) -> EnvStep {
    let mut step = 7 - i32::from(speed & 3);
    if dec {
        step = !step;
    }
    let mut divinco: u32 = 0x8000;
    if speed < 0x2C {
        step <<= (0x2F - u32::from(speed)) >> 2;
    }
    if speed >= 0x30 {
        divinco >>= (u32::from(speed) - 0x2C) >> 2;
    }
    if log {
        if dec {
            step = (i32::from(level as i16) * step) >> 15;
        } else if level & 0x7FFF >= 0x6000 {
            if speed < 0x28 {
                step >>= 2;
            } else if speed >= 0x2C {
                divinco >>= 2;
            } else {
                step >>= 1;
                divinco >>= 1;
            }
        }
    }
    if divinco == 0 && speed < zs {
        divinco = 1;
    }
    EnvStep { step, divinco }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One tick, read as the level the envelope stands on after it.
    fn step(s: &mut AdsrState, cfg: &AdsrConfig) -> u16 {
        s.tick(cfg);
        s.level
    }

    /// Many ticks at once leave the envelope where the same ticks one by one
    /// do, over every phase and rate class, with a key-off in between.
    #[test]
    fn advance_lands_where_single_ticks_do() {
        let words = [
            (0x80FF, 0x5FD1),
            (0x0000, 0x0000),
            (0xA8C7, 0xDFCC),
            (0x3FA8, 0x4A2F),
            (0xFF85, 0x9FE6),
            (0x2B1F, 0x7FFF),
        ];
        // Those, and a spread over every bit of both words.
        let spread = (1..400u32).map(|k| {
            let w = k.wrapping_mul(0x9E37_79B1);
            ((w >> 16) as u16, w as u16)
        });
        for (a, b) in words.into_iter().chain(spread) {
            let cfg = AdsrConfig::from_words(a, b);
            let (mut one, mut many) = (AdsrState::default(), AdsrState::default());
            one.key_on();
            many.key_on();
            for k in 0..400u32 {
                if k == 150 {
                    one.key_off();
                    many.key_off();
                }
                let n = 1 + (k * 37) % 800;
                for _ in 0..n {
                    one.tick(&cfg);
                }
                many.advance(&cfg, n);
                assert_eq!(
                    (one.phase, one.level),
                    (many.phase, many.level),
                    "{a:04x} {b:04x} after {k}"
                );
            }
        }
    }

    /// Default ADSR (all-zero shifts) ramps to peak in three ticks: each
    /// tick adds delta = 7 << 11 = 0x3800, so 0 -> 0x3800 -> 0x7000 ->
    /// (0x7000 + 0x3800).min(0x7FFF) = 0x7FFF; the phase turns to Decay at
    /// the head of the next tick, the first that finds the peak.
    #[test]
    fn default_adsr_attacks_to_peak_in_three_ticks() {
        let cfg = AdsrConfig::default();
        let mut s = AdsrState::default();
        s.key_on();
        assert_eq!(s.phase, Phase::Attack);
        assert_eq!(step(&mut s, &cfg), 0x3800);
        assert_eq!(s.phase, Phase::Attack);
        assert_eq!(step(&mut s, &cfg), 0x7000);
        assert_eq!(s.phase, Phase::Attack);
        let lvl = step(&mut s, &cfg);
        assert_eq!(lvl, 0x7FFF);
        assert_eq!(s.phase, Phase::Attack);
        // The next tick turns to Decay, whose first step (shift 0: the
        // exponential `-0x4000 * level >> 15`) lands under the default
        // sustain level `0x8000` on the same tick.
        assert_eq!(step(&mut s, &cfg), 0x3FFF);
        assert_eq!(s.phase, Phase::Sustain);
    }

    /// A configured ADSR with slow attack actually ramps slowly.
    #[test]
    fn slow_attack_takes_many_ticks() {
        let cfg = AdsrConfig {
            attack_shift: 10, // delta = 7 << 1 = 14 per tick
            ..AdsrConfig::default()
        };
        let mut s = AdsrState::default();
        s.key_on();
        for _ in 0..100 {
            s.tick(&cfg);
        }
        assert!(s.level > 0);
        assert!(s.level < 0x7FFF);
        assert_eq!(s.phase, Phase::Attack);
    }

    /// Decay drops to sustain level then stops.
    #[test]
    fn decay_stops_at_sustain_level() {
        // SL field = 0xF -> sustain_level = (0xF+1) << 11 = 0x8000... but
        // peak is 0x7FFF. Use SL=7 -> level = 0x4000.
        let cfg = AdsrConfig {
            attack_shift: 0,
            attack_step: 0,
            sustain_level: 0x4000,
            decay_shift: 4, // moderate decay
            ..AdsrConfig::default()
        };
        let mut s = AdsrState::default();
        s.key_on();
        for _ in 0..4 {
            s.tick(&cfg);
        }
        assert_eq!(s.phase, Phase::Decay);
        for _ in 0..2000 {
            s.tick(&cfg);
            if s.phase == Phase::Sustain {
                break;
            }
        }
        assert_eq!(s.phase, Phase::Sustain);
        // The step that crossed the line is kept: the level sits below
        // 0x4000 by less than one decay step (at shift 4: 8 << 7 scaled by
        // the level, under 0x200 here).
        assert!(
            s.level < 0x4000 && s.level > 0x4000 - 0x200,
            "{:#x}",
            s.level
        );
    }

    /// The retail capture shape: SL 15 with a slow decay (`0x80FF`, shift
    /// 15) sustains at `0x7FF7` - one `-8` decay step off the attack peak,
    /// the level every such voice in the mednafen save-state library holds.
    #[test]
    fn full_sustain_level_holds_one_decay_step_below_the_peak() {
        let cfg = AdsrConfig::from_words(0x80FF, 0x5FCB);
        let mut s = AdsrState::default();
        s.key_on();
        for _ in 0..200_000 {
            s.tick(&cfg);
            if s.phase == Phase::Sustain {
                break;
            }
        }
        assert_eq!(s.phase, Phase::Sustain);
        assert_eq!(s.level, 0x7FF7);
    }

    /// KeyOff during sustain transitions to release and eventually goes off.
    #[test]
    fn release_takes_voice_to_off() {
        let cfg = AdsrConfig {
            sustain_level: 0x4000,
            decay_shift: 4,
            release_shift: 8,
            ..AdsrConfig::default()
        };
        let mut s = AdsrState::default();
        s.key_on();
        for _ in 0..2200 {
            s.tick(&cfg);
            if s.phase == Phase::Sustain {
                break;
            }
        }
        s.key_off();
        assert_eq!(s.phase, Phase::Release);
        for _ in 0..50_000 {
            s.tick(&cfg);
            if s.phase == Phase::Off {
                break;
            }
        }
        assert_eq!(s.phase, Phase::Off);
        assert_eq!(s.level, 0);
    }

    /// Linear release steps by the fixed `-8` StepValue (magnitude 8), not the
    /// `+7` increase magnitude. With `release_shift = 0` one tick subtracts
    /// `8 << (11 - 0) = 0x4000`, so peak `0x7FFF` drops to `0x3FFF`. The old
    /// (wrong) increase sign gave `7 << 11 = 0x3800` -> `0x47FF`.
    #[test]
    fn linear_release_uses_decrease_step_magnitude() {
        let cfg = AdsrConfig {
            release_exp: false,
            release_shift: 0,
            ..AdsrConfig::default()
        };
        let mut s = AdsrState {
            phase: Phase::Release,
            level: 0x7FFF,
            divider: 0,
        };
        assert_eq!(step(&mut s, &cfg), 0x3FFF);
    }

    /// Linear sustain-*decrease* uses the same `-8 + step_bits` decrease table.
    /// With `sustain_step = 0`, `sustain_shift = 0` one tick subtracts
    /// `8 << 11 = 0x4000` (not the `+7` increase `0x3800`).
    #[test]
    fn linear_sustain_decrease_uses_decrease_step_magnitude() {
        let cfg = AdsrConfig {
            sustain_exp: false,
            sustain_decrease: true,
            sustain_shift: 0,
            sustain_step: 0,
            ..AdsrConfig::default()
        };
        let mut s = AdsrState {
            phase: Phase::Sustain,
            level: 0x7FFF,
            divider: 0,
        };
        assert_eq!(step(&mut s, &cfg), 0x3FFF);
    }

    /// A higher `sustain_step` shrinks the linear-decrease magnitude by the
    /// decrease table (`8 - step_bits`): step_bits 3 -> magnitude 5, so one
    /// tick at shift 0 subtracts `5 << 11 = 0x2800`.
    #[test]
    fn linear_sustain_decrease_step_bits_scale_by_decrease_table() {
        let cfg = AdsrConfig {
            sustain_exp: false,
            sustain_decrease: true,
            sustain_shift: 0,
            sustain_step: 3,
            ..AdsrConfig::default()
        };
        let mut s = AdsrState {
            phase: Phase::Sustain,
            level: 0x7FFF,
            divider: 0,
        };
        assert_eq!(step(&mut s, &cfg), 0x7FFF - 0x2800);
    }

    /// Every release configuration must land the envelope on 0 and free the
    /// voice - the leak regression. The exponential-decrease floor is the
    /// signed arithmetic shift's -1; the positive-magnitude version floored
    /// at 0 and parked the voice at a small nonzero level forever, draining
    /// the 24-voice pool dry within seconds of BGM.
    #[test]
    fn release_always_reaches_off_for_every_rate() {
        for &exp in &[false, true] {
            // Shift 31 (rate `0x7C`) never carries the divider: the hardware
            // holds there, a release of minutes in psx-spx's cycle terms.
            for shift in 0..=30u8 {
                let cfg = AdsrConfig {
                    release_exp: exp,
                    release_shift: shift,
                    ..AdsrConfig::default()
                };
                let mut s = AdsrState {
                    phase: Phase::Release,
                    level: 0x7FFF,
                    divider: 0,
                };
                // Generous budget: the slowest hardware release (exp,
                // shift 31) is minutes long; ticking steps of the wait
                // counter directly keeps the test O(steps), not O(ticks).
                let mut steps = 0u64;
                while s.phase != Phase::Off && steps < 5_000_000 {
                    s.divider = 0x7FFF; // collapse the wait; only convergence matters
                    s.tick(&cfg);
                    steps += 1;
                }
                assert_eq!(
                    s.phase,
                    Phase::Off,
                    "release must finish (exp={exp} shift={shift}), stuck at level {}",
                    s.level
                );
            }
        }
    }

    /// Tick-exact linear release at shift 0 (nocash: `AdsrCycles = 1`,
    /// `AdsrStep = -8 << 11 = -0x4000`): a full-level voice reaches zero on
    /// the **second** sample and is `Off` there. `adsr2 = 0x1F00` (linear
    /// release, shift 0) is exactly this rate.
    #[test]
    fn linear_release_shift_zero_drains_in_two_ticks() {
        let cfg = AdsrConfig::from_words(0x000F, 0x1F00);
        assert!(!cfg.release_exp);
        assert_eq!(cfg.release_shift, 0);
        let mut s = AdsrState {
            phase: Phase::Release,
            level: 0x7FFF,
            divider: 0,
        };
        assert_eq!(step(&mut s, &cfg), 0x3FFF);
        assert_eq!(s.phase, Phase::Release);
        assert_eq!(step(&mut s, &cfg), 0);
        assert_eq!(s.phase, Phase::Off);
        assert_eq!(step(&mut s, &cfg), 0, "off stays off");
    }

    /// Tick-exact linear release at shift 15 (rate `0x3C`: the divider gains
    /// `0x800` a sample): the level drops by 8 once every 16 samples - a
    /// long **wait**, never a zero step - and the divider starts at 0 on the
    /// key-off, so the first step lands on the sixteenth tick and the
    /// full-scale drain is `4096 x 16 = 65536` samples, 1.49 s at 44.1 kHz.
    #[test]
    fn linear_release_shift_fifteen_steps_eight_every_sixteen_ticks() {
        let cfg = AdsrConfig {
            release_exp: false,
            release_shift: 15,
            ..AdsrConfig::default()
        };
        let mut s = AdsrState {
            phase: Phase::Release,
            level: 0x7FFF,
            divider: 0,
        };
        for _ in 0..15 {
            assert_eq!(step(&mut s, &cfg), 0x7FFF, "fifteen ticks of wait");
        }
        assert_eq!(
            step(&mut s, &cfg),
            0x7FF7,
            "the step lands on the sixteenth"
        );
        let mut ticks = 16u32;
        while s.phase != Phase::Off {
            s.tick(&cfg);
            ticks += 1;
        }
        assert_eq!(ticks, 4096 * 16);
    }

    /// The tick returns the level the sample sounds at, the one entering the
    /// tick: the hardware mixes the voice and then steps its envelope.
    #[test]
    fn a_tick_sounds_the_level_before_its_step() {
        let cfg = AdsrConfig::default();
        let mut s = AdsrState::default();
        s.key_on();
        assert_eq!(s.tick(&cfg), 0);
        assert_eq!(s.level, 0x3800);
    }

    /// The exponential increase past `0x6000` quarters its rate: at rate
    /// `0x2C` and up by the divider (four ticks a step), below `0x28` by the
    /// step (a quarter step every tick).
    #[test]
    fn exponential_attack_quarters_past_0x6000() {
        let slow = AdsrConfig {
            attack_exp: true,
            attack_shift: 11,
            attack_step: 0,
            ..AdsrConfig::default()
        };
        let mut s = AdsrState {
            phase: Phase::Attack,
            level: 0x6000,
            divider: 0,
        };
        for _ in 0..3 {
            assert_eq!(step(&mut s, &slow), 0x6000);
        }
        assert_eq!(step(&mut s, &slow), 0x6007);
        let fast = AdsrConfig {
            attack_exp: true,
            attack_shift: 9,
            attack_step: 0,
            ..AdsrConfig::default()
        };
        let mut s = AdsrState {
            phase: Phase::Attack,
            level: 0x6000,
            divider: 0,
        };
        assert_eq!(step(&mut s, &fast), 0x6000 + ((7 << 2) >> 2));
    }

    /// Tick-exact exponential release at shift 0: the signed step
    /// `(-0x4000 * level) >> 15` halves the level every sample (floor toward
    /// minus infinity, so `1 -> 0`), and a full-level voice is `Off` after
    /// fifteen samples.
    #[test]
    fn exponential_release_shift_zero_halves_each_tick() {
        let cfg = AdsrConfig {
            release_exp: true,
            release_shift: 0,
            ..AdsrConfig::default()
        };
        let mut s = AdsrState {
            phase: Phase::Release,
            level: 0x7FFF,
            divider: 0,
        };
        let mut expect = 0x7FFFu16;
        let mut ticks = 0;
        while s.phase != Phase::Off {
            expect >>= 1;
            assert_eq!(step(&mut s, &cfg), expect);
            ticks += 1;
        }
        assert_eq!(ticks, 15);
    }

    /// AdsrConfig::from_words round-trips the bit layout we care about.
    #[test]
    fn adsr_config_decode_layout() {
        // adsr1 with attack_shift=5, attack_step=2, decay_shift=3, sl=4
        let adsr1 = (5u16 << 10) | (2 << 8) | (3 << 4) | 4;
        // adsr2 with sustain_dec=1, sustain_shift=10, release_shift=12
        let adsr2 = (1u16 << 14) | (10 << 8) | 12;
        let cfg = AdsrConfig::from_words(adsr1, adsr2);
        assert_eq!(cfg.attack_shift, 5);
        assert_eq!(cfg.attack_step, 2);
        assert_eq!(cfg.decay_shift, 3);
        assert_eq!(cfg.sustain_level, (4 + 1) << 11);
        assert!(cfg.sustain_decrease);
        assert_eq!(cfg.sustain_shift, 10);
        assert_eq!(cfg.release_shift, 12);
    }

    /// Rate `0x7F` is a hold: the library's sustaining voices never leave the
    /// level their decay ended on.
    #[test]
    fn a_sustain_at_rate_0x7f_holds() {
        let cfg = AdsrConfig::from_words(0x80FF, 0x5FCF);
        let mut s = AdsrState {
            phase: Phase::Sustain,
            level: 0x7FF7,
            divider: 0,
        };
        for _ in 0..(1 << 21) + 8 {
            s.tick(&cfg);
        }
        assert_eq!(s.level, 0x7FF7);
    }
}

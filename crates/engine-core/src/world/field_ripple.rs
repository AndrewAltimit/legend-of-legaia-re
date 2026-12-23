//! The field ripple: the full-screen row warp the field overlay draws while a
//! scene script holds its three words up.
//!
//! Field-VM op `0x4C` nibble 4, subs `A` / `B` / `C`, write or ramp the words
//! `_DAT_8007BCD0` (scale), `_DAT_8007BCD4` (step) and `_DAT_8007BCD8` (layer)
//! (`FUN_801DE840`, the delay-slot stores at `0x801E1648` / `0x801E1688` /
//! `0x801E16C8`; a non-zero tick count goes through the ramp scheduler
//! `0x801E205C`). Every field frame the player handler `FUN_801D1344` arms
//! the emitter from them when the scale or the step is non-zero
//! (`FUN_801D8258` at `0x801D1470`), and `FUN_801D7EA0` emits 224 one-row
//! bands that redraw each row of the frame stretched across `x_a .. x_c`
//! ([`legaia_engine_field::world_map_horizon::emit_horizon`]). Only three
//! scenes carry the ops (`ropeway`, `rugi`, `uru`); the recordings of
//! `ropeway_p2_31` and `uru_p2_29` show the rows warp.

use super::*;
use legaia_engine_field::world_map_horizon::{BAND_COUNT, emit_horizon};
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_motion_vm::ambient_motion::{Ramp, RampKind, RampScheduler, script_ramp_ticks};

/// Ramp destination tags: the words' `gp` offsets (`gp = 0x8007B318`).
const DEST: [u32; 3] = [0x9B8, 0x9BC, 0x9C0];

/// The three words, their ramps and the emitter's persisted angle.
#[derive(Debug, Clone, Default)]
pub struct FieldRipple {
    /// `_DAT_8007BCD0` / `_DAT_8007BCD4` / `_DAT_8007BCD8`.
    pub words: [i32; 3],
    ramps: RampScheduler,
    /// Ramps the script installed this frame. Retail's frame runs the
    /// player handler's arm, then the ramp scheduler (`FUN_80036D80`), then
    /// the scripts, so a ramp takes its first step on the frame after the
    /// op (capture: the word holds its value through the op's frame).
    pending: Vec<Ramp>,
    /// The words as the frame's arm reads them: their values at the end of
    /// the previous frame. The player handler arms the emitter before this
    /// frame's script writes and ramp tick land (capture: a word written on
    /// one frame reaches `_DAT_801F3520` on the next, and a ramping word
    /// leads it by a frame).
    armed: [i32; 3],
    /// `_DAT_801F3518`, the angle the emitter advances and keeps.
    pub angle: u32,
    /// This frame's band extents, `(x_a, x_b, x_c)` per display row, while
    /// the emitter is armed.
    pub rows: Option<Vec<[i16; 3]>>,
}

impl FieldRipple {
    /// The words at rest, no ramp and nothing drawn; the emitter's angle is
    /// the overlay's own and keeps.
    pub fn reset(&mut self) {
        *self = Self {
            angle: self.angle,
            ..Self::default()
        };
    }

    /// Op `0x4C` nibble-4 sub `A` / `B` / `C`: write the word when
    /// `ticks == 0`, else ramp it from its live value over `ticks` vsyncs
    /// (the scheduler counts `DAT_1F800393` a frame).
    pub fn write_or_ramp(&mut self, sub: u8, target: i32, ticks: u16) {
        let Some(k) = sub.checked_sub(0xA).map(usize::from).filter(|&k| k < 3) else {
            return;
        };
        // `LEGAIA_DIAG_FIELD_RIPPLE=1` logs each scene write.
        if std::env::var_os("LEGAIA_DIAG_FIELD_RIPPLE").is_some() {
            eprintln!("[field-ripple] sub {sub:#X} -> {target} over {ticks}");
        }
        self.ramps.free_owner(DEST[k]);
        self.pending.retain(|r| r.dest != DEST[k]);
        if ticks == 0 {
            self.words[k] = target;
        } else {
            self.pending.push(Ramp {
                dest: DEST[k],
                owner: DEST[k],
                start: self.words[k],
                end: target,
                total: script_ramp_ticks(ticks),
                remaining: script_ramp_ticks(ticks),
                kind: RampKind::U32,
            });
        }
    }

    /// One frame, in retail's order: the arm and the emitter off the words
    /// the last frame left, then the ramp scheduler, then this frame's
    /// script ramps join it (the scripts ran before this call). `field` is
    /// whether the field overlay runs this frame (its player handler arms
    /// the emitter); `frame_step` is `DAT_1F800393`.
    pub fn step(&mut self, field: bool, frame_step: u8, trig: &dyn Fn(u16) -> i16) {
        // `FUN_801D1344`'s arm and the emitter, off the words the previous
        // frame left.
        let [scale, step, layer] = self.armed;
        if !field || (scale == 0 && step == 0) {
            self.rows = None;
        } else {
            let batch = emit_horizon(
                scale,
                self.angle,
                step as u32,
                frame_step,
                layer as u32,
                false,
                trig,
            );
            self.angle = batch.angle_after;
            if std::env::var_os("LEGAIA_DIAG_FIELD_RIPPLE").is_some() {
                eprintln!(
                    "[field-ripple] armed {scale} {step} {layer} angle {}",
                    self.angle
                );
            }
            self.rows = Some(
                batch
                    .bands
                    .iter()
                    .map(|b| [b.quads[0].x_left, b.quads[0].x_right, b.quads[1].x_right])
                    .collect(),
            );
            debug_assert_eq!(self.rows.as_ref().map(Vec::len), Some(BAND_COUNT));
        }
        // The ramp scheduler (`FUN_80036D80`) steps `DAT_1F800393` vsyncs a
        // frame, so a 240-tick ramp runs 120 frames at the field's 2.
        for w in self.ramps.tick(frame_step.max(1)) {
            if let Some(k) = DEST.iter().position(|&d| d == w.dest) {
                self.words[k] = w.value;
            }
        }
        for r in self.pending.drain(..) {
            self.ramps.install(r);
        }
        self.armed = self.words;
    }
}

impl World {
    /// Advance the field ripple one tick ([`FieldRipple::step`]).
    ///
    /// The world ticks once a vsync; the player handler, the emitter and
    /// the ramp scheduler run once a game frame, so the step runs on the
    /// vsync that is one (every vsync while the game-tick clock is down) and
    /// the rows stand between two.
    pub(crate) fn tick_field_ripple(&mut self) {
        let field = matches!(self.mode, SceneMode::Field | SceneMode::WorldMap);
        if field && self.clock.game_tick_live && !self.clock.game_tick_fired {
            return;
        }
        let frame_step = self.clock.frame_step;
        let lut = std::mem::take(&mut self.sin_lut);
        self.field_ripple.step(field, frame_step, &|i| {
            lut.get(i as usize).copied().unwrap_or(0)
        });
        self.sin_lut = lut;
    }

    /// The ripple's band extents this frame, `(x_a, x_b, x_c)` for each of
    /// the 224 display rows from the top, or `None` while it is not drawn.
    pub fn field_ripple_rows(&self) -> Option<&[[i16; 3]]> {
        self.field_ripple.rows.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ramped_scale_arms_the_rows_and_a_zeroed_pair_drops_them() {
        let mut r = FieldRipple::default();
        let flat = |_| 0i16;
        r.write_or_ramp(0xC, 2, 0);
        r.write_or_ramp(0xA, 0x96, 0x3C);
        r.write_or_ramp(0xB, 0x64, 0x3C);
        r.step(true, 2, &flat);
        assert!(r.rows.is_none(), "the arm reads last frame's words");
        assert_eq!(r.words[0], 0, "a ramp steps first on the next frame");
        r.step(true, 2, &flat);
        r.step(true, 2, &flat);
        let rows = r.rows.clone().expect("armed");
        assert_eq!(rows.len(), BAND_COUNT);
        assert!(r.words[0] > 0 && r.words[0] < 0x96, "ramping");
        assert!(rows.iter().all(|x| x[0] <= x[1] && x[1] <= x[2]));
        for _ in 0..200 {
            r.step(true, 2, &flat);
        }
        assert_eq!(r.words[..2], [0x96, 0x64]);
        r.write_or_ramp(0xA, 0, 0);
        r.write_or_ramp(0xB, 0, 0);
        r.step(true, 2, &flat);
        r.step(true, 2, &flat);
        assert!(r.rows.is_none());
        // Off the field, the words stay but nothing draws.
        r.write_or_ramp(0xA, 0x50, 0);
        r.step(false, 2, &flat);
        r.step(false, 2, &flat);
        assert!(r.rows.is_none());
    }

    /// `ropeway` P2[31]'s ramp down (`4C 4A 00 00 F0 00`) as PCSX-Redux
    /// records `_DAT_8007BCD0` on the field's two-vsync frames: 80 down to 0
    /// over 240 vsyncs, about 120 frames, truncating.
    #[test]
    fn a_ramp_counts_vsyncs_as_the_capture_records() {
        let mut r = FieldRipple::default();
        let flat = |_| 0i16;
        r.write_or_ramp(0xA, 80, 0);
        r.step(true, 2, &flat);
        r.write_or_ramp(0xA, 0, 240);
        let mut seen = Vec::new();
        for _ in 0..10 {
            r.step(true, 2, &flat);
            seen.push(r.words[0]);
        }
        // The op's own frame holds 80; the scheduler steps from the next.
        assert_eq!(seen, [80, 79, 78, 78, 77, 76, 76, 75, 74, 74]);
        let mut frames = 10;
        while r.words[0] != 0 {
            r.step(true, 2, &flat);
            frames += 1;
        }
        // One frame for the op, then the truncating lerp reads 0 at two
        // vsyncs left (`80 * 2 / 240`).
        assert_eq!(frames, 120);
    }
}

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
    /// `_DAT_801F3518`, the angle the emitter advances and keeps.
    pub angle: u32,
    /// This frame's band extents, `(x_a, x_b, x_c)` per display row, while
    /// the emitter is armed.
    pub rows: Option<Vec<[i16; 3]>>,
}

impl FieldRipple {
    /// Op `0x4C` nibble-4 sub `A` / `B` / `C`: write the word when
    /// `ticks == 0`, else ramp it from its live value over `ticks` frames.
    pub fn write_or_ramp(&mut self, sub: u8, target: i32, ticks: u16) {
        let Some(k) = sub.checked_sub(0xA).map(usize::from).filter(|&k| k < 3) else {
            return;
        };
        // `LEGAIA_DIAG_FIELD_RIPPLE=1` logs each scene write.
        if std::env::var_os("LEGAIA_DIAG_FIELD_RIPPLE").is_some() {
            eprintln!("[field-ripple] sub {sub:#X} -> {target} over {ticks}");
        }
        self.ramps.free_owner(DEST[k]);
        if ticks == 0 {
            self.words[k] = target;
        } else {
            self.ramps.install(Ramp {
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

    /// One frame: the ramps, then the arm and the emitter. `field` is
    /// whether the field overlay runs this frame (its player handler arms
    /// the emitter); `frame_step` is `DAT_1F800393`.
    pub fn step(&mut self, field: bool, frame_step: u8, trig: &dyn Fn(u16) -> i16) {
        for w in self.ramps.tick(1) {
            if let Some(k) = DEST.iter().position(|&d| d == w.dest) {
                self.words[k] = w.value;
            }
        }
        let [scale, step, layer] = self.words;
        if !field || (scale == 0 && step == 0) {
            self.rows = None;
            return;
        }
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
        self.rows = Some(
            batch
                .bands
                .iter()
                .map(|b| [b.quads[0].x_left, b.quads[0].x_right, b.quads[1].x_right])
                .collect(),
        );
        debug_assert_eq!(self.rows.as_ref().map(Vec::len), Some(BAND_COUNT));
    }
}

impl World {
    /// Advance the field ripple one tick ([`FieldRipple::step`]).
    pub(crate) fn tick_field_ripple(&mut self) {
        let field = matches!(self.mode, SceneMode::Field | SceneMode::WorldMap);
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
        assert!(r.rows.is_none());
        // Off the field, the words stay but nothing draws.
        r.write_or_ramp(0xA, 0x50, 0);
        r.step(false, 2, &flat);
        assert!(r.rows.is_none());
    }
}

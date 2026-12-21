//! The song-end **`3 2 1 FINISH!`** - `FUN_801cf470` states `0xB` / `0xC`.
//!
//! When the song timer reaches its limit, state `0xB` (`0x801CFD5C..0x801CFDB8`)
//! spawns four sprite parts at `(0xA0, 0x78)` through `FUN_801d3fd0` in one run
//! and advances: sprite ids `0x17` (`FINISH!`), `0x18` (`1`), `0x19` (`2`) and
//! `0x1A` (`3`), each on its own move program in the overlay's rodata. State
//! `0xC` (`0x801CFDD4..0x801CFE54`) then ramps `DAT_801D515C` by `dt * 3` a run
//! and hands over to the results at `0x489`, with the beat clock and the judge
//! still running underneath.
//!
//! The four programs share one shape and differ only in a `WAIT` and a cue:
//!
//! ```text
//! [ffff 0000]                 spawn header: no model (FUN_80021B04 starts PC at word 2)
//! 000c 0 0 0 0 0              +0x74 / +0x78 = 0
//! 000d 0400                   +0x90 = 0x2000 (the +0x78 rate)
//! 000f 0000                   +0x92 = 0
//! 0009 <delay>                WAIT 0 / 50 / 100 / 150
//! 0000 0 0 0                  anim bank 0
//! 0018 3  0020 2 0  0009 0  0019    four draws, one a tick
//! 001d <cue>                  DAT_8007B6DE = 0x209 / 0x208 / 0x207 / 0x206
//! 000d 0000                   rate 0 (hold)
//! 0018 3  0020 2 0  0009 0  0019
//! 000f 0000  000d fc00        rate -0x2000 (fade)
//! 0018 3  0020 2 0  0009 0  0019
//! 0008                        retire
//! ```
//!
//! Op `0x20 2` is the overlay's sprite hook `FUN_801D387C` (installed at
//! `gp+0x714` by the hall init, `0x801CF07C`), whose case 2 emits the part's
//! widget at its brightness - so a part is on screen only on the ticks its
//! program calls it. The brightness is the hook prologue's
//! [`super::sprite_part_fade_weight`] of `+0x78`, which the actor tick
//! `FUN_80021DF4` steps before the move VM runs (`0x80022B4C..0x80022B7C`:
//! `+0x78 += (+0x90 * dt * DAT_1F80037D) >> 6`) and clamps after it
//! (`0x80022BC0..0x80022BEC`: past `0x3E80` -> `0`, past `0x1000` -> `0x1000`).
//! The parts are [`MovePart`]s, the kind the rating banners are.

use super::{MovePart, SpritePartFrame};

/// Spawn record of each countdown part: `(sprite id, program VA)` in the order
/// state `0xB` spawns them.
pub const FINISH_PARTS: [(u16, u32); 4] = [
    (0x17, 0x801D_4CF4),
    (0x18, 0x801D_4BBC),
    (0x19, 0x801D_4C24),
    (0x1A, 0x801D_4C8C),
];

/// Halfwords each program spans (it ends on the `0x0008` retire).
pub const FINISH_PROGRAM_WORDS: usize = 52;

/// Where the parts stand, in screen pixels.
pub const FINISH_SEAT: (i16, i16) = (0xA0, 0x78);

/// The hall's frame-skip factor `dt` (`DAT_1F800393`).
const DT: i32 = 3;
/// State `0xC`'s accumulator step per run (`dt * 3`, `0x801CFDE4`).
const WIPE_STEP: i32 = DT * 3;
/// State `0xC` hands over to the results once the accumulator reaches this
/// (`slti v0,a0,0x489` at `0x801CFE38`).
pub const FINISH_WIPE_END: i32 = 0x489;
/// State `0xC` raises the pause flag `DAT_801D5130` once the accumulator
/// reaches this (`slti v0,a0,0x349` at `0x801CFE20`), and the award routine
/// answers nothing from then on (`0x801D1B38..0x801D1B68`).
pub const FINISH_JUDGE_CLOSE: i32 = 0x349;
/// Vsyncs per run.
const RUN_VSYNCS: u8 = 3;

/// The four countdown programs, read out of the as-loaded dance overlay.
/// Empty when the image is too short.
pub fn finish_programs(overlay: &[u8]) -> Vec<(u16, Vec<u16>)> {
    let base = legaia_minigame_formats::dance_chart::DANCE_OVERLAY_BASE_VA;
    FINISH_PARTS
        .iter()
        .filter_map(|&(sprite, va)| {
            let off = va.checked_sub(base)? as usize;
            let bytes = overlay.get(off..off + FINISH_PROGRAM_WORDS * 2)?;
            let words = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            Some((sprite, words))
        })
        .collect()
}

/// What one [`FinishCountdown::step`] produced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FinishStep {
    /// Cues the parts wrote this vsync (`0x206..=0x209`).
    pub cues: Vec<u16>,
    /// State `0xC` reached the results this vsync.
    pub done: bool,
}

/// States `0xB` / `0xC`: the four countdown parts and the wipe that outlasts
/// them.
#[derive(Debug, Clone)]
pub struct FinishCountdown {
    parts: Vec<MovePart>,
    phase: u8,
    wipe: i32,
    /// Runs stepped. The first is state `0xB`'s own, which spawns the parts
    /// and adds nothing to the accumulator.
    runs: u32,
}

impl FinishCountdown {
    /// State `0xB`: spawn the parts from their programs.
    pub fn new(programs: &[(u16, Vec<u16>)]) -> Self {
        let parts = programs
            .iter()
            .map(|(sprite, words)| MovePart::spawn(FINISH_SEAT, *sprite, words))
            .collect();
        Self {
            parts,
            phase: 0,
            wipe: 0,
            runs: 0,
        }
    }

    /// The parts drawing this vsync (a run's picture holds for its three
    /// vsyncs).
    pub fn draws(&self) -> Vec<SpritePartFrame> {
        self.parts
            .iter()
            .enumerate()
            .filter_map(|(i, p)| p.frame(i))
            .collect()
    }

    /// State `0xC`'s accumulator `DAT_801D515C`.
    pub fn wipe(&self) -> i32 {
        self.wipe
    }

    /// Whether every part has retired.
    pub fn parts_done(&self) -> bool {
        self.parts.is_empty()
    }

    /// Advance one vsync.
    pub fn step(&mut self) -> FinishStep {
        let mut out = FinishStep::default();
        if self.phase == 0 {
            // State `0xB` spawns and advances; state `0xC` adds from the
            // next run on (`0x801CFDBC..0x801CFDF0`).
            if self.runs > 0 {
                self.wipe += WIPE_STEP;
            }
            self.runs += 1;
            for p in &mut self.parts {
                out.cues.extend(p.tick(DT as u32));
            }
            self.parts.retain(|p| !p.retired());
            out.done = self.wipe >= FINISH_WIPE_END;
        }
        self.phase += 1;
        if self.phase >= RUN_VSYNCS {
            self.phase = 0;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A countdown part's program with `delay` and `cue`, in the shape the
    /// four retail programs share (the module docs' listing).
    fn program(delay: u16, cue: u16) -> Vec<u16> {
        let draws = [0x0018, 3, 0x0020, 2, 0, 0x0009, 0, 0x0019];
        let mut w = vec![0xFFFF, 0, 0x000C, 0, 0, 0, 0, 0, 0x000D, 0x0400, 0x000F, 0];
        w.extend([0x0009, delay, 0x0000, 0, 0, 0]);
        w.extend(draws);
        w.extend([0x001D, cue, 0x000D, 0]);
        w.extend(draws);
        w.extend([0x000F, 0, 0x000D, 0xFC00]);
        w.extend(draws);
        w.push(0x0008);
        w
    }

    /// The run (a game frame, three vsyncs) each cue is stored on, the spawn
    /// run being run `0`.
    fn cue_runs(parts: &[(u16, Vec<u16>)]) -> Vec<(u32, u16)> {
        let mut fc = FinishCountdown::new(parts);
        let mut out = Vec::new();
        for vsync in 0..400u32 {
            for c in fc.step().cues {
                out.push((vsync / u32::from(RUN_VSYNCS), c));
            }
        }
        out
    }

    /// The seater's own run takes the setup ops and the delay's `WAIT`, so
    /// the `3` stores its cue four runs after the run that spawned it, as a
    /// retail film reads it (the frame the wipe accumulator holds `36`), and
    /// the other three follow `16`, `17` and `17` runs apart.
    #[test]
    fn the_countdown_cues_count_from_the_spawn_frame() {
        let parts = vec![
            (0x17, program(150, 0x206)),
            (0x18, program(100, 0x207)),
            (0x19, program(50, 0x208)),
            (0x1A, program(0, 0x209)),
        ];
        assert_eq!(
            cue_runs(&parts),
            [(4, 0x209), (20, 0x208), (37, 0x207), (54, 0x206)]
        );
    }
}

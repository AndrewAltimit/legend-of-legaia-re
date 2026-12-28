//! The field's fade to black around the pause menu - and so around every
//! save screen a save point or the world map's Save row opens.
//!
//! Retail opens the pause menu through the field overlay's subsystem actor,
//! whose session handler `FUN_801ED308` (handler `0x30`) owns a brightness
//! accumulator `_DAT_8007B440` and hands it to the field's wipe emitter
//! `FUN_8003479C` every pass:
//!
//! - phase `0` zeroes the level and falls into phase `1`, which raises it by
//!   `10 * frame_step` (`DAT_1F800393`) a pass, and once `level + 0x70 > 0xF2`
//!   spawns the menu (`FUN_801D841C`) - so the field darkens for a few passes
//!   before any window appears, and the menu takes no input until it exists;
//! - phase `2` keeps raising it to `0xF2`, phase `3` holds `0xF2` while the
//!   menu runs;
//! - on the menu's close (exit code `> 5`) phase `3` draws one more pass at
//!   `0xF2`, then phase `4` lowers it by `10 * frame_step` a pass back to `0`,
//!   with the field running again under the lifting wipe.
//!
//! The session is a node of the field's actor lists, so it runs once a
//! **game frame**, not once a vsync: at the field's step of `2` the level
//! climbs `20` every second vsync. The town01 capture
//! (`autorun_pause_wipe_step.lua`) reads the emitter's level `20, 40, ..,
//! 140` on every second vsync from the first pass, the menu mode `0x17` two
//! passes after the spawn, and the close's ramp `242, 222, .., 2, 0` on every
//! second vsync once the field is back.
//!
//! [`PauseWipe`] is that accumulator, ticked once a vsync with its own count
//! of the vsyncs into the game frame. Both play hosts own one through
//! `BootSession`, start it on a field menu press, release it on the close,
//! and draw [`PauseWipe::curtain_level`] through the emitter's port
//! (`legaia_render_kernels::wipe_curtain`): two soft-edged curtains closing
//! from the top and the bottom of the screen, not an even fade.
//!
//! REF: FUN_801ED308 (phases 0..4 of the pause-menu session)

/// The level the session holds while the menu is up (`0xF2`).
pub const PAUSE_WIPE_FULL: i32 = 0xF2;
/// The spawn test's offset: the menu appears once `level + 0x70 > 0xF2`.
pub const PAUSE_WIPE_SPAWN_OFFSET: i32 = 0x70;
/// Per-pass step, scaled by the frame-skip factor.
pub const PAUSE_WIPE_STEP: i32 = 10;

/// Vsyncs from the pass that spawns the menu to the menu's first frame
/// while retail loads the menu overlay (`CARD INIT`, game mode `0x16`):
/// over `conc` (`autorun_pause_wipe_step.lua`) the spawning pass writes
/// level `140` at vsync `28` and the menu's first pass raises its counter at
/// vsync `88`. A CD wait, so the port runs it only in its retail-faithful
/// mode (`WorldToggles::skip_load_holds` off).
pub const LOAD_HOLD_OPEN_VSYNCS: u16 = 60;

/// Vsyncs from the closing press to the field's return while retail
/// reloads the field overlay: over `conc` Circle's edge reads at vsync `251`
/// and game mode `3` returns at `331`; the menu's windows slide out over the
/// first twelve of them and the screen is black for the rest. Retail-faithful
/// mode only, as [`LOAD_HOLD_OPEN_VSYNCS`].
pub const LOAD_HOLD_CLOSE_VSYNCS: u16 = 80;

/// Where the wipe is. `vsyncs` counts the vsyncs since the session's last
/// pass; a pass runs when it reaches the frame step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PauseWipe {
    /// No menu, no wipe.
    #[default]
    Idle,
    /// The rest of the accept's own game frame: the subsystem actor the
    /// accept spawned runs its default handler in that frame's walk, the
    /// state pick `FUN_801F1F4C` (slot `7`), which installs the session state
    /// `0x30` and raises nothing. The session's phase `0` runs on the next
    /// game frame and draws one step up. `autorun_pause_wipe_step.lua` over
    /// `town01_field_card_boot` with Triangle down on vsync `30` reads the
    /// accept's cue at `34`, level `20` at `36` and game mode `0x16` at `50`.
    Picking { vsyncs: u8 },
    /// Phases `1..=3`: the field darkening, then held black under the menu.
    Opening { level: i32, vsyncs: u8 },
    /// The game frame after the pass that spawned the menu (`FUN_801D841C`):
    /// the menu actor the pass linked runs from the next frame's walk, so
    /// this frame is still the field's - its ticks, its draws, its `rand()`
    /// calls - under the curtain one pass darker, and the mode word goes to
    /// `CARD INIT` at its end. A cold-booted PCSX-Redux run over `rikuroa`
    /// reads the field's `79` draws of a frame and game mode `0x16` on the
    /// same vsync, a frame after the spawning pass. `level` is the spawning
    /// pass's own (`140`), up for the vsyncs that pass is on; `vsyncs` counts
    /// from it, and the frame behind it opens once they reach the frame step.
    Spawning { level: i32, vsyncs: u8 },
    /// Phase `4`: the menu has closed and the field is brightening.
    Closing { level: i32, vsyncs: u8 },
    /// The menu has spawned and its overlay is loading
    /// ([`LOAD_HOLD_OPEN_VSYNCS`]): the field is stopped and the screen is
    /// black, for the `CARD INIT` handler sets the display up afresh ahead of
    /// the read (`FUN_8002574C`: `FUN_8001DAF8`, `FUN_8001763C`), so the last
    /// field frame's curtain is never shown. The menu takes no input. `held`
    /// counts the vsyncs so far.
    Loading { held: u16 },
    /// The menu has closed and the field overlay is loading
    /// ([`LOAD_HOLD_CLOSE_VSYNCS`]): black, the field stopped. `left`
    /// counts down to the lifting ramp.
    Reloading { left: u16 },
}

impl PauseWipe {
    /// A menu press: the spawned actor's state pick takes the next game
    /// frame, then phase `0` zeroes the level and phase `1` starts raising it.
    pub fn open(&mut self) {
        *self = PauseWipe::Picking { vsyncs: 0 };
    }

    /// The menu closed: phase `4` ramps down from wherever the level stands
    /// (`0xF2` once the menu has been up). The level stands one game frame
    /// before the first step down, as phase `3`'s last pass draws it.
    pub fn close(&mut self) {
        match *self {
            PauseWipe::Opening { level, .. } | PauseWipe::Spawning { level, .. } => {
                *self = PauseWipe::Closing { level, vsyncs: 0 };
            }
            PauseWipe::Picking { .. } => *self = PauseWipe::Idle,
            _ => {}
        }
    }

    /// Retail-faithful mode: hold the spawned menu off while its overlay
    /// loads. A no-op unless the opening ramp has just spawned the menu.
    /// [`LOAD_HOLD_OPEN_VSYNCS`] runs from the spawning pass, and the hold
    /// opens a game frame after it ([`PauseWipe::Spawning`]): `ran` is the
    /// vsyncs since the pass.
    pub fn hold_for_load(&mut self, ran: u8) {
        if matches!(self, PauseWipe::Opening { .. }) && self.menu_spawned() {
            *self = PauseWipe::Loading {
                held: u16::from(ran),
            };
        }
    }

    /// Harness seat: stretch or cut the overlay's load
    /// ([`PauseWipe::Loading`]) to a recording's. `ends` is whether the menu's
    /// first pass has drawn by this vsync there. A no-op outside the load.
    pub fn seat_load(&mut self, ends: bool) {
        if let PauseWipe::Loading { held } = self {
            *held = if ends {
                LOAD_HOLD_OPEN_VSYNCS - 1
            } else {
                (*held).min(LOAD_HOLD_OPEN_VSYNCS - 2)
            };
        }
    }

    /// The game frame after the spawning pass has run its field work
    /// ([`PauseWipe::Spawning`]): the menu takes the frames from here. The
    /// session calls it at the end of that frame's tick, so the mode word
    /// moves on the vsync the frame's draws land on; [`Self::tick`] ends the
    /// frame on its own a vsync later for a host that ticks no field. The
    /// spawning pass's own tick ends nothing. Returns the vsyncs since that
    /// pass when the frame ended.
    pub fn finish_spawn(&mut self, frame_step: u8) -> Option<u8> {
        if let PauseWipe::Spawning { level, vsyncs } = *self
            && vsyncs >= frame_step.max(1)
        {
            *self = PauseWipe::Opening {
                level: (level + PAUSE_WIPE_STEP * i32::from(frame_step.max(1)))
                    .min(PAUSE_WIPE_FULL),
                vsyncs: 0,
            };
            return Some(vsyncs);
        }
        None
    }

    /// Retail-faithful mode: the menu closed, hold black while the field
    /// overlay reloads, then lift. `slid` is the vsyncs since the closing
    /// press, which the menu's windows took to slide out.
    pub fn close_with_reload(&mut self, slid: u16) {
        *self = PauseWipe::Reloading {
            left: LOAD_HOLD_CLOSE_VSYNCS.saturating_sub(slid).max(1),
        };
    }

    /// One pass of phase `4` on a frame `frame_step` vsyncs long, for a host
    /// that steps the lifting ramp with the field's own passes. The first
    /// pass draws the level as it stands (`vsyncs` `0`).
    pub fn lift(&mut self, frame_step: u8) {
        if let PauseWipe::Closing { level, vsyncs } = *self {
            let step = if vsyncs == 0 { 0 } else { frame_step.max(1) };
            let level = level - PAUSE_WIPE_STEP * i32::from(step);
            *self = if level < 1 {
                PauseWipe::Idle
            } else {
                PauseWipe::Closing { level, vsyncs: 1 }
            };
        }
    }

    /// Whether the closing hold is still running.
    pub fn reloading(&self) -> bool {
        matches!(self, PauseWipe::Reloading { .. })
    }

    /// Drop the wipe outright (a scene change, a battle).
    pub fn reset(&mut self) {
        *self = PauseWipe::Idle;
    }

    /// One vsync of a game frame `frame_step` vsyncs long: the session's
    /// pass runs on the vsync that completes the frame.
    pub fn tick(&mut self, frame_step: u8) {
        let wait = frame_step.max(1);
        let step = PAUSE_WIPE_STEP * i32::from(wait);
        *self = match *self {
            PauseWipe::Idle => PauseWipe::Idle,
            PauseWipe::Picking { vsyncs } if vsyncs + 1 < wait => {
                PauseWipe::Picking { vsyncs: vsyncs + 1 }
            }
            PauseWipe::Picking { .. } => PauseWipe::Opening {
                level: step,
                vsyncs: 0,
            },
            PauseWipe::Opening { level, vsyncs } if vsyncs + 1 < wait => PauseWipe::Opening {
                level,
                vsyncs: vsyncs + 1,
            },
            PauseWipe::Opening { level, .. }
                if level + PAUSE_WIPE_SPAWN_OFFSET <= PAUSE_WIPE_FULL
                    && (level + step).min(PAUSE_WIPE_FULL) + PAUSE_WIPE_SPAWN_OFFSET
                        > PAUSE_WIPE_FULL =>
            {
                PauseWipe::Spawning {
                    level: (level + step).min(PAUSE_WIPE_FULL),
                    vsyncs: 0,
                }
            }
            PauseWipe::Opening { level, .. } => PauseWipe::Opening {
                level: (level + step).min(PAUSE_WIPE_FULL),
                vsyncs: 0,
            },
            PauseWipe::Spawning { level, vsyncs } if vsyncs < wait => PauseWipe::Spawning {
                level,
                vsyncs: vsyncs + 1,
            },
            PauseWipe::Spawning { level, .. } => PauseWipe::Opening {
                level: (level + step).min(PAUSE_WIPE_FULL),
                vsyncs: 0,
            },
            PauseWipe::Closing { level, vsyncs } if vsyncs + 1 < wait => PauseWipe::Closing {
                level,
                vsyncs: vsyncs + 1,
            },
            PauseWipe::Closing { level, .. } if level - step < 1 => PauseWipe::Idle,
            PauseWipe::Closing { level, .. } => PauseWipe::Closing {
                level: level - step,
                vsyncs: 0,
            },
            PauseWipe::Loading { held } if held + 1 < LOAD_HOLD_OPEN_VSYNCS => {
                PauseWipe::Loading { held: held + 1 }
            }
            PauseWipe::Loading { .. } => PauseWipe::Opening {
                level: PAUSE_WIPE_FULL,
                vsyncs: 0,
            },
            PauseWipe::Reloading { left } if left > 1 => PauseWipe::Reloading { left: left - 1 },
            PauseWipe::Reloading { .. } => PauseWipe::Closing {
                level: PAUSE_WIPE_FULL,
                vsyncs: 0,
            },
        };
    }

    /// Whether the menu exists yet: retail spawns it the pass the opening
    /// level passes `0xF2 - 0x70`. Before that the field is drawing (under
    /// the wipe) and the menu takes no input.
    pub fn menu_spawned(&self) -> bool {
        match *self {
            PauseWipe::Opening { level, .. } => level + PAUSE_WIPE_SPAWN_OFFSET > PAUSE_WIPE_FULL,
            PauseWipe::Picking { .. } | PauseWipe::Spawning { .. } | PauseWipe::Loading { .. } => {
                false
            }
            _ => true,
        }
    }

    /// The level (`0..=0xF2`) to hand the curtain emitter
    /// (`legaia_render_kernels::wipe_curtain::curtain_prims`) this frame,
    /// `None` when the field is not showing (the menu covers it) or no wipe
    /// runs. `0` draws nothing.
    pub fn curtain_level(&self) -> Option<u8> {
        let level = match *self {
            PauseWipe::Opening { level, .. } if !self.menu_spawned() => level,
            PauseWipe::Spawning { level, .. } => level,
            PauseWipe::Closing { level, .. } => level,
            PauseWipe::Picking { .. } => 0,
            PauseWipe::Loading { .. } | PauseWipe::Reloading { .. } => PAUSE_WIPE_FULL,
            _ => return None,
        };
        Some(level.clamp(0, PAUSE_WIPE_FULL) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pass's level after each vsync of a run of ticks.
    fn levels(w: &mut PauseWipe, step: u8, n: usize) -> Vec<Option<u8>> {
        (0..n)
            .map(|_| {
                w.tick(step);
                w.curtain_level()
            })
            .collect()
    }

    /// At the field's frame step of `2` the session runs every second vsync:
    /// the level climbs `20` a pass from the game frame after the accept's,
    /// the seventh pass spawns the menu (level `140 > 130`) and the mode word
    /// moves a frame later. `autorun_pause_wipe_step.lua` over
    /// `town01_field_card_boot` reads the accept at vsync `34`, `20` at `36`,
    /// `140` at `48` and game mode `0x16` at `50`. The opening ramp reaches `0xF2` on the thirteenth pass, and the close stands at
    /// `0xF2` one pass and lifts in thirteen - the town01 capture's
    /// `242, 222, .., 2` then `0`.
    #[test]
    fn the_ramp_runs_once_a_game_frame() {
        let mut w = PauseWipe::default();
        assert!(w.menu_spawned() && w.curtain_level().is_none());
        w.open();
        assert_eq!(w.curtain_level(), Some(0));
        let opening = levels(&mut w, 2, 6);
        assert_eq!(
            opening,
            vec![Some(0), Some(20), Some(20), Some(40), Some(40), Some(60)]
        );
        // The session ends the spawn's frame behind each game frame's tick.
        let (mut at_140, mut spawned_at) = (None, None);
        for v in 7..=42 {
            w.tick(2);
            if w.curtain_level() == Some(140) {
                at_140 = at_140.or(Some(v));
            }
            let ended = (v % 2 == 0).then(|| w.finish_spawn(2)).flatten();
            assert!(ended.is_none_or(|since| since == 2));
            if spawned_at.is_none() && w.menu_spawned() {
                spawned_at = Some(v);
            }
        }
        assert_eq!((at_140, spawned_at), (Some(48 - 34), Some(50 - 34)));
        assert_eq!(
            w,
            PauseWipe::Opening {
                level: 0xF2,
                vsyncs: 0
            }
        );
        assert!(w.curtain_level().is_none(), "the menu covers the field");
        w.close();
        assert_eq!(w.curtain_level(), Some(0xF2));
        let mut drawn = vec![w.curtain_level()];
        while w != PauseWipe::Idle {
            w.tick(2);
            drawn.push(w.curtain_level());
        }
        let passes: Vec<u8> = drawn.iter().step_by(2).flatten().copied().collect();
        assert_eq!(
            passes,
            vec![242, 222, 202, 182, 162, 142, 122, 102, 82, 62, 42, 22, 2]
        );
        assert_eq!(drawn.len(), 27, "thirteen passes of two vsyncs, then idle");
    }

    /// At a step of `3` each pass spans three vsyncs and climbs `30`.
    #[test]
    fn a_step_of_three_climbs_thirty_every_third_vsync() {
        let mut w = PauseWipe::default();
        w.open();
        let l = levels(&mut w, 3, 9);
        assert_eq!(
            l,
            vec![
                Some(0),
                Some(0),
                Some(30),
                Some(30),
                Some(30),
                Some(60),
                Some(60),
                Some(60),
                Some(90)
            ]
        );
    }

    /// Retail-faithful holds: the spawned menu waits out the overlay load
    /// in black, and a close holds black for the
    /// field's reload before the lifting ramp.
    #[test]
    fn the_load_holds_keep_the_menu_off_and_the_screen_dark() {
        let mut w = PauseWipe::default();
        w.open();
        while !w.menu_spawned() {
            w.tick(2);
        }
        w.hold_for_load(2);
        assert!(!w.menu_spawned());
        assert_eq!(w.curtain_level(), Some(PAUSE_WIPE_FULL as u8));
        let mut n = 2;
        while !w.menu_spawned() {
            w.tick(2);
            n += 1;
        }
        assert_eq!(n, LOAD_HOLD_OPEN_VSYNCS, "from the spawning pass");
        w.close_with_reload(0);
        assert!(w.reloading());
        assert_eq!(w.curtain_level(), Some(0xF2));
        for _ in 0..LOAD_HOLD_CLOSE_VSYNCS {
            w.tick(2);
        }
        assert_eq!(
            w,
            PauseWipe::Closing {
                level: 0xF2,
                vsyncs: 0
            }
        );
    }

    /// Stepped with the field's passes, the ramp draws its level once as it
    /// stands and then loses the pass's own step.
    #[test]
    fn a_ramp_over_the_field_lifts_by_each_passs_step() {
        let mut w = PauseWipe::Closing {
            level: 60,
            vsyncs: 0,
        };
        w.lift(2);
        assert_eq!(w.curtain_level(), Some(60));
        w.lift(3);
        assert_eq!(w.curtain_level(), Some((60 - 3 * PAUSE_WIPE_STEP) as u8));
        for _ in 0..4 {
            w.lift(3);
        }
        assert_eq!(w, PauseWipe::Idle);
    }

    /// A close before the menu spawned lifts from the current level.
    #[test]
    fn an_early_close_lifts_from_the_current_level() {
        let mut w = PauseWipe::default();
        w.open();
        for _ in 0..6 {
            w.tick(2);
        }
        w.close();
        assert_eq!(
            w,
            PauseWipe::Closing {
                level: 60,
                vsyncs: 0
            }
        );
    }
}

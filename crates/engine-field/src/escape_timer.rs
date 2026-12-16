//! The scripted countdown timer the field VM arms with `0x4C 0xD3`
//! (`SCHEDULE_TIMED_FLAGS`) - retail's "escape timer", the collapsing-dungeon
//! clock in `chitei2`.
//!
//! PORT: FUN_801D2EBC - countdown scheduler + HUD decomposition
//!
//! Source: `ghidra/scripts/funcs/overlay_cutscene_dialogue_801d2ebc.txt`.
//!
//! One retail function does three things per frame, and all three are here:
//! it subtracts the play-clock delta from the counter `_DAT_800845A0`, fires
//! a below-threshold flag and an expiry flag through `func_0x8003CE08` as the
//! count crosses each line, and decomposes what is left into the MM:SS.ff
//! readout plus its ink colour. The decomposition is therefore a product of
//! the tick, not of a renderer. The routine is the handler of the HUD actor
//! the timer op spawns, and that actor's own `+0x54` phase machine - which
//! holds a zeroed readout for [`EXPIRED_HOLD`] frames after expiry and then
//! kills the actor, ending the countdown - is [`EscapeTimerHud`].
//!
//! The installer half lives in [`legaia_engine_vm::field`] (`FUN_801DE840` case 0xD sub
//! 3, which writes the duration / threshold / packed-flag-word triple);
//! `legaia_engine_core::World` joins the two through its
//! `schedule_timed_flags` host hook and its per-frame `tick_escape_timer`.
//!
//! Separate from [`legaia_engine_dev_menu::dev_menu_leaves`], whose four addresses are the
//! developer-menu / records-screen leaves and have no engine caller.
//! Written from the disassembly; no Sony bytes live here.

/// Ink colour the escape-timer HUD selects from the remaining count
/// (`_DAT_8007B454`): white while there is time, then a warning colour, then
/// a critical colour below the last minute-and-a-half.
///
/// PORT: FUN_801D2EBC (`_DAT_8007B454` selection)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerInk {
    /// Remaining == 0: neutral / white (`2`).
    Neutral = 2,
    /// `0 < remaining <= 0x707`: warning (`6`).
    Warning = 6,
    /// `remaining > 0x707`: cool/safe (`7`).
    Safe = 7,
}

/// The retail ink logic on the NTSC-U overlay's threshold: `2` at zero, `6`
/// while non-zero and `<= 0x707`, `7` above `0x707` ([`timer_ink_with`]).
pub fn timer_ink(remaining: i32) -> TimerInk {
    timer_ink_with(remaining, &EscapeTimerLimits::NTSC)
}

/// The retail ink logic on a clock's own threshold
/// ([`EscapeTimerLimits::safe_from`]): `2` at zero, `6` below the threshold,
/// `7` from it up. The HUD actor's caller.
///
/// PORT: FUN_801D2EBC
pub fn timer_ink_with(remaining: i32, limits: &EscapeTimerLimits) -> TimerInk {
    if remaining == 0 {
        TimerInk::Neutral
    } else if remaining >= limits.safe_from {
        TimerInk::Safe
    } else {
        TimerInk::Warning
    }
}

/// Story-flag ids the scheduler fires as the counter drops. Both are the low
/// 12 bits of a packed word (`_DAT_800845C0`): the low half is a warning flag
/// fired once the counter falls below `_DAT_800845BC`, the high half an
/// expiry flag fired when it reaches zero.
///
/// PORT: FUN_801D2EBC (`func_0x8003CE08` calls)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TimerFlagEvents {
    /// Fire `flags[warning_flag & 0xFFF]` (counter dropped below threshold).
    pub warning_flag: Option<u16>,
    /// Fire `flags[expiry_flag & 0xFFF]` and disarm the timer (counter hit 0).
    pub expiry_flag: Option<u16>,
}

/// Live state of the escape-timer scheduler.
///
/// PORT: FUN_801D2EBC
#[derive(Debug, Clone, Copy, Default)]
pub struct EscapeTimer {
    /// Remaining countdown (`_DAT_800845A0`).
    pub remaining: i32,
    /// Below-threshold trigger point (`_DAT_800845BC`).
    pub warn_threshold: i32,
    /// Whether the timer is still armed (`_DAT_800845B8 != 0`).
    pub armed: bool,
    /// The armed duration `_DAT_800845B8` itself: the installer writes it
    /// beside the counter, expiry zeroes it (`sw zero,0x478` at
    /// `0x801D2F5C`), and a card load restarts the counter from it
    /// ([`Self::card_load_restart`]).
    pub duration: i32,
}

impl EscapeTimer {
    /// Advance the countdown by the frame-clock delta and report which story
    /// flags the tick fires. `clock_delta = new_clock - prev_clock`
    /// (`_DAT_80084570 - old _DAT_80073ED4`). `flag_word` is `_DAT_800845C0`:
    /// low half = warning flag, high half = expiry flag.
    ///
    /// When `busy` is set (the retail short-circuit for any of the three
    /// pause conditions) the counter is left untouched and no flags fire -
    /// the caller still refreshes the clock latch.
    ///
    /// PORT: FUN_801D2EBC (scheduler head)
    pub fn tick(&mut self, clock_delta: i32, flag_word: u32, busy: bool) -> TimerFlagEvents {
        let mut events = TimerFlagEvents::default();
        if busy {
            return events;
        }
        self.remaining -= clock_delta;
        if self.remaining < 1 {
            self.armed = false;
            self.duration = 0;
            events.expiry_flag = Some(((flag_word >> 16) & 0xFFF) as u16);
        }
        if self.remaining < self.warn_threshold {
            events.warning_flag = Some((flag_word & 0xFFF) as u16);
        }
        events
    }

    /// Take [`FIELD_RETURN_PENALTY`] off a running clock: MAIN INIT's warp
    /// arm, the field entry a battle, a minigame or an FMV resume returns
    /// through (field-entry word `_DAT_8007B8B8 == 2`), tests the armed
    /// duration word and subtracts `0x4B0` from the live counter:
    ///
    /// ```text
    /// 8003b62c  lw    a0,0x478(a1)    ; _DAT_800845B8, the armed duration
    /// 8003b634  beq   a0,zero,...     ; disarmed: skip
    /// 8003b63c  lw    v0,0x460(a1)    ; _DAT_800845A0, the live counter
    /// 8003b644  addiu v0,v0,-0x4b0
    /// 8003b648  sw    v0,0x460(a1)
    /// ```
    ///
    /// No flag fires here and nothing clamps: a counter taken to zero or
    /// below expires on the drain's next tick ([`Self::tick`]). The cold
    /// field entry (a door or a scene change, word `0`) skips the block, so
    /// what the escape costs is the fights on the way, twenty seconds each.
    ///
    /// PORT: FUN_8003AEB0 (`0x8003B62C..0x8003B648`)
    pub fn field_return_penalty(&mut self) {
        if self.armed {
            self.remaining -= FIELD_RETURN_PENALTY;
        }
    }

    /// The card-load arm of the MAN loader: on the field entry a card load
    /// raises `_DAT_8007B8C0` for, an armed clock restarts from its full
    /// duration (`lw a0,0x478` / `beq a0,zero` / `lh -0x4740` / `beq` /
    /// `sw a0,0x460` at `0x8003B96C..0x8003B98C`). Returns whether the clock
    /// is armed, which is also when the loader respawns its HUD actor
    /// (`jal 0x801D596C` at `0x8003B998`).
    ///
    /// PORT: FUN_8003AEB0 (`0x8003B964..0x8003B99C`)
    pub fn card_load_restart(&mut self) -> bool {
        if self.duration == 0 {
            return false;
        }
        self.remaining = self.duration;
        self.armed = true;
        true
    }

    /// Decompose the remaining count into the MM:SS.ff fields the HUD draws.
    /// `frames = remaining % 60`, `seconds = (remaining/60) % 60`,
    /// `minutes = (remaining/60) / 60`.
    ///
    /// PORT: FUN_801D2EBC (`% 0x3C` decomposition + `(frames*100)/0x3C`)
    pub fn hud_fields(&self) -> (i32, i32, i32) {
        let frames = self.remaining % 60;
        let seconds = (self.remaining / 60) % 60;
        let minutes = (self.remaining / 60) / 60;
        // The hundredths cell is `(frames * 100) / 60`.
        let hundredths = frames * 100 / 60;
        (minutes, seconds, hundredths)
    }
}

/// Ticks MAIN INIT's warp arm takes off a running clock on every return to
/// the field from a battle, a minigame or an FMV resume (`addiu v0,v0,-0x4b0`
/// at `0x8003B644`): twenty seconds.
pub const FIELD_RETURN_PENALTY: i32 = 0x4B0;

/// Frames the expired readout holds `00:00.00` before the HUD actor kills
/// itself: `+0x68 >= 0x79` (`slti v0,v0,0x79` at `0x801D3098`).
pub const EXPIRED_HOLD: i16 = 0x79;

/// The HUD actor's two wall-clock limits, in vsyncs of the clock the game
/// runs on.
///
/// The PAL field overlays rescale both for a 50 Hz vsync where the NTSC-U
/// one has them for 60 (`slti 0x79` at `0x801D3098` becomes `0x65`, the ink
/// test's `0x708` at `0x801D30D8` becomes `0x5DC`; `docs/reference/pal-builds.md`
/// § What a 50 Hz clock changes): two seconds of expired readout and thirty
/// seconds of safe ink either way. The countdown itself, its flags and its
/// `% 60` readout stay per vsync on every build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EscapeTimerLimits {
    /// Vsyncs the expired readout holds before the actor kills itself.
    pub expired_hold: i16,
    /// The count from which the readout inks safe (`7`).
    pub safe_from: i32,
}

impl EscapeTimerLimits {
    /// The NTSC-U overlay's: [`EXPIRED_HOLD`] and `0x708`.
    pub const NTSC: Self = Self {
        expired_hold: EXPIRED_HOLD,
        safe_from: 0x708,
    };
    /// The PAL overlays': `0x65` and `0x5DC`.
    pub const PAL: Self = Self {
        expired_hold: 0x65,
        safe_from: 0x5DC,
    };

    /// The limits for a session on the PAL console's 50 Hz clock or not. A
    /// PAL disc on the port's default 60 Hz clock keeps the NTSC-U values,
    /// which hold the same wall-clock spans at that rate.
    pub fn for_clock(pal_50hz: bool) -> Self {
        if pal_50hz { Self::PAL } else { Self::NTSC }
    }
}

/// The HUD actor's own phase machine, `+0x54` (`0x801D2FE8..0x801D30B4`).
///
/// `FUN_801D2EBC` is the handler of the HUD actor the timer op spawns, so
/// the countdown lives exactly as long as that actor does. After the count
/// runs out (or the timer is disarmed) the actor does not vanish on the spot:
///
/// - **phase 0** - while the timer is armed and the count positive, the
///   readout is the live decomposition. Otherwise the count is zeroed, the
///   digits are drawn as zeros, and the phase advances;
/// - **phase 1** - zero the hold clock `+0x68`, advance, and fall straight
///   into phase 2's body the same frame;
/// - **phase 2** - zero the count and the digits, add the frame step to
///   `+0x68`, and once it reaches [`EXPIRED_HOLD`] set the kill bit
///   (`+0x10 |= 8`).
///
/// The draw that follows runs in every phase, so the expired timer shows a
/// neutral-ink `00:00.00` for the hold.
///
/// PORT: FUN_801D2EBC (the `+0x54` phase machine)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EscapeTimerHud {
    /// `+0x54`.
    pub phase: u8,
    /// `+0x68` - the expired-readout hold clock.
    pub hold: i16,
}

/// Where the countdown's readout sits: the spawner seeds the actor's position
/// pair `+0x14` / `+0x16` with `(0xC0, 0x10)`.
pub const COUNTDOWN_HUD_POS: (i16, i16) = (0xC0, 0x10);

/// The second pair the spawner seeds, `+0x24` / `+0x26`.
pub const COUNTDOWN_HUD_POS_B: (i16, i16) = (0xC0, -0x10);

/// The spawner's `+0x6A` seed.
pub const COUNTDOWN_HUD_SCALE: i16 = 0x200;

/// What the countdown actor's install / remove routine does on one call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountdownSpawn {
    /// Disarmed with an actor live: its kill bit is set (`+0x10 |= 8`).
    Retire,
    /// Armed with no actor live: allocate descriptor `0x801F22DC` and seed
    /// the record - phase `+0x54` and hold `+0x68` zero, the readout at
    /// [`COUNTDOWN_HUD_POS`].
    Spawn(EscapeTimerHud),
    /// Armed with an actor already live (it keeps its phase), or disarmed
    /// with none.
    Leave,
}

/// The countdown actor's install / remove, which the arming op `4C D3` calls
/// after it has written the timer's words.
///
/// `armed` is `_DAT_800845B8` as the op left it and `live` whether the actor
/// list holds one whose handler is the HUD tick `0x801D2EBC` (`FUN_8003CF04`).
/// The lookup runs first, whatever the word (`0x801D5984..0x801D598C`).
///
/// PORT: FUN_801D596C
pub fn countdown_actor_spawn(armed: i32, live: bool) -> CountdownSpawn {
    match (armed != 0, live) {
        (false, true) => CountdownSpawn::Retire,
        (true, false) => CountdownSpawn::Spawn(EscapeTimerHud::default()),
        _ => CountdownSpawn::Leave,
    }
}

/// What one pass of [`EscapeTimerHud::step`] leaves on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EscapeTimerHudFrame {
    /// `(minutes, seconds, hundredths)` - zeros once the timer has expired.
    pub digits: (i32, i32, i32),
    /// The ink `_DAT_8007B454` the digits draw in.
    pub ink: TimerInk,
    /// The actor set its kill bit this frame.
    pub teardown: bool,
}

impl EscapeTimerHud {
    /// One pass of the phase machine, after [`EscapeTimer::tick`] has drained
    /// the count this frame. `frame_step` is `DAT_1F800393`.
    pub fn step(&mut self, timer: &mut EscapeTimer, frame_step: u8) -> EscapeTimerHudFrame {
        self.step_with(timer, frame_step, &EscapeTimerLimits::NTSC)
    }

    /// [`Self::step`] on a clock's own limits ([`EscapeTimerLimits`]).
    pub fn step_with(
        &mut self,
        timer: &mut EscapeTimer,
        frame_step: u8,
        limits: &EscapeTimerLimits,
    ) -> EscapeTimerHudFrame {
        let mut zeroed = false;
        let mut teardown = false;
        let mut phase2 = false;
        match self.phase {
            0 => {
                if !(timer.armed && timer.remaining > 0) {
                    timer.remaining = 0;
                    zeroed = true;
                    self.phase = 1;
                }
            }
            1 => {
                self.hold = 0;
                self.phase = 2;
                phase2 = true;
            }
            2 => phase2 = true,
            _ => {}
        }
        if phase2 {
            timer.remaining = 0;
            zeroed = true;
            self.hold = self.hold.wrapping_add(i16::from(frame_step));
            teardown = self.hold >= limits.expired_hold;
        }
        let digits = if zeroed {
            (0, 0, 0)
        } else {
            timer.hud_fields()
        };
        EscapeTimerHudFrame {
            digits,
            ink: timer_ink_with(timer.remaining, limits),
            teardown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_timer_ink_thresholds() {
        assert_eq!(timer_ink(0), TimerInk::Neutral);
        assert_eq!(timer_ink(0x708), TimerInk::Safe);
        assert_eq!(timer_ink(0x707), TimerInk::Warning);
        assert_eq!(timer_ink(1), TimerInk::Warning);
    }

    #[test]
    fn a_field_return_takes_twenty_seconds_off_a_running_clock() {
        let mut t = EscapeTimer {
            remaining: 21600,
            warn_threshold: 3600,
            armed: true,
            duration: 1,
        };
        t.field_return_penalty();
        assert_eq!(t.remaining, 21600 - 0x4B0);
        // Disarmed (`_DAT_800845B8 == 0`): the block is skipped.
        let mut idle = EscapeTimer {
            remaining: 500,
            warn_threshold: 0,
            armed: false,
            duration: 0,
        };
        idle.field_return_penalty();
        assert_eq!(idle.remaining, 500);
        // No clamp and no flag at the return: the drain's next tick expires
        // a counter the penalty took below one.
        let mut short = EscapeTimer {
            remaining: 600,
            warn_threshold: 0,
            armed: true,
            duration: 1,
        };
        short.field_return_penalty();
        assert_eq!(short.remaining, 600 - 0x4B0);
        assert!(short.armed);
        let ev = short.tick(1, 0x0396_0015, false);
        assert_eq!(ev.expiry_flag, Some(0x396));
        assert!(!short.armed);
    }

    #[test]
    fn escape_timer_fires_flags_on_expiry() {
        let mut t = EscapeTimer {
            remaining: 5,
            warn_threshold: 100,
            armed: true,
            duration: 1,
        };
        // flag word: low half 0x0C7 (warning), high half 0x123 (expiry).
        let ev = t.tick(10, 0x0123_00C7, false);
        assert_eq!(t.remaining, -5);
        assert!(!t.armed); // disarmed on expiry
        assert_eq!(ev.expiry_flag, Some(0x123));
        assert_eq!(ev.warning_flag, Some(0x0C7)); // also below threshold
    }

    #[test]
    fn escape_timer_warning_only() {
        let mut t = EscapeTimer {
            remaining: 200,
            warn_threshold: 100,
            armed: true,
            duration: 1,
        };
        // drop to 150 -> above 0, below... no, 150 > 100 -> no warning yet.
        let ev = t.tick(50, 0x0123_00C7, false);
        assert_eq!(t.remaining, 150);
        assert!(t.armed);
        assert_eq!(ev.expiry_flag, None);
        assert_eq!(ev.warning_flag, None);
        // drop below threshold.
        let ev = t.tick(60, 0x0123_00C7, false);
        assert_eq!(t.remaining, 90);
        assert_eq!(ev.warning_flag, Some(0x0C7));
        assert_eq!(ev.expiry_flag, None);
    }

    #[test]
    fn escape_timer_busy_freezes() {
        let mut t = EscapeTimer {
            remaining: 5,
            warn_threshold: 100,
            armed: true,
            duration: 1,
        };
        let ev = t.tick(10, 0x0123_00C7, true);
        assert_eq!(t.remaining, 5); // untouched
        assert!(t.armed);
        assert_eq!(ev, TimerFlagEvents::default());
    }

    #[test]
    fn escape_timer_hud_fields() {
        let t = EscapeTimer {
            remaining: 60 * 90 + 30, // 1m30s + 30 frames
            warn_threshold: 0,
            armed: true,
            duration: 1,
        };
        let (m, s, hundredths) = t.hud_fields();
        assert_eq!(m, 1);
        assert_eq!(s, 30);
        assert_eq!(hundredths, 30 * 100 / 60); // 50
    }

    #[test]
    fn expired_hud_holds_zeros_then_tears_down() {
        let mut t = EscapeTimer {
            remaining: 2,
            warn_threshold: 0,
            armed: true,
            duration: 1,
        };
        let mut hud = EscapeTimerHud::default();
        t.tick(1, 0, false);
        let f = hud.step(&mut t, 1);
        assert_eq!((f.digits, f.teardown, hud.phase), ((0, 0, 1), false, 0));
        t.tick(1, 0, false); // hits zero: disarms
        let f = hud.step(&mut t, 1);
        assert_eq!(
            (f.digits, f.ink, hud.phase),
            ((0, 0, 0), TimerInk::Neutral, 1)
        );
        // Phase 1 falls into phase 2 the same frame: hold = 1.
        t.tick(1, 0, false);
        let f = hud.step(&mut t, 1);
        assert_eq!((hud.phase, hud.hold, f.teardown), (2, 1, false));
        assert_eq!(t.remaining, 0, "phase 2 zeroes the count each frame");
        let mut frames = 1;
        loop {
            t.tick(1, 0, false);
            frames += 1;
            if hud.step(&mut t, 1).teardown {
                break;
            }
        }
        assert_eq!(frames, EXPIRED_HOLD as i32);
    }

    #[test]
    fn the_pal_clock_takes_the_pal_overlays_limits() {
        let pal = EscapeTimerLimits::for_clock(true);
        assert_eq!(pal, EscapeTimerLimits::PAL);
        assert_eq!(EscapeTimerLimits::for_clock(false), EscapeTimerLimits::NTSC);
        assert_eq!(timer_ink_with(0x5DB, &pal), TimerInk::Warning);
        assert_eq!(timer_ink_with(0x5DC, &pal), TimerInk::Safe);
        assert_eq!(timer_ink(0x707), TimerInk::Warning);
        assert_eq!(timer_ink(0x708), TimerInk::Safe);
        // The expired hold runs 0x65 vsyncs on the PAL clock.
        let mut timer = EscapeTimer::default();
        let mut hud = EscapeTimerHud::default();
        let mut vsyncs = 0;
        while !hud.step_with(&mut timer, 1, &pal).teardown {
            vsyncs += 1;
            assert!(vsyncs < 0x200);
        }
        assert_eq!(vsyncs, 0x65);
    }
}

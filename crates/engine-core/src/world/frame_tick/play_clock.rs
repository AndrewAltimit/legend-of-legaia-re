//! The play-time clock: retail's vsync counter, advanced one sim tick at a time.

use super::*;

/// Vsyncs per second of retail's play counter (`0x80084570`); the save
/// screen divides by `3600` for minutes and `216000` for hours.
pub const PLAY_COUNTER_HZ: u8 = 60;

/// The longest gap between two pause-hand steps that counts as menu frames
/// (`World::pause_hand_bob`); a longer one is the menu closed in between.
pub const PAUSE_HAND_MAX_STEP: u32 = 4;

impl World {
    /// Advance the play-time counter by `delta_seconds` whole seconds. The
    /// sub-second remainder ([`FrameClock::play_tick_phase`]) is untouched.
    ///
    /// [`FrameClock::play_tick_phase`]: legaia_engine_vm::frame_clock::FrameClock::play_tick_phase
    pub fn advance_play_time(&mut self, delta_seconds: u32) {
        self.clock.play_time_seconds = self.clock.play_time_seconds.saturating_add(delta_seconds);
    }

    /// Count one sim tick on the play clock.
    ///
    /// Retail's counter is the vsyncs the game ran: the frame pacer adds the
    /// frame step `DAT_1F800393` (vsyncs this game frame took) once per game
    /// frame, gated on the mode's flag bit (`0x80016ED0..0x80016EFC` in
    /// `FUN_80016B6C`; the gate is
    /// `legaia_engine_mode::mode::GameMode::play_counter_runs`). One
    /// `World::tick` is one vsync, so a counted tick is one count, and the
    /// session counts each tick it hands out (`BootSession::claim_tick`),
    /// whichever screen owns it - the pause menu and a movie run under
    /// counting modes too.
    ///
    /// A host that does not run ticks - a backgrounded tab, a minimised
    /// window, a suspended machine - counts nothing, as retail's counter
    /// stands still when the game does not run a frame. Earlier the hosts
    /// read their wall clock and needed a stall guard to say the same.
    ///
    /// REF: FUN_80016B6C
    pub fn count_play_tick(&mut self) {
        let phase = self.clock.play_tick_phase + 1;
        if phase >= PLAY_COUNTER_HZ {
            self.clock.play_tick_phase = 0;
            self.advance_play_time(1);
        } else {
            self.clock.play_tick_phase = phase;
        }
    }

    /// Retail's play counter `0x80084570`: the vsyncs the game has run.
    pub fn play_vsync_counter(&self) -> u32 {
        self.clock
            .play_time_seconds
            .wrapping_mul(u32::from(PLAY_COUNTER_HZ))
            .wrapping_add(u32::from(self.clock.play_tick_phase))
    }

    /// The bob of the pause screen's animated (mode `1`) hand this frame,
    /// after the frame's `hands` (in the order the screen calls the cursor
    /// primitive) have stepped kind `0`'s timer by the vsyncs since the last
    /// step: a hand that stands somewhere new starts its bob over, a hand
    /// that stays runs on (`0x8002BA00..0x8002BA38`). `None` with no mode-`1`
    /// hand among them.
    ///
    /// Retail steps the timer once a menu frame by the frame step; the
    /// screens step it from their draw, by the play clock's vsyncs since the
    /// last draw, which is the same count however the host paces its draws.
    /// A gap longer than [`PAUSE_HAND_MAX_STEP`] is the menu closed between
    /// two draws (retail's timer stands still while nothing calls it) and
    /// counts as one frame. A position is any key that changes when the hand
    /// moves.
    ///
    /// REF: FUN_8002B994
    pub fn pause_hand_bob(
        &self,
        hands: &[legaia_engine_dialog::cursor_sprite::HandCall],
    ) -> Option<(i32, i32)> {
        let now = self.play_vsync_counter();
        let mut st = self.menu.pause_hands.borrow_mut();
        let step = st
            .stepped_at
            .map(|at| now.wrapping_sub(at))
            .map_or(0, |d| if d > PAUSE_HAND_MAX_STEP { 1 } else { d as u8 });
        st.stepped_at = Some(now);
        st.sprites
            .hands_frame(
                legaia_engine_dialog::cursor_sprite::KIND_HAND,
                hands,
                step,
                now,
            )
            .map(|p| (p.dx, p.dy))
    }
}

#[cfg(test)]
mod pause_hand_tests {
    use super::*;
    use legaia_engine_dialog::cursor_sprite::HandCall;

    fn at(row: i16, mode: u8) -> [HandCall; 1] {
        [HandCall { x: 1, y: row, mode }]
    }

    /// A mode-`1` hand runs its bob on while it stays, starts over when it
    /// moves, and a still hand (mode `0`) leaves the timer alone.
    #[test]
    fn the_animated_hand_restarts_its_bob_on_a_move() {
        let mut w = World::new();
        assert_eq!(w.pause_hand_bob(&at(0, 1)), Some((2, 0)), "a new spot");
        for _ in 0..20 {
            w.count_play_tick();
            w.pause_hand_bob(&at(0, 1));
        }
        // Twenty vsyncs on: entry `20 >> 2 = 5`.
        assert_eq!(w.pause_hand_bob(&at(0, 1)), Some((0, 0)));
        w.count_play_tick();
        w.count_play_tick();
        assert_eq!(w.pause_hand_bob(&at(0, 0)), None, "a still hand");
        // The still frame left the timer where it stood: its vsyncs do not
        // count, and four more frames reach entry `24 >> 2 = 6`.
        for _ in 0..3 {
            w.count_play_tick();
            w.pause_hand_bob(&at(0, 1));
        }
        w.count_play_tick();
        assert_eq!(w.pause_hand_bob(&at(0, 1)), Some((-1, 0)), "timer 20 + 4");
        w.count_play_tick();
        assert_eq!(w.pause_hand_bob(&at(1, 1)), Some((2, 0)), "moved: over");
        // A long gap (the menu closed) counts as one frame.
        for _ in 0..600 {
            w.count_play_tick();
        }
        assert_eq!(w.pause_hand_bob(&at(1, 1)), Some((2, 0)));
    }
}

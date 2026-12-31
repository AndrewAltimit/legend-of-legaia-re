//! The play-time clock: retail's vsync counter, advanced one sim tick at a time.

use super::*;

/// Vsyncs per second of retail's play counter (`0x80084570`); the save
/// screen divides by `3600` for minutes and `216000` for hours.
pub const PLAY_COUNTER_HZ: u8 = 60;

/// An offset `(dx, dy)` for each kind of the cursor primitive.
pub type KindBobs = [(i32, i32); 4];

/// The longest gap between two pause-hand steps that counts as menu frames
/// (`World::pause_hand_bob`); a longer one is the menu closed in between.
pub const PAUSE_HAND_MAX_STEP: u32 = 4;

impl World {
    /// Counts a second of the play counter: a European disc run at its own
    /// 50 Hz has fifty vsyncs in one, and its save screen divides by that.
    fn play_counter_hz(&self) -> u8 {
        if self.toggles.pal_50hz {
            50
        } else {
            PLAY_COUNTER_HZ
        }
    }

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
        if phase >= self.play_counter_hz() {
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
            .wrapping_mul(u32::from(self.play_counter_hz()))
            .wrapping_add(u32::from(self.clock.play_tick_phase))
    }

    /// Stand the play counter on `vsyncs`, the retail comparison's seat of a
    /// state's displayed frame (`LEGAIA_SEAT_PLAY_CLOCK`). The pause hands'
    /// step reads the counter, so it is taken from here on: the seat moves
    /// no timer.
    pub fn seat_play_clock(&mut self, vsyncs: u32) {
        let hz = u32::from(self.play_counter_hz());
        self.clock.play_time_seconds = vsyncs / hz;
        self.clock.play_tick_phase = (vsyncs % hz) as u8;
        let mut st = self.menu.pause_hands.borrow_mut();
        if st.stepped_at.is_some() {
            st.stepped_at = Some(vsyncs.wrapping_sub(1));
        }
    }

    /// The bob of the pause screen's animated (mode `1`) hand this frame,
    /// after the frame's `hands` (in the order the screen calls the cursor
    /// primitive) have stepped kind `0`'s timer by the vsyncs since the last
    /// step: a hand that stands somewhere new starts its bob over, a hand
    /// that stays runs on (`0x8002BA00..0x8002BA38`). `None` with no mode-`1`
    /// hand among them. [`Self::pause_cursor_bob`] for kind `0` alone.
    ///
    /// REF: FUN_8002B994
    pub fn pause_hand_bob(
        &self,
        hands: &[legaia_engine_dialog::cursor_sprite::HandCall],
    ) -> Option<(i32, i32)> {
        let calls: Vec<_> = hands
            .iter()
            .map(|&h| (legaia_engine_dialog::cursor_sprite::KIND_HAND, h))
            .collect();
        self.pause_cursor_bob(&calls)[legaia_engine_dialog::cursor_sprite::KIND_HAND]
    }

    /// The bob each kind's animated (mode `1`) call draws this frame, after
    /// the frame's `calls` - `(kind, call)` in the order the screen makes
    /// them - have stepped each kind's timer by the vsyncs since the last
    /// step: the hands are kind `0`, the Status pager triangles kinds `2` /
    /// `3`. A call that stands somewhere new starts its kind's bob over, one
    /// that stays runs on (`0x8002BA00..0x8002BA38`); a kind with no mode-`1`
    /// call this frame answers `None`.
    ///
    /// Retail steps the timers once a menu frame by the frame step; the
    /// screens step them from their draw, by the play clock's vsyncs since
    /// the last draw, which is the same count however the host paces its
    /// draws. A gap longer than [`PAUSE_HAND_MAX_STEP`] is the menu closed
    /// between two draws (retail's timer stands still while nothing calls
    /// it) and counts as one frame. A position is any key that changes when
    /// the call moves. Timers seated since the last step
    /// ([`Self::seat_pause_cursor_timers`]) replace the stepped ones.
    ///
    /// REF: FUN_8002B994
    pub fn pause_cursor_bob(
        &self,
        calls: &[(usize, legaia_engine_dialog::cursor_sprite::HandCall)],
    ) -> [Option<(i32, i32)>; 4] {
        let now = self.play_vsync_counter();
        let mut st = self.menu.pause_hands.borrow_mut();
        let step = st
            .stepped_at
            .map(|at| now.wrapping_sub(at))
            .map_or(0, |d| if d > PAUSE_HAND_MAX_STEP { 1 } else { d as u8 });
        st.stepped_at = Some(now);
        let seat = st.seat.take();
        st.calls = calls.to_vec();
        let mut out = [None; 4];
        for (kind, slot) in out.iter_mut().enumerate() {
            let hands: Vec<_> = calls
                .iter()
                .filter(|(k, _)| *k == kind)
                .map(|(_, h)| *h)
                .collect();
            if hands.is_empty() {
                continue;
            }
            *slot = st
                .sprites
                .hands_frame(kind, &hands, step, now)
                .map(|p| (p.dx, p.dy));
            if let Some(t) = seat {
                let bob = st.sprites.seat_timer(kind, t[kind]);
                *slot = slot.map(|_| bob);
            }
        }
        out
    }

    /// The bobs of the hands on a pause screen that a press has left, per
    /// kind: `(stayed, moved)`. Their painters run as long as their windows
    /// are up, so an animated hand keeps bobbing.
    ///
    /// On the frame of the press (`pending`) the old screen's calls are made
    /// again where they stood, and their timers run on: that is `stayed`.
    /// While its window slides, a call stands somewhere new each frame and
    /// restarts its timer, so the hand draws the first bob entry (`moved`),
    /// and the next call elsewhere starts over too.
    ///
    /// REF: FUN_8002B994 (`0x8002BA00..0x8002BA38`)
    pub fn pause_cursor_carried(&self, pending: bool) -> (KindBobs, KindBobs) {
        use legaia_engine_dialog::cursor_sprite::{CursorSprites, HandCall};
        let start = HandCall {
            x: 0,
            y: 0,
            mode: 1,
        };
        let moved = std::array::from_fn(|kind| {
            CursorSprites::default()
                .hands_frame(kind, &[start], 0, 0)
                .map_or((0, 0), |p| (p.dx, p.dy))
        });
        let calls = self.menu.pause_hands.borrow().calls.clone();
        if pending {
            let bobs = self.pause_cursor_bob(&calls);
            return (bobs.map(|b| b.unwrap_or_default()), moved);
        }
        ([(0, 0); 4], moved)
    }

    /// The frame of the page mark (kind `1`, mode `1`) a menu window draws at
    /// stage position `(x, y)`: the two notices and the Point Card window end
    /// on that call (`FUN_801DCCB4`, `FUN_801DCD58`, `FUN_801DCE20`). Stepped
    /// from the draw as [`Self::pause_cursor_bob`] is.
    ///
    /// REF: FUN_8002B994
    pub fn pause_page_mark(&self, x: i32, y: i32) -> u8 {
        let now = self.play_vsync_counter();
        let mut st = self.menu.pause_hands.borrow_mut();
        let step = st
            .mark_stepped_at
            .map(|at| now.wrapping_sub(at))
            .map_or(0, |d| if d > PAUSE_HAND_MAX_STEP { 1 } else { d as u8 });
        st.mark_stepped_at = Some(now);
        st.sprites
            .call(
                legaia_engine_dialog::cursor_sprite::KIND_PAGE_MARK,
                x as i16,
                y as i16,
                step,
            )
            .frame
    }

    /// Seat the pause cursor kinds' timers (`0x801C6010 + kind*4`) on the
    /// next step ([`Self::pause_cursor_bob`]) - the retail comparison's
    /// phase alignment: a timer counts vsyncs since its call arrived where
    /// it stands, which a seed does not replay.
    pub fn seat_pause_cursor_timers(&self, timers: [i32; 4]) {
        self.menu.pause_hands.borrow_mut().seat = Some(timers);
    }

    /// Seat the cursor primitive's whole state from a retail RAM image, for
    /// the dialogue pager and the pause screens alike. A pause screen's first
    /// draw behind the next counted tick is the table the image holds, its
    /// timers already stepped.
    pub fn seat_cursor_words(
        &mut self,
        words: &[legaia_engine_dialog::cursor_sprite::CursorWords; 4],
    ) {
        self.dialog.cursor_sprites.seat_words(words);
        let counted = self.play_vsync_counter().wrapping_add(1);
        let mut st = self.menu.pause_hands.borrow_mut();
        st.sprites.seat_words(words);
        st.stepped_at = Some(counted);
        st.mark_stepped_at = Some(counted);
    }
}

#[cfg(test)]
mod pause_hand_tests {
    use super::*;
    use legaia_engine_dialog::cursor_sprite::HandCall;

    fn at(row: i16, mode: u8) -> [HandCall; 1] {
        [HandCall { x: 1, y: row, mode }]
    }

    /// Fifty ticks are a second on the 50 Hz clock.
    #[test]
    fn a_second_is_the_clocks_own_vsyncs() {
        for (pal_50hz, ticks) in [(false, 60), (true, 50)] {
            let mut w = World::new();
            w.toggles.pal_50hz = pal_50hz;
            for _ in 0..ticks * 90 {
                w.count_play_tick();
            }
            assert_eq!(w.clock.play_time_seconds, 90);
            assert_eq!(w.play_vsync_counter(), ticks * 90);
        }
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

    /// A seated timer replaces the stepped one on the next step, and the
    /// kinds step apart: the pager triangles run on their own timers, the
    /// right one's bob mirrored.
    #[test]
    fn seated_timers_take_the_next_step() {
        let w = World::new();
        let call = |kind: usize, x: i16| (kind, HandCall { x, y: 90, mode: 1 });
        let calls = [call(0, 2), call(2, -2), call(3, 72)];
        assert_eq!(
            w.pause_cursor_bob(&calls),
            [Some((2, 0)), None, Some((2, 0)), Some((-2, 0))]
        );
        // Timer 28: entry `28 >> 2 = 7`, `(-2, 0)`.
        w.seat_pause_cursor_timers([28, 0, 20, 24]);
        assert_eq!(
            w.pause_cursor_bob(&calls),
            [Some((-2, 0)), None, Some((0, 0)), Some((1, 0))]
        );
        // Taken once: the next step runs on from the seat.
        let mut w = w;
        for _ in 0..4 {
            w.count_play_tick();
        }
        assert_eq!(w.pause_cursor_bob(&calls)[0], Some((2, 0)), "28 + 4 wraps");
    }
}

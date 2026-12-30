//! The end-of-match score tally and its drain cadence.

use super::*;

// --- End-of-match score tally ----------------------------------------------

/// Remainder above which the tally drains at [`TALLY_DIVISOR_FAST`] per step.
pub const TALLY_FAST_THRESHOLD: i32 = 5;
/// Remainder below which the tally drains one unit per step.
pub const TALLY_SLOW_THRESHOLD: i32 = 3;
/// Divisor applied to a large remainder (`> TALLY_FAST_THRESHOLD`).
pub const TALLY_DIVISOR_FAST: i32 = 5;
/// Divisor applied to a mid-sized remainder.
pub const TALLY_DIVISOR_MID: i32 = 2;

/// How much the end-of-match tally moves out of a counter this frame, given
/// the amount still to drain.
///
/// The tally screen animates four score counters emptying into the running
/// total and the player's gold. The step is proportional, not linear, so a big
/// remainder empties fast and the last few units tick over one at a time:
/// `> 5` drains a fifth per frame, `3..=5` a half, and `< 3` exactly one - so
/// the counter always reaches zero rather than asymptotically approaching it.
///
/// `skip` is the tally's fast-forward flag (`DAT_801dbf00`): when set the whole
/// remainder moves in one step, which is what makes holding the button snap
/// the tally to its end state.
// PORT: FUN_801d6710 (tally drain step; the doc's "digit drawer" reading is
// wrong - this function draws nothing, it is the per-frame drain rate)
// REF: FUN_801d14b0 (the same routine linked into the PROT 0977 hub overlay)
// Wired: [`BakaTally::tick`] (the port of `FUN_801d239c`) calls this for
// every counter step, and [`BakaFight`] runs a tally once the match is
// decided, so the drain rate paces the prize actually reaching party gold.
//
// `FUN_801D6710` and the hub overlay's `FUN_801D14B0` are **one routine linked
// twice**: the two dumps are 24 instructions each and agree opcode for opcode
// and register for register, differing only in the `lui`/`lw` pair that loads
// the bypass flag (`DAT_801DBF00` here, `DAT_801D1AB4` there) and in the
// relocated branch targets. So the port holds one implementation and this entry
// delegates to it - the shape the `sin_4096` incident argues for, where two
// reproductions of one table disagreed and nothing compared them.
pub fn tally_drain_step(remaining: i32, skip: bool) -> i32 {
    crate::other_game_overlay::step_scale(remaining, skip)
}

/// Run one counter of the tally to empty, returning the per-frame steps it
/// takes. Each step is [`tally_drain_step`] of what is left; the sum is the
/// original `amount`.
///
/// Retail drains a negative counter by the same rule, which would run away
/// from zero - no call site produces one, and the port treats it as empty.
pub fn tally_drain_sequence(amount: i32) -> Vec<i32> {
    let mut left = amount.max(0);
    let mut steps = Vec::new();
    while left > 0 {
        let step = tally_drain_step(left, false).clamp(1, left);
        steps.push(step);
        left -= step;
    }
    steps
}

/// Frame-steps a tally row must have been on screen before its counter is
/// allowed to drain (`fade < 0x11` stalls the row in `FUN_801d239c`).
pub const TALLY_FADE_GATE: i32 = 0x11;

/// Number of counters the end-of-match tally drains.
pub const TALLY_COUNTERS: usize = 4;

/// Index of the tally counter that pays into the player's gold rather than
/// into the on-screen score total (`DAT_801dbee8` → `_DAT_80084440`).
pub const TALLY_GOLD_COUNTER: usize = 3;

/// The end-of-match **score tally**: four counters draining, strictly in
/// order, into the running total and the player's gold.
///
/// PORT: FUN_801d239c (end-of-match score tally). The retail screen holds
/// four counters (`DAT_801dbee0` / `DAT_801dbed8` / `DAT_801dbedc` for the
/// score rows and `DAT_801dbee8` for the coin prize). Each row has its own
/// fade counter that advances by the frame step while the row *just above*
/// it is empty; a row drains only once every earlier row has emptied, and
/// starts when its fade reaches
/// [`TALLY_FADE_GATE`], moves [`tally_drain_step`] out per frame and queues
/// the tick blip ([`BAKA_CUE_CURSOR`]) on every step. The first three rows
/// feed the score total (`DAT_801dbee4`); the fourth feeds party gold.
///
/// The fast-forward latch is the retail one: `FUN_801d239c` opens by testing
/// the edge-triggered pad word `_DAT_8007b874 & 0xf0` (any face button) and
/// setting `DAT_801dbf00`, which makes [`tally_drain_step`] move each whole
/// remainder in a single step - so holding a button snaps the tally to its
/// end state. The latch is never cleared inside the tally, matching retail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BakaTally {
    counters: [i32; TALLY_COUNTERS],
    fade: [i32; TALLY_COUNTERS],
    total: i32,
    gold_drained: i32,
    gold_pending: i32,
    fast_forward: bool,
    cues: Vec<u8>,
    /// The label seats (`BakaSeats::tally`).
    seats: [i32; 7],
}

impl BakaTally {
    /// Start a tally over the four counters, in retail row order (the three
    /// score rows first, the coin prize last).
    pub fn new(counters: [i32; TALLY_COUNTERS]) -> Self {
        Self {
            counters: counters.map(|c| c.max(0)),
            fade: [0; TALLY_COUNTERS],
            total: 0,
            gold_drained: 0,
            gold_pending: 0,
            fast_forward: false,
            cues: Vec::new(),
            seats: legaia_minigame_formats::baka_opponents::BakaSeats::default().tally,
        }
    }

    /// Advance the tally one frame. `frame_step` is the global frame-rate
    /// step; `face_button` is this frame's edge-triggered face-button mask
    /// test (`_DAT_8007b874 & 0xf0`), which latches the fast-forward.
    pub fn tick(&mut self, frame_step: i32, face_button: bool) {
        if face_button {
            self.fast_forward = true;
        }
        for i in 0..TALLY_COUNTERS {
            // A row's fade advances while the row just above it is empty,
            // whatever the rows further up hold: each section tests only its
            // neighbour (`0x801D26C4`, `0x801D274C`, `0x801D2800`). So a zero
            // score row lets the row below it fade in while the first row is
            // still counting, and that row then drains the frame its turn
            // comes, with no fade-in wait of its own.
            if i == 0 || self.counters[i - 1] == 0 {
                self.fade[i] += frame_step;
            }
            // A row drains only once every row above it has emptied, and
            // after its fade has passed the gate.
            if self.counters[..i].iter().any(|&c| c != 0)
                || self.counters[i] == 0
                || self.fade[i] < TALLY_FADE_GATE
            {
                continue;
            }
            let step =
                tally_drain_step(self.counters[i], self.fast_forward).clamp(1, self.counters[i]);
            self.cues.push(BAKA_CUE_CURSOR);
            self.counters[i] -= step;
            if i == TALLY_GOLD_COUNTER {
                self.gold_drained += step;
                self.gold_pending += step;
            } else {
                self.total += step;
            }
        }
        // A fade past the gate is held at full (`0x801D28C0..0x801D292C`), so
        // the row draws at `0x10 * 10` and drains on every later frame.
        for f in &mut self.fade {
            if *f > TALLY_FADE_GATE - 1 {
                *f = TALLY_FADE_GATE - 1;
            }
        }
    }

    /// One frame of the tally screen: the six rows as widget cells, then the
    /// drain. `coins` is the running coin count the last row shows.
    ///
    /// The bonus and coin rows draw ahead of the step, the total score after
    /// it, so the total leads the row feeding it by a frame. Each row draws
    /// at ten times its fade.
    ///
    /// PORT: FUN_801d239c (`0x801D23DC..0x801D2660`, `0x801D2924..0x801D29B4`)
    pub fn tick_drawn(
        &mut self,
        frame_step: i32,
        face_button: bool,
        coins: i32,
    ) -> Vec<crate::baka_cabinet::SheetCell> {
        use crate::baka_cabinet::{SheetCell, number_field};
        const VALUE_X: i32 = 0xA6;
        let [round, combo, vital, coin] = self.fade.map(|f| f * 10);
        let x = self.seats;
        let mut out = vec![
            SheetCell::at(0x15, x[0], 0x38, round),
            SheetCell::at(0x17, x[1], 0x4C, combo),
            SheetCell::at(0x18, x[2], 0x60, vital),
            SheetCell::at(0x1E, x[3], 0x88, coin),
            SheetCell::at(0x1F, x[4], 0x88, coin),
            SheetCell::at(0x20, x[5], 0x9C, coin),
            SheetCell::at(0x1F, x[6], 0x9C, coin),
            SheetCell::at(0x16, 0x90, 0x38, round),
            SheetCell::at(0x16, 0x90, 0x4C, combo),
            SheetCell::at(0x16, 0x90, 0x60, vital),
        ];
        let c = self.counters;
        out.extend(number_field(VALUE_X, 0x38, c[0], round, 0));
        out.extend(number_field(VALUE_X, 0x4C, c[1], combo, 0));
        out.extend(number_field(VALUE_X, 0x60, c[2], vital, 0));
        out.extend(number_field(VALUE_X, 0x88, c[3], coin, 1));
        out.extend(number_field(VALUE_X, 0x9C, coins, coin, 1));
        self.tick(frame_step, face_button);
        let total = self.fade[0] * 10;
        out.push(SheetCell::at(0x21, 0x90, 0x74, total));
        out.push(SheetCell::at(0x1B, 0x5D, 0x74, total));
        out.extend(number_field(VALUE_X, 0x74, self.total, total, 0));
        out
    }

    /// Carry the running total on from the visit's earlier matches: the store
    /// `DAT_801DBEE4` only clears at the fighter select (`0x801CF8F0`).
    pub fn with_total(mut self, total: i32) -> Self {
        self.total = total;
        self
    }

    /// Draw the labels at this disc's seats.
    pub fn with_seats(mut self, seats: [i32; 7]) -> Self {
        self.seats = seats;
        self
    }

    /// `true` once every counter has emptied.
    pub fn done(&self) -> bool {
        self.counters.iter().all(|&c| c == 0)
    }

    /// The counters still to drain.
    pub fn counters(&self) -> [i32; TALLY_COUNTERS] {
        self.counters
    }

    /// Each row's fade counter, in counter order (`DAT_801DBEF4` /
    /// `DAT_801DBEEC` / `DAT_801DBEF0` / `DAT_801DBEFC`): the brightness the
    /// screen draws the row at is ten times it.
    pub fn fades(&self) -> [i32; TALLY_COUNTERS] {
        self.fade
    }

    /// The on-screen score total accumulated so far (`DAT_801dbee4`).
    pub fn total(&self) -> i32 {
        self.total
    }

    /// Coins moved out of the prize counter so far.
    pub fn gold_drained(&self) -> i32 {
        self.gold_drained
    }

    /// Coins the prize counter has not paid out yet.
    pub fn gold_remaining(&self) -> i32 {
        self.counters[TALLY_GOLD_COUNTER]
    }

    /// Take the coins drained since the last call, for the host to add to
    /// party gold (retail adds each step straight into `_DAT_80084440`).
    pub fn take_gold(&mut self) -> i32 {
        std::mem::take(&mut self.gold_pending)
    }

    /// Drain the tick blips queued since the last call.
    pub fn take_cues(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.cues)
    }
}

//! The whole per-frame cabinet step every host runs, on the packed retail edge word.

use super::*;

/// What one [`SlotMachine::frame`] did that the host owns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotFrameOutcome {
    /// An ordinary frame.
    Stepped,
    /// The cash-out flow committed this frame (state `100`'s tail): the host
    /// banks the balance and leaves the machine.
    CashedOut,
    /// The machine had already committed its cash-out before this frame:
    /// the host restores whatever the cabinet interrupted.
    Committed,
}

impl SlotMachine {
    /// One frame of the cabinet on this frame's **packed retail edge word**
    /// ([`packed_edges`]) - the whole per-frame step every host runs, so the
    /// play hosts' world tick and the standalone minigames page cannot answer
    /// the same press differently.
    ///
    /// Order is retail's: the reels tick, then the cash-out flow (submenu,
    /// rules pages, the not-enough-coins prompt, the leave fade) takes the
    /// edge when it owns the frame, otherwise any face-button edge latches the
    /// spin-up rarity and the phase reads its own button - Square, Cross or
    /// Circle spins at idle, Square / Cross / Circle stop reels 0 / 1 / 2 while they are
    /// stoppable. Retail's state 4 reads no pad: it counts the win in by
    /// itself and drops back to idle once its caption has held. With the
    /// port's quick collect on ([`Self::set_quick_collect`], the default),
    /// Cross on a resolved spin finishes its timed tally at once
    /// ([`Self::collect`]).
    // PORT: FUN_801cf0d8 (the per-frame state dispatch: state 1 spin, state 3
    //       stops, state 4 the timed tally)
    pub fn frame(&mut self, packed: u32) -> SlotFrameOutcome {
        // The routine opens on a `rand()` it throws away (`jal 0x80056798` at
        // `0x801CF100`), so the feature roll's draws depend on the frame the
        // bet went down.
        self.rand.next_u15();
        // ... and composes the marquee next (`jal 0x801cfff0`, `0x801CF114`),
        // off what the frame before left.
        self.marquee_at_open = Some((self.marquee(), self.anticipation));
        let phase = self.phase();
        let opened = (self.menu_state, self.entry_fade);
        let out = self.frame_arms(packed, phase);
        self.frame_drawn = Some(self.drawn_by_arm(phase, opened));
        out
    }

    /// The frame's state arm, for the state `phase` it opened in.
    fn frame_arms(&mut self, packed: u32, phase: SlotPhase) -> SlotFrameOutcome {
        use legaia_engine_system::pad::{PACK_CIRCLE, PACK_CROSS, PACK_SQUARE, PACK_TRIANGLE};
        let on = |m: u16| packed & u32::from(m) != 0;
        // State 3 takes the frame's stops ahead of its integrator
        // (`FUN_801D2114` at `0x801CF74C..0x801CF7DC`, then `jal 0x801D0554`),
        // so a Stop press plans from the row the reel stood on and the roll-in
        // turns it the same frame.
        // REF: FUN_801d2114 (the press, ported as `press_stop`)
        if phase == SlotPhase::Stopping {
            for (reel, m) in [PACK_SQUARE, PACK_CROSS, PACK_CIRCLE]
                .into_iter()
                .enumerate()
            {
                if on(m) {
                    self.press_stop(reel);
                }
            }
        }
        self.tick();
        // One state arm a frame: the frame state 4 drops back to idle reads no
        // pad, so the submenu edge and the coin gate wait for the next.
        let own_arm = !matches!(
            phase,
            SlotPhase::Spinning | SlotPhase::Stopping | SlotPhase::Payout
        );
        if own_arm && self.cash_out_input(packed) {
            return if self.phase() == SlotPhase::CashedOut {
                SlotFrameOutcome::CashedOut
            } else {
                SlotFrameOutcome::Stepped
            };
        }
        self.latch_spin_up(
            on(PACK_TRIANGLE) || on(PACK_CIRCLE) || on(PACK_CROSS) || on(PACK_SQUARE),
        );
        match phase {
            SlotPhase::Idle => {
                // `andi v0,v1,0xe0` at `0x801CF450`: Square, Cross or Circle.
                if on(PACK_SQUARE) || on(PACK_CROSS) || on(PACK_CIRCLE) {
                    self.spin();
                }
            }
            // Retail's state 4 reads no pad (`0x801CF888..0x801CF940`): the
            // tally counts itself in and the caption holds its `0x79` frames
            // whatever is pressed. The press that banks the rest at once is
            // the port's ([`Self::set_quick_collect`]).
            SlotPhase::Payout => {
                if self.quick_collect && on(PACK_CROSS) {
                    self.collect();
                }
            }
            SlotPhase::CashedOut => return SlotFrameOutcome::Committed,
            SlotPhase::Stopping
            | SlotPhase::Spinning
            | SlotPhase::Menu
            | SlotPhase::NoCoins
            | SlotPhase::Leaving => {}
        }
        SlotFrameOutcome::Stepped
    }
}

/// The literal LCG seed the slot overlay's init writes to `DAT_801d3c80` -
/// the seed every host racks a cabinet with, so the same presses land the
/// same reels on the play hosts and the standalone minigames page.
pub const SLOT_RNG_SEED: u32 = 0x6C0A_2AF0;

/// The packed retail edge word for this frame off the engine's raw pad words
/// (`InputState::pad` / `pad_prev`, [`legaia_engine_system::pad::PadButton`] layout).
pub fn packed_edges(pad: u16, pad_prev: u16) -> u32 {
    u32::from(legaia_engine_system::pad::retail_packed(pad & !pad_prev))
}

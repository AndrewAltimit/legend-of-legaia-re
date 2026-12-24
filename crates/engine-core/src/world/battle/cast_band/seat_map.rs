//! The seat array the slot-B cast-module kernels walk, laid out the way
//! retail lays it out.
//!
//! Retail's battle loader seats party member `i` at pool slot `i` and monster
//! `k` at `3 + k` whatever the party size (`FUN_800513F0`, the monster loop's
//! `addiu s0,s2,0x3` at `0x8005185C`); a party of one or two leaves the
//! unused party slots as zeroed actor structs (`+0x14C` HP `0`, `+0x16E`
//! flags `0`, prim word `+0x04` `0` in the Tetsu tutorial's solo capture).
//! Every kernel in `legaia_engine_cast::cast_module_ticks` / `cast_arm_ticks` /
//! `cast_seru_ticks_*` is ported against that pool: its row sweeps run over
//! seats `3..7`, its "`+0x1DD < 3` is the party" tests and its `3 + ctx[+1]`
//! arithmetic all assume the fixed base.
//!
//! The engine compacts its monster row to `party_count + k`. So at the
//! [`World::run_cast_module_code`] seam the engine's actor table is lifted
//! into a retail-shaped row - party in `0..party_count`, zeroed empty seats
//! up to `3`, the engine's monster row from `3` on - and the kernels' writes,
//! hit seats and target codes are mapped back. For a party of three the map
//! is the identity, so a full party runs exactly as it did before the seam.

use super::*;
use legaia_engine_battle_loop::cast_seat_map::*;

impl World {
    /// This battle's [`CastSeatMap`].
    pub(in crate::world) fn cast_seat_map(&self) -> CastSeatMap {
        CastSeatMap::new(self.party.party_count, self.actors.len())
    }

    /// [`World::cast_actor_state`] with its `+0x1DD` target code in retail's
    /// seat space - the view a kernel reads.
    pub(in crate::world) fn cast_view(
        &self,
        slot: u8,
    ) -> legaia_engine_cast::cast_module_ticks::CastActorState {
        let map = self.cast_seat_map();
        let mut st = self.cast_actor_state(slot);
        st.target_code = map.target_to_retail(st.target_code);
        st
    }

    /// Write a kernel's view back onto engine slot `slot`, mapping its target
    /// code into the engine's space. A code the kernel left as it was keeps
    /// the engine's own value, so a code with no exact inverse round-trips.
    pub(in crate::world) fn write_cast_view(
        &mut self,
        slot: u8,
        st: &legaia_engine_cast::cast_module_ticks::CastActorState,
    ) {
        let map = self.cast_seat_map();
        let live = self
            .actors
            .get(slot as usize)
            .map_or(0, |a| a.battle.active_target);
        let mut st = *st;
        st.target_code = if st.target_code == map.target_to_retail(live) {
            live
        } else {
            map.target_to_engine(st.target_code)
        };
        self.write_cast_actor_state(slot, &st);
    }

    /// The whole actor table as a retail-shaped seat row: an empty party seat
    /// is the zeroed struct retail leaves there.
    pub(in crate::world) fn cast_seat_row(
        &self,
    ) -> Vec<legaia_engine_cast::cast_module_ticks::CastActorState> {
        let map = self.cast_seat_map();
        (0..map.retail_len())
            .map(|r| {
                map.engine(r as u8)
                    .map_or_else(Default::default, |e| self.cast_view(e))
            })
            .collect()
    }

    /// While no creature is seated, stand the summon seat `seats[r_seat]` on
    /// the words the installer `FUN_801F19EC` will leave (`+0x04 = -1` at
    /// `0x801F1D5C`, `+0x21C = 0` at `0x801F1E7C`). The slot's own bytes are
    /// whatever its last tenant left, and a tick handed those reads back as
    /// if its arm had stored them: PROT 0913's creature then eased up from
    /// black, where retail's eases down from white.
    pub(in crate::world) fn stand_unseated_creature(
        &self,
        seats: &mut [legaia_engine_cast::cast_module_ticks::CastActorState],
        r_seat: usize,
    ) {
        if self.casting.summon_actor_slot.is_none()
            && let Some(s) = seats.get_mut(r_seat)
        {
            s.present_04 = u32::MAX;
            s.render_flag = 0;
        }
    }

    /// Write a [`Self::cast_seat_row`] back; the empty seats' writes are
    /// dropped (retail's land in a struct nothing reads).
    pub(in crate::world) fn write_cast_seat_row(
        &mut self,
        seats: &[legaia_engine_cast::cast_module_ticks::CastActorState],
    ) {
        let map = self.cast_seat_map();
        for (r, st) in seats.iter().enumerate() {
            if let Some(e) = map.engine(r as u8) {
                self.write_cast_view(e, st);
            }
        }
    }

    /// [`Self::write_cast_seat_row`] of only what a tick changed in each
    /// seat against `orig` (the row it was handed), folded onto the seat's
    /// live state: what ran on the live seat during the tick (a wrapper
    /// roll's spirit fill and status strip) stays.
    pub(in crate::world) fn fold_cast_seat_row(
        &mut self,
        orig: &[legaia_engine_cast::cast_module_ticks::CastActorState],
        seats: &[legaia_engine_cast::cast_module_ticks::CastActorState],
    ) {
        let map = self.cast_seat_map();
        for (r, (o, st)) in orig.iter().zip(seats).enumerate() {
            if let Some(e) = map.engine(r as u8) {
                let mut live = self.cast_view(e);
                live.fold_writes(o, st);
                self.write_cast_view(e, &live);
            }
        }
    }

    /// [`Self::cast_seat_row`] for the extra record fields
    /// ([`World::cast_arm_ext_state`]).
    pub(in crate::world) fn cast_arm_ext_row(
        &self,
    ) -> Vec<legaia_engine_cast::cast_arm_ticks::CastArmExtState> {
        let map = self.cast_seat_map();
        (0..map.retail_len())
            .map(|r| {
                map.engine(r as u8)
                    .map_or_else(Default::default, |e| self.cast_arm_ext_state(e))
            })
            .collect()
    }

    /// [`Self::write_cast_seat_row`] for the extra record fields.
    pub(in crate::world) fn write_cast_arm_ext_row(
        &mut self,
        exts: &[legaia_engine_cast::cast_arm_ticks::CastArmExtState],
    ) {
        let map = self.cast_seat_map();
        for (r, st) in exts.iter().enumerate() {
            if let Some(e) = map.engine(r as u8) {
                self.write_cast_arm_ext_state(e, st);
            }
        }
    }

    /// A kernel's hit list, its seats mapped back to engine slots (a hit on
    /// an empty party seat is dropped).
    pub(in crate::world) fn cast_hits_to_engine(
        &self,
        hits: impl IntoIterator<Item = legaia_engine_cast::cast_module_ticks::AoeHit>,
    ) -> Vec<legaia_engine_cast::cast_module_ticks::AoeHit> {
        let map = self.cast_seat_map();
        hits.into_iter()
            .filter_map(|h| {
                map.engine(h.seat)
                    .map(|seat| legaia_engine_cast::cast_module_ticks::AoeHit { seat, ..h })
            })
            .collect()
    }
}

#[cfg(feature = "test-drivers")]
impl World {
    /// [`Self::cast_view`], for the differentials that hold a world's seats
    /// beside a module image's actor records.
    pub fn drive_cast_view(
        &self,
        slot: u8,
    ) -> legaia_engine_cast::cast_module_ticks::CastActorState {
        self.cast_view(slot)
    }

    /// [`Self::write_cast_view`], the same differentials' seating of a view.
    pub fn drive_write_cast_view(
        &mut self,
        slot: u8,
        v: &legaia_engine_cast::cast_module_ticks::CastActorState,
    ) {
        self.write_cast_view(slot, v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tick handed the seat row before its creature is seated reads the
    /// installer's words there, not the last tenant's, and an occupied seat
    /// keeps its own.
    #[test]
    fn an_unseated_creature_reads_the_installers_words() {
        let mut w = World::default();
        let stale = legaia_engine_cast::cast_module_ticks::CastActorState {
            present_04: 0,
            render_flag: 0xFF,
            ..Default::default()
        };
        let mut row = vec![stale; 8];
        w.stand_unseated_creature(&mut row, 7);
        assert_eq!((row[7].present_04, row[7].render_flag), (u32::MAX, 0));
        assert_eq!((row[3].present_04, row[3].render_flag), (0, 0xFF));
        w.casting.summon_actor_slot = Some(7);
        row[7] = stale;
        w.stand_unseated_creature(&mut row, 7);
        assert_eq!((row[7].present_04, row[7].render_flag), (0, 0xFF));
    }
}

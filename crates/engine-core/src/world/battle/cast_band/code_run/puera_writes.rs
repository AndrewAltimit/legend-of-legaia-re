//! The seat and part writes PROT 0922 (Puera)'s arms make that its tick
//! body's port (`cast_module_ticks::puera_tick`) does not carry, and its
//! stager as its parts reach it. `s1` is the creature `actor_table[7]`.

use super::*;

/// The neutral tint word an arm shows a seat with (`lui 0x2008; ori 0x200`).
const SHOWN_TINT: u32 = 0x2008_0200;
/// `+0x21C = 0xFF`: the seat is hidden.
const HIDDEN: u8 = 0xFF;

impl World {
    /// Apply PROT 0922's arm `phase` writes for one pass of its director;
    /// `passed` is whether the arm's gate let it through, `before` the
    /// countdown the pass opened on.
    ///
    /// | arm | writes |
    /// |---|---|
    /// | 0 (`0x801F6AE0..0x801F6C1C`, pass) | each live monster: pose saved, moved to half its alternate-family seat less `0x1F4` on `z`, facing `0x800` |
    /// | 11 (every pass while counting; pass `0x801F7378..0x801F737C`) | the creature sinks `2 * scalar` a tick, the leaving tick its pass's owed ticks too (`0x801F7330..0x801F734C`); on the pass its tint arm `+0x21C` goes to `9`, the yellow ease |
    /// | 12 (every pass; pass `0x801F7524..0x801F75A0`) | the creature sinks `2 * scalar` a tick (`0x801F74A0..0x801F74B0`); on the pass it is hidden and each live monster shown |
    /// | 18 (`0x801F7FE0..0x801F8020`, pass) | the creature at `(0, -0x1100, -0x1100)`, shown (its next clip is the director's) |
    /// | 19 (`0x801F80D0..0x801F8190`, every pass) | arm 18's ring widens and comes on ([`Self::widen_puera_ring`]) |
    /// | 19 (`0x801F81C8..0x801F8210`, while counting; pass `0x801F82B4..0x801F82C0`) | with `w = (scalar << 6) - countdown` off the pass's drained word, unclamped, the creature at `y = 17 w / 2 - 0x1100`, `z = 13 w - 0x1100`; on the pass it is hidden and arm 18's ring re-seated as the crystals ([`Self::seat_puera_crystals`]) |
    /// | 20 (every pass, `0x801F85F8..0x801F8690`) | the crystals fall ([`Self::fall_puera_crystals`]) |
    /// | 23 (while counting, `0x801F8A98..0x801F8D10`) | arm 13's structure breaks up ([`Self::break_puera_structure`]) |
    /// | 24 (`0x801F9014..0x801F90A0`, pass) | each live monster back on its saved pose |
    ///
    /// plus the part halts of [`legaia_engine_cast::cast_module_camera::puera_arm_kills`]
    /// on each pass.
    ///
    /// PORT: overlay_summon_puera_0922_801f6a3c (PROT 0922; the monster, creature and part-halt writes of arms 0, 5, 11 (sink, yellow tint), 12, 18, 19, 22 and 24, the ring's widening and crystal re-seat of arm 19, the fall of arm 20 and the break-up of arm 23)
    pub(in crate::world) fn apply_puera_writes(
        &mut self,
        phase: u8,
        passed: bool,
        before: i32,
        monster_count: u8,
    ) {
        let s = legaia_engine_cast::cast_module_camera::SPEED_SCALAR;
        let monsters = usize::from(monster_count);
        let map = self.cast_seat_map();
        let monster_slots: Vec<(usize, usize)> = (0..monsters)
            .filter_map(|i| map.engine(3 + i as u8).map(|e| (i, usize::from(e))))
            .filter(|&(_, e)| self.actors.get(e).is_some_and(|a| a.battle.hp != 0))
            .collect();
        let creature = self.casting.summon_actor_slot;
        // A tick that hands over makes the moves of its pass's owed ticks
        // too (`World::module_pass`): retail's pass moves by the whole step.
        let ticks = 1 + if passed {
            i32::from(self.casting.module_cam.countdown.1)
        } else {
            0
        };
        if let Some(a) = creature.and_then(|c| self.actors.get_mut(usize::from(c))) {
            match phase {
                // Arm 11 sinks by the pass's whole `2 * scalar * delta`
                // ahead of its gate (`0x801F7330..0x801F734C`), so the tick
                // that leaves sinks its owed ticks too.
                11 if before > 0 => {
                    a.move_state.world_y =
                        a.move_state.world_y.wrapping_sub((2 * s * ticks) as i16);
                }
                12 => {
                    a.move_state.world_y = a.move_state.world_y.wrapping_sub((2 * s * ticks) as i16)
                }
                // Arm 19 places the creature off the word its pass has
                // drained by the whole `scalar * delta`, unclamped
                // (`subu a1,a1,t4` / `subu v1,v1,a1` at `0x801F81C4`): a pass
                // that overshoots zero carries the creature past the end.
                19 if before > 0 => {
                    let w = (s << 6) - (before - s * ticks);
                    a.move_state.world_y = (17 * w / 2 - 0x1100) as i16;
                    a.move_state.world_z = (13 * w - 0x1100) as i16;
                }
                _ => {}
            }
        }
        // Arm 19 widens arm 18's ring ahead of its gate, once a pass.
        if phase == 19 && self.module_tick_opens_pass() {
            self.widen_puera_ring();
        }
        // Arm 20's fall runs ahead of its gate, on every pass.
        if phase == 20 {
            self.fall_puera_crystals();
        }
        // Arm 23 drains its whole pass first and steps each part once off the
        // word that leaves (`0x801F8A98..0x801F8D10`).
        if phase == 23 && before > 0 && self.module_tick_opens_pass() {
            self.break_puera_structure(before);
        }
        if !passed {
            return;
        }
        let kills = legaia_engine_cast::cast_module_camera::puera_arm_kills(phase);
        if !kills.is_empty()
            && let Some(scene) = self.casting.active_summon.as_mut()
        {
            for part in &mut scene.parts {
                if part.tag.is_some_and(|t| kills.contains(&t)) {
                    part.finished = true;
                }
            }
        }
        match phase {
            // The creature glows as it goes under: the tint SM's yellow arm
            // (`li v0,9; sb v0,0x21c(s1)`).
            11 => {
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(usize::from(c))) {
                    a.battle.render_flag = legaia_engine_battle_vm::battle_formulas::STATE_YELLOW;
                }
            }
            0 => {
                self.casting.module_saved_poses.clear();
                for &(i, e) in &monster_slots {
                    let seat =
                        legaia_engine_battle::battle_seats::monster_seat(monsters as u8, i, true);
                    let Some(a) = self.actors.get_mut(e) else {
                        continue;
                    };
                    self.casting.module_saved_poses.push((
                        e,
                        [
                            a.move_state.world_x,
                            a.move_state.world_y,
                            a.move_state.world_z,
                        ],
                        a.battle.facing_angle,
                    ));
                    a.move_state.world_x = seat.x / 2;
                    a.move_state.world_z = seat.z / 2 - 0x1F4;
                    a.battle.facing_angle = 0x800;
                }
            }
            12 => {
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(usize::from(c))) {
                    a.battle.render_color = 0;
                    a.battle.render_flag = HIDDEN;
                }
                for &(_, e) in &monster_slots {
                    if let Some(a) = self.actors.get_mut(e) {
                        a.battle.render_color = SHOWN_TINT;
                        a.battle.render_flag = 0;
                    }
                }
            }
            18 => {
                if let Some(slot) = creature {
                    let mut v = self.cast_view(slot);
                    v.render_flag = 0;
                    v.present_04 = 0;
                    // The clip step beside these (`+0x1DA` / `+0x1DC` both
                    // `+1`, `0x801F7FFC..0x801F8020`) is the director's
                    // (`puera_direct`'s `creature_stage`): stepped here as
                    // well, the creature skipped a clip.
                    self.write_cast_view(slot, &v);
                    if let Some(a) = self.actors.get_mut(usize::from(slot)) {
                        a.move_state.world_x = 0;
                        a.move_state.world_y = -0x1100;
                        a.move_state.world_z = -0x1100;
                    }
                }
            }
            19 => {
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(usize::from(c))) {
                    a.battle.render_color = 0;
                    a.battle.render_flag = HIDDEN;
                }
                self.seat_puera_crystals();
            }
            24 => {
                for &(slot, pos, facing) in &self.casting.module_saved_poses {
                    if !monster_slots.iter().any(|&(_, e)| e == slot) {
                        continue;
                    }
                    if let Some(a) = self.actors.get_mut(slot) {
                        [
                            a.move_state.world_x,
                            a.move_state.world_y,
                            a.move_state.world_z,
                        ] = pos;
                        a.battle.facing_angle = facing;
                    }
                }
            }
            _ => {}
        }
    }

    /// PROT 0922 arm 19, every pass: ring part `i` goes out along its own
    /// spoke `h = i * 0xB2` by `(sin h / 64, cos h / 64)`, a step the frame
    /// delta does not scale, and down and nearer by `2 * scalar * delta`
    /// each (`0x801F80EC..0x801F8190`).
    fn widen_puera_ring(&mut self) {
        use legaia_engine_cast::cast_module_camera as cam;
        let step = i32::from(self.module_frame_step()).max(1);
        let on = (2 * cam::SPEED_SCALAR * step) as i16;
        for (i, part) in self.casting.puera_ring_parts().enumerate() {
            let out = cam::puera_ring_out(i as u16);
            let st = &mut part.state;
            st.world_x = st.world_x.wrapping_add(out[0]);
            st.world_y = st.world_y.wrapping_add(out[1]).wrapping_add(on);
            st.world_y_mirror = st.world_y;
            st.world_z = st.world_z.wrapping_add(on);
        }
    }

    /// PROT 0922 arm 19's pass: arm 18's ring re-seated as the crystals,
    /// each on its ring point at its dealt height and turned by its draws
    /// ([`legaia_engine_cast::cast_module_camera::puera_crystal_seats`], off
    /// the world `rand()` stream).
    fn seat_puera_crystals(&mut self) {
        let seats =
            legaia_engine_cast::cast_module_camera::puera_crystal_seats(|| self.next_rand());
        self.casting.module_puera_deal =
            legaia_engine_cast::cast_module_camera::puera_deal_of(&seats);
        for (part, seat) in self.casting.puera_ring_parts().zip(seats.iter()) {
            let st = &mut part.state;
            [st.world_x, st.world_y, st.world_z] = seat.pos;
            st.world_y_mirror = seat.pos[1];
            [st.render_24, st.render_26, st.render_28] = seat.rot;
        }
    }

    /// One pass of PROT 0922's arm 23, which breaks up the structure arm 13
    /// stood: the body's four parts shatter, then the rim's twelve, and each
    /// rim part falls away off arm 19's deal. `before` is the module word the
    /// pass opened on.
    fn break_puera_structure(&mut self, before: i32) {
        use legaia_engine_cast::cast_module_camera as cam;
        let step = i32::from(self.module_frame_step()).max(1);
        let w = before - step * cam::SPEED_SCALAR;
        let deal = self.casting.module_puera_deal;
        let Some(scene) = self.casting.active_summon.as_mut() else {
            return;
        };
        let mut live = |tags: &[u32], f: &mut dyn FnMut(usize, &mut _)| {
            let parts = scene.parts.iter_mut();
            parts
                .filter(|p| !p.finished && p.tag.is_some_and(|t| tags.contains(&t)))
                .enumerate()
                .for_each(|(i, p)| f(i, &mut p.state));
        };
        live(
            &cam::PUERA_BODY_RECORDS,
            &mut |_, st: &mut legaia_engine_vm::move_vm::ActorState| {
                st.field_7a = st.field_7a.wrapping_add(cam::puera_body_shatter(w, step));
            },
        );
        live(&cam::PUERA_RIM_RECORDS, &mut |i, st| {
            if i >= 12 {
                return;
            }
            let d = cam::puera_rim_step(i, w, step, &deal);
            st.field_7a = st.field_7a.wrapping_add(d.shatter);
            let away = |v: i16| v.wrapping_add(if v > 0 { d.out } else { -d.out });
            st.world_x = away(st.world_x);
            st.world_z = away(st.world_z);
            st.world_y = st.world_y.wrapping_add(d.down);
            st.world_y_mirror = st.world_y;
            st.render_24 = st.render_24.wrapping_add(d.pitch);
        });
    }

    /// PROT 0922 arm 20, every pass: each crystal drops `(step * scalar) <<
    /// 7` until it lands at `-0x100`; a landing raises the pad's rumble
    /// (`FF / FF`, rates `0x10`, `0x801F8658..0x801F8680`) behind the Battles
    /// vibration row.
    fn fall_puera_crystals(&mut self) {
        let drop = legaia_engine_cast::cast_module_camera::SPEED_SCALAR << 7;
        let mut landed = false;
        for part in self.casting.puera_ring_parts() {
            let st = &mut part.state;
            let (y, hit) =
                legaia_engine_cast::cast_module_camera::puera_crystal_fall(st.world_y, drop);
            st.world_y = y;
            st.world_y_mirror = y;
            landed |= hit;
        }
        if landed && !self.battle_vibration_off() {
            self.rumble
                .battle_write(legaia_engine_system::rumble::BattleRumbleWrite::even(
                    0xFF, 0x10,
                ));
        }
    }
}

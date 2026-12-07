//! The live inputs the player-Seru camera directors read beside the seats:
//! the yaw global, the cast's target group as `FUN_801DCEAC` measures it, and
//! the module words a ported tick body owns.

use super::*;

impl World {
    /// Fill the director inputs of `st` that the seats do not carry
    /// ([`legaia_engine_cast::cast_module_camera::ModuleCamState::live_yaw`],
    /// `target_aim`, `module_words`) for module `entry` cast by `caster`.
    ///
    /// REF: FUN_801DCEAC
    pub(in crate::world::battle::cast_band) fn feed_seru_cam(
        &self,
        entry: u32,
        caster: u8,
        st: &mut legaia_engine_cast::cast_module_camera::ModuleCamState,
    ) {
        use legaia_engine_battle_vm::battle_target_group::{
            GroupSlot, MIN_GROUP_EXTENT, RENDER_FLAG_HIDDEN, target_group_aim,
        };
        if entry == 929
            && matches!(self.casting.module_phase, 1 | 2)
            && self.module_tick_opens_pass()
        {
            st.land_mule_cut();
        }
        st.live_yaw = self
            .battle
            .camera
            .as_ref()
            .map(|c| (c.pose().yaw.rem_euclid(4096.0) as i32 & 0xFFF) as u16);
        st.live_focus = self
            .battle
            .camera
            .as_ref()
            .map(|c| c.pose().focus.map(|v| v as i32));
        st.live_pitch_tr = self.battle.camera.as_ref().map(|c| {
            let p = c.pose();
            (p.pitch as i32, p.tr.map(|v| v as i32))
        });
        let code = self
            .actors
            .get(usize::from(caster))
            .map_or(0, |a| a.battle.active_target);
        st.target_code = Some(code);
        st.target_aim = if code < 8 {
            self.actors.get(usize::from(code)).map(|t| {
                legaia_engine_battle_vm::battle_target_group::GroupAim {
                    centroid_x: t.move_state.world_x.wrapping_neg(),
                    centroid_z: t.move_state.world_z.wrapping_neg(),
                    extent: MIN_GROUP_EXTENT,
                }
            })
        } else {
            // `FUN_801DCEAC` walks retail numbering (party `0..3`, monsters
            // `3..7`); the engine seats monsters straight after the party.
            let seats = self.battle_seat_map();
            // PROT 0920's arm 8 shows every living monster of seats `3..7`
            // (`0x801F752C..0x801F755C`) before its `FUN_801DCEAC` call
            // (`0x801F7578`), so the aim counts the row the band hid.
            let row_shown_first = entry == 920 && self.casting.module_phase == 8;
            let mut slots = [GroupSlot {
                live: false,
                x: 0,
                z: 0,
            }; 8];
            for (retail, out) in slots.iter_mut().enumerate() {
                let Some(engine) = seats.engine(retail as u8) else {
                    continue;
                };
                let Some(t) = self.actors.get(usize::from(engine)) else {
                    continue;
                };
                let live = seats.is_party(engine)
                    || (t.battle_monster_id.is_some()
                        && (t.battle.render_flag != RENDER_FLAG_HIDDEN
                            || (row_shown_first && t.battle.hp != 0)));
                *out = GroupSlot {
                    live,
                    x: t.move_state.world_x,
                    z: t.move_state.world_z,
                };
            }
            target_group_aim(code, &slots)
        };
        // The first monster seat's HP: PROT 0928's arm 3 lifts only the living
        // row and frames on that seat's height.
        st.lead_monster_down = self
            .battle_seat_map()
            .engine(3)
            .and_then(|e| self.actors.get(usize::from(e)))
            .is_none_or(|a| a.battle.hp == 0);
        // PROT 0910's settle arm makes its four slash calls ahead of the
        // sway (`jal 0x801F81DC` at `0x801F7A08`, then the hit count read at
        // `0x801F7B04`), so its yaw adds the count this pass's slashes leave.
        // The director runs ahead of the body here; read the words it left
        // the pass before and the landed slash's sway re-armed a pass late,
        // `+116` units of yaw where retail's turned `-228` on Gobu Gobu.
        if entry == 910 {
            use legaia_engine_cast::seru_magic_ticks as seru;
            let mut s = self.casting.module_swordie;
            if self.casting.module_phase == seru::SWORDIE_SETTLE_PHASE {
                let clock = seru::SwordieClock {
                    rate: 1,
                    speed: legaia_engine_battle_vm::battle_anim_rate::RATE_NORMAL,
                };
                let mut victim = legaia_engine_cast::cast_module_ticks::CastActorState::default();
                for slash in 0..seru::SWORDIE_SLASHES {
                    let _ = seru::swordie_slash_step(&mut s, slash, &mut victim, clock, || 0);
                }
            }
            st.module_words = [s.hits as i32, s.progress[3] as i32];
        }
        // PROT 0913's module countdown `0x801F9124` as the body last left it:
        // arm `0x10`'s yaw add reads the word its pass climbs to.
        if entry == 913 {
            st.module_words = [self.casting.module_settle_countdown, 0];
        }
        // PROT 0934's spray loop leaves its third record's point on the stack
        // (`sp+0x30` / `sp+0x32`), which arm `0x15`'s exit cut aims at. The
        // pass's six draws stand reversed (`World::draw_ozma_spray`): the
        // third point's x is the fifth draw, its y the sixth.
        if entry == 934
            && let [y, x, ..] = self.casting.module_ozma_spray[..]
            && self.casting.module_ozma_spray.len() == 6
        {
            st.ozma_spray_point = Some((x, y));
        }
    }
}

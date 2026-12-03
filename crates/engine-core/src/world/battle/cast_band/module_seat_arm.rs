//! What each slot-B module's **seat arm** stores on its creature right after
//! the seat installer `FUN_801F19EC` returns, on the same pass.
//!
//! The installer stands the creature on the caster, wearing the caster's
//! facing, at animation rate `2` ([`World::seat_summon_actor`]). Most summon
//! modules then overwrite that seat with literals of their own: a ground
//! pair on the battle's own axes, a facing, a height and often a rate. Each
//! row below is read off the instructions between the module's
//! `jal 0x801F19EC` and the arm's exit; modules whose seat arm computes the
//! seat from a heading (PROT 0903, 0904, 0905, 0907, 0908, 0910, 0916) keep
//! it in their directors, which the seat adopts through `module_cam.creature`.

use super::*;
use legaia_engine_battle_loop::module_seat_arm::*;

use SeatCoord::{Keep, Lit, SeatPlus, VictimPlus};

impl World {
    /// Apply PROT `prot_entry`'s seat-arm stores to the creature at `slot`.
    pub(in crate::world) fn apply_seat_arm_write(&mut self, prot_entry: u32, slot: usize) {
        let Some(w) = seat_arm_write(prot_entry) else {
            return;
        };
        let Some(a) = self.actors.get(slot) else {
            return;
        };
        let at = [
            a.move_state.world_x,
            a.move_state.world_y,
            a.move_state.world_z,
        ];
        let (pos, facing) = self.seat_arm_place(&w, at, a.battle.facing_angle);
        let Some(a) = self.actors.get_mut(slot) else {
            return;
        };
        a.move_state.world_x = pos[0];
        a.move_state.world_y = pos[1];
        a.move_state.world_z = pos[2];
        a.battle.facing_angle = facing;
        if let Some(r) = w.rate {
            a.battle.anim_rate = legaia_engine_battle_vm::battle_anim_rate::AnimRate(r);
        }
        if let Some(c) = w.colour {
            a.battle.render_color = c;
        }
        if let Some(sc) = w.render_scale {
            a.battle.render_scale = Some(sc);
        }
        if let Some((state, blend)) = w.tint {
            a.battle.render_flag = state;
            a.battle.render_blend = blend;
        }
        if let Some(state) = w.flag {
            a.battle.render_flag = state;
        }
        if let Some(code) = w.target {
            a.battle.active_target = code;
        }
        if let Some((count, timer)) = w.loop_hold {
            a.battle.hit_count_bound = count;
            if let Some(p) = a.battle_animation.as_mut() {
                p.set_loop_timer(timer);
            }
        }
        if let Some(cursor) = w.cursor
            && let Some(p) = a.battle_animation.as_mut()
        {
            a.pose_frame = Some(p.seat_cursor(cursor));
        }
    }

    /// Where seat-arm row `w` stands a creature the installer left on
    /// `at` facing `facing`: its ground pair, height and facing stores.
    pub(in crate::world) fn seat_arm_place(
        &self,
        w: &SeatArmWrite,
        at: [i16; 3],
        facing: u16,
    ) -> ([i16; 3], u16) {
        let victim = self.casting.module_cam.victim_slot.or_else(|| {
            let caster = self.casting.summon_stager.as_ref()?.caster;
            self.actors
                .get(usize::from(caster))
                .map(|a| a.battle.active_target)
        });
        let victim_pos = victim
            .and_then(|v| self.actors.get(usize::from(v)))
            .map(|a| (a.move_state.world_x, a.move_state.world_z));
        let (sin, cos) = legaia_engine_system::trig::trig12(facing & 0xFFF);
        let resolve = |c: SeatCoord, cur: i16, victim: Option<i16>, table: i16| match c {
            Keep => cur,
            Lit(v) => v,
            SeatPlus(d) => cur.wrapping_add(d),
            VictimPlus(d) => victim.map_or(cur, |v| v.wrapping_add(d)),
            SeatCoord::AlongFacing(div) => cur.wrapping_add(table / div),
        };
        (
            [
                resolve(w.x, at[0], victim_pos.map(|p| p.0), sin),
                resolve(w.y, at[1], None, 0),
                resolve(w.z, at[2], victim_pos.map(|p| p.1), cos),
            ],
            w.facing.unwrap_or(facing),
        )
    }

    /// The creature stores of a module's later arms that the engine runs
    /// beside its director: PROT 0922's slide (every pass of arm 4 its word
    /// finds positive, the passing one too, `0x801F6E40..0x801F6E7C`).
    /// `phase` is the arm the pass ran. Arm 5's wake (rate `8` and the next
    /// clip on its pass, `0x801F6EE4..0x801F6EF4`) is the director's
    /// (`puera_direct`); run here as well off the phase the pass left on, it
    /// woke the creature a whole arm early and staged its clip twice.
    pub(in crate::world::battle::cast_band) fn apply_module_seat_motion(
        &mut self,
        prot_entry: u32,
        phase: u8,
        passed: bool,
    ) {
        if prot_entry != 922 {
            return;
        }
        // Retail slides once a pass by the pass's whole step: a tick that
        // hands over slides for the ticks of its pass still owed too.
        let ticks = 1 + if passed {
            i32::from(self.casting.module_cam.countdown.1)
        } else {
            0
        };
        let Some(a) = self
            .casting
            .summon_actor_slot
            .and_then(|s| self.actors.get_mut(usize::from(s)))
            .filter(|a| a.active)
        else {
            return;
        };
        // The slide sits inside the word's `blez` (`0x801F6E40`): every pass
        // that opens on a positive word slides by the whole pass, the last
        // one too, so a step that does not divide the word's `scalar << 4`
        // carries the creature past `0x80` (retail's `0xA0` at step 3).
        if phase == PUERA_SLIDE_ARM && self.casting.module_cam.pass_word_in > 0 {
            let z = &mut a.move_state.world_z;
            *z = z.wrapping_add((i32::from(PUERA_SLIDE_PER_TICK) * ticks) as i16);
        }
    }
}

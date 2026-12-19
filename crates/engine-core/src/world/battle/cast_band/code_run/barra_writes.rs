//! The seat writes PROT 0917 (Barra)'s arms make that its director
//! (`cast_module_camera::barra_direct`) does not carry: the victim taken off
//! its seat onto the stage origin, carried up into the creature's arc,
//! walked round beside it, hung, dropped and put back, and the creature's
//! own flight. `s3` is the victim `actor_table[caster[+0x1DD]]`, `s4` the
//! creature `actor_table[7]` (`0x801F6A68..0x801F6A98`).
//!
//! The arms share the module word `0x801F934C`, the director's countdown
//! ([`legaia_engine_cast::cast_module_camera::ModuleCamState::countdown`]);
//! `w` below is its value after the pass's step and before an arm's re-arm.

use super::*;
use legaia_engine_battle_loop::barra_flight::*;

use legaia_engine_battle_vm::battle_anim_rate::AnimRate;

impl World {
    /// Apply PROT 0917's arm `phase` writes for one pass of its director;
    /// `passed` is whether the arm's gate let it through, `before` the word
    /// the pass opened on.
    ///
    /// | arm | writes |
    /// |---|---|
    /// | 4 (pass, `0x801F6ED0..0x801F6F68`) | the victim's `+0x34..+0x3B` and facing saved (`0x801F9354`, `0x801F935C`), then `x = 0`, `z = 0`, facing `0`, shown; the creature hidden |
    /// | 5 (pass, `0x801F6FE8..0x801F7038`) | the drop `0x801F935E = trunc(victim[+0x3E] * 4 / 3)`; the creature shown at `y = drop - 0x1000`, `z = -0x2000` |
    /// | 6 (every pass) | under `w <= 0xA0` the creature on [`barra_arc`] (`y` raised by `drop`), from `w = 0x51` the victim on it too; on the pass the victim at `y = -drop`, `z = 0`, the creature at `y = 0`, `z = 0` |
    /// | 9 (every pass) | under `w <= 0x80` the pair on [`barra_circle`]; on the pass both at `y = -0x800`, the creature at `z = -2 drop`, the victim at `z = -drop` |
    /// | `0xB` (every pass, `0x801F784C..0x801F7880`) | both drop `8 p` a pass; on the pass both at `y = -0x800`, tinted green (`+0x21C = 8`) |
    /// | `0xC` (pass) | both at `y = -0x2000`, both on the tint SM's neutral arm (`+0x21C = 0`), the creature's word shown; arm `0xB`'s four parts on the victim |
    /// | `0xD` (every pass) | the victim falls `16 p` a pass (the director's ramp), the creature on [`barra_flight`]; on the landing the victim at `y = 0`; arm `0xB`'s four parts on the victim |
    /// | `0xE` (every pass) | the creature on [`barra_flight`] |
    /// | `0xF` (every pass, `0x801F8018..0x801F8060`; pass `0x801F81B4..0x801F8210`) | the creature climbs `8 p` and draws back `16 p` a pass; on the pass the victim's `x`, `z` and facing put back, the creature at `y = 0` |
    ///
    /// The pitch `+0x44` (`BattleActor::render_pitch`): arm 9 turns both
    /// through `w << 3` and leaves them at [`BARRA_DIVE_PITCH`], arms `0xD`
    /// / `0xE` turn the creature by [`barra_flight_pitch`], and the landing
    /// and arm `0xF`'s pass put the victim and the creature upright.
    ///
    /// PORT: overlay_summon_barra_0917_801f6a30 (PROT 0917; the victim and creature seat writes of arms 4, 5, 6, 9, 0xB, 0xC, 0xD, 0xE and 0xF)
    pub(in crate::world::battle::cast_band) fn apply_barra_writes(
        &mut self,
        phase: u8,
        passed: bool,
        before: i32,
        victim_slot: u8,
    ) {
        let p = legaia_engine_cast::cast_module_camera::SPEED_SCALAR;
        let creature = self.casting.summon_actor_slot.map(usize::from);
        let v = usize::from(victim_slot);
        let drop = self.casting.module_barra_drop;
        // The word after the pass's step, ahead of any re-arm the pass made.
        let stepped = before + p / 8;
        let w = self.casting.module_cam.countdown.0;
        // The backdrop words and the epilogue's sample origin, on every
        // pass whatever the arm ([`legaia_engine_cast::cast_module_camera::barra_backdrop_scroll`]).
        let wash_live = self.casting.module_pres.wash.alpha != 0;
        // Each arm slides the words by the whole pass's product ahead of its
        // gate (`0x801F7484..0x801F74A8` ahead of the `bgtz`), so the tick
        // the gate opens on takes the pass's rest too
        // ([`legaia_engine_cast::cast_module_camera::ModuleCountdown`]): arm
        // 7 hands over `257` vsyncs of slide where its word counts `256`.
        let rest = if passed {
            self.casting.module_cam.countdown.1
        } else {
            0
        };
        let mut scroll = self.casting.module_barra_scroll;
        for _ in 0..rest {
            (scroll, _) = legaia_engine_cast::cast_module_camera::barra_backdrop_scroll(
                phase, false, wash_live, scroll, p,
            );
        }
        let (words, (u, row)) = legaia_engine_cast::cast_module_camera::barra_backdrop_scroll(
            phase, passed, wash_live, scroll, p,
        );
        self.casting.module_barra_scroll = words;
        self.casting.module_pres.wash.u_base = u;
        self.casting.module_pres.wash.v_base = row;
        let set_y_z = |a: &mut crate::world::Actor, y: i16, z: Option<i16>| {
            a.move_state.world_y = y;
            if let Some(z) = z {
                a.move_state.world_z = z;
            }
        };
        match phase {
            4 if passed => {
                self.casting.module_saved_poses.clear();
                if let Some(a) = self.actors.get_mut(v) {
                    self.casting.module_saved_poses.push((
                        v,
                        [
                            a.move_state.world_x,
                            a.move_state.world_y,
                            a.move_state.world_z,
                        ],
                        a.battle.facing_angle,
                    ));
                    a.move_state.world_x = 0;
                    a.move_state.world_z = 0;
                    a.battle.facing_angle = 0;
                    a.battle.render_flag = 0;
                    a.battle.render_color = SHOWN_TINT;
                }
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(c)) {
                    a.battle.render_color = 0;
                    a.battle.render_flag = HIDDEN;
                    // The hide zeroes the node's own word with the seat's
                    // (`sw zero,0x4(s4)` / `sw zero,0x74(v1)` at
                    // `0x801F6F14..0x801F6F20`), so the node's tick is
                    // skipped on this pass, not from the next draw on: the
                    // `0x8F` recording's cursor stands on `60` from the
                    // arm's last pass.
                    a.battle_node_colour_zero = Some(true);
                }
            }
            5 if passed => {
                // `lh v1,0x3e(s3)`, `* 4`, the signed divide by three.
                let h = self.battle_display_trio(v).map_or(0, |d| d[1] as i32);
                let drop = ((h * 4) / 3) as i16;
                self.casting.module_barra_drop = drop;
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(c)) {
                    a.battle.render_color = SHOWN_TINT;
                    a.battle.render_flag = 0;
                    set_y_z(a, drop.wrapping_sub(0x1000), Some(-0x2000));
                }
            }
            6 if passed => {
                if let Some(a) = self.actors.get_mut(v) {
                    set_y_z(a, drop.wrapping_neg(), Some(0));
                    // `srl v0,v0,0x1; sb v0,0x21d(s3)` (`0x801F7338..0x801F7344`):
                    // the victim's rate halves until arm 0xD's landing.
                    a.battle.anim_rate = AnimRate(a.battle.anim_rate.get() >> 1);
                }
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(c)) {
                    set_y_z(a, 0, Some(0));
                }
            }
            6 => {
                // Retail steps the word by the whole pass and tests the sum
                // once (`slti 0xa1` at `0x801F7100`): every tick of the pass
                // takes the branch the pass's end word picks.
                let end = w + legaia_engine_cast::cast_module_camera::MODULE_DRAIN_PER_TICK / 8
                    * i32::from(self.casting.module_cam.countdown.1);
                if end < 0xA1 {
                    let (y, z) = barra_arc(w);
                    if let Some(a) = creature.and_then(|c| self.actors.get_mut(c)) {
                        set_y_z(a, drop.wrapping_add(y), Some(z));
                    }
                    if end >= 0x51
                        && let Some(a) = self.actors.get_mut(v)
                    {
                        set_y_z(a, y, Some(z));
                    }
                }
            }
            9 if passed => {
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(c)) {
                    set_y_z(a, -0x800, Some(drop.wrapping_mul(2).wrapping_neg()));
                    a.battle.render_pitch = BARRA_DIVE_PITCH;
                }
                if let Some(a) = self.actors.get_mut(v) {
                    set_y_z(a, -0x800, Some(drop.wrapping_neg()));
                    a.battle.render_pitch = BARRA_DIVE_PITCH;
                }
            }
            9 => {
                let ((cy, cz), (vy, vz)) = barra_circle(w, drop);
                let pitch = ((w << 3) & 0xFFF) as u16;
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(c)) {
                    set_y_z(a, cy, Some(cz));
                    a.battle.render_pitch = pitch;
                }
                if let Some(a) = self.actors.get_mut(v) {
                    set_y_z(a, vy, Some(vz));
                    a.battle.render_pitch = pitch;
                }
            }
            0xB => {
                for slot in [Some(v), creature].into_iter().flatten() {
                    if let Some(a) = self.actors.get_mut(slot) {
                        let y = if passed {
                            // `sb s7,0x21c` with `s7 = 8` (`0x801F7950` /
                            // `0x801F7954`): the tint SM's green arm.
                            a.battle.render_flag = BARRA_GREEN_TINT;
                            -0x800
                        } else {
                            a.move_state.world_y.wrapping_add((8 * p) as i16)
                        };
                        set_y_z(a, y, None);
                    }
                }
            }
            0xC if passed => {
                for slot in [Some(v), creature].into_iter().flatten() {
                    if let Some(a) = self.actors.get_mut(slot) {
                        set_y_z(a, BARRA_HANG_Y, None);
                        a.battle.render_flag = 0;
                    }
                }
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(c)) {
                    a.battle.render_color = SHOWN_TINT;
                    // `sll v1,v1,0x1; sb v1,0x21d(s4)` (`0x801F7B84..0x801F7B88`):
                    // clip 3 and its natural end into clip 4 run at twice the
                    // creature's rate.
                    a.battle.anim_rate = AnimRate(a.battle.anim_rate.get().wrapping_shl(1));
                }
                self.barra_dive_parts_on_victim(v);
            }
            0xD | 0xE => {
                // Arm `0xE`'s pass re-arms the word: its flight still runs
                // on the stepped value (`0x801F7F50` ahead of the `slti`).
                // ... the pass's whole step: the owed ticks' too.
                let w = if phase == 0xE && passed {
                    stepped + p / 8 * i32::from(self.casting.module_cam.countdown.1)
                } else {
                    w
                };
                let (y, z) = barra_flight(w, drop);
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(c)) {
                    set_y_z(a, y, Some(z));
                    a.battle.render_pitch = barra_flight_pitch(w);
                }
                if phase == 0xD
                    && let Some(a) = self.actors.get_mut(v)
                {
                    let y = if passed {
                        // `sh zero,0x36(s3)` / `sh zero,0x44(s3)`
                        // (`0x801F7DE4..0x801F7DEC`): landed, upright, and
                        // `sll v0,v0,0x1; sb v0,0x21d(s3)` (`0x801F7EA4..
                        // 0x801F7EA8`) gives back arm 6's halving.
                        a.battle.render_pitch = 0;
                        a.battle.anim_rate = AnimRate(a.battle.anim_rate.get().wrapping_shl(1));
                        0
                    } else {
                        self.casting.module_cam.ramp.clamp(-0x8000, 0) as i16
                    };
                    set_y_z(a, y, None);
                }
                if phase == 0xD {
                    self.barra_dive_parts_on_victim(v);
                }
            }
            0xF => {
                // A tick that hands over moves for its pass's owed ticks too.
                let ticks = 1 + if passed {
                    i32::from(self.casting.module_cam.countdown.1)
                } else {
                    0
                };
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(c)) {
                    a.move_state.world_z =
                        a.move_state.world_z.wrapping_add((16 * p * ticks) as i16);
                    if passed {
                        a.battle.render_pitch = 0;
                    }
                    a.move_state.world_y = if passed {
                        0
                    } else {
                        a.move_state.world_y.wrapping_sub((8 * p) as i16)
                    };
                }
                if passed
                    && let Some(&(slot, pos, facing)) = self.casting.module_saved_poses.first()
                    && slot == v
                    && let Some(a) = self.actors.get_mut(slot)
                {
                    a.move_state.world_x = pos[0];
                    a.move_state.world_z = pos[2];
                    a.battle.facing_angle = facing;
                }
            }
            _ => {}
        }
    }

    /// Arm `0xC`'s pass and every pass of arm `0xD` copy the victim's
    /// position trio `+0x34..+0x3B` over the four parts arm `0xB` seated
    /// through the handle block `0x801F932C` (`lwl` / `lwr` off `s3`, `swl` /
    /// `swr` to each handle's `+0x14`, `0x801F7BA0..0x801F7C30` and
    /// `0x801F7D34..0x801F7DC4`): the dive's cone rides down on the falling
    /// victim and stands round it on the ground. A `--retail-parts` recording
    /// holds the four at the victim's `(0, y, 228)` from `-8192` to `0`.
    fn barra_dive_parts_on_victim(&mut self, victim: usize) {
        const DIVE_RECORDS: [u32; 4] = [0x801F_8F50, 0x801F_8FA0, 0x801F_8FF0, 0x801F_9040];
        let Some(a) = self.actors.get(victim) else {
            return;
        };
        let (x, y, z) = (
            a.move_state.world_x,
            a.move_state.world_y,
            a.move_state.world_z,
        );
        if let Some(scene) = self.casting.active_summon.as_mut() {
            for part in &mut scene.parts {
                if part.tag.is_some_and(|t| DIVE_RECORDS.contains(&t)) {
                    part.state.world_x = x;
                    part.state.world_y = y;
                    part.state.world_z = z;
                }
            }
        }
    }
}

//! The creature-seat writes a player Seru-magic director's arms make on
//! their own passes, held or not, that no phase-chain body carries: the
//! render node's floor clip `+0x42`, PROT 0903's hand-driven rise `+0x36`,
//! a clip staged on a held pass, a loop-counter clear or re-arm, a cursor
//! store and an anim-rate store.

use super::*;

/// PROT 0903's arms that seat the creature under the floor and raise it
/// (`0x801F6E48`, `0x801F6E94`, `0x801F6F54`, the landing `0x801F6F7C`).
const GIMARD_RISE_ARMS: std::ops::RangeInclusive<u8> = 3..=5;

impl World {
    /// Put the director's creature writes on the summon seat, on the pass
    /// the director made for `phase` of module `prot_entry`.
    ///
    /// - The floor clip ([`ModuleCamState::creature_floor_clip`]) on the
    ///   seat's draw; PROT 0903 and 0908 are the directed modules that write
    ///   `creature[+0x22C] + 0x42`.
    /// - PROT 0903's height through arms 3..5: seated at `y = 0x200` and
    ///   raised by the frame product a pass until arm 5 lands it on the
    ///   floor - with the clip, the creature climbs out of the ground.
    /// - A clip a held arm staged ([`ModuleCamState::creature_stage`]):
    ///   PROT 0905's arm 8 keeps the creature on its hover clip `2`.
    ///
    /// [`ModuleCamState::creature_floor_clip`]: legaia_engine_cast::cast_module_camera::ModuleCamState::creature_floor_clip
    /// [`ModuleCamState::creature_stage`]: legaia_engine_cast::cast_module_camera::ModuleCamState::creature_stage
    pub(in crate::world::battle::cast_band) fn apply_seru_seat_writes(
        &mut self,
        prot_entry: u32,
        phase: u8,
    ) {
        // The writes land on the seated creature. A host seats it after the
        // tick that asked for it (`World::seat_summon_actor`, whose installer
        // resets the clip bytes), so an arm that seats the creature and
        // stages its clip on one pass - PROT 0929's arm 5 calls the installer
        // `FUN_801F19EC` and then bumps `+0x1DA` / `+0x1DC`
        // (`0x801F7080..0x801F70B8`) - keeps its writes until the seat is
        // there: they land on the next pass, after the installer's resets.
        if self
            .casting
            .summon_actor_slot
            .and_then(|s| self.actors.get(usize::from(s)))
            .is_none_or(|a| !a.active)
        {
            return;
        }
        let stage = self.casting.module_cam.creature_stage.take();
        let restage = std::mem::take(&mut self.casting.module_cam.creature_restage);
        let release = std::mem::take(&mut self.casting.module_cam.creature_loop_release);
        let rearm = std::mem::take(&mut self.casting.module_cam.creature_loop_arm);
        let seek = self.casting.module_cam.creature_seek.take();
        let radius = self.casting.module_cam.creature_radius.take();
        let rate = self.casting.module_cam.creature_rate.take();
        let impact = self.casting.module_cam.creature_impact.take();
        let tint = self.casting.module_cam.creature_tint.take();
        let Some(slot) = self.casting.summon_actor_slot else {
            return;
        };
        let st = self.casting.module_cam;
        let meta_lift = self.casting.module_meta_lift.filter(|_| prot_entry == 932);
        let Some(a) = self.actors.get_mut(usize::from(slot)) else {
            return;
        };
        // PROT 0932's tail lift, behind the installer that seated the
        // creature on arm 4's leaving pass (`World::meta_tail`).
        if let Some(y) = meta_lift {
            a.move_state.world_y = y;
        }
        // Every directed module rewrites the clip, so a seat slot a
        // previous cast left clipped is cleared.
        a.battle.floor_clip = st.creature_floor_clip;
        if prot_entry == 903
            && GIMARD_RISE_ARMS.contains(&phase)
            && let Some(c) = st.creature
        {
            a.move_state.world_y = c.y;
        }
        if let Some(clip) = stage {
            a.battle.queued_anim = clip;
            // The `+0x1DC` bump beside the store: bit 0, the at-once cut
            // (as `World::write_cast_actor_state` sets it for a body's).
            if restage {
                a.battle
                    .flag_bits
                    .set(legaia_engine_battle_vm::battle_action::ActorFlags::WINDUP_DONE);
            }
        }
        // A director arm's `+0x21B = 0xFF` / `+0x176 = 0xFF0`: the playing
        // clip's park is held again (PROT 0914, 0923, 0928).
        if rearm {
            a.battle.hit_count_bound = 0xFF;
            if let Some(p) = a.battle_animation.as_mut() {
                p.set_loop_timer(0xFF0);
            }
        }
        if let Some(r) = radius {
            a.battle.render_radius = Some(r);
        }
        // A cursor store on the creature's node (PROT 0928's `0xF0`).
        if let Some(c) = seek
            && let Some(p) = a.battle_animation.as_mut()
        {
            p.seek_sixteenths(c);
        }
        // An impact-selector store behind the installer (PROT 0904's arm 4).
        if let Some(sel) = impact {
            a.battle.impact_state = sel;
        }
        // A colour word and render flag behind the installer (PROT 0906's
        // arm 4 hide), each only where the tick stored it: PROT 0904's arm 4
        // raises the blue arm `+0x21C = 4` alone, over the installer's white
        // word.
        if let Some((colour, flag)) = tint {
            if let Some(colour) = colour {
                a.battle.render_color = colour;
            }
            if let Some(flag) = flag {
                a.battle.render_flag = flag;
            }
        }
        // An anim-rate store `+0x21D` (PROT 0914's arm `0xC` ramp).
        if let Some(r) = rate {
            a.battle.anim_rate = legaia_engine_battle_vm::battle_anim_rate::AnimRate(r);
        }
        // A director arm's `+0x21B` / `+0x176` clear (PROT 0905's arm 8).
        if release {
            a.battle.hit_count_bound = 0;
            if let Some(p) = a.battle_animation.as_mut() {
                p.release_loop_window();
            }
        }
    }
}

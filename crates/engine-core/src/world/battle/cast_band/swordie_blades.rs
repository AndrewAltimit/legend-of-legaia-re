//! PROT 0910 (Swordie)'s slash blades: the point arm 8 stores for the four
//! slashes to fly from, and the blade image the slash routine seats on every
//! call that leaves its slash travelling.

use crate::world::World;
use legaia_engine_cast::cast_module_camera::{ModuleSpawn, SpawnAnchor, SpawnRecord};
use legaia_engine_cast::seru_magic_ticks::{
    SWORDIE_BLADE_RECORD, SwordieSlashes, swordie_blade_origin, swordie_blade_pose,
};

/// The arm whose pass stores the slashes' origin (`0x801F77F4..0x801F789C`).
const SWORDIE_ORIGIN_ARM: u8 = 8;

impl World {
    /// PROT 0910's blade writes for the tick the body just ran (`phase_in`
    /// to `phase_out`).
    ///
    /// - Arm 8's pass stores the slashes' origin off the creature's seat
    ///   ([`swordie_blade_origin`]).
    /// - Each slash still travelling after its call seats one
    ///   [`SWORDIE_BLADE_RECORD`] at [`swordie_blade_pose`] off the victim's
    ///   live plane pair, on the calls retail makes: one a pass, at the
    ///   progress the pass's whole `step * speed` leaves. The engine steps
    ///   the progress once a vsync at `1 * speed`, so the blade is seated on
    ///   the tick that closes the pass ([`World::module_tick_closes_pass`]).
    ///   Seated on the multiples of a fixed step-`4` pass, arm 10's step-`2`
    ///   and step-`3` passes seated a blade on every second or third pass.
    ///
    /// PORT: FUN_801F81DC (PROT 0910; the blade seat at `0x801F883C`, and arm 8's origin store in FUN_801F69EC)
    pub(in crate::world::battle::cast_band) fn swordie_blades(
        &mut self,
        phase_in: u8,
        phase_out: u8,
        slashes: &mut SwordieSlashes,
        speed: u8,
        summon_slot: u8,
        victim_slot: u8,
    ) {
        if phase_in == SWORDIE_ORIGIN_ARM
            && phase_out != phase_in
            && let Some(c) = self.actors.get(usize::from(summon_slot))
        {
            slashes.origin = swordie_blade_origin(
                c.move_state.world_x,
                c.move_state.world_z,
                c.battle.facing_angle,
            );
        }
        let Some(v) = self.actors.get(usize::from(victim_slot)) else {
            return;
        };
        let victim = (v.move_state.world_x, v.move_state.world_z);
        if !self.module_tick_closes_pass() {
            return;
        }
        let spawns: Vec<ModuleSpawn> = (0..slashes.draw.blades.len())
            .filter(|&s| slashes.draw.blades[s])
            .map(|s| {
                let (pos, rot) =
                    swordie_blade_pose(s as u8, slashes.progress[s], speed, slashes.origin, victim);
                ModuleSpawn {
                    record: SpawnRecord::Module(SWORDIE_BLADE_RECORD),
                    anchor: SpawnAnchor::Literal { pos, rot },
                }
            })
            .collect();
        if !spawns.is_empty() {
            self.stage_module_arm_spawns(910, &spawns, None, None);
        }
    }
}

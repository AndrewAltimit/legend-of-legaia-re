//! Route this tick's battle **effect-script spawn requests** into the world's
//! two spawn paths - the one routing both play hosts run.
//!
//! The per-actor effect-script walk (`FUN_801DEA50`, driven from the
//! animation tick) queues one [`legaia_engine_battle::battle_events::BattleEffectSpawn`] per
//! effect record it consumed. Retail hands each straight to its spawner: the
//! `0x80`-flagged **direct** form to the 2D effect pool `FUN_801DFDF0`
//! (`jal` at `0x801DEE9C`, spawn angle = the actor's facing), the **table**
//! form to the `0x801F6324` prototype scene. Both play hosts carried their
//! own copy of this loop; this is the one they now share.

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// What one routed spawn did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoutedEffectSpawn {
    /// The request as the walk queued it.
    pub spawn: legaia_engine_battle::battle_events::BattleEffectSpawn,
    /// For the table form, whether a prototype scene was staged; `None` for
    /// the direct form (the pool spawn reports nothing).
    pub table_staged: Option<bool>,
}

impl World {
    /// Drain the queued effect-script spawns and seat each on its path.
    /// Returns what was routed, for a host's log.
    pub fn route_battle_effect_spawns(&mut self) -> Vec<RoutedEffectSpawn> {
        let spawns = self.drain_battle_effect_spawns();
        // What this pass's draw tick spawned: retail links each node at the
        // tail of list 1 from inside list 0's render walk, so list 1's render
        // reaches it on the same frame, run by its seater alone
        // ([`Self::stage_draw_spawn`]).
        let drawn = std::mem::take(&mut self.battle.draw_spawns);
        // Each stages its CLUT ahead of the prototype spawn, as the walk's do
        // (`0x801E11A8..0x801E1204`, [`Self::effect_clut_stage`]).
        let stages: Vec<u8> = drawn
            .iter()
            .filter_map(|s| self.effect_clut_stage(s.effect, s.direct))
            .collect();
        self.battle.clut_stages.extend(stages);
        let mut out = Vec::with_capacity(spawns.len() + drawn.len());
        // Retail spawns these ahead of the frame's effect-pool walker (the
        // anim tick and the action SM precede the draw tick that walks the
        // pool), so each direct spawn takes the sweeps this tick's walker
        // already gave the rest (`Pool::catch_up_master`).
        let owed = if self.mode == SceneMode::Battle {
            self.battle.anim_pass_vsyncs
        } else {
            0
        };
        for s in spawns {
            let at = [
                s.at.0.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                s.at.1.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                s.at.2.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            ];
            let table_staged = if s.direct {
                self.spawn_effect_caught_up(s.effect, at, s.facing, owed);
                None
            } else if let Some(slot) = s.homing_slot {
                // The flight's table arm (`0x801E1204..0x801E1238`): rotation
                // trio `ctx[+0x1164 + slot * 8]` - the slot heading, the two
                // other angles never written - at scale `0x1000`, and the
                // spawned actor replaces the slot's handle.
                let staged = self.spawn_action_table_effect_posed(
                    s.effect,
                    at,
                    [0, s.facing as i16, 0],
                    0x1000,
                );
                if staged {
                    let fx = &mut self.casting.active_action_fx;
                    for scene in fx.iter_mut() {
                        if scene.homing_slot == Some(slot) {
                            scene.homing_slot = None;
                        }
                    }
                    if let Some(scene) = fx.last_mut() {
                        scene.homing_slot = Some(slot);
                    }
                }
                Some(staged)
            } else {
                // `FUN_801DEA50`'s table arm: the actor's facing turned half
                // a circle, and the scale the walk carried for the record
                // (the arm's running `s7`, `table_effect_scale`).
                let rot = [0, (s.facing as i16).wrapping_add(0x800), 0];
                let staged = self.spawn_action_table_effect_posed(s.effect, at, rot, s.table_scale);
                // A follow-handle code replaces `ctx[+0x1028]` with the part
                // it spawned and stashes the record's raw legs
                // (`0x801DF198..0x801DF1E8`).
                if let Some(legs) = s.follow_legs {
                    let fx = &mut self.casting.active_action_fx;
                    for scene in fx.iter_mut() {
                        scene.follow_legs = None;
                    }
                    if staged && let Some(scene) = fx.last_mut() {
                        scene.follow_legs = Some(legs);
                    }
                }
                Some(staged)
            };
            out.push(RoutedEffectSpawn {
                spawn: s,
                table_staged,
            });
        }
        for s in drawn {
            let staged = self.stage_draw_spawn(&s);
            out.push(RoutedEffectSpawn {
                spawn: s,
                table_staged: Some(staged),
            });
        }
        // A burst trigger seated here runs its program inside the seat, and
        // its op `0x17` the burst, on the hit's frame
        // (`World::seat_run_hit_bursts`).
        self.seat_run_hit_bursts();
        // Both hosts route once a frame, after the world tick and before
        // the draw: every part this frame seated - here, or in the tick's
        // stager and module arms - gets the seater's VM run before it draws.
        self.seat_run_battle_fx();
        out
    }

    /// Stage one table-form spawn the flight made from the draw tick
    /// (`FUN_801E09F8`'s `+0x12` list, `jal 0x80050ED4` at `0x801E1224`).
    ///
    /// The draw tick runs inside the render walk: `FUN_80016444` ticks every
    /// list (`FUN_8002519C`, list 0 at `0x800165A8`, list 1 at `0x800165C4`)
    /// and then renders them in the same order (`FUN_8001D140`, list 0 at
    /// `0x800166A4`, list 1 at `0x800166C0`). The battle bodies, whose first
    /// drawn one runs the draw tick (`FUN_800480D8`, `jal 0x801E09F8` at
    /// `0x80048130`), are list-0 nodes; the seater `FUN_80021B04` links the
    /// part at the tail of list 1 (`FUN_80020DE0` on `*0x8007C350`) and runs
    /// its program once (`jal 0x80023070` at `0x80021DC0`). So list 1's
    /// render draws the part on its spawn frame, unmoved and on its seat
    /// state, and its first part tick is the next frame's tick walk. Eye
    /// Beam's bolt (`0x801F5A60`: `CTRL_74` level `0x800`, `LEVEL_RATE`,
    /// `WAIT 7`, `HALT`) shows at its spawn point on level `0x800`, then two
    /// frames dragged along the slot on level `0`, and halts on its third
    /// tick, as a `--retail-parts` recording holds it.
    ///
    /// PORT: FUN_80021B04 (the seat run of a node linked behind the render walk)
    /// REF: FUN_80016444, FUN_801E09F8
    fn stage_draw_spawn(
        &mut self,
        s: &legaia_engine_battle::battle_events::BattleEffectSpawn,
    ) -> bool {
        let at = [s.at.0, s.at.1, s.at.2].map(|v| v.clamp(i16::MIN as i32, i16::MAX as i32) as i16);
        if !self.spawn_action_table_effect_posed(s.effect, at, [0, s.facing as i16, 0], 0x1000) {
            return false;
        }
        let mut scene = self
            .casting
            .active_action_fx
            .pop()
            .expect("a staged scene is the newest");
        {
            let mut host = MoveVmHostImpl {
                world: self,
                current_slot: None,
                deferred_writes: std::collections::BTreeMap::new(),
                field_record_words: None,
                child_spawns: Vec::new(),
            };
            scene.seat_unrun(&mut host);
        }
        if let Some(slot) = s.homing_slot {
            for other in &mut self.casting.active_action_fx {
                if other.homing_slot == Some(slot) {
                    other.homing_slot = None;
                }
            }
            scene.homing_slot = Some(slot);
        }
        self.casting.active_action_fx.push(scene);
        true
    }
}

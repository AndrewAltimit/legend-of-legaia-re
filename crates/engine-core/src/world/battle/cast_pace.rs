//! What the cast speed controls read off the fight
//! ([`legaia_engine_battle_loop::cast_pace`]). Read-only: the controls
//! change how many ticks a display step runs and nothing in the world.

use super::*;

use legaia_engine_battle_loop::cast_pace::CastPaceView;

impl World {
    /// The fight as the cast speed controls follow it, after a tick.
    pub fn cast_pace_view(&self) -> CastPaceView {
        if self.mode != legaia_engine_mode::mode::SceneMode::Battle
            || self.game_over_hold
            || self.battle.victory.is_some()
        {
            return CastPaceView::default();
        }
        let c = &self.casting;
        // The stager and the paged capture module carry the id while they
        // run; ahead of them the resolved cast the action SM still owes does.
        let spell = c
            .summon_stager
            .as_ref()
            .map(|s| s.spell_id)
            .or(c.capture_spell)
            .or_else(|| {
                let id = c.pending_cast.as_ref()?.spell_id;
                self.cast_module_for(id).map(|_| id)
            });
        CastPaceView {
            action_state: Some(self.battle_ctx.action_state),
            spell,
            phase: c.module_phase,
            hp: std::array::from_fn(|i| self.actors.get(i).map_or(0, |a| a.battle.hp)),
            owed: c.pending_cast.is_some(),
            lines: u8::from(
                self.battle
                    .message_banner
                    .as_ref()
                    .is_some_and(|b| !b.leaving()),
            ) | u8::from(self.battle.steal_caption.is_some()) << 1,
            total_held: self.battle.combo_cluster_held,
        }
    }
}

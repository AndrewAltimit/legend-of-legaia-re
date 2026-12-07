//! What the cast speed controls read off the fight
//! ([`legaia_engine_battle_loop::cast_pace`]). Read-only: the controls
//! change how many ticks a display step runs and nothing in the world.

use super::*;

use legaia_engine_battle_loop::cast_pace::CastPaceView;

impl World {
    /// The fight as the cast speed controls follow it, after a tick.
    pub fn cast_pace_view(&self) -> CastPaceView {
        if self.mode != legaia_engine_mode::mode::SceneMode::Battle || self.game_over_hold {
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
            standing: self
                .actors
                .iter()
                .take(8)
                .enumerate()
                .filter(|(_, a)| a.battle.hp != 0)
                .fold(0, |m, (i, _)| m | 1 << i),
        }
    }
}

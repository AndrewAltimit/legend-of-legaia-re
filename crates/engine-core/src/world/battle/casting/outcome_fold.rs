//! Folding a resolved spell outcome into battle state.

use super::*;

impl World {
    /// Fold a single-target [`legaia_engine_battle::spells::SpellOutcome`] into live actor
    /// state and surface a HUD popup. Damage subtracts HP (and downs the
    /// target at zero); heals / revives add HP (capped); cures clear the
    /// target's status; buffs adjust a per-slot scalar with a turn timer
    /// ([`BattleState::apply_battle_buff`]); capture rolls vs the monster's weakened
    /// state ([`Self::resolve_capture`]); escape flags a return to the field
    /// ([`legaia_engine_battle_loop::battle_state::BattleState::escaped`]). `Failed` is a no-op (MP already spent).
    pub fn fold_spell_outcome(&mut self, outcome: legaia_engine_battle::spells::SpellOutcome) {
        use legaia_engine_battle::spells::SpellOutcome as O;
        match outcome {
            O::Damage { target, amount, .. } => {
                // The shared damage finisher fills the defender's spirit-art
                // gauge from any hit (magic included), and it does so on the
                // pre-nullify amount - retail charges the gauge before the
                // absorb stage, so a Stone target's absorbed cast still charges.
                self.accrue_spirit_gauge(target, amount);
                self.finisher_struck(target);
                // A petrified target (Stone) absorbs the hit - no HP loss, like
                // the basic-attack path; Stone is invulnerable at every damage
                // entry point. The finisher tests the whole word `+0x16E & 4`
                // (`0x801DE2E4..0x801DE2E8`): a Stone bit a module's view
                // wrote, which the ailment tracker does not hold, absorbs too.
                let stoned = self.raw_status_word(target)
                    & legaia_engine_battle_vm::status_effects::display_flags::STONE
                    != 0;
                let applied = if stoned { 0 } else { amount };
                // Retail applies a cast's HP through `FUN_801E09F8`'s
                // effect-child hit arm, whose clamp is the **safe** one: one
                // value clamped against live HP reaches both `+0x10` and
                // `+0x14C`, so the bar can never outrun HP. That arm also
                // picks the victim's reaction clip off `+0x1F2`.
                // A quiet module hit stages no clip, a kill's knockdown
                // included: PROT 0918's arm `0x12` lands its roll straight on
                // `+0x14C` / `+0x10` (`0x801F87A4..0x801F8834`), so the victim
                // stays on the flinch arm 16 froze it on until arm `0x13`.
                let staged = self
                    .actors
                    .get(target as usize)
                    .map(|a| a.battle.queued_anim);
                self.apply_effect_child_hit(target as usize, i32::from(applied));
                if self.casting.module_fold_unstaged
                    && let (Some(was), Some(a)) = (staged, self.actors.get_mut(target as usize))
                {
                    a.battle.queued_anim = was;
                }
                self.battle.hit_fx.push(BattleHitFx {
                    target_slot: target,
                    amount: applied,
                    is_heal: false,
                    is_crit: false,
                    numeral_only: false,
                });
                if applied > 0 && !self.casting.module_fold_quiet {
                    let survives = self
                        .actors
                        .get(target as usize)
                        .map(|a| a.battle.hp > 0)
                        .unwrap_or(false);
                    let flinches = survives && !self.casting.module_fold_knocks_down;
                    self.queue_battle_reaction(target as usize, flinches);
                    // The hit arm staged the victim's `+0x1F1` on the action
                    // channel where the seat's bytes hold it: Cort's, which
                    // his shield's break writes. The reaction channel plays
                    // it, and the same id committed behind it would drop the
                    // ladder's get-up, and the get-up's cue with it. On
                    // retail's cadence the reaction is still only staged here
                    // (`Self::stage_battle_reaction_entry`).
                    if let Some(a) = self.actors.get_mut(target as usize)
                        && a.battle_reaction_stage
                            .map(|(entry, _)| entry)
                            .or(a.battle_reaction_entry)
                            == Some(a.battle.queued_anim)
                    {
                        a.battle.queued_anim = 0;
                    }
                }
            }
            O::Heal { target, amount } => {
                self.apply_battle_hp_delta(target as usize, -i32::from(amount));
                // No retail heal reaches the ring: the healing modules
                // (PROT 0905, 0911, 0919) call no `FUN_801F44A0`, and a
                // monster's heal lands through the applier. The numeral is
                // the heal-numeral enhancement's.
                self.push_heal_numeral(target, amount);
            }
            O::Cure { target, .. } => {
                self.battle.status_effects.cure_all(target);
            }
            O::Revive { target, hp } => {
                if let Some(a) = self.actors.get_mut(target as usize) {
                    let before = a.battle.hp;
                    a.battle.hp = hp.min(a.battle.max_hp);
                    if a.battle.hp > 0 {
                        a.battle.liveness = 1;
                    }
                    // Retail's revive is `FUN_800402F4` selector 4, and that
                    // routine seeds the readout accumulator alongside its stat
                    // write. Skipping the seed leaves the pair `hp !=
                    // hp_display` with a zero accumulator, which the ramp's
                    // `+0x10 != 0` guard makes absorbing - and the action SM's
                    // `0x51` gate then parks on the revived member forever.
                    // REF: FUN_800402F4
                    let delta = i32::from(a.battle.hp) - i32::from(before);
                    if delta != 0 {
                        a.battle.assign_hp_bar(
                            delta.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                        );
                    }
                    if before == 0 {
                        self.raise_revival_fade(target as usize);
                    }
                }
                self.push_heal_numeral(target, hp);
            }
            O::Buff {
                target,
                stat,
                magnitude,
                turns,
            } => {
                self.battle
                    .apply_battle_buff(target, stat, magnitude, turns);
            }
            O::CaptureRoll { target, hit_pct } => {
                self.resolve_capture(target, hit_pct);
            }
            O::Escape => {
                self.battle.escaped = true;
            }
            // Multi-target variants aren't produced by per-slot casts; Failed
            // is a no-op (MP was already spent up front).
            _ => {}
        }
    }
}

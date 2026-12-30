//! Seru capture, shiny-enemy roll, summon spell-XP accrual, and seru-registry /
//! trade install.

use super::*;

/// The UI element id retail raises for the "magic level increased" banner
/// (`FUN_801D8DE8(0x65, 0)` at `0x801E722C`, then stored on the battle
/// context at `0x801E723C`).
const LEVELUP_BANNER_ELEMENT: u8 = super::MAGIC_LEVEL_BANNER_ELEMENT;

impl World {
    /// Default chance (percent) that a capturable enemy spawns shiny.
    /// Matches the `--shiny-seru` randomizer default and the rare-encounter
    /// feel the feature is named for.
    pub const DEFAULT_SHINY_CHANCE_PCT: u8 =
        legaia_engine_battle::seru_state::DEFAULT_SHINY_CHANCE_PCT;

    /// Set the per-battle shiny-enemy chance (percent, clamped to `0..=100`).
    /// `0` disables shiny enemies.
    pub fn set_shiny_chance_pct(&mut self, pct: u8) {
        self.seru.shiny_chance_pct = pct.min(100);
    }

    /// Roll for a shiny capturable enemy at battle entry. On a hit (chance
    /// [`legaia_engine_battle::seru_state::SeruState::shiny_chance_pct`]) one capturable monster slot (a monster the
    /// catalog maps to a Seru) is chosen, its battle stats boosted by
    /// [`legaia_engine_battle::seru_learning::SHINY_DAMAGE_BONUS_PCT`]% (HP / ATK / DEF /
    /// SPD), and its slot recorded in [`legaia_engine_battle::seru_state::SeruState::shiny_enemy_slots`] so a capture
    /// marks the learned spell shiny. Mirrors the retail `--shiny-seru` battle
    /// hook (`FUN_800513F0` → cave routine). Idempotent per battle; the slot
    /// sets are cleared by [`Self::enter_battle_from_formation`] first.
    ///
    /// Gated on [`crate::world::WorldToggles::shiny_seru`]: retail has no
    /// shiny roll, so with the toggle off (retail-faithful mode) battle entry
    /// takes no `rand()` draw here and the shared stream reaches the
    /// formation-advantage roll exactly where retail's does.
    pub(in crate::world) fn roll_shiny_enemy(&mut self, first_monster: u8) {
        if !self.toggles.shiny_seru || self.seru.shiny_chance_pct == 0 {
            return;
        }
        if (self.next_rand() % 100) as u8 >= self.seru.shiny_chance_pct {
            return;
        }
        // Gather capturable monster slots (those whose monster id maps to a
        // Seru in the catalog - the only enemies whose capture yields a spell).
        let candidates: Vec<u8> = (first_monster as usize..self.actors.len())
            .filter(|&s| {
                self.actors[s].battle.liveness != 0
                    && self.actors[s].battle.max_hp > 0
                    && self.actors[s]
                        .battle_monster_id
                        .and_then(|mid| self.tables.monster_catalog.get(mid))
                        .is_some_and(|d| d.seru_id.is_some())
            })
            .map(|s| s as u8)
            .collect();
        if candidates.is_empty() {
            return;
        }
        let pick = candidates[(self.next_rand() as usize) % candidates.len()];
        self.boost_shiny_stats(pick);
        self.seru.shiny_enemy_slots.insert(pick);
    }

    /// Apply the shiny +35% stat boost to one battle slot's combat stats.
    fn boost_shiny_stats(&mut self, slot: u8) {
        let pct = legaia_engine_battle::seru_learning::SHINY_DAMAGE_BONUS_PCT;
        let bump = |v: u16| (((v as u32) * (100 + pct)) / 100).min(u16::MAX as u32) as u16;
        let s = slot as usize;
        if let Some(a) = self.actors.get_mut(s) {
            a.battle.hp = bump(a.battle.hp);
            a.battle.max_hp = bump(a.battle.max_hp);
        }
        if let Some(v) = self.battle.attack.get_mut(s) {
            *v = bump(*v);
        }
        if let Some(v) = self.battle.defense.get_mut(s) {
            *v = bump(*v);
        }
        if let Some(v) = self.battle.speed.get_mut(s) {
            *v = bump(*v);
        }
    }

    /// Resolve a capture-spell roll against the monster in `target`. The
    /// effective chance scales with the monster's missing-HP fraction (full
    /// `hit_pct` only near death, zero at full HP) - mirroring retail capture,
    /// which is reliable only on a weakened Seru. On success the monster is
    /// downed (so it counts toward the wipe) and its id is logged into
    /// [`legaia_engine_battle::seru_state::SeruState::battle_captures`] for post-battle Seru learning.
    pub(in crate::world) fn resolve_capture(&mut self, target: u8, hit_pct: u8) {
        let (hp, max, monster_id, alive) = match self.actors.get(target as usize) {
            Some(a) => (
                a.battle.hp as u32,
                a.battle.max_hp as u32,
                a.battle_monster_id,
                a.battle.liveness != 0,
            ),
            None => return,
        };
        if !alive || max == 0 {
            return;
        }
        let missing = max.saturating_sub(hp);
        let effective = (hit_pct as u32 * missing / max).min(100);
        let roll = self.next_rand() % 100;
        if roll >= effective {
            return;
        }
        // Only a monster is captured. A party seat reaches here through a
        // monster cast the boot catalog resolves to the disc-free demo
        // "Reseal" (`SpellCatalog::vanilla` sits it on `0x40`, which the disc
        // names Curse, a capture-class special the catalog fill skips), and
        // downing it wrote live HP with no readout seed - an absorbing pair
        // the `0x51` gate parks on (soak: `retockin`). The roll stays drawn,
        // so the battle's rand stream is unchanged.
        let Some(id) = monster_id else {
            return;
        };
        if let Some(a) = self.actors.get_mut(target as usize) {
            a.battle.hp = 0;
            a.battle.liveness = 0;
        }
        self.seru.battle_captures.push(id);
        // A shiny enemy's capture marks the learned spell shiny (+35% damage
        // forever). Tracked in parallel; resolved in `resolve_captures`.
        if self.seru.shiny_enemy_slots.contains(&target) {
            self.seru.shiny_captures.push(id);
        }
    }

    /// Drain the monster ids captured this battle (see [`legaia_engine_battle::seru_state::SeruState::battle_captures`]).
    pub fn drain_battle_captures(&mut self) -> Vec<u16> {
        std::mem::take(&mut self.seru.battle_captures)
    }

    /// Install the master [`legaia_engine_battle::seru_learning::SeruRegistry`]. Boot wires
    /// this once; `Self::finish_battle` consults it to bank capture points.
    pub fn set_seru_registry(
        &mut self,
        registry: legaia_engine_battle::seru_learning::SeruRegistry,
    ) {
        self.seru.registry = registry;
    }

    /// Install the magic-XP threshold table from `SCUS_942.54` bytes
    /// ([`legaia_engine_battle::magic_xp::thresholds_from_scus`], the static table at
    /// `0x8007656C`). Boot wires this once; without it summon casts accrue
    /// spell XP but never level the spell up. Returns whether the table
    /// decoded.
    pub fn install_magic_xp_thresholds(&mut self, scus: &[u8]) -> bool {
        self.tables.magic_xp_thresholds =
            legaia_engine_battle::magic_xp::thresholds_from_scus(scus);
        self.tables.magic_xp_thresholds.is_some()
    }

    /// Install the seru-trade config from `SCUS_942.54` bytes (the randomizer's
    /// `--seru-trade` blob in preserved rodata). Boot wires this once from the
    /// booted disc; returns whether an *enabled* config was found. When absent
    /// or disabled, [`Self::open_seru_trade`] yields `None` and vendors don't
    /// offer trades. See [`legaia_engine_battle::seru_trade`].
    pub fn install_seru_trade_config(&mut self, scus: &[u8]) -> bool {
        self.tables.seru_trade_config =
            legaia_game_tables::seru_trade::SeruTradeConfig::from_scus(scus);
        self.tables.seru_trade_config.is_some_and(|c| c.enabled)
    }

    /// `true` when seru trading is enabled on this disc.
    pub fn seru_trade_enabled(&self) -> bool {
        self.tables.seru_trade_config.is_some_and(|c| c.enabled)
    }

    /// Open a seru-trade session at a vendor for the current party + play
    /// time. `vendor_offset` is the trader's phase into the bucket schedule
    /// (`ShopSession::vendor_bucket_offset`), so each merchant shows its own
    /// offer. `None` when seru trading isn't enabled. The host renders the
    /// returned [`legaia_engine_battle::seru_trade::SeruTradeSession`] and applies a confirmed
    /// trade via [`Self::apply_seru_trade`].
    pub fn open_seru_trade(
        &self,
        vendor_offset: u8,
    ) -> Option<legaia_engine_battle::seru_trade::SeruTradeSession> {
        let config = self.tables.seru_trade_config.filter(|c| c.enabled)?;
        Some(legaia_engine_battle::seru_trade::SeruTradeSession::open(
            config,
            vendor_offset,
            self.clock.play_time_seconds,
            &self.party.roster.members,
        ))
    }

    /// Apply a confirmed trade to the persistent roster (the spell list the next
    /// battle loads). Returns the outcome; on success the caller should
    /// [`legaia_engine_battle::seru_trade::SeruTradeSession::refresh`] its open session so the
    /// offer list reflects the new owned set.
    pub fn apply_seru_trade(
        &mut self,
        trade: &legaia_game_tables::seru_trade::OwnerTrade,
    ) -> legaia_engine_battle::seru_trade::TradeResult {
        legaia_engine_battle::seru_trade::apply_trade(&mut self.party.roster.members, trade)
    }

    /// Drain the summon-magic level-up events (`(party_slot, spell_id,
    /// new_level)`) resolved since the last drain or battle entry. The
    /// player-facing half is not this list: the same level-up raises the
    /// battle message banner (UI element `0x65`, `FUN_801e70bc`) that both
    /// hosts draw through `legaia_engine_battle_hud::battle_banner_message`. This is the
    /// event record for tests and oracles; `enter_battle` bounds it.
    pub fn drain_magic_level_ups(&mut self) -> Vec<(u8, u8, u8)> {
        std::mem::take(&mut self.seru.magic_level_ups)
    }

    /// Accrue summon spell-XP for `caster`'s cast of `spell_id` and resolve a
    /// level-up.
    ///
    /// PORT: FUN_801e70bc (summon-magic level-up check, battle overlay 0898;
    /// `ghidra/scripts/funcs/overlay_battle_action_801e70bc.txt`) - find the
    /// cast spell id in the caster record's spell-id list (`+0x13D`, bound
    /// `0x20`), compare the accrued XP (`+0x8` u32 array) against the
    /// threshold table at `0x8007656C` indexed by the spell's level byte
    /// (`+0x161` array), and bump the level (strict `threshold < xp`, level
    /// capped below 9 - kernel
    /// [`vm::battle_formulas::summon_magic_levels_up`]).
    ///
    /// `gain` is the summed per-target accrual from the damage finisher's
    /// spell-XP tail (`FUN_801ddb30`, kernel
    /// [`vm::battle_formulas::summon_spell_xp_gain`]) - the caller computes it
    /// per target hit, mirroring retail's one-finisher-call-per-hit shape.
    ///
    /// Retail re-checks the threshold once per summon return (state `0x36`),
    /// so at most one level is gained per cast - mirrored here. The leveled
    /// byte is what the next cast's magic-power stage reads
    /// ([`Self::caster_magic_power_byte`]). A level-up is recorded in
    /// [`legaia_engine_battle::seru_state::SeruState::magic_level_ups`] (the banner the retail check fires as UI
    /// element `0x65`).
    ///
    /// The special-battle word gates the accrual: the finisher's tail
    /// returns before it when `_DAT_8007BAC0 != 0` (`0x801DE450`), so an
    /// arena leg or a Ra-Seru-forbidden fight trains nothing
    /// ([`Self::special_battle_word`]); the level check after the summon
    /// still runs, on the unchanged XP. The second skip `_DAT_8007BDB8`
    /// (`0x801DE4E0`) needs no model: its one writer is the battle init's
    /// `sw zero,0xAA0(gp)` (`0x80055BD0`), so it reads `0` in every fight.
    pub(in crate::world) fn accrue_summon_spell_xp(&mut self, caster: u8, spell_id: u8, gain: u32) {
        let gain = if self.special_battle_word() != 0 {
            0
        } else {
            gain
        };
        // Inside the summon band the finisher banks the XP at the hit, but
        // the level check runs only once `0x36` has seen the stager return
        // (`jal 0x801E70BC` after the `bne v0,zero` hold at `0x801E4CB0`): the
        // banner rises after the module's last arm, not on the hit's pass. A
        // module still ticking in `0x36` banks there too.
        if matches!(self.battle_ctx.action_state, 0x32..=0x36) {
            let (c, s, g) = self
                .casting
                .pending_level_check
                .unwrap_or((caster, spell_id, 0));
            if (c, s) == (caster, spell_id) {
                // The XP itself lands now, as the finisher's tail stores it;
                // a pack spell's XP waits with the check.
                let banked = !self.expansion_casting_pack(caster, spell_id) && {
                    let char_slot = self.party_roster_slot(caster as usize);
                    self.party
                        .roster
                        .members
                        .get_mut(char_slot)
                        .is_some_and(|r| {
                            let slot = legaia_engine_battle::magic_xp::spell_slot(r, spell_id)
                                .unwrap_or(legaia_engine_battle::magic_xp::SPELL_SEARCH_BOUND);
                            legaia_engine_battle::magic_xp::add_spell_xp(r, slot, gain);
                            true
                        })
                };
                let held = if banked { g } else { g.saturating_add(gain) };
                self.casting.pending_level_check = Some((c, s, held));
                return;
            }
        }
        self.bank_summon_spell_xp(caster, spell_id, gain);
    }

    /// The level check state `0x36` runs (`FUN_801E70BC`) over the XP the
    /// band banked ([`Self::accrue_summon_spell_xp`]).
    pub(in crate::world) fn run_summon_magic_level_check(&mut self) {
        if let Some((caster, spell_id, gain)) = self.casting.pending_level_check.take() {
            // The finisher banks every roll as it lands (`0x801DE5C4`). The
            // port's fold closes the cast on the module's first hit, so what
            // the later ones earned (Swordie's second to fourth slash) is
            // still held here.
            let late = std::mem::take(&mut self.casting.module_hit_xp);
            self.bank_summon_spell_xp(caster, spell_id, gain.saturating_add(late));
        }
    }

    fn bank_summon_spell_xp(&mut self, caster: u8, spell_id: u8, gain: u32) {
        // An expansion pack spell trains its own level, not the base's.
        if self.expansion_cast_xp(caster, spell_id, gain) {
            return;
        }
        // Battle ordinal -> the occupying character's record (the XP holder).
        let char_slot = self.party_roster_slot(caster as usize);
        let thresholds = self.run_magic_thresholds();
        let Some(record) = self.party.roster.members.get_mut(char_slot) else {
            return;
        };
        // Shared accrue-then-level kernel (`magic_xp::accrue_and_level`) -
        // the same accumulator + threshold walk the pause-menu cast runs
        // (REF: FUN_800402F4); a spell the roster doesn't carry accrues
        // nothing (retail falls through with slot 0x20 and touches bytes
        // past the arrays; the engine skips).
        if let Some(up) = legaia_engine_battle::magic_xp::accrue_and_level(
            record,
            spell_id,
            gain,
            thresholds.as_ref().map(|t| t.as_slice()),
        ) {
            self.seru
                .magic_level_ups
                .push((caster, spell_id, up.new_level));
            // `sb v0,0x26(v1)` at `0x801E723C`: the level-up arm records the
            // banner element on the battle context, and the action state
            // machine's Done band reads it - the `0x50` seed takes `0x96`
            // frames instead of `0x3C`
            // (`legaia_engine_battle_vm::battle_action::done`), so the banner this
            // level-up raises is on screen long enough to read. Cleared by
            // the next `ActionSeed`, exactly as retail clears it.
            //
            // PORT: FUN_801E70BC (`0x801E7228..0x801E723C` - the UI raise +
            // the context store; the accrual/threshold half is above)
            self.battle_ctx.levelup_banner_element = LEVELUP_BANNER_ELEMENT;
            // Retail composes "<spell>'s magic level increased." into the
            // context message buffer `ctx + 0x1F9` (`FUN_801F452C`) and raises
            // screen element 0x65, whose content word the result-message
            // builder points at that buffer. The Done band's teardown unloads
            // it through `levelup_banner_element`, which retires the line.
            let spell_name = self.spell_banner_name(spell_id);
            use legaia_ui_formats::battle_ui_strings::{BattleUiLabel, named_line};
            let line = match self.battle.ui_strings.get(BattleUiLabel::MagicLevelTail) {
                Some(tail) => {
                    let caster = self
                        .party
                        .roster
                        .members
                        .get(char_slot)
                        .map(|m| m.name())
                        .unwrap_or_default();
                    named_line("", &spell_name, tail, &caster)
                }
                None => legaia_engine_battle::magic_xp::magic_level_increased_message(&spell_name),
            };
            self.battle.raise_magic_level_banner(line);
        }
    }

    /// Resolve this battle's captured monsters into Seru-learning progress.
    ///
    /// Drains [`legaia_engine_battle::seru_state::SeruState::battle_captures`] (so the list is always cleared), maps
    /// each captured monster id to its Seru id via [`crate::world::DiscTables::monster_catalog`],
    /// and banks capture points against [`legaia_engine_battle::seru_state::SeruState::log`] for every active
    /// party slot through [`legaia_engine_battle::seru_learning::record_capture`]. Any Seru
    /// that crosses its learn threshold adds its spell to the character's
    /// learned list (which [`Self::build_battle_spell_session`] then offers).
    /// Accepted outcomes are stashed in [`legaia_engine_battle::seru_state::SeruState::last_capture_outcomes`] for the
    /// host to drive the capture / learned banner. Monsters with no Seru, or
    /// any capture when the registry is empty, bank nothing.
    pub(super) fn resolve_captures(&mut self) {
        let captures = std::mem::take(&mut self.seru.battle_captures);
        // A captured expansion pack monster teaches its pack spells instead.
        let captures = self.expansion_capture_spells(captures);
        self.seru.last_capture_outcomes.clear();
        self.party.current_capture_banner = None;
        if captures.is_empty() || self.seru.registry.is_empty() {
            return;
        }
        // Capture progress banks against CHARACTERS, not battle ordinals -
        // resolve the present party to roster slots before recording.
        let party_slots: Vec<u8> = (0..self.party.party_count.clamp(1, 3))
            .map(|i| self.party_roster_slot(i as usize) as u8)
            .collect();
        let seru_ids: Vec<u16> = captures
            .iter()
            .filter_map(|&mid| self.tables.monster_catalog.get(mid).and_then(|d| d.seru_id))
            .collect();
        let mut first_accepted: Option<(u16, legaia_engine_battle::seru_learning::CaptureOutcome)> =
            None;
        for sid in seru_ids {
            let outcome = legaia_engine_battle::seru_learning::record_capture(
                &self.seru.registry,
                &mut self.seru.log,
                sid,
                &party_slots,
            );
            if outcome.accepted {
                // Retail's learn edge writes the character RECORD: the three
                // parallel spell arrays get the new id prepended at slot 0
                // (`FUN_801E92DC`). The engine's `SeruCaptureLog` list is a
                // read model beside it, so the record-side commit has to
                // happen here or a save round-trip loses the spell's own
                // level / XP slots.
                for learn in &outcome.learns {
                    if let Some(rec) = self.party.roster.members.get_mut(learn.char_slot as usize) {
                        legaia_engine_battle::magic_xp::learn_spell_prepend(rec, learn.spell_id);
                    }
                }
                if first_accepted.is_none() {
                    first_accepted = Some((sid, outcome.clone()));
                }
                self.seru.last_capture_outcomes.push(outcome);
            }
        }
        // Build the host-facing banner for the first accepted capture (a
        // single battle captures at most one Seru in practice). Names resolve
        // the Seru from the registry and the learned spell from the catalog.
        if let Some((sid, outcome)) = first_accepted {
            let seru_name = self
                .seru
                .registry
                .get(sid)
                .map(|s| s.name.clone())
                .unwrap_or_else(|| format!("Seru {sid:#04X}"));
            let spell_catalog = &self.tables.spell_catalog;
            let banner = legaia_engine_battle::seru_learning::SeruCaptureSession::new(
                seru_name,
                sid,
                outcome,
                |char_slot, spell_id| {
                    let char_name = format!("Character {}", char_slot + 1);
                    let spell_name = spell_catalog
                        .get(spell_id)
                        .map(|d| d.name.clone())
                        .unwrap_or_else(|| format!("Spell {spell_id:#04X}"));
                    (char_name, spell_name)
                },
            );
            self.party.current_capture_banner = Some(banner);
        }

        // Mark shiny: every Seru captured as shiny flags its spell shiny for
        // each eligible party character (the same set `record_capture` awards
        // points to). This persists into the save's LGX4 block and grants the
        // +35% damage on every future cast - whether or not the spell was
        // newly learned this battle (re-capturing a shiny Seru you already
        // know still upgrades it). Mirrors the retail `+0x161` high-bit flag.
        let shiny = std::mem::take(&mut self.seru.shiny_captures);
        if !shiny.is_empty() {
            let party_slots: Vec<u8> = (0..self.party.party_count.clamp(1, 3))
                .map(|i| self.party_roster_slot(i as usize) as u8)
                .collect();
            for mid in shiny {
                // Resolve to (spell_id, eligible slots) as owned data before
                // mutating the log (the registry borrow can't overlap the
                // mark_shiny &mut self).
                let resolved = self
                    .tables
                    .monster_catalog
                    .get(mid)
                    .and_then(|d| d.seru_id)
                    .and_then(|sid| self.seru.registry.get(sid))
                    .map(|seru| {
                        let elig: Vec<u8> = party_slots
                            .iter()
                            .copied()
                            .filter(|&slot| seru.can_be_learned_by(slot))
                            .collect();
                        (seru.spell_id, elig)
                    });
                if let Some((spell_id, elig)) = resolved {
                    for slot in elig {
                        self.seru.log.mark_shiny(slot, spell_id);
                    }
                }
            }
        }
    }

    /// Drain the capture outcomes from the most recently finished battle.
    /// The line hosts draw is `PartyState::current_capture_banner` (source 3
    /// of `legaia_engine_battle_hud::battle_banner_message`); this is the record behind it.
    pub fn drain_last_capture_outcomes(
        &mut self,
    ) -> Vec<legaia_engine_battle::seru_learning::CaptureOutcome> {
        std::mem::take(&mut self.seru.last_capture_outcomes)
    }
}

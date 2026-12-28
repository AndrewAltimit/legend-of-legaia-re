//! Turn order: opponent scan, round-robin fallback, and SPD-seeded initiative
//! keys.

use super::*;

/// The `+0x16E` word `FUN_801DA780` halves an initiative key for
/// (`0x801DA8F8..0x801DA914`): an exact compare, so only an actor whose
/// whole status word is the `0x1000` bit.
pub(in crate::world) const INITIATIVE_HALVING_STATUS: u16 = 0x1000;

/// The turn the initiative pick `FUN_801DABA4` made ahead of its dispatch.
///
/// Retail's pick runs the picked monster's AI on the spot (`jal 0x801E9FD4`
/// at `0x801DAF48`, then the redirect `FUN_801DB124` and the counter roll),
/// and its first pick of a round runs at the round start, at the seeder's
/// tail (`jal 0x801DABA4` at `0x801DAB80`, from `FUN_801D0748`'s `0x14`),
/// before the party enters a command. The action SM dispatches `ctx[+0x274]`
/// only at `0xFE`. The port parks both until the dispatch.
#[derive(Debug, Clone, Default)]
pub struct ParkedTurn {
    /// The round start's pick and the key it spent.
    pick: Option<(u8, u16)>,
    /// A picked monster's decided action.
    pub(crate) monster: Option<(u8, MonsterAction)>,
    /// The action end's pick (`0x50`) ran and is parked, even when it found
    /// no key left: `0x5A` must not draw again.
    picked_at_action_end: bool,
    /// The retail seat (`0..7`) of a pick whose draw landed on a spent key,
    /// until the next pick. Retail stores the draw in `ctx[+0x274]` whatever
    /// the key holds (`0x801DAD60`), and the seek-ahead selector reads that
    /// seat (`FUN_8004DA00`).
    spent_seat: Option<u8>,
    /// The strike a capture's monster had decided, `(slot, target, swings)`:
    /// it stands in for that monster's next decision
    /// ([`World::seat_decided_strike`]).
    captured: Option<(u8, u8, Vec<u8>)>,
}

impl World {
    /// One initiative pick as retail's `FUN_801DABA4` makes it: the counter
    /// latch dropped (`sw zero,0x6970(v0)` at `0x801DABB4`), the pick, and a
    /// picked monster's AI decided on the spot while both sides stand (the
    /// side scans clear `ctx[+0x276]` otherwise, `0x801DADEC` / `0x801DAE74`).
    /// Returns the pick and the key it spent.
    ///
    /// Public as the seam the retail-kernel differential drives the whole of
    /// `FUN_801DABA4` through; the battle loop reaches it through
    /// [`Self::next_turn_pick`] and the round start's park.
    pub fn initiative_pick_and_decide(&mut self) -> Option<(u8, u16)> {
        self.battle_ctx.counter_pending = 0;
        self.parked_turn.monster = None;
        // What the last pick's AI decided for its strike rides to that
        // strike's arming. A parked turn dropped unrun (a blocked monster,
        // the leader-first Run) never arms it, so the next pick starts clean:
        // the `0xB3` cut and the pre-armed swing budget belong to one pick.
        self.battle.monster_ai_state.cut_strike_stream = false;
        self.battle.monster_budget_armed = None;
        let before: Vec<u16> = self.actors.iter().map(|a| a.battle.init_key).collect();
        let pick = self.next_combatant_by_initiative()?;
        let key = before.get(usize::from(pick)).copied().unwrap_or(0);
        let pc = self.party.party_count.max(1);
        if pick >= pc && self.battle_both_sides_alive() {
            let action = self.decide_monster_turn(pick);
            let action = self.take_captured_strike(pick).unwrap_or(action);
            self.parked_turn.monster = Some((pick, action));
        }
        Some((pick, key))
    }

    /// [`Self::initiative_pick_and_decide`] in the round's execution band,
    /// where the command-flow byte reads `0xFF`: a picked party member's
    /// committed command is also re-aimed off a fallen target on the spot
    /// (`FUN_801DB124` at `0x801DAF14`, behind `lbu v1,0x6(a0)` /
    /// `bne v1,v0` at `0x801DAF04..0x801DAF0C`), whatever the member's
    /// status word, so a member who has since fallen asleep or to stone still
    /// draws the re-roll. The pick runs at state `0x50`, a whole Done band
    /// ahead of the dispatch at `0x5A`, so the draws come before every draw
    /// the band's frames make. The round start's pick (flow `0x14`) re-aims
    /// nothing: the party has not committed yet.
    ///
    /// PORT: FUN_801DABA4 (the party arm, `0x801DAEC4..0x801DAF1C`)
    pub fn initiative_pick_in_execution_band(&mut self) -> Option<(u8, u16)> {
        let picked = self.initiative_pick_and_decide();
        if let Some((pick, key)) = picked
            && key != 0
            && pick < self.party.party_count.max(1)
            && self.battle_both_sides_alive()
            && let Some(action) = self
                .battle
                .round_flow
                .pending
                .get_mut(usize::from(pick))
                .and_then(Option::take)
        {
            let action = self.redirect_pending_off_dead_target(action);
            self.battle.round_flow.pending[usize::from(pick)] = Some(action);
        }
        picked
    }

    /// The round start's pick (`FUN_801DA780`'s tail): made and parked for
    /// the round's first dispatch.
    pub(in crate::world) fn park_round_start_pick(&mut self) {
        self.parked_turn.picked_at_action_end = false;
        self.parked_turn.pick = self.initiative_pick_and_decide();
        self.seed_sideband_for_pick(self.parked_turn.pick);
    }

    /// The re-pick state `0x50` makes, once the action's damage has landed:
    /// `0x801E5C74..0x801E5D4C` counts the living, un-Stoned actors of both
    /// sides and calls `FUN_801DABA4` when any is left (its side scans then
    /// clear the seed if a side stands empty). The pick and the monster AI it runs
    /// happen here, and are parked for the dispatch that `0x5A` makes
    /// ([`Self::cycle_battle_turn`]).
    ///
    /// REF: FUN_801E295C (`0x801E5D58`, the state-`0x50` re-pick)
    pub(in crate::world) fn pick_at_action_end(&mut self) {
        use legaia_engine_battle_loop::round_flow::RoundPhase;
        if self.battle.round_flow.phase != RoundPhase::Execute {
            return;
        }
        if (0..self.actors.len() as u8).all(|i| self.actor_effectively_defeated(i)) {
            return;
        }
        self.parked_turn.pick = self.initiative_pick_in_execution_band();
        self.parked_turn.picked_at_action_end = true;
        self.seed_sideband_for_pick(self.parked_turn.pick);
    }

    /// `FUN_801DABA4`'s seed of the side-band applier stage `ctx[+0x276]`
    /// and its base slot `ctx[+0x277]`: the stage is raised to `1` on every
    /// pick, a side scanned empty drops it again (`0x801DADEC` /
    /// `0x801DAE74`), and the base is rewritten only for a pick that took a
    /// live key (`beq v0,zero,0x801DB108`), a party pick's being
    /// `(char - 1) * 3` and a monster's `record[+0x1C] * 3`.
    ///
    /// The engine's streams are resident, so the seed stands for the reads'
    /// CD time ([`Self::tick_sideband_token`]). The Done band's `0x51` floor
    /// and `0x0B` hold wait on it, which is what makes every action's
    /// fade-down `76` vsyncs at frame step `2` rather than `62`
    /// (`docs/subsystems/battle-action-exit-gates.md`).
    ///
    /// REF: FUN_801DABA4 (`0x801DAD64..0x801DAE74`, `0x801DAED4..0x801DB0F4`)
    pub(in crate::world) fn seed_sideband_for_pick(&mut self, pick: Option<(u8, u16)>) {
        if !self.battle_both_sides_alive() {
            self.battle_ctx.menu_open = 0;
            self.casting.sideband_read_left = None;
            return;
        }
        if let Some((slot, key)) = pick
            && key != 0
        {
            let party = self.party.party_count.max(1);
            self.battle_ctx.summon_frame_idx = if slot < party {
                (self.party_roster_slot(usize::from(slot)) as u8).wrapping_mul(3)
            } else {
                self.actors
                    .get(usize::from(slot))
                    .and_then(|a| a.battle_monster_id)
                    .and_then(|id| self.tables.monster_catalog.get(id))
                    .map_or(self.battle_ctx.summon_frame_idx, |d| {
                        d.readef_group.wrapping_mul(3)
                    })
            };
        }
        self.battle_ctx.menu_open = 1;
        // The read leaves from where the last voice clip or seek-ahead left the
        // head, and on a drive that takes time to seek it pays the way in. The
        // Done band waits the reads out, so a party with the load pauses
        // skipped keeps PCSX-Redux's shorter pair.
        let head = (self.toggles.battle_cd_timing
            != legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
            && !self.toggles.skip_load_holds)
            .then_some(self.battle.voice_seek_drive.lba);
        self.stand_voice_seek_head_on_sideband();
        self.casting.sideband_turn_passes = None;
        if self.toggles.battle_sideband_turn_passes && self.toggles.battle_sm_frame_cadence {
            // The applier runs after the SM on this pass and requests the
            // first slot here; its stage walk steps on later passes' starts.
            // PORT: FUN_801F12D0 (the turn seed's stage walk, on passes)
            let now = self.clock.display_frames;
            self.casting.sideband_turn_passes = Some(
                legaia_engine_battle_loop::cast_fx_state::SidebandTurnPasses {
                    slots_left: legaia_engine_battle_vm::battle_action::sideband_slot_count(
                        self.battle_ctx.summon_frame_idx,
                    ),
                    request: now,
                    seed: now,
                    sounding: None,
                    issue: None,
                    starts: [Some(now), None],
                    summon: false,
                    seek: 0,
                    head,
                    lba: legaia_engine_battle_vm::battle_action::sideband_slot_lba(
                        self.battle_ctx.summon_frame_idx,
                    ),
                    issue_late: 0,
                    frame: Some(self.battle_frame_id()),
                },
            );
            self.casting.sideband_read_left = Some(1);
            return;
        }
        self.casting.sideband_read_left = Some(
            legaia_engine_battle_vm::battle_action::sideband_turn_seed_vsyncs(
                self.battle_ctx.summon_frame_idx,
            ),
        );
    }

    /// Land a round-start pick's side-band read under a capture drive, which
    /// crosses the command band in a few ticks where a player's presses take
    /// longer than the read: across the corpus every capture past the command
    /// surfaces reads the stage `ctx[+0x276]` back at `0` (states `0x0A` to
    /// `0x0C`, flows `0x28` and `0x6E`). No game path calls it.
    pub fn land_command_band_sideband_read(&mut self) {
        use legaia_engine_battle_loop::round_flow::RoundPhase;
        if self.battle.round_flow.phase == RoundPhase::Command {
            self.battle_ctx.menu_open = 0;
            self.casting.sideband_read_left = None;
            if !self.battle.leadin_seek_unparked {
                self.park_voice_seek_head();
            }
        }
    }

    /// The action the last pick decided for the monster it picked, parked
    /// for that monster's dispatch.
    pub fn parked_monster_action(&self) -> Option<&(u8, MonsterAction)> {
        self.parked_turn.monster.as_ref()
    }

    /// The round start's parked pick, if it has not been dispatched yet.
    pub(in crate::world) fn parked_turn_pick(&self) -> Option<(u8, u16)> {
        self.parked_turn.pick
    }

    /// The seat the last pick drew off a spent key ([`ParkedTurn`]).
    pub(in crate::world) fn spent_pick_seat(&self) -> Option<u8> {
        self.parked_turn.spent_seat
    }

    /// Drop the parked pick and its decided action, so the next dispatch
    /// picks afresh. A capture seed that stands the combatants on its own
    /// initiative keys after the round start's pick calls it: the parked
    /// pick was made on keys the seed replaced.
    pub fn forget_parked_turn(&mut self) {
        self.parked_turn = ParkedTurn::default();
    }

    /// Seat the strike a capture's monster `slot` had decided, its target and
    /// swings, for the pick that next takes that monster. A capture taken over
    /// the command menu calls it: retail's round-start pick (`FUN_801DABA4`)
    /// had run the monster's AI before the menu opened.
    pub fn seat_decided_strike(&mut self, slot: u8, target: u8, swings: &[u8]) {
        self.parked_turn.captured = Some((slot, target, swings.to_vec()));
    }

    /// The seated strike of the monster just picked, in place of what its AI
    /// rolled. Any other pick drops it: it belongs to the round's first.
    fn take_captured_strike(&mut self, pick: u8) -> Option<MonsterAction> {
        let (slot, target, swings) = self.parked_turn.captured.take()?;
        if slot != pick {
            return None;
        }
        self.actors
            .get_mut(usize::from(slot))?
            .battle
            .action_category = 3;
        self.battle.monster_ai_state.cut_strike_stream = false;
        self.battle.monster_strike_budget = (swings.len() as u8).max(1);
        self.battle.monster_strike_entries = swings;
        self.battle.monster_budget_armed = Some(slot);
        Some(MonsterAction::Physical { target })
    }

    /// The next turn of the execution band: the round start's parked pick,
    /// or a fresh pick (the action SM's re-pick at `0x801E5D58`). Returns the
    /// pick and the key it spent.
    pub(in crate::world) fn next_turn_pick(&mut self) -> Option<(u8, u16)> {
        if let Some(p) = self.parked_turn.pick.take() {
            self.parked_turn.picked_at_action_end = false;
            return Some(p);
        }
        if std::mem::take(&mut self.parked_turn.picked_at_action_end) {
            return None;
        }
        self.initiative_pick_in_execution_band()
    }

    /// `ctx+0x290` - the formation advantage `FUN_80051D84` rolls at battle
    /// setup, read straight off the battle context the action SM owns.
    ///
    /// There is exactly one of these in retail and exactly one here. The
    /// initiative seeder is the only consumer of the *unlatched* copy (it
    /// zeroes the disadvantaged side's keys, `0x801DAA40`); the action SM's
    /// state `0x00` consumes it and clears it
    /// ([`legaia_engine_battle_vm::battle_action::begin_formation_arm`]).
    ///
    /// REF: FUN_80051D84
    pub fn battle_formation(&self) -> legaia_engine_battle_vm::battle_formulas::FormationAdvantage {
        legaia_engine_battle_vm::battle_formulas::FormationAdvantage::from_byte(
            self.battle_ctx.formation_advantage,
        )
    }

    /// Write `ctx+0x290`. The roll ([`Self::roll_battle_formation`]) is its
    /// only production writer; tests use it to stage an advantage.
    pub fn set_battle_formation(
        &mut self,
        advantage: legaia_engine_battle_vm::battle_formulas::FormationAdvantage,
    ) {
        self.battle_ctx.formation_advantage = advantage.to_byte();
    }

    /// `ctx+0x291` - the latched copy of [`Self::battle_formation`]. Retail's
    /// `FUN_801E295C` state `0x00` copies `+0x290` here (`0x801E2B38`, the
    /// byte's only writer) and then clears the original; this is the copy that
    /// survives the battle and the one [`World::roll_battle_escape`] reads
    /// (`0x801E7AD8`; `== 2` -> the escape compare cannot fail). Latching is
    /// what makes a pre-emptive strike affect escapes at all - clearing
    /// `+0x290` without copying it silently disables them.
    ///
    /// REF: FUN_801E791C
    pub fn battle_formation_latched(
        &self,
    ) -> legaia_engine_battle_vm::battle_formulas::FormationAdvantage {
        legaia_engine_battle_vm::battle_formulas::FormationAdvantage::from_byte(
            self.battle_ctx.formation_latched,
        )
    }

    /// Write `ctx+0x291` directly, bypassing the latch. Tests only - production
    /// reaches it through [`Self::run_round_state_zero`].
    pub fn set_battle_formation_latched(
        &mut self,
        advantage: legaia_engine_battle_vm::battle_formulas::FormationAdvantage,
    ) {
        self.battle_ctx.formation_latched = advantage.to_byte();
    }

    /// First living actor on the side opposing `attacker`. Party slots
    /// (`< party_count`) oppose the monster band (`party_count..`); monster
    /// slots oppose the party. `None` if that side is wiped.
    pub(in crate::world) fn first_living_opponent_of(&self, attacker: u8) -> Option<u8> {
        let pc = self.party.party_count.max(1);
        let n = self.actors.len() as u8;
        let (lo, hi) = if attacker < pc { (pc, n) } else { (0, pc) };
        (lo..hi).find(|&i| {
            self.actors
                .get(i as usize)
                .is_some_and(|a| a.battle.liveness != 0)
        })
    }

    /// Next living combatant after `after` in round-robin slot order across
    /// the whole actor table (party then monsters, wrapping). The no-SPD arm
    /// of [`Self::next_combatant_by_initiative`] walks the same order over
    /// the round's unspent turn tokens; this is its keyless reference, kept
    /// for the test that pins the wrap.
    #[cfg(test)]
    pub(in crate::world) fn next_living_combatant(&self, after: u8) -> Option<u8> {
        let n = self.actors.len();
        if n == 0 {
            return None;
        }
        (1..=n).find_map(|step| {
            let idx = (after as usize + step) % n;
            (self.actors[idx].battle.liveness != 0).then_some(idx as u8)
        })
    }

    /// True when at least one living battle slot carries a non-zero SPD. Gates
    /// the SPD-seeded initiative turn order on real speed data; otherwise the
    /// battle stays on the round-robin [`Self::next_living_combatant`].
    pub(in crate::world) fn any_battle_speed(&self) -> bool {
        (0..BATTLE_SLOTS).any(|i| {
            self.battle.speed[i] != 0 && self.actors.get(i).is_some_and(|a| a.battle.liveness != 0)
        })
    }

    /// `true` while any *living* actor still holds an unspent initiative key.
    /// When this goes false the round is over and the next
    /// [`Self::next_combatant_by_initiative`] reseeds - the live loop uses this
    /// as its once-per-round boundary for status ticking. Dead actors' stale
    /// keys are ignored (only living actors count), so it agrees with the
    /// reseed condition inside the selector.
    pub fn any_living_initiative_key(&self) -> bool {
        (0..BATTLE_SLOTS).any(|i| {
            self.actors
                .get(i)
                .is_some_and(|a| a.battle.liveness != 0 && a.battle.init_key != 0)
        })
    }

    /// Seed every living battle slot's initiative key; dead slots get `0`.
    ///
    /// The per-actor arithmetic is the shared kernel
    /// [`vm::battle_formulas::seed_initiative`] - the port of `FUN_801DA780`'s
    /// scoring body. This used to inline a bare `speed + rand()%(speed/2+1) + 1`,
    /// which is the *aliased* `overlay_0897_801e23ec` reading of the seeder and
    /// drops three terms the battle-resident routine actually applies: the
    /// wounded-HP bonus, the Slow halving, and the `+0xF4` always-act-first /
    /// always-act-last ability arms. Everything now goes through the kernel so
    /// there is one implementation to be right.
    ///
    /// After the per-slot sweep the `ctx+0x290` side lockout
    /// ([`vm::battle_formulas::apply_side_lockout`]) zeroes the disadvantaged
    /// side's keys, so a back attack costs the party its whole first round and
    /// a pre-emptive strike costs the monsters theirs.
    ///
    /// PORT: FUN_801DA780 (the slot sweep + lockout; per-actor scoring in
    /// `battle_formulas::seed_initiative`)
    pub fn reseed_initiative(&mut self) {
        use legaia_engine_battle_vm::battle_formulas::{
            InitiativeActor, initiative_roll_modulus, seed_initiative,
        };
        let party_count = self.party.party_count as usize;
        if !self.any_battle_speed() {
            // No SPD anywhere (the synthetic catalog, the disc-free tests):
            // there is nothing to roll, so every living slot gets one flat
            // turn token and no RNG is drawn. The pick
            // ([`Self::next_combatant_by_initiative`]) walks these in slot
            // order, which keeps the historical round-robin cadence while
            // still giving the battle retail's round boundary.
            for i in 0..BATTLE_SLOTS {
                if let Some(a) = self.actors.get_mut(i) {
                    a.battle.init_key = u16::from(a.battle.liveness != 0);
                }
            }
            self.apply_engine_side_lockout();
            return;
        }
        for i in 0..BATTLE_SLOTS {
            // The sweep skips an empty seat, not a fallen one (`0x801DA7C0`
            // tests the seat bytes): a fallen actor draws its roll like any
            // other, and the pick passes it over on its HP.
            let seated = self
                .actors
                .get(i)
                .is_some_and(|a| a.battle.max_hp != 0 || a.battle.liveness != 0);
            if !seated {
                if let Some(a) = self.actors.get_mut(i) {
                    a.battle.init_key = 0;
                }
                continue;
            }
            let is_party = i < party_count;
            let actor = InitiativeActor {
                speed: self.battle.speed[i],
                hp: self.actors[i].battle.hp,
                max_hp: self.actors[i].battle.max_hp,
                is_party,
                // `lhu v1,0x16e` / `li v0,0x1000` / `bne` at
                // `0x801DA8F8..0x801DA900`: the whole word must equal
                // `0x1000`, so the halving reaches an actor carrying that
                // bit and nothing else.
                cursed: self.raw_status_word(i as u8) == INITIATIVE_HALVING_STATUS,
                // The `+0xF4` ability word only applies to party slots (retail
                // gates the whole arm on `slot < 3`); monsters pass 0.
                ability_bits: if is_party {
                    self.initiative_ability_bits(i)
                } else {
                    0
                },
            };
            let roll = (self.next_rand() % initiative_roll_modulus(actor.speed)) as u16;
            let key = seed_initiative(&actor, roll);
            if let Some(a) = self.actors.get_mut(i) {
                a.battle.init_key = key;
            }
        }
        self.apply_engine_side_lockout();
        self.apply_scripted_initiative();
    }

    /// The two fights with a written order, after the lockout
    /// (`0x801DAA88..0x801DAB7C`, keyed on the battle's first monster byte):
    /// Cort's final form `0xB4` takes round one outright, and Tetsu's spar `0x4F`
    /// plays the lead's turn first for its first three rounds and Tetsu's first on
    /// the fourth, whatever the rolls said.
    ///
    /// PORT: FUN_801DA780 (`0x801DAA88..0x801DAB7C`, the scripted orders)
    fn apply_scripted_initiative(&mut self) {
        let round = self.battle_mode();
        let first_monster = usize::from(self.party.party_count);
        let keys = match (self.battle_first_monster_byte(), round) {
            (0xB4, 0) => (None, Some(30000)),
            (0x4F, 0..=2) => (Some(2), Some(1)),
            (0x4F, 3) => (Some(1), Some(2)),
            _ => (None, None),
        };
        if let (Some(k), Some(a)) = (keys.0, self.actors.get_mut(0)) {
            a.battle.init_key = k;
        }
        if let (Some(k), Some(a)) = (keys.1, self.actors.get_mut(first_monster)) {
            a.battle.init_key = k;
        }
    }

    /// The `ctx+0x290` side lockout over the engine's compacted seating - the
    /// tail of [`Self::reseed_initiative`], shared by its SPD and no-SPD arms.
    fn apply_engine_side_lockout(&mut self) {
        // `ctx+0x290` side lockout - read the *unlatched* copy, as retail does.
        //
        // `battle_formulas::apply_side_lockout` splits the sides at the fixed
        // retail boundary (party `0..=2`, monsters `3..=6`), because retail
        // always reserves three party slots even for a one- or two-member
        // party. The engine **compacts** instead: `enter_battle` seats the
        // first monster at `party_count`, so slot 1 can be a monster. Applying
        // the fixed split here would lock out the wrong side for any party
        // smaller than three, so the side test is taken from `party_count`.
        // The kernel stays the retail-layout reference; this is the engine's
        // seating adapter, not a different rule.
        let lockout = self.battle_formation();
        let party_count = self.party.party_count as usize;
        for slot in 0..BATTLE_SLOTS {
            let locked = match lockout {
                legaia_engine_battle_vm::battle_formulas::FormationAdvantage::None => false,
                // Back attack: the monsters got the drop, the party sits out.
                legaia_engine_battle_vm::battle_formulas::FormationAdvantage::BackAttack => {
                    slot < party_count
                }
                // Pre-emptive strike: the party got the drop.
                legaia_engine_battle_vm::battle_formulas::FormationAdvantage::Preemptive => {
                    slot >= party_count
                }
            };
            if locked && let Some(a) = self.actors.get_mut(slot) {
                a.battle.init_key = 0;
            }
        }
    }

    /// The character record's `+0xF4` ability bitfield for a party battle slot -
    /// the word `FUN_801DA780` tests for the always-act-first / always-act-last
    /// passives ([`vm::battle_formulas::InitiativeAbility`]). Unresolvable slots
    /// carry no bits.
    fn initiative_ability_bits(&self, slot: usize) -> u32 {
        let Some(member) = self.party.roster.members.get(self.party_roster_slot(slot)) else {
            return 0;
        };
        let bits = member.ability_bits();
        u32::from_le_bytes([bits[0], bits[1], bits[2], bits[3]])
    }

    /// Seed the battle's initiative keys at setup: every living actor gets a
    /// key and **none is consumed**, so round 1's first turn is picked by the
    /// same max-key selector ([`Self::next_combatant_by_initiative`], the port
    /// of `FUN_801DABA4`) that picks every later turn. No-op (keys left at `0`)
    /// when no SPD is present, leaving the battle on the round-robin fallback.
    ///
    /// This used to zero slot 0's key here, which handed slot 0 the opening
    /// turn of every battle in the game regardless of SPD: the party's fastest
    /// member could not open ahead of Vahn, no monster could ever act first,
    /// and a rolled **back attack** - whose entire effect is that the monsters
    /// get the drop - still opened on the party, because the side lockout only
    /// zeroed keys that slot 0's hand-arm had already bypassed.
    pub fn seed_battle_initiative(&mut self) {
        if !self.any_battle_speed() {
            return;
        }
        self.reseed_initiative();
    }

    /// Roll this battle's formation advantage into
    /// [`Self::battle_formation`] (`ctx+0x290`), the port of `FUN_80051D84`'s
    /// caller side. Both sides' mean SPD is compared with a random spread and
    /// the winner still has to pass a rarity gate; see
    /// [`vm::battle_formulas::roll_formation_advantage`] for the arithmetic.
    ///
    /// The Guardian Ring / Sentinel-class `+0xF8` bits
    /// ([`vm::battle_formulas::FormationAbility`]) fold from the living party
    /// members, matching the escape roll's fold.
    ///
    /// The map-gated scripted ambush arm (monster ids `0x3D..=0x3F` on maps
    /// `0x0C` / `0x15`) reads the loaded scene's define
    /// ([`legaia_engine_battle_loop::battle_state::BattleState::map_id`]); the unconditional
    /// `monster_id == 0xA7` arm needs none.
    ///
    /// PORT: FUN_80051D84 (the caller side; arithmetic in
    /// `battle_formulas::roll_formation_advantage`)
    pub fn roll_battle_formation(
        &mut self,
        formation: &legaia_engine_battle::monster_catalog::FormationDef,
    ) {
        use legaia_engine_battle_vm::battle_formulas::{FormationInputs, roll_formation_advantage};
        let party_n = (self.party.party_count as usize).min(self.actors.len());
        let party_spd: Vec<u16> = (0..party_n)
            .filter(|&i| self.actors[i].battle.liveness != 0)
            .map(|i| self.battle.speed.get(i).copied().unwrap_or(0))
            .collect();
        let enemy_spd: Vec<u16> = (party_n..self.actors.len())
            .filter(|&i| self.actors[i].battle.liveness != 0)
            .map(|i| self.battle.speed.get(i).copied().unwrap_or(0))
            .collect();
        let mut ability_bits = 0u32;
        for slot in 0..party_n {
            if self.actors[slot].battle.liveness == 0 {
                continue;
            }
            if let Some(member) = self.party.roster.members.get(self.party_roster_slot(slot)) {
                let b = member.ability_bits();
                ability_bits |= u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
            }
        }
        let inputs = FormationInputs {
            ability_bits,
            monster_id: formation
                .slots
                .first()
                .map(|s| s.monster_id as u8)
                .unwrap_or(0),
            map_id: self.battle.map_id as u16,
        };
        // The score inputs are owned locals, so the RNG closure can hold the
        // only borrow of `self` - draws stay on the shared determinism stream.
        let mut rand = || self.next_rand();
        let rolled = roll_formation_advantage(&party_spd, &enemy_spd, &inputs, &mut rand);
        let rolled = self.battle.formation_seed.take().unwrap_or(rolled);
        self.set_battle_formation(rolled);
        self.battle.special_word =
            legaia_engine_battle_vm::battle_formulas::formation_roll_special_word(
                self.battle.special_word,
                &inputs,
            );
    }

    /// Flow state `0x0A`'s battle-open reads of the **unlatched** formation
    /// byte: the formation banner and the enemy-name banner's hold.
    ///
    /// This no longer latches. Retail's action SM reaches state `0x00` only
    /// from the flow's `0xFE` arm (`FUN_801D0748`, `0x801D3224` - the corpus'
    /// one writer of `ctx[7] = 0`), which the commit confirm's Begin
    /// (`0x801D31AC`) or the round-one back-attack jump reaches - so the latch
    /// runs after round one's commands, not at battle open, and again every
    /// round after ([`Self::run_round_state_zero`]). Everything that reads the
    /// byte before that point - the seeder's side lockout (`0x801DAA40`), the
    /// back-attack jump (`0x0B`), these banners - reads `+0x290` itself.
    ///
    /// REF: FUN_801D9D3C
    pub(in crate::world) fn open_battle_formation(&mut self) {
        // Flow state `0x0A`: the enemy-name banner and its `ctx[+0x6D6]` hold,
        // whose length reads the unlatched copy. The formation banner, chosen
        // from the same copy, comes up as the state's pass runs
        // (`World::step_battle_intro_lead`); nothing clears the byte before
        // then, since the latch runs at round one's `0xFE`.
        self.arm_battle_intro_names();
    }

    /// The action SM's state `0x00` as retail runs it **once per round**, at
    /// the round's `0xFE` - [`vm::battle_action::round_state_zero`]: the
    /// delegated auto-fill leg of `FUN_801F0450`, then the formation arm
    /// (turn-cursor seed from `+0x290`, latch into `+0x291`, clear).
    ///
    /// It runs before the round's first action, so a Run committed in round
    /// one rolls its escape (at dispatch) against the latched pre-emptive
    /// strike, and round two's pass copies the cleared byte, ending it. A
    /// no-op when a Begin already ran the pass this round (a battle staged by
    /// `World::enter_battle` alone steps its parked Begin first);
    /// [`Self::end_battle_round`] re-arms it.
    ///
    /// REF: FUN_801E295C (state 0x00; the kernel carries the `PORT:` tag)
    /// REF: FUN_801D0748 (the `0xFE` arm that writes `ctx[7] = 0`)
    pub fn run_round_state_zero(&mut self) {
        let mut ctx = self.battle_ctx.clone();
        let mut host = crate::world::vm_hosts::BattleHostImpl { world: self };
        legaia_engine_battle_vm::battle_action::round_state_zero(&mut host, &mut ctx);
        self.battle_ctx = ctx;
    }

    /// Queue the battle-open formation banner - `Ambushed!` or the
    /// `surprised the enemy` line - onto the shared battle message box.
    ///
    /// Retail draws it in flow state `0x0A` from `FUN_801D9D3C`'s
    /// `ctx[+0x290]` arm (`0x801DA234`), holds it for the `ctx[+0x6D6]` intro
    /// timer, and then lets the round start. The port re-hosts that as one
    /// self-dismissing box on the battle message queue, which is retail's own
    /// single-box surface (`ctx[+0x6B2]`); the loop parks on it exactly as it
    /// parks on the intro timer.
    ///
    /// An ordinary formation queues nothing, which is retail's own skip.
    ///
    /// PORT: FUN_801D9D3C (the `ctx+0x290` banner arm; the party-plate layout
    /// stays with the HUD)
    pub fn raise_battle_open_banner(&mut self) {
        use legaia_engine_battle_menus::battle_open::{
            BANNER_BOX_STYLE, BANNER_FRAMES, FormationBanner,
        };
        let second = match self.party.party_count {
            0 | 1 => 0,
            _ => self.party_roster_slot(1) as u8 + 1,
        };
        let Some(banner) = FormationBanner::for_formation(self.battle_formation(), second) else {
            return;
        };
        // Retail substitutes the *leader's* name, not the acting member's:
        // the operand it writes after the `0xC1` token is
        // `DAT_8007BD10[0] - 1`.
        let leader = self
            .party
            .roster
            .members
            .get(self.party_roster_slot(0))
            .map(|m| m.name())
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| "The party".to_string());
        let template = self
            .battle
            .ui_strings
            .get(banner.disc_label())
            .map(str::to_string);
        let group = self.battle.next_battle_tutorial_group();
        // It leaves with the names (`BattleState::open_banner_group`).
        self.battle.open_banner_group = Some(group);
        self.battle.tutorial_boxes.push_back(
            legaia_engine_battle_menus::battle_flow::ActiveTutorialBox {
                text: banner.line(&leader, template.as_deref()),
                style: BANNER_BOX_STYLE,
                waits_for_input: false,
                frames_remaining: BANNER_FRAMES,
                group,
                any_press_dismisses: false,
                placed: None,
                stands: false,
            },
        );
    }

    /// Next combatant by SPD-seeded initiative - the port of
    /// `recompute_battle_order` (`FUN_801daba4`). Returns the actor with the
    /// highest current initiative key, consuming that actor's key so the next
    /// pick moves on - retail consumes it at the action SM's `0x0C` dispatch
    /// (`sh zero,0x16c(s3)` at `0x801E2CDC`), and the engine dispatches on the
    /// same call, so the two are one seam.
    ///
    /// **The dead-slot sweep** (`0x801DABD0..0x801DAC74`) runs first, over
    /// every seat: a combatant with no HP that still holds an unspent key
    /// (`lhu 0x14c` / `lhu 0x16c` tests at `0x801DABD8` / `0x801DABE8`) has
    /// the key zeroed (`0x801DABF8`), its Spirit gauge `+0x170` clamped to
    /// `100` (`sltiu v0,v0,0x65` at `0x801DAC0C`), and - if it had committed an
    /// item (`+0x1DE == 1`) - the item handed back to the bag
    /// (`FUN_800421D4(+0x1DF, 1)` at `0x801DAC54..0x801DAC58`) and the category
    /// byte cleared (`0x801DAC68`). A member who used an item and died before
    /// acting keeps the item. The same arm bumps the round-skip count
    /// `ctx[+0x25]` (`0x801DAC2C..0x801DAC38`, `battle_ctx.round_skip`), which
    /// the action SM's end-of-action bound subtracts from the seated count.
    ///
    /// **The pick** (`0x801DAC7C..0x801DAD60`) builds retail's tie list, which
    /// is not a plain list of the tied seats: it starts as `[0]` with the
    /// running maximum at seat 0's key, and each later seat that **raises** the
    /// maximum resets the list to `[s]` *and then* matches it, appending `s`
    /// again. So a maximum first set by a seat above 0 sits in the list twice
    /// and wins `2 / (ties + 2)` of the `rand % (count + 1)` draw rather than an
    /// even share, while a maximum held by seat 0 draws evenly; the compare is
    /// mixed-sign, so a key of `0x8000` or more never wins. `None` once the
    /// draw lands on a spent key: that is the round's end, and it is the
    /// caller's to close (retail's `0x5A` bound test -> `0xFF` -> `0x14`); the
    /// keys are re-seeded by the *round start* (`FUN_801DA780` from
    /// `FUN_801D0748`'s `0x14` arm, `0x801D0ED8`), never by the pick itself.
    /// The draw is taken on every pick, the round-end one included, as
    /// retail takes it before it learns the maximum was zero. A battle with no
    /// SPD walks its flat turn tokens in slot order after the last acting
    /// actor - the historical round-robin.
    ///
    /// PORT: FUN_801DABA4
    pub(in crate::world) fn next_combatant_by_initiative(&mut self) -> Option<u8> {
        use legaia_engine_battle_loop::round_flow::PendingPartyAction;
        self.parked_turn.spent_seat = None;
        // The dead-slot sweep.
        for i in 0..BATTLE_SLOTS {
            let Some(a) = self.actors.get_mut(i) else {
                continue;
            };
            if a.battle.liveness != 0 || a.battle.init_key == 0 {
                continue;
            }
            a.battle.init_key = 0;
            a.battle.spirit_gauge = a.battle.spirit_gauge.min(100);
            // `ctx[+0x25]`: one more combatant out of this round unacted.
            self.battle_ctx.round_skip = self.battle_ctx.round_skip.saturating_add(1);
            if a.battle.action_category
                == legaia_engine_battle_vm::battle_action::ActionCategory::Item.as_byte()
            {
                a.battle.action_category = 0;
                if let Some(Some(PendingPartyAction::Item { item_id, .. })) =
                    self.battle.round_flow.pending.get_mut(i).map(Option::take)
                {
                    let _ = self.party.inventory.add(item_id, 1);
                }
            }
        }
        // Every seat down (the sweep has spent every key): retail's pick still
        // walks the keys and draws its tie roll (`jal 0x80056798` at
        // `0x801DAD0C`) before it learns the round is over, so the port takes
        // the keyed pick too rather than the no-SPD walk, which draws nothing.
        let anyone_standing = self
            .actors
            .iter()
            .take(BATTLE_SLOTS)
            .any(|a| a.battle.liveness != 0);
        if !self.any_battle_speed() && anyone_standing {
            // Flat turn tokens, walked in slot order from the round's start
            // (party first, then monsters) - see `RoundFlow::flat_walk_last`.
            let n = self.actors.len().min(BATTLE_SLOTS);
            let start = self
                .battle
                .round_flow
                .flat_walk_last
                .map_or(0, |last| usize::from(last) + 1);
            let pick = (start..n).find(|&i| {
                let a = &self.actors[i].battle;
                a.liveness != 0 && a.init_key != 0
            })?;
            self.actors[pick].battle.init_key = 0;
            self.battle.round_flow.flat_walk_last = Some(pick as u8);
            return Some(pick as u8);
        }
        // The pick walks retail's seven pool seats, so with a party of one or
        // two the empty party seats sit in the walk between the party and
        // the monsters, as their zero keys do in retail's. A live maximum
        // resets the list past them, so they only reach the draw beside a
        // key of `0x8000` or more, which the next seat walked beats.
        let seats = self.battle_seat_map();
        let keys: Vec<u16> = (0..PICK_SEATS as u8)
            .map(|r| {
                seats
                    .engine(r)
                    .and_then(|e| self.actors.get(usize::from(e)))
                    .map_or(0, |a| a.battle.init_key)
            })
            .collect();
        let seat = initiative_tie_pick(|i| keys[i], || self.next_rand());
        if keys[usize::from(seat)] == 0 {
            self.parked_turn.spent_seat = Some(seat);
            return None;
        }
        let pick = seats.engine(seat)?;
        if let Some(a) = self.actors.get_mut(pick as usize) {
            a.battle.init_key = 0; // consume this turn
        }
        Some(pick)
    }
}

/// The seats `FUN_801DABA4`'s loops walk: the seven actor-table entries
/// (`sltiu v0,s0,0x7` at `0x801DAC70` / `0x801DAD00`).
const PICK_SEATS: usize = 7;

/// `FUN_801DABA4`'s maximum-and-tie pick over the seats' initiative keys
/// (see [`World::next_combatant_by_initiative`]), from the bytes
/// (`0x801DAC7C..0x801DAEF4`):
///
/// - The running maximum starts at seat 0's key and the list at `[0]`. Each
///   later seat whose key beats it resets the list to `[s]` and then matches
///   it, appending `s` again; each seat equal to it is appended.
/// - The compare is **mixed-sign**: the maximum is sign-extended
///   (`sll` / `sra` at `0x801DACA4` / `0x801DACAC`), the candidate
///   zero-extended (`lhu` at `0x801DACA8`). A key of `0x8000` or more is
///   taken as the maximum and then never equals itself, so it is not
///   appended, and the next seat walked beats it.
/// - The draw `rand % (count + 1)` is taken whatever the keys hold
///   (`jal 0x80056798` at `0x801DAD0C`), and the result is stored into
///   `ctx[+0x274]` with `ctx[+0x276] = 1` unconditionally
///   (`0x801DAD60` / `0x801DAD6C`). The live-key test at `0x801DAEEC`
///   (`lhu v0,0x16c(v0); beq v0,zero,0x801DB108`) only skips the pick's
///   tail - the monster AI pick and the camera-variant word - and the action
///   SM's turn start takes `ctx[+0x274]` without a key test
///   (`0x801E2C50`). Retail ends a round on the turn count instead
///   (`ctx[+0x1A]` against `ctx[+0x00] + ctx[+0x01] - ctx[+0x25]` at
///   `0x801E679C..0x801E67C8`), so a draw that lands on a spent seat while
///   turns remain is a turn: a second action, or a void turn on an empty
///   seat (the Speed-overflow glitch). The engine returns `None` there and
///   ends the round on it - see `docs/reference/glitches/items-and-equipment.md`
///   for where the two part.
///
/// Returns the drawn seat; a spent one (key `0`) is the round's end.
fn initiative_tie_pick(key: impl Fn(usize) -> u16, mut rand: impl FnMut() -> u32) -> u8 {
    let mut best = key(0);
    let mut list = [0u8; PICK_SEATS + 1];
    let mut count = 0usize;
    for s in 1..PICK_SEATS {
        let k = key(s);
        if i32::from(best as i16) < i32::from(k) {
            best = k;
            count = 0;
            list[0] = s as u8;
        }
        if i32::from(best as i16) == i32::from(k) {
            count += 1;
            list[count] = s as u8;
        }
    }
    list[rand() as usize % (count + 1)]
}

#[cfg(test)]
mod tie_pick_tests {
    use super::*;

    fn keys(k: &[u16]) -> impl Fn(usize) -> u16 + '_ {
        move |i| k.get(i).copied().unwrap_or(0)
    }

    #[test]
    fn a_maximum_raised_above_seat_zero_sits_in_the_list_twice() {
        // Seats 2 and 5 tie at 9: the list is [2, 2, 5] and the draw is mod 3.
        let k = [1, 3, 9, 0, 4, 9];
        let picks: Vec<u8> = (0..3)
            .map(|r| initiative_tie_pick(keys(&k), || r))
            .collect();
        assert_eq!(picks, [2, 2, 5]);
    }

    #[test]
    fn a_maximum_held_by_seat_zero_draws_evenly() {
        let k = [9, 3, 9];
        let picks: Vec<u8> = (0..2)
            .map(|r| initiative_tie_pick(keys(&k), || r))
            .collect();
        assert_eq!(picks, [0, 2]);
    }

    #[test]
    fn every_key_spent_ends_the_round_on_a_drawn_seat() {
        let mut draws = 0;
        assert_eq!(
            initiative_tie_pick(keys(&[0, 0, 0]), || {
                draws += 1;
                3
            }),
            3
        );
        assert_eq!(draws, 1, "retail draws before it learns every key is spent");
    }

    /// The round start picks: a picked monster's action is decided there,
    /// its key spent, and the execution band's first turn is that pick.
    #[test]
    fn the_round_start_pick_decides_a_monster_ahead_of_the_commands() {
        let mut w = World::new();
        w.enter_battle(1, 1);
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        for (i, (speed, key)) in [(10u16, 5u16), (90, 50)].into_iter().enumerate() {
            w.battle.speed[i] = speed;
            w.actors[i].battle.hp = 100;
            w.actors[i].battle.max_hp = 100;
            w.actors[i].battle.liveness = 1;
            w.actors[i].battle.init_key = key;
        }
        w.park_round_start_pick();
        assert!(matches!(w.parked_turn.monster, Some((1, _))));
        assert_eq!(w.actors[1].battle.init_key, 0, "the pick spends its key");
        assert_eq!(w.next_turn_pick(), Some((1, 50)), "the band opens on it");
        assert_eq!(w.actors[0].battle.init_key, 5);
    }

    fn two_seat_battle(keys: [u16; 2]) -> World {
        let mut w = World::new();
        w.enter_battle(1, 1);
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        for (i, key) in keys.into_iter().enumerate() {
            w.battle.speed[i] = 50;
            w.actors[i].battle.hp = 100;
            w.actors[i].battle.max_hp = 100;
            w.actors[i].battle.liveness = 1;
            w.actors[i].battle.init_key = key;
        }
        w
    }

    /// A strike a capture had decided stands in for the round start's
    /// decision: the monster's own turn opens the band on the capture's
    /// swings.
    #[test]
    fn a_captures_decided_strike_opens_the_round() {
        let mut w = two_seat_battle([28, 42]);
        w.seat_decided_strike(1, 0, &[7, 9, 9]);
        w.park_round_start_pick();
        assert_eq!(w.next_turn_pick(), Some((1, 42)));
        assert_eq!(
            w.parked_turn.monster,
            Some((1, MonsterAction::Physical { target: 0 }))
        );
        assert_eq!(w.battle.monster_budget_armed, Some(1));
        assert_eq!(w.battle.monster_strike_entries, [7, 9, 9]);
        assert_eq!(w.actors[0].battle.init_key, 28);
    }

    /// A lone hero's pre-emptive round: the seed leaves only the hero's key
    /// and the round start's pick spends it. Execution must open on that
    /// parked pick, not reseed the locked-out monster a key of its own.
    #[test]
    fn a_parked_pick_that_spent_the_last_key_is_not_reseeded() {
        let mut w = two_seat_battle([40, 0]);
        w.park_round_start_pick();
        assert!(
            !w.any_living_initiative_key(),
            "the pick spent the only key"
        );
        w.begin_round_execution();
        assert_eq!(
            w.actors[1].battle.init_key, 0,
            "the locked-out monster gains no key at execution"
        );
    }

    /// The `0xB3` strike cut and the pre-armed swing budget belong to the
    /// pick that decided them: a parked turn dropped unrun leaves neither for
    /// the next pick's strike.
    #[test]
    fn a_dropped_turn_leaves_no_strike_cut_for_the_next_pick() {
        let mut w = two_seat_battle([40, 0]);
        w.battle.monster_ai_state.cut_strike_stream = true;
        w.battle.monster_budget_armed = Some(1);
        assert_eq!(w.initiative_pick_and_decide(), Some((0, 40)));
        assert!(!w.battle.monster_ai_state.cut_strike_stream);
        assert_eq!(w.battle.monster_budget_armed, None);
    }

    #[test]
    fn a_key_of_0x8000_or_more_never_wins() {
        // Seat 1's 0x9000 becomes the maximum, matches nothing (sign-extended
        // against its own zero-extension), and seat 2's 5 beats it.
        let k = [3, 0x9000, 5];
        assert_eq!(initiative_tie_pick(keys(&k), || 0), 2);
        // Held by seat 0, it loses to the first seat walked.
        let k = [0x9000, 1, 0];
        assert_eq!(initiative_tie_pick(keys(&k), || 0), 1);
    }
}

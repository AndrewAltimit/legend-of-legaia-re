//! The battle round: turn cycling, round begin / end and execution, party
//! command commit and confirm, turn dispatch, dead-target redirects, the
//! round-open prompt and the basic attack.

use super::*;

/// The command ring's refusal mask `0xF84` (`FUN_801DBA04` / `FUN_801DB81C`):
/// Stone `0x4`, the delegation group `0x380`, Numb `0x400` and Sleep `0x800`.
/// A member it refuses commits nothing, so unless the round's delegated fill
/// took the seat (Rage) its turn has no command of its own.
const NO_COMMAND_STATUS_BITS: u16 = 0x0F84;

/// SM passes from the round's last `0x51` exit to the next round's `0x14`
/// pick and its `0x1E` prompt, at the least: the `0x5A` pass, the `0xFF` arm
/// that stores the flow byte `0x14` (`0x801E67F0..0x801E67F4`), and the
/// first pass with the byte at `0x14`. That pass dispatches only once the
/// menu SM's glide gate opens (`BattleState::step_pass_glide_gate`): the
/// Done band's closing glides, launched once `ctx[+0x6D8]` is under `0xC`,
/// land on or a pass either side of the `0xFF` pass, so at a cadence that
/// drops from `3` to `2` across the band they hold `0x14` one pass
/// (`chitei2_kemaro_v2_pre_lava_breath`: `0x5A`, `0xFF`, one gated pass at
/// `0x14` returning `1`, then the dispatch; `capture`).
///
/// REF: FUN_801E295C (states `0x5A` / `0xFF`), FUN_801D0748 (`0x14`)
pub(in crate::world) const ROUND_BOUNDARY_FRAMES: u8 = 3;

/// The caster MP the cast-sequence film's inject writes (`LEGAIA_MP_TOPUP`'s
/// default in `scripts/pcsx-redux/autorun_cast_sequence.lua`): the figure an
/// unpaid seed ([`BattleState::seed_mp_unpaid`](legaia_engine_battle_loop::battle_state::BattleState::seed_mp_unpaid))
/// seats on its caster. A harness seat.
const FILM_INJECT_MP: u16 = 999;

/// Spirit an [`InflightArtSeed`](legaia_engine_battle_loop::battle_state::InflightArtSeed)
/// grants its caster: the 99 a Miracle Art costs covers every string.
const ART_SEED_SPIRIT: u16 = 99;
/// The HP floor a dispatched art seed (and the art and magic pages'
/// showcase cast, [`World::floor_showcase_monster_hp`]) gives every monster,
/// so that a chain's later strikes - or a cast's hits - have something to
/// land on and the fight outlives the action it was opened for.
const ART_SEED_MONSTER_HP: u16 = 60_000;

impl World {
    /// Raise every standing monster's HP (and its maximum) to the art seed's
    /// floor. The art seed applies it at its own dispatch; the art and magic
    /// pages' showcase applies it to a seeded cast too, so a level-99 spell
    /// does not end the fight it was opened to show. A debug seam: no game
    /// path calls it, and the retail comparison's cast seed does not.
    pub fn floor_showcase_monster_hp(&mut self) {
        let party_count = usize::from(self.party.party_count.max(1));
        for a in self.actors.iter_mut().skip(party_count) {
            if a.battle.liveness == 0 {
                continue;
            }
            a.battle.max_hp = a.battle.max_hp.max(ART_SEED_MONSTER_HP);
            a.battle.hp = a.battle.hp.max(ART_SEED_MONSTER_HP);
        }
    }

    /// Turn cycling for the live loop - retail's round machine, keyed on the
    /// action SM idling at `EndOfAction`.
    ///
    /// The round has two bands ([`legaia_engine_battle_loop::round_flow::RoundPhase`]) that
    /// never overlap. In the **command band** the flow SM owns the frame and
    /// this does nothing: the command tick walks the party through their
    /// rings and [`Self::begin_round_execution`] hands the round over once the
    /// last member commits. In the **execution band** every idle is a pick:
    /// the highest unspent initiative key acts next, party or monster, a party
    /// member dispatching the command it committed
    /// ([`Self::dispatch_pending_party_action`]) and a monster its AI pick.
    /// When no key is left the round ends (`0xFF`: the mode-counter bump +
    /// the `0x400` waker) and the next one opens (`0x14`: the actor sweep,
    /// the key re-seed, the DoT tick, `Begin | Run`).
    ///
    /// Extracted so every site that PARKS the SM at `EndOfAction` mid-tick
    /// (the spell / Spirit arms and the monster cast fold, which run in a
    /// tick that returns before the step) can claim the turn in the same
    /// tick. The SM's own `end_of_action` handler otherwise steps
    /// `EndOfAction -> PreActionWait -> ActionSeed` on the NEXT tick and
    /// re-seeds the same actor's **stale** action bytes - the shape that
    /// made every Spirit guard and every spell cast grant its actor a free
    /// bonus attack off the battle-entry queue (caught by the
    /// `seru_cast_magic_xp_ladder` test).
    ///
    /// REF: FUN_801D0748 (states `0x14` / `0x6E` / `0xFE`)
    /// REF: FUN_801E295C (the `0x5A` re-pick and the `0xFF` round end at
    /// `0x801E67E8`)
    pub(in crate::world) fn cycle_battle_turn(&mut self) {
        use legaia_engine_battle_loop::round_flow::RoundPhase;
        use legaia_engine_battle_vm::battle_action::ActionState;
        if self.battle_ctx.action_state != ActionState::EndOfAction.as_byte() {
            return;
        }
        // Only cycle while BOTH sides still have a living member - if either
        // side is wiped we leave the SM at EndOfAction so its liveness scan
        // resolves the wipe into BattleComplete next step. A petrified actor
        // counts as defeated (Stone), so it doesn't keep its side "alive" - a
        // fully-petrified party is a wipe, not a stuck loop.
        if !self.battle_both_sides_alive() {
            return;
        }
        match self.battle.round_flow.phase {
            // The flow SM owns the frame; the command tick advances it.
            RoundPhase::Command => {}
            // Battle entry without the formation path (`World::enter_battle`
            // alone, or a host that staged the SM by hand): the first idle is
            // the first round start.
            RoundPhase::Open => self.begin_battle_round(),
            RoundPhase::Execute => {
                // A summon a boss's mid-round phase change raised takes its
                // seat here, between two actors' turns - the same seam a
                // wipe's wave arrives on - rather than at the next round's
                // start. It holds no initiative key, so it first acts next
                // round (never without a scripted pack monster).
                self.expansion_seat_summons();
                let pick = if std::mem::take(&mut self.battle.round_flow.leader_first) {
                    self.leader_first_combatant()
                } else {
                    self.next_turn_pick().map(|(p, _)| p)
                };
                if let Some(next) = pick {
                    // The pass that ended an action (`0x51` / `0x52`) arms the
                    // next one here; the pass behind it is that action's gate.
                    self.battle.turn_gate_seat = (self.battle.sm_ran_actor)
                        .filter(|_| matches!(self.battle.sm_ran_state, Some(0x51 | 0x52)));
                    self.dispatch_battle_turn(next);
                } else {
                    // The round's last `0x5A` pass stores `0xFF`, and the
                    // boundary runs its frames before the next round's
                    // `0x14` pick ([`RoundFlow::boundary_hold`]).
                    self.battle.round_flow.boundary_hold = ROUND_BOUNDARY_FRAMES;
                }
            }
        }
    }

    /// The first dispatch of a special battle's Run round: the leader, as the
    /// `0xFE` arm's `ctx[+0x274] = 0` leaves it (`0x801D3284`).
    ///
    /// Retail made the initiative pick at the round start (`0x14`, whose
    /// seeder ends in `FUN_801DABA4`) and the arm overwrites its result, so
    /// the pick's draws are still taken and the winner keeps its key - only
    /// the acting slot's key is spent, at the SM's `0x0C` seed
    /// (`sh zero,0x16c` at `0x801E2CDC`). A leader who cannot act (dead, or
    /// already spent) leaves the pick standing.
    pub(in crate::world) fn leader_first_combatant(&mut self) -> Option<u8> {
        let walk = self.battle.round_flow.flat_walk_last;
        let (picked, key) = self.next_turn_pick()?;
        let leader_can_act = self
            .actors
            .first()
            .is_some_and(|a| a.battle.liveness != 0 && a.battle.init_key != 0);
        if picked == 0 || !leader_can_act {
            return Some(picked);
        }
        // Give the pick back the key the engine spent on it (the sweep's
        // dead-slot zeroing is kept), then spend the leader's. A monster's
        // decided action goes with the overwritten pick: its AI ran (and
        // drew) at the pick, and runs again when its key next wins.
        if let Some(a) = self.actors.get_mut(usize::from(picked)) {
            a.battle.init_key = key;
        }
        self.parked_turn.monster = None;
        self.battle.round_flow.flat_walk_last = walk;
        self.actors[0].battle.init_key = 0;
        Some(0)
    }

    /// `true` while each side still has a member who is not defeated.
    pub(in crate::world) fn battle_both_sides_alive(&self) -> bool {
        let party_count = self.party.party_count.max(1);
        let n = self.actors.len() as u8;
        let party_alive = (0..party_count).any(|i| !self.actor_effectively_defeated(i));
        let monsters_alive = (party_count..n).any(|i| !self.actor_effectively_defeated(i));
        party_alive && monsters_alive
    }

    /// Retail's round end - the action SM's `ctx[+0x07] == 0xFF` arm
    /// (`0x801E67E8`), reached once the per-round action cursor has passed
    /// every living actor: bump the round counter `ctx[+0x28A]` and run the
    /// `0x400` waker `FUN_801F45A4`. The flow byte it parks at `0x14` is the
    /// next [`Self::begin_battle_round`].
    ///
    /// PORT: FUN_801E295C (state `0xFF`, `0x801E67E8..0x801E6810`)
    pub(in crate::world) fn end_battle_round(&mut self) {
        self.advance_battle_mode();
        // The next round's `0xFE` re-enters state `0x00` (`0x801D3224`).
        self.battle_ctx.formation_armed = false;
        self.tick_status_0x400_wakes();
    }

    /// Retail's round start - `FUN_801D0748` state `0x14` (`0x801D0EC4`):
    /// the actor sweep `FUN_801D88CC`, the initiative seeder `FUN_801DA780`,
    /// the per-round DoT ticker `FUN_801E752C` (round index `!= 0`), and the
    /// unconditional `ctx[+0x06] = 0x1E` that opens `Begin | Run` for the
    /// round's first party command. Every later member's ring is reached
    /// through that prompt, and nothing executes until the last commit.
    ///
    /// The keys are re-seeded only when none is live: the battle-open path
    /// ([`World::enter_battle_from_formation`]) seeds them itself, reading the
    /// unlatched `ctx+0x290` for the side lockout before any latch; every later
    /// round finds them all spent and re-rolls.
    ///
    /// A **back attack** on the opening round takes retail's `0x0B -> 0xFE`
    /// jump instead of the prompt: the party enters no command, and with its
    /// keys zeroed by the lockout only the monsters dispatch.
    ///
    /// PORT: FUN_801D0748 (state `0x14`, `0x801D0EC4..0x801D0F0C`; the `0x0B`
    /// back-attack arm at `0x801D0E68..0x801D0EB0`)
    pub(in crate::world) fn begin_battle_round(&mut self) {
        use legaia_engine_battle_loop::round_flow::RoundPhase;
        use legaia_engine_battle_menus::battle_flow::BattleFlowState;
        // The battle open holds the first round start back in every fight,
        // and the side-band in two. The sparring fight's opening caption: retail's side-band tick sees
        // `0x14` stored, raises the caption and sets `ctx[+0x6B0]`, and
        // `FUN_801D0748` returns on it before its state switch (`0x801D0BDC`)
        // - so none of the sweep / seed / prompt below runs until the caption
        // has gone. And the Cort fight, whose flow sits at `0x0C` until the
        // arrival module hands it back. The side-band reopens the round in
        // both cases (`world/battle/sideband.rs`).
        // REF: FUN_80056208, FUN_801D0748 (`0x801D0BDC`)
        if self.battle_sideband_holds_round() {
            return;
        }
        // The sparring fight's last lesson done: the side-band's completion
        // tail stores the flow byte `0xC8` over this `0x14` before the arm
        // runs (`FUN_801F6B70`'s tail, retail shows `0x14 -> 0xC8`), so no
        // sweep or prompt runs: the sign-off and its hold own the frames left.
        // REF: PROT 0967 (completion tail)
        if self
            .battle
            .tutorial
            .as_ref()
            .is_some_and(|t| t.lesson == 4 && !t.finished)
        {
            self.battle.run_sparring_completion_tail();
            self.battle.set_battle_flow(BattleFlowState::Idle);
            return;
        }
        // An expansion fight's refill wave tops up the freed monster seats
        // as the round opens, ahead of the sweep and the initiative seed so
        // the arrivals take their turns this round (never without a pack).
        self.expansion_seat_wave(legaia_engine_expansion::battle_waves::Moment::RoundStart);
        // Expansion boss scripts check their phases as the round opens and
        // seat what they summon, ahead of the initiative seed (never
        // without a scripted pack monster in the fight).
        self.expansion_boss_round_start();
        self.battle.round_flow.flat_walk_last = None;
        // The actor sweep (`FUN_801D88CC`): action-gauge restore, the
        // `+0x1DF` action-stream clear, and the party band's stale-target
        // re-pick + category clear. Retail runs it *before* the initiative
        // seed and before the DoT tick (`801d0ec4..801d0ed8`). It draws no
        // RNG, so the seeder's stream is unchanged.
        crate::battle_round::BattleRound::boundary(self);
        // The Spirit stance is the `+0x1DE == 4` category the sweep just
        // cleared - it lasts exactly one round.
        self.battle.guarding = [false; 3];
        if !self.any_living_initiative_key() {
            self.reseed_initiative();
        }
        // The seeder's tail clears the round-skip count `ctx[+0x25]` every
        // round (`sb zero,0x25(v0)` at `0x801DAB84`, the delay slot of the
        // pick's `jal`), keys re-rolled or not - and makes the round's first
        // pick, whose monster AI draws ahead of the command band.
        self.battle_ctx.round_skip = 0;
        self.park_round_start_pick();
        // `FUN_801D388C(0, 0)` (`0x801D0EE4`): the formation squash +
        // recentre, between the seeder and the DoT tick. RNG-free.
        self.normalize_battle_formation();
        self.battle.round_flow.clear_pending();
        self.battle.round_flow.cursor = 0;
        // `FUN_801E752C` - the per-round status DoT ticker, skipped on round
        // 0 (`beq v0,zero` on `ctx[+0x28A]` at `0x801D0EFC`). RNG-free.
        if self.battle_mode() != 0 {
            self.tick_status_effects();
            if !self.battle_both_sides_alive() {
                return;
            }
        }
        let first_round = self.battle_mode() == 0;
        // `0x0B` reads the unlatched `+0x290` (round one's latch runs at its
        // `0xFE`, after this). A battle staged by `enter_battle` alone stepped
        // its parked Begin first, so its roll already sits in `+0x291`.
        let back = legaia_engine_battle_vm::battle_formulas::FormationAdvantage::BackAttack;
        let ambushed = first_round
            && (self.battle_formation() == back || self.battle_formation_latched() == back);
        if ambushed {
            // `0x0B`'s `ctx[+0x290] == 1` arm stores `0xFE` outright.
            self.begin_round_execution();
            return;
        }
        self.battle.round_flow.phase = RoundPhase::Command;
        // `0x14 -> 0x1E`, unconditional.
        self.battle.set_battle_flow(BattleFlowState::TurnPrompt);
        if !self.battle.player_driven {
            // No pad drives the rings: every member strikes at its dispatch
            // (the auto-fight arm `FUN_801EED1C` seeds), so the round is
            // armed at once.
            self.begin_round_execution();
            return;
        }
        // Nobody can act: retail still raises `Begin | Run` (on the selector's
        // seed, member 0), and its `Begin` finds `FUN_801DBA04` equal to the
        // count and stores the commit confirm `0x6E` directly (`0x801D10A0`,
        // step `0x27`) - `tick_battle_command` takes that arm. `Reselect`
        // from there finds nobody behind the cursor and returns to `0x1E`
        // (`0x801D30D0..0x801D30E0`), the step-back's own empty case.
        let first = self.next_member_owing_command(None).unwrap_or(0);
        self.open_battle_command(first);
    }

    /// Hand the round to the action SM - retail's `0x6E` begin arm storing
    /// `0xFE` (`0x801D31AC`) and `0xFE` storing `ctx[+0x07] = 0`
    /// (`0x801D3224`). The round's first pick was made at its start, as
    /// retail's seeder makes it at `0x14` (`FUN_801DA780` ends in
    /// `jal 0x801DABA4`, a picked monster's AI and its draws included); the
    /// SM's `0x0C` dispatches what `ctx[+0x274]` names, and the engine
    /// dispatches the parked pick (`World::next_turn_pick`).
    ///
    /// PORT: FUN_801D0748 (state `0xFE`, `0x801D31E8..0x801D3224`)
    pub(in crate::world) fn begin_round_execution(&mut self) {
        use legaia_engine_battle_loop::round_flow::RoundPhase;
        use legaia_engine_battle_menus::battle_flow::BattleFlowState;
        use legaia_engine_battle_vm::battle_action::ActionState;
        self.battle.round_flow.phase = RoundPhase::Execute;
        self.battle.round_flow.flat_walk_last = None;
        // The `0xFE` arm's handle reset (`FUN_801D99BC` at `0x801D31E8`)
        // drains the confirm's exit records with every other text actor.
        self.battle.commit_exit = None;
        // The last action's landed plaque, bar and line go with them.
        self.battle.drop_closed_action_hud();
        // An armed expansion challenge's turn limit counts rounds.
        self.expansion_round_begun();
        self.battle.commit_log_launch = None;
        // Retail's Begin moves the flow to `0xFE`, whose arm restarts the
        // action SM at `0x00`, and `0x00` opens with `FUN_801F0450`: the pool
        // arm runs here, once per round, for every Auto-flagged Attack.
        self.run_auto_attack_pool_arms();
        // ...and the rest of that state-`0x00` pass: the delegated auto-fill
        // leg and the formation arm, once per round, before the first action
        // dispatches (a first-round Run rolls its escape at dispatch).
        self.run_round_state_zero();
        // The committed spells' cast voices, listed for hosts that decode
        // clips asynchronously - before the first dispatch takes `pending`.
        self.list_round_cast_voices();
        // `0xFE`'s special-battle run arm (`0x801D3228..0x801D328C`): a Run
        // round in a special battle hands the leader the first turn
        // (`ctx[+0x274] = 0`) and stores the leg outcome
        // `_DAT_80084448 = 4`, which the re-entered arena reads as a give-up
        // (`World::finish_muscle_battle_leg`).
        //
        // REF: FUN_801D0748 (kernel `battle_formulas::special_battle_run_forfeit`)
        let first_monster = self
            .battle
            .active_formation
            .as_ref()
            .and_then(|f| f.slots.first())
            .map_or(0, |s| s.monster_id as u8);
        let run_round = self.battle.round_flow.pending.iter().any(|p| {
            matches!(
                p,
                Some(legaia_engine_battle_loop::round_flow::PendingPartyAction::Run)
            )
        });
        self.battle.round_flow.leader_first =
            legaia_engine_battle_vm::battle_formulas::special_battle_run_forfeit(
                self.special_battle_word(),
                if run_round { 5 } else { 0 },
                first_monster,
            );
        if self.battle.round_flow.leader_first && self.minigames.muscle_leg_in_battle {
            self.minigames.muscle_leg_ran = true;
        }
        self.battle.command = None;
        // `0xFE`'s arm opens on `FUN_801D99BC` (`jal` at `0x801D31E8`), whose
        // `FUN_800355F0` (`0x801D9A24`) frees every node on the `gp+0x148`
        // text-actor list. The sparring tutorial's standing prompt is the
        // key-`1` node there, so it leaves the screen as the round plays out:
        // `battle_town01_tetsu_strike` holds only the name plate and the
        // bottom strip on that list mid-strike, with the `[Begin]` prompt the
        // round was committed under gone.
        self.battle.clear_tutorial_standing();
        self.battle.set_battle_flow(BattleFlowState::Idle);
        // A round entered without its start (a host or test that opened a
        // command surface on a hand-built battle) has no keys yet; retail
        // never reaches `0xFE` without `0x14`'s seed, so seed here rather
        // than let the first pick read an empty round and drop every
        // commit. A round that came through `begin_battle_round` either finds
        // its keys live or holds the round start's parked pick, which may
        // have spent the only live key (a lone hero's pre-emptive round):
        // reseeding then would hand the locked-out side a turn and draw RNG
        // retail never draws.
        if self.parked_turn_pick().is_none() && !self.any_living_initiative_key() {
            self.reseed_initiative();
        }
        self.battle.seeded_seat = Some(self.round_opening_seat(run_round));
        self.battle_ctx.action_state = ActionState::EndOfAction.as_byte();
        self.cycle_battle_turn();
        // The gate `0x5A` on the last round's final actor ran before that
        // round ended (`0x801E67E8`); `0xFE` stores `ctx[+0x07] = 0`, so this
        // round opens on state `0x00` with no gate pass.
        self.battle.turn_gate_seat = None;
    }

    /// The seat `ctx[+0x13]` names as a round's execution opens. The round
    /// start's sweep stores `0xFF` there and steps the member cursor onto the
    /// first member able to act (`FUN_801D88CC`, `0x801D88E8` and `jal
    /// 0x801D32BC` at `0x801D8910`), and each ring opened steps it on
    /// (`0x801D336C`), so the byte is the last member to commit; a back
    /// attack and a Run open no ring past the first.
    ///
    /// REF: FUN_801D88CC, FUN_801D32BC
    fn round_opening_seat(&self, run_round: bool) -> u8 {
        let flow = &self.battle.round_flow;
        if !run_round && flow.pending.iter().any(Option::is_some) {
            return flow.cursor;
        }
        (0..self.party.party_count.clamp(1, 3))
            .find(|&s| {
                self.actors
                    .get(usize::from(s))
                    .is_some_and(|a| a.battle.hp != 0)
                    && self.raw_status_word(s) & NO_COMMAND_STATUS_BITS == 0
            })
            .unwrap_or(0)
    }

    /// Consume an [`InflightCastSeed`]: close the command surfaces, enter the
    /// round's execution band and dispatch the seeded cast on the caster, as
    /// if its turn had come up in initiative order. Retail's `+0x1DD` target
    /// byte picks the picker row the spell's target resolution reads: `8` /
    /// `9` are the party / enemy group codes, anything else an absolute slot
    /// in **retail** numbering - party `0..3`, monsters from
    /// [`MONSTER_SLOT_FIRST`](legaia_engine_battle_vm::battle_cue_group::MONSTER_SLOT_FIRST)
    /// whatever the party size, where the engine seats monsters at
    /// `party_count`.
    pub(in crate::world) fn dispatch_inflight_seed(&mut self, seed: InflightCastSeed) {
        use legaia_engine_battle::target_picker::CursorRow;
        use legaia_engine_battle_loop::round_flow::{PendingPartyAction, RoundPhase};
        use legaia_engine_battle_vm::battle_cue_group::MONSTER_SLOT_FIRST;
        let mut seed = seed;
        // A film's inject (`seed_mp_unpaid`) writes the cast at the command
        // state `0x0A`, ahead of the turn picker, so retail's dead-target
        // redirect still runs on it (`FUN_801DABA4` calls `FUN_801DB124` at
        // `0x801DAF14`, as for any queued command): a single cast left on a
        // monster that died before the turn re-rolls a living one. A
        // mid-cast still's seed is past the picker and keeps its byte. The
        // Barra recording on `battle_tower_swordie_strike` aims at seat 3,
        // dead from the strike, and retail's creature drops seat 4, whose
        // death clip sounds the module's five cues.
        // REF: FUN_801DB124 (the Magic arm, `0x801DB198..0x801DB1D8`)
        if self.battle.seed_mp_unpaid && seed.target < 8 {
            let pc = self.party.party_count.max(1);
            let engine = if seed.target < MONSTER_SLOT_FIRST {
                seed.target
            } else {
                pc + (seed.target - MONSTER_SLOT_FIRST)
            };
            // On the injected category: an item keeps its dead target (a
            // Phoenix is for one), save the two ids that name a monster.
            let moved = self.redirect_dead_battle_target(
                engine,
                self.battle.inflight_category,
                seed.spell_id,
            );
            if moved != engine {
                seed.target = if moved < pc {
                    moved
                } else {
                    MONSTER_SLOT_FIRST + (moved - pc)
                };
            }
        }
        let (target_row, target_slot) = match seed.target {
            8 => (CursorRow::Ally, 0),
            9 => (CursorRow::Enemy, 0),
            t if t < MONSTER_SLOT_FIRST => (CursorRow::Ally, t),
            t => (CursorRow::Enemy, t - MONSTER_SLOT_FIRST),
        };
        // The seed stands in for the pad, so every pad-owned surface closes:
        // a submenu left up parks the action SM (`live_battle_tick` returns
        // on each before it steps), and the cast would never start.
        self.battle.command = None;
        self.battle.spell_menu = None;
        self.battle.item_menu = None;
        self.battle.arts_menu = None;
        self.battle.arts_input = None;
        self.battle.round_flow.phase = RoundPhase::Execute;
        self.battle
            .set_battle_flow(legaia_engine_battle_menus::battle_flow::BattleFlowState::Idle);
        // The capture's MP is already charged (the Magic band debits at
        // `0x28`, before the summon band); credit the catalog price back so
        // the band's own debit lands on the captured figure.
        for (slot, at) in seed.ground.iter().enumerate() {
            if let (Some([x, z]), Some(a)) = (*at, self.actors.get_mut(slot)) {
                a.move_state.world_x = x;
                a.move_state.world_z = z;
                if a.battle.seat.is_some() {
                    a.battle.seat = Some((x, z));
                }
            }
        }
        self.face_forced_ground();
        let mut seated = false;
        for (slot, cursor) in seed.idle.iter().enumerate() {
            if let Some(c) = *cursor {
                seated |= self.seat_battle_clip_cursor(slot, 0, c);
            }
        }
        if seated {
            self.settle_seated_clips();
        }
        // A film's inject (`seed_mp_unpaid`) stands ahead of the action
        // seed, whose recentre `FUN_801EFE44` is what moved retail's live
        // pairs onto this ground. It writes `+0x34` / `+0x38` only, so the
        // separation pass of that frame measures the body pairs the last
        // draw stored, each a pose offset from its body. The ground seats
        // above stand the pair on the live pair, and a body the lead-in's
        // prompt camera left undrawn would keep it there: two bodies a pose
        // apart then read closer than any drawn frame shows them and are
        // pushed where retail's are not (the heal items' patient and the
        // monster beside him on `battle_jou_party_vahn_power_punch_open`,
        // live gap `(82, 112)` against a drawn `(90, 170)`, window `181`).
        // A mid-cast still's seed carries its own pairs.
        if self.battle.seed_mp_unpaid {
            self.refresh_battle_body_pairs();
            // And no separation pass measures them on this ground before the
            // action seed's: retail's reach it on that pass.
            self.battle.inject_separation_held = seed.ground.iter().any(Option::is_some);
        }
        // A run stamps no commit clip.
        if self.battle.inflight_category == 5 {
            self.dispatch_pending_party_action(seed.caster, PendingPartyAction::Run);
            return;
        }
        // An item or a Spirit turn pays no MP and resolves no spell target.
        if matches!(self.battle.inflight_category, 1 | 4) {
            self.battle_ctx.camera_variant_pin = self.battle.inflight_variant;
            for (a, agl) in self.actors.iter_mut().zip(self.battle.inflight_agl) {
                if agl > 0 {
                    a.battle.agl = agl;
                }
            }
            // The clip the ring's commit stamps (`+0x1E7`), as the probe does.
            let action = if self.battle.inflight_category == 4 {
                self.stamp_commit_clip(
                    seed.caster,
                    crate::world::battle::command_flow::SPIRIT_COMMIT_CLIP,
                );
                PendingPartyAction::Spirit
            } else {
                self.stamp_commit_clip(
                    seed.caster,
                    crate::world::battle::command_flow::CAST_COMMIT_CLIP,
                );
                let pc = self.party.party_count.max(1);
                PendingPartyAction::Item {
                    item_id: seed.spell_id,
                    used_slots: match seed.target {
                        8 => (0..pc).collect(),
                        // The row's own code stands in at the dispatch.
                        9 => vec![pc],
                        t if t < MONSTER_SLOT_FIRST => vec![t],
                        t => vec![pc + (t - MONSTER_SLOT_FIRST)],
                    },
                }
            };
            self.dispatch_pending_party_action(seed.caster, action);
            return;
        }
        // A film's inject stands before that debit (`seed_mp_unpaid`): no credit.
        let price = if self.battle.seed_mp_unpaid {
            0
        } else {
            u16::from(self.tables.spell_catalog.mp_cost(seed.spell_id))
        };
        if let Some(a) = self.actors.get_mut(usize::from(seed.caster)) {
            a.battle.action_category = 2;
            a.battle.mp = a.battle.mp.saturating_add(price);
            // The film's inject also tops the caster's MP up
            // (`LEGAIA_MP_TOPUP`, `+0x150 = 999` in
            // `autorun_cast_sequence.lua`), so the queue builder's MP gate
            // (`spells::committed_spell_casts`) passes the cast there: seat
            // the same figure, or a caster short of the price - Vahn's Ozma
            // on `party_basic_attack_vs_gobu_gobu` - drops to no action.
            // The write leaves the readout `+0x174` on the state's figure, and
            // the debit comes off both: Vahn's box reads `27 - 200`, wrapped.
            if self.battle.seed_mp_unpaid {
                a.battle.mp_display.get_or_insert(a.battle.mp);
                a.battle.mp = FILM_INJECT_MP;
            }
        }
        self.dispatch_pending_party_action(
            seed.caster,
            PendingPartyAction::Spell {
                spell_id: seed.spell_id,
                target_row,
                target_slot,
            },
        );
        // The capture's `+0x1DD` is the byte the cast runs on. A party seat
        // stays a party seat even for a spell whose catalog target is the
        // whole row: the action seed opens the readout bar on it
        // (`sltiu v0,t2,3` at `0x801E2F24..0x801E2F44`) and the module aims
        // at it (`FUN_801DCEAC(caster[+0x1DD])`), where the row code `8`
        // opens nothing and aims at the row. A monster seat stays that
        // monster too: a flute's summon is an item (category `1`) whose
        // target is the item descriptor's, not the spell record's `+2`
        // shape - `flute_spikefish_midcast` holds `+0x1DD = 3` under spell
        // `0x97`, whose `0x24` byte reads all allies.
        let pc = self.party.party_count.max(1);
        let engine_target = match seed.target {
            8 | 9 => None,
            t if t < MONSTER_SLOT_FIRST => Some(t),
            t => Some(pc + (t - MONSTER_SLOT_FIRST)),
        };
        if let Some(t) = engine_target
            && let Some(a) = self.actors.get_mut(usize::from(seed.caster))
        {
            a.battle.active_target = t;
        }
    }

    /// Consume an [`InflightArtSeed`](legaia_engine_battle_loop::battle_state::InflightArtSeed):
    /// close the command surfaces, enter the round's execution band and run
    /// the entered arrows through [`Self::dispatch_pending_party_action`]'s
    /// art arm, so the string goes through the real builder and strike loop.
    /// A demonstration seam: the caster's Spirit pays for the longest string,
    /// the Ra-Seru marker stands up for this fight, and every monster holds
    /// enough HP that a chain is not cut short by its first kill.
    pub(in crate::world) fn dispatch_inflight_art_seed(
        &mut self,
        seed: legaia_engine_battle_loop::battle_state::InflightArtSeed,
    ) {
        use legaia_engine_battle::target_picker::CursorRow;
        use legaia_engine_battle_loop::round_flow::{PendingPartyAction, RoundPhase};
        use legaia_engine_battle_vm::battle_cue_group::MONSTER_SLOT_FIRST;
        let party_count = self.party.party_count.max(1);
        let (target_row, target_slot) = if seed.target < MONSTER_SLOT_FIRST {
            (CursorRow::Ally, seed.target)
        } else {
            (CursorRow::Enemy, seed.target - MONSTER_SLOT_FIRST)
        };
        self.battle.command = None;
        self.battle.spell_menu = None;
        self.battle.item_menu = None;
        self.battle.arts_menu = None;
        self.battle.arts_input = None;
        self.battle.round_flow.phase = RoundPhase::Execute;
        self.battle
            .set_battle_flow(legaia_engine_battle_menus::battle_flow::BattleFlowState::Idle);
        self.battle.art_seed_ra_seru = true;
        if (seed.caster < party_count)
            && let Some(a) = self.actors.get_mut(usize::from(seed.caster))
            && a.battle.liveness != 0
        {
            a.battle.spirit_gauge = a.battle.spirit_gauge.max(ART_SEED_SPIRIT);
            a.battle.action_category = 3;
        }
        self.floor_showcase_monster_hp();
        self.dispatch_pending_party_action(
            seed.caster,
            PendingPartyAction::Art {
                sequence: seed.sequence,
                target_row,
                target_slot,
            },
        );
    }

    /// Stand each listed battle slot on the forced cast's ground. A fight that
    /// opens on an ambush reaches the forced cast in that round's own order,
    /// with no prompt ahead of it, so the turn arming calls this as well.
    pub(in crate::world) fn stand_on_forced_ground(&mut self) {
        for (slot, at) in self.battle.forced_monster_ground.iter().enumerate() {
            if let (Some([x, z]), Some(a)) = (*at, self.actors.get_mut(slot)) {
                a.move_state.world_x = x;
                a.move_state.world_z = z;
                if a.battle.seat.is_some() {
                    a.battle.seat = Some((x, z));
                }
            }
        }
        self.face_forced_ground();
    }

    /// Turn each slot a debug seed recorded a facing for
    /// (`BattleState::forced_ground_facing`).
    fn face_forced_ground(&mut self) {
        for (slot, f) in self.battle.forced_ground_facing.iter().enumerate() {
            if let (Some(f), Some(a)) = (*f, self.actors.get_mut(slot)) {
                a.battle.facing_angle = f & 0xFFF;
            }
        }
    }

    /// Hand monster seat `seat` the round's first turn from the command
    /// prompt, closing the pad-owned surfaces as
    /// [`Self::dispatch_inflight_seed`] does; its pick is the
    /// [`BattleState::forced_monster_cast`](legaia_engine_battle_loop::battle_state::BattleState::forced_monster_cast)
    /// seed. A debug seam: retail reaches a monster's turn only through the
    /// round's initiative order.
    pub(in crate::world) fn dispatch_forced_monster_turn(&mut self, seat: u8) {
        use legaia_engine_battle_loop::round_flow::RoundPhase;
        self.battle.command = None;
        self.battle.spell_menu = None;
        self.battle.item_menu = None;
        self.battle.arts_menu = None;
        self.battle.arts_input = None;
        self.battle.round_flow.phase = RoundPhase::Execute;
        self.battle
            .set_battle_flow(legaia_engine_battle_menus::battle_flow::BattleFlowState::Idle);
        self.stand_on_forced_ground();
        for (g, forced) in self
            .battle
            .guarding
            .iter_mut()
            .zip(self.battle.forced_guard)
        {
            *g |= forced;
        }
        // The turn stands for a pick, and a pick spends the seat's key
        // (`FUN_801DABA4`): left unspent, the Done band's re-pick at `0x50`
        // lands on the same seat, whose AI then rewrites the category byte
        // `+0x1DE` the band's own framing fork is reading.
        if let Some(a) = self.actors.get_mut(usize::from(seat)) {
            a.battle.init_key = 0;
        }
        self.take_monster_turn(seat);
    }

    /// Commit `action` as `actor`'s command for this round and walk the ring
    /// on - retail's ten-site commit idiom (`0x801D16AC` and siblings):
    /// advance to the next member that still owes a command, or - once none
    /// does - raise the party-wide `Begin | Reselect` screen (`0x6E`) that
    /// the same idiom stores when `FUN_801DB81C` comes back equal to the
    /// party count. The round begins from that screen's `Begin`. The `Run`
    /// commit is the exception retail makes at `0x32`
    /// (`0x801D1174..0x801D1184`): it stamps category `5` on every party actor
    /// and begins the round at once, with no confirm.
    ///
    /// PORT: FUN_801D0748 (the commit idiom; `0x32`'s run confirm)
    pub(in crate::world) fn commit_party_command(
        &mut self,
        actor: u8,
        action: legaia_engine_battle_loop::round_flow::PendingPartyAction,
    ) {
        use legaia_engine_battle_loop::round_flow::PendingPartyAction;
        let party_count = self.party.party_count.clamp(1, 3);
        let run = matches!(action, PendingPartyAction::Run);
        // The commit arms re-land the log at rest; a launch in flight ends.
        self.battle.commit_log_launch = None;
        // The Auto flag stands only for an Attack committed off an Auto pick;
        // every other commit leaves it clear (the ring clears it each frame).
        let auto =
            matches!(action, PendingPartyAction::Attack { .. }) && self.battle.auto_combo.pending;
        self.battle.commit_auto_attack_flag(actor, auto);
        let (to_ring, to_confirm) = match action {
            PendingPartyAction::Spirit => (0x11, 0x23),
            PendingPartyAction::Item { .. } | PendingPartyAction::Spell { .. } => (0x15, 0x22),
            _ => (0x0E, 0x20),
        };
        if let Some(slot) = self.battle.round_flow.pending.get_mut(usize::from(actor)) {
            *slot = Some(action);
        }
        self.battle.round_flow.cursor = actor;
        if run {
            for slot in 0..party_count {
                let alive = self
                    .actors
                    .get(usize::from(slot))
                    .is_some_and(|a| a.battle.liveness != 0);
                if alive {
                    self.battle.round_flow.pending[usize::from(slot)] =
                        Some(PendingPartyAction::Run);
                }
            }
            self.arm_round_execution();
            return;
        }
        // The commit's sub-draw step glides its records whether or not the
        // flow byte moved, and a Spirit walking on to the next member's ring
        // does not move it. Which step is the commit arm's: Spirit's `0x11`
        // (`0x23` into `0x6E`, `0x801D16C8..0x801D16D8`), the target
        // cursor's `0x0E` (`0x20`), the item and magic targets' `0x15`
        // (`0x22`).
        // REF: FUN_801D0748 (the commit idiom), FUN_801D388C
        match self.next_member_owing_command(Some(actor)) {
            Some(next) => {
                self.battle.start_surface_glide(to_ring);
                self.return_to_battle_command(next, false);
            }
            None => {
                self.battle.start_surface_glide(to_confirm);
                self.open_commit_confirm(actor);
            }
        }
    }

    /// Wait out the pad hold a command surface opens under, as a player
    /// would: the menu SM reads no press until its step's records land
    /// (`BattleState::battle_command_pad_held`), so a scripted press sent
    /// inside the hold is lost.
    pub fn settle_battle_pad_hold(&mut self) {
        for _ in 0..64 {
            if !self.battle.battle_command_pad_held() && !self.battle.round_armed {
                return;
            }
            self.set_pad(0);
            self.tick();
        }
    }

    /// Retail's `Begin` / `Run` confirm: `ctx[+0x06] = 0xFE` is stored with
    /// sub-draw step `0x24` / `0x29` / `0x25`, whose records glide, and the
    /// `0xFE` arm that restarts the action SM runs only on the pass after
    /// they land - so the round starts once the hold has gone. A battle no
    /// pad drives has no surface to hold and begins at once.
    ///
    /// PORT: FUN_801D0748 (`0x801D3190..0x801D31DC`, `0x801D1150`)
    pub(in crate::world) fn arm_round_execution(&mut self) {
        if !self.battle.player_driven {
            self.begin_round_execution();
            return;
        }
        self.battle.command = None;
        self.battle.start_surface_hold();
        self.battle.round_armed = true;
        // The step's own records: the confirm chips, the tab and the log
        // leave the screen on the hold's glide (step `0x24` / `0x29`, or the
        // flee confirm's `0x25`).
        let escape = self.battle.round_flow.pending.iter().any(|p| {
            matches!(
                p,
                Some(legaia_engine_battle_loop::round_flow::PendingPartyAction::Run)
            )
        });
        self.battle.commit_exit = Some(legaia_engine_battle_loop::battle_state::CommitExit {
            glide: legaia_engine_battle_vm::battle_commit_log::LogLaunch::new(false),
            escape,
        });
    }

    /// Raise the party-wide commit-confirm screen (retail `ctx[+0x06] =
    /// 0x6E`) over `actor`, the member whose commit completed the party. A
    /// battle no pad drives has nobody to press `Begin`, so it begins at once.
    ///
    /// REF: FUN_801D0748 (state `0x6E`, `0x801D3024..0x801D31E4`)
    pub(in crate::world) fn open_commit_confirm(&mut self, actor: u8) {
        use legaia_engine_battle_menus::battle_flow::BattleFlowState as Flow;
        use legaia_engine_battle_menus::battle_input::BattleCommandSession;
        if !self.battle.player_driven {
            self.begin_round_execution();
            return;
        }
        self.battle_ctx.active_actor = actor;
        self.battle.command = Some(BattleCommandSession::new_commit_confirm(actor, actor));
        self.battle.set_battle_flow(Flow::CommitBegin);
    }

    /// Give `next` its turn in the execution band: age its buffs, then a
    /// blocked actor loses the turn, a monster runs its AI pick, and a party
    /// member plays the stream the round's delegated fill built (Rage) or
    /// dispatches the command it committed. A member with neither passes the
    /// turn when the ring refused it for its status word (a confused one
    /// among them) and otherwise - the auto-fight party - strikes.
    ///
    /// Every party dispatch runs the builder `FUN_801EED1C` in retail
    /// (`0x801E2C7C`, gated only on seat `< 3`), whose head clears the
    /// special-trigger flag `0x801F696C` (`0x801EED88`); an arts commit's
    /// tokenizer raises it again when the queue ends in a Miracle or Super.
    ///
    /// REF: FUN_801E295C (state `0x0C`: `FUN_801EED1C` for a party slot; the
    /// `0x380` re-target `FUN_801E7320` only for a seat `>= 3`)
    pub(in crate::world) fn dispatch_battle_turn(&mut self, next: u8) {
        let party_count = self.party.party_count.max(1);
        // The turn picker's head dropped any counter latch the last pick
        // left unconsumed (`World::initiative_pick_and_decide`).
        // Start-of-turn: age this actor's buffs / debuffs, reverting any
        // that expire this turn.
        self.battle.tick_battle_buffs_on_turn(next);
        // The pick streams a party seat's side-band group ahead of anything
        // its status word decides (`World::stream_party_turn_sideband`).
        if next < party_count {
            self.stream_party_turn_sideband(next);
        }
        if self.battle.actor_blocked_from_acting(next) {
            // Sleep / Stone / Faint: the actor loses its turn. Its
            // initiative key was already consumed by the picker, so the
            // next advance moves on; advancing `active_actor` also moves
            // the no-speed walk past it. The status duration ticks once per
            // round at the round start (`tick_status_effects`), so the
            // affliction still wears off. The turn is armed with no action
            // and runs the Done band below - a retail turn always reaches
            // `0x50`. A monster's
            // pick decided its action anyway (the AI runs at the pick,
            // whatever the status word); nothing arms it, and the category
            // it wrote is dropped so no strike path reads it.
            self.battle_ctx.active_actor = next;
            if self.parked_turn.monster.take().is_some()
                && let Some(a) = self.actors.get_mut(usize::from(next))
            {
                a.battle.action_category = 0;
            }
            // The turn itself still runs: every pick reaches `0x50`
            // through the seed, and the Done band's `0x51` holds the next
            // turn back for its countdown and the pick's side-band stage.
            self.arm_party_no_command(next);
            return;
        }
        if next >= party_count {
            self.take_monster_turn(next);
            return;
        }
        self.queue_builder_head();
        // A Rage seat: the round's state-`0x00` pass overwrote its category
        // and stream (`0x801F0528` / `0x801F06B8`) after any commit, so the
        // fill is what retail plays; a commit the engine still holds is
        // dropped.
        if self.battle_ctx.delegated_seats & (1 << next) != 0 {
            self.battle.round_flow.pending[usize::from(next)] = None;
            self.arm_party_delegated(next);
            return;
        }
        // A confused party member keeps whatever it committed: the seed's
        // re-target `FUN_801E7320` is reached only for a seat `>= 3`
        // (`sltiu v0,a0,0x3` at `0x801E2C70`). The execution band's pick has
        // already re-aimed the command off a fallen target
        // (`World::initiative_pick_in_execution_band`), so this finds its
        // target standing and draws nothing; it is left as the engine's guard
        // for a target that fell between the pick and the dispatch, which no
        // retail path makes.
        let pending = self.battle.round_flow.pending[usize::from(next)]
            .take()
            .map(|action| self.redirect_pending_off_dead_target(action));
        match pending {
            Some(action) => self.dispatch_pending_party_action(next, action),
            // A member the command ring passed over for its status word -
            // any `0xF84` bit `FUN_801DBA04` / `FUN_801DB81C` refuse -
            // committed nothing, and the round boundary's sweep left its
            // category `+0x1DE` at `0`. The seed's category jump table
            // (`0x801CF144`) sends `0` to `0x801E2E0C`, which only parks the
            // camera depth and stores the Done state `0x50`: the turn passes
            // without a swing. Armed as an Attack, a Numb member marked by a
            // missed Kiss of Death (`+0x16E |= 0x400` with no tracker entry)
            // stood frozen in the strike loop, the anim tick skipping its
            // idle (`0x80047640`) so the staged swing never committed. A
            // write-watched retail round with the party's `+0x16E |= 0x380`
            // and no Rage bit shows the same for a confused member: seed
            // `0x0C`, then `0x50`, no approach.
            // REF: FUN_801E295C (`0x801E2D60..0x801E2D88`, `0x801E2E0C`)
            None if self.raw_status_word(next) & NO_COMMAND_STATUS_BITS != 0 => {
                self.arm_party_no_command(next)
            }
            None => self.arm_party_physical(next),
        }
    }

    /// The turn picker's dead-target redirect for the party member it just
    /// picked: `FUN_801DABA4` calls `FUN_801DB124` at `0x801DAF14`, gated on
    /// the command-flow byte `ctx[+0x06] == 0xFF` - the round's execution
    /// band, which is the only band the engine dispatches from. A physical
    /// command (category `3`: a plain strike or an arts string) whose target
    /// died earlier in the round re-rolls a living slot on the dead target's
    /// own side (`rand % party_count`, or `rand % monster_count + 3`),
    /// drawing until one lives. Without it the member walks at a corpse the
    /// range law never brings into reach, and the attack short step `0x19`
    /// (which has no timeout) holds the round forever.
    ///
    /// The engine seats its first monster at `party_count` rather than at
    /// retail's fixed slot 3, so the kernel runs in retail's slot space and
    /// the result maps back.
    ///
    /// A single-target **cast** is asked too: a Seru summon walks its
    /// creature onto the victim and its module holds on the same range poll
    /// (PROT 0903's arm 11), so a cast left on a corpse holds state `0x36`
    /// for good. So is an item, whose kernel arm re-rolls only the two ids
    /// that name a monster, the Point Card `0xFE` and the Lippian Flute
    /// `0x98` (`0x801DB1DC..0x801DB1F8`): a Phoenix keeps its dead member.
    ///
    /// REF: FUN_801DABA4 (party arm, `0x801DAEC4..0x801DAF1C`)
    /// REF: FUN_801DB124 (`vm::battle_action::redirect_dead_target`)
    pub(in crate::world) fn redirect_pending_off_dead_target(
        &mut self,
        action: legaia_engine_battle_loop::round_flow::PendingPartyAction,
    ) -> legaia_engine_battle_loop::round_flow::PendingPartyAction {
        use legaia_engine_battle_loop::round_flow::PendingPartyAction as Pending;
        match action {
            Pending::Attack { target } => Pending::Attack {
                target: self.redirect_dead_battle_target(target, 3, 0),
            },
            Pending::Art {
                sequence,
                target_row,
                target_slot,
            } => {
                // The arts target is row-relative; the redirect keeps the
                // side, so it maps back into the same row.
                use legaia_engine_battle::target_picker::CursorRow;
                let party_count = self.party.party_count.max(1);
                let target_slot = match target_row {
                    CursorRow::Enemy => {
                        self.redirect_dead_battle_target(party_count + target_slot, 3, 0)
                            - party_count
                    }
                    CursorRow::Ally => self.redirect_dead_battle_target(target_slot, 3, 0),
                };
                Pending::Art {
                    sequence,
                    target_row,
                    target_slot,
                }
            }
            Pending::Item {
                item_id,
                mut used_slots,
            } => {
                if let [target] = used_slots[..] {
                    let id = self.pack_alias_as_item(item_id).unwrap_or(item_id);
                    used_slots[0] = self.redirect_dead_battle_target(target, 1, id);
                }
                Pending::Item {
                    item_id,
                    used_slots,
                }
            }
            // A single-target cast (category `2`, the spell id in `+0x1DF`).
            // The call at `0x801DAF14` has no category gate in front of it,
            // and the kernel's Magic arm re-rolls when the spell-table class
            // byte is `>= 0xA` or the dead target is an enemy slot
            // (`0x801DB198..0x801DB1D8`). A group cast carries the side code
            // `8` / `9` in `+0x1DD`, which fails the kernel's `< 8` test, so
            // only the single shapes are asked.
            Pending::Spell {
                spell_id,
                target_row,
                target_slot,
            } => {
                use legaia_engine_battle::spells::SpellTarget;
                use legaia_engine_battle::target_picker::CursorRow;
                let single = self.tables.spell_catalog.get(spell_id).is_some_and(|d| {
                    matches!(
                        d.target,
                        SpellTarget::OneEnemy | SpellTarget::OneAlly | SpellTarget::SelfOnly
                    )
                });
                let party_count = self.party.party_count.clamp(1, 3);
                let target_slot = match (single, target_row) {
                    (false, _) => target_slot,
                    (true, CursorRow::Enemy) => {
                        self.redirect_dead_battle_target(party_count + target_slot, 2, spell_id)
                            - party_count
                    }
                    (true, CursorRow::Ally) => {
                        self.redirect_dead_battle_target(target_slot, 2, spell_id)
                    }
                };
                Pending::Spell {
                    spell_id,
                    target_row,
                    target_slot,
                }
            }
            other => other,
        }
    }

    /// [`vm::battle_action::redirect_dead_target`] over the engine's
    /// compacted seating: `target` is an engine slot; the return is the
    /// engine slot to use (unchanged when no redirect applies).
    pub(in crate::world) fn redirect_dead_battle_target(
        &mut self,
        target: u8,
        category: u8,
        param0: u8,
    ) -> u8 {
        let party_count = self.party.party_count.max(1);
        let seats = self.battle_seat_map();
        // The monster roll is `rand() % ctx[+1] + 3` (`FUN_801DB124`), the
        // formation's seated count: the actor table's preallocated rows past
        // it are no seats, and counting them both moved which monster a
        // re-aimed strike lands on and drew a re-roll for every empty row the
        // roll landed in.
        let monster_count = self.seated_monster_slots().count() as u8;
        let seated = (party_count + monster_count).min(BATTLE_SLOTS as u8);
        let to_retail = |s: u8| seats.retail(s).get();
        let to_engine = |s: u8| seats.engine(s).unwrap_or(s);
        if target >= seated || monster_count == 0 {
            return target;
        }
        let alive: Vec<bool> = (0..seated)
            .map(|s| self.actors[usize::from(s)].battle.hp != 0)
            .collect();
        // The kernel retries until it lands on a living slot; a side with
        // nobody left alive has already ended the battle, but never loop on it.
        let side_alive = if target < party_count {
            alive[..usize::from(party_count)].iter().any(|&a| a)
        } else {
            alive[usize::from(party_count)..].iter().any(|&a| a)
        };
        if !side_alive {
            return target;
        }
        let is_alive = |retail: u8| {
            // A retail slot past the seated band (party slots `party_count..3`
            // when fewer than three are seated) has no engine slot and is
            // never alive.
            seats
                .engine(retail)
                .and_then(|s| alive.get(usize::from(s)).copied())
                .unwrap_or(false)
        };
        // The Magic arm keys on the cast's spell-table class byte `+0`
        // (`0x800754C8[param0 * 12]`, `sltiu v0,v0,0xa` at `0x801DB1C8`).
        // Without the table (a disc-free fixture) the cast reads as a plain
        // `0x14` cast: every record a monster can pick (`0x25..=0x7F` and the
        // `'c'` capture class) carries a class at or above `0x0A`.
        let cast_class = if category == 2 {
            self.spell_table_class(param0).unwrap_or(0x14)
        } else {
            0
        };
        let mut rng = || (self.next_rand() & 0x7FFF) as i32;
        legaia_engine_battle_vm::battle_action::redirect_dead_target(
            legaia_engine_battle_vm::battle_action::RedirectQuery {
                target_slot: to_retail(target),
                category,
                param0,
            },
            party_count,
            monster_count,
            &mut rng,
            is_alive,
            |_| cast_class,
        )
        .map_or(target, to_engine)
    }

    /// Apply one generic physical attack from the active attacker to its
    /// resolved target as an **immediate** combo: every swing of the AGL
    /// budget rolls through the retail melee kernel
    /// ([`legaia_engine_battle_vm::battle_formulas::physical_predamage`], the body
    /// of `FUN_801EC3E4`) and accumulates, then the total lands on live HP
    /// once - the retail accumulate / apply shape without a clip to pace it.
    ///
    /// This is the path for an attacker whose stream carries no bytes: a
    /// monster with no attack entries in its catalog (the synthetic
    /// catalog), whose swing count is the AGL budget
    /// ([`Self::arm_monster_strike_budget`]). Every actor with a seeded
    /// stream is paced by the hit-event driver instead.
    ///
    /// REF: FUN_801EC3E4
    pub(in crate::world) fn apply_basic_attack(&mut self) {
        let attacker = self.battle_ctx.active_actor;
        let party_count = self.party.party_count.max(1);
        let strikes = if attacker >= party_count {
            self.battle.monster_strike_budget.max(1)
        } else {
            1
        };
        let committed = self
            .actors
            .get(attacker as usize)
            .map(|a| a.battle.current_anim)
            .unwrap_or(0);
        let mut target = None;
        for n in 0..strikes {
            let Some(t) = self.resolve_attack_target(attacker) else {
                break;
            };
            target = Some(t);
            // The total lands after the last strike, which is the one hit the
            // kill check sees.
            let last = n + 1 == strikes;
            self.land_melee_hit(attacker, t, BASIC_ATTACK_COMMAND, committed, false, last);
        }
        if let Some(t) = target {
            self.apply_combo_total(t);
        }
    }
}

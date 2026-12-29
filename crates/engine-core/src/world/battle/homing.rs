//! The move projectile's **homing slots** - the per-slot flight of
//! `FUN_801E09F8`'s effect-child driver
//! ([`legaia_engine_effects::action_effect_script::HomingSlots`]), seated on the world.
//!
//! The effect script's terminator seeds them beside the move-FX streak;
//! the battle frame flies them. What reads them is the cast camera: case `7`
//! of `FUN_801DC0A0` hands on to the projectile shot `8` once the census
//! counts a child, and case `8` frames slot `0`
//! (`crate::battle_cam_inputs::spell_cam_inputs`).

use super::*;
use legaia_engine_effects::action_effect_script::TargetBand;

impl World {
    /// The terminator's seed (`FUN_801DEA50`, `0x801DF298..0x801DF3DC`):
    /// every slot at the launch point, and slot `i` of the band aimed at the
    /// band's `i`-th seat while that seat is alive and is not the context's
    /// active actor `ctx[+0x13]` (`lbu v0,0x13(v0)` / `beq v0,a0` at
    /// `0x801DF378..0x801DF380`) - the acting seat, not the stepped one, so
    /// a script stepped on another seat aims at its own stepper too.
    ///
    /// The band's two whole-side codes are in retail numbering (party
    /// `0..=2`, monsters `3..=6`); a single-seat band is the caster's own
    /// `+0x1DD`, which the engine keeps as an engine actor index.
    ///
    /// PORT: FUN_801DEA50 (`0x801DF2E4..0x801DF3DC`, the homing seed)
    pub(in crate::world) fn seed_homing_slots(
        &mut self,
        caster: usize,
        band: TargetBand,
        record: Option<usize>,
        launch: (i32, i32, i32),
    ) {
        let seats = self.battle_seat_map();
        let seat_of = |retail: u8| -> Option<usize> {
            match (band.first, band.last) {
                (3, 6) | (0, 2) => seats.engine(retail).map(usize::from),
                _ => Some(usize::from(retail)),
            }
        };
        let mut seats = [None; legaia_engine_effects::action_effect_script::HOMING_SLOTS];
        let mut children = [0u8; legaia_engine_effects::action_effect_script::HOMING_SLOTS];
        for (i, retail) in (band.first..=band.last).enumerate() {
            let Some(e) = seat_of(retail) else {
                continue;
            };
            let Some(a) = self.actors.get(e) else {
                continue;
            };
            if i >= seats.len()
                || !a.active
                || a.battle.hp == 0
                || e == usize::from(self.battle_ctx.active_actor)
            {
                continue;
            }
            seats[i] = Some([
                i32::from(a.move_state.world_x),
                i32::from(a.move_state.world_y),
                i32::from(a.move_state.world_z),
            ]);
            children[i] = e as u8 + 1;
        }
        self.casting
            .homing
            .seed(record, launch, &seats, |i| children[i]);
        // A new flight's slots own no handle until they spawn one.
        for scene in &mut self.casting.active_action_fx {
            scene.homing_slot = None;
        }
        // A cast's fold would stage the move's two lists at the target in one
        // go (`World::request_move_fx_spawn`); it leaves them to this flight
        // when the caster's script still had this terminator ahead
        // (`CastFxState::homing_takes_lists`). An action with no fold (a
        // physical strike) keeps the effects its own paths draw, and its
        // flight only moves the camera's point.
        //
        // The flight also takes them when the fold is still to come: retail
        // has no fold - `FUN_801E09F8` spawns the lists from this flight
        // whatever the order - so a cast whose terminator runs first emits
        // here, and the fold, finding the flight holds the lists, stages
        // nothing ([`legaia_engine_battle_loop::cast_fx_state::CastFxState::homing_holds_lists`]).
        let fold_took = std::mem::take(&mut self.casting.homing_takes_lists);
        let fold_pending = !fold_took && self.cast_fold_pending(caster);
        self.casting.homing.emits = fold_took || fold_pending;
        self.casting.homing_holds_lists = fold_pending.then_some(caster as u8);
    }

    /// Whether a landed flight belongs to a monster's cast in the action SM's
    /// Spirit / Item band (`0x3C..=0x40`), the band a monster's heal or buff
    /// (a spell record class under `0x14`) runs through. That band owes no
    /// cast fold: its outcome is `0x3F`'s applier call
    /// ([`Self::fold_battle_item_action`]), and the flight's hit is the hit
    /// arm's own damage roll.
    fn spirit_band_flight(&self, caster: u8) -> bool {
        use legaia_engine_battle_vm::battle_action::ActionState;
        caster >= self.party.party_count
            && (ActionState::SpiritPreArm.as_byte()..=ActionState::SpiritPostDamage.as_byte())
                .contains(&self.battle_ctx.action_state)
    }

    /// The effect-child hit arm on a Spirit-band flight's victim. The arm
    /// does not ask what the cast is: it rolls `FUN_801DD0AC` on the move-power
    /// row the caster's `+0x1DF` maps to (`0x801F4E64`, `lbu a0,-0x1(v1)` /
    /// `jal 0x801DD0AC` at `0x801E1888..0x801E188C`) and takes the roll off
    /// the victim's HP through the safe applier (`0x801E1924..0x801E1960`),
    /// pushing the number onto the readout ring (`0x801E18B0..0x801E1918`).
    /// So an Orb's Heal strikes the ally it is about to heal: retail's Killer
    /// Bee goes `96 -> 46` on the landing, then `+200` at `0x3F`.
    ///
    /// PORT: FUN_801E09F8 (`0x801E1844..0x801E1A68`, the hit arm's damage roll)
    /// REF: FUN_801DD0AC (the roll, through `World::enemy_move_predamage`)
    pub(in crate::world) fn land_spirit_band_flight_hit(&mut self, caster: u8, victim: u8) {
        let spell = self
            .actors
            .get(usize::from(caster))
            .map(|a| a.battle.params[0])
            .unwrap_or(0);
        // A heal's map entry is `0`, and row `0` of the table is all zeros:
        // retail rolls it as power `0` (the stat terms alone), where the
        // port's map lookup reads `0` as "no record".
        let power = self.enemy_move_power(caster, spell).unwrap_or(0);
        let Some(amount) = self.enemy_move_predamage(caster, victim, power, spell) else {
            return;
        };
        let stoned = self.battle.actor_is_petrified(victim);
        self.fold_spell_outcome(legaia_engine_battle::spells::SpellOutcome::Damage {
            target: victim,
            amount,
            element: legaia_engine_battle::spells::SpellElement::Neutral,
            weakness: false,
        });
        if !stoned {
            self.turn_victim_to_caster(victim, caster);
        }
    }

    /// The terminator's own spawns, the run of bytes from record `+0x0E` up to
    /// the first zero: a bit-7 byte goes to the 2D pool `FUN_801DFDF0` at slot
    /// `k`'s position and heading, any other to the `0x801F6324` prototype at
    /// slot `0`'s position and rotation trio, and its actor becomes slot `k`'s
    /// handle. The run does not wait on the flight and has no fold to defer
    /// to. Aluru Cannon's `2C 29` is the charge at the muzzle, up before the
    /// slot's phase `1` is out. `0x801F6418`'s CLUT stage is the table arm's.
    // PORT: FUN_801DEA50 (`0x801DF3E0..0x801DF508`, the `+0x0E` launch run)
    pub(in crate::world) fn spawn_launch_run(&mut self, caster: usize, record: Option<usize>) {
        use legaia_engine_effects::action_effect_script as fx;
        let Some(raw) = record.and_then(|idx| {
            let cat = self.tables.move_power.as_ref()?;
            cat.record_at_index(idx).map(|rec| rec.raw)
        }) else {
            return;
        };
        let slots = self.casting.homing.slots;
        for (k, &byte) in raw[0x0E..].iter().take_while(|&&b| b != 0).enumerate() {
            let direct = byte & fx::EFFECT_DIRECT_BIT != 0;
            let s = slots[if direct { k.min(slots.len() - 1) } else { 0 }];
            self.battle.effect_spawns.push(
                legaia_engine_battle::battle_events::BattleEffectSpawn {
                    actor_slot: caster as u8,
                    effect: byte & !fx::EFFECT_DIRECT_BIT,
                    direct,
                    at: (s.pos[0], s.pos[1], s.pos[2]),
                    facing: s.heading,
                    homing_slot: Some(k.min(slots.len() - 1) as u8),
                    table_scale: fx::TABLE_SCALE_SEED,
                    follow_legs: None,
                },
            );
        }
    }

    /// Whether actor `slot`'s committed action is a cast whose fold
    /// (`World::cast_spell_on_slots`) will stage a move-FX scene that has not
    /// run yet: a Magic-category action (`+0x1DE == 2`) on a move that is
    /// not a player summon and carries spawnable effect lists.
    fn cast_fold_pending(&self, slot: usize) -> bool {
        let Some(a) = self.actors.get(slot) else {
            return false;
        };
        let move_id = a.battle.params.first().copied().unwrap_or(0);
        a.battle.action_category
            == legaia_engine_battle_vm::battle_action::ActionCategory::Magic.as_byte()
            && !legaia_engine_effects::summon::PLAYER_SUMMON_IDS.contains(&move_id)
            && self
                .tables
                .move_power
                .as_ref()
                .is_some_and(|cat| cat.move_has_spawn_fx(move_id))
    }

    /// Whether actor `slot`'s committed effect script has a terminator
    /// record at or past its cursor - the record whose step seeds the homing
    /// slots ([`Self::seed_homing_slots`]).
    pub(in crate::world) fn effect_script_terminates(&self, slot: usize) -> bool {
        use legaia_engine_effects::action_effect_script as fx;
        let Some(a) = self.actors.get(slot) else {
            return false;
        };
        let Some(script) = a.battle_effect_script.as_ref() else {
            return false;
        };
        (a.battle_effect_cursor..fx::MAX_CURSOR)
            .map_while(|c| fx::EffectRecord::at(script, c))
            .any(|r| r.is_terminator())
    }

    /// `(ctx[+0x24E..=+0x251], ctx[+0x252..=+0x255])` as the cast census
    /// reads them: each slot's phase byte and child byte. All zero while the
    /// flight has no record to fly on, since [`Self::tick_homing_slots`]
    /// would never free such a slot.
    ///
    /// REF: FUN_801E09F8 (census head, `0x801E0B6C..0x801E0BF0`)
    pub(in crate::world) fn homing_child_slots(&self) -> ([u8; 4], [u8; 4]) {
        let h = &self.casting.homing;
        let flies = h.record.is_some_and(|idx| {
            self.tables
                .move_power
                .as_ref()
                .is_some_and(|cat| cat.record_at_index(idx).is_some())
        });
        if !flies {
            return ([0; 4], [0; 4]);
        }
        (h.slots.map(|s| s.phase), h.slots.map(|s| s.child))
    }

    /// One battle frame of the homing slots, after the streak's own counter
    /// walk (slot `0`'s phase-`1` word).
    pub(in crate::world) fn tick_homing_slots(&mut self) {
        let counter = self.casting.move_fx_streak.counter_word;
        self.tick_homing_slots_with(None, counter);
    }

    /// [`Self::tick_homing_slots`] as one battle pass of `step` vsyncs
    /// (`HomingSlots::step_pass`), with slot `0`'s phase-`1` word as the
    /// pass found it.
    pub(in crate::world) fn tick_homing_slots_pass(&mut self, step: u8, streak_before: u16) {
        self.tick_homing_slots_with(Some(step), streak_before);
    }

    fn tick_homing_slots_with(&mut self, pass_step: Option<u8>, counter: u16) {
        // The landed bolts are this pass's calls, or none.
        self.battle.flight_ribbons = None;
        self.battle.flight_ribbon_seeds = None;
        self.battle.flight_ribbon_quads = None;
        let Some(idx) = self.casting.homing.record else {
            return;
        };
        let Some(raw) = self
            .tables
            .move_power
            .as_ref()
            .and_then(|cat| cat.record_at_index(idx))
            .map(|rec| rec.raw)
        else {
            return;
        };
        let actors = &self.actors;
        let target = |child: u8| -> Option<[i32; 3]> {
            let a = actors.get(usize::from(child).checked_sub(1)?)?;
            a.active.then(|| {
                [
                    i32::from(a.move_state.world_x),
                    i32::from(a.move_state.world_y),
                    i32::from(a.move_state.world_z),
                ]
            })
        };
        let mut homing = self.casting.homing;
        let spawns = match pass_step {
            Some(step) => homing.step_pass(&raw, counter, step, target),
            None => homing.step(&raw, counter, target),
        };
        self.casting.homing = homing;
        // A tracking record drags each slot's handle onto the slot's fresh
        // position between spawns (`0x801E10CC..0x801E1108`). The handle is
        // the actor the slot's last table spawn made: the spawn stores it in
        // `ctx[+0x1018 + slot * 4]` as it links it (`sw v0,0x1018(v1)` at
        // `0x801E1238`), so the pass after a spawn drags the new node, which
        // the draw that spawned it already drew unmoved
        // (`World::stage_draw_spawn`). A spawn the anim walk queued and the
        // host has not routed yet is still pending: its seat takes the drag.
        for (slot, pos) in homing.follows.iter().enumerate() {
            let Some(p) = pos else {
                continue;
            };
            let p = p.map(|v| v.clamp(i16::MIN as i32, i16::MAX as i32) as i16);
            if let Some(s) = self
                .battle
                .effect_spawns
                .iter_mut()
                .chain(self.battle.draw_spawns.iter_mut())
                .filter(|s| !s.direct && s.homing_slot == Some(slot as u8))
                .last()
            {
                s.at = (i32::from(p[0]), i32::from(p[1]), i32::from(p[2]));
                continue;
            }
            for scene in &mut self.casting.active_action_fx {
                if scene.homing_slot == Some(slot as u8) {
                    scene.drag_handle(p);
                }
            }
        }
        // Every phase-`3` pass stores the record's impact selector and its
        // tint on the slot's victim (`0x801E1560..0x801E15EC`), so the tint
        // holds from the landing to the hit; the cast fold's own store at
        // the hit (`World::apply_enemy_move_status`) is the same triple.
        for child in homing.landed.iter().filter(|&&child| child != 0) {
            self.arm_impact_tint(usize::from(child - 1), raw[0x0A]);
        }
        for child in homing.shocks.iter().filter(|&&child| child != 0) {
            if let Some(a) = self.actors.get_mut(usize::from(child - 1)) {
                a.battle.anim_rate = legaia_engine_battle_vm::battle_anim_rate::AnimRate(0x20);
            }
        }
        // And each such pass with the counter still running draws one streak
        // ribbon per `0xFF` byte of the `+0x16` list at the slot's position,
        // in the record's trail (`0x801E17EC..0x801E1834`). A slot in flight
        // draws one per `0xFF` byte of the `+0x12` list at its head first
        // (`0x801E1284..0x801E12D8`), so a record whose flight list is bolts
        // trails them all the way in; retail's slot loop runs both for one
        // slot before the next.
        let count = |list: &[u8]| list.iter().filter(|&&b| b == 0xFF).count();
        let (trails, bolts) = (count(&raw[0x12..0x16]), count(&raw[0x16..0x1A]));
        let mut ring = legaia_engine_cast::cast_module_camera::CastRibbonRing {
            points: [[0; 3]; legaia_engine_cast::cast_module_camera::RIBBON_CALLS],
            trail_id: raw[0x0B],
            count: 0,
        };
        let clamp =
            |p: [i32; 3]| p.map(|v| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16);
        // The slot loop runs one slot to its end before the next
        // (`0x801E0F7C..0x801E1A70`, on `s3`): a flying or landed slot's
        // ribbons, or the hit of a slot whose counter has run out. So a
        // later slot's bolts draw their words behind an earlier slot's
        // damage roll, and its hit behind the earlier slots' bolts.
        let caster = self.battle_ctx.active_actor;
        let folds = self
            .casting
            .pending_cast
            .as_ref()
            .is_some_and(|pc| pc.on_flight && pc.caster == caster);
        let spirit = !folds && self.spirit_band_flight(caster);
        for i in 0..homing.slots.len() {
            let dealt = ring.count;
            let trail = homing.trails[i].map(|p| (clamp(p), trails));
            let shock = (homing.shocks[i] != 0).then(|| (clamp(homing.slots[i].pos), bolts));
            for (p, n) in trail.into_iter().chain(shock) {
                for _ in 0..n {
                    if let Some(slot) = ring.points.get_mut(usize::from(ring.count)) {
                        *slot = p;
                        ring.count += 1;
                    }
                }
            }
            if ring.count > dealt {
                self.battle.flight_ribbons = Some(ring);
                self.deal_flight_ribbon_rands_from(&ring, dealt);
            }
            let child = homing.hits[i];
            if child == 0 {
                continue;
            }
            // A landed slot's hit opens on the record's impact cue
            // (`lbu a0,0xd(v0)` / `jal 0x8004FCC8` at `0x801E184C..0x801E1854`).
            // Id `0` rings `-1`, which the drainer never plays.
            if raw[0x0D] != 0 {
                self.dispatch_battle_cue(u16::from(raw[0x0D]));
            }
            // The hit (`0x801E1844..0x801E1A68`): the cast that rides this
            // flight folds onto that slot's victim now.
            let victim = child - 1;
            if folds {
                self.fold_pending_cast_target(victim);
            } else if spirit {
                self.land_spirit_band_flight_hit(caster, victim);
            }
        }
        if !homing.emits {
            return;
        }
        // Each list byte goes where the effect script's own records go: bit
        // 7 to the 2D pool `FUN_801DFDF0` at the slot's heading, the rest to
        // the `0x801F6324` prototype scene with its CLUT stage
        // (`0x801E1178..0x801E1238`).
        // From the draw, what a list spawns is a node linked behind the
        // pass's tick walk: the fade actor and the pool's children first
        // tick, and first show, on the next pass
        // (`World::release_draw_spawns`); a prototype node is linked ahead
        // of list 1's render and draws on this pass on its seat run alone
        // (`World::stage_draw_spawn`).
        let from_draw = self.battle.in_draw_cast_tick;
        for s in spawns {
            // The landing list's `0x64` is a screen flash, not a spawn
            // (`FUN_80024E80(0x801C9070, 2)` at `0x801E1530`); retail's fade
            // actors run side by side, so it takes a seat of its own.
            if s.flash {
                if from_draw {
                    self.battle.draw_flashes = self.battle.draw_flashes.saturating_add(1);
                } else {
                    self.push_homing_flash();
                }
                continue;
            }
            let direct =
                s.effect & legaia_engine_effects::action_effect_script::EFFECT_DIRECT_BIT != 0;
            // A bit-7 byte from the draw seats its pool master on the spot
            // (`jal 0x801DFDF0` at `0x801E11A0` / `0x801E1434`), behind the
            // pass's walker sweep and ahead of the bodies' burning puffs the
            // same draw sheds (`0x8004A820`): a `--fx-spawns` recording of
            // Fire Claw's landing pass holds the flight's `0x11`, the
            // landing's `0x11`, then the victim's `0x0B`, and the pool's
            // children and their `rand()` draws follow that order. Its
            // children first tick on the next pass's sweep either way; only a
            // prototype node waits for the next pass's tick walk.
            if from_draw && direct {
                self.flush_queued_pool_spawns();
                let at =
                    s.at.map(|v| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16);
                self.spawn_effect_caught_up(
                    s.effect & !legaia_engine_effects::action_effect_script::EFFECT_DIRECT_BIT,
                    at,
                    s.heading,
                    0,
                );
                continue;
            }
            let list = if from_draw {
                &mut self.battle.draw_spawns
            } else {
                &mut self.battle.effect_spawns
            };
            list.push(legaia_engine_battle::battle_events::BattleEffectSpawn {
                actor_slot: caster,
                effect: s.effect & !legaia_engine_effects::action_effect_script::EFFECT_DIRECT_BIT,
                direct: s.effect & legaia_engine_effects::action_effect_script::EFFECT_DIRECT_BIT
                    != 0,
                at: (s.at[0], s.at[1], s.at[2]),
                facing: s.heading,
                homing_slot: Some(s.slot),
                table_scale: legaia_engine_effects::action_effect_script::TABLE_SCALE_SEED,
                follow_legs: None,
            });
        }
    }

    /// Seat the pool masters this pass's anim tick queued
    /// (`World::route_battle_effect_spawns`'s direct form) ahead of a spawn
    /// the draw makes: retail's effect-script walk calls `FUN_801DFDF0`
    /// (`0x801DEEA4`) in the anim tick, before the draw's flight lists do
    /// (`0x801E11A0`), and the pool takes its masters in call order. Each
    /// takes the sweeps this pass's walker already gave the rest, as the
    /// host's routing would. The table form stays queued for the host.
    fn flush_queued_pool_spawns(&mut self) {
        if !self.battle.effect_spawns.iter().any(|s| s.direct) {
            return;
        }
        let owed = self.battle.anim_pass_vsyncs;
        let queued = std::mem::take(&mut self.battle.effect_spawns);
        for s in queued {
            if s.direct {
                let at = [s.at.0, s.at.1, s.at.2]
                    .map(|v| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16);
                self.spawn_effect_caught_up(s.effect, at, s.facing, owed);
            } else {
                self.battle.effect_spawns.push(s);
            }
        }
    }

    /// Seat the pool masters the anim tick queued (the direct form of
    /// [`Self::battle`]`.effect_spawns`) with no catch-up, ahead of the
    /// frame's walker, which sweeps them with the rest; the table form stays
    /// queued for the host's routing.
    ///
    /// The burst-trigger ids `4` / `0x13` run their burst
    /// (`World::seat_run_hit_bursts`) once every spawn of the pass is seated:
    /// its thirty-six draws fall behind the legs of the masters the same
    /// script spawns after the trigger, and ahead of the one walk over every
    /// master. A `--fx-spawns` recording of `battle_map03_scale_lizard_strike`
    /// seats the trigger (`ra` `0x801DFE8C`) and then effect `1` on one seed
    /// word, deals effect `1`'s sixteen leg pairs (`0x801DFF6C` /
    /// `0x801DFFD4`), and only then the burst's first word (`0x801F3154`).
    /// Run on the spot, the burst took the legs' words: every spark and every
    /// puff of such a hit flew off another child's. With
    /// `WorldToggles::battle_burst_spawn_order` off they stay queued for the
    /// host's routing, behind the walk: the older masters' mirror draws then
    /// take the burst's first words. Returns whether a burst was seated
    /// beside other live slots.
    ///
    /// REF: FUN_801DEA50, FUN_801DFDF0
    ///
    /// The seat and its bursts are two steps of the pass: the legs are the
    /// anim tick's, the bursts the part list's walk behind every node of
    /// list `0` ([`Self::run_bursts_behind_seats`]), and the clip-tag arms of
    /// `FUN_8004CE2C` (from the list's template tick, `jal` at `0x8004DC4C`)
    /// draw between the two.
    pub(in crate::world) fn seat_queued_pool_spawns_ahead_of_walker(&mut self) -> bool {
        use legaia_engine_effects::action_effect_script as fx;
        self.casting.bursts_seated_in_pass = 0..0;
        let bursts = self.toggles.battle_burst_spawn_order;
        let early = |s: &legaia_engine_battle::battle_events::BattleEffectSpawn| {
            s.direct && (bursts || vm::battle_burst::trigger_for_effect(s.effect).is_none())
        };
        if !self.battle.effect_spawns.iter().any(early) {
            return false;
        }
        let queued = std::mem::take(&mut self.battle.effect_spawns);
        let pool = &self.effect_pool;
        let mut busy = pool.master_slots.iter().any(|m| m.child_count != 0)
            || pool.children.iter().any(|c| c.frame_count != 0);
        let mut burst = false;
        // A trigger with a part node seated behind it in the pass: a table
        // spawn, another trigger, or the floor ring codes `0x81..=0x83` seat
        // beside their pool child (`0x801DEEC0..0x801DEF08`).
        let last_node = queued.iter().rposition(|s| {
            !s.direct
                || vm::battle_burst::trigger_for_effect(s.effect).is_some()
                || fx::seats_floor_part(s.effect | fx::EFFECT_DIRECT_BIT)
        });
        for (i, s) in queued.into_iter().enumerate() {
            if early(&s) {
                let at = [s.at.0, s.at.1, s.at.2]
                    .map(|v| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16);
                self.seat_effect_master(s.effect, at, s.facing);
                if vm::battle_burst::trigger_for_effect(s.effect).is_some() {
                    if let Some(t) = self.casting.pending_burst_triggers.last_mut() {
                        t.3 = last_node.is_some_and(|l| l > i);
                    }
                    burst = true;
                } else {
                    busy = true;
                }
            } else {
                self.battle.effect_spawns.push(s);
            }
        }
        burst && busy
    }

    /// Run the bursts [`Self::seat_queued_pool_spawns_ahead_of_walker`] left
    /// queued: behind every spawn of the pass, not inside their own.
    pub(in crate::world) fn run_bursts_behind_seats(&mut self) {
        if self.casting.pending_burst_triggers.is_empty() {
            return;
        }
        let scenes = self.casting.active_action_fx.len();
        self.seat_run_hit_bursts();
        self.casting.bursts_seated_in_pass = scenes..self.casting.active_action_fx.len();
    }

    /// The landing flash's fade actor.
    fn push_homing_flash(&mut self) {
        let (mut t, id) = legaia_engine_effects::action_effect_script::homing_flash_template();
        t.mode[2] = id;
        self.presentation
            .module_fades
            .push(legaia_engine_system::fade::FadeState::load(&t));
    }

    /// Hand on the landing flashes the last pass's draw raised
    /// (`BattleState::draw_flashes`): the head of the pass that first ticks
    /// their fade actors. The draw's prototype spawns are staged on their own
    /// pass (`World::stage_draw_spawn`).
    pub(in crate::world) fn release_draw_spawns(&mut self) {
        for _ in 0..std::mem::take(&mut self.battle.draw_flashes) {
            self.push_homing_flash();
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::world::World;
    use legaia_engine_mode::mode::SceneMode;
    use legaia_engine_system::sound_state::SfxRingOp;
    use legaia_game_tables::move_power::{
        MOVE_ID_INDEX_MAP_FILE_OFFSET, MOVE_POWER_RECORD_STRIDE, MOVE_POWER_TABLE_FILE_OFFSET,
    };

    /// Aluru Cannon's retail recording rings `0x49` on the pass its slot lands
    /// (`FUN_8004FCC8` from `0x801E1854`, `record[+0x0D]`).
    fn world_with_a_landing_flight(cue: u8) -> World {
        let mut buf = vec![0u8; MOVE_POWER_TABLE_FILE_OFFSET + 44 * MOVE_POWER_RECORD_STRIDE + 64];
        buf[MOVE_ID_INDEX_MAP_FILE_OFFSET + 4] = 1;
        buf[MOVE_POWER_TABLE_FILE_OFFSET + MOVE_POWER_RECORD_STRIDE] = 1;
        buf[MOVE_POWER_TABLE_FILE_OFFSET + MOVE_POWER_RECORD_STRIDE + 0x0D] = cue;
        let mut world = World {
            mode: SceneMode::Battle,
            ..World::default()
        };
        world.tables.move_power = Some(
            legaia_engine_battle::move_power::MovePowerCatalog::from_overlay_0898(&buf)
                .expect("synthetic catalog parses"),
        );
        world.actors[0].active = true;
        world.casting.homing.seed(
            Some(1),
            (0, 0, 0),
            &[Some([0, 0, 0]), None, None, None],
            |i| u8::from(i == 0),
        );
        world
    }

    fn ticks(world: &mut World) -> Vec<SfxRingOp> {
        for _ in 0..8 {
            world.tick_homing_slots();
        }
        std::mem::take(&mut world.audio.sfx_ring_ops)
    }

    #[test]
    fn a_landed_slot_rings_the_record_cue_once() {
        let mut world = world_with_a_landing_flight(0x49);
        assert_eq!(
            ticks(&mut world),
            vec![SfxRingOp::PushUnlessSustained {
                id: 0x49,
                key: 0x49 + 0x19C
            }]
        );
    }

    #[test]
    fn the_terminator_spawns_its_launch_run_up_to_the_zero() {
        let mut buf = vec![0u8; MOVE_POWER_TABLE_FILE_OFFSET + 44 * MOVE_POWER_RECORD_STRIDE + 64];
        let rec = MOVE_POWER_TABLE_FILE_OFFSET + MOVE_POWER_RECORD_STRIDE;
        buf[MOVE_ID_INDEX_MAP_FILE_OFFSET + 4] = 1;
        buf[rec] = 1;
        // Aluru Cannon's run, then a list byte past the zero the walk never reads.
        buf[rec + 0x0E] = 0x2C;
        buf[rec + 0x0F] = 0x29;
        buf[rec + 0x12] = 0x2A;
        let mut world = World {
            mode: SceneMode::Battle,
            ..World::default()
        };
        world.tables.move_power = Some(
            legaia_engine_battle::move_power::MovePowerCatalog::from_overlay_0898(&buf)
                .expect("synthetic catalog parses"),
        );
        world
            .casting
            .homing
            .seed(Some(1), (5, -6, 7), &[None; 4], |_| 0);
        world.spawn_launch_run(4, Some(1));
        let spawns = world.drain_battle_effect_spawns();
        assert_eq!(
            spawns
                .iter()
                .map(|s| (s.effect, s.direct, s.at, s.homing_slot))
                .collect::<Vec<_>>(),
            vec![
                (0x2C, false, (5, -6, 7), Some(0)),
                (0x29, false, (5, -6, 7), Some(1)),
            ]
        );
    }

    /// A fade actor or an effect child the cast tick links from the draw
    /// first ticks on the next pass: the draw's cast tick holds its spawns,
    /// and the next pass's head hands them on.
    #[test]
    fn the_draws_cast_tick_holds_its_flashes_and_routes_its_spawns_on_its_pass() {
        let landing = |from_draw: bool| {
            let mut world = world_with_a_landing_flight(0x49);
            let cat = world.tables.move_power.as_ref().expect("catalog");
            let mut raw = cat.record_at_index(1).expect("record").raw;
            raw[0x16] = 0x64;
            raw[0x17] = 0x2A;
            let mut buf =
                vec![0u8; MOVE_POWER_TABLE_FILE_OFFSET + 44 * MOVE_POWER_RECORD_STRIDE + 64];
            buf[MOVE_ID_INDEX_MAP_FILE_OFFSET + 4] = 1;
            let rec = MOVE_POWER_TABLE_FILE_OFFSET + MOVE_POWER_RECORD_STRIDE;
            buf[rec..rec + raw.len()].copy_from_slice(&raw);
            world.tables.move_power = Some(
                legaia_engine_battle::move_power::MovePowerCatalog::from_overlay_0898(&buf)
                    .expect("synthetic catalog parses"),
            );
            world.battle.in_draw_cast_tick = from_draw;
            world.casting.homing.emits = true;
            for _ in 0..8 {
                world.tick_homing_slots();
            }
            world
        };
        let direct = landing(false);
        let fades = direct.presentation.module_fades.len();
        let spawns = direct.battle.effect_spawns.len();
        assert!(fades > 0 && spawns > 0, "{fades} {spawns}");

        let mut held = landing(true);
        assert!(held.presentation.module_fades.is_empty());
        assert!(held.battle.effect_spawns.is_empty());
        assert_eq!(held.battle.draw_spawns.len(), spawns);
        held.release_draw_spawns();
        assert_eq!(held.presentation.module_fades.len(), fades);
        assert!(held.battle.effect_spawns.is_empty());
        // The draw's spawns route on their own pass, each as a table stage.
        let routed = held.route_battle_effect_spawns();
        assert_eq!(routed.len(), spawns);
        assert!(routed.iter().all(|r| r.table_staged.is_some()));
        assert!(held.battle.draw_spawns.is_empty());
    }

    /// Thunder Burst's record: four `0xFF` bytes in the flight list and four
    /// in the landing list. Two slots landing on one pass make eight calls
    /// each beside the four of a slot already down, and every one is dealt.
    #[test]
    fn two_slots_landing_on_one_pass_deal_every_bolt() {
        let mut world = world_with_a_landing_flight(0);
        let mut buf = vec![0u8; MOVE_POWER_TABLE_FILE_OFFSET + 44 * MOVE_POWER_RECORD_STRIDE + 64];
        let rec = MOVE_POWER_TABLE_FILE_OFFSET + MOVE_POWER_RECORD_STRIDE;
        buf[MOVE_ID_INDEX_MAP_FILE_OFFSET + 4] = 1;
        buf[rec] = 1;
        buf[rec + 0x07] = 1;
        buf[rec + 0x08] = 0x30;
        buf[rec + 0x12..rec + 0x1A].fill(0xFF);
        world.tables.move_power = Some(
            legaia_engine_battle::move_power::MovePowerCatalog::from_overlay_0898(&buf)
                .expect("synthetic catalog parses"),
        );
        let seat = Some([0, 0, 0]);
        world
            .casting
            .homing
            .seed(Some(1), (0, 0, 0), &[seat, seat, seat, None], |i| {
                i as u8 + 1
            });
        for (i, slot) in world.casting.homing.slots.iter_mut().enumerate().take(3) {
            world.actors[i].active = true;
            slot.phase = if i == 0 { 3 } else { 2 };
            slot.counter = 0x40;
        }
        world.tick_homing_slots_pass(4, 0);
        assert_eq!(world.battle.flight_ribbons.map(|r| r.count), Some(20));
        let quads = world.battle.flight_ribbon_quads.as_ref().expect("dealt");
        assert_eq!(quads.len(), 20);
        assert!(quads.iter().all(|q| !q.is_empty()));
    }

    #[test]
    fn a_record_with_no_cue_rings_nothing() {
        let mut world = world_with_a_landing_flight(0);
        assert_eq!(ticks(&mut world), vec![]);
    }
}

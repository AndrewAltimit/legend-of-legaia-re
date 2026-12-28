//! Summon scene-graph spawn, tick and part-draw projection, plus the pending
//! summon-spawn request.

use super::*;

impl World {
    /// Spawn a Seru-magic summon scene-graph from a parsed stager overlay (e.g.
    /// extraction PROT 0903, Gimard *Burning Attack*) at `origin` (world units).
    /// `record_bytes` is the overlay's raw bytes (the buffer `overlay` was parsed
    /// from); `model_base` is the pool index a part's `model_sel == 0` resolves to
    /// (the summon's mesh-set base, e.g. [`legaia_engine_scene_host::scene_host::GIMARD_TAIL_FIRE_MODEL_INDEX`]).
    /// Replaces any in-flight summon. Tick it with [`Self::tick_summon`].
    ///
    /// NOTE this drives the engine's **move-VM scene-graph stand-in**
    /// ([`legaia_engine_effects::summon::SummonScene`]), not the faithful player-summon render. A
    /// live trace resolved that retail draws the player summon as an ordinary
    /// battle actor via the per-object TRS-keyframe path `FUN_80048A08` /
    /// `FUN_8004998C` (ported in [`legaia_engine_vm::anim_vm`]); see the
    /// `SummonScene` module reconciliation note.
    // REF: FUN_80048A08 (faithful player-summon render = battle-actor TRS-keyframe draw)
    pub fn spawn_summon(
        &mut self,
        overlay: &legaia_overlay_images::summon_overlay::SummonOverlay,
        record_bytes: &[u8],
        model_base: usize,
        origin: [i16; 3],
    ) {
        self.casting.active_summon = Some(legaia_engine_effects::summon::SummonScene::spawn(
            overlay,
            record_bytes,
            model_base,
            origin,
        ));
    }

    /// Advance the active summon one frame through the move VM. No-op when no
    /// summon is playing; drains the scene once every part has finished.
    /// `frame_delta` is the per-part wait-timer drain (anim-speed × frame-rate).
    pub fn tick_summon(&mut self, frame_delta: u16) {
        if self.casting.active_summon.is_none() {
            return;
        }
        // On retail's battle cadence the parts take one part tick a battle
        // frame, scaled by the step ([`Self::summon_fx_pass_vsyncs`]).
        let pass = self.summon_fx_pass_vsyncs();
        if pass == 0 {
            return;
        }
        let channel_delta = self.effect_channel_delta() * u16::from(pass);
        let frame_delta = frame_delta.saturating_mul(u16::from(pass));
        let Some(mut scene) = self.casting.active_summon.take() else {
            return;
        };
        // Retail ticks the parts ahead of the draw's effect-pool walk, so what
        // a stager draws comes off the stream before the walker's mirror
        // words. Megaton Press's ring of rocks drew four words late on the
        // pass the flinch's dust was seeded, and every rock of it flew
        // elsewhere. Only where nothing but the walker drew since.
        // REF: FUN_8002519C, FUN_800480D8 (`jal 0x801E0080` at `0x80048128`)
        let walker = self
            .battle
            .walker_mirror_deal
            .take()
            .filter(|(_, behind, _)| *behind == self.rng_state);
        if let Some((ahead, _, _)) = walker {
            self.rng_state = ahead;
            self.effect_pool.mirror_deals.clear();
            self.effect_pool.hold_mirrors = true;
        }
        // A part a module arm seated earlier this frame is still unrun here:
        // the scene tick below gives it the seater's VM run and then this
        // frame's part tick, whose mode-3 arm follows it.
        let unrun: Vec<usize> = scene
            .parts
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.finished && p.state.pc == 2 && p.state.wait_timer == -1)
            .map(|(i, _)| i)
            .collect();
        self.integrate_battle_part_cyclers(&mut scene.parts, pass);
        {
            // Borrow split: the move-VM host borrows the rest of `World` (sin
            // LUT etc.) while the scene's part states live in `scene`, taken out
            // above. `current_slot = None` - summon parts are not World actors,
            // so the slot-routed callbacks are inert for them.
            let mut host = MoveVmHostImpl {
                world: self,
                current_slot: None,
                deferred_writes: std::collections::BTreeMap::new(),
                field_record_words: None,
                child_spawns: Vec::new(),
            };
            scene.channel_delta = channel_delta;
            scene.tick(&mut host, frame_delta);
        }
        let delta = self.move_vm.ramp_ratio.max(1) * pass;
        for i in unrun {
            self.integrate_battle_part_cycler(&mut scene.parts[i], delta);
        }
        self.queue_battle_part_scrolls_over(&mut scene.parts, pass);
        // The morph-lane ramp envelope `FUN_80020740`, run by the part tick
        // on every part whose `+0x10` carries the op-`0x0A` bit `0x1000` -
        // the step `tick_move_fx` takes for the effect-script scenes. PROT
        // 0903's breath (the PROT 0898 prototype `0x801F5B28`) arms three
        // lanes on its rest mesh, a 52-unit seed, and grows to the flame
        // only through them. The step is the move-VM ramp ratio, as for the
        // effect-script scenes below, not the field cadence `frame_step`.
        let step = self.move_vm.ramp_ratio.max(1) * pass;
        for part in &mut scene.parts {
            if !part.finished {
                vm::vdf_morph::part_clip_tick(&mut part.state, step);
            }
        }
        if !scene.finished() {
            self.casting.active_summon = Some(scene);
        }
        self.run_summon_part_stager_calls(channel_delta);
        if let Some((ahead, behind, mut deals)) = walker {
            // A master a stager spawned above: its children's words come in
            // the one walk, behind the older masters'.
            self.effect_pool.hold_mirrors = false;
            let late = std::mem::take(&mut self.effect_pool.mirror_deals);
            if std::mem::take(&mut self.effect_pool.rewalked) {
                deals.clear();
            }
            if self.rng_state == ahead && late.is_empty() {
                self.rng_state = behind;
            } else {
                let mut pool = std::mem::take(&mut self.effect_pool);
                deals.extend(late);
                pool.redeal_mirrors(&mut deals, || self.next_rand() as i32);
                self.effect_pool = pool;
            }
        }
        self.deal_summon_draw_rands();
    }

    /// The op-`0x20` stager calls this frame's part tick queued, run on the
    /// caller's frame: retail makes the call inside the caller's move-VM step
    /// and seats what the stager seats there (`FUN_80050ED4` ->
    /// `FUN_80021B04`, whose own VM run is `jal 0x80023070` at `0x80021DC0`).
    /// The new node lands at the list's tail, so the walk ticks it on the same
    /// frame unless the caller was the walk's last node
    /// (`SummonScene::seat_walk`). Queued until the module's next tick
    /// instead, PROT 0964's first rays were born a battle frame after its
    /// emitter's opening call, and every later fan with them.
    fn run_summon_part_stager_calls(&mut self, channel_delta: u16) {
        let Some(entry) = self.casting.module_running_entry else {
            return;
        };
        if entry == 909 {
            // The two rendezvous arms run inside their caller's step as well
            // (`FUN_801F7AF4`, `0x801F7B2C..0x801F7BA8`), phase step and all.
            self.run_viguro_rendezvous_now();
            if self.seat_viguro_stager_spawns_now() {
                self.seat_walk_active_summon(channel_delta);
            }
            return;
        }
        // PROT 0949's stager arms are two stores on the victim and nothing
        // else (`FUN_801F75BC`: `+0x0C = (n + 1) * 0x200`, `+0x21D = 7 - n`),
        // made inside the calling part's step. Run on the caller's frame, the
        // freeze ramp lands on the pass retail's does: queued until the
        // module's next tick, the victim's rate and tint blend trailed
        // retail's by a pass all the way up (the `--retail-parts` recording of
        // `battle_doman_freed_water_crystals_mid_cast` steps the rate `7 -> 6`
        // on the pass its clip commit lands, which drew rate `4` on the engine).
        if entry == 949 {
            self.run_water_crystals_stager_now();
            return;
        }
        // PROT 0923's arm 2 seats its ring on the caller and touches nothing
        // else (`lhu a3,0x72(v1)` at `0x801F8C94`): seated here, on the caller's frame,
        // the ring takes this frame's part tick as retail's does. Arm 0's
        // bowl seats here too (`jal 0x80021B04` at `0x801F8BE8`, inside the
        // caller's step): the caller `0x801F916C` has two nodes behind it,
        // so the walk reaches the bowl on the calling frame and it draws one
        // step down its ramp (`+0x78 = 0xF00`) on the frame the caller
        // retires. Arm 1's halts land on the calling frame as well. The
        // stage byte arm 0 writes and arm 1's fade stay with the module's
        // tick, whose context they write.
        //
        // PROT 0927's spawn arms seat on the caller's frame the same way; its
        // fades, shake word and row sweep stay queued for the module's tick
        // (`World::run_juggernaut_stager_calls`, which seats nothing).
        //
        // PROT 0966's stager is PROT 0927's over its own records
        // (`World::run_evil_seru_stager_calls` for the rest).
        if matches!(entry, 923 | 927 | 966) {
            use legaia_engine_cast::cast_module_ticks as ticks;
            let calls = std::mem::take(&mut self.casting.module_stager_calls);
            let (now, later): (Vec<_>, Vec<_>) = match entry {
                923 => (
                    calls
                        .iter()
                        .copied()
                        .filter(|(arm, _)| matches!(*arm, 0 | 2))
                        .collect(),
                    calls.into_iter().filter(|(arm, _)| *arm != 2).collect(),
                ),
                // PROT 0966's sweep, fade and shake arms run in the caller's
                // step too: the HP falls on the calling frame.
                966 => (calls, Vec::new()),
                _ => (calls.clone(), calls),
            };
            // PROT 0923's arm 1 halts its three parts inside the caller's step
            // too (`0x801F8C08..0x801F8C54`): they have ticked on this walk
            // and the frame's draw walk drops them.
            if entry == 923 && later.iter().any(|(arm, _)| *arm == 1) {
                for slot in ticks::GILIUM_STAGER_HALTS {
                    self.casting.kill_parked_module_part(
                        legaia_overlay_images::cast_presentation::HandleSlot::Abs(slot),
                    );
                }
            }
            self.casting.module_stager_calls = later;
            let mut seated = false;
            for (arm, caller) in &now {
                let spawns = match entry {
                    923 => ticks::gilium_stager_spawns(*arm, *caller),
                    966 => ticks::evil_seru_magic_stager_spawns(*arm, *caller),
                    _ => ticks::juggernaut_stager_spawns(*arm, *caller),
                };
                seated |= !spawns.is_empty();
                for s in &spawns {
                    let before = self
                        .casting
                        .active_summon
                        .as_ref()
                        .map_or(0, |sc| sc.parts.len());
                    self.casting.seat_stager_spawn(entry, s);
                    // Arm 0 parks the bowl's handle where the module's halt
                    // loops find it.
                    if entry == 923 && s.record == ticks::GILIUM_BOWL_RECORD {
                        self.casting.park_module_part(
                            legaia_overlay_images::cast_presentation::HandleSlot::Abs(
                                ticks::GILIUM_BOWL_HANDLE,
                            ),
                            s.record,
                        );
                    }
                    // Retail's walk reaches what a caller with a node behind
                    // it seats (`SummonScene::seat_walk`).
                    if caller.walk_successor
                        && let Some(sc) = self.casting.active_summon.as_mut()
                    {
                        for p in sc.parts.iter_mut().skip(before) {
                            p.walk_reached = true;
                        }
                    }
                }
            }
            if seated {
                self.seat_walk_active_summon(channel_delta);
            }
            if entry == 927 {
                let arms: Vec<u8> = now.iter().map(|(a, _)| *a).collect();
                self.run_juggernaut_sweeps_now(&arms);
            }
            if entry == 966
                && let Some(spell) = self.casting.capture_spell
            {
                let caster = self.battle_ctx.active_actor;
                for (arm, _) in &now {
                    let hits = self.evil_seru_stager_arm(caster, spell, *arm);
                    self.casting.module_esm_hits.extend(hits);
                }
            }
            return;
        }
        if !Self::runs_part_stager_calls(entry)
            || (self.casting.module_stager_calls.is_empty()
                && self.casting.module_stager_seats.is_empty())
        {
            return;
        }
        // The part tick runs behind the pass's effect-pool walker, which
        // retail runs behind it: a pool spawn here takes the walker's sweeps.
        let walked = if self.mode == legaia_engine_mode::mode::SceneMode::Battle {
            self.battle.anim_pass_vsyncs
        } else {
            0
        };
        // A part the call seats runs its program inside the seater
        // (`FUN_80021B04`), so a program that opens on op `0x20` calls the
        // stager again on the same frame: PROT 0959's arm 2 seats the emitter
        // `0x801F8E18`, whose first op is its first ring of twelve rocks.
        const NESTED_CALLS: usize = 8;
        for _ in 0..NESTED_CALLS {
            self.run_part_stager_calls(entry, walked);
            self.seat_walk_active_summon(channel_delta);
            if self.casting.module_stager_calls.is_empty() {
                break;
            }
        }
    }

    /// Give the parts a stager call just seated the seater's own move-VM run
    /// and, where the walk reaches them, this frame's part tick
    /// (`SummonScene::seat_walk`).
    ///
    /// The tick is this pass's part tick, so it runs on the pass's channel
    /// scale `channel_delta`, the one [`Self::tick_summon`] gave the walk: the
    /// scene's own word may have been put back to one vsync's since
    /// (`World::seat_run_battle_fx` seats on the unscaled delta). Death
    /// Game's stager arm 0 (PROT 0957, `0x801F9A30..0x801F9A84`) turns each
    /// face card to its back record `0x801F9E54`, whose spin `+0x82 = 512`
    /// takes the walk's step on the seating pass: a `--retail-parts`
    /// recording of `taiku_puera_death_game` holds the back at `-1024 + 192`
    /// on that pass at step 3; ticked on one vsync's delta it stood at
    /// `-960` and turned `128` behind for the rest of the flip.
    /// The first move-VM step of every part the module's pass just placed,
    /// made in that pass ([`SummonScene::seat_run_at_placement`]):
    /// `FUN_80021B04` runs it (`jal 0x80023070` at `0x80021DC0`) before it
    /// returns to the arm, ahead of the battle actors' node ticks: the arms run
    /// from the action SM `FUN_80046A20`, list 0's first node, and the
    /// actors' `FUN_80047430` nodes follow it on that list.
    // REF: FUN_80021B04
    pub(in crate::world) fn seat_run_module_placements(&mut self) {
        let Some(mut scene) = self.casting.active_summon.take() else {
            return;
        };
        {
            let mut host = MoveVmHostImpl {
                world: self,
                current_slot: None,
                deferred_writes: std::collections::BTreeMap::new(),
                field_record_words: None,
                child_spawns: Vec::new(),
            };
            scene.seat_run_at_placement(&mut host);
        }
        self.casting.active_summon = Some(scene);
        // A seat-state stager a first step calls stores before the node
        // ticks too: PROT 0949's arm 2 places a record whose program opens on
        // its stager's arm 0, the freeze ramp's first rung, and the
        // `--retail-parts` recording of
        // `battle_doman_freed_water_crystals_mid_cast` advances Gala's clip
        // on that rung's rate (cursor `32 -> 46`, rate `7`) on that pass.
        if self.casting.module_running_entry == Some(949) {
            self.run_water_crystals_stager_now();
        }
    }

    fn seat_walk_active_summon(&mut self, channel_delta: u16) {
        let Some(mut scene) = self.casting.active_summon.take() else {
            return;
        };
        scene.channel_delta = channel_delta;
        {
            let mut host = MoveVmHostImpl {
                world: self,
                current_slot: None,
                deferred_writes: std::collections::BTreeMap::new(),
                field_record_words: None,
                child_spawns: Vec::new(),
            };
            scene.seat_walk(&mut host);
        }
        self.casting.active_summon = Some(scene);
    }

    /// The part tick's channel scale, `DAT_1F800393 * DAT_1F80037D`: the live
    /// frame step (`MoveVmGlobals::ramp_ratio`, the `DAT_1F800393` stand-in)
    /// times the rate byte's boot value.
    pub(in crate::world) fn effect_channel_delta(&self) -> u16 {
        u16::from(self.move_vm.ramp_ratio.max(1))
            * legaia_engine_effects::summon::RETAIL_CHANNEL_DELTA
    }

    /// Per-part render draws for the active summon's mesh-bearing parts (empty
    /// when no summon is playing). Each draw's `model_index` indexes
    /// [`Self::global_tmd_pool`]. See [`legaia_engine_effects::summon::SummonScene::part_draws`]
    /// for the faithful-tick / interpreted-transform boundary.
    pub fn active_summon_part_draws(&self) -> Vec<legaia_engine_effects::summon::SummonPartDraw> {
        let key = crate::world::battle::FX_SCENE_SUMMON;
        self.casting
            .active_summon
            .as_ref()
            .map(|s| {
                let mut out = s.part_draws_with(&|id| self.shatter_row(id));
                for d in &mut out {
                    d.node = d.node.map(|n| crate::world::battle::fx_node(key, n));
                }
                out
            })
            .unwrap_or_default()
    }

    /// Take the pending production summon-spawn request, if a player Seru-magic
    /// cast set one this step. Returns `(spell_id, origin)`; the host maps
    /// `spell_id` to the overlay PROT entry (extraction `903 + (spell_id - 0x81)`), loads
    /// it, and calls [`Self::spawn_summon`]. See [`legaia_engine_battle_loop::cast_fx_state::CastFxState::pending_summon_spawn`].
    pub fn take_pending_summon_spawn(&mut self) -> Option<(u8, [i16; 3])> {
        self.casting.pending_summon_spawn.take()
    }

    /// The pending summon-spawn request without taking it - for a host that
    /// takes it only once it has seated the creature.
    pub fn pending_summon_spawn(&self) -> Option<(u8, [i16; 3])> {
        self.casting.pending_summon_spawn
    }

    /// Request a summon spawn for `spell_id` at `origin` if it is a player
    /// summon id (`0x81..=0xA0`). Idempotent within a step (last cast wins);
    /// no-op for non-summon ids. The retail cast band's overlay-resolve point.
    pub(crate) fn request_summon_spawn(&mut self, spell_id: u8, origin: [i16; 3]) {
        // Every player summon seats its cast's own body as slot 7: the
        // archive twin for the base + evolved blocks, the `summon.dat` record
        // for the rest (`legaia_engine_effects::summon::summon_spawn_asset`).
        if legaia_engine_effects::summon::PLAYER_SUMMON_IDS.contains(&spell_id) {
            self.casting.pending_summon_spawn = Some((spell_id, origin));
        }
    }
}

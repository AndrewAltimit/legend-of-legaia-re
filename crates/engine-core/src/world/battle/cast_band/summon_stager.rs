//! The summon stager: arming, the per-frame tick, the summon walk and the
//! despawn.

use super::*;

/// The summon modules whose last arm is in range and clears the busy word
/// itself (PROT 0921's arm 11: `sw zero,0x38(sp)` at `0x801F7FD4`, PROT
/// 0924's arm 11: `clear s8` at `0x801F77D0`, each straight into the epilogue) with no `0xFF` arm behind it: state `0x36` reads the
/// zero and leaves on that very pass. Given the `0xFF` pass of the others, the
/// band made one frame-driver `rand()` draw and one step of the yaw ladder
/// `ctx[+0x6DA]` more than retail, and the Done band framed off it.
const TERMINAL_ARM_SUMMONS: [u32; 8] = [921, 922, 924, 930, 931, 932, 933, 934];

impl World {
    /// Arm the stager for `caster`'s `spell_id` cast. Called from the cast
    /// trigger (`FUN_801DBF9C`'s `>= 0x25` arm); the band's first stager
    /// tick does the spawn.
    ///
    /// Public because it is the band's arming *seam*, not an internal step:
    /// the trigger runs it for a host's cast, and a parity oracle that drives
    /// the band a frame at a time has to reach the same door rather than a
    /// second one of its own.
    pub fn arm_summon_stager(&mut self, caster: u8, spell_id: u8) {
        let (cx, cy, cz) = self
            .actors
            .get(caster as usize)
            .map(|a| {
                (
                    a.move_state.world_x,
                    a.move_state.world_y,
                    a.move_state.world_z,
                )
            })
            .unwrap_or((0, 0, -542));
        self.casting.summon_seat_owed = None;
        // The cast's side-band stream: its `summon.dat` texture slots land in
        // the battle VRAM before the module's parts sample them.
        if let Some(summon_dat) = self.tables.summon_dat.clone() {
            crate::battle_sideband_textures::record_cast_sideband_textures(
                &summon_dat,
                spell_id,
                &mut self.battle.vram_loads,
            );
        }
        // Retail's cast-start site `0x801E4B1C` zeroes `ctx+0x278` and the
        // module phase `ctx+0x279` before the first tick.
        self.casting.module_phase = 0;
        self.casting.module_ctx_278 = 0;
        // The group list the prologue fills for a whole-row cast: every
        // monster seat `3..7` with HP but the caster's (`0x801E66E8..
        // 0x801E6770`, behind the row code `9` with no lone survivor
        // latched, `0x801E6604..0x801E6620`).
        let map = self.cast_seat_map();
        let caster_retail = map.retail(caster);
        let row_cast = self.cast_view(caster).target_code == 9;
        self.casting.module_group_seats = if row_cast {
            (3..7u8)
                .filter(|&r| r != caster_retail)
                .filter(|&r| {
                    map.engine(r)
                        .and_then(|e| self.actors.get(usize::from(e)))
                        .is_some_and(|a| a.battle.hp != 0)
                })
                .fold(0, |m, r| m | 1 << (r - 3))
        } else {
            0
        };
        self.casting.module_handover_waits = false;
        // The hit bookkeeping is one cast's: which arm has opened its fold,
        // and whether the module's own sites land the hits so the fold owes
        // nothing. A split cast raises the second on each of its hit arms,
        // and the arm after the one that folded leaves it up with no cast
        // left to spend it on - the next summon's fold then took it and
        // landed nothing (a Kemaro behind a Zenoir spent its MP for no
        // damage). The capture band's arming clears both the same way
        // ([`Self::arm_capture_cast_module`]).
        self.casting.module_skips_fold = false;
        self.casting.module_hit_arm = None;
        // A new cast re-arms the Nighto verdict; the roll happens on the first
        // tick of the module, the way retail's arm 0 draws it. The ring sweep
        // starts from zero for the same reason.
        self.casting.module_nighto_outcome = None;
        self.casting.module_exit_target = None;
        self.casting.module_side_effect = None;
        self.casting.module_stager_calls.clear();
        self.casting.module_barra_counter = 0;
        self.casting.module_gizam_calls.clear();
        self.casting.module_hit_status.clear();
        self.casting.module_gizam_waited = 0;
        self.casting.module_barra_scroll = (0, 0);
        self.casting.module_running_entry = None;
        self.casting.module_per_arm_entry = None;
        self.casting.module_spikefish_words = Default::default();
        self.casting.module_ozma_word = 0;
        self.casting.module_stager_seats.clear();
        self.casting.module_record_clocks.clear();
        self.casting.module_ring_angle = 0;
        self.casting.module_theeder = Default::default();
        self.casting.module_theeder_pose = None;
        self.casting.module_swordie = Default::default();
        self.casting.module_rain = Default::default();
        self.casting.module_orb = Default::default();
        self.casting.module_settle_countdown = 0;
        self.casting.module_cam = Default::default();
        self.casting.module_pres = self.casting.module_pres.for_next_cast();
        self.casting.module_saved_poses.clear();
        self.casting.module_creature_clip_kind = 0;
        self.casting.module_shake = 0;
        // A module with pre-hits keeps the readout flag down from its first
        // popup, which the HUD reads a frame late: hold from the start, and let
        // the band's fold release it. PROT 0927's party sweeps keep it down
        // until the body's last hits (`World::juggernaut_final_hits`).
        // PROT 0910's party slashes clear it on all but the fourth
        // (`sb zero,-0x49B4(v1)` at `0x801F88DC`), so its cluster first opens
        // on the lethal slash as `4 HIT` (the `0x88` film's retail frames).
        let party_cast = caster < self.party.party_count;
        self.battle.combo_cluster_held = self.cast_module_for(spell_id).is_some_and(|e| {
            matches!(e, 904 | 908 | 915 | 927 | 928 | 932 | 933 | 934) || (e == 910 && party_cast)
        });
        self.casting.summon_stager = Some(SummonStager {
            caster,
            spell_id,
            phase: SummonPhase::Armed,
            frames: 0,
            spawn: [cx, cy, cz.saturating_sub(SUMMON_SPAWN_BEHIND)],
            goal: [cx, cy, cz.saturating_sub(SUMMON_STRIKE_BEHIND)],
            walked: false,
        });
        self.emit_cast_module_voice(spell_id);
    }

    /// PROT 0934's spray arms (`0x15..=0x18`) draw their three records'
    /// points at the arm's head, every pass (`0x801F8B74..0x801F8CD4` on arm
    /// `0x18`), before anything else the arm rolls: arm `0x18`'s hit ladder
    /// draws after them. The band seats the records after the module's tick,
    /// so the draws are taken here, ahead of the tick, and the seat consumes
    /// them.
    fn draw_ozma_spray(&mut self, spell_id: u8, arm: u8) {
        self.casting.module_ozma_spray.clear();
        if self.cast_module_for(spell_id) != Some(934)
            || !(0x15..=0x18).contains(&arm)
            || self.casting.module_pass_repeat
        {
            return;
        }
        let mut drawn: Vec<i16> = (0..6)
            .map(|_| (self.next_rand() % 0x101) as i16 - 0x80)
            .collect();
        drawn.reverse();
        self.casting.module_ozma_spray = drawn;
    }

    /// One stager tick - the engine body behind
    /// `BattleActionHost::summon_stager_tick`. Returns `true` while the
    /// choreography is still running (retail: the stager's non-zero return
    /// the `0x36` arm holds on).
    ///
    /// PORT: FUN_801F1ED4 (the dispatch seam; the choreography is the
    /// engine's - see the module docs)
    pub fn summon_stager_tick(&mut self) -> bool {
        // The stager stays on the band while its own tick runs: the readers
        // inside the pass (the range poll's creature size,
        // `World::creature_size_class`) name the cast through it.
        let Some(mut st) = self.casting.summon_stager.clone() else {
            return false;
        };
        // The pass that opens on `0xFF` runs the done arm alone, which returns
        // `0`, and `0x36` leaves on it. A pass of two ticks or more leaves on
        // the tick behind the done arm's; at step `1` the one tick is both.
        let opened_done = self.toggles.battle_sm_frame_cadence
            && self.casting.module_phase
                == legaia_engine_cast::cast_module_ticks::CHOREOGRAPHY_DONE_PHASE
            && self.module_tick_opens_pass()
            && self.module_tick_closes_pass();
        // A directed walk arm turns the creature onto the **victim** and polls
        // the range `FUN_8004E2F0(7, victim)` at its head, on the pass that
        // runs the arm (PROT 0903's arm 11, `0x801F73A4..0x801F7418`). The
        // pass whose arm 10 stages the walk clip does neither: the creature's
        // first root step goes along the heading it was seated on.
        let walk_victim = self
            .cast_module_for(st.spell_id)
            .and_then(legaia_engine_cast::cast_module_camera::module_profile)
            .and_then(|p| p.walk_arm)
            .and_then(|w| {
                let target = self.actors.get(usize::from(st.caster))?;
                let v = target.battle.active_target;
                let live = self.actors.get(usize::from(v)).is_some_and(|a| a.active);
                live.then_some((w, v))
            });
        if let Some((arm, victim)) = walk_victim
            && st.phase == SummonPhase::Approach
            && self.casting.module_phase >= arm
            && let Some(slot) = self
                .casting
                .summon_actor_slot
                .filter(|&s| self.actors.get(s as usize).is_some_and(|a| a.active))
        {
            st.walked = self.summon_walk_to_victim(slot, victim);
        }
        let run = self.summon_module_pass(st.caster, st.spell_id, st.walked);
        // A module whose arms are paced by their own countdown
        // (`legaia_engine_cast::cast_module_camera`) owns the band's length the way retail's
        // does: `0x36` holds on the module's return, and the outcome lands on
        // the module's hit arm rather than on the engine's walk-in.
        let profile = run
            .as_ref()
            .and_then(|r| legaia_engine_cast::cast_module_camera::module_profile(r.prot_entry))
            .filter(|p| p.paces_band());
        // A module whose director reports its spawn calls seats each record
        // on the pass its arm makes the call, after the arm's own creature
        // placement above (Gimard's arm 3 spawns on the seat it just set).
        let stages_spawns = run
            .as_ref()
            .and_then(|r| legaia_engine_cast::cast_module_camera::module_profile(r.prot_entry))
            .is_some_and(|p| p.stages_spawns);
        if let Some(r) = run.as_ref().filter(|_| stages_spawns) {
            if let Some(m) = r.vram_move {
                let i = |v: u16| v as i16;
                self.battle.vram_moves.push(
                    legaia_engine_field::script_vram_move::ScriptVramMove {
                        src: (i(m.src.0), i(m.src.1)),
                        size: (i(m.size.0), i(m.size.1)),
                        dst: (i(m.dst.0), i(m.dst.1)),
                    },
                );
            }
            if !r.spawns.is_empty() {
                self.stage_module_arm_spawns(r.prot_entry, r.spawns, r.camera_shot, r.arm_point);
                // PROT 0919's arm 4 stands each eye's four parts on the pose
                // object as it spawns them (`0x801F7164..0x801F7300`), so
                // their first frame is already on the creature.
                let eye = legaia_engine_cast::cast_module_camera::SpawnRecord::Module(
                    legaia_engine_cast::cast_module_camera::SPOON_EYE_RECORDS[0],
                );
                if r.prot_entry == 919
                    && r.spawns.first().is_some_and(|s| s.record == eye)
                    && let Some(creature) = self.casting.summon_actor_slot
                {
                    self.seat_spoon_eye_parts(4, true, creature);
                }
            }
            // The arm's pool spawns follow its seats (`FUN_801DFDF0` after the
            // `FUN_80021B04` calls), from the tick ahead of the walker.
            if !r.effects.is_empty() {
                self.stage_module_arm_effects(r.effects, r.camera_shot, r.arm_point);
            }
            // A pass's call: the arm spawns once a battle frame, however many
            // one-vsync ticks the pass runs.
            if !r.every_spawns.is_empty() && !self.casting.module_pass_repeat {
                self.stage_module_arm_spawns(
                    r.prot_entry,
                    r.every_spawns,
                    r.camera_shot,
                    r.arm_point,
                );
            }
            // The arm's own fades run beside the band's flash: retail's
            // spawner takes a fresh pool actor per call.
            if r.kills_fades {
                self.presentation.module_fades.clear();
                self.presentation.module_fades_next_pass.clear();
            }
            // A director's fades spawn on the pass its gate lets go (PROT
            // 0905's arms 2 and 4, `0x801F6DF4` / `0x801F6F30`), and the fade
            // actor's own tick `FUN_80025000` runs later in that pass, so the
            // ramp takes the frame's step at once - as the decoded sites'
            // exit fades do. The engine has already stepped this pass's fades.
            let spawn_step = self.battle_frame_step().max(1);
            for (t, id) in r.fades {
                let mut seat = None;
                legaia_engine_system::fade::spawn_fade(
                    &mut seat,
                    &legaia_engine_battle_vm::battle_action::summon_fade_template(t),
                    *id,
                );
                if let Some(state) = seat.as_mut() {
                    state.step_vsyncs(spawn_step);
                }
                self.presentation.module_fades.extend(seat);
            }
        }
        // A caption is the arm's own text actor, whichever way the module's
        // spawns are seated.
        if let Some(c) = run.as_ref().and_then(|r| r.caption) {
            self.casting.module_caption = Some(c);
            // Every module that stages a side effect calls the stager right
            // behind the call that prints its attack name (`jal 0x801F3D3C`
            // eight bytes past `jal 0x8003541C` in all nineteen images,
            // PROT 0903's at `0x801F70D4`).
            if c == legaia_engine_cast::cast_module_camera::ModuleCaption::AttackName {
                self.stage_module_side_effect(st.spell_id);
            }
        }
        let directed_hit = profile.and_then(|p| p.hit_arm);
        let module_busy =
            profile.is_some() && run.as_ref().is_some_and(|r| r.tick_ported && r.busy);
        let module_phase = run.as_ref().map_or(0, |r| r.phase);
        // PROT 0904 raises the readout flag on the pass its sweep arm leaves
        // (`li v0,0x78; sb v0,-0x49B4(v1)` at `0x801F7EFC..0x801F7F00`), so
        // the rows open with arm 13, not on the first ray's fold.
        if run.as_ref().is_some_and(|r| {
            r.prot_entry == 904 && r.phase > legaia_engine_cast::seru_magic_ticks::THEEDER_SWEEP_ARM
        }) {
            self.battle.combo_cluster_held = false;
        }
        // PROT 0904's ray strikes a seat on this tick: its reaction, and so
        // the outcome, start here.
        let ray_struck = run
            .as_ref()
            .is_some_and(|r| r.prot_entry == 904 && !r.aoe_hits.is_empty());
        if let Some(shot) = run.as_ref().and_then(|r| r.camera_shot)
            && let Some(cam) = self.battle.camera.as_mut()
        {
            let (pose, raw_z) = shot.pose();
            cam.arm_module_shot(pose, raw_z, u32::from(shot.frames));
        }
        // A pass that drifts the globals and then builds its shot from them
        // (PROT 0933's arm 8: the drift at `0x801F73C4..0x801F7424`, ahead
        // of the gate, then the cut at `0x801F7504`) leaves the shot's pose:
        // retail drifts once, by the whole pass, before the builder reads the
        // globals. The rest of a pass that hands over on this tick owes no
        // drift on top of the shot (`World::module_pass`); repeated after it,
        // it stood Terra's arm 9 `12` yaw units off the cut it opened on.
        // A director in retail's drift-first order (PROT 0914's hit arm)
        // keeps the rest: `World::module_pass` drifts it and arms the shot
        // again over the whole pass's drift. So does any shot of more than
        // one frame, which starts from the globals the drift left: PROT
        // 0912's arm 15 takes TR z down by the whole pass's `P / 2`
        // (`0x801F7DC4`), ahead of its gate (`0x801F7DD4`) and its
        // `0x40`-frame shot (`0x801F7E00`).
        if let Some(r) = run.as_ref()
            && r.camera_shot.is_some()
            && !r.capture_drift_after_shot
        {
            if r.capture_drift_first || r.camera_shot.is_some_and(|s| s.frames > 1) {
                self.casting.module_tick_after_drift = Some((None, r.camera_shot));
            } else {
                self.casting.module_tick_cut_drift = self.casting.module_tick_drift.take();
                self.casting.module_tick_rest = None;
            }
        }
        if let Some(z) = run.as_ref().and_then(|r| r.tr_z_store)
            && let Some(cam) = self.battle.camera.as_mut()
        {
            cam.store_module_tr_z(z);
        }
        if let Some(r) = run.as_ref().and_then(|r| r.roll_store)
            && let Some(cam) = self.battle.camera.as_mut()
        {
            cam.store_module_roll(r);
        }
        if let Some(g) = run.as_ref().and_then(|r| r.globals_store)
            && let Some(cam) = self.battle.camera.as_mut()
        {
            cam.store_module_globals(
                f32::from(g.pitch),
                f32::from(g.yaw),
                g.tr_y as f32,
                g.tr_z as f32,
                [f32::from(g.focus_xz[0]), f32::from(g.focus_xz[1])],
            );
        }
        if let Some(g) = run.as_ref().and_then(|r| r.seat_store)
            && let Some(cam) = self.battle.camera.as_mut()
        {
            cam.store_module_seat(
                f32::from(g.yaw),
                [f32::from(g.focus_xz[0]), f32::from(g.focus_xz[1])],
            );
        }
        if let Some(d) = run
            .as_ref()
            .filter(|r| r.capture_drift_after_shot)
            .and_then(|r| r.capture_drift)
            && let Some(cam) = self.battle.camera.as_mut()
        {
            cam.drift_module(d.pitch, d.yaw, d.tr_y, d.tr_z);
            if d.tr_x != 0 {
                cam.drift_module_tr_x(d.tr_x);
            }
        }
        if let Some(n) = run.as_ref().and_then(|r| r.camera_nudge) {
            self.casting.module_tick_nudge = Some(n);
            self.apply_module_nudge(n);
        }
        let style = self.battle_ctx.camera_variant;
        if let Some(f) = run.as_ref().and_then(|r| r.camera_follow)
            && let Some(cam) = self.battle.camera.as_mut()
        {
            let actor = legaia_engine_battle_vm::battle_cam_script::BattleCamActor {
                facing: i32::from(f.seat.facing),
                world: [
                    f32::from(f.seat.x),
                    f32::from(f.seat.y),
                    f32::from(f.seat.z),
                ],
                height: None,
            };
            cam.arm_module_follow(actor, f.yaw_base, f.depth_raw, f.style.unwrap_or(style));
        }
        if run.as_ref().is_some_and(|r| r.camera_end_frame)
            && let Some(cam) = self.battle.camera.as_mut()
        {
            // Case 8 reads `ctx[+0x6D0]` as it builds (`0x801D67C8`), after
            // the module's own stores this pass.
            cam.set_action_depth_raw(i32::from(self.battle.camera_frame_height));
            cam.arm_module_end_frame();
        }
        // The module's seat arm (`FUN_801F19EC`): a seat owed since the
        // stager armed is requested as the module reaches it.
        let seat_arm = run
            .as_ref()
            .and_then(|r| legaia_engine_cast::cast_module_camera::module_profile(r.prot_entry))
            .and_then(|p| p.seat_arm);
        let seat_entry = run.as_ref().map(|r| r.prot_entry);
        if let Some((arm, spell, at)) = self.casting.summon_seat_owed
            && (legaia_engine_battle_loop::module_seat_arm::seat_due(seat_entry, arm, module_phase)
                || run.is_none())
        {
            self.casting.summon_seat_owed = None;
            self.casting.pending_summon_spawn = Some((spell, at));
        }
        let busy = match st.phase {
            SummonPhase::Armed => {
                // Phase 0: seat the creature (retail: the stager's
                // `FUN_801F19EC` installs the streamed record as slot 7) -
                // here, unless the module seats it in a later arm.
                match seat_arm.filter(|&a| {
                    !legaia_engine_battle_loop::module_seat_arm::seat_due(
                        seat_entry,
                        a,
                        module_phase,
                    )
                }) {
                    Some(arm) => {
                        self.casting.summon_seat_owed = Some((arm, st.spell_id, st.spawn));
                    }
                    None => {
                        self.casting.pending_summon_spawn = Some((st.spell_id, st.spawn));
                    }
                }
                // ...and stage the module's own effect parts. This is the
                // `0x801E4B1C` site's other half: `FUN_801F1ED4` dispatches
                // into the paged module, whose spawn records are the cast's
                // particle layer. Seated where the creature is, since the
                // records carry summon-local offsets.
                if !stages_spawns {
                    self.spawn_cast_module_fx(st.spell_id, st.spawn);
                } else if self.cast_module_for(st.spell_id).is_some_and(|e| {
                    legaia_engine_cast::cast_module_camera::CREATURE_SPAWN_ENTRIES.contains(&e)
                }) {
                    self.spawn_cast_module_stager_records(st.spell_id, st.spawn);
                }
                st.phase = SummonPhase::Approach;
                st.frames = 0;
                true
            }
            SummonPhase::Approach => {
                st.frames = st.frames.saturating_add(1);
                let seat = self
                    .casting
                    .summon_actor_slot
                    .filter(|&s| self.actors.get(s as usize).is_some_and(|a| a.active));
                // A directed module walks its creature in its own walk arm
                // (ahead of the module's tick, above), not after the engine's
                // idle count. The engine's fixed goal stands in only where no
                // module walks.
                let may_walk = match profile {
                    Some(p) => p.walk_arm.is_some_and(|w| module_phase >= w),
                    None => st.frames > SUMMON_IDLE_FRAMES,
                };
                let walked = match (seat, walk_victim.filter(|_| profile.is_some())) {
                    (Some(_), Some(_)) => st.walked,
                    (Some(slot), None) => may_walk && self.summon_walk_step(slot as usize, st.goal),
                    (None, _) => {
                        self.casting.summon_seat_owed.is_none()
                            && st.frames >= SUMMON_UNSEATED_GRACE
                    }
                };
                st.walked = walked;
                let strike = match directed_hit {
                    Some(hit) => directed_strike_due(hit, module_phase, module_busy, ray_struck),
                    None => walked,
                };
                let stalled = st.frames >= SUMMON_APPROACH_STALL_FRAMES;
                if stalled {
                    log::warn!(
                        "summon {:#x} never reached its hit (module arm {module_phase:#x}); \
                         landing it",
                        st.spell_id
                    );
                }
                if strike || stalled {
                    self.summon_strike(st.caster, st.spell_id, run.as_ref());
                    st.phase = SummonPhase::Linger;
                    st.frames = 0;
                }
                true
            }
            SummonPhase::Linger => {
                st.frames = st.frames.saturating_add(1);
                // A module still running owns the creature's clip: PROT 0934
                // holds clip `3` through its closing arm `0x19`.
                if st.frames == 1
                    && !module_busy
                    && run.is_none()
                    && let Some(slot) = self.casting.summon_actor_slot
                    && let Some(a) = self.actors.get_mut(slot as usize)
                {
                    // No module: back to the idle loop for the hold.
                    a.battle.queued_anim = 0;
                }
                // A module still busy long past its outcome is held on a poll
                // the engine cannot answer (`SUMMON_LINGER_STALL_FRAMES`).
                let stalled = module_busy && st.frames >= SUMMON_LINGER_STALL_FRAMES;
                if (st.frames >= SUMMON_LINGER_FRAMES && !module_busy) || stalled {
                    self.casting.summon_release_due = true;
                    st.phase = SummonPhase::Done;
                }
                // A module whose last arm returns `0` itself lets the band go
                // on that pass; one that stores `0xFF` has the done arm's
                // pass more. At step `1` a pass is one tick, so a band that
                // left on the tick after the done arm's ran two.
                st.phase != SummonPhase::Done
                    || stalled
                    || !(opened_done
                        || run
                            .as_ref()
                            .is_some_and(|r| TERMINAL_ARM_SUMMONS.contains(&r.prot_entry)))
            }
            SummonPhase::Done => false,
        };
        self.casting.summon_stager = busy.then_some(st);
        busy
    }

    /// The stager's strike: the band's fold of the cast's outcome, on the
    /// tick the module's pass leaves its hit arm (or the creature's walk
    /// arrives, for a module with no directed hit). The readout flag the
    /// module's pre-hits kept down goes up with it, but on the modules that
    /// hold it themselves.
    fn summon_strike(&mut self, caster: u8, spell_id: u8, run: Option<&CastModuleCodeRun>) {
        // The fold's own finisher raises the readout flag the
        // module's pre-hits kept down. PROT 0915 has no fold: its
        // rolls store `0` there and arm `0xC`'s pass raises it
        // (`li v0,0x78` at `0x801F7DA0`).
        // PROT 0910's party slashes run past the fold and keep the
        // flag down until the fourth (`0x801F88DC`).
        // PROT 0904's sweep clears it on every ray hit
        // (`sb zero,-0x49B4(v0)` at `0x801F7D58`) and raises it
        // as arm 12 leaves (`0x801F7F00`), below.
        let entry = self.cast_module_for(spell_id);
        let module_holds_flag = entry == Some(904)
            || (matches!(entry, Some(927 | 910)) && caster < self.party.party_count);
        if !module_holds_flag {
            self.battle.combo_cluster_held = false;
        }
        // A hit loop that skips a Stoned monster leaves it out of the fold:
        // no roll, no reaction clip.
        if entry.is_some_and(|e| {
            legaia_engine_cast::cast_module_camera::STONE_SKIPPING_HITS.contains(&e)
        }) && let Some(mut pc) = self.casting.pending_cast.take()
        {
            pc.targets.retain(|&t| !self.battle.actor_is_petrified(t));
            self.casting.pending_cast = Some(pc);
        }
        // PROT 0916's kill path rolls no hit: arm `0x12` skips its wrapper
        // call on a kill verdict (`beqz` on `0x801F9010` at `0x801F8598`), so
        // the fold, its impact store and its finisher's spirit and XP tails
        // are waived (arm 0 banked the kill's own XP).
        if entry == Some(legaia_engine_cast::cast_module_camera::ALURU_ENTRY)
            && self.casting.module_cam.kill == Some(true)
        {
            self.casting.module_skips_fold = true;
        }
        self.fold_pending_cast();
        if run.is_some_and(|r| r.prot_entry == 904) {
            self.show_theeder_fold_targets();
        }
    }

    /// The module half of one stager tick: the creature's feeds, the
    /// module's pass, PROT 0920's rain, the creature and seat writes the
    /// pass carries, and the creature placed where the module seated it.
    fn summon_module_pass(
        &mut self,
        caster: u8,
        spell_id: u8,
        walked: bool,
    ) -> Option<CastModuleCodeRun> {
        // Retail re-enters the paged module every frame from this seam; the
        // band's PORT rows are the code that runs there.
        let module_arm = self.casting.module_phase;
        self.orb_land_deferred_seat();
        // The creature's live seat and walk state, as a directed module's
        // walk arm reads them.
        let seat_live = self
            .casting
            .summon_actor_slot
            .filter(|&s| self.actors.get(s as usize).is_some_and(|a| a.active))
            .and_then(|s| self.actors.get(s as usize))
            .map(|a| legaia_engine_cast::cast_module_camera::ModuleSeat {
                x: a.move_state.world_x,
                y: a.move_state.world_y,
                z: a.move_state.world_z,
                facing: a.battle.facing_angle & 0xFFF,
            });
        self.casting.module_cam.creature_live = seat_live;
        self.casting.module_cam.creature_body = self
            .casting
            .summon_actor_slot
            .and_then(|s| self.live_body_pair(usize::from(s)));
        self.casting.module_cam.victim_untargetable =
            self.casting.module_cam.victim_slot.is_some_and(|v| {
                self.cast_view(v).flags & legaia_engine_cast::cast_module_ticks::FLAG_NON_TARGETABLE
                    != 0
            });
        self.casting.module_cam.creature_arrived = walked;
        self.feed_module_creature(caster);
        let placed_before = self.casting.module_cam.creature.is_some();
        self.draw_ozma_spray(spell_id, module_arm);
        let phase_in = self.casting.module_phase;
        let run = self.run_module_pass_code(spell_id, module_arm);
        // PROT 0920's rain routine, which the draw tick calls after the
        // module's pass while the module's budget word is set. A pass here
        // is `step` one-vsync ticks, cut short by the one that leaves its
        // arm (`World::module_pass`): the call is the last one's, where the
        // words hold the whole pass's stores.
        let closes_pass =
            self.casting.module_cam.countdown.1 == 0 || self.casting.module_phase != phase_in;
        self.step_module_rain(closes_pass);
        if let Some(r) = run.as_ref() {
            // A body-paced director's first tick in an arm drifts after the
            // passed arm's shot is armed (below).
            let drift = r.capture_drift.filter(|_| !r.capture_drift_after_shot);
            self.apply_module_creature_writes(r.prot_entry, module_arm, r.phase, drift);
            self.apply_module_seat_motion(r.prot_entry, module_arm, r.phase != module_arm);
        }
        // The module seats its creature itself (Gimard's arm 3); put the
        // engine's creature where it did.
        if !placed_before
            && let Some(c) = self.casting.module_cam.creature
            && let Some(slot) = self.casting.summon_actor_slot
            && let Some(a) = self.actors.get_mut(slot as usize)
        {
            a.move_state.world_x = c.x;
            a.move_state.world_z = c.z;
            a.battle.facing_angle = c.facing;
        }
        run
    }

    /// Stage the walk clip (id `1`, the looping approach - the capture's
    /// `+0x1D9 == 1`) and glide the creature one step toward `goal`.
    /// Returns `true` on arrival.
    fn summon_walk_step(&mut self, slot: usize, goal: [i16; 3]) -> bool {
        let Some(a) = self.actors.get_mut(slot) else {
            return true;
        };
        let ms = &a.move_state;
        if (ms.world_x, ms.world_z) == (goal[0], goal[2]) {
            // Already there (a module seated it on its goal): no walk clip.
            return true;
        }
        if a.battle.queued_anim != 1 {
            a.battle.queued_anim = 1;
        }
        let ms = &mut a.move_state;
        let dx = i32::from(goal[0]) - i32::from(ms.world_x);
        let dz = i32::from(goal[2]) - i32::from(ms.world_z);
        let step = i32::from(SUMMON_WALK_STEP);
        if dx.abs() <= step && dz.abs() <= step {
            ms.world_x = goal[0];
            ms.world_z = goal[2];
            return true;
        }
        ms.world_x = (i32::from(ms.world_x) + dx.clamp(-step, step)) as i16;
        ms.world_z = (i32::from(ms.world_z) + dz.clamp(-step, step)) as i16;
        false
    }

    /// A directed walk arm's step: stage the walk clip, glide the creature
    /// one step toward `victim`'s seat, and report arrival on the range poll
    /// retail's arm holds on - `FUN_8004E2F0(7, victim)` reading `0`. Retail
    /// turns the creature onto the victim every pass (`sh v0,0x46(s3)` at
    /// `0x801F73C4`). The range law reads the creature's size off its cast
    /// record (`World::creature_size_class`, Gimard `18`), summed with the
    /// victim's.
    fn summon_walk_to_victim(&mut self, slot: u8, victim: u8) -> bool {
        let Some(a) = self.actors.get(usize::from(slot)) else {
            return true;
        };
        let pos = (a.move_state.world_x, a.move_state.world_z);
        let size = self.creature_size_class();
        let (vx, vz) = self.battle_seat_of(usize::from(victim));
        // `FUN_80019B28(victim, creature) + 0x800` on the two live pairs
        // `+0x34` / `+0x38` (`lh a0,0x38(s2)` .. `lh a3,0x34(s3)`,
        // `0x801F73A4..0x801F73C4`), ahead of the range poll
        // (`jal 0x8004E2F0` at `0x801F740C`): the pass that finds the
        // creature in range has turned it once more from where the walk
        // left it. The `0x81` recording's facing climbs `12` to `16` over
        // the walk and reads `19` on the pass behind it; read off the
        // victim's body pair, which sways with its idle, and left alone on
        // the arriving pass, the port's wandered `12` to `14` and stopped.
        let (lx, lz) = self
            .actors
            .get(usize::from(victim))
            .map_or((vx, vz), |v| (v.move_state.world_x, v.move_state.world_z));
        let bearing =
            legaia_engine_battle_vm::battle_action::bearing_12bit_approx(lz, lx, pos.1, pos.0);
        let facing = bearing.wrapping_add(0x800) & 0xFFF;
        if self.creature_range_metric(pos, size, victim) == 0 {
            if let Some(a) = self.actors.get_mut(usize::from(slot)) {
                a.battle.facing_angle = facing;
            }
            return true;
        }
        // The walk is the creature clip's own root motion: the anim tick's
        // positive-speed term steps it along this facing while the range
        // poll against its target `+0x1DD` (the victim -
        // `gimard_burning_attack` reads `3`) still fails
        // (`World::drive_playing_root_motion`). Stepping it here as well
        // walked it twice - 58 units a tick against retail's ~30 (the
        // capture's creature `+0x21D = 4` halves the clip's speed). The
        // measured constant stays for a creature with no root speed to
        // play (a headless seat with no clip).
        //
        // A seat with record clips whose walk clip is staged but not yet
        // committed is root-driven too: the commit lands in this pass's anim
        // tick, and the clip's root motion walks it from there. Stepping it
        // by hand on that first pass put Gimard's creature 28 units ahead of
        // retail's through PROT 0903's arm 11 (`-2169` against `-2196` on
        // the pass the walk starts).
        let walk_pending = self
            .actors
            .get(usize::from(slot))
            .is_some_and(|a| a.battle_action_clips.is_some() && a.battle.current_anim != 1);
        let root_driven = walk_pending
            || self
                .battle_playing_root_motion(usize::from(slot))
                .is_some_and(|(speed, _)| speed > 0);
        if let Some(a) = self.actors.get_mut(usize::from(slot)) {
            a.battle.facing_angle = facing;
            a.battle.active_target = victim;
            if a.battle.queued_anim != 1 {
                a.battle.queued_anim = 1;
            }
            if root_driven {
                return false;
            }
            let ms = &mut a.move_state;
            let (dx, dz) = (
                i32::from(vx) - i32::from(ms.world_x),
                i32::from(vz) - i32::from(ms.world_z),
            );
            if dx.abs() + dz.abs() <= SUMMON_DIRECTED_WALK_STEP {
                ms.world_x = vx;
                ms.world_z = vz;
            } else {
                let (sin, cos) = legaia_engine_system::trig::trig12(facing);
                ms.world_x = (i32::from(ms.world_x)
                    + ((i32::from(sin) * SUMMON_DIRECTED_WALK_STEP) >> 12))
                    as i16;
                ms.world_z = (i32::from(ms.world_z)
                    + ((i32::from(cos) * SUMMON_DIRECTED_WALK_STEP) >> 12))
                    as i16;
            }
        }
        let Some(a) = self.actors.get(usize::from(slot)) else {
            return true;
        };
        let pos = (a.move_state.world_x, a.move_state.world_z);
        self.creature_range_metric(pos, size, victim) == 0 || pos == (vx, vz)
    }

    /// Take the creature off the stage once the action SM has left the settle
    /// wait `0x37`. The hide and restore loops of `0x34` / `0x36` walk seats
    /// `0..7`, so the creature at seat `7` keeps drawing and ticking through
    /// both until `0x37`'s exit clears its prim word and raises `+0x21C`
    /// (a module that hides it on its own done arm has done so already). Runs
    /// after the SM's step, ahead of that pass's draw.
    ///
    /// REF: FUN_801E295C (`0x801E4D70..0x801E4E60`, the exit's seat-7 stores)
    pub(in crate::world) fn release_summon_past_settle(&mut self) {
        use legaia_engine_battle_vm::battle_action::ActionState;
        if self.casting.summon_release_due
            && !matches!(
                ActionState::from_byte(self.battle_ctx.action_state),
                Some(
                    ActionState::SummonSustain
                        | ActionState::SummonReturn
                        | ActionState::SummonVerifyAlive
                )
            )
        {
            self.despawn_summon_actor();
        }
    }

    /// Retire the summon creature: the seat goes inactive so both hosts
    /// stop drawing it (native: the `active` gate of the battle draw loop;
    /// browser: the transform row's `active` float).
    pub(in crate::world) fn despawn_summon_actor(&mut self) {
        self.casting.summon_release_due = false;
        if let Some(slot) = self.casting.summon_actor_slot.take()
            && let Some(a) = self.actors.get_mut(slot as usize)
        {
            a.active = false;
            a.battle_animation = None;
            a.pose_frame = None;
            a.battle.queued_anim = 0;
            a.battle.current_anim = 0;
        }
    }
}

/// Whether a directed module's strike is due: its phase has left the hit
/// arm, the module has let go, or PROT 0904's ray has struck a seat.
fn directed_strike_due(hit: u8, phase: u8, busy: bool, ray_struck: bool) -> bool {
    phase > hit || !busy || ray_struck
}

#[cfg(feature = "test-drivers")]
impl World {
    /// The stager's strike on a summon shadow's pass, for the differential
    /// that runs the band's module half beside a summon image: once `run`'s
    /// pass leaves the directed hit arm, the band's fold lands as
    /// [`Self::summon_stager_tick`] lands it. Returns whether it struck.
    pub fn drive_summon_strike(
        &mut self,
        caster: u8,
        spell_id: u8,
        run: Option<&CastModuleCodeRun>,
    ) -> bool {
        let Some(r) = run else {
            return false;
        };
        let Some(hit) = legaia_engine_cast::cast_module_camera::module_profile(r.prot_entry)
            .filter(|p| p.paces_band())
            .and_then(|p| p.hit_arm)
        else {
            return false;
        };
        let ray_struck = r.prot_entry == 904 && !r.aoe_hits.is_empty();
        if self.casting.pending_cast.is_none()
            || !directed_strike_due(hit, r.phase, r.tick_ported && r.busy, ray_struck)
        {
            return false;
        }
        self.summon_strike(caster, spell_id, run);
        true
    }

    /// [`Self::summon_module_pass`] on its own, for the differential that
    /// walks a summon module's image and runs the band's module half beside
    /// it on retail's phase.
    pub fn drive_summon_module_pass(
        &mut self,
        caster: u8,
        spell_id: u8,
        walked: bool,
    ) -> Option<CastModuleCodeRun> {
        self.summon_module_pass(caster, spell_id, walked)
    }

    /// One battle frame of the stager as the host's action SM runs it
    /// (`module_pass` over [`Self::summon_stager_tick`]): `delta` one-vsync
    /// ticks on the frame cadence. Returns whether the choreography runs on.
    pub fn drive_summon_stager_frame(&mut self) -> bool {
        self.module_pass(World::summon_stager_tick)
    }

    /// One battle frame's call into the module, as the host's stager makes
    /// it ([`Self::module_pass`] over [`Self::drive_summon_module_pass`]):
    /// `delta` one-vsync ticks on the frame cadence, stopping on the tick an
    /// arm hands over. Returns each tick's run, in order.
    pub fn drive_summon_module_frame(
        &mut self,
        caster: u8,
        spell_id: u8,
        walked: bool,
    ) -> Vec<Option<CastModuleCodeRun>> {
        let mut runs = Vec::new();
        self.module_pass(|w| {
            runs.push(w.summon_module_pass(caster, spell_id, walked));
            true
        });
        runs
    }
}

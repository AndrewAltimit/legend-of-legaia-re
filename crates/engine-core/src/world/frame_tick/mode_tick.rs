//! `World::tick` and the per-mode dispatch it runs.

use super::*;
use legaia_engine_mode::mode::SceneMode;

impl World {
    /// The first tick after a door's field MAIN INIT opens a game frame.
    /// The init returns inside a vsync and the main loop runs the field frame
    /// straight after it, its pacer wait coming at that frame's end: a
    /// PCSX-Redux film of `juui1` -> `rugi` reads the player's clip, the
    /// placements' ambient turns (flats `40..=42`, `0xC0` a pass) both a
    /// frame on in the first mode-`3` vsync, and a breakpoint film of
    /// `map03` -> `son` reaches the first actor-list walk in the vsync the
    /// init stores mode `3` in. Left on the accumulators the departing frame
    /// stopped at, the first frame opened up to a step later.
    ///
    /// REF: FUN_801D6704 (`0x801D7484`, mode `3`), FUN_80016B6C
    pub fn open_game_frame_after_field_init(&mut self) {
        let ready = self.clock.game_frame_wait().saturating_sub(1);
        self.clock.actor_vsync_accum = ready;
        self.ambient.clut_vsync_accum = ready;
    }

    /// The bag's active window off the party: retail's selector `FUN_8004313C`
    /// runs ahead of every bag helper, and a lone character before story flag
    /// `20` gets one half of the array, the low half for Vahn and the high for
    /// anyone else. Ticked here, since no bag helper changes the party.
    ///
    /// PORT: FUN_8004313C (the call sites)
    pub(in crate::world) fn refresh_bag_window(&mut self) {
        const FULL_WINDOW_FLAG: u16 = 20;
        // Retail's inputs are the field list (`0x80084594` / `0x80084598`),
        // and a fight that reseats the party keeps that list aside: `Noa`
        // alone beside the AI companion still reads one member.
        let field_list = self
            .battle
            .battle_party_restore
            .as_deref()
            .filter(|l| !l.is_empty());
        let members = field_list.map_or(self.party.party_count, |l| l.len() as u8);
        let full = self.system_flag_test(FULL_WINDOW_FLAG);
        let solo = field_list.map_or(self.party_roster_slot(0) as u8, |l| l[0]);
        self.party
            .inventory
            .install_window_for_party(members, full, solo);
    }

    /// Per-frame world tick. Drives whichever scene-mode VMs are live.
    /// Returns the battle-step outcome when in [`SceneMode::Battle`], else
    /// `None`.
    ///
    /// Order of operations:
    ///  1. Effect pool tick - the faithful retail walker, run on the
    ///     ~60 Hz retail-frame sub-clock regardless of mode.
    ///  2. Per-actor move-VM tick - only for actors with bytecode loaded.
    ///  3. Per-actor physics tick (`FUN_80021DF4`) - drains timer,
    ///     advances motion, kicks the move-buffer cursor on
    ///     [`TickEvent::MoveVmKick`]. Runs over every active actor.
    ///  4. Per-actor keyframe / anim-player tick.
    ///  5. Mode-specific VM:
    ///     - `Battle`     → battle-action state machine step.
    ///     - `Field`      → field-VM step (or no-op if no bytecode loaded).
    ///     - `Cutscene`   → field-VM step (cutscenes use the same script VM).
    ///     - `Title`      → no further VM.
    ///
    /// This is the engine's counterpart of the retail master frame driver
    /// `FUN_80016444`: retail runs five `FUN_8002519C` **tick passes** over
    /// the actor-list heads at `0x8007C34C`, `0x8007C350`, then `0x8007C358`
    /// / `0x8007C354` - or `0x8007C360` / `0x8007C35C` while the
    /// `_DAT_1F800394 & 0x10` mirror bit is set - and `0x8007C36C` (none at
    /// all when its argument is zero, the map display's), then five
    /// `FUN_8001D140` **render passes** over the same heads (the
    /// scratchpad-SP trampoline into `FUN_8001ADA4`), with the
    /// display flip (`FUN_8001D058` → `FUN_80026CE4`) before the render
    /// passes in STR mode (0x15) and after them otherwise, plus dev error
    /// prints and the dev mode-transition writer `FUN_800179C0`. The engine
    /// splits that frame: the tick passes are the per-actor loops below,
    /// the render passes live in the host renderer (wgpu), the flip is the
    /// swapchain present, and the dev prints are not ported. Divergence:
    /// engine actors live in one pool with an `active` flag, not five
    /// linked lists - pass ORDER is preserved by the sequencing below.
    // REF: FUN_80016444 (the pass order is `mode::master_frame_plan`;
    //                    render/flip halves are the host renderer's)
    pub fn tick(&mut self) -> Option<StepOutcome> {
        // The score's note-ons of the vblank this vsync opens on
        // (`World::note_score_vsync`), read by the frame models this tick.
        self.score_prev_vsync_note_ons = self.score_vsync_note_ons;
        self.score_prev_vsync_layers = self.score_vsync_layers;
        self.score_vsync_layers = std::mem::take(&mut self.score_vsync_layers_pending);
        self.score_vsync_note_ons = std::mem::take(&mut self.score_vsync_pending);
        self.score_vsync_event_cycles = std::mem::take(&mut self.score_vsync_events_pending);
        self.score_tick += 1;
        self.score_blanks = self
            .score_blanks_pending
            .take()
            .map(|c| (self.score_tick, c));
        // A close left for a census no host ran (`World::close_pass_after_census`).
        self.close_pass_after_census();
        // Streams a walk-on dispatch owed that no host ran.
        self.run_owed_field_npc_ambient();
        // The CD drive runs on every vsync, held frame or not
        // (`World::tick_cast_drive`).
        self.tick_cast_drive();
        // A summon's seek arm blocks retail's whole game loop on the drive
        // (`World::cast_drive_blocks_frame`): a frame-stepped
        // `orb_summon_mid_cast` moves only what the interrupt handlers write
        // across the hold. The camera, the actors and the module stand still.
        if self.cast_drive_blocks_frame() {
            self.step_blocked_cast_frame();
            self.observe_battle_present();
            return None;
        }
        // So does the battle's load (`World::arm_battle_load`).
        if self.battle_load_blocks_frame() {
            self.battle.load_hold -= 1;
            self.observe_battle_present();
            return None;
        }
        // The frame the host drew leaves the dispatcher's scratch block
        // (`World::commit_default_arm_scratch`).
        self.commit_default_arm_scratch();
        // A pinned encounter entry ([`EncounterState::rng_hold`]).
        if let Some(seed) = self.encounters.rng_hold {
            if self.mode == SceneMode::Battle {
                self.encounters.rng_hold = None;
            } else {
                self.rng_state = seed;
            }
        }
        // The move-VM strip set on screen is one tick's
        // (`MoveVmGlobals::strip_frame`).
        self.move_vm.begin_strip_tick();
        self.refresh_bag_window();
        self.locomotion.locked_at_walk_gate = self.field_player_movement_locked();
        self.locomotion.let_through_at_player_tick =
            self.flags.story_flags & legaia_engine_field::camera::CAMERA_LOCKED_EASE_FLAG != 0;
        self.locomotion.shake_amplitude_at_player_tick = self.camera.shake_amplitude;
        self.locomotion.script_focus_at_player_tick = self.camera.script_focus;
        self.locomotion.player_shake_draws = None;
        // Only the field arm's player tick re-queries the camera zone.
        self.camera.zone_requery_tile = None;
        self.locomotion.player_pos_at_tick = None;
        let outcome = self.tick_modes();
        self.keep_ease_footing();
        // The script runner's release: a conversation that showed a box and
        // has just let the player go leaves the pad hold
        // (`World::tick_script_release_hold`). Field-run modes only - the
        // runner is the field's.
        if matches!(self.mode, SceneMode::Field | SceneMode::WorldMap) {
            self.tick_script_release_hold();
        }
        // An active expansion pack's per-tick step (pack-line resolve, quest
        // state re-test); the identity with none.
        self.tick_expansion();
        // The near-camera ghost pass reads the pose the walker left last
        // pass: `FUN_8004DC68` sits in the controller node, ahead of the
        // walker task (`World::tick_battle_camera_ghost`).
        self.tick_battle_camera_ghost();
        // The weapon-trail sweeps of the frame this tick produced store their
        // steps into the capture scratch.
        self.record_weapon_trail_scratch();
        // The battle camera observes the frame this tick produced, in every
        // mode (outside battle it drops its state) - once, here, for every
        // host (`crate::battle_cam_inputs`).
        self.tick_battle_camera();
        self.land_mule_opening_cut();
        self.tick_battle_anim_pass();
        self.close_sideband_summon_pass();
        self.close_pcsx_selector_pass();
        // The frame this pass opened is priced with its node ticks behind it
        // (`World::close_pass_frame_cost`); under the host's census, once the
        // census has counted this tick (`World::close_pass_after_census`).
        // A pass on a recording's own steps waits for it too: its shadow price
        // is read against the recording's entry for the same frame.
        if self.battle.pass_close_after_census
            && (self.battle.pass_frame_cost_due.is_some() || self.battle.shadow_price_due)
        {
            self.battle.pass_close_deferred = true;
        } else {
            self.close_pass_frame_cost();
        }
        // The volumetric ground-fog enhancement steps on the tick this frame
        // settled, after every actor moved (`legaia_render_kernels::fog_volume`).
        self.tick_fog_volume();
        self.tick_rumble();
        self.tick_field_ripple();
        // The smooth battle camera's draw-side record of what this tick left
        // (`World::observe_battle_present`); presentation-only.
        self.observe_battle_present();
        // The smooth field actors' record of the same
        // (`World::observe_field_present`); presentation-only.
        self.observe_field_present();
        outcome
    }

    /// The player tick's shake draws, at the head of the game frame:
    /// whichever camera leg `FUN_801D1344` takes, it ends on one
    /// `FUN_801D9D30` (the held leg at `0x801D184C`, or the follow ease's
    /// tail copy), which with the amplitude `_DAT_8007B630` up draws two
    /// `rand()` values. The player is the first live node of the actor
    /// walk, so the pair leads every other draw of the frame, the ambient
    /// emitter's and the record slices' among them (`deroa` `P2[9]`'s retail
    /// film draws the pair, then eighty-nine more). The port's camera runs
    /// after the world tick, so the pair is drawn here and lent to it
    /// ([`crate::world::FieldLocomotion::player_shake_draws`]).
    ///
    /// REF: FUN_801D1344, FUN_801D9D30
    fn draw_player_shake_pair(&mut self) {
        use legaia_engine_field::camera::CameraWorld;
        let opens = !self.clock.game_tick_live || self.clock.game_tick_fired;
        if !opens
            || self.locomotion.shake_amplitude_at_player_tick == 0
            || !legaia_engine_field::camera::zone_camera_scene(self)
            || self.player_world_pos().is_none()
        {
            return;
        }
        let r0 = self.next_rand();
        let r1 = self.next_rand();
        self.locomotion.player_shake_draws = Some([r0, r1]);
    }

    /// The camera mover's shake draws, at its seat in the actor walk. The
    /// mover `FUN_801DC0BC` is a node of record list `0`, linked behind the
    /// records, and with the amplitude `_DAT_8007B630` up its tail draws two
    /// `rand()` values (`0x801DD298` / `0x801DD2B4`): after the player's
    /// pair, the ambient emitter's draws and the record slices, ahead of
    /// the ambient parts' random-operand ops (`0x801D371C`). `deroa`
    /// `P2[9]`'s retail film (an exec trace on `rand`) draws a part's op
    /// behind the mover on every second frame of its shake, where the port,
    /// drawing the mover's pair after the world tick, took the part's value
    /// and showed another eye `X` / `Y`. Drawn only for a mover the camera
    /// left standing or one this frame's record slices linked ahead of the
    /// seat (a fresh mover a record arms steps on the arming frame), on a
    /// frame-opening vsync, and lent to the camera
    /// ([`crate::world::FieldLocomotion::mover_shake_draws`]).
    ///
    /// REF: FUN_801DC0BC, FUN_8002519C
    pub(crate) fn draw_mover_shake_pair(&mut self) {
        self.locomotion.mover_shake_draws = None;
        let opens = !self.clock.game_tick_live || self.clock.game_tick_fired;
        if !opens
            || !(self.locomotion.camera_mover_live
                || self.field_vm.mover_linked_tick == self.frame
                    && self.field_vm.glide_apply > 0
                    && !self.camera.glide_arm_after_walk)
            || self.camera.shake_amplitude == 0
            || !legaia_engine_field::camera::zone_camera_scene(self)
        {
            return;
        }
        let r0 = self.next_rand();
        let r1 = self.next_rand();
        self.locomotion.mover_shake_draws = Some([r0, r1]);
    }

    fn tick_modes(&mut self) -> Option<StepOutcome> {
        self.frame += 1;
        // Does retail run the master frame driver on a frame in this mode?
        //
        // Every per-frame mode handler except one calls `FUN_80016444`, and
        // that call is what advances the actor pool at all - the five
        // `FUN_8002519C` tick passes over `_DAT_8007C34C..0x36C`. The exception
        // is mode 23 CARD, the mode the in-field pause menu runs under
        // (`_DAT_8007B83C = 0x17` in every menu-open capture): its handler
        // `FUN_80025F74` calls `FUN_80017978` instead, and that body is 18
        // instructions with three `jal`s, none of them `0x80016444`
        // (`0x80017978..0x800179BC`). So while the menu owns the frame retail
        // advances **no** actor, effect, move VM or animation; the CARD actor's
        // own `+0x0C` handler is the entire frame.
        //
        // Resolved through the ported mode table rather than spelled out as a
        // `SceneMode::Menu` literal here, so the rule and its provenance cannot
        // drift apart: [`legaia_engine_mode::mode::runs_master_frame_driver`] reads it off
        // the same `per_frame_stage` rows the mode-table oracles use.
        //
        // What still runs under the menu is retail's too, and is *outside* the
        // master driver: the CARD handler's frame-begin pass `FUN_8001698C`
        // (which is where the timed sound-source auto-release `FUN_800267FC`
        // lives) and its frame-end pass `FUN_80016B6C` (the cadence resolver
        // and the SFX cue ring) both run unconditionally - `FUN_80017978`
        // returns `move v0,zero`, so the handler's abort branch never fires.
        //
        // **Which consumers this gate actually moves**, stated plainly because
        // it is easy to over-claim. Neither shipped host reaches it with the
        // pause menu open: the native window `continue`s past `session.tick()`
        // while its boot-UI owns the frame, and the browser page's sim loop is
        // gated `if (advance && !menuOpen && ...)`. Both therefore freeze
        // *more* than retail does - they stop the frame-begin / frame-end
        // passes too, which retail keeps running under CARD. This gate is what
        // makes the correct split available: a host can now tick the world
        // under the menu and get retail's behaviour instead of choosing between
        // "everything runs" and "nothing runs". Today it is exercised by the
        // headless `World::tick` consumers (the replay / determinism / mode
        // trace drivers, and any future owner of `ModeDriver`).
        // REF: FUN_80025f74, FUN_80017978, FUN_80016444
        // A minigame's exit latches MAIN INIT, so the tick it left on is no
        // field frame: the first one follows the load, on the step the
        // minigame left ([`Self::open_on_battle_step`]).
        // REF: FUN_80026018
        let returning = self.minigames.entry_rerun_pending;
        let runs_master_driver = !returning
            && legaia_engine_mode::mode::GameMode::for_scene_mode(self.mode)
                .map(legaia_engine_mode::mode::runs_master_frame_driver)
                .unwrap_or(true);
        // Bridge the vsync-rate pad to the game-tick-rate actor pool for the
        // op-0x49 submode screens: the hosts publish a pad word every tick and
        // the dispatcher runs every `frame_step` ticks, so without this the
        // half of the edges that land on a skipped pass are lost outright.
        // See `SubmodeScreen::pad_edge_latch`.
        self.latch_submode_pad_edge();
        // The map display's mode-13 handler (`FUN_80025F2C`) calls the render
        // tick with `a0 = 0`, which steps past every actor-list walk
        // (`beq s0,zero` at `0x8001657C`): while it is up the pools draw and
        // none of them ticks. `map01`'s mist sheets stand still under it, and
        // the scripted emitters draw no `rand()`.
        // REF: FUN_80025F2C, FUN_80016444
        let walks_lists = runs_master_driver && self.world_map.map_display.is_none();
        // Age the post-battle spoils panel (armed by `finish_battle`) and the
        // no-encounters-here hint (armed by `arm_live_loop`).
        self.battle.spoils_frames = self.battle.spoils_frames.saturating_sub(1);
        self.encounters.scene_hint_frames = self.encounters.scene_hint_frames.saturating_sub(1);
        // ------------------------------------------------------------------
        // The simulation clock's denomination.
        //
        // **One `World::tick` is exactly one retail display frame (vsync).**
        // Both hosts drive it that way through one fixed-timestep kernel
        // (`legaia_engine_field::frame_step::SimStepper`, `TICK_SECS = 1/60`, backlog
        // capped at four ticks). So `SIM_HZ == RETAIL_FPS`, the retail-frame sub-clock is
        // an identity - `field_frame_step` is `1` on every tick and
        // `field_frames == frame` - and the gates below are statements of
        // which consumers are retail-frame paced rather than rate changes.
        //
        // Retail's frame has TWO clocks and `DAT_1F800393` relates them.
        // `FUN_80016B6C` resolves that byte once per frame
        // (`0x80017044..0x800171D8`: sample the frame time with `VSync(1)`
        // through `FUN_800173BC`, pick 1..4, raise it to the per-mode floor
        // `DAT_8007B9D8`, then `VSync(n)`-wait), so one pass of the master
        // driver `FUN_80016444` spans `DAT_1F800393` vsyncs - the **game
        // tick**. Every duration and every velocity inside that pass is
        // denominated in vsyncs and scaled by the byte, which makes the
        // wall-clock rates cadence-invariant:
        //
        //  * player locomotion `FUN_801D01B0` - called **once per game tick**
        //    from the field frame pump `FUN_801D1344` (`jal 0x801D01B0` at
        //    `0x801D16F4`, with no cadence gate of its own), and its travel
        //    budget for the call is
        //    `((base_step * player[+0x72]) >> 12) * DAT_1F800393`
        //    (`0x801D0564..0x801D05C4`: `mult s4,v0`; `sra s4,t1,0xc`;
        //    `lbu v1,0x7f(a1)` with `a1 = 0x1F800314`; `mult s4,v1`).
        //  * field-NPC motion `FUN_8003774C` - the same shape
        //    (`0x80037868 lbu s2,0x393(s2)`, then `mult ...,s2` into every
        //    glide leg).
        //  * the frame pump's own countdowns - the dialogue-pacing timer
        //    `_DAT_8007B6B4` (`0x801D1618..0x801D1630`) and the field-control
        //    byte `+0x62` (`0x801D1670..0x801D1690`) each subtract
        //    `DAT_1F800393`, not `1`.
        //
        // So retail's player advances `base_step` units per **vsync** whatever
        // the cadence does: at the field floor of 2 it runs the controller
        // 30x a second for `2 * base_step` each. The engine takes the
        // finer-grained half of that identity - the controller once per vsync
        // with the scalar at 1 - which lands on the same `base_step * 60`
        // units per second and merely emits twice as many intermediate poses.
        // Neither half is a place to insert a rate.
        //
        // The `SIM_HZ = 100` this replaces was a premise no host ever met. It
        // withheld 2 of every 5 retail frames from the *gated* consumers (the
        // narration crawl, the cutscene timeline, the effect pool, the escape
        // timer, NPC motion, the CLUT / ambient game-tick banks, the timed
        // sound release) - 36 Hz against retail's 60 - while the *ungated*
        // ones (locomotion, the per-actor field channels, the prop and
        // tile-board layers) ran at the correct 60. The two errors cancelled
        // in the one place anyone measured: `opening_chain_wall_time.rs`
        // divided observed ticks by 100 while the timeline emitted 0.6 retail
        // frames per tick, so the *seconds* came out right and the *unit*
        // stayed wrong.
        //
        // REF: FUN_80016B6C (cadence resolver), FUN_80016444 (master driver),
        //      FUN_801D1344 (field frame pump), FUN_801D01B0, FUN_8003774C
        const RETAIL_FPS: u32 = 60;
        const SIM_HZ: u32 = RETAIL_FPS;
        // A host that ever wants to oversample has to re-derive every
        // consumer below, not just relax this constant.
        const _: () = assert!(
            SIM_HZ == RETAIL_FPS,
            "one sim tick is one retail display frame"
        );
        self.clock.display_frame_step = 1;
        self.clock.display_frames += 1;
        // Kept advancing as the cheap "a world frame ran" witness (the mode
        // driver's frame-begin-skip test probes it); the fixed-point phase it
        // used to carry is gone with the 1:1 denomination.
        self.clock.sim_ticks = self.clock.sim_ticks.wrapping_add(1);
        // Retail game-tick clock for the scripted CLUT-cell effects: one game
        // tick spans `frame_step` vsyncs (the adaptive `DAT_1F800393` factor
        // written by `FUN_80016B6C`; see [`legaia_engine_vm::frame_clock::FrameClock::frame_step`]). Count the sim
        // ticks that map to a retail vsync and bank a game tick every
        // `frame_step` of them; [`Self::step_clut_fx`] drains the bank
        // against the host's VRAM. Only accumulates while effects are live
        // (capped so an undrained host can't wind up a backlog).
        if self.clock.display_frame_step == 1
            && self.world_map.map_display.is_none()
            && !(self.ambient.clut_fx.is_empty() && self.ambient.clut_blend_fx.is_empty())
        {
            self.ambient.clut_vsync_accum += 1;
            if self.ambient.clut_vsync_accum >= self.clock.game_frame_wait() {
                self.ambient.clut_vsync_accum = 0;
                self.ambient.clut_pending_game_ticks =
                    (self.ambient.clut_pending_game_ticks + 1).min(600);
            }
        }
        // The modelled CD drive under a field XA one-shot: one vsync of its
        // read span elapses per world tick (`World::push_field_xa_cue`).
        self.tick_field_xa_busy();
        // The BGM swap poller's clock (`FUN_800243F0`, once a game frame,
        // its settle and install counted in vsyncs).
        self.audio.bgm_swap_held_call = self.audio.bgm_swap.in_flight();
        self.tick_bgm_swap(self.clock.display_frame_step.clamp(1, 255));
        // The drive under the poller's battle pre-stage: its read in flight
        // runs every vsync; the poller's pass is below, on the frame's clock.
        self.tick_battle_prestage_drive(self.clock.display_frame_step.clamp(1, 255));
        // Step the active full-screen fade. A template with a hold countdown
        // is dropped once the ramp lands (hosts stop drawing the overlay); one
        // whose hold word is `-1` - the battle-end / escape template - keeps
        // its end colour up until the battle teardown clears it
        // (`FadeState::holds_at_end`, `finish_battle`).
        //
        // In battle on retail's cadence the fade actors (`FUN_80025000`,
        // whose ramp `FUN_80020C14` drains `DAT_1F800393` a call) tick with
        // the battle pass, a frame step at a time
        // (`World::battle_anim_pass_vsyncs`); between passes they hold. The
        // field's take their step below, once the tick knows whether it opens
        // a game frame.
        let pass_vsyncs = if self.mode == SceneMode::Battle {
            self.battle_anim_pass_vsyncs()
        } else {
            1
        };
        self.battle.anim_pass_vsyncs = pass_vsyncs;
        let field = matches!(self.mode, SceneMode::Field | SceneMode::WorldMap);
        if !field {
            self.step_screen_fades(pass_vsyncs);
        }
        // Step the scripted global multiply tint (op `0x4C 0x12`). A ramp
        // that lands on a non-neutral target HOLDS there (a screen faded to
        // black stays black until a new op replaces it); one that lands on
        // the neutral identity is dropped so the render path returns to
        // untouched. The op-`0x34` sub-0 screen effect is **not** a second
        // channel here - it is a pool colour tween emitting
        // `FUN_80024EE4` pushes, stepped by `tick_handler_actors`.
        if let Some(t) = self.presentation.tint.as_mut() {
            t.step();
            if t.is_identity() {
                self.presentation.tint = None;
            }
        }
        // Step an op-`4C 13` clear-colour ramp (its `FUN_8003C5F0` slot jobs).
        if let Some(r) = self.presentation.clear_ramp.as_mut() {
            r.elapsed = r.elapsed.saturating_add(1);
            self.presentation.clear_rgb = r.value();
            if r.elapsed >= r.total {
                self.presentation.clear_ramp = None;
            }
        }
        // Consume a pending FMV transition the field VM signalled last frame
        // (op `0x4C 0xE2`). Retail's main mode dispatcher reads the
        // next-game-mode global one frame after the op writes it, so the flip
        // into the cutscene mode lands here, at the top of the following tick.
        self.maybe_enter_pending_cutscene();
        // Effect-pool walker on the retail-frame sub-clock: retail runs the
        // per-frame walker once per rendered frame with its vsync catch-up
        // factor - one sweep per vsync. Under the 1:1 denomination above that
        // is one sweep per sim tick; the gate names the clock the walker's
        // wait counters are denominated in rather than thinning them.
        // REF: FUN_801E0088
        //
        // In battle on retail's cadence the walker's sweeps run with the
        // battle pass, one per vsync the pass spans, so an effect stands
        // where the pass left it until the next one (as on retail's screen).
        //
        // On that cadence the sweeps belong to the battle draw tick, where
        // retail calls the walker (`jal 0x801E0080` at `0x80048128`): behind
        // the frame driver's discarded draw and the state machines' and the
        // module's draws, ahead of the bodies' burning puffs. The anim pass
        // runs them there (`World::tick_battle_anim_pass`).
        if self.clock.display_frame_step == 1 && walks_lists {
            if self.mode == SceneMode::Battle && self.toggles.battle_sm_frame_cadence {
                self.battle.walker_sweeps_owed = pass_vsyncs;
            } else {
                for _ in 0..pass_vsyncs {
                    self.tick_effects();
                }
            }
        }
        if walks_lists {
            self.tick_move_vms();
        }
        // Actor pool on the retail **game-tick** clock. Retail resolves one
        // `DAT_1F800393` per frame (`FUN_80016B6C`) and runs the per-actor
        // dispatcher once per game tick, so with the field floor of 2
        // (installed by the scene loader `FUN_801D6704`) the pool advances
        // every second vsync - and the tick that fires carries `frame_step`
        // into the dispatcher's scalars instead of `1`.
        //
        // The pairing is the whole point, and neither half is correct alone:
        // every retail duration accumulates `DAT_1F800393` rather than `1`
        // (`t = min(t + dt, d)`), which makes durations **cadence-invariant** -
        // a 600-frame move arrives after 600 vsyncs at any cadence. Gating
        // without the scalars would halve wall-clock speed; scaling without
        // the gate would double it. Together they leave every duration where
        // it was and only drop the *sample rate*: retail emits a pose every
        // `frame_step` vsyncs, so the engine draws proportionally fewer
        // intermediate poses over the same wall-clock span.
        //
        // REF: FUN_80016B6C (cadence resolver), FUN_801D6704 (field floor)
        if self.clock.display_frame_step == 1 && runs_master_driver {
            self.clock.actor_vsync_accum += 1;
        }
        self.release_field_frame_cost();
        self.reprice_field_frame_in_flight();
        self.settle_frame_vblanks();
        self.charge_score_vblank();
        self.seat_field_pad_sample(false);
        self.stretch_frame_for_xa_start();
        let actor_tick_fired =
            self.opens_game_frame(self.clock.actor_vsync_accum) && runs_master_driver;
        if actor_tick_fired {
            // The field frame-cost model prices the frame
            // (`World::price_field_frame`); under a frame cost the frame
            // opens on the step the one before resolved
            // (`FrameClock::open_costed_game_frame`).
            self.price_field_frame();
            self.open_on_battle_step();
            if let Some(seat) = self.seated_frame {
                self.clock.frame_step = seat.step;
                self.clock.next_frame_step = None;
                self.clock.frame_cost = seat.cost.or(self.clock.frame_cost);
            }
            self.clock.open_costed_game_frame();
            self.delay_frame_for_opening_score();
            self.seat_field_pad_sample(true);
        }
        self.clock.game_tick_fired = actor_tick_fired;
        self.clock_clut_walk(runs_master_driver, actor_tick_fired);
        // Retail's frame-begin driver services the timed sound-source
        // auto-release before anything else in the frame (`FUN_800267FC`,
        // called at `0x800169FC`), ahead of the field VM's slice. It runs
        // once a game frame and its accumulator advances by that frame's
        // step (`lbu v0,0x393` at `0x8002687C`); the expiry test
        // (`deadline - elapsed < 0` at `0x8002681C`) is only made on a frame
        // begin. So a release fires on the first game frame whose begin finds
        // the elapsed count past the deadline: at frames of 4 a deadline of
        // `60` fires 68 vsyncs past the arm frame's begin, not 62 (`kor5`
        // `P2[5]`'s closing fade: the decrescendo opens on vsync 2307, the
        // source stops on 2375). Counting one a vsync fired every release on
        // a step above 1 up to two frames early. Outside the master driver
        // (the in-field menu's CARD mode) the game frame is the vsync.
        // PORT: FUN_800267FC
        let release_step = if self.clock.display_frame_step != 1 {
            None
        } else if !(runs_master_driver
            && matches!(self.mode, SceneMode::Field | SceneMode::WorldMap))
        {
            Some(1)
        } else if actor_tick_fired {
            Some(self.clock.frame_step.max(1))
        } else {
            None
        };
        if self.clock.display_frame_step == 1 {
            // Held frame or not.
            self.run_score_fade(1);
        }
        if let Some(step) = release_step {
            // The teardown gates (`record[+8]` active, `_DAT_8007B868`) live
            // in the libsnd voice binding the engine replaces, so the engine
            // arm is "release when it fires" unconditionally.
            if let legaia_engine_system::sound_state::SoundReleaseTick::Fired { .. } =
                self.audio.sound_release.tick(step, true, false)
            {
                self.audio.pending_sound_release = true;
                self.audio.bgm_slot_stops = self.audio.bgm_slot_stops.wrapping_add(1);
                self.audio.bgm_fade_vsyncs = 0;
                // What the expiry does is the field-BGM detach, inline: the
                // released record is the BGM slot `0x8007052C`, and the arm
                // at `0x80026828..0x8002686C` is `FUN_800266E0`'s body - pan
                // reset `FUN_8002657C(0, slot)`, `FUN_80064370(slot[+0xA])`,
                // `DAT_8007B708 = 0` - behind the same `_DAT_8007B868` gate.
                // `FUN_800266E0` is BGM sub-op 2's primitive, so the expiry
                // reaches both hosts' BGM routing as that pause.
                //
                // Inside a sub-op 9 -> 0xA swap the slot still holds the
                // *outgoing* track (the poller `FUN_800243F0` stalls its
                // install on the commit, and the router holds the incoming
                // one the same way), so that is what the release stops - a
                // cutscene's `9 · 5 · 0xA` fades the old score out while the
                // new one waits for the commit.
                self.pending_field_events.push(
                    legaia_engine_field::field_events::FieldEvent::Bgm {
                        text_id: 0,
                        sub_op: 2,
                    },
                );
            }
        }
        // The script contexts stepped below time themselves on this clock
        // (`FrameClock::script_frame_delta`).
        self.clock.game_tick_live = self.clock.display_frame_step == 1 && runs_master_driver;
        self.clock.count_credited_frame();
        if field && !returning {
            self.step_screen_fades(self.field_fade_vsyncs());
            self.step_menu_return_lift();
        }
        if self.mode == SceneMode::Field {
            self.draw_player_shake_pair();
        }
        // The swap poller's second slot, behind the BGM slot's and ahead of
        // the frame's scripts: a script waiting on the acknowledge runs on in
        // the frame that writes it. The poller's battle pre-stage block is
        // the same call's third branch, taken only with both slots settled:
        // it tests the slots as the call opens, ahead of the second slot's
        // pass that may land it. The BGM slot's stages `0` and `1` test the
        // drive first (`World::bgm_swap_drive_pass`).
        self.bgm_swap_drive_pass();
        self.tick_battle_prestage();
        self.tick_side_band_load(self.clock.display_frame_step.clamp(1, 255));
        // The pager's call of this game frame, while it collapses a closed
        // box or rests behind one: no box loads or types on such a call
        // (`PagerRest`).
        if self.clock.game_tick_fired || !self.clock.game_tick_live {
            self.dialog.step_pager_rest(self.clock.frame_step);
            self.spend_one_shot_box_frame();
        }
        if actor_tick_fired {
            self.clock.actor_vsync_accum = 0;
            // The ambient move-VM effect parts (jou's CLUT-cell cyclers and
            // lightning director, every stager part) are nodes of the same
            // actor lists: the part tick `FUN_80021DF4` is their node handler,
            // so they step on this pass and no other vsync. Banked here and
            // run ahead of the placements below
            // (`World::run_banked_ambient_part_ticks`); the host's
            // `step_ambient_fx` drains what is left, and the VRAM half. A clock of their own drifted half a pass off
            // the walk, and a part's `rand()` op then drew on a vsync where
            // retail draws nothing (`deroa`'s, every second pass).
            //
            // Only while the field's lists are walked. A mode switch into a
            // fight or a minigame re-seeds the actor free stack and the list
            // sentinels (`FUN_8001E1B4`, `0x8001E324..0x8001E364`), and the
            // return to the field skips the re-seed and brings the parked
            // pool back whole (`0x8001E308` / `0x8001E31C`): the parts stand
            // still while the field is away. Banked through a fight, the
            // first field frame after it ran up to 600 of their passes at
            // once, every `rand()` op among them. The dance hall's tree is
            // its own (`World::stage_dance_ambient`) and does tick.
            //
            // The battle intro runs over the field's mode here, and its init
            // makes the same re-seed (`FUN_801CE8CC` -> `FUN_8001DCF8` ->
            // `FUN_8001E1B4`). Banked under it, the overworld's emitters drew
            // on through the whole window (`map03`'s three words a pass,
            // `141` of them) where retail's stream stands at the intro's
            // seeding, so the formation roll took other words.
            // REF: FUN_8001E1B4, FUN_801CE8CC
            let walks = self.field_lists_walk() && !self.battle_intro_owns_frame();
            if !self.ambient.fx.is_empty() && walks {
                self.ambient.pending_game_ticks = (self.ambient.pending_game_ticks + 1).min(600);
            }
            self.ambient.walk_pass_unbanked = self.ambient.fx.is_empty() && walks;
        }
        if actor_tick_fired && walks_lists {
            self.tick_actor_physics();
            // The `jalr node[+0x0C]` arm of the same walk: run the ported
            // per-frame handler kernels (the colour tween, the field VM
            // clone's clip-fraction fade, the `4C 86` reflection pairs) and
            // drop the actors that raised the kill bit - this pass's own
            // expiries plus any marked by the scene-transition sweep or a
            // `FUN_8003CF40` retire since the last tick.
            // REF: FUN_8002519C
            // The handlers scale by `DAT_1F800393`, the step this frame opened
            // on: a frame before it that overran its own step moves none of
            // them further.
            self.cutscene.program_pass_owed =
                matches!(self.mode, SceneMode::Field | SceneMode::WorldMap);
            self.tick_handler_actors(self.clock.frame_step.max(1));
            self.tick_actors();
            // Actor-VM glides (op 0x09 `MotionAt` -> `start_motion`): one
            // motion-VM pursue step per game tick toward the recorded target.
            self.tick_actor_motions();
        }
        // Drain the scripted countdown the field VM armed with `0x4C 0xD3`.
        // Retail's scheduler runs once per display frame off the play clock,
        // so drive it on the same retail-frame sub-clock the other 60 Hz
        // consumers use.
        if self.clock.display_frame_step == 1 {
            self.tick_escape_timer();
        }
        // Tick art-learned banner countdown - clear when it reaches zero.
        if let Some(banner) = &mut self.party.current_art_banner {
            if banner.frames_remaining > 0 {
                banner.frames_remaining -= 1;
            } else {
                self.party.current_art_banner = None;
            }
        }
        // Tick level-up banner countdown; when it expires the next member who
        // levelled in the same fight takes the slot (see
        // `World::party.pending_level_up_banners`).
        if let Some(banner) = &mut self.party.current_level_up_banner {
            if banner.frames_remaining > 0 {
                banner.frames_remaining -= 1;
            } else {
                self.party.current_level_up_banner =
                    self.party.pending_level_up_banners.pop_front();
            }
        }
        // Advance the post-battle Seru-capture banner; clear when it finishes.
        if let Some(banner) = &mut self.party.current_capture_banner {
            banner.tick_frame();
            if banner.is_done() {
                self.party.current_capture_banner = None;
            }
        }
        // Advance the opening-cutscene narration roller. The crawl is
        // timer-driven only (retail `FUN_80037174` has no per-line confirm
        // skip; the player skips the WHOLE opening through the hand-off
        // packet instead - see `take_prologue_handoff`). Clear it once every
        // page has scrolled off so the suspended cutscene timeline resumes.
        // The roller is an actor: the walk runs one handler pass a game
        // frame, which adds that frame's step (`FUN_80037174`,
        // `0x80037228..0x80037250`). The pass of the frame that spawned it is
        // the walk's behind its record; here it runs with the next frame's
        // opening, ahead of the records, so a record waiting on the crawl
        // reads the retirement on retail's frame. Off the game-frame clock it
        // counts vsyncs and runs a pass every `frame_step` of them.
        let step = u16::from(self.clock.frame_step);
        let vsyncs = self.clock.display_frame_step as u32;
        let (live, opened) = (self.clock.game_tick_live, self.clock.game_tick_fired);
        if let Some(narration) = &mut self.cutscene.narration
            && !match (live, opened) {
                (true, true) => narration.pass_at_step(step),
                (true, false) => true,
                (false, _) => narration.tick_at_step(vsyncs, step),
            }
        {
            self.cutscene
                .crawl_released
                .extend(narration.take_released_parent());
            self.cutscene.narration = None;
        }
        // The retirement (or a kill inside a record's slice) frees the
        // context the crawl's op halt-acquired.
        Self::release_crawl_parents(
            &mut self.cutscene.crawl_released,
            &mut self.field_vm.channels,
        );
        // Tick the live `4C E1` text balloon (FUN_801DA7F0 handler; see
        // `legaia_engine_dialog::text_balloon`). The handler tests the player's
        // engaged bit (`_DAT_8007C364 +0x10 & 0x80000`, `0x801DA848..0x801DA860`),
        // which a talk raises and so does every script record that holds the
        // player: the place-name plate of a scene whose arrival record runs
        // (`kor`) ends on its first frame, before it is ever drawn. On the
        // game-frame clock the handler runs once a pass and adds the frame
        // step (`0x801DA8D4..0x801DA8E4`), so the plate stands a whole number
        // of passes; off it, once a vsync.
        //
        // A pack's cutscene raises its banners while it holds the player, and
        // they run their length.
        // A record spawned this pass and over in its first slice held the bit
        // up while the balloon's handler ran
        // ([`crate::world::FieldVmState::spawn_held_player`]).
        let balloon_pass = !live || opened;
        let spawn_held = balloon_pass && std::mem::take(&mut self.field_vm.spawn_held_player);
        let balloon_engaged = self.dialogue_owns_input()
            || !self.expansion.cutscene.locks_player() && (spawn_held || self.player_engaged_bit());
        if walks_lists
            && balloon_pass
            && let Some(balloon) = self.cutscene.text_balloon.as_mut()
        {
            let engaged = balloon_engaged;
            let cadence = if live {
                i16::from(self.clock.frame_step)
            } else {
                self.clock.display_frame_step as i16
            };
            if balloon.tick(engaged, cadence)
                == legaia_engine_dialog::text_balloon::BalloonTick::Killed
            {
                self.cutscene.text_balloon = None;
            }
        }
        // Run every live camera-register zone ramp (op `0x43` sub-3..6). Same
        // position in the frame as the balloon above and for the same reason:
        // both are `+0x0C` handlers on retail's one effect-actor list, and
        // this is the one tick path all three hosts reach. Which is also why
        // both sit behind `runs_master_driver`: an actor-list handler is
        // reached only through `FUN_8002519C`, and the CARD-mode frame does not
        // walk the lists at all.
        if walks_lists {
            self.tick_register_ramps();
        }
        // The camera vertical-offset easing `FUN_801DA390`: one call a game
        // pass, walking `_DAT_8007BCAC` toward `scene_ctrl[+0x4A] -
        // player[+0x16]`. Its one caller is the head of the entity tick
        // `FUN_801DA51C` (`jal` at `0x801DA52C`), an actor-list handler, so it
        // steps on the actor game tick: its unit steps are one a pass, not one
        // a vsync.
        // Its caller is a field-list handler, so it stands still while a
        // fight or a minigame holds the lists; the field init re-seeds the
        // accumulator on the way back (`World::seat_warp_field_return`).
        // In the field and on the overworld it runs behind the player's tick
        // instead (the two arms below).
        let on_foot = self.mode == SceneMode::WorldMap && self.world_map.map_display.is_none();
        if actor_tick_fired && self.field_lists_walk() && self.mode != SceneMode::Field && !on_foot
        {
            self.tick_camera_offset_ease();
        }
        // The three frame-delta timer templates (`0x801F2858` bars,
        // `0x801F2840` eased moves, `0x801F27EC` floor-ladder rungs) ride the
        // same gate for the same reason: all three are `+0x0C` handlers on
        // that one effect-actor list.
        self.cutscene.element_pass_owed = false;
        self.cutscene.timer_pass_owed = false;
        self.cutscene.element_focus_step = [0; 2];
        if walks_lists {
            let delta = self.clock.display_frame_step.min(u16::from(u8::MAX)) as u8;
            // Under the retail walk they step once a pass, behind the player
            // and the scripts ([`Self::step_owed_timer_pass`]); between passes
            // retail's frame stands.
            let held = !self.toggles.smooth_walk
                && self.clock.game_tick_live
                && (self.mode == SceneMode::Field || on_foot);
            self.cutscene.timer_pass_owed = held && actor_tick_fired;
            if held {
                self.tick_ladder_pools();
            } else {
                self.tick_field_timer_actors(delta);
            }
            // The element channel rides the same gate for the same reason -
            // the ambient emitter is a `+0x0C` handler on that one
            // effect-actor list, and its own template
            // (`0x801F271C`) sits in the very table the three above come from.
            // Unlike those timers the emitter has no `delta` to scale by: it
            // runs its 24 draws once per list walk, so it steps on the game
            // tick (`0x801D6058` handler, one call per pass). Run every
            // vsync, `vell` drew twice retail's `rand()` count at 30 fps.
            // Self-gates to a no-op on an empty channel. The intro's init
            // rebuilds the actor lists (`FUN_801CE8CC` -> `FUN_8001DCF8` ->
            // `FUN_8001E1B4`, sentinels at `0x8001E338..0x8001E364`), so the
            // emitter's node is gone for the whole transition.
            // REF: FUN_801CE8CC, FUN_8001E1B4
            // In the field and on the overworld it runs behind the player's
            // tick and the system script instead (the two arms below).
            let element_pass = actor_tick_fired && !self.battle_intro_owns_frame();
            let behind_scripts = self.mode == SceneMode::Field || on_foot;
            self.cutscene.element_pass_owed = element_pass && behind_scripts;
            if element_pass && !behind_scripts {
                let mut rng = crate::world::WorldRng::new(self.rng_state);
                self.tick_cutscene_elements(delta, || rng.step());
                self.diag_rand_span(self.rng_state, rng.state(), "mode_tick:660");
                self.rng_state = rng.state();
            }
            // The fog pool's render step (`FUN_8003F348`, run from the field
            // render pass) sees `DAT_1F800393` as its `dt`, and the pass draws
            // once a game frame: a retail state films each record's age moving
            // `rate * 2` on the pass vsync and holding on the vsync between.
            // So the pass banks its frame step and the vsync between banks
            // nothing, where the hosts' per-tick step re-emits the same frame.
            // A per-vsync `dt = 1` aged the pool half a pass ahead of retail
            // on every second vsync, so a record aged out and freed its slot a
            // vsync early and the next pass's spawner drew past retail's.
            if actor_tick_fired {
                let step = u32::from(self.clock.frame_step.max(1));
                self.fog.pending_dt = self.fog.pending_dt.saturating_add(step);
            }
        }
        // The three-actor-talk controller's per-frame flag poll: when the
        // scene script drops the talk lock (system flag 0xD), the controller
        // despawns and the story party un-collapses. Same all-hosts tick
        // position as the ramps above.
        // The controller is an actor (`FUN_801D27E0`), ticked once a game
        // frame by the actor walk: its fade counters add the frame step a
        // frame, not a vsync (`nilboa`'s Delilas intro: phase `1` on vsync
        // `283`, `2` on `316`).
        if runs_master_driver {
            if self.clock.game_tick_fired || !self.clock.game_tick_live {
                self.tick_three_actor_talk();
            } else if self.dialog.three_actor_talk.is_some()
                && self.input.just_pressed(input::PadButton::Square)
            {
                // Retail's newly-pressed word `_DAT_8007B874` is the game
                // frame's: the pad is sampled once a frame, so an edge
                // holds from one controller pass to the next. The hosts'
                // edge lasts one vsync, so a press between two game
                // frames is kept for the pass that reads it.
                self.dialog.talk_switch_requested = true;
            }
        }
        // Menu-staged Door uses (Door of Wind warp / Door of Light
        // escape): hand the staged record to the pause-menu session, whose
        // travel art ends in the named scene transition the scene host
        // already drains.
        self.drain_staged_menu_warp();
        // The pause-menu session's post-menu half: the ramp-down to the
        // travel-art hand-off, then the art itself, on every host. In the
        // field and on the overworld its node stands at the tail of list
        // `0`, behind the ambient emitter's, so those arms run it there.
        if !matches!(self.mode, SceneMode::Field | SceneMode::WorldMap) {
            self.tick_pause_session();
        }
        // A minigame the player can enter must be one the player can leave.
        self.poll_minigame_escape();
        match self.mode {
            SceneMode::Battle => {
                // The frame driver's discarded `rand()` draw, once a battle
                // frame (`FUN_80046A20` `0x80046D2C`).
                self.tick_battle_pass_draw();
                // The kept object 1's spin, the next store on the same pass
                // (`0x80046D34`).
                self.tick_battle_backdrop_spin();
                // Battle animation advance. This is SIMULATION, not
                // presentation: its staged-clip end edge retires `ADVANCE_DONE`
                // and converges the anim id pair - the pacing gate whose
                // failure parks the attack chain at `AttackChain` (`0x1E`)
                // forever. It ran only from the native window's redraw, so the
                // browser and headless hosts never advanced it at all; it must
                // sit here, where every host reaches it. Retail advances the
                // anim system in the frame driver's tick passes (`FUN_8002519C`)
                // ahead of the render passes, which is this position.
                //
                // Ahead of the dialogue gates below, and outside
                // `live_battle_tick`, deliberately: that function early-returns
                // while a command session or a submenu is open, and a command
                // session stays open for as long as the player deliberates.
                // Driving the anims from inside it would freeze every actor's
                // idle loop for that whole window and un-freeze it on confirm.
                // REF: FUN_8002519C
                //
                // On retail's cadence the pass runs once a battle frame and
                // advances by the frame step (`World::battle_anim_pass_vsyncs`);
                // the ticks between hold every actor where the pass left it.
                //
                // On retail's cadence the anim tick runs after the frame
                // driver's pass instead (`World::tick_battle_anim_pass`).
                self.battle.anim_slot_reached = false;
                if self.battle.anim_pass_vsyncs > 0 && !self.toggles.battle_sm_frame_cadence {
                    self.tick_battle_animations();
                }
                // The Arts announcement banner's slide clock. Retail steps it
                // from the battle DRAW tick (`FUN_800480D8`); the engine steps
                // it here so every host advances it, and reads the quads back
                // at draw time (`World::battle_arts_banner_quads`).
                //
                // Once a battle frame, by that frame's step: the draw tick
                // runs once per frame (`jal 0x801E2524` at `0x80048140`, the
                // first body's draw) and walks the clock by
                // `DAT_1F800393 << 3`. Stepped by the frame step on every
                // vsync, the slide ran three times retail's speed on a
                // step-3 frame and landed in a dozen vsyncs where retail's
                // takes forty.
                // REF: FUN_800480D8
                //
                // On retail's cadence the step runs in the pass's draw
                // instead, behind the node ticks whose commit raises the
                // banner (`World::tick_battle_anim_pass`).
                if self.battle.anim_pass_vsyncs > 0 && !self.toggles.battle_sm_frame_cadence {
                    self.battle.arts_banner_drawn_level = None;
                    self.tick_arts_banner(self.battle.anim_pass_vsyncs);
                }
                // In-battle dialogue box (the tutorial text the engage script
                // opened across the transition): the box owns the frame -
                // retail parks the battle under it (the camera holds the
                // dialogue close-up while the text is up) and a confirm /
                // cancel press advances / dismisses it. Drive whichever
                // dialogue channel is live: the inline-script runner carried
                // across the Field -> Battle transition (only Field ticks it
                // otherwise, so it would stick mid-line forever), or the
                // simplified `current_dialog` box on the field / overworld
                // dismiss idiom (`op4c_n5_sub4_dialog_advance` /
                // `tick_world_map_npc_dialog`).
                let out = if self.dialog.inline.is_some() {
                    self.with_list_two_context(Self::drive_inline_dialogue);
                    None
                } else if self.dialog.current.is_some() {
                    if self.input.confirm_pressed() || self.input.cancel_pressed() {
                        self.dialog.current = None;
                        self.pending_field_events
                            .push(legaia_engine_field::field_events::FieldEvent::DialogDismissed);
                    }
                    None
                } else {
                    // A battle that was ENTERED must be DRIVEN. Retail's
                    // action SM (`FUN_801E295C`) has no "loop enabled"
                    // concept - once the battle scene is up it always runs
                    // the full per-frame driver until a wipe resolves it.
                    // This arm used to be gated on
                    // [`crate::world::WorldToggles::live_gameplay_loop`], falling back to a bare
                    // [`Self::step_battle`] that applies no damage, arms no
                    // turn and never calls [`Self::finish_battle`] - while
                    // battle *entry* (a field carrier's `3E FF` scripted
                    // fight, a world-map region encounter) was never gated
                    // at all. The result was an unresolvable battle: the
                    // ungated entry paths could strand a default session in
                    // `SceneMode::Battle` forever. The Field arm's random
                    // encounter *roll* stays opt-in below; driving a battle
                    // the engine is already in does not.
                    // REF: FUN_801E295C (the retail action SM this drives)
                    self.live_battle_tick()
                };
                // The stage colour pass (`FUN_80050120`'s ambient and
                // backdrop ramps) runs after the action SM in the frame
                // driver (`jal 0x801E295C` at `0x80047048`, `jal 0x80050120`
                // at `0x8004712C`), so the summon close-up's `ctx[+0x243]`
                // dims the stage on the very pass that raises it - in step
                // with the close-up accumulator the same pass advances.
                // Ahead of the SM it trailed the accumulator by a frame.
                self.tick_battle_ambient();
                // The same pass then runs the rumble words down
                // (`0x80047164..0x8004725C`, after the `ctx[+0x328]`
                // accumulator), ahead of the anim tick's hit writes.
                self.tick_battle_rumble_decay();
                out
            }
            SceneMode::Field => {
                // The Field arm as a whole is the engine's counterpart of
                // the retail player master frame handler - the field
                // overlay's per-frame driver that wraps everything below:
                // engaged-flag gating, locomotion (FUN_801D01B0), the
                // vertical settle (FUN_801D1BA0), touch/walk-on dispatch
                // (FUN_801DE234/801DE3E0 through FUN_801D1EC4), the camera
                // update (FUN_801DB510/801DAA50) and the intro-skip packet
                // (pad 0x100 while `_DAT_1F800394 & 0x4000000` ->
                // `FUN_8001FD44("town01", 3)`, ported as
                // `World::take_prologue_handoff`). Leg-for-leg mapping in
                // the comments below; the retail body is
                // `overlay_cutscene_dialogue_801d1344.txt`.
                // PORT: FUN_801d1344 (frame-pump orchestration; legs are
                //                     individually ported + cited below)
                //
                // Per-tick: one Cross/Circle edge feeds at most one of the
                // script's 0x4C dialog poll or the interaction probe.
                self.dialog.input_consumed = false;
                // The player's tick leads the frame. Retail's actor-list walk
                // (`FUN_80016444` -> `FUN_8002519C`) starts on list 0, and the
                // player's node (tick `FUN_801D1344`: the pad step
                // `FUN_801D01B0`, the settle `FUN_801D1BA0` with the clip
                // tick `FUN_800204F8` at its tail) is that list's first live
                // node, ahead of the dialogue pager, the system channel
                // (`FUN_801DA51C`) and the scene's record contexts; the
                // placements (list 2) tick last (a RAM walk of the lists in
                // `town01`'s opening, `captures/w60-A/ld`). So a script reads
                // the player as this frame left it: a record spinning on the
                // player's clip end (`AD F8 08`) sees the latch the frame it
                // lands, and the player steps against the placements where
                // the frame before left them.
                // The step runs the walk-regen tick ahead of the pad
                // controller, behind the same gate
                // (`World::tick_field_walk_regen`); its Incense zero edge
                // raises the wear-off notice, which runs here.
                self.locomotion.locked_at_walk_gate = self.field_player_movement_locked();
                let before_walk = self.fog_player_world_pos();
                self.keep_readout_pos();
                self.locomotion.let_through_at_player_tick = self.flags.story_flags
                    & legaia_engine_field::camera::CAMERA_LOCKED_EASE_FLAG
                    != 0;
                self.step_field_locomotion();
                self.tick_incense_notice();
                // Vertical settle + ledge-hop trigger. Retail runs this as a
                // separate per-frame controller after the walk commits, so
                // it reads the step-delta pair the walk just wrote.
                // PORT: FUN_801d1ba0
                if let Some(pslot) = self.player_actor_slot {
                    self.step_field_vertical(pslot as usize);
                }
                // The tick's camera leg (`0x801D17DC..0x801D1830`): with
                // scratchpad bit 22 raised, the zone re-query at the tile the
                // walk and the settle left, ahead of every record slice.
                self.requery_region_mask_per_frame();
                if self.clock.game_tick_fired {
                    self.locomotion.player_pos_at_tick = self
                        .player_actor_slot
                        .and_then(|s| self.actors.get(usize::from(s)))
                        .map(|a| {
                            [
                                i32::from(a.move_state.world_x),
                                i32::from(a.move_state.world_y),
                                i32::from(a.move_state.world_z),
                            ]
                        });
                }
                // The camera vertical-offset ease `FUN_801DA390`, at the head
                // of the system channel's tick `FUN_801DA51C`: behind the
                // player's node, ahead of every record slice. It reads the
                // player as the tick just left him (the walk and the
                // settle) and calls him settled when `+0x16` / `+0x18`
                // still equal `+0x1E` / `+0x20`, the pair the top of the pass
                // copied (`0x801DA3E8..0x801DA40C`), so a record's move
                // later in the pass is never seen as motion: `deroa`
                // `P2[9]`'s retail film creeps one a pass while a record
                // walks the player, and the footing's fall from vsync `32`
                // eases on the pass it lands, not the next. The port takes
                // the copy where the last pass ended
                // (at the tail of [`Self::tick`]), so a move the
                // port lands on a vsync between passes (`doman` `P2[1]`'s
                // carried lift) still counts on the next one.
                // REF: FUN_801DA51C, FUN_801DA390
                if actor_tick_fired && self.field_lists_walk() {
                    self.tick_camera_offset_ease();
                }
                // Motion detection: diff every tracked actor's position
                // against the last tick's, so a body a script or a leg moved
                // (since the last tick) reads as moving for the clip pick.
                self.detect_field_actor_motion();
                // Locomotion animation: the clip tick at the settle's tail,
                // off the pick the settle just made, folded into the
                // player's `pose_frame` for the host's posed-mesh rebuild. The
                // battle intro's init rebuilds the actor lists, so no clip
                // steps under it.
                if !self.battle_intro_owns_frame() {
                    self.tick_field_player_anim();
                }
                // A committed battle suspends every field script context
                // until the fight returns (`Self::field_scripts_held_for_battle`).
                let scripts_held = self.field_scripts_held_for_battle();
                let particle_gate_was_up = self.fog.gate;
                // The entry script's install slice precedes a record spawned
                // at scene entry (`Self::step_install_slice_ahead_of_records`).
                let install_ran = !scripts_held && self.step_install_slice_ahead_of_records();
                // The emitter's node stands behind the system channel's and
                // ahead of the record contexts'
                // ([`Self::step_owed_element_pass`]). With no record up it
                // waits for the system slice below.
                if scripts_held || install_ran || self.record_contexts_live() {
                    self.step_owed_element_pass(before_walk);
                }
                // Retail-frame paced (see `step_spawned_record_contexts`).
                if !scripts_held {
                    self.step_spawned_record_contexts();
                }
                // No placement channel steps here: retail runs a placement's
                // own script only while a touch holds it engaged
                // (`World::pre_run_field_channel_prologues` has the
                // `+0x10 & 0x100` writers), which the engine plays as the
                // interaction timeline.
                let scripts_held = scripts_held || self.field_scripts_held_for_battle();
                // The scene system script (ctx `0xFB`) gets a whole retail
                // frame slice, not one instruction: see
                // [`Self::step_field_frame_slice`] for the three stop
                // conditions and what one-op-per-tick cost.
                if !scripts_held && !install_ran {
                    self.step_field_frame_slice();
                }
                self.step_owed_timer_pass();
                // On the pass a script raises the particle gate `_DAT_8007B854`
                // (`4C 30`) the emitter already draws: the installer
                // `FUN_8003AEB0` clears the word on every entry
                // (`0x8003B690`), and `doman`'s first pass after an arrival
                // draws the emitter's `72` and its bursts on the vsync the
                // scene opens on. A pass that ran ahead of a record found the
                // gate down and drew nothing, so it runs here.
                // REF: FUN_801D6058, FUN_8003AEB0
                self.cutscene.element_pass_owed |=
                    actor_tick_fired && !particle_gate_was_up && self.fog.gate;
                self.step_owed_element_pass(before_walk);
                // The opener of a travel art or a scene's closer, then the
                // pause session: nodes at the tail of the emitter's list. The
                // parts they seat are ahead of the part walk.
                self.step_owed_program_pass();
                self.tick_pause_session();
                // On a walk-on crossing the part walk waits for the record's
                // first slice, which the host runs behind this tick
                // (`World::run_owed_field_npc_ambient`).
                let parts_held = self.walk_on_spawn_due();
                if !parts_held {
                    self.bank_part_walk_for_new_parts(actor_tick_fired);
                }
                // A placement the system script engaged (`B1 <id> 08`) runs
                // its interaction once the frame is free.
                self.drain_placement_engagements();
                // Field script actors the VM just spawned or is running: the
                // op-0x43 scripted arcs (arc helper `FUN_801D5C08` + release
                // watcher `FUN_801D5D60`) and the op-0x34 sub-1 attached
                // lights' tear-down + keyframe script (`FUN_801E4470` /
                // `FUN_801E3E00`). Pool actors, one visit per frame.
                // REF: FUN_801d5d60, FUN_801e3e00
                self.tick_field_script_arcs();
                self.tick_field_attached_lights();
                // Field-NPC walk legs (cutscene walk-to-tile pokes,
                // actor-VM glides) - one motion-VM step per RETAIL
                // frame, writing back into `field_npc_positions` so collision /
                // interact probes follow the live NPC. The step decode takes
                // `dt = _DAT_1f800393` at 1, so one call credits one retail
                // display frame of glide (`field_npc_walk_step_speed`) and the
                // call rate has to be the retail 60 Hz frame clock. Retail
                // reaches the same wall speed from the other side: it visits
                // `FUN_8003774C` once per game tick and multiplies each leg by
                // `DAT_1F800393` (`0x80037868 lbu s2,0x393(s2)`).
                // REF: FUN_8003774C
                self.sweep_field_channel_lifetimes();
                if self.clock.display_frame_step == 1 {
                    self.tick_field_npc_motions();
                }
                // Whether the battle intro already owns this frame, read before
                // the carriers below can commit a fight: a carrier's commit
                // (`3E FF`, the encounter SM `FUN_801DA51C`) stores mode `8`
                // a frame after it arms, so the placements still walk on the
                // frame it lands (`rim_elm_queen_bee_battle`: every wanderer
                // steps on the commit's pass).
                let intro_owns_walk = self.battle_intro_owns_frame();
                self.tick_tile_board();
                // Rebuild the tile-actor draw list from the current board +
                // player cell (retail's per-frame board render pass).
                self.refresh_tile_board_draw_list();
                // The system channel's tick follows the player's: its
                // per-tick store of the idle clip base lands after the settle
                // has read the base.
                self.tick_field_system_channel_clip_reset();
                // The player's scale / tilt ramps, the NPC heading ramps and
                // the look rotations.
                self.tick_player_scale_ramp();
                self.tick_npc_heading_ramps();
                self.npcs.looks.tick(self.ramp_pool_step());
                if actor_tick_fired && !intro_owns_walk {
                    // The camera mover closes record list `0`.
                    self.draw_mover_shake_pair();
                    // The part list `1` walks ahead of list `2`, the
                    // placements and placed objects: their records (a touched
                    // prop's, a talk's, below) run behind it. A part such a
                    // record seats takes its first tick on the next pass, a
                    // system flag the record raises reaches a waiting part on
                    // the next pass, and one a part raises releases the
                    // record on the same pass. `vozz`'s tree record
                    // (`P1[7]`) seats two parts at vsync `581`, raises `0x0B`
                    // for them at `793` and waits on theirs from `888`:
                    // retail's timers read `240` behind the pass at `583`,
                    // one step off the `256` the seat left.
                    // REF: FUN_80016444, FUN_8002519C, FUN_80021B04
                    if !parts_held {
                        self.run_banked_ambient_part_ticks();
                    }
                }
                // Placed-prop layer: advance the prop clips, step an
                // in-flight prop record run (a door swing / cupboard search
                // through the field VM), and start a run for a movement
                // touch the locomotion just posted (the retail bit-4
                // auto-post of FUN_801D5B5C).
                self.with_list_two_context(Self::tick_prop_interactions);
                // Interaction probe (retail FUN_801cf9f4): talk to an adjacent
                // NPC / dismiss its box on the action button. Runs before the
                // carrier tick so a dialogue-accept engage launches the battle
                // the same frame.
                self.tick_field_interaction_probe();
                // A stager the touch resumed takes its first slice on the
                // touch's own frame, as a talk does: the placements tick
                // behind the player's node.
                // REF: FUN_8002519C, FUN_8003BC08
                if std::mem::take(&mut self.cutscene.touch_slice_owed)
                    && self.clock.script_slice_due()
                {
                    self.step_walk_on_first_slice();
                }
                self.tick_field_carriers();
                // Faithful dialogue path (opt-in): drive a just-opened field
                // dialogue through the field VM so branch handlers execute.
                self.with_list_two_context(Self::drive_inline_dialogue);
                // Interaction teardown: put an addressed NPC's authored facing
                // back once no dialogue channel owns the frame any more
                // (retail's `+0x5A` -> `+0x26` restore on the dialog SM's exit
                // path). Placed after the runner start above, so the frame the
                // talk begins already counts as engaged and the save survives.
                // REF: FUN_80039B7C
                // A placement's own context resumed as the interaction
                // timeline (a boss stager) is the same engaged SM: its
                // restore waits for the timeline's `0x21`.
                if !self.dialogue_owns_input()
                    && self.dialog.active_inline_prologue.is_none()
                    && !self.interaction_timeline_holds_talk_facing()
                {
                    self.release_talk_facing();
                }
                // Ambient streams (`FUN_80038158`): the walk and turn programs
                // a town's placements run between talks. Part of the actor
                // pool, so they advance on the actor game tick, not per
                // rendered frame - which is what keeps op 0x0D in lockstep
                // with its ramp scheduler. They tick after the talk's probe,
                // its record and its teardown above: retail's placements are
                // the last list `FUN_8002519C` walks (list 2, after the
                // player's node with its touch dispatch, the pager and the
                // record contexts), and a placement's node runs its record
                // (`0x8003BD34`) before its stream (`0x8003BD98`). So a talk
                // that opens this frame stands every stream this frame, and
                // one whose record ends on its `21` this frame starts the
                // talker and the streams behind it on this frame
                // (`World::ambient_engage_release_held`). Ticked ahead of
                // the talk, every villager's resume trailed retail's by a
                // game frame (`town01_npc16_dialogue_first_page`'s walk film).
                // REF: FUN_8002519C, FUN_8003BC08, FUN_80038158, FUN_80036D80
                // The battle intro rebuilt the actor lists, so no placement's
                // driver runs under it (`Self::battle_intro_owns_frame`, read
                // ahead of the carriers above).
                if actor_tick_fired && !intro_owns_walk {
                    // A crossing that spawns a walk-on record this frame
                    // runs that record's first slice ahead of the parts and
                    // the streams (`World::walk_on_spawn_due`), and a record
                    // spawned on this pass runs ahead of the streams: they
                    // wait for the host's dispatch.
                    if self.walk_on_spawn_due() || self.record_spawn_due() {
                        self.npcs.ambient_owed = true;
                    } else {
                        if parts_held {
                            // Something behind the hold took the crossing's
                            // record off this pass.
                            self.bank_part_walk_for_new_parts(true);
                            self.run_banked_ambient_part_ticks();
                        }
                        self.tick_field_npc_ambient();
                        // The same driver's height arm (`FUN_8003BC08`),
                        // after the tick moved anyone: the glide-class NPCs'
                        // Y.
                        self.tick_field_npc_heights();
                    }
                }
                // Screen-effect widgets (mask / sprite / panel / letterbox,
                // the ending-scene op-0x43 family) tick after the script step
                // that may have spawned them this frame.
                self.tick_screen_fx();
                if self.toggles.live_gameplay_loop {
                    self.live_field_tick();
                } else {
                    // `--no-live-loop` gates the encounter *roll* only: a
                    // battle something else armed (a scripted carrier's
                    // transition) is still clocked and drained, so the
                    // intro plays and the fight opens.
                    self.tick_encounter();
                    if let Some(roll) = self.drain_encounter_formation() {
                        self.begin_encounter_battle(roll);
                    }
                }
                None
            }
            SceneMode::Cutscene => {
                // An in-engine choreography cutscene (no STR FMV) is just a
                // field scene that suppresses field/battle dispatch, so the
                // field VM keeps stepping. While an STR FMV is playing
                // ([`active_fmv`] set), the field VM is suspended - retail
                // hands the frame to the cutscene/MDEC overlay - and the host
                // drives playback, calling [`finish_cutscene`] when it ends.
                if self.cutscene.active_fmv.is_none() {
                    let install_ran = self.step_install_slice_ahead_of_records();
                    self.step_spawned_record_contexts();
                    if !install_ran {
                        self.step_field_frame_slice();
                    }
                    self.tick_field_script_arcs();
                    self.tick_field_attached_lights();
                    self.tick_screen_fx();
                }
                None
            }
            SceneMode::WorldMap if self.world_map.map_display.is_some() => {
                // The map display (retail game mode `0x0D`) owns the frame:
                // its handler `FUN_80025F2C` runs the display tick and the
                // render tick, and none of the walk frame.
                if let Some(ctrl) = self.world_map.ctrl.as_mut() {
                    // The walk controller's one-tick reports do not outlive
                    // the frame that raised them.
                    ctrl.map_display_requested = false;
                    ctrl.entry_fade_draw = None;
                }
                self.pace_map_display();
                None
            }
            SceneMode::WorldMap => {
                // The opening chain's `map01` fly-in leg runs its cutscene
                // record over the world map (Mist title card + crawl + the
                // terminal SceneChange into Rim Elm), and a free-roam overworld
                // walk-on **beat** record (a Drake mist-wall force-walk band, a
                // gate-1 non-portal partition-2 record spawned by
                // `SceneHost::dispatch_walk_on_trigger` in WorldMap mode) is the
                // same single-context cutscene timeline. Step whichever is
                // installed; `step_world_map_locomotion` stands the overworld
                // player down while it plays (the force-walk lock).
                // Overworld helper spawns (an op-0x44 issued by a world-map
                // record) execute concurrently, same as the field arm - both
                // are retail-frame paced.
                //
                // One Cross/Circle edge per tick, as in the field arm: the
                // script's `0x4C` dialog poll and the talk-to probe in
                // `tick_world_map` share it.
                self.dialog.input_consumed = false;
                let particle_gate_was_up = self.fog.gate;
                let before_walk = self.fog_player_world_pos();
                self.keep_readout_pos();
                let install_ran = self.step_install_slice_ahead_of_records();
                // Clock a committed overworld encounter's field-to-battle
                // transition (the intro overlay rides this phase) and open
                // the fight when it elapses - the world-map twin of the
                // field drain in `live_field_tick`.
                self.tick_encounter();
                if let Some(roll) = self.drain_encounter_formation() {
                    self.enter_world_map_battle(roll);
                }
                // A fight that opened here owns the rest of the tick.
                if self.mode != SceneMode::WorldMap {
                    return None;
                }
                // The player's node heads the actor list, so his tick runs
                // ahead of the system channel's (the encounter roll, then the
                // scripts), of the emitter's and of the placements', as in the
                // field arm: each draws `rand()` in that order.
                // REF: FUN_801D1344, FUN_801DA51C, FUN_801D6058
                self.tick_world_map();
                // The vertical-offset ease heads the system channel's tick,
                // as in the field arm: it reads the footing the player's tick
                // just left. Ahead of him it trailed retail's
                // `_DAT_8007BCAC` by a pass, which drew every fog sheet a
                // unit off its height while the ground under him sloped.
                // REF: FUN_801DA51C, FUN_801DA390
                if actor_tick_fired && self.mode == SceneMode::WorldMap && self.field_lists_walk() {
                    self.tick_camera_offset_ease();
                }
                if install_ran || self.record_contexts_live() {
                    self.step_owed_element_pass(before_walk);
                }
                self.step_spawned_record_contexts();
                // The scene system script (ctx `0xFB`, MAN `P1[0]`). The
                // overworld is a mode-3 field-run scene and retail runs its
                // entry script like any field's: `map01`'s sets the visible
                // tile window (`46 24 EE F4 12 20`, `(-18, -12, 18, 32)` -
                // the window every library `map01` state holds) and raises
                // the ambient-particle gate (`4C 30`) that puts fog over the
                // continent. Same frame slice as the field arm.
                if !install_ran {
                    self.step_field_frame_slice();
                }
                self.cutscene.element_pass_owed |=
                    actor_tick_fired && !particle_gate_was_up && self.fog.gate;
                self.step_owed_element_pass(before_walk);
                self.step_owed_timer_pass();
                // As in the field arm.
                self.step_owed_program_pass();
                self.tick_pause_session();
                self.bank_part_walk_for_new_parts(actor_tick_fired);
                // The op-`0x43` scripted arcs a world-map record starts fly on
                // the same field-overlay pool actors as the field's (arc
                // helper `FUN_801D5C08` + release watcher `FUN_801D5D60`).
                // REF: FUN_801d5d60
                self.tick_field_script_arcs();
                // Cross-context walk legs a world-map record starts
                // (`C7 <id> ..`) run on the same per-actor walk kernel as the
                // field's (`FUN_8003774C`, from the actor driver every mode-3
                // scene runs). Without the step an overworld beat that walks
                // a placement and then waits on its halt bit (`B3 <id> 0A` -
                // urudre2's hand-off onto `map01`) parks for good.
                // REF: FUN_8003774C
                self.sweep_field_channel_lifetimes();
                if self.clock.display_frame_step == 1 {
                    self.tick_field_npc_motions();
                }
                // The generic ramps a script starts on a placement (`4C 40` ..
                // `4C 48`, `FUN_80036D80`) are actors of the one list walk, on
                // the overworld as in a town: `map03` P2[13] grows the Soren
                // from nothing (`CC 2A 40 D8 09 78 00`) and lifts it for
                // `0x2D0` vsyncs (`CC 2A 42 2E 04 D0 02`).
                // REF: FUN_80036D80, FUN_8002519C
                self.tick_npc_heading_ramps();
                // The same driver's scripted-motion half (`FUN_80038158`,
                // `jal` at `0x8003BD98`): each placed actor's tail-section-1
                // stream, its variant re-selected every tick on a story
                // flag. The overworld's own streams write story flags:
                // `map02` P1[0] raises `0x5A4` (P2[14]) once the Karisto cart
                // has stood east long enough, and the cart actor's `0x5A4`
                // variant flies it back and raises `0x467` / drops `0x466`,
                // the flags `station` P1[15] sells the ride on. Without the
                // tick the cart never returned.
                // The driver's height arm (`0x8003BC3C..0x8003BCF4`) runs on
                // the overworld too - `FUN_8003BC08` has no world-map gate.
                // Without it every placement snaps to the floor sample, so
                // `map03`'s floating castle (P1[1]: `31 1D` + `4C 42 84 03`,
                // `+0x16 = -(+0x8E)` = 900 up) drifts along the ground.
                // REF: FUN_8003BC08, FUN_80038158
                if actor_tick_fired && !self.battle_intro_owns_frame() {
                    self.run_banked_ambient_part_ticks();
                    // Behind a record the scene host runs its first slice of,
                    // as in the field arm.
                    if self.record_spawn_due() {
                        self.npcs.ambient_owed = true;
                    } else {
                        self.tick_field_npc_ambient();
                        self.tick_field_npc_heights();
                    }
                }
                // The per-actor anim tick: the overworld's MAN actors play
                // the kingdom bundle's slot-4 clips through `FUN_800204F8`
                // exactly as a town's do (a live `map01` actor list holds
                // four clip-bound actors resolving into that bank).
                self.tick_actor_anims();
                None
            }
            SceneMode::Dance => {
                self.tick_dance();
                None
            }
            SceneMode::Fishing => {
                self.tick_fishing();
                None
            }
            SceneMode::SlotMachine => {
                self.tick_slot_machine();
                None
            }
            SceneMode::BakaFighter => {
                self.tick_baka_fighter();
                None
            }
            SceneMode::MuscleDome => {
                self.tick_muscle_dome();
                None
            }
            // The pause menu owns the frame (retail CARD mode 0x17): field /
            // battle dispatch is suspended; the hosting session drives the
            // menu state machine and restores the suspended mode on close.
            SceneMode::Menu => None,
            // An expansion game mode or its picker owns the frame
            // (`World::tick_pack_mode`); field / battle dispatch is
            // suspended like the minigames'.
            SceneMode::Expansion => {
                self.tick_pack_mode();
                None
            }
            SceneMode::Title => None,
        }
    }
}

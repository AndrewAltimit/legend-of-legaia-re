//! One session frame: `BootSession::tick` and the steps around it (fog render
//! tick, global and field BGM, field SFX routing, the post-swap fix-ups, the
//! FMV hand-off, the world frame tail and the name-entry frame).

use super::*;

impl<S: AudioSink> BootSession<S> {
    /// The seated score's calcs for the vblank that opens the next world
    /// tick and the three behind it ([`Self::score_blank_seat`]): `None`
    /// with no seat, `Some(None)` where the next tick lies outside it.
    pub fn score_blank_seat_cycles(&self) -> Option<Option<[u32; 4]>> {
        let (first, calcs) = self.score_blank_seat.as_ref()?;
        let next = self.host.world.score_tick + 1;
        let at = |j: u64| {
            (next + j)
                .checked_sub(*first)
                .and_then(|i| calcs.get(usize::try_from(i).ok()?).copied())
        };
        Some(at(0).map(|c0| {
            [
                c0,
                at(1).unwrap_or(0),
                at(2).unwrap_or(0),
                at(3).unwrap_or(0),
            ]
        }))
    }

    /// The controller rumble the frame's last tick left
    /// (`World::rumble_frame`, `FUN_80018DB0`'s payload), which both play
    /// hosts hand their gamepad after the frame's ticks: the native window
    /// through gilrs force feedback, the page through the Gamepad API's
    /// `vibrationActuator`.
    pub fn rumble_frame(&self) -> legaia_engine_system::rumble::RumbleFrame {
        self.host.world.rumble_frame()
    }

    /// The fog pool's render step the play hosts run from their draw pass
    /// (`World::fog_render_step` through the field follow frame), for a
    /// headless driver that renders nothing but must keep the world in step
    /// with a host that does.
    ///
    /// The step is not presentation-only: it ages the pool and writes the
    /// live count (`_DAT_8007BCA8`) and the depth view the ambient emitter's
    /// fog spawner reads on the next tick (`FogPool::spawn`'s cap and
    /// overworld depth test), and each spawn that passes draws the world
    /// `rand()` stream. A driver that skips it runs a fogged scene on a
    /// different stream from the window. Same guard as the hosts: nothing
    /// runs outside game mode 3 or while the script gate is clear. The
    /// centre is only the frame resolver's no-camera fallback.
    pub fn fog_render_tick(&mut self) {
        let _ = self.step_field_fog([0.0, 0.0]);
    }

    /// The fog pool's render step, once per **sim tick**, on both play hosts
    /// (the window's `tick_frame_tail_effects`, the page's `tick_frame`) and
    /// every headless driver. The quads land on `World::fog_quads`, which
    /// the draw passes read; nothing else steps the pool.
    ///
    /// Per tick, not per redraw: one `World::tick` is one vsync, and the
    /// tick the actor pass fires on banks the step's `dt` (`FUN_8003F348`
    /// runs once in each game frame's field render pass); a tick between
    /// passes walks nothing and keeps the last pass's quads.
    /// The native window used to step it from its draw prep, once per
    /// redraw - so a redraw carrying two ticks aged the pool by `dt = 2` in
    /// one step, a redraw carrying none ran an extra `dt = 0` step, and since
    /// the step writes the live count and depth view the next tick's spawner
    /// reads (and a spawn draws the world `rand()` stream), the window's
    /// simulation depended on the monitor's refresh rate.
    ///
    /// The camera is the frame the scene draws through: `FUN_8003F348` runs
    /// inside the field render pass, under that pass's matrices, so a scripted
    /// shot takes the sheets with it, on the frame that moves it. The camera
    /// has ticked by the time this runs, so its globals hold this frame's
    /// pose; it is read as the camera stored it, never at the smooth camera's
    /// lead, because the step is simulation.
    /// `centre` is the host's scene centre, the frame
    /// resolver's fallback with no lead actor. Returns the field-FX
    /// projection the frame resolved to - `Some` in game mode 3 whenever the
    /// frame has a field view, whether or not the script gate let the step
    /// run - for the page's depth-affine readback.
    pub fn step_field_fog(
        &mut self,
        centre: [f32; 2],
    ) -> Option<legaia_engine_field::fog_particles::FogView> {
        let world = &mut self.host.world;
        if !legaia_engine_core::world::World::fog_mode(world.mode) {
            world.fog.pending_dt = 0;
            return None;
        }
        let shot = fog_shot(world, &self.camera, centre);
        let frame = legaia_engine_world_views::camera_view::resolve_field_camera(
            world,
            &self.camera,
            shot,
            centre,
        );
        let Some(view) = frame.field_view() else {
            world.fog.pending_dt = 0;
            return None;
        };
        let fx = world.field_fx_view(&view);
        // A closed gate walks nothing and still spends the pass's step: left
        // banked, the first walk after the script raises the gate aged the
        // sheets that pass had just seated by every pass since the last one.
        let _ = world.fog_render_step(&view);
        Some(fx)
    }

    /// Capture alignment for the retail comparison's frame, never a game
    /// path: install a retail state's live fog records over the pool
    /// (`FogPool::install_snapshot`) and re-run the frame's render step over
    /// them with the `dt` the tick's step used (`World::restep_fog_render`),
    /// so the frame draws retail's sheets aged and drifted by its own step.
    /// The tick has already stepped the engine's own records; the snapshot
    /// replaces them, so the frame's quads are the installed pool's alone.
    /// Same camera and guards as [`Self::step_field_fog`].
    pub fn seat_field_fog(
        &mut self,
        particles: &[legaia_engine_field::fog_particles::FogParticle],
        centre: [f32; 2],
    ) {
        let world = &mut self.host.world;
        world.fog.install_snapshot(particles);
        if !legaia_engine_core::world::World::fog_mode(world.mode) || !world.fog.gate {
            return;
        }
        let shot = fog_shot(world, &self.camera, centre);
        let frame = legaia_engine_world_views::camera_view::resolve_field_camera(
            world,
            &self.camera,
            shot,
            centre,
        );
        if let Some(view) = frame.field_view() {
            let _ = world.restep_fog_render(&view);
        }
    }

    /// The scripted field VRAM effects the play hosts drain once per sim tick
    /// (`World::step_field_vram_effects`: the native window's
    /// `apply_world_clut_fx`, the page's `step_field_vram_fx`), for a
    /// headless driver, against the scene's own VRAM image.
    ///
    /// Like [`Self::fog_render_tick`] the step is not presentation-only. A
    /// cross-context CLUT-cell fade (`CC <id> 61 ..` with a frame count) is a
    /// halt-acquire op: it raises the issuing context's halt bit and the
    /// fade's last row clears it, so a driver that never steps the fades
    /// leaves that context halted for the whole run. Returns whether a VRAM
    /// word changed.
    pub fn field_vram_tick(&mut self) -> bool {
        let host = &mut self.host;
        let Some(res) = host.resources.as_mut() else {
            return false;
        };
        host.world.step_field_vram_effects(&mut res.vram, false)
    }

    /// Start a **global-pool** `music_01` track (`bgm_id >= 2000`) through the
    /// BGM director: resolve the bank entry, upload its own VAB, and play its
    /// SEQ. This is how a minigame (or any caller with a disc-pinned track id)
    /// starts music that doesn't live in the current scene's sound bank -
    /// the dance overlay's chart loops, the Baka Fighter overture, the Muscle
    /// Dome battle theme. Returns `false` when audio is off, the id isn't a
    /// bank slot, or the entry doesn't decode. The slot machine + fishing
    /// deliberately don't call this: retail inherits the host scene's BGM.
    pub fn start_global_bgm(&mut self, bgm_id: u16) -> bool {
        // A scene-local id loads retail's fallback track, as the op-0x35
        // route does, so a card load whose save carries one restores a track
        // rather than silence.
        let bank_id = legaia_engine_scene_host::scene_host::bgm_bank_id(bgm_id);
        let Ok(Some(entry)) = self.host.music_bank_entry_bytes(bank_id) else {
            return false;
        };
        let Some(bgm) = self.bgm.as_mut() else {
            return false;
        };
        bgm.start_owned_vab(bgm_id, &entry);
        true
    }

    /// Restart the field scene's BGM after a minigame that took over the
    /// director with its own global track (dance / Baka Fighter / Muscle
    /// Dome). Re-plays whatever op-`0x35` track the scene had running
    /// ([`legaia_engine_core::world::AudioState::current_bgm`](legaia_engine_core::world::AudioState::current_bgm)),
    /// re-uploading its VAB. No-op when the scene had no track or it isn't a
    /// global-pool id. The slot machine + fishing don't need this: they never
    /// replaced the director's bank.
    pub fn restore_field_bgm(&mut self) -> bool {
        match self.host.world.audio.current_bgm {
            Some(id) => self.start_global_bgm(id),
            None => false,
        }
    }

    /// Bring the scene's track up on an audio output attached after the
    /// session's scene was entered: [`Self::restore_field_bgm`], unless an
    /// op-`0x35` event is still queued ([`World::bgm_event_queued`]), whose
    /// routing on the next tick plays the script's own sequence. A host that
    /// opens its output with the session never needs this; the browser page
    /// opens one on a user gesture, and the gesture that picks a scene lands
    /// after the entry and before its first tick, where a start here would
    /// sound ahead of the script's own stop and starts (Mt. Rikuroa's
    /// summit read `start, stop, start, start` on the page where the window
    /// reads `stop, start, start`). Returns whether a track started.
    ///
    /// [`World::bgm_event_queued`]: legaia_engine_core::world::World::bgm_event_queued
    pub fn start_field_bgm_on_attach(&mut self) -> bool {
        if self.host.world.bgm_event_queued() {
            return false;
        }
        self.restore_field_bgm()
    }

    /// One per-frame step: tick the world, route field-VM camera + BGM
    /// events, advance the camera follow, return the [`SceneTickEvent`] for
    /// engines that want to react to scene transitions.
    /// Hand this tick's SFX ring producer calls (field-VM op `0x36` sub
    /// `0`/`4`, the ambient motion VM's op `0x09`) to the director's retail
    /// ring, and keep the director's field-side SFX sources - the scene's
    /// runtime descriptor rows and the side-band bank - in step with the
    /// world. The director's own per-frame [`AudioDirector::tick_sfx_frame`]
    /// then plays whatever came due. With no audio the calls are dropped, as
    /// every other cue is.
    fn route_field_sfx(&mut self) {
        // The field's CD-XA one-shots (op `0x36`'s XA arm, the scripted-scene
        // voice leg) - drained every tick so none outlives its frame.
        let field_xa = self.host.world.drain_field_xa_cues();
        // The scene's CD-XA prestage list, filled at scene load: the lines
        // the scene's ops will ask for, staged ahead of them. A director
        // whose host slices sectors asynchronously (the browser page) queues
        // each span; one that reads the disc on first use stages nothing
        // (`AudioDirector::prestage_xa_clip`).
        let prestage = self.host.world.drain_field_xa_prestage();
        let Some(bgm) = self.bgm.as_mut() else {
            // No audio: the producer queues are dropped, as every cue is.
            let w = &mut self.host.world;
            let _ = (
                w.take_sfx_ring_ops(),
                w.take_sfx_voice_stops(),
                w.take_sfx_voice_mutes(),
                w.take_sfx_voice_keys(),
            );
            return;
        };
        for xa in &prestage {
            bgm.prestage_xa_clip(xa.clip, xa.channel, xa.duration_sectors);
        }
        for xa in &field_xa {
            // Without a seek-ahead the drive travels to the file first.
            if self.host.world.field_xa_cue_seeks()
                && let Some(cycles) =
                    legaia_engine_battle_vm::battle_cd_drive::field_clip_start_cycles(xa.clip)
            {
                bgm.set_xa_start_cycles(cycles);
            }
            let fired = bgm
                .play_xa_clip(xa.clip, xa.channel, xa.duration_sectors)
                .is_some();
            log::debug!(
                "field XA clip slot {} ch {} dur {} -> {}",
                xa.clip,
                xa.channel,
                xa.duration_sectors,
                if fired { "playing" } else { "not staged" }
            );
        }
        bgm.route_world_sfx(&mut self.host.world, &self.host.index);
    }

    /// The session-side half of a scene swap under the host: the camera
    /// globals reset and the SFX queue dropped (no bank is staged).
    /// A door (`SceneTickEvent::SceneEntered`) and the post-FMV hand-off
    /// ([`Self::apply_pending_fmv_handoff`]) both swap the scene, and only the
    /// first used to reach this - so a movie that handed off into a new scene
    /// kept the trigger scene's camera shot and VAB bank.
    fn after_scene_swap(&mut self) {
        // The camera globals' reset (`FUN_80025C24`) is not here: a door's
        // runs inside `frame_step::camera_after_world_tick`, the tick order
        // both hosts share, and the post-FMV hand-off runs it itself.
        if let Some(bgm) = self.bgm.as_mut() {
            // New scene -> drop any SFX cues queued against the previous
            // one. No bank is staged: retail's field init loads no scene
            // bank (its only bank loads are slot 6 and the ending arm), and
            // the BGM slot changes only with the track, so a track carried
            // across the door keeps its samples.
            bgm.clear_sfx();
            // Nothing is flushed here. Op-`0x35` sub-op 9 - the op a cutscene
            // changes music with - is a *start* behind a load barrier, not a
            // queue for the next scene; it plays the moment
            // `route_bgm_events` hands it over. Deferring it to this point is
            // what left every Biron Monastery cutscene silent and then
            // started its score over the next scene.
        }
    }

    /// Run retail's post-FMV control transfer
    /// ([`SceneHost::apply_pending_fmv_handoff`]) and, when it entered a new
    /// scene, the same session-side swap a door runs. Every engine-shell host
    /// calls this rather than the bare host kernel; the render-side rebuild
    /// stays with the caller, keyed on [`FmvHandoffOutcome::Entered`].
    ///
    /// [`FmvHandoffOutcome::Entered`]: legaia_engine_scene_host::scene_host::FmvHandoffOutcome::Entered
    pub fn apply_pending_fmv_handoff(
        &mut self,
    ) -> Option<legaia_engine_scene_host::scene_host::FmvHandoffOutcome> {
        let outcome = self.host.apply_pending_fmv_handoff()?;
        if matches!(
            outcome,
            legaia_engine_scene_host::scene_host::FmvHandoffOutcome::Entered { .. }
        ) {
            // Field entry resets the camera globals (`FUN_80025C24`) and
            // kills any mover in flight, so the movie's trigger scene cannot
            // leak its shot into the next one - as on a door.
            self.camera.reset_globals_for_scene_entry();
            self.after_scene_swap();
        }
        Some(outcome)
    }

    /// The world-side half of the per-tick tail both play hosts run after the
    /// scene tick ([`legaia_engine_core::world::World::step_world_frame_tail`]
    /// plus [`legaia_engine_core::world::World::step_field_vram_effects`] over
    /// the scene's own VRAM image, as the browser page steps it). What the
    /// tail hands back for drawing is dropped - a headless session draws
    /// nothing - except the spawned move's sound cue, which goes to the
    /// director when one is attached, the way both hosts route it.
    /// Seat a pending summon creature with its clip set on a headless
    /// session ([`Self::run_world_frame_tail`]); the request stays for the
    /// unrendered seat when the archive or the creature will not load.
    fn seat_headless_summon_creature(&mut self) {
        let world = &self.host.world;
        if world.mode != legaia_engine_mode::mode::SceneMode::Battle {
            return;
        }
        let Some((spell_id, _)) = world.pending_summon_spawn() else {
            return;
        };
        let prev = world.casting.summon_actor_slot.map(usize::from);
        let Ok(archive) = self
            .host
            .index
            .entry_bytes(crate::battle_stage::MONSTER_ARCHIVE_PROT_INDEX)
        else {
            return;
        };
        if crate::battle_stage::seat_summon_creature(&mut self.host, spell_id, &archive, prev)
            .is_some()
        {
            let _ = self.host.world.take_pending_summon_spawn();
        }
    }

    fn run_world_frame_tail(&mut self) {
        // The summon spawn request's seat (both play hosts bind the creature
        // mesh and seat it; a directed module's walk arm reads the seat, so a
        // headless run seats it unrendered), the world tail and the VRAM
        // effects: one body with every other headless driver
        // (`SceneHost::step_headless_frame_tail`).
        //
        // The seat takes the creature's own clip set, as both play hosts'
        // seat does (`battle_stage::seat_summon_creature`, renderer-free):
        // retail's slot-7 body runs its keyframe pose every frame
        // (`FUN_80048A08` -> `FUN_8004998C`), and the burning-body emitter at
        // that decoder's tail spends `+0x21F` on objects of the pose. Seated
        // unrendered without a clip it had no pose, so a headless run
        // emitted none of `gimard_burning_attack`'s effect-`0x0B` puffs. The
        // unrendered seat stays the fallback when the archive will not read.
        self.seat_headless_summon_creature();
        let tail = self.host.step_headless_frame_tail();
        if let (Some(cue), Some(bgm)) = (tail.move_fx_cue, self.bgm.as_mut())
            && let legaia_engine_audio::CueDispatch::Ring { ring_value, .. } =
                legaia_engine_audio::classify_cue(u32::from(cue))
        {
            bgm.enqueue_sfx(ring_value, 0, 0, 0);
        }
    }

    /// One frame under the naming prompt: the edge drives the entry SM
    /// (`World::step_name_entry`), one display frame passes and the camera's
    /// half still runs, because retail's field frame keeps stepping the
    /// camera mover around the prompt actor - the opening's last glide lands
    /// under it. `false` when no prompt is open. The native window's
    /// per-tick arm calls this too.
    pub fn step_name_entry_frame(&mut self, edge: u16) -> bool {
        if !self.host.world.name_entry_active() {
            return false;
        }
        self.host.world.step_name_entry_pad(edge);
        self.pass_name_entry_frame();
        // The field's frame runs on around the prompt actor, and its head
        // (`FUN_80016B6C`) drains the cue ring the prompt pushes into.
        self.route_field_sfx();
        true
    }

    /// `steps` frames under the naming prompt with no edge of their own: a
    /// host whose input clock is the display frame (the browser page routes
    /// one edge per animation frame through `World::step_name_entry`) passes
    /// the sim steps that frame owes here. No-op when no prompt is open.
    ///
    /// Each step is one retail frame, which under the prompt is one vsync:
    /// the name-entry actor holds the frame-step floor at `1` while it is up
    /// (`FUN_801F03F0`, save `0x801F0468` / hold `0x801F0488`), and the
    /// field frame it runs inside steps the camera mover once. So the
    /// camera's half runs once **per step** - zero times on a redraw that
    /// owes no step, twice on one that owes two - which is also what
    /// [`Self::step_name_entry_frame`] runs per tick. A host that ran it
    /// once per display frame stepped the mover (and drew the shake stream)
    /// at its refresh rate.
    // REF: FUN_801F03F0, FUN_801DC0BC
    pub fn pass_name_entry_frames(&mut self, steps: u32) {
        if !self.host.world.name_entry_active() {
            return;
        }
        for _ in 0..steps {
            self.pass_name_entry_frame();
        }
    }

    /// One display frame under the prompt and the camera's half of it.
    fn pass_name_entry_frame(&mut self) {
        self.host.world.name_entry_display_frames(1);
        legaia_engine_field::frame_step::camera_after_world_tick(
            &mut self.camera,
            &mut self.host.world,
            false,
        );
    }

    pub fn tick(&mut self) -> Result<SceneTickEvent> {
        crate::host_trace::emit_tick_digest(self);
        // The hosts' per-tick queue duty, for a caller that does not perform
        // it: what the previous tick queued and nobody took is gone before
        // this one runs, as it is in both play hosts.
        if !self.host_drains_queues {
            std::mem::take(&mut self.queue_marks).drop_stale(&mut self.host.world);
        }
        // The naming prompt (field-VM op `0x49`, the opening's pc `0x02C6`) is
        // modal: the field is frozen under it and every pad edge drives the
        // entry SM. The edge is the one the caller's `set_pad` just made.
        // Before this arm only the two window hosts routed the prompt, so any
        // driver that ticks the session - every headless run - parked on it
        // forever. The native window still takes its own arm first (it also
        // skips its per-frame tail); both call the same kernel.
        if !std::mem::take(&mut self.pause_opened_by_claim) {
            self.step_pause_wipe();
        }
        let input = &self.host.world.input;
        let edge = input.pad() & !input.pad_prev();
        if self.step_name_entry_frame(edge) {
            return Ok(SceneTickEvent::Stepped);
        }
        // The mode table's outer level, once per frame, ahead of everything
        // else - retail's `main` (`FUN_80015E90`, `0x8001615C..0x8001620C`)
        // takes any pending mode-change edge before it dispatches the new
        // mode's handler. The edge is not bookkeeping: it swallows the pad
        // edges (`gp+0x538` / `gp+0x55C`) so the button that caused the
        // transition is not re-delivered to the mode it opened.
        let mode_frame = self.mode_seat.frame(&mut self.host.world);
        if let Some(edge) = mode_frame.edge {
            log::debug!(
                "mode {:?} -> {:?} ({})",
                edge.from,
                edge.to,
                self.mode_seat.mode_name()
            );
        }
        // Pause menu (retail CARD pair, game_mode 0x17). Drive the Start edge
        // through the shared predicate rather than a local mode test: retail's
        // accept is a leg of the locomotion controller `FUN_801D01B0`, so the
        // menu opens wherever that controller walks the player - towns,
        // fields *and* the three kingdom overworlds, which are ordinary
        // `game_mode 0x03` field-run scenes in retail even though the port
        // models them as `SceneMode::WorldMap`. Spelling `SceneMode::Field`
        // here is what previously made the Save row - legal only on those
        // overworlds - unreachable by pad anywhere in the port.
        //
        // Both play hosts opt out of this auto-path
        // (`set_host_owns_pause_menu`): they handle the Start edge in
        // `claim_tick` and skip `tick` while the menu owns the frame. A host
        // that left it on would open the menu twice over - here the edge is
        // the world's, which no menu tick advances, so a Start held across
        // the close reads as a new press. Headless drivers keep it.
        //
        // REF: FUN_801D01B0 (`0x801D0250`, the menu-open accept)
        // A script's op-`0x49` save point / ready check is a menu-button press
        // of its own (`World::scripted_menu_open_pending`): it opens the menu
        // with no Start edge and past the engagement gate the Start path
        // keeps, exactly once per arm.
        let menu_opened_this_tick = !self.host_owns_pause_menu
            && matches!(
                self.press_field_menu({
                    let pad = &self.host.world.input;
                    pad.pad() & !pad.pad_prev() & self.menu_buttons != 0
                        && !self.pause_session_holds_player()
                }),
                PauseMenuPress::Opened { .. }
            );
        if !self.host_owns_pause_menu && !menu_opened_this_tick && self.field_menu.is_some() {
            let close = self.tick_field_menu();
            if close {
                self.close_field_menu();
            }
        }
        // The camera's half before the world tick (shared with the browser
        // page, `frame_step::camera_before_world_tick`): snap a free-roam
        // camera back to the follow default - a cutscene's op-0x45 events
        // leave it Cinematic at the shot's yaw, and the stale yaw would rotate
        // the d-pad remap ~180deg off the on-screen camera - then publish the
        // compass azimuth (scripted yaw + the user's drag-orbit + the host
        // framing bias) the field controller reads THIS tick.
        legaia_engine_field::frame_step::camera_before_world_tick(
            &mut self.camera,
            &mut self.host.world,
            self.camera_azimuth_override.take(),
        );
        let event = self.host.tick()?;
        self.finish_pause_spawn();
        self.finish_pause_pass();
        if let Some(bgm) = self.bgm.as_mut() {
            // SceneHost::route_bgm_events drains the world's pending BGM
            // events and dispatches into the director.
            let _ = self.host.route_bgm_events(bgm)?;
        }
        // The score's note-ons of the vblank that closes this tick, counted
        // off the world's own score record, so the frame-cost model prices
        // the next frame the same on every host and with or without audio
        // (`ScoreShadow`, `World::note_score_vsync`).
        if self.host.world.toggles.field_cost_score_notes {
            let n = self.score_shadow.step(&self.host);
            self.host.world.note_score_vsync(n);
            self.host
                .world
                .note_score_voices(self.score_shadow.voices());
            let events = self.score_shadow.last_events();
            self.host.world.note_score_vsync_events(events);
            // The same calc and the three behind it for the battle frame's
            // blanks (`World::note_score_blank_cycles`).
            match self.score_blank_seat_cycles() {
                Some(Some(c)) => self.host.world.note_score_blank_cycles(c),
                // A seat outside its span hands nothing over.
                Some(None) => {}
                None => self
                    .host
                    .world
                    .note_score_blank_cycles(self.score_shadow.blank_cycles()),
            }
        }
        // The camera's half after it: route this tick's op-0x45 events,
        // advance the globals, and reset them on a scene entry
        // (`frame_step::camera_after_world_tick`).
        let scene_entered = matches!(event, SceneTickEvent::SceneEntered { .. });
        legaia_engine_field::frame_step::camera_after_world_tick(
            &mut self.camera,
            &mut self.host.world,
            scene_entered,
        );
        if scene_entered {
            self.after_scene_swap();
        }
        self.route_field_sfx();
        if !self.host_drains_queues {
            // The world-side half of the hosts' frame tail - effect
            // scene-graphs, move-FX / effect-script spawns, ANIMATE cues and
            // the scripted VRAM effects - which the play window runs itself.
            self.run_world_frame_tail();
        }
        // Reconcile the word with wherever the scene sessions left the world.
        // The seat owns the word; the sessions own the scene, and this is the
        // one join between them (see `ModeSeat`'s "what owns what").
        self.mode_seat.adopt_world_mode(&self.host.world);
        if !self.host_drains_queues {
            // What this tick queued stays readable until the next one starts.
            self.queue_marks = HostQueueMarks::record(&self.host.world);
        }
        self.frames += 1;
        Ok(event)
    }
}

/// The scripted shot the fog walk projects through this frame, or `None` while
/// the follow camera has it.
///
/// REF: FUN_8003F348
fn fog_shot(
    world: &legaia_engine_core::world::World,
    camera: &legaia_engine_field::camera::Camera,
    centre: [f32; 2],
) -> Option<legaia_engine_camera::psx_camera::FieldCameraView> {
    use legaia_engine_world_views::camera_view::{cutscene_owns_camera, cutscene_view};
    cutscene_owns_camera(world).then(|| {
        legaia_engine_field::frame_step::scripted_view(camera, cutscene_view(world, centre))
    })
}

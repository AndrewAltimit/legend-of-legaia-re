//! `Camera` per-frame step: the stream tick, the globals tick and the camera script step.

use super::*;

impl Camera {
    /// [`Self::tick`] on the world's `rand()` stream: the follow ease's shake
    /// pair draws from `World::rng_state` in tick order, as retail's
    /// `FUN_801DB510` draws from the one BIOS seed. The shared
    /// `crate::frame_step::camera_after_world_tick` runs this one.
    pub fn tick_on_stream<W: CameraWorld + ?Sized>(&mut self, world: &mut W) {
        self.release_unheld_shot(world);
        self.zone.player_shake_draws = world.take_player_shake_draws();
        self.zone.mover_shake_draws = world.take_mover_shake_draws();
        self.zone.shake_seed = world.rng_state();
        self.tick(world);
        world.set_rng_state(self.zone.shake_seed);
        self.zone.player_shake_draws = None;
        self.zone.mover_shake_draws = None;
        world.set_camera_mover_live(self.mover.is_some());
        world.set_camera_mover_axes(self.mover.as_ref().map(|m| m.moving_axes()));
    }

    /// Hand a staged shot nobody holds back to the follow ease.
    ///
    /// Retail has no latch for a staged shot. The follow ease `FUN_801DB510`
    /// sits at the head of the player's handler (`jal 0x801DB510` at
    /// `0x801D22B8`) and tests only the camera switch `0x8007B606`, the
    /// freeze bit `0x1F800394 & 0x400` and whether the player moved
    /// (`0x801DB550..0x801DB5A4`); it never asks what the staging block
    /// holds. So a shot a record stages and never releases (no APPLY, no
    /// `[4C 39]` / `[4C 3E]`, no scene change) stands while the record holds
    /// the player, and once it lets go the first pass the player walks
    /// composes and eases from the shot to the follow pose.
    ///
    /// The port's `script_owns_focus` latch stood for "a record holds the
    /// shot" and outlived the record: the follow camera stayed frozen on the
    /// shot for the rest of the scene while the player walked out of frame.
    /// A talk does this (`koin4` P1[1] glides to a shot, prints its line and
    /// ends with `21`), and so do door records (`balden` P0[7] / P0[14] snap
    /// the arrival shot after a fade and loop back without an APPLY). With
    /// no glide in flight, no timeline and the player free, the latch goes
    /// here. No snap is armed, unlike the port's hand-back backstop: retail
    /// keeps the shot until the player moves and then eases. The world's
    /// mirror of the staged slots goes too, as APPLY drops it, so a later
    /// camera-less record of the scene does not read the stale shot back as
    /// its own framing.
    ///
    /// REF: FUN_801DB510, FUN_801D2298
    fn release_unheld_shot<W: CameraWorld + ?Sized>(&mut self, world: &mut W) {
        if !self.script_owns_focus
            || self.mover.is_some()
            || world.scene_mode() == legaia_engine_mode::mode::SceneMode::Menu
            || world.cutscene_timeline_active()
            || world.field_held_for_battle()
            || world.field_player_movement_locked()
            || !zone_camera_scene(world)
        {
            return;
        }
        self.script_owns_focus = false;
        // The ease reads the globals the shot left, so no hand-back snap
        // and, for a mode-5 block, the shot's focus is where its focus ease
        // starts from.
        self.zone.prev_scripted = false;
        self.zone.ease_moved = false;
        self.zone.prev_player = world
            .active_actor_pos(self.follow_slot as usize)
            .map(|(x, y, z)| [x, y, z]);
        self.zone.focus_held = Some([self.globals.0[6], self.globals.0[8]]);
        self.knob_waits = true;
        world.drop_staged_camera_shot();
    }

    /// Per-frame tick. Reads the world to update `eye` / `look_at` based on
    /// `mode`. Pure function over the world - engines call after
    /// [`World::tick`] each frame.
    ///
    /// [`World::tick`]: legaia_engine_core::world::World::tick
    pub fn tick<W: CameraWorld + ?Sized>(&mut self, world: &W) {
        let frames = world
            .display_frames()
            .saturating_sub(self.last_display_frame)
            .min(u64::from(KNOB_EASE_FRAMES)) as u32;
        self.tick_globals(world);
        self.settle_knobs(world, frames);
        self.last_globals = self.globals;
        self.glided = [0; AXIS_COUNT];
        match self.mode {
            CameraMode::Follow => {
                if let Some((ax, ay, az)) = world.active_actor_pos(self.follow_slot as usize) {
                    let tx = ax as f32;
                    let ty = ay as f32;
                    let tz = az as f32;
                    self.look_at = [tx, ty + self.follow_height, tz];
                    // Effective yaw = scripted yaw + the user's manual orbit
                    // (compass sense: forward = (sin, cos)). Distance preset
                    // scales the eye-back distance only. Defaults (orbit 0,
                    // Retail) keep this arithmetic bit-identical to the
                    // historical `yaw`/`follow_distance` form.
                    let yaw = self.yaw + self.manual_orbit;
                    let dist = self.follow_distance * self.distance.scale() * self.manual_zoom;
                    self.eye = [
                        tx - dist * yaw.sin(),
                        ty + self.follow_height,
                        tz - dist * yaw.cos(),
                    ];
                }
            }
            CameraMode::Static | CameraMode::Cinematic => {
                // No per-frame motion - keep eye/look_at at whatever the last
                // event configured.
            }
        }
    }

    /// The live mover's step of a frame whose list-`2` context is about to
    /// write the camera: the walk reached the mover, on list `0`, first.
    ///
    // REF: FUN_801DC0BC, FUN_8002519C, FUN_801DD310
    pub(super) fn walk_mover_ahead_of_op<W: CameraWorld + ?Sized>(&mut self, world: &W) {
        let dt = world
            .credited_frames()
            .saturating_sub(self.last_field_frame) as i32;
        if self.mover.is_some() && dt > 0 && !self.mover_walked {
            self.walk_mover(world, dt);
            self.mover_walked = true;
        }
    }

    /// One frame of the actor walk's camera half: the player's held shake,
    /// then the in-flight mover's step of `dt` credited frames. Answers
    /// whether a mover was live.
    fn walk_mover<W: CameraWorld + ?Sized>(&mut self, world: &W, dt: i32) -> bool {
        let frame_open = dt > 0;
        // The spawn frame's ease ran ahead of the record's camera beat
        // ([`Self::ease_ahead_of_spawn_slice`]) and took the tick's shake
        // step with it.
        let spawn_eased = std::mem::take(&mut self.zone.spawn_eased);
        if frame_open && !spawn_eased {
            self.zone.h_before_ease = None;
        }
        if frame_open
            && !spawn_eased
            && self.mover.is_some()
            && world.scene_mode() != legaia_engine_mode::mode::SceneMode::Menu
            && zone_camera_scene(world)
        {
            self.held_shake(world);
        }
        if let Some(mv) = self.mover.as_mut() {
            // A mover the walk had already passed when it was linked steps
            // from the next frame (`FUN_8002519C` reads the next pointer
            // before each tick, `0x800251D8`).
            let dt = if std::mem::take(&mut self.mover_first_step_waits) {
                0
            } else {
                dt
            };
            let arrived = mv.tick(dt);
            let from = self.globals.0;
            if dt > 0 {
                self.zone.h_before_ease = None;
            }
            // A mover the walk did not reach this vsync stores nothing.
            if dt > 0 {
                match self.zone.mover_shake_draws.take() {
                    Some(draws) => mv.store_frame_drawn(
                        &mut self.globals.0,
                        &mut self.zone.shake_offset,
                        u32::from(world.camera_shake_amplitude()),
                        draws,
                    ),
                    None => mv.store_frame(
                        &mut self.globals.0,
                        &mut self.zone.shake_offset,
                        u32::from(world.camera_shake_amplitude()),
                        &mut self.zone.shake_seed,
                    ),
                }
            }
            for (g, (now, from)) in self.glided.iter_mut().zip(self.globals.0.iter().zip(from)) {
                *g += now - from;
            }
            if arrived {
                self.mover = None;
            }
            true
        } else {
            false
        }
    }

    /// Advance the retail camera globals one frame: run any in-flight mover
    /// glide, then let the follow camera write the focus it owns.
    ///
    /// The mover is clocked in **display frames**, not sim ticks - retail
    /// credits `DAT_1F800393` (the adaptive frame-skip factor) per logic tick,
    /// which banks exactly one unit per display frame, making every authored
    /// `apply` a duration in 60 Hz frames - while each frame lasts its step.
    /// A frame that runs past its step still credits only the step, so the
    /// mover diffs the credited count (`FrameClock::credited_frames`), which
    /// stands still on a long frame's vsyncs past its step.
    ///
    /// In [`CameraMode::Follow`] with no glide in flight, the follow camera
    /// owns the focus globals: `FUN_801DBE9C` stores the **negated** anchor
    /// position (`_DAT_80089118 = -(anchor+0x14)`,
    /// `_DAT_80089120 = -(anchor+0x18)`). Writing it here is what makes a
    /// free-roam field frame comparable against a retail capture, which
    /// samples those same globals whether a cutscene is running or not.
    ///
    /// PORT: FUN_801DC0BC
    /// REF: FUN_801DBE9C
    fn tick_globals<W: CameraWorld + ?Sized>(&mut self, world: &W) {
        let now = world.credited_frames();
        let dt = now.saturating_sub(self.last_field_frame) as i32;
        self.last_field_frame = now;
        // The follow ease banks vsyncs toward its passes; the mover's clock
        // above lands a whole step on the vsync that opens a game frame.
        let vsyncs = world.display_frames();
        let ease_dt = vsyncs.saturating_sub(self.last_display_frame) as i32;
        self.last_display_frame = vsyncs;

        // The player tick runs ahead of a glide's mover in the actor walk
        // (the mover links at the tail when its beat stages it), so its
        // held-camera shake step lands first and the mover's tail rolls the
        // pair the frame shows ([`Self::held_shake_under_script`]).
        // Both shake steps are a game frame's, so they run on the vsync that
        // opens one (the credited step lands there) and draw nothing on the
        // vsyncs the frame spans: `jouind` `P2[4]`'s retail film draws four
        // values a frame under its glide (the player's pair, then the
        // mover's) and two once it lands.
        let frame_open = dt > 0;
        // A talk's camera op this frame ran behind the mover, which has
        // taken the frame's step already.
        let gliding = if std::mem::take(&mut self.mover_walked) {
            self.mover_first_step_waits = false;
            self.mover.is_some()
        } else {
            self.walk_mover(world, dt)
        };

        // The pause menu freezes the field under it: retail swaps the field
        // overlay out for the menu's (PROT 0899 over 0897), so nothing that
        // writes the focus - the follow ease `FUN_801DB510`, the edge clamp
        // `FUN_801DAA50`, the anchor store `FUN_801DBE9C` - runs until the
        // menu closes. The non-zone writeback below would otherwise pin the
        // focus on the raw player for the menu's whole length, dropping the
        // edge clamp: `suimon`'s water gate jumped about 770 units sideways
        // and showed the void past the map's edge through the open wipe.
        if world.scene_mode() == legaia_engine_mode::mode::SceneMode::Menu {
            return;
        }

        // The follow camera only owns the focus in free-roam. A cutscene's
        // staged focus must survive the gaps BETWEEN its beats, not just the
        // frames a glide happens to be in flight: retail's `opdeene` holds two
        // distinct focus values across the whole scene, so a writeback gated
        // only on `!gliding` re-pins the focus to the player on every settled
        // frame and turns those two values into ~1000.
        // A cutscene timeline holds the shot from the frame after the one
        // that spawned it ([`Self::walk_on_spawn_frame`]).
        let timeline = world.cutscene_timeline_holds_camera();
        let at_tick = world.player_pos_at_player_tick();
        let spawn_frame = self.walk_on_spawn_frame(world);
        self.zone.prev_timeline = world.cutscene_timeline_active();
        // The pass reads the player as the tick left him, also where a record
        // the scene's script spawned took him in a slice behind the tick:
        // each ending vignette's record (`edbylon` `P2[19]`) moves the player
        // to his mark on its first slice and leaves the arrival's focus alone.
        let taken_behind_tick =
            world.field_player_movement_locked() && !world.field_player_locked_at_walk_gate();
        self.zone.spawn_pass_player = at_tick.filter(|_| spawn_frame || taken_behind_tick);
        let scripted = gliding || self.script_owns_focus || (timeline && !spawn_frame);
        // A player arc whose release watcher runs the follow camera
        // (`FUN_801D5D60` calling `FUN_801DB510(player)` + `FUN_801DAA50`
        // every frame the arc flies) hands a cutscene's shot back to the
        // follow step for the arc's duration. A glide in flight keeps the
        // frame: it is the shot the script is actively moving.
        let arc_follow = !gliding && world.script_arc_follow_camera();
        // So does scratchpad bit `0x10000` (field-VM `2E 10`): the player
        // tick of an engaged player then pins the focus on him and runs the
        // ease whoever holds the engaged bit. A record raises it around a
        // walk it takes the player on (`conc2` `P2[13]`: `2E 10`, `C1 F8 00
        // 81`, `2F 10`), and the camera walks with him.
        // REF: FUN_801D1344 (`0x801D1704..0x801D1740`)
        let arc_follow = arc_follow
            || !gliding && zone_camera_scene(world) && world.camera_let_through_at_player_tick();
        let scripted = scripted && !arc_follow;
        // In a zone-camera scene the focus is the follow ease's to write, and
        // only on the legs that write it (see [`Self::zone_follow_tick`]): a
        // standing or movement-locked player leaves it where it was.
        let zone_scene = zone_camera_scene(world);
        if !scripted
            && !zone_scene
            && self.mode == CameraMode::Follow
            && let Some((ax, _, az)) = world.active_actor_pos(self.follow_slot as usize)
        {
            self.globals.0[6] = -ax;
            self.globals.0[8] = -az;
        }

        // The zone-driven follow camera: retail's per-scene / per-tile camera
        // parameters composed into the same ten globals, then eased. It runs
        // in any walkable scene with terrain loaded (the zone table and the
        // walk-region table are what it queries) and only while nothing
        // scripted owns the shot - the kingdom overworld included: retail's
        // overworld is an ordinary mode-`0x03` field-run scene, and on all
        // three resident overworld states the live pitch / yaw / eye trio /
        // `H` equal the follow composer's staging descriptor at `0x801F3580`
        // field for field (see [`zone_camera_scene`]).
        if zone_scene {
            // A scripted shot handing the camera back stands. Retail's
            // follow step `FUN_801DB510` asks nothing of the staging block:
            // it composes and eases only on a pass the player moved, so a
            // shot a record leaves up without a `[4C 39]` / `[4C 3E]` snap
            // (`FUN_801DB8EC`) or an APPLY holds until the player walks, as
            // a talk's does ([`Self::release_unheld_shot`]). `vozz`'s Genesis
            // Tree record glides to its last shot, waits on `4C CD` and ends
            // on `21`: retail's globals hold the shot for the rest of the
            // film where the port's old backstop snapped to the resident
            // block and the focus clamp, about 700 units off. The ease reads
            // the globals the shot left, and the settle test the spot the
            // player stands on now.
            // REF: FUN_801DB510, FUN_801DB8EC
            // The settle pair is the player's own pass copy, not a reading
            // the follow step keeps, so it is just as fresh when the
            // hand-back is an arc follow or the `0x10000` let-through:
            // `town01` `P2[4]` holds its shot from vsync `31`, raises the
            // bit and walks Vahn west from `91`, and retail's ease waits for
            // the floor to fall at `109`; a pair kept from before the shot
            // read his footing at `-104` and eased the walk's first pass.
            if self.zone.prev_scripted && !scripted && arc_follow {
                self.zone.prev_player = world
                    .active_actor_pos(self.follow_slot as usize)
                    .map(|(x, y, z)| [x, y, z]);
                self.zone.ease_moved = false;
            }
            if self.zone.prev_scripted && !scripted && !arc_follow {
                self.zone.focus_held = Some([self.globals.0[6], self.globals.0[8]]);
                self.zone.prev_player = world
                    .active_actor_pos(self.follow_slot as usize)
                    .map(|(x, y, z)| [x, y, z]);
                // A step still banked from before the shot is spent: retail
                // tests this pass's move alone, and a step kept over the
                // beat eased the last shot once as it was handed back.
                self.zone.ease_moved = false;
            }
            self.zone.prev_scripted = scripted;
            self.zone.script_view = scripted && self.mode == CameraMode::Follow;
            if !scripted && self.mode == CameraMode::Follow {
                self.zone_follow_tick(world, ease_dt);
            } else {
                // Retail's scene-entry pieces run under a scripted shot too:
                // the MAN load's block query, the queued zone arms (a warp
                // landing's query among them) and the arrival actor's tick.
                if self.zone.reload_pending {
                    self.load_scene_zone_block(world);
                }
                self.drain_zone_requests_under_script(world);
                // A record holds the shot the arrival snap left it.
                self.zone.arrival_frame_owed = false;
                self.zone.arrival_unclamped = false;
                self.tick_arrival_under_script(world, ease_dt);
                self.held_shake_under_script(world, gliding || !frame_open);
            }
            if scripted && gliding && self.mode == CameraMode::Follow {
                // A scripted glide in a free-roam scene drives these same
                // globals from the zone pose it was primed with; the follow
                // view keeps reading them rather than its fallback.
                self.zone.active = !self.zone.snap_pending && self.zone.arrival.is_none();
            }
            return;
        }

        self.zone.script_view = false;
        // A world without field terrain (unit worlds, the ramp oracles):
        // camera-register zone ramps (field-VM op `0x43` sub-3..6) own four
        // of these ten axes while the player stands in an authored zone. The
        // field-overlay camera composer reads all four straight into the same
        // camera descriptor these globals mirror - see
        // [`crate::register_ramp::RampSlot::camera_axis`] for the per-register
        // store sites. (In a terrain-bearing scene the same four registers
        // are folded into the parameter block instead, which is where retail
        // keeps them - see [`Self::zone_follow_tick`].)
        //
        // Gated on a register having actually been written: with no ramp in
        // the scene the file still holds `CAMERA_ZONE_DEFAULTS`, whose
        // `0x4000` eye-back is *not* the `16420` this camera resets to, so an
        // ungated feed would re-frame every ramp-free scene. A scripted glide
        // still wins - it is the shot the script staged.
        // REF: FUN_801DABA4 (the field-overlay camera composer)
        if !gliding && world.camera_registers().written() {
            for slot in crate::register_ramp::RampSlot::ALL {
                let axis = slot.camera_axis();
                let v = world.camera_registers().get(slot);
                // Retail's eye-back store is a halfword whose sign the
                // composer folds into the yaw (it picks which side of the
                // player the orbit sits on), so the depth axis takes the
                // magnitude; the port's follow camera has no side flip.
                self.globals.0[axis] = if axis == 5 { v.abs() } else { v };
            }
        }
    }
}

impl Camera {
    /// How far a frame **drawn** at `lead` has carried each camera global
    /// past the pose the game frame stored: the in-flight op-`0x45` glide's
    /// move to the pose its next game frame stores, scaled by how far into
    /// the frame the draw falls. Add it to [`Self::globals`]; all zeros
    /// with no glide in flight or a [`DrawLead::NONE`].
    ///
    /// Retail's mover `FUN_801DC0BC` steps once a game frame,
    /// `t = min(t + DAT_1F800393, d)`, so a glide moves a whole frame step
    /// at a time and stands still on the vsyncs between: at the field's
    /// step `2..4` an authored ease draws at 15..30 poses a second. The
    /// smooth camera (`WorldToggles::smooth_camera`) draws the vsyncs
    /// between on the line to the next stored pose, which the mover fixes
    /// in advance: its pose at `t + dt` is the pose it will store if no beat
    /// re-arms it (a beat that does re-arms from the stored pose, never from
    /// this one). The stored poses are retail's integers and the frames
    /// between land on fractions of a unit, so a slow pan whose angle moves
    /// a unit or two a frame does not stutter on the integer grid either.
    /// Nothing here writes the camera: the simulation, the `rand()` stream
    /// (the shake draws stay the mover tick's) and every reader of
    /// [`Self::globals`] keep the stored pose. Focus Y is left alone, as the
    /// mover leaves it ([`CameraMover::write_globals`]); angles move on the
    /// mover's own linear 12-bit line, which takes no short arc, so a glide
    /// across `0` / `4096` sweeps the way retail's does.
    ///
    /// A move the globals made in one step outside a glide (the follow
    /// ease, a re-staged shot) is drawn behind instead: `lead.lag` of it is
    /// taken back off the stored pose ([`Self::observe_present`]).
    pub fn led_delta(&self, lead: DrawLead) -> [f32; AXIS_COUNT] {
        let mut out = [0.0; AXIS_COUNT];
        let lag = lead.lag.clamp(0.0, 1.0);
        if lag > 0.0 {
            for (o, j) in out.iter_mut().zip(self.present.jump) {
                *o = -j * lag;
            }
        }
        if lag > 0.0 || lead.settle {
            for (o, v) in out.iter_mut().zip(self.present.over) {
                *o -= v;
            }
        }
        if lead.phase <= 0.0 || lead.dt <= 0 {
            return out;
        }
        let Some(mv) = self.mover.as_ref() else {
            return out;
        };
        let now = mv.values();
        let mut ahead = mv.clone();
        ahead.tick(lead.dt);
        let next = ahead.values();
        for (k, o) in out.iter_mut().enumerate() {
            if k != legaia_engine_camera::camera_mover::FOCUS_Y_AXIS {
                *o += (next[k] - now[k]) as f32 * lead.phase;
            }
        }
        out
    }

    /// Drive the cinematic motion script for one tick. Optional layer above
    /// [`Camera::tick`] - engines that want to pre-bake camera paths upload
    /// motion-VM bytecode and call this each frame.
    pub fn tick_script(&mut self, bytecode: &[u8]) -> StepResult {
        step(&mut self.motion_state, self.motion_target, bytecode)
    }
}

impl Camera {
    /// The player tick's shake step under a scripted shot: whichever camera
    /// leg it takes, `FUN_801D1344` ends on one `FUN_801D9D30` (the held leg
    /// at `0x801D184C`, or the same arithmetic as the follow ease's tail)
    /// before it builds the view (`FUN_800172C0` at `0x801D1854`). The
    /// previous jitter pair comes back out of eye X / Y every frame, so a
    /// shot snapped while the screen shook keeps the pair the last shaken
    /// frame drew taken out of it once the amplitude drops to zero. A glide
    /// frame took its step ahead of the mover (see [`Self::tick_globals`]),
    /// and a vsync that opens no game frame takes none (`skip`).
    ///
    /// REF: FUN_801D1344, FUN_801D9D30
    /// Whether this frame is the one a walk-on record spawned on, with the
    /// player tick's follow ease still to run ahead of the record's first
    /// slice. Retail spawns a walk-on record inside the player tick's settle
    /// (`FUN_801D1BA0` -> `FUN_801D1EC4`), ahead of the tick's follow ease
    /// (`0x801D1834`), which runs on the lock the tick read before its pad
    /// step: on the spawn frame a player free at that read still eases, so
    /// the focus pins onto the player where the tick left him (`korb3`
    /// `P2[2]`, the settle's conform; `garmel` `P2[0]`, whose record moves
    /// him from its first slice, after the pass: retail's focus holds the
    /// tick's `z` `8000`, the player `8016`). From the next frame the
    /// record's engaged bit closes the ease.
    ///
    /// The settle test reads the player as the tick left him against the
    /// pair copied at the top of the previous pass, so a move since that
    /// pass eases whoever made it. The tick's ease runs ahead of the
    /// record's first slice, so a snap arm that slice runs writes over it:
    /// `tunnelc` `P2[5]`'s tick leaves the player at `y` `-24` and eases
    /// there (eye Y `569`), then the record's `[4C 39]` stores the floor
    /// `-608` into `+0x16` (`0x801E10B8`) and snaps on it (eye Y `3671`, the
    /// frame that shows). The port routes that snap before the pass, so the
    /// pass stands down behind it.
    ///
    /// REF: FUN_801D1BA0, FUN_801D1EC4, FUN_801D1344, FUN_801DB510
    pub(super) fn walk_on_spawn_frame<W: CameraWorld + ?Sized>(&self, world: &W) -> bool {
        let at_tick = world.player_pos_at_player_tick();
        let moved_at_tick = at_tick.is_some_and(|p| Some(p) != self.zone.prev_player);
        world.cutscene_timeline_holds_camera()
            && !self.zone.prev_timeline
            && !world.field_player_locked_at_walk_gate()
            && moved_at_tick
            && !self.zone.script_snapped
    }

    /// The frame a step posted a touch on an object whose record opens on a
    /// camera beat. The object ticks behind the player in the same walk, so
    /// his ease ran first, as ahead of a walk-on record: `tower`'s rapid
    /// elevator (`P0[4]`) opens on the step that touches it, and its
    /// `45 07 .. 64 00` glide starts from focus Z `-9010`, the step's landing,
    /// not from the `-9008` of the pass before.
    fn touch_frame<W: CameraWorld + ?Sized>(&self, world: &W) -> bool {
        !world.cutscene_timeline_active()
            && world.field_player_movement_locked()
            && !world.field_player_locked_at_walk_gate()
            && !self.zone.script_snapped
            && world
                .player_pos_at_player_tick()
                .is_some_and(|p| Some(p) != self.zone.prev_player)
    }

    /// Run the spawn frame's follow ease ([`Self::walk_on_spawn_frame`]) as
    /// the record's first camera beat routes, so the beat stages from the
    /// pose the ease left: the player tick's pass runs ahead of the record's
    /// slice, and a glide the slice arms (`FUN_801DD310`) seeds its pairs
    /// from the live globals the ease just wrote. `town0e` `P2[6]`'s walk-on
    /// record opens on a `45` glide; retail's frame shows the focus on the
    /// player and the follow composer's angles (pitch `470`, yaw `0`), and
    /// the glide's first step leaves from there.
    ///
    /// The ease's shake step is the tick's, so it draws on the world's
    /// stream here, where the tick's draws lie.
    ///
    /// REF: FUN_801DB510, FUN_801DD310, FUN_801D1344
    pub(super) fn ease_ahead_of_spawn_slice<W: CameraWorld + ?Sized>(&mut self, world: &mut W) {
        if self.zone.spawn_eased
            || self.mover.is_some()
            || self.script_owns_focus
            || self.mode != CameraMode::Follow
            || world.scene_mode() == legaia_engine_mode::mode::SceneMode::Menu
            || !zone_camera_scene(world)
            || !(self.walk_on_spawn_frame(world) || self.touch_frame(world))
        {
            return;
        }
        let ease_dt = world
            .display_frames()
            .saturating_sub(self.last_display_frame) as i32;
        self.zone.spawn_pass_player = world.player_pos_at_player_tick();
        self.zone.player_shake_draws = world.take_player_shake_draws();
        self.zone.shake_seed = world.rng_state();
        self.zone_follow_tick(world, ease_dt);
        world.set_rng_state(self.zone.shake_seed);
        self.zone.player_shake_draws = None;
        self.zone.spawn_eased = true;
    }

    /// The spawn frame's follow arm for a player who stood still since the
    /// last pass. Retail's player tick runs `FUN_801DB510` + `FUN_801DAA50`
    /// at `0x801D1834` / `0x801D183C` whenever the player was free at the
    /// tick's lock read, and the walk-on record's first slice runs after the
    /// tick. An unmoved player gives the ease nothing to compose or pin, but
    /// the edge clamp still runs, against the window of the block the tick's
    /// per-frame re-query just loaded ([`Self::requery_zone_block`]), so the
    /// slice's own op `0x46` and its glide arm come after it: `noaru`
    /// `P2[29]`'s poke frame clamps focus `z` from `-12544` to `-10112` on
    /// the new tile's window `[-8, -11, 8, 33]`, ahead of the record's
    /// `46 24 F8 F5 08 30`, and its `80`-frame glide leaves from there.
    ///
    /// A moved player's pass is [`Self::ease_ahead_of_spawn_slice`].
    ///
    /// REF: FUN_801D1344, FUN_801DB510, FUN_801DAA50
    pub(super) fn clamp_ahead_of_spawn_slice<W: CameraWorld + ?Sized>(&mut self, world: &W) {
        if self.mover.is_some()
            || self.script_owns_focus
            || self.mode != CameraMode::Follow
            || !self.zone.active
            || !self.zone.follow_enabled
            || world.story_flags() & CAMERA_HOLD_FLAG != 0
            || world.scene_mode() == legaia_engine_mode::mode::SceneMode::Menu
            || !zone_camera_scene(world)
            || !world.cutscene_timeline_holds_camera()
            || self.zone.prev_timeline
            || self.zone.arrival_unclamped
            || world.field_player_locked_at_walk_gate()
        {
            return;
        }
        let Some(at_tick) = world.player_pos_at_player_tick() else {
            return;
        };
        if Some(at_tick) != self.zone.prev_player {
            return;
        }
        let clamped = crate::camera_zone::clamp_focus(
            [self.globals.0[6], self.globals.0[8]],
            self.zone.config.mode_nibble(),
            self.zone.attrs.kind != 0,
            self.zone.attrs.box_bytes,
            self.zone.view_window,
            world.scene_save_allowed(),
            world.script_focus_override_at_player_tick(),
        );
        self.globals.0[6] = clamped[0];
        self.globals.0[8] = clamped[1];
    }

    /// The projection distance the GTE draws this frame with.
    ///
    /// The main loop loads `H` from `_DAT_8007B6F4` ahead of the mode handler
    /// (`0x80016170..0x80016174`), and so do the camera's snap
    /// (`0x801DB998`), a script's commit (`0x801DE170`) and a glide's tick
    /// (`0x801DD230`). The follow ease `FUN_801DB510` moves the word and
    /// loads nothing, so a pass it eased `H` on is drawn with the angles it
    /// eased to and the `H` of the pass before.
    ///
    /// REF: FUN_80015E90, FUN_8003D254, FUN_801DB510
    pub fn gte_h(&self) -> i32 {
        self.zone.h_before_ease.unwrap_or(self.globals.h())
    }

    fn held_shake_under_script<W: CameraWorld + ?Sized>(&mut self, world: &W, skip: bool) {
        if !skip {
            self.held_shake(world);
        }
    }

    /// Stand a scripted shot on a capture's eye X / Y and screen-shake
    /// jitter pair. A shot snapped while the screen shook keeps the pair
    /// live at the snap taken out of it ([`Self::held_shake`]), which is
    /// `rand()` history a replay does not draw again. Only a shot with no
    /// glide in flight, and only a difference shake history can leave (two
    /// pairs of a shake up to amplitude `3`, 64 units a side on X and 32 on
    /// Y); anything wider is the shot's own and stays the engine's.
    /// Returns whether it seated.
    pub fn seat_shake(&mut self, eye: [i32; 2], pair: [i32; 2]) -> bool {
        let scripted = self.script_owns_focus || self.zone.script_view;
        let dx = (eye[0] - self.globals.0[3]).abs();
        let dy = (eye[1] - self.globals.0[4]).abs();
        if self.mover.is_some() || !scripted || dx > 64 || dy > 32 {
            return false;
        }
        self.globals.0[3] = eye[0];
        self.globals.0[4] = eye[1];
        self.zone.shake_offset = pair;
        true
    }

    /// One `FUN_801D9D30` on eye X / Y, on a frame the player tick runs.
    fn held_shake<W: CameraWorld + ?Sized>(&mut self, world: &W) {
        if world.player_world_pos().is_none() {
            return;
        }
        let mut eye = [self.globals.0[3], self.globals.0[4]];
        self.zone.player_shake_step(
            &mut eye,
            u32::from(world.camera_shake_amplitude_at_player_tick()),
        );
        self.globals.0[3] = eye[0];
        self.globals.0[4] = eye[1];
    }
}

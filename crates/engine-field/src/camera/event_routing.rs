//! `Camera::route_camera_events`: draining the field event queue into camera state.

use super::*;

impl Camera {
    /// Eye X / Y as a record reads them this frame: the player tick has
    /// already taken its shake step (`FUN_801D9D30`, ahead of every record
    /// slice), which the port's camera takes after routing the frame's
    /// script events. A glide arms from the live globals (`FUN_801DD310`
    /// copies them into its pair block), so it starts from the eye with
    /// the last pair taken out and this frame's put in: `jouind` `P2[4]`'s
    /// glide at vsync `1110` runs `(-9, -2)` off retail's first pose armed
    /// from the eye before the step. An axis a snap wrote earlier in the
    /// frame holds the snap's value (`deroa` `P2[9]` at vsync `1416` snaps,
    /// then glides the focus), and nothing changes where the pair the tick
    /// will draw is not known yet.
    ///
    /// REF: FUN_801D1344, FUN_801DD310
    fn eye_after_player_shake<W: CameraWorld + ?Sized>(&self, world: &W) -> [i32; 2] {
        let mut eye = [self.globals.0[3], self.globals.0[4]];
        // No player, no tick: [`Self::held_shake`] stands down the same way.
        if world.player_world_pos().is_none() {
            return eye;
        }
        let amplitude = u32::from(world.camera_shake_amplitude_at_player_tick());
        let draws = match world.peek_player_shake_draws() {
            Some(draws) => draws,
            None if amplitude == 0 => [0, 0],
            None => return eye,
        };
        let snapped = eye;
        let mut offset = self.zone.shake_offset;
        legaia_engine_camera::battle_camera::apply_shake_drawn(
            &mut eye,
            &mut offset,
            amplitude,
            draws,
        );
        // An axis a snap earlier in the frame wrote holds the snap's value.
        for axis in 0..2 {
            if self.zone.script_eye_written[axis] {
                eye[axis] = snapped[axis];
            }
        }
        eye
    }

    /// REF: FUN_801DE084
    pub fn route_camera_events<W: CameraWorld + ?Sized>(&mut self, world: &mut W) -> usize {
        // The camera-zone arms of op `0x4C` (nibble-3 sub-8/9/D/E and
        // nibble-C sub-4) queue on the world because the field VM's host is
        // `World` while these globals live here. Both hosts call this right
        // before `tick`, so this is the one drain point.
        let reqs = world.take_camera_zone_requests();
        let mut at = world.take_camera_zone_request_players();
        if at.len() != reqs.len() {
            at = vec![None; reqs.len()];
        }
        // Keep the two in step whatever drained the queue before.
        self.zone.pending_at.resize(self.zone.pending.len(), None);
        self.zone.pending.extend(reqs);
        self.zone.pending_at.extend(at);
        self.zone.script_snapped = false;
        self.zone.script_eye_written = [false; 2];
        self.zone.script_focus_written = [false; 2];
        self.zone.block_at_player_tick = None;
        // The player tick's per-frame zone re-query leads the frame, so its
        // block (and visible-tile window) lands before the frame's script
        // events: a record's Configure, op `0x46` or LOAD overwrites it, as
        // retail's do.
        if let Some((tx, tz)) = world.camera_zone_requery_tile()
            && zone_camera_scene(world)
        {
            self.requery_zone_block(world, tx, tz);
        }
        // The spawn frame's follow arm clamps ahead of the record's slice.
        self.clamp_ahead_of_spawn_slice(world);
        let mut applied = 0usize;
        let mut leftover = Vec::new();
        // Zone arms this frame's events passed with no script holding the shot.
        let mut unheld_arms = 0usize;
        for ev in world.drain_field_events() {
            match ev {
                FieldEvent::CameraConfigure {
                    params,
                    apply_trigger,
                    mode,
                } => {
                    // Op-0x45 slot layout, pinned from the Camera Configure
                    // apply handler `FUN_801DE084` (writes the camera globals)
                    // + the view build `FUN_800172C0` (Euler kernel
                    // FUN_80026988). The 10 slots are three Euler
                    // angles, an offset trio, a focus trio, and H:
                    //   0 = pitch  (`_DAT_8007B790`, RotX)   1 = yaw (RotY)
                    //   2 = roll   (`_DAT_8007B794`, RotZ)   3,4,5 = offset
                    //   6,7,8 = focus (negated translation)  9 = GTE H
                    // Angles are 12-bit (4096 = 360 deg). See
                    // docs/subsystems/cutscene.md.
                    let ang = |v: u16| (v as i16) as f32 * std::f32::consts::TAU / 4096.0;
                    let slot = |s: u8| params.iter().find(|p| p.slot == s).map(|p| p.value);
                    if let Some(v) = slot(0) {
                        self.pitch = ang(v);
                    }
                    if let Some(v) = slot(1) {
                        self.yaw = ang(v);
                    }
                    // Slot 2 = roll (`_DAT_8007B794`, the `RotMatrixZ` angle).
                    // Retail authors it: see [`Self::roll`] for the executing
                    // census that found the eight scenes staging one.
                    if let Some(v) = slot(2) {
                        self.roll = ang(v);
                    }
                    // Focus slots 6/7/8 re-target the cinematic look-at, each
                    // applied INDEPENDENTLY on its own presence - the retail
                    // apply handler `FUN_801DE084` writes each camera focus
                    // global only when its slot bit is set, leaving the others
                    // at their prior value. A beat that supplies only focus X/Z
                    // (opdeene's opening beats omit slot 7 entirely) must still
                    // pan the look-at horizontally rather than freeze it; the
                    // all-or-nothing gate used before never retargeted such
                    // beats, pinning the shot on one angle. The focus globals
                    // are the negated GTE translation, so X/Z are negated back
                    // to a world point (matching the shell's `cutscene_view`).
                    if let Some(fx) = slot(6) {
                        self.look_at[0] = -((fx as i16) as f32);
                    }
                    if let Some(fy) = slot(7) {
                        self.look_at[1] = (fy as i16) as f32;
                    }
                    if let Some(fz) = slot(8) {
                        self.look_at[2] = -((fz as i16) as f32);
                    }
                    // The ten retail globals. Every masked slot writes its
                    // axis; an absent slot holds its prior value, which is
                    // what `FUN_801DE084` does by writing only the slots the
                    // mask selects. `apply_trigger` then chooses between the
                    // two commit behaviours:
                    //
                    // - `apply == 0` - SNAP. Write straight through and mark
                    //   every live mover dead, cancelling a glide in flight.
                    // - `apply != 0` - GLIDE. Hand the one mover actor ten
                    //   `(start, end)` pairs, `start` from the LIVE globals,
                    //   and let it interpolate over `apply` display frames
                    //   with `mode` as the shared ease curve.
                    //
                    // This is the half the camera was missing entirely: the
                    // eye-space translation trio (slots 3/4/5) had no engine
                    // representation at all, so every scripted shot rendered
                    // and traced from the follow orbit's fixed height.
                    // The spawn frame's ease is the player tick's, ahead
                    // of the record's first beat.
                    self.ease_ahead_of_spawn_slice(world);
                    self.script_owns_focus = true;
                    // The Configure arm (`0x801DF0F0..0x801DF1F4`) stages
                    // the LIVE globals (`FUN_801DDFE4` -> `FUN_801DE004`,
                    // low halfwords), overwrites the masked slots, and
                    // commits through `FUN_801DE084`, which clears focus Y.
                    // An arrival snap still owed for a free player lands
                    // first (the arrival actor's own tick), so the unmasked
                    // slots hold the scene's shot.
                    self.prime_zone_before_script(world);
                    let behind_mover = world.take_glide_arm_behind_mover();
                    if behind_mover {
                        self.walk_mover_ahead_of_op(world);
                    }
                    let mut staged = self.globals.stage();
                    for p in &params {
                        if (p.slot as usize) < AXIS_COUNT {
                            staged[p.slot as usize] = p.value as i16;
                        }
                    }
                    let target = RetailCamGlobals::commit_staged(staged);
                    // The flag is the slice's last glide arm's: a snap
                    // staged ahead of it in the same slice (`uru` `P2[34]`'s
                    // `45 07 .. 00 00` then `45 07 .. 30 02` at `+0x1A1`)
                    // must leave it to the glide, or the fresh mover steps
                    // on its arming frame and reads a step ahead of retail's
                    // for the whole glide.
                    let after_walk = apply_trigger != 0 && world.take_glide_arm_after_walk();
                    if apply_trigger == 0 {
                        self.globals = target;
                        self.zone.h_before_ease = None;
                        self.mover = None;
                        for (axis, written) in self.zone.script_eye_written.iter_mut().enumerate() {
                            *written |= params.iter().any(|p| usize::from(p.slot) == 3 + axis);
                        }
                        for (axis, written) in self.zone.script_focus_written.iter_mut().enumerate()
                        {
                            *written |= params.iter().any(|p| usize::from(p.slot) == 6 + 2 * axis);
                        }
                    } else {
                        // A fresh mover linked behind the walk's last node
                        // steps from the next frame; a live one keeps its
                        // node and steps this frame, unless the walk had
                        // passed it before the op ran.
                        self.mover_first_step_waits =
                            after_walk && (behind_mover || self.mover.is_none());
                        let mut mv = self.mover.take().unwrap_or_default();
                        let mut live = self.globals.0;
                        [live[3], live[4]] = self.eye_after_player_shake(world);
                        mv.arm(live, target.0, apply_trigger, mode);
                        self.mover = Some(mv);
                    }
                    if std::env::var_os("LEGAIA_DIAG_CAMERA").is_some() {
                        eprintln!(
                            "DIAG camera configure: params={params:?} -> pitch={:.3} yaw={:.3} look_at={:?}",
                            self.pitch, self.yaw, self.look_at
                        );
                    }
                    applied += 1;
                }
                FieldEvent::CameraSave => {
                    // Engine snapshots the current eye/look-at into world.camera_state
                    // already; we just record we saw the event.
                    applied += 1;
                }
                FieldEvent::CameraLoad { payload } => {
                    // Op-`0x45` LOAD: the 18 bytes after the op byte are one
                    // camera-region record, and retail hands them straight to
                    // the camera-config loader (`FUN_801DBC20(operand + 1)`
                    // at `0x801DF28C`). It is not an eye / look-at pair and
                    // it does not seize the camera: the follow camera keeps
                    // running and eases toward the shot the new block
                    // composes.
                    if let Ok(rec) = <[u8; crate::field_regions::ZONE_RECORD_STRIDE]>::try_from(
                        payload.as_slice(),
                    ) {
                        let block = self.zone.config;
                        self.zone.block_at_player_tick.get_or_insert(block);
                        self.zone.load_record(&rec);
                    }
                    applied += 1;
                }
                FieldEvent::CameraApply {
                    apply_trigger,
                    mode,
                } => {
                    // The arms the script ran ahead of this op have run in
                    // retail: a door object's record (`town01`'s house door,
                    // `A3 F8 .. / 4C 38 / 45 C0 00 00`) queries the landing
                    // tile's block and composes from it in one slice. Left
                    // for the follow tick, the shot composed from the block
                    // the player came from until the record let him go.
                    // REF: FUN_801DE3E0, FUN_801DAB90
                    for _ in 0..std::mem::take(&mut unheld_arms) {
                        self.run_zone_request_under_script(world);
                    }
                    let after_walk = apply_trigger > 0 && world.take_glide_arm_after_walk();
                    let behind_mover = world.take_glide_arm_behind_mover();
                    if behind_mover {
                        self.walk_mover_ahead_of_op(world);
                    }
                    let at = world.take_apply_player();
                    let fresh = behind_mover || self.mover.is_none();
                    self.apply_follow_shot(world, apply_trigger, mode, at);
                    self.mover_first_step_waits = after_walk && fresh && self.mover.is_some();
                    applied += 1;
                }
                FieldEvent::CameraZoneArm => {
                    // Retail runs the arm inside the op whoever holds the
                    // shot. A free frame leaves a snap to the follow tick,
                    // which makes it later the same pass, but a bare query
                    // has to load its block here: `doman`'s entry script
                    // moves the player, queries (`4C 38`) and cuts to the
                    // follow shot (`45 C0 00 00`) in one slice, and the cut
                    // composes from the block the query loaded.
                    // REF: FUN_801DE3E0, FUN_801DE084
                    if self.scripted_shot_held(world) || self.next_zone_request_is_a_query() {
                        self.run_zone_request_under_script(world);
                    } else {
                        unheld_arms += 1;
                    }
                    applied += 1;
                }
                // Op `4C D7`: the mover's dead bit. The globals keep the
                // pose its last tick wrote, so the shot freezes mid-glide.
                FieldEvent::CameraRetireMovers => {
                    self.mover = None;
                    applied += 1;
                }
                // The yaw word itself (`globals` axis 1), one unit on.
                FieldEvent::CameraYawStep => {
                    self.globals.0[1] = i32::from((self.globals.0[1] as i16).wrapping_add(1));
                    self.yaw = self.globals.0[1] as f32 * std::f32::consts::TAU / 4096.0;
                    applied += 1;
                }
                // Op-`0x46` `VIEW_WINDOW`, both forms. Retail writes the same
                // four scratchpad bytes `0x1F8003E8..EB` from either arm
                // (`0x801DF2AC..0x801DF350` in the field overlay), and they
                // are the camera's visible-tile window in `[E8, E9, EA, EB]`
                // order - see docs/formats/encounter.md. The scene-entry
                // primer seeds them, the script replaces them, and the focus
                // edge clamp below widens the walk region by whatever is
                // there, so the op has to land here rather than only on the
                // event queue.
                FieldEvent::ViewWindowLong { b1, b2, b3, b4 } => {
                    self.zone.view_window = [b1 as i8, b2 as i8, b3 as i8, b4 as i8];
                    applied += 1;
                }
                FieldEvent::ViewWindowShort { r, g, b, packed } => {
                    // The short form is the same four bytes, already built by
                    // the VM: a window of half-width `op0 >> 1` in X about
                    // tile offset `-1` and `op1 >> 1` in Z about `+2`. The
                    // field's own default window is this form's `(7, 8)` -
                    // X `[-8, 6]`, Z `[-6, 10]` - which is where
                    // `FIELD_DEFAULT_VIEW_WINDOW`'s asymmetry comes from.
                    self.zone.view_window = [r as i8, g as i8, b as i8, packed as i8];
                    applied += 1;
                }
                other => leftover.push(other),
            }
        }
        world.requeue_field_events(leftover);
        // The field actor visibility cull (`FUN_801D79E8`) reads the focus
        // pair, the region box and the visible tile window. They live here,
        // so this drain point - which both hosts reach every frame - is
        // where the world gets them. Published while the zone follow camera
        // owns them, and while a script owns the shot: retail's cull reads
        // the scratchpad globals every frame whatever wrote them, and a beat
        // that takes the camera before the follow camera's first compose (a
        // walk-on record that fires on the arrival tick, a scene-entry
        // cutscene) ran the whole beat with no crop and no actor cull - the
        // scenery and the actors retail hides drew around the shot. The one
        // gap left is the free-roam frames before the first compose, whose
        // focus is not the one retail's globals would hold. Published after
        // this frame's op-`0x46` events land: retail's op writes the
        // scratchpad window outright, so the frame that runs the op already
        // culls and crops against it (a record's `46 ..` beat one frame late
        // drew its shot against the previous region's window).
        //
        // The region box is the world's latch (scratchpad `0x1F800384..87`,
        // written by `FUN_800180EC` at every re-centre), not the follow
        // tick's copy of it: a beat's scripted player moves re-centre the
        // world while the follow tick is not running.
        let owned = self.zone.active || self.zone.prev_scripted;
        world.set_camera_mode_byte(self.zone.active.then_some(self.zone.config.mode));
        let attr_box = world.region_attributes().box_bytes;
        world.set_npc_cull_view(owned.then(|| FieldCullView {
            focus_stored: [self.globals.0[6], self.globals.0[8]],
            attr_box,
            window: self.zone.view_window,
        }));
        world.set_cull_camera(owned.then_some(self.globals));
        // Publish the live visible-tile window to the fog pool: the ambient
        // emitter samples its burst span from the same scratchpad bytes
        // `0x1F8003E8..EB` every frame (`lb` at `0x801D6158..`), and those
        // bytes live here, not on the world the emitter ticks in. A record
        // load in this frame's `tick` reaches the emitter one frame later.
        world.set_fog_view_window(self.zone.view_window);
        applied
    }

    /// Publish the view the camera's tick leaves this vsync, under the same
    /// ownership [`Self::route_camera_events`] publishes the cull's by.
    ///
    /// Retail's player tick runs the follow ease at the head of the frame
    /// (`FUN_801DB510` at `0x801D1834`) and builds the view at its tail
    /// (`FUN_800172C0`), and the draw walk `FUN_8001ADA4` runs after every
    /// actor's tick: a frame draws through the camera its own tick moved. The
    /// port's camera ticks after the world, so the cull view routed at the
    /// head of the next tick still holds the camera from before this one;
    /// the frame-cost re-price on the vsync after a frame opens reads this
    /// one instead. `korb3` `P2[2]`'s walk-on frame pins the focus on the
    /// seated player (`(4938, 4718)` to `(4800, 2880)`), and its draw takes
    /// in the larger window there: retail's frame costs `559` hblanks and
    /// runs `3` vsyncs where the port priced the old view at `427` and ran
    /// `2`, putting the walker's steps on another grid for the beat.
    ///
    /// REF: FUN_801D1344, FUN_801DB510, FUN_800172C0, FUN_8001ADA4
    pub fn publish_frame_view<W: CameraWorld + ?Sized>(&self, world: &mut W) {
        let owned = self.zone.active || self.zone.prev_scripted;
        let attr_box = world.region_attributes().box_bytes;
        world.set_frame_view(
            owned.then(|| FieldCullView {
                focus_stored: [self.globals.0[6], self.globals.0[8]],
                attr_box,
                window: self.zone.view_window,
            }),
            owned.then_some(self.globals),
        );
    }
}

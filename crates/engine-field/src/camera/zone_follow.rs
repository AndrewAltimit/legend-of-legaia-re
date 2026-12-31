//! The zone follow camera: the per-frame follow tick, shot application and global composition.

use super::*;

impl Camera {
    /// One frame of the **zone-driven follow camera** - the engine side of
    /// retail's `FUN_801DE3E0` (tile query + load), `FUN_801DAB90`
    /// (compose), `FUN_801DB510` (ease) and `FUN_801DB8EC` (snap), all in
    /// [`crate::camera_zone`].
    ///
    /// Retail's query is **script-driven**, and so is the port's: the four
    /// `0x4C` arms ([`CameraZoneRequest`], queued by the field
    /// VM and drained in [`Self::route_camera_events`]), the op-`0x45` LOAD
    /// record, and the player-seat path - which retail runs in code at
    /// `0x801D1FE8..0x801D2014` as exactly the `[4C 39]` sequence, and which
    /// the port arms as [`ZoneFollow::arm_arrival`]. On top of those there
    /// is retail's **per-frame** re-query at `0x801D17FC..0x801D1830`, gated
    /// on scratchpad flag bit `22` (`legaia_engine_core::world::ZONE_REQUERY_FLAG`),
    /// which runs in the player's tick and lands through
    /// [`Self::route_camera_events`] ahead of the frame's script events;
    /// with the bit clear - its state on every mode entry, and in 109 of the
    /// disc's 124 CDNAME scenes - the block simply stays put while the
    /// player walks. The four op-`0x43` ramp registers are folded into the
    /// block as they change, exactly the cells retail's ramps write.
    ///
    /// The composer's floor sample reads the **static** elevation LUT
    /// ([`World::sample_field_floor_height_static`]): `FUN_801DAB90`
    /// swaps the MAN's own ladder (`*(_DAT_8007B898) + 2`, 16 negated
    /// `short`s) into scratchpad `0x1F80035C` around its `FUN_80019278`
    /// call and restores the live rungs after, so a scripted floor-tier bob
    /// never shakes the camera.
    ///
    /// PORT: FUN_801DE3E0
    /// REF: FUN_801DAB90, FUN_801DB510, FUN_801DB8EC, FUN_801DBE9C, FUN_801D1344
    /// REF: FUN_800180EC, FUN_80017DD4, FUN_80017EC8, FUN_801DBA20
    pub(super) fn zone_follow_tick<W: CameraWorld + ?Sized>(&mut self, world: &W, dt: i32) {
        use crate::camera_zone::{ComposeInputs, compose, ease_step, ease_step_i16, snap};
        use crate::field_regions::RegionTable;
        use crate::register_ramp::RampSlot;

        let Some((x, y, z)) = world.player_world_pos() else {
            return;
        };
        let spawn_pass = self.zone.spawn_pass_player.take();
        // The player's tile as the seat path and every `0x4C` arm take it:
        // `(coord - 0x40) >> 7`, the exact inverse of the tile-centre seat
        // `tile * 0x80 + 0x40`. The per-frame re-query takes `(coord + 0x40)
        // >> 7`, one tile further on (`0x801D1804..0x801D181C`,
        // `World::requery_region_mask_per_frame`); they select different
        // records along a region edge.
        let tile = ((x - 0x40) >> 7, (z - 0x40) >> 7);
        let pending = std::mem::take(&mut self.zone.pending);
        self.zone.pending_at.clear();
        let zone = &mut self.zone;

        // 1. The attribute box: the world's latch of scratchpad
        //    `0x1F800384..87`. Its one writer is `FUN_800180EC`, run from the
        //    re-centres `FUN_80017DD4` / `FUN_80017EC8` (scene entry, warp
        //    landing, leader swap, scripted player moves), the MAN load and
        //    `[4C 3D]` - never from a walk, and not from the zone query
        //    `FUN_801DBA20`. The render pass's own stores at PROT 0900
        //    `0x801F7A34` / 0901 `0x801F737C` put back the values it saved on
        //    entry. The camera used to re-latch on every tile crossing.
        let table = RegionTable::parse(world.map_region_block());
        zone.attrs = world.region_attributes();
        zone.tile = Some(tile);

        // 2. The zone query + block load (`FUN_801DE3E0`). Never on a bare
        //    tile crossing: only on the seat / arrival or on a queued script
        //    arm. The per-frame re-query (scratchpad bit 22) is the player
        //    tick's and has already loaded this frame's block
        //    ([`Self::requery_zone_block`] from `route_camera_events`).
        let load_at = |zone: &mut ZoneFollow, tx: i32, tz: i32| {
            load_zone_block(zone, world, table.as_ref(), tx, tz);
        };
        if zone.reload_pending {
            load_at(zone, tile.0, tile.1);
            zone.reload_pending = false;
        }
        apply_zone_requests(zone, world, pending, tile, load_at);

        // The pass after the arrival snap clamps again; the frame that
        // follows a load takes the snap itself (`FUN_801DBE9C`), on the
        // player as the tick left him, ahead of every record slice: `edlast`
        // `P2[1]` moves the player off `(16320, 16320)` on that frame, and
        // retail's focus stays at `-16320` for the whole crawl.
        let new_pass = world.credited_frames() != zone.pass_credited;
        let mut spawn_pass = spawn_pass;
        let mut arrived = false;
        if zone.arrival_unclamped && new_pass && !world.field_load_held() {
            zone.arrival_unclamped = false;
            if std::mem::take(&mut zone.arrival_frame_owed)
                && !zone.script_snapped
                && (zone.snap_pending || !world.field_player_locked_at_walk_gate())
            {
                // Over the snap an arm of the load's install slice left: that
                // ran inside the init, ahead of this frame, whether or not a
                // record the slice spawned holds the player by now.
                arrived = true;
                spawn_pass = spawn_pass.or_else(|| world.player_pos_at_player_tick());
            }
        }

        // On the frame a walk-on record spawned, the ease is the player
        // tick's and reads the player where the tick left him, ahead of
        // every record slice (`garmel` `P2[0]`: focus at the tick's `z`
        // `8000`, the record's first slice moves him to `8016`).
        let (x, y, z) = spawn_pass.map_or((x, y, z), |[tx, ty, tz]| (tx, ty, tz));

        // 3. Ramp registers (`FUN_80037018` stores through `+0x94`) land in
        //    the block's own cells.
        if world.camera_registers().written() {
            for slot in RampSlot::ALL {
                let v = world.camera_registers().get(slot);
                if v != zone.ramp_seen[slot.index()] {
                    zone.ramp_seen[slot.index()] = v;
                    match slot {
                        RampSlot::Dat8007B60C => zone.config.pitch = v,
                        RampSlot::Dat8007B610 => zone.config.yaw = v,
                        RampSlot::Dat8007B614 => zone.config.depth = v,
                        RampSlot::Dat8007B618 => zone.config.h = v,
                    }
                }
            }
        }

        // The ease's two hold gates (`0x801DB550` / `0x801DB564`): the
        // follow switch off, or scratchpad `0x1F800394 & 0x400` (the
        // top-view freeze, also the settle's bind block), sends the frame to
        // the pin leg `0x801DB820` - focus = `-player`, no compose, no ease,
        // no mode-5 focus ease - which falls into the shake tail. The arrival
        // snap waits (retail's `FUN_801DB8EC` tests the switch too).
        let story = world.story_flags();
        // The player tick's own gate in front of the ease (`FUN_801D1344`,
        // `0x801D1634..0x801D16C0`, branch at `0x801D17DC`): a
        // movement-locked player (`+0x10 & 0x80000` - a conversation, a
        // scripted walk, a seat) gets only the shake call `FUN_801D9D30`, so
        // nothing composes, eases, pins the focus or clamps it until the lock
        // lifts, unless `0x1F800394 & 0x10000` lets the ease through. The
        // snap is not behind it (the arrival actor and the script arms call
        // `FUN_801DB8EC` themselves), and neither are the two callers that
        // run the ease on their own: the ledge hop's phase tick
        // (`FUN_801D2298`) and the arc release watcher (`FUN_801D5D60`).
        //
        // The tick reads the bit once, ahead of the pad controller, and the
        // ease branch uses that answer (`s3`): a walk that posts a touch
        // this frame - a door prop the player slides along, whose run raises
        // the bit before the camera steps - still eases with the step it
        // took. Read live, the lock froze the focus for every frame the
        // player brushed `town01`'s door at tile `(22, 18)`, and the focus
        // jumped the distance it had fallen behind once he walked clear.
        let engaged = world.field_player_movement_locked();
        // The answer stands when the record ends later in the same pass: a
        // carried player's pin (`0x801D1724..0x801D1740`) ran on his last
        // step already. Read off the live bit, the focus stayed one step
        // short of a player a record had walked until he next moved
        // (`kor3`'s lift, focus Z `-4880` against `-4872`).
        let locked = (engaged || world.camera_let_through_at_player_tick())
            && world.field_player_locked_at_walk_gate()
            && !world.ledge_hop_active()
            && !world.player_script_arc_live()
            // The landing frame's ease is the arc watcher's own call
            // (`FUN_801D5D60` runs `FUN_801DB510` ahead of its retire test),
            // not the locked player tick's: it pins the focus on the landed
            // player (`tunnelc` `P2[6]`: focus X `-3008` on vsync `74`).
            && !world.script_arc_follow_camera();
        // Retail eases once a game pass, with no frame-step term in the shift
        // (`0x801DB5AC..0x801DB724`; the player tick `FUN_801D1344` calls
        // it), and the world ticks once a vsync: the steps land on the pass
        // grid, or the camera closes `frame_step` times too fast
        // (`kor_field_route_walk`'s film holds eye Y `681, 703, 720, 733`
        // two vsyncs apart). The arrival actor counts on the same grid.
        // The pass is the player tick's: it runs on the vsync a game frame
        // opens on (the world credits the frame's step there), so the ease
        // lands on the frame the tick moved the player on.
        let _ = dt;
        let credited = world.credited_frames();
        let passes = i32::from(credited != zone.pass_credited);
        zone.pass_credited = credited;
        // The arrival actor's retail leg (`FUN_801DBE9C`, `0x801DBFF8..
        // 0x801DC0A4`): an unengaged player is snapped on its first tick; an
        // engaged one (`+0x10 & 0x80000`, `0x801DC014`) only counts `+0x54`
        // down, and at `-1` the actor retires with no snap - the globals keep
        // what the scene reset left until the follow ease picks them up.
        if let Some(cd) = zone.arrival.as_mut() {
            if !engaged {
                zone.arrival = None;
                // A script's own snap arm queued on the same pass clamps.
                arrived = !zone.snap_pending;
                zone.arrival_frame_owed = arrived && world.field_load_held();
            } else {
                for _ in 0..passes {
                    *cd = cd.wrapping_sub(1);
                    if *cd == -1 {
                        break;
                    }
                }
                if *cd == -1 {
                    zone.arrival = None;
                    zone.active = true;
                }
            }
        }
        if arrived {
            zone.snap_pending = true;
        }
        let awaiting = zone.arrival.is_some();
        let gated = locked
            && !world.camera_let_through_at_player_tick()
            && !zone.snap_pending
            && (zone.active || awaiting);
        let hold = !gated && (!zone.follow_enabled || story & CAMERA_HOLD_FLAG != 0);
        if hold {
            self.knob_waits = false;
            zone.prev_player = Some([x, y, z]);
            let g = &mut self.globals.0;
            g[6] = -x;
            g[8] = -z;
        }

        // 4. Compose (`FUN_801DAB90`).
        //
        // A carried player (locked, the `0x10000` bit letting the ease
        // through) composes where he stood when the pass began, as his
        // focus pin below does: the player tick runs the ease ahead of the
        // record slice that walks him this frame, and the port's camera
        // ticks after it. `town01` `P2[4]` walks Vahn west from vsync `91`;
        // composed on the stepped spot, the first eased yaw read `16`
        // against retail's `15` and stayed a unit off for twelve vsyncs.
        // REF: FUN_801D1344 (0x801D1704..0x801D1740), FUN_801DB510
        let (cx, cz) = match zone.pass_player {
            Some([px, pz]) if locked && !gated => (px, pz),
            _ => (x, z),
        };
        let inputs = ComposeInputs {
            player: [cx, y, cz],
            // The static ladder, not the live one: the composer swaps the
            // MAN's own rungs in around its floor sample.
            floor_y: world.sample_field_floor_height_static(cx, cz),
            attr_box: zone.attrs.box_bytes,
            live_pitch: self.globals.0[0],
            live_yaw: self.globals.0[1],
            half_eye_y: world.scene_save_allowed(),
        };
        // A block a record loaded this frame waits for the next one
        // ([`ZoneFollow::block_at_player_tick`]); a snap is the script's own.
        let block = zone
            .block_at_player_tick
            .take()
            .filter(|_| !zone.snap_pending)
            .unwrap_or(zone.config);
        if !hold && !gated {
            let composed = compose(&block, &inputs);
            if let Some(ly) = composed.live_yaw {
                self.globals.0[1] = i32::from(ly);
            }
            zone.target = composed.target;
        }

        // 5. Snap on arrival (`FUN_801DB8EC`), else ease on a frame the
        //    player moved (`FUN_801DB510`'s settle test).
        //
        //    The test reads the player against the pair the actor iterator
        //    copied at the top of the pass, from inside the player's own
        //    tick. So a locked player the `0x10000` bit lets through
        //    (`0x801D1704..0x801D1740`) reads still however a script carries
        //    it, and only its footing conform (`FUN_801D1BA0`, inside the
        //    tick) counts: `tower_field_walk` holds eye Y `609` for a whole
        //    scripted walk and steps it on the two passes the floor rises.
        let carried = locked && !gated;
        let moved = match zone.prev_player {
            Some([_, py, _]) if carried => py != y,
            prev => prev != Some([x, y, z]),
        };
        zone.prev_player = Some([x, y, z]);
        zone.ease_moved |= moved;
        let pass_start = zone.pass_player;
        if passes > 0 {
            zone.pass_player = Some([x, z]);
        }
        let mode5 = block.mode_nibble() == 5;
        let focus_anchor = [-(block.anchor_x << 7) - 0x40, -(block.anchor_z << 7) - 0x40];
        let t = zone.target;
        let g = &mut self.globals.0;
        // The free-roam writeback in [`Camera::tick_globals`] pins the focus
        // onto the player every frame. Retail's ease does that too
        // (`0x801DB820`: focus = `-player`), but only when the shot is not
        // mode 5: `0x801DB724..0x801DB734` sends a mode-5 frame to the focus
        // ease instead, which starts from the focus the previous frame left,
        // and a mode-5 frame the player did not move on skips both. So a
        // fixed shot gets its own focus back before it eases.
        if mode5
            && zone.active
            && !hold
            && !gated
            && let Some([fx, fz]) = zone.focus_held
        {
            g[6] = fx;
            g[8] = fz;
        }
        // The stationary test (`0x801DB578..0x801DB5A4`): an unmoved player
        // skips the compose-and-ease unless scratchpad `0x1F800394 &
        // 0x40000` forces it - field-VM `2E 12` raises the bit for the
        // scenes whose camera must keep settling on a standing player.
        let forced = story & CAMERA_FORCE_EASE_FLAG != 0;
        let mut snapped = false;
        if gated || hold {
            // Shake only / pin leg: nothing more until the shake tail.
            zone.ease_moved = false;
        } else if zone.snap_pending {
            snapped = true;
            self.knob_waits = false;
            zone.h_before_ease = None;
            zone.ease_moved = false;
            let (p, yw, eye, h) = snap(&t);
            g[0] = p;
            g[1] = yw;
            g[3..6].copy_from_slice(&eye);
            g[9] = h;
            if mode5 {
                g[6] = focus_anchor[0];
                g[8] = focus_anchor[1];
            } else {
                g[6] = -x;
                g[8] = -z;
            }
            zone.snap_pending = false;
            self.present.cut = true;
        } else if (zone.ease_moved || forced) && passes > 0 || !zone.active {
            let code = block.ease_shift();
            self.knob_waits = false;
            // How far a step landed past its target, for the draw
            // ([`present::PresentLag::over`]).
            let mut over = [0.0; AXIS_COUNT];
            let mut past = |axis: usize, from: i32, to: i32, target: i32| {
                let crossed = (target - from).signum() * (target - to).signum() < 0;
                over[axis] = if crossed { (to - target) as f32 } else { 0.0 };
            };
            for _ in 0..passes.max(1) {
                let from = *g;
                zone.h_before_ease = Some(from[9]);
                g[0] = i32::from(ease_step_i16(g[0] as i16, t.pitch, code));
                g[1] = i32::from(ease_step_i16(g[1] as i16, t.yaw, code));
                g[9] = i32::from(ease_step_i16(g[9] as i16, t.h, code));
                for (axis, e) in t.eye.iter().enumerate() {
                    g[3 + axis] = ease_step(g[3 + axis], i32::from(*e), code);
                }
                if mode5 {
                    g[6] = ease_step(g[6], focus_anchor[0], code);
                    g[8] = ease_step(g[8], focus_anchor[1], code);
                }
                // A shift of 0 copies the pose: a jump, not an ease.
                if code != 0 {
                    for k in 0..AXIS_COUNT {
                        self.glided[k] += g[k] - from[k];
                    }
                }
                past(0, from[0], g[0], i32::from(t.pitch));
                past(1, from[1], g[1], i32::from(t.yaw));
                past(9, from[9], g[9], i32::from(t.h));
                for (axis, e) in t.eye.iter().enumerate() {
                    past(3 + axis, from[3 + axis], g[3 + axis], i32::from(*e));
                }
            }
            self.present.eased = Some(over);
            zone.ease_moved = false;
        }
        let staged_focus = [g[6], g[8]];
        // Any shot but a mode-5 fixed one falls into the pin leg `0x801DB820`
        // after the ease (`bne` at `0x801DB734`): the focus goes onto the
        // player on the frames the ease ran, which the walk's vsyncs refine.
        // A carried player's focus is the player tick's own pin ahead of the
        // ease (`0x801D1724..0x801D1740`), so it reads where the player stood
        // when this pass began and the script's step shows a pass later.
        if !gated && !hold && !snapped && !mode5 {
            if carried {
                if passes > 0
                    && let Some([px, pz]) = pass_start
                {
                    g[6] = -px;
                    g[8] = -pz;
                }
            } else if moved || forced || !zone.active {
                g[6] = -x;
                g[8] = -z;
            }
        }

        // 5b. The ease's shake arm (`FUN_801DB510` head `0x801DB51C..0x801DB55C`
        //     and tail `0x801DB844..0x801DB8D4`): the previous jitter pair
        //     comes back out of eye X / Y, and with a non-zero amplitude
        //     `_DAT_8007B630` (field-VM `[4C 84 amp]`) two fresh draws go in
        //     - X centred on zero, Y upward only. Retail runs it on every
        //     call, moved or not, snapped or not, so it sits outside the
        //     ease branch; the arithmetic is `FUN_801D9D30`'s, which the
        //     ease tail duplicates verbatim. It is the player tick's, once a
        //     game frame: a vsync that runs no pass draws nothing.
        if passes > 0 {
            let mut eye = [g[3], g[4]];
            zone.player_shake_step(
                &mut eye,
                u32::from(world.camera_shake_amplitude_at_player_tick()),
            );
            g[3] = eye[0];
            g[4] = eye[1];
        }

        // 6. The focus edge clamp (`FUN_801DAA50`), which every retail
        //    caller of the ease and the snap runs immediately after them.
        //    Keeps the focus inside the latched walk region widened by the
        //    camera's visible-tile window, so the lens never pans past a
        //    room's edge. A non-zero script focus override (`_DAT_8007B628`
        //    / `_DAT_8007B62A`, op `4C CF`) then replaces its axis.
        if gated {
            zone.focus_held = Some([g[6], g[8]]);
            return;
        }
        let clamped = crate::camera_zone::clamp_focus(
            [g[6], g[8]],
            block.mode_nibble(),
            zone.attrs.kind != 0,
            zone.attrs.box_bytes,
            zone.view_window,
            world.scene_save_allowed(),
            // The ease's clamp is the player tick's: an override a script
            // stages or drops behind it counts from the next pass. `uru`'s
            // room-turn record (flat `60`) ends on the pass that hands the
            // focus back, and retail holds the old room for that pass's
            // successor before the shot slides to the new room's edge. A
            // snap's clamp is the script's own.
            if snapped {
                world.script_focus_override()
            } else {
                world.script_focus_override_at_player_tick()
            },
        );
        if snapped {
            zone.arrival_unclamped = arrived;
        }
        if !zone.arrival_unclamped {
            g[6] = clamped[0];
            g[8] = clamped[1];
        }
        // The pin and the clamp are the player tick's while a script carries
        // the player; what the script staged after them stands.
        if carried {
            if zone.script_focus_written[0] {
                g[6] = staged_focus[0];
            }
            if zone.script_focus_written[1] {
                g[8] = staged_focus[1];
            }
        }
        // A seat stands the player on the spot before its footing has
        // conformed, so the seat's own snap can compose at a height the
        // player leaves on the next tick (`deene_field_card_walk`: seated at
        // `Y = -160`, standing on `512`). The footing settling under an
        // unmoved player is not a walk away from the seat: the hold moves
        // to the settled height and the pose composed there, so the region
        // selector's `4C 39` re-snap still re-lands the seat.
        if let Some(h) = zone.seat_hold.as_mut()
            && [h.player[0], h.player[2]] == [x, z]
            && h.player[1] != y
        {
            h.player = [x, y, z];
            h.target = t;
        }
        if zone.seat_hold.is_some_and(|h| h.player != [x, y, z]) {
            zone.seat_hold = None;
        }
        if snapped {
            let seat = (
                zone.seat_focus.take(),
                zone.seat_eye.take(),
                zone.seat_angles.take(),
            );
            let landed = match seat {
                (None, None, None) => zone.seat_hold.filter(|h| h.target == t),
                (focus, eye, angles) => {
                    let h = super::state::SeatHold {
                        player: [x, y, z],
                        target: t,
                        focus,
                        eye,
                        angles,
                    };
                    zone.seat_hold = Some(h);
                    Some(h)
                }
            };
            if let Some(h) = landed {
                if let Some([fx, fz]) = h.focus {
                    g[6] = fx;
                    g[8] = fz;
                }
                if let Some(eye) = h.eye {
                    g[3..6].copy_from_slice(&eye);
                }
                if let Some([p, yw, hh]) = h.angles {
                    g[0] = p;
                    g[1] = yw;
                    g[9] = hh;
                    zone.h_before_ease = None;
                }
            }
            if let Some(block) = zone.seat_block.take() {
                zone.config = block;
                zone.loaded_record = None;
                zone.ramp_seen = crate::register_ramp::CameraRegisterFile::DEFAULTS;
            }
        }
        zone.focus_held = Some([g[6], g[8]]);
        zone.active = true;
    }

    /// Op-`0x45` APPLY: hand the camera back to the **follow shot**.
    ///
    /// Retail's arm (`0x801DF210` in the field overlay) composes the zone
    /// camera for the player into the staging block (`FUN_801DAB90(player,
    /// 0x801C6EA8)`), runs the focus edge clamp over the staged focus
    /// (`FUN_801DAA50`), and hands the block to `FUN_801DE084` - the same
    /// commit the CONFIGURE arm makes: with a zero trigger every staged axis
    /// is copied straight into the camera globals and the live movers are
    /// cancelled; otherwise a mover glides the globals there over `trigger`
    /// frames with `mode` as its curve. It changes no camera mode: the
    /// follow ease keeps running from the player's handler afterwards.
    ///
    /// So APPLY is where a script **releases** a shot it staged, and several
    /// scenes run it from a looping record every frame to keep the camera
    /// pinned on the composed follow pose. Reading it as "commit the staged
    /// shot and go cinematic" froze the camera on the terrain-less fallback
    /// pose (`H = 512`, the zone-miss depth) in every such scene.
    ///
    /// A zero trigger composes, clamps and copies now, as the arm does
    /// inside the op: the follow camera's own snap waits for its tick, which
    /// does not run while a record holds the shot, and `bylon` `P2[6]`'s
    /// `45 C0 00 00` before "Noa: Vahn!" then kept the stair shot for the
    /// whole box where a retail recording has cut to the follow pose
    /// (pitch `215`, `H` `768`) twenty frames before it opens. No snap is
    /// left armed: one kept for the follow tick ran at the record's next
    /// beat, from wherever the player had walked to by then, so `garmel`'s
    /// teleporters (`P2[0]` / `[1]` / `[8]` / `[9]`) cut over their closing
    /// `45 C0 10 00` glide. A non-zero trigger composes now and arms the
    /// mover toward that pose.
    ///
    /// PORT: FUN_801DE084
    /// REF: FUN_801DAB90, FUN_801DAA50
    pub(super) fn apply_follow_shot<W: CameraWorld + ?Sized>(
        &mut self,
        world: &W,
        apply_trigger: i16,
        mode: u8,
        at: Option<[i32; 3]>,
    ) {
        self.mode = CameraMode::Follow;
        self.script_owns_focus = false;
        if !zone_camera_scene(world) {
            self.mover = None;
            self.zone.snap_pending = true;
            return;
        }
        if apply_trigger == 0 {
            self.mover = None;
            self.prime_zone_before_script(world);
            self.snap_to_follow_shot(world, at);
            return;
        }
        // Bring the block up to date (an arrival still pending re-queries the
        // tile) before composing from it.
        self.prime_zone_before_script(world);
        let Some((target, live_yaw)) = self.compose_follow_globals(world, at) else {
            self.mover = None;
            self.zone.snap_pending = true;
            return;
        };
        if let Some(ly) = live_yaw {
            self.globals.0[1] = i32::from(ly);
        }
        let mut mv = self.mover.take().unwrap_or_default();
        mv.arm(self.globals.0, target, apply_trigger as u16, mode);
        self.mover = Some(mv);
    }

    /// The snap `FUN_801DB8EC` makes inside the op that calls it: the composed
    /// follow pose, written straight into the globals. Armed for the follow
    /// tick when there is no player to compose for.
    ///
    /// REF: FUN_801DB8EC, FUN_801DAA50
    fn snap_to_follow_shot<W: CameraWorld + ?Sized>(&mut self, world: &W, at: Option<[i32; 3]>) {
        let Some((target, _)) = self.compose_follow_globals(world, at) else {
            self.zone.snap_pending = true;
            return;
        };
        self.globals.0 = target;
        self.zone.snap_pending = false;
        self.zone.active = true;
        self.zone.focus_held = Some([target[6], target[8]]);
        self.zone.prev_player = world.player_world_pos().map(|(x, y, z)| [x, y, z]);
        self.present.cut = true;
    }

    /// Stand the follow ease's settle test on `pos` without a walk: a harness
    /// that writes the player's position between two passes, as a probe writes
    /// `+0x14` / `+0x18`, leaves retail's test still, since the actor iterator
    /// copies the pair at the top of the next pass.
    #[doc(hidden)]
    pub fn seat_settled_player(&mut self, pos: [i32; 3]) {
        self.zone.prev_player = Some(pos);
        self.zone.pass_player = Some([pos[0], pos[2]]);
    }

    /// Whether a script holds the shot, so the follow tick does not run.
    pub(super) fn scripted_shot_held<W: CameraWorld + ?Sized>(&self, world: &W) -> bool {
        zone_camera_scene(world)
            && self.mode == CameraMode::Follow
            && (self.mover.is_some()
                || self.script_owns_focus
                || world.cutscene_timeline_holds_camera())
            && !world.script_arc_follow_camera()
    }

    /// The ten camera globals the follow camera's snap would write for the
    /// player's current position: the composed pitch / yaw / eye trio / `H`
    /// (`FUN_801DAB90`), the focus on the player (a mode-5 shot's on its
    /// anchor tile) with the edge clamp (`FUN_801DAA50`) applied, and focus
    /// Y at `0` (`FUN_801DE084` clears it), plus the live yaw the mode-4
    /// composer rewrites (see [`crate::camera_zone::Composed::live_yaw`]).
    /// `None` without a player actor.
    fn compose_follow_globals<W: CameraWorld + ?Sized>(
        &self,
        world: &W,
        at: Option<[i32; 3]>,
    ) -> Option<([i32; AXIS_COUNT], Option<i16>)> {
        use crate::camera_zone::{ComposeInputs, compose, snap};
        let live = world.player_world_pos()?;
        let (x, y, z) = at.map_or(live, |[x, y, z]| (x, y, z));
        let zone = &self.zone;
        // The box the composer and the clamp read is the scratchpad latch
        // `0x1F800384..87` as it stands, which the record's own player move
        // re-centres (`FUN_80017EC8` in op `0x23`'s player arm). The follow
        // tick's copy is stale under a scripted shot: `garmel` `P2[0]` moves
        // the player across the map and applies in one slice, and clamped to
        // the box it left, the arrival drew pitch `2448` at the far corner.
        let attrs = world.region_attributes();
        let composed = compose(
            &zone.config,
            &ComposeInputs {
                player: [x, y, z],
                floor_y: world.sample_field_floor_height_static(x, z),
                attr_box: attrs.box_bytes,
                live_pitch: self.globals.0[0],
                live_yaw: self.globals.0[1],
                half_eye_y: world.scene_save_allowed(),
            },
        );
        let (p, yw, eye, h) = snap(&composed.target);
        let mut g = self.globals.0;
        g[0] = p;
        g[1] = yw;
        g[3..6].copy_from_slice(&eye);
        g[9] = h;
        let focus = if zone.config.mode_nibble() == 5 {
            [
                -(zone.config.anchor_x << 7) - 0x40,
                -(zone.config.anchor_z << 7) - 0x40,
            ]
        } else {
            [-x, -z]
        };
        let clamped = crate::camera_zone::clamp_focus(
            focus,
            zone.config.mode_nibble(),
            attrs.kind != 0,
            attrs.box_bytes,
            zone.view_window,
            world.scene_save_allowed(),
            world.script_focus_override(),
        );
        g[6] = clamped[0];
        g[7] = 0;
        g[8] = clamped[1];
        Some((g, composed.live_yaw))
    }

    /// Run the arrival snap now if it is still pending in a terrain-bearing
    /// free-roam scene, so a scripted beat that is about to capture the live
    /// globals sees the zone camera's pose rather than the field reset.
    pub(super) fn prime_zone_before_script<W: CameraWorld + ?Sized>(&mut self, world: &W) {
        if self.zone.arrival.is_some()
            && self.mode == CameraMode::Follow
            && zone_camera_scene(world)
            && !world.field_player_movement_locked()
        {
            // The arrival actor's tick, run ahead of the script beat: a free
            // player is snapped (an engaged one keeps the countdown).
            self.zone_follow_tick(world, 1);
        }
        if self.zone.snap_pending && self.mode == CameraMode::Follow && zone_camera_scene(world) {
            self.zone_follow_tick(world, 1);
        }
        // The block a compose reads is the one the MAN load queried, whatever
        // the player is doing: an engaged player is not snapped above, so the
        // follow tick has not run and the scene's block is still unloaded.
        if self.zone.reload_pending && zone_camera_scene(world) {
            self.load_scene_zone_block(world);
        }
    }

    /// Run the queued zone arms now, while a script holds the shot.
    ///
    /// Retail runs every arm inline: the `0x4C` handlers call the query
    /// (`FUN_801DE3E0`) and the snap (`FUN_801DB8EC`) from the op, and a
    /// kind-0 warp's landing runs the same `[4C 39]` sequence in code
    /// (`0x801D1FE8..0x801D2014`) before the landing tile's kind-1 record
    /// (`FUN_8003BDE0`) is spawned. The follow tick, where the port drains
    /// the queue on a free frame, does not run under a scripted shot, so a
    /// record that the landing spawns ran on the region block the player
    /// left: `dolk2`'s door out of the castle lands on the market beat's
    /// walk-on row (`P2[11]`, tiles `(69..=71, 94)`), and the beat's
    /// closing `45 C0 78 00` composed the hall's follow shot (pitch `494`,
    /// yaw `-630`, `H` `768`) and glided there before the hand-back snapped
    /// to the market's own (pitch `200`, yaw `0`, `H` `520`).
    ///
    /// [`Self::run_zone_request_under_script`] runs each at its place among
    /// the frame's camera beats ([`crate::field_events::FieldEvent::CameraZoneArm`]),
    /// snap included; what is left here is an arm queued before the shot was
    /// held, whose snap stays armed (`snap_pending`) for the first compose
    /// that reads the block.
    ///
    /// REF: FUN_801DE3E0, FUN_801DB8EC, FUN_801D1EC4
    pub(super) fn drain_zone_requests_under_script<W: CameraWorld + ?Sized>(&mut self, world: &W) {
        let pending = std::mem::take(&mut self.zone.pending);
        self.zone.pending_at.clear();
        self.run_zone_requests(world, pending);
    }

    /// Run the oldest queued zone arm inside the script beat it belongs to.
    /// A snap arm (`[4C 39]`, `[4C 3E]`) writes the globals now, as
    /// `FUN_801DB8EC` does from the op; a glide in flight writes over it on
    /// its next tick.
    pub(super) fn run_zone_request_under_script<W: CameraWorld + ?Sized>(&mut self, world: &W) {
        if self.zone.pending.is_empty() {
            return;
        }
        if self.zone.reload_pending {
            self.load_scene_zone_block(world);
        }
        let req = self.zone.pending.remove(0);
        // The snap `FUN_801DB8EC` runs inside the op, on the player as the
        // op finds him: a walk leg the same slice armed steps behind the
        // script (`tunnelc` `P2[14]`'s `[4C 39]` / `[4C 3E]` snap the focus
        // onto the poke's seat, `-6592`, and the leg's first step lands on
        // the frame after).
        // REF: FUN_801DB8EC, FUN_8003BC08
        let at = if self.zone.pending_at.is_empty() {
            None
        } else {
            self.zone.pending_at.remove(0)
        };
        let armed = std::mem::take(&mut self.zone.snap_pending);
        self.run_zone_requests(world, vec![req]);
        if std::mem::replace(&mut self.zone.snap_pending, armed) {
            self.snap_to_follow_shot(world, at);
            self.zone.script_snapped = true;
            self.zone.script_eye_written = [true; 2];
        }
    }

    /// Whether the oldest queued zone arm loads a block and snaps nothing.
    pub(super) fn next_zone_request_is_a_query(&self) -> bool {
        matches!(
            self.zone.pending.first(),
            Some(CameraZoneRequest::QueryAtPlayer | CameraZoneRequest::QueryAtTile { .. })
        )
    }

    fn run_zone_requests<W: CameraWorld + ?Sized>(
        &mut self,
        world: &W,
        pending: Vec<CameraZoneRequest>,
    ) {
        use crate::field_regions::RegionTable;
        if pending.is_empty() {
            return;
        }
        let Some((x, _, z)) = world.player_world_pos() else {
            return;
        };
        let tile = ((x - 0x40) >> 7, (z - 0x40) >> 7);
        let table = RegionTable::parse(world.map_region_block());
        let zone = &mut self.zone;
        zone.attrs = world.region_attributes();
        let load_at = |zone: &mut ZoneFollow, tx: i32, tz: i32| {
            load_zone_block(zone, world, table.as_ref(), tx, tz);
        };
        apply_zone_requests(zone, world, pending, tile, load_at);
    }

    /// The MAN load's camera-zone query (`FUN_801DE3E0` at `0x8003B800`):
    /// the block of the record covering the player's tile, loaded at scene
    /// entry before any script runs. The port defers it to the first follow
    /// tick ([`ZoneFollow::arm_scene_arrival`] raises `reload_pending`), and
    /// a scene whose entry hands the shot to a script never reaches that tick
    /// until the script lets go. Without the block a hand-back
    /// ([`Self::apply_follow_shot`]) composed the reset pose - `H` and eye
    /// depth `0` - and its glide shrank the scene to a point.
    ///
    /// REF: FUN_801DE3E0, FUN_801DBA20, FUN_801DBC20
    /// The player tick's per-frame zone re-query (`FUN_801DE234` +
    /// `FUN_801DE3E0` at `0x801D1820..0x801D1830`, scratchpad bit 22): load
    /// the block of the tile `(coord + 0x40) >> 7` - one tile further on than
    /// the seat and the `0x4C` arms take - whoever holds the shot. A scene
    /// whose system script raises the bit (`nilboa`, `noaru`, `ropeway`, the
    /// tunnels) re-loads its block, visible-tile window included, every
    /// frame the player is free.
    ///
    /// REF: FUN_801D1344, FUN_801DE3E0
    pub(super) fn requery_zone_block<W: CameraWorld + ?Sized>(
        &mut self,
        world: &W,
        tx: i32,
        tz: i32,
    ) {
        let table = crate::field_regions::RegionTable::parse(world.map_region_block());
        self.zone.attrs = world.region_attributes();
        load_zone_block(&mut self.zone, world, table.as_ref(), tx, tz);
    }

    pub(super) fn load_scene_zone_block<W: CameraWorld + ?Sized>(&mut self, world: &W) {
        use crate::field_regions::{RegionTable, zone_query};
        let Some((x, _, z)) = world.player_world_pos() else {
            return;
        };
        let (tx, tz) = ((x - 0x40) >> 7, (z - 0x40) >> 7);
        let table = RegionTable::parse(world.map_region_block());
        let zone = &mut self.zone;
        zone.attrs = world.region_attributes();
        let hit = zone_query(world.zone_table(), table.as_ref(), &zone.attrs, tx, tz)
            .and_then(|r| r.record)
            .and_then(|r| <[u8; crate::field_regions::ZONE_RECORD_STRIDE]>::try_from(r).ok());
        match hit {
            Some(rec) => zone.load_record(&rec),
            None => {
                zone.config.load_zone_miss();
                zone.loaded_record = None;
                zone.ramp_seen = crate::register_ramp::CameraRegisterFile::DEFAULTS;
            }
        }
        zone.reload_pending = false;
    }

    /// The arrival actor while a script holds the shot. `FUN_801DBE9C` is an
    /// actor of its own and ticks every game pass whoever owns the camera:
    /// with the player engaged it only counts `+0x54` down and retires at
    /// `-1` without a snap (`0x801DC078..0x801DC0A4`). The port runs the
    /// countdown inside [`Self::zone_follow_tick`], which a scripted shot
    /// skips, so a scene that opened on a cutscene kept the arrival pending
    /// for as long as the cutscene ran and the follow view read its
    /// terrain-less fallback through the hand-back glide.
    ///
    /// REF: FUN_801DBE9C
    pub(super) fn tick_arrival_under_script<W: CameraWorld + ?Sized>(
        &mut self,
        world: &W,
        dt: i32,
    ) {
        if self.zone.arrival.is_none() || !world.field_player_movement_locked() {
            return;
        }
        let zone = &mut self.zone;
        zone.ease_credit += dt.clamp(1, 8);
        let step = i32::from(world.camera_frame_step().max(1));
        let passes = zone.ease_credit / step;
        zone.ease_credit %= step;
        if let Some(cd) = zone.arrival.as_mut() {
            for _ in 0..passes {
                *cd = cd.wrapping_sub(1);
                if *cd == -1 {
                    break;
                }
            }
            if *cd == -1 {
                zone.arrival = None;
            }
        }
    }

    /// The composed follow yaw, PSX 12-bit units (sign-extended from the
    /// live halfword), or `None` while the zone camera is not driving the
    /// frame.
    pub fn zone_follow_yaw_units(&self) -> Option<i32> {
        self.zone
            .active
            .then_some(i32::from(self.globals.0[1] as i16))
    }
}

/// Whether a world carries the per-scene field terrain the zone camera
/// queries - the walk-region table, the MAN section-3 zone table, or the
/// collision grid the floor sampler reads.
/// Whether the zone-driven follow camera owns this world's walk camera: a
/// walkable scene - the field or the kingdom overworld - with field terrain.
///
/// The overworld is not a separate camera. Retail runs it as an ordinary
/// mode-`0x03` field-run scene through the field overlay's own per-frame
/// chain, and its walk camera is the zone camera: on the three resident
/// overworld states (`keikoku_chest_preload` on `map01`,
/// `sebucus_overworld_resident` on `map02`, `karisto_overworld_resident` on
/// `map03`) the live pitch `0x8007B790`, yaw, eye trio `0x800840B8/BC/C0` and
/// GTE `H` `0x8007B6F4` equal the `FUN_801DAB90` staging descriptor at
/// `0x801F3580` exactly, the block at `0x8007B606` carries `H = 0x170`, and
/// the eye X is the composer's `-(depth >> 7)` on all three.
pub fn zone_camera_scene<W: CameraWorld + ?Sized>(world: &W) -> bool {
    matches!(
        world.scene_mode(),
        legaia_engine_mode::mode::SceneMode::Field | legaia_engine_mode::mode::SceneMode::WorldMap
    ) && has_field_terrain(world)
}

fn has_field_terrain<W: CameraWorld + ?Sized>(world: &W) -> bool {
    !world.zone_table().is_empty()
        || !world.map_region_block().is_empty()
        || !world.collision_grid().is_empty()
}

/// The queued zone arms in queue order: the queries load the block covering
/// their tile through `load_at`, the snaps arm the follow camera's snap.
fn apply_zone_requests<W: CameraWorld + ?Sized>(
    zone: &mut ZoneFollow,
    world: &W,
    pending: Vec<CameraZoneRequest>,
    tile: (i32, i32),
    load_at: impl Fn(&mut ZoneFollow, i32, i32),
) {
    for req in pending {
        use CameraZoneRequest as R;
        match req {
            R::QueryAtPlayer => load_at(zone, tile.0, tile.1),
            R::QueryAtTile { x: tx, z: tz } => load_at(zone, i32::from(tx), i32::from(tz)),
            R::QueryConformAndSnap => {
                load_at(zone, tile.0, tile.1);
                zone.snap_pending = true;
            }
            R::SnapAndClamp => zone.snap_pending = true,
            // `[4C 3D]`: the world latched the box when the arm ran.
            R::RefreshAttributes => zone.attrs = world.region_attributes(),
        }
    }
}

/// `FUN_801DE3E0`'s query and load: the camera block of the zone record
/// covering tile `(tx, tz)`, or the zone-miss defaults.
fn load_zone_block<W: CameraWorld + ?Sized>(
    zone: &mut ZoneFollow,
    world: &W,
    table: Option<&crate::field_regions::RegionTable<'_>>,
    tx: i32,
    tz: i32,
) {
    let attrs = zone.attrs;
    let hit = crate::field_regions::zone_query(world.zone_table(), table, &attrs, tx, tz)
        .and_then(|r| r.record)
        .and_then(|r| <[u8; crate::field_regions::ZONE_RECORD_STRIDE]>::try_from(r).ok());
    match hit {
        Some(rec) => zone.load_record(&rec),
        None => {
            zone.config.load_zone_miss();
            zone.loaded_record = None;
            zone.ramp_seen = crate::register_ramp::CameraRegisterFile::DEFAULTS;
        }
    }
}

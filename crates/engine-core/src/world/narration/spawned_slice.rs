//! The spawned-record slice runner: the field VM's per-frame walk over a
//! spawned P2 record's script slice (`World::run_spawned_record_slice`).

use super::*;

/// A placement slot, where its compass walk stood before the step and where
/// the step left it.
type GlideStep = (u8, (i16, i16), (i16, i16));

impl World {
    pub(super) fn run_spawned_record_slice(
        &mut self,
        tl: &mut legaia_engine_field::cutscene_timeline::CutsceneTimeline,
        modal: bool,
    ) -> bool {
        // The anti-hang cap counts frames on one PC. A context whose PC moves
        // is playing - retail has no cap on a script context at all, and a
        // record that loops on the player's input rides on until it comes
        // (`jouinb`'s rapids, P2[6..8], lap until a direction is held at a
        // landing; a counter over the whole ride cut it mid-lap and dropped
        // the rider at the lap's `MoveTo` seat).
        // The opening chain's generous cap stays a length bound: its legs end
        // on the hand-off or that cap (`PROLOGUE_TIMELINE_MAX_FRAMES`).
        let chain = tl.arms_prologue_handoff || self.cutscene.opening_chain_active;
        if tl.pc != tl.cap_pc && !chain {
            tl.cap_pc = tl.pc;
            tl.frames = 0;
        }
        tl.frames = tl.frames.saturating_add(1);
        // A context's first slice runs on the tick that installed it: the
        // spawn happens inside a game frame in retail (a trigger, a talk, a
        // record's `44`), and the walk reaches the new actor in that frame.
        let first_slice = !tl.stepped;
        tl.stepped = true;
        if first_slice && (tl.tile_dispatch_spawn || tl.held_from_install) && !tl.ahead_of_emitter {
            self.field_vm.spawn_held_player = true;
        }
        self.field_vm.slice_pad = tl.touch_pad.take().filter(|_| first_slice);
        // A spawned record's actor steps from the actor-list walk, once per
        // game frame (`FrameClock::script_slice_due`): between two game
        // frames its ops do not run and no park it sits in resumes, and the
        // vsync spends nothing of the anti-hang cap.
        // REF: FUN_8002519C, FUN_8003BDE0
        let due = first_slice || self.clock.script_slice_due();
        // The player's poked scene-bank clip plays one engine tick per
        // slice, parked or not - retail's clip tick runs every frame.
        // On the game-frame grid the countdown spends the frame step once a
        // game frame, as the cursor it stands in for advances
        // (`clip_end_ticks` counts vsyncs at one step each).
        let grid = self.clock.script_frame_delta();
        // Parks hand their landing to the next game frame only while the
        // game-tick clock runs; without it every tick is a frame.
        let grid_live = self.clock.game_tick_live;
        tl.player_clip_ticks = tl.player_clip_ticks.saturating_sub(u32::from(grid));
        tl.player_latch_lowered = false;
        self.cutscene.in_timeline = modal;
        self.field_vm.in_spawned_record_slice = true;
        self.field_vm.emitter_behind_stepping = tl.ahead_of_emitter;
        self.field_vm.first_slice_stepping = first_slice;
        self.field_vm.widget_behind_stepping =
            self.field_vm.widget_behind(tl.installed_tick, self.frame);
        let mut channels = std::mem::take(&mut self.field_vm.channels);
        // Host hooks resolve cross-context ids against the channel set while
        // one of these is executing; the live vector is moved out for the
        // borrow, so they read this copy (`World::channel_view`).
        // A crawl a kill freed since the set was last in the world.
        Self::release_crawl_parents(&mut self.cutscene.crawl_released, &mut channels);
        self.field_vm.stepping_view = channels.clone();
        let mut channel_pre_pos: Vec<(u16, u16)> = channels
            .iter()
            .map(|c| (c.ctx.world_x, c.ctx.world_z))
            .collect();
        // Cross-context channel handshake (`B3 <id> <bit>` = CFLAG_TST
        // against a spawned per-actor channel): the timeline PARKED here on a
        // prior tick. Retail's op-`0x33` arm holds the PC while the target's
        // bit is SET and advances once it is clear (`0x801DEE44`), so re-test
        // it before stepping - rather than the pre-handshake behaviour of
        // advancing past the wait by instruction width.
        if let Some(mut wait) = tl.channel_wait.take() {
            let flag_set =
                legaia_engine_field::field_channels::resolve_target(&channels, wait.target_id)
                    .map(|ci| channels[ci].ctx.flags & (1u32 << (wait.bit & 0x1F)) != 0);
            match flag_set {
                // Still waiting (the channel's bit is still up) and within the
                // park budget: hold the PC on the flag-test op another tick.
                _ if !due => {
                    tl.channel_wait = Some(wait);
                    self.field_vm.channels = channels;
                    self.field_vm.stepping_view.clear();
                    self.cutscene.in_timeline = false;
                    self.field_vm.in_spawned_record_slice = false;
                    tl.frames = tl.frames.saturating_sub(1);
                    return false;
                }
                Some(true) if wait.frames < CHANNEL_WAIT_PARK_TIMEOUT => {
                    wait.frames += 1;
                    tl.channel_wait = Some(wait);
                    self.field_vm.channels = channels;
                    self.field_vm.stepping_view.clear();
                    self.cutscene.in_timeline = false;
                    self.field_vm.in_spawned_record_slice = false;
                    return false;
                }
                // The channel dropped the flag (resume), the target is gone, or
                // the park timed out: step past the flag-test op by its encoded
                // width and let the timeline flow. (An extended flag-test is
                // `header 2 + 1 operand` = 3 bytes.)
                _ => {
                    let header_size = if tl.bytecode.get(tl.pc).copied().unwrap_or(0) & 0x80 != 0 {
                        2
                    } else {
                        1
                    };
                    tl.pc += header_size + 1;
                }
            }
        }
        // Player-channel (`0xF8`) arc park: the timeline is holding at a
        // `C3 F8` op while the player's scripted arc flies (retail halts the
        // caller with the player and the arc's watcher releases both on
        // landing). When no arc could start, the countdown armed by a
        // preceding `A2 F8 <move_id>` stands in for the playout instead. Either
        // way, once it clears, step PAST the op by its encoded width so the
        // record flows on to its trailing ops (the door records' terminal
        // `0x3F`).
        // REF: FUN_8003BDE0
        if let Some(width) = tl.player_wait.take() {
            tl.player_move_frames = tl.player_move_frames.saturating_sub(1);
            if tl.player_move_frames > 0 || self.player_script_arc_live() || !due {
                tl.player_wait = Some(width);
                self.field_vm.channels = channels;
                self.field_vm.stepping_view.clear();
                self.cutscene.in_timeline = false;
                self.field_vm.in_spawned_record_slice = false;
                return false;
            }
            tl.pc += width;
        }
        // A park whose leg landed on the last game frame resumes on this one,
        // and not on a vsync between the two.
        if let Some(resume_pc) = tl.park_landed {
            if grid == 0 {
                self.field_vm.channels = channels;
                self.field_vm.stepping_view.clear();
                self.cutscene.in_timeline = false;
                self.field_vm.in_spawned_record_slice = false;
                tl.frames = tl.frames.saturating_sub(1);
                return false;
            }
            tl.park_landed = None;
            tl.pc = resume_pc;
        }
        // Cross-context walk-to-tile park (`C7 <id> <tx> <tz> <mode>` = op
        // 0x47 against an NPC channel / the player anchor): retail saves the
        // yield-op pointer into the TARGET actor's `+0x94` and the per-frame
        // walk kernel (`FUN_8003774C` case 0x47) moves it toward the tile at
        // `0x80 >> (2 + (mode & 7))` per frame, resuming the parked record on
        // arrival. The NPC leg glides through the motion VM
        // (`tick_field_npc_motions` removes the leg on arrival); the player
        // leg steps here directly. The town01 Mei walk-on beat is the pinned
        // case: `C7 46 11 1B 33` / `C7 46 11 1A 33` walk Mei from her seat at
        // the Vahn's-house door into the conversation frame, and
        // `C7 F8 12 1A 33` walks the player to the beat's camera focus -
        // dropping these left Mei OFFSCREEN (top corner of the shot) for the
        // whole conversation.
        // REF: FUN_8003774C (case 0x47), FUN_8003BC08 (0x400 walk-bit tick)
        // The player's leg runs under the record, it does not park it:
        // retail's `C7 F8` arm advances past the op for every target
        // (`li s7,4` at `0x801DF030`) and the halt it raises on the caller
        // (`0x801DF034..0x801DF044`) does not stop the runner. A capture
        // reads the record already past the op on the frame the walk starts
        // (`town01`, `s3_rimelm_freeroam`: vsync 460 for a walk that lands
        // at 553). The record's next cross-context op on the player waits
        // on the player's halt bit, as behind a compass leg (`glide_hold`).
        let mut player_walk_landed = false;
        if let Some(mut walk) = tl.walk_wait.take() {
            walk.frames += 1;
            // The player's leg is stepped here, on the game-frame grid
            // (`0x80 * DAT_1F800393 / (4 << bits)` a frame).
            let landed = grid != 0
                && self.step_player_walk_leg(walk.target, walk.speed, grid, walk.approach);
            if landed {
                player_walk_landed = true;
            } else if walk.frames < WALK_PARK_TIMEOUT {
                // A leg in flight is playout, not a hang: it does not count
                // toward the anti-hang frame cap (`tower` P2[2]'s
                // `C7 F8 0D 45` covers ~7500 units at 4 a tick).
                tl.frames = tl.frames.saturating_sub(1);
                tl.walk_wait = Some(walk);
            } else {
                // Safety timeout: seat the player on the tile.
                self.seat_player_on_walk_leg_target(walk.target);
                player_walk_landed = true;
            }
        }
        // Player compass walk (`B7 F8 <b0> <b1>` / `C1 F8 ..`, ops `0x37` /
        // `0x41` against the player anchor): the walk kernel translates the
        // player in place, one speed unit per vsync, while the record runs on
        // past the op; the record's next cross-context op on the player
        // waits until the leg is spent (see the halted-target refusal below).
        //
        // Retail's kernel runs after the script in the record's actor tick
        // (`FUN_8003BC08`: runner at `0x8003BD34`, kernel at `0x8003BD50`),
        // so the leg spends its first unit on the frame the op arms it, and
        // a leg that lands frees the player for the script only on the next
        // frame. `glide_hold` carries that frame.
        // REF: FUN_8003774C (the 0x37 / 0x41 arm), FUN_8003BC08
        //
        // Every leg below advances on the game-frame grid: the kernel spends
        // the frame step `DAT_1F800393` once per game frame
        // (`lbu s2,0x393` at `0x80037864`, the spend at `0x80037A10` for
        // `0x38` and the `0x37` / `0x41` arm's), and nothing on the vsyncs
        // between ([`legaia_engine_vm::frame_clock::FrameClock::script_frame_delta`]).
        // A leg that lands keeps its actor held for the script through the
        // rest of that game frame; the hold drops on the next one.
        // REF: FUN_8003774C, FUN_8003BC08
        if grid > 0 {
            tl.player_landed_hold = false;
            tl.npc_landed_hold.clear();
        }
        if tl.finish_after_walk {
            self.field_vm.channels = channels;
            self.field_vm.stepping_view.clear();
            self.cutscene.in_timeline = false;
            self.field_vm.in_spawned_record_slice = false;
            if tl.walk_wait.is_none() {
                tl.finish_after_walk = false;
                tl.done = true;
                return true;
            }
            tl.frames = tl.frames.saturating_sub(1);
            return false;
        }
        let mut glide_hold = tl.player_landed_hold || tl.walk_wait.is_some();
        if player_walk_landed {
            tl.player_landed_hold = true;
            glide_hold = true;
        }
        let mut player_glide_landed = false;
        // This frame's leg step, which retail's kernel takes after the
        // slice (`FUN_8003BC08`: runner `0x8003BD34`, kernel `0x8003BD50`):
        // a seat the slice gives the player (`A3 F8`) lands under it, and
        // the step goes on from the seat.
        let mut player_glide_step: Option<(i16, i16)> = None;
        if let Some(mut glide) = tl.player_glide.take() {
            if grid == 0 {
                tl.player_glide = Some(glide);
            } else {
                glide.state.speed = grid;
                let at = |w: &Self| {
                    w.player_actor_slot
                        .and_then(|p| w.actors.get(usize::from(p)))
                        .map(|a| (a.move_state.world_x, a.move_state.world_z))
                };
                let before = at(self);
                let stepping = self.step_player_glide(&mut glide);
                if let (Some(b), Some(a)) = (before, at(self)) {
                    player_glide_step = Some((a.0.wrapping_sub(b.0), a.1.wrapping_sub(b.1)));
                }
                if stepping {
                    tl.player_glide = Some(glide);
                } else {
                    tl.player_landed_hold = true;
                    player_glide_landed = true;
                }
            }
            glide_hold = true;
        }
        // NPC compass walks (`B7 <id> ..` / `C1 <id> ..`): the same in-place
        // kernel against a placement. A leg that lands this frame keeps its
        // actor held for the script until the next one, like `glide_hold`.
        // REF: FUN_8003774C (the 0x37 / 0x41 arm), FUN_8003BC08
        let mut npc_glide_hold: Vec<u8> = tl.npc_landed_hold.clone();
        // NPC face legs this slice armed, stepped once it is done.
        let mut armed_faces: Vec<u8> = Vec::new();
        // The frame step the armed face legs' first frame spends. A helper
        // context's first slice off the game-frame grid stands for its game
        // frame (`due` above), and the targets tick after it in that frame's
        // walk: `edson` `P2[0]`'s first slice turns flats `7..14`
        // (`CC <id> 85`) and parks on its `C3 0C 0A` arc at `+0xF7`, and the
        // retail film has flat `12` clear of `0x400` and the arc running on
        // the next pass. Left for the next game frame, the landing held the
        // record a pass longer. The modal timeline a scene entry installs
        // runs its first slice in the load, with no walk after it in that
        // frame (`s1_newgame_field`'s system flags hold only so).
        // REF: FUN_8003BC08, FUN_8003774C
        let arm_step = if grid != 0 {
            grid
        } else if first_slice && !modal {
            u16::from(self.clock.frame_step.max(1))
        } else {
            0
        };
        // NPC face-at legs (`CC <id> 85|8E|8F ..`): the target's walk kernel
        // turns it toward the bind while the record runs on; the actor stays
        // held for the script until the leg's terminal frame, and on it.
        //
        // Each leg is its actor's: the walk kernel runs on the actor's own
        // node of the list `FUN_8002519C` walks, so a compass walk and a
        // face-at on two placements step in list order, and a turner ahead
        // of its walking bind reads where the bind stood last frame.
        // `tunnelc` `P2[14]` seats flat 15 with `A3 0F ..` (relinked to the
        // tail), walks it with `B7 0F ..` and turns flat 16 onto it with
        // `CC 10 85 12 00 0F`: retail's turn lands on `0x2D2`, the bearing
        // a frame behind the walker, where reading the walked position
        // overshot to `0x25D`.
        // REF: FUN_8002519C, FUN_8003BC08, FUN_8003774C (the 0x4C and 0x37 / 0x41 arms)
        enum Leg {
            Glide(legaia_engine_field::cutscene_timeline::TimelineNpcGlide),
            Face(legaia_engine_field::cutscene_timeline::TimelineNpcFace),
        }
        // Where each compass walk stepped below stood before its step, and
        // where the step left it.
        let mut glided_from: Vec<GlideStep> = Vec::new();
        // The face-at legs on the player stepped below, as they stood before
        // the step, with where the player stood.
        let mut faced_player: Vec<(
            u8,
            u16,
            legaia_engine_field::inline_dialogue::TalkFaceRamp,
            (i16, i16),
        )> = Vec::new();
        let mut legs: Vec<Leg> = std::mem::take(&mut tl.npc_glides)
            .into_iter()
            .map(Leg::Glide)
            .chain(std::mem::take(&mut tl.npc_faces).into_iter().map(Leg::Face))
            .collect();
        legs.sort_by_key(|leg| {
            self.actor_list_key(match leg {
                Leg::Glide(g) => g.slot,
                Leg::Face(f) => f.slot,
            })
        });
        for leg in legs {
            match leg {
                Leg::Glide(mut glide) => {
                    npc_glide_hold.push(glide.slot);
                    if grid == 0 {
                        tl.npc_glides.push(glide);
                        continue;
                    }
                    glide.state.speed = grid;
                    let slot = glide.slot;
                    let from = self.npcs.positions.get(&slot).copied();
                    if self.step_npc_glide(&mut glide) {
                        tl.npc_glides.push(glide);
                    } else {
                        tl.npc_landed_hold.push(slot);
                    }
                    if let Some(from) = from
                        && let Some(&to) = self.npcs.positions.get(&slot)
                    {
                        glided_from.push((slot, from, to));
                    }
                }
                Leg::Face(mut face) => {
                    npc_glide_hold.push(face.slot);
                    if grid == 0 {
                        tl.npc_faces.push(face);
                        continue;
                    }
                    // The record's own actor steps behind its slice, in one
                    // tick (runner `0x8003BD34`, kernel `0x8003BD50`), so a
                    // `4A` in the slice counts on the leg's `+0x54` first.
                    // REF: FUN_8003BC08, FUN_8003774C
                    if tl.interaction_slot == Some(face.slot) {
                        face.frames += 1;
                        armed_faces.push(face.slot);
                        tl.npc_faces.push(face);
                        continue;
                    }
                    face.frames += 1;
                    if face.ramp.program[4] == 0xF8
                        && let Some(at) = self.player_field_position()
                    {
                        let yaw = self.npcs.headings.get(&face.slot).copied().unwrap_or(0x800);
                        faced_player.push((face.slot, yaw as u16, face.ramp, at));
                    }
                    if !self.step_npc_face_leg_by(face.slot, &mut face.ramp, grid)
                        && face.frames < WALK_PARK_TIMEOUT
                    {
                        tl.npc_faces.push(face);
                    } else {
                        tl.npc_landed_hold.push(face.slot);
                    }
                }
            }
        }
        // NPC walk-to-tile legs (`C7 <id> ..`) run on the motion VM
        // (`tick_field_npc_motions` drops the leg on arrival); the actor stays
        // held for the script while its leg is live and on the landing frame.
        // REF: FUN_801DE840 (0x801DEFC0..0x801DF054)
        for slot in std::mem::take(&mut tl.npc_walks) {
            npc_glide_hold.push(slot);
            if self.npcs.motions.contains_key(&slot) {
                tl.npc_walks.push(slot);
            } else {
                // Landed on the last game frame's motion tick: held until
                // the next game frame, as the compass legs are.
                tl.npc_landed_hold.push(slot);
            }
        }
        // Rotate legs (`B8 <id> <dir> <budget>`, the player's included): the
        // in-place `0x38` RotateToAngle kernel, stepped while the record runs
        // on; the actor stays held for the script until the ramp snaps, and
        // on the snap frame.
        // REF: FUN_801DE840 (0x801DEE90..0x801DEF24), FUN_8003774C (case 0x38)
        // Any leg landing on the player clears the record's `+0x54` after
        // the slice (below), the compass and walk legs as the turns do: the
        // kernel's terminal stores run on the caller whenever the walked
        // actor is the player (`0x80038008..0x80038028`).
        let mut face_landed = player_walk_landed || player_glide_landed;
        for mut fw in std::mem::take(&mut tl.npc_facings) {
            match fw.slot {
                Some(slot) => npc_glide_hold.push(slot),
                None => glide_hold = true,
            }
            if grid == 0 || self.step_timeline_facing(&mut fw, grid) {
                tl.npc_facings.push(fw);
                continue;
            }
            match fw.slot {
                Some(slot) => tl.npc_landed_hold.push(slot),
                None => {
                    tl.player_landed_hold = true;
                    face_landed = true;
                }
            }
        }
        // Player end-latch spin (`AD F8 08`): held while the scene-bank clip
        // the record poked onto the player is still playing; retail's clip
        // tick latches `+0x62 & 0x100` on its last frame and the spin falls
        // through on the next visit.
        // REF: FUN_800204F8 (0x800206E4..0x8002072C)
        if let Some(width) = tl.player_clip_wait.take() {
            // The latch is what the spin reads. The countdown stands in only
            // for a clip that cannot raise it (none bound, held, reversed);
            // one left over from an earlier poke must not end a wait on the
            // clip playing now. `doman` `P2[27]` runs `AC F8 08` / `AD F8 08`
            // over the idle loop, and retail waits out that whole pass.
            if !self.player_clip_end_latched()
                && (tl.player_clip_ticks > 0 || self.player_clip_vsyncs_to_end().is_some())
            {
                tl.player_clip_wait = Some(width);
                self.field_vm.channels = channels;
                self.field_vm.stepping_view.clear();
                self.cutscene.in_timeline = false;
                self.field_vm.in_spawned_record_slice = false;
                tl.frames = tl.frames.saturating_sub(1);
                return false;
            }
            tl.pc += width;
        }
        // Player face-at (`CC F8 85|8E|8F <lo> <hi> <id>`): the walk kernel's
        // FaceTarget leg turns the player toward the named actor while the
        // record runs on past the acquire; see `CutsceneTimeline::player_face`.
        // Like a compass leg, it spends its first unit on the arming frame
        // and holds the player for the script through the frame it lands.
        // REF: FUN_8003774C (the 0x4C arm), FUN_8003BC08
        if let Some((mut ramp, frames)) = tl.player_face.take() {
            glide_hold = true;
            if grid > 0 && self.step_player_face_leg_by(&mut ramp, grid) {
                tl.player_landed_hold = true;
                face_landed = true;
            } else if frames < WALK_PARK_TIMEOUT {
                tl.player_face = Some((ramp, frames + u32::from(grid > 0)));
            } else {
                face_landed = true;
            }
        }
        if !due {
            tl.frames = tl.frames.saturating_sub(1);
        }
        {
            let mut host = FieldHostImpl { world: self };
            let mut budget = if due {
                CUTSCENE_TIMELINE_STEP_BUDGET
            } else {
                0
            };
            let mut slice_ops = 0u32;
            while budget > 0 {
                budget -= 1;
                let pc = tl.pc;
                host.world.note_record_op(
                    &channels,
                    tl.bytecode.get(pc..).unwrap_or(&[]),
                    slice_ops == 0,
                );
                slice_ops += 1;
                // Arrived at an inline narration block.
                //
                // Crawl (`op0 0x80`): retail spawns the roller as a CHILD
                // context (`FUN_80037174`) and keeps executing THIS parent
                // timeline, so the camera cuts / fades / waits authored after
                // the block play UNDER the scrolling text - for EVERY block,
                // the last included. (Pinned by the `map01` fly-in retail
                // capture: its last crawl's authored `4A` 600 + 330 tail runs
                // concurrent with the roller - the leg span only fits the
                // authored waits, leaving no room for a serialized roller.)
                // If a prior roller is still scrolling when a block is
                // reached, hold (don't stack rollers) until it drains, then
                // re-enter to open this one. Nothing holds the final pages:
                // the record's terminal SceneChange runs on under them.
                //
                // Title card (`op0 0x89`): the pages show simultaneously
                // while the parent CONTINUES; a card whose pages are blank
                // clears the overlay. Skip past the block either way.
                if let Some(site) = tl.narration_blocks.iter().find(|b| b.op_offset == pc) {
                    match site.kind {
                        legaia_scene_formats::cutscene_text::NarrationKind::Crawl => {
                            if host.world.cutscene_narration_active() {
                                tl.narration_pc = Some(pc);
                                tl.narration_pending_open = true;
                                break;
                            }
                            let site_end = site.end;
                            let pages = site.pages.clone();
                            // The `CC F8 E8` geometry seed the field VM runs
                            // immediately before the block (retail stores it
                            // into `*0x801C6EA4 +0x4C..+0x50`; a block with no
                            // seed op of its own reads the one left there).
                            if let Some(seed) = host
                                .world
                                .cutscene
                                .narration_seed
                                .config_op_before(&tl.bytecode, pc)
                            {
                                host.world.cutscene.narration_seed = seed;
                            }
                            // The arm halt-acquires the op's target and
                            // links the roller to it; the channel set is out
                            // of the world for the slice, so the bit lands on
                            // the slice's copy.
                            host.world.open_cutscene_narration_on(pages, site.target);
                            if let Some(ci) = Self::crawl_parent_channel(&channels, site.target) {
                                channels[ci].ctx.flags |= 0x400;
                            }
                            tl.narration_target = Some(site.target);
                            // Non-blocking: the roller scrolls on its own
                            // (`World::tick`); continue into the camera cuts.
                            tl.pc = site_end;
                            continue;
                        }
                        legaia_scene_formats::cutscene_text::NarrationKind::Card => {
                            let blank = site.pages.iter().all(|p| p.trim().is_empty());
                            host.world.cutscene.card = if blank {
                                None
                            } else {
                                Some(site.pages.clone())
                            };
                            let site_end = site.end;
                            // `CC F8 89 lo hi` is `4C 89` on the cutscene
                            // context: the pager's automatic press
                            // (`_DAT_80073F00 = s16`). The lines after it are a
                            // text segment the runner parks the record on
                            // (`FUN_80039B7C`), so the record waits while the
                            // box opens, types the lines and presses itself
                            // (`autorun_audio_timeline.lua` off
                            // `s1_newgame_field`: `map01`'s card holds its
                            // record 100 vsyncs, `opurud`'s blank page 20).
                            // The runner parks ANY engaged context on its
                            // text, so a helper's card holds its record as
                            // the modal timeline's does: `uru` `P2[36]`,
                            // which Tieg's talk spawns with `44 54`, carries
                            // five cards ahead of the box the player turns.
                            // REF: FUN_80039B7C
                            let auto = tl
                                .bytecode
                                .get(pc + 3..pc + 5)
                                .map_or(0, |b| i16::from_le_bytes([b[0], b[1]]));
                            let first_line = (pc + 5..site_end.min(tl.bytecode.len()))
                                .find(|&i| tl.bytecode[i] == 0x1F);
                            if auto > 0
                                && let Some(line) = first_line
                            {
                                // A card's lines load into the box the record
                                // left up, as any line does: a `0x24` box before
                                // the card (`dream` P2[2] and P2[4]) gives its
                                // rows to the card, and is not drawn on under it.
                                let held = tl.card_held_box.take().or_else(|| tl.held_box.take());
                                let mut panel =
                                    legaia_engine_field::inline_dialogue::HeldBox::next_line_panel(
                                        held,
                                        &tl.bytecode,
                                        line,
                                    );
                                panel.substitutions = host.world.dialog_substitutions(&tl.bytecode);
                                // The VM runs the ops between the press and
                                // the lines before the runner parks on them:
                                // a `4C E0` there formats the card's box.
                                // `noaru` `P2[31]`'s "Songi: Arrgghh!" card
                                // (`4C E0 00`, the instant-page latch) loads
                                // whole and waits its `120` from the next
                                // frame, pager states `2` then `0x19`.
                                // An op `0x4F` there seats its frame
                                // style and origin: `map01` `P2[38]` runs
                                // `4F 01 38 5A` between its press and its
                                // lines, `jouine` `P2[16]` a `4C E0 00` and
                                // then `4F 01 58 58`.
                                let mut at = pc + 5;
                                loop {
                                    if at + 3 <= line && tl.bytecode[at..at + 2] == [0x4C, 0xE0] {
                                        host.world.write_dialog_window_format(tl.bytecode[at + 2]);
                                        at += 3;
                                    } else if at + 4 <= line && tl.bytecode[at] == 0x4F {
                                        host.world.dialog.box_register.write(
                                            tl.bytecode[at + 1],
                                            tl.bytecode[at + 2],
                                            tl.bytecode[at + 3],
                                        );
                                        at += 4;
                                    } else {
                                        break;
                                    }
                                }
                                host.world.apply_dialog_window_format(&mut panel);
                                tl.card_pager = Some((panel, auto, site_end));
                                tl.pc = line;
                                break;
                            }
                            tl.pc = site_end;
                            continue;
                        }
                    }
                }
                // Retail dialog-SM transition test (`FUN_80039B7C`): an
                // in-bounds byte with `& 0x7F < 0x20` is a text-segment lead
                // (`0x1F`) or a terminator (`0x00..0x1E`), not an opcode. A
                // `0x1F` opens an inline dialog box over the record bytes and
                // parks the timeline at the segment (resumed by the pre-step
                // gate when the player dismisses it). A stray terminator the
                // flow lands on is consumed (skipped) - timeline records
                // continue with choreography ops after their conversation, so
                // ending here would drop the record's closing flag-sets.
                // Running OFF the record end falls through to the VM step
                // instead (its `Unknown` completes the timeline).
                if let Some(&text_byte) = tl.bytecode.get(pc)
                    && text_byte & 0x7F < 0x20
                {
                    if text_byte == 0x1F {
                        // Modal timeline or concurrent helper alike: the
                        // runner `FUN_80039B7C` parks ANY engaged context on
                        // its text segment and hands it to the shared dialog
                        // box (`+0x9C = 2`). A helper used to complete at its
                        // first segment instead, which dropped the rest of
                        // every op-`0x44` record with a line of text in it -
                        // town01 `P2[25]` (the FMV hand-off to town0b) and
                        // town0e `P2[5]` (the ending's hop to edteien).
                        //
                        // Resolve the record's `0xC1`/`0xC2`/`0xC4` name
                        // escapes, exactly as the prop-interaction panel
                        // does, or a name renders as an empty string.
                        let _ = modal;
                        // The next line loads into the pager (state `4` ->
                        // `5`), which takes over a held box's rows. A card
                        // is that same box, so its pages give way to the
                        // line; left up, the card would keep the field's pad
                        // neutral under a box that waits for the player.
                        // Both slots are taken: a held card left behind would
                        // be drawn again once this box closed.
                        let card_rows = tl.card_held_box.take();
                        let held = card_rows.or(tl.held_box.take());
                        let mut panel =
                            legaia_engine_field::inline_dialogue::HeldBox::next_line_panel(
                                held,
                                &tl.bytecode,
                                pc,
                            );
                        panel.substitutions = host.world.dialog_substitutions(&tl.bytecode);
                        host.world.apply_dialog_window_format(&mut panel);
                        host.world.seat_opening_pager_call(&mut panel);
                        // A touched placement's own record is the dialog SM's
                        // context: landing on text snaps it to the player.
                        // REF: FUN_80039B7C (`0x80039F38..0x80039F80`)
                        if let Some(slot) = tl.interaction_slot {
                            host.world.field_vm.channels = std::mem::take(&mut channels);
                            host.world.snap_talker_to_player(slot);
                            channels = std::mem::take(&mut host.world.field_vm.channels);
                        }
                        host.world.cutscene.card = None;
                        tl.dialog = Some(panel);
                        host.world.field_vm.dialog_claims += 1;
                        tl.dialog_claim = host.world.field_vm.dialog_claims;
                        break;
                    }
                    tl.pc = pc + 1;
                    continue;
                }
                let opcode_byte = tl.bytecode.get(pc).copied().unwrap_or(0);
                // A terminal SceneChange (`0x3F`) does NOT wait for a roller
                // still scrolling: the op's arm only builds the scene-change
                // packet (`FUN_8001FD44`), and a per-vsync capture of the
                // zero-input `opdeene` leg has the record execute its `3F`
                // with the 8-page Seru-history roller (`FUN_80037174`) three
                // pages short of retiring; the departing scene tears the
                // roller down with everything else.
                // A crawl's roller holds the player's halt bit for its whole
                // run: the `CC F8 80 N` spawn is a halt-acquire on its target
                // (`ori v0,v0,0x400` into the player's `+0x10` at
                // `0x801E1F24`), and the roller clears its parent's `0x400`
                // as it retires the last page. So `B3 F8 0A` - the halt-bit
                // test on the player - is how a record waits for its crawl:
                // `opurud`'s record sits on one before its `3F` until the
                // last page retires (per-vsync capture), while `opdeene`'s
                // carries none and changes scene under its roller.
                // REF: FUN_801DE840 (0x801E1ECC..0x801E1F58), FUN_80037174
                // The crawl's target is whichever context its op ran on: `vozz`
                // P2[17] opens Ozma's crawl on actor `0x06` and waits on
                // `B3 06 0A` until it retires.
                // A target the channel set carries holds the bit itself: the
                // roller's retirement clears it, and so does an explicit
                // `B2 <id> 0A` or a walk-kernel landing, as on retail's word.
                // The player keeps no such word in the port; its wait reads
                // the roller.
                let crawl_target = tl.narration_target.unwrap_or(0xF8);
                if opcode_byte == 0xB3
                    && tl.bytecode.get(pc + 1).copied() == Some(crawl_target)
                    && tl.bytecode.get(pc + 2) == Some(&0x0A)
                    && match Self::crawl_parent_channel(&channels, crawl_target) {
                        Some(ci) => channels[ci].ctx.is_halted(),
                        None => host.world.cutscene_narration_active(),
                    }
                {
                    tl.frames = tl.frames.saturating_sub(1);
                    break;
                }
                // Halted-target refusal: a cross-context op aimed at an actor
                // ANOTHER context holds in a walk / rotate / glide park waits
                // at the op and retries next frame. The park holds the
                // target's halt bit `0x400` until the kernel lands it, and
                // the dispatcher's prologue returns with the PC still on the
                // op for any target carrying `0x400` while the scene word
                // `*(_DAT_801C6EA4) + 8` is zero, unless the caller is the
                // system context `0xFB`. A spawned record's context is never
                // that one: `FUN_8003BDE0` stamps its global record index into
                // `+0x50` (`0x8003C094`); the `0xFB` this context carries is
                // the engine's stand-in. Without the refusal two records
                // walked the player at once: `dolk2` P2[15]'s
                // `C7 F8 46 4C 33` pulled against P2[12]'s `C7 F8 48 53 23`,
                // and the tug-of-war left the party inside the wall at tile
                // (66, 87).
                // REF: FUN_801DE840 (0x801DE90C..0x801DE944), FUN_8003BDE0
                let halted_target = opcode_byte & 0x80 != 0
                    && !host.world.field_vm.halted_elsewhere.is_empty()
                    && match vm::field::peek_extended(&tl.bytecode, pc) {
                        Some(0xF8) => host.world.field_vm.halted_elsewhere.contains(&None),
                        Some(t) => {
                            legaia_engine_field::field_channels::resolve_target(&channels, t)
                                .filter(|&ci| !channels[ci].object_bind)
                                .is_some_and(|ci| {
                                    host.world
                                        .field_vm
                                        .halted_elsewhere
                                        .contains(&Some(channels[ci].placement_index as u8))
                                })
                        }
                        None => false,
                    };
                // The player walk this context armed itself holds the player's
                // `0x400` the same way: the `0x37` / `0x41` arm advances the
                // record past the op (`s7 = 3` at `0x801DEEFC` for a player
                // target) and the next cross-context op on the player waits
                // for the leg to land - `map01`'s credits record sits on its
                // `B8 F8 82 08` at `+0x97` while the `C1 F8 03 C4` leg before
                // it walks Vahn. `32 <id> 0A` (the halt clear) is exempt
                // (`0x801DE8E0..0x801DE904`).
                // REF: FUN_801DE840 (0x801DEE90..0x801DEF1C)
                let own_glide_target = opcode_byte & 0x80 != 0
                    && !tl.player_halt_cleared
                    && (tl.player_glide.is_some() || glide_hold)
                    && vm::field::peek_extended(&tl.bytecode, pc) == Some(0xF8)
                    && !(opcode_byte & 0x7F == 0x32 && tl.bytecode.get(pc + 2) == Some(&0x0A));
                // The halt clear on the player drops the bit the leg holds
                // for the record (`CutsceneTimeline::player_halt_cleared`).
                if opcode_byte & 0x80 != 0
                    && opcode_byte & 0x7F == 0x32
                    && tl.bytecode.get(pc + 2) == Some(&0x0A)
                    && vm::field::peek_extended(&tl.bytecode, pc) == Some(0xF8)
                    && (tl.player_glide.is_some() || glide_hold)
                {
                    tl.player_halt_cleared = true;
                }
                // The NPC legs this context armed hold their actors the
                // same way (the `s7 = 3` advance is taken for every target).
                // That includes a walk-to-tile leg armed earlier in this same
                // slice (`tl.npc_walks`): `dolk2` P2[11] runs `C7 1F 46 5B 32`
                // then `B3 1F 0A` within one tick, and the halt-bit verify
                // must hold until Noa lands - stepping past it opened the
                // "Noa: Vahn..." box with Noa still walking through Vahn.
                // A rotate leg armed earlier in this slice (`B8 <id> <dir>
                // <budget>`) holds its actor too: the halt-acquire arm raises
                // the target's `0x400` for the ramp. `edteien` P2[1] runs
                // `B8 0A 82 0C` then `C1 0A 02 CB` in one tick; stepping past
                // the turn started the walk twelve vsyncs early.
                // REF: FUN_801DE840 (0x801DEE90..0x801DEF24, 0x801DE90C..0x801DE944)
                let own_npc_glide_target = opcode_byte & 0x80 != 0
                    && (!tl.npc_glides.is_empty()
                        || !tl.npc_walks.is_empty()
                        || !tl.npc_faces.is_empty()
                        || !tl.npc_facings.is_empty()
                        || !npc_glide_hold.is_empty())
                    && !(opcode_byte & 0x7F == 0x32 && tl.bytecode.get(pc + 2) == Some(&0x0A))
                    && vm::field::peek_extended(&tl.bytecode, pc)
                        .filter(|&t| t != 0xF8 && t != 0xFB)
                        .and_then(|t| {
                            legaia_engine_field::field_channels::resolve_target(&channels, t)
                        })
                        .filter(|&ci| !channels[ci].object_bind)
                        .is_some_and(|ci| {
                            let slot = channels[ci].placement_index as u8;
                            npc_glide_hold.contains(&slot)
                                || tl.npc_glides.iter().any(|g| g.slot == slot)
                                || tl.npc_walks.contains(&slot)
                                || tl.npc_faces.iter().any(|f| f.slot == slot)
                                || tl.npc_facings.iter().any(|f| f.slot == Some(slot))
                        });
                // A placed object's leg holds its halt bit the same way
                // (`World::arm_object_glide_leg` raises `0x400` on the
                // object's context and the kernel clears it as it lands), and
                // the dispatcher's refusal reads whichever actor the id
                // resolves to. `tunnelc` `P2[6]` walks the raft (object `3`)
                // and the player in pairs, `C1 03 00 82` then `C1 F8 00 82`:
                // retail's record stops on the next op aimed at `3`
                // (`+0xA5`, `+0x8F6`, `+0x90C`), ahead of the player's.
                // REF: FUN_801DE840 (0x801DE90C..0x801DE944)
                let own_object_leg_target = opcode_byte & 0x80 != 0
                    && !(opcode_byte & 0x7F == 0x32 && tl.bytecode.get(pc + 2) == Some(&0x0A))
                    && vm::field::peek_extended(&tl.bytecode, pc)
                        .filter(|&t| t != 0xF8 && t != 0xFB)
                        .and_then(|t| {
                            legaia_engine_field::field_channels::resolve_target(&channels, t)
                        })
                        .is_some_and(|ci| {
                            channels[ci].object_bind
                                && channels[ci].ctx.flags & 0x400 != 0
                                && host
                                    .world
                                    .field_vm
                                    .object_glide_legs
                                    .contains_key(&channels[ci].ctx.script_id)
                        });
                // Nor does it matter who armed the leg: a placement's spawn
                // section, or a record that ended, leaves it to the walk
                // kernel, and the bit it holds refuses this record too.
                // `geremi` `P1[15]` starts on `41 06 01`, one step along
                // `+X`, and the scene's opening beat `P2[1]` stands her with
                // `A3 21 E1 54`: retail seats her once the step has landed,
                // on `x` `12544`, where a seat ahead of it would carry on to
                // `12608`.
                // REF: FUN_801DE840 (0x801DE90C..0x801DE944), FUN_8003774C
                let standing_leg_target = opcode_byte & 0x80 != 0
                    && !(opcode_byte & 0x7F == 0x32 && tl.bytecode.get(pc + 2) == Some(&0x0A))
                    && vm::field::peek_extended(&tl.bytecode, pc)
                        .filter(|&t| t != 0xF8 && t != 0xFB)
                        .and_then(|t| {
                            legaia_engine_field::field_channels::resolve_target(&channels, t)
                        })
                        .filter(|&ci| !channels[ci].object_bind)
                        .and_then(|ci| u8::try_from(channels[ci].placement_index).ok())
                        .is_some_and(|slot| host.world.npc_standing_leg(slot));
                // The engaged actor's own leg in flight: as in the talk runner
                // (`InlineDialogue::own_turn`), plain ops run on, another
                // acquire on it waits, and `33 0A` spins on the bit the leg
                // holds. A `4A` counts on the leg's `+0x54` as well, so the
                // leg runs twice as fast under it.
                // REF: FUN_801DE840 (0x801DE88C, 0x801DEE2C), FUN_8003774C
                let own_acquire = tl.interaction_slot.and_then(|_| {
                    legaia_engine_field::inline_dialogue::TalkFaceRamp::from_own_acquire(
                        &tl.bytecode,
                        pc,
                    )
                });
                let engaged_leg = tl.interaction_slot.filter(|slot| {
                    npc_glide_hold.contains(slot)
                        || tl.npc_glides.iter().any(|g| g.slot == *slot)
                        || tl.npc_walks.contains(slot)
                        || tl.npc_facings.iter().any(|f| f.slot == Some(*slot))
                        || tl.npc_faces.iter().any(|f| f.slot == *slot)
                });
                // A player leg this record armed raises the caller's own bit
                // beside the player's, in every arm (`0x801DEF04..0x801DEF1C`,
                // `0x801E21B4..0x801E21CC`), and the landing clears both. So
                // an op aimed at the engaged actor by its id waits for the
                // player: `tunnelc` `P1[4]` (Xain) turns Vahn with
                // `CC F8 85 0C 00 0C` and starts his own clip behind it with
                // `AC 0C 07 .. A2 0C 2A`; retail stands on the `AC` until the
                // turn lands.
                // REF: FUN_801DE840 (0x801DE90C..0x801DE944, 0x801E21B4..0x801E21CC)
                let caller_held =
                    tl.interaction_slot.is_some() && (tl.player_glide.is_some() || glide_hold);
                let caller_leg_target = caller_held
                    && opcode_byte & 0x80 != 0
                    && !(opcode_byte & 0x7F == 0x32 && tl.bytecode.get(pc + 2) == Some(&0x0A))
                    && vm::field::peek_extended(&tl.bytecode, pc)
                        .and_then(|t| host.world.placement_slot_for_target(t))
                        .is_some_and(|slot| tl.interaction_slot == Some(slot));
                if engaged_leg.is_some() || caller_held {
                    if matches!(opcode_byte, 0x37 | 0x38 | 0x41 | 0x43 | 0x47)
                        || own_acquire.is_some()
                        || (opcode_byte == 0x33 && tl.bytecode.get(pc + 1) == Some(&0x0A))
                    {
                        tl.frames = tl.frames.saturating_sub(1);
                        break;
                    }
                    if engaged_leg.is_some() && opcode_byte == 0x4A {
                        let delta = host.world.clock.script_frame_delta();
                        let target = tl
                            .bytecode
                            .get(pc + 1..pc + 3)
                            .map_or(0, |t| u16::from_le_bytes([t[0], t[1]]));
                        let count = tl
                            .npc_glides
                            .iter_mut()
                            .find(|g| Some(g.slot) == engaged_leg)
                            .map(|g| &mut g.state.op_accum)
                            .or(tl
                                .npc_facings
                                .iter_mut()
                                .find(|f| f.slot == engaged_leg)
                                .map(|f| &mut f.state.op_accum))
                            .or(tl
                                .npc_faces
                                .iter_mut()
                                .find(|f| Some(f.slot) == engaged_leg)
                                .map(|f| &mut f.ramp.accum));
                        if let Some(count) = count {
                            tl.ctx.wait_accum = *count as i16;
                            *count = super::wait_on_leg_count(*count, delta, target);
                        }
                    }
                }
                if halted_target
                    || own_glide_target
                    || own_npc_glide_target
                    || own_object_leg_target
                    || standing_leg_target
                    || caller_leg_target
                {
                    tl.frames = tl.frames.saturating_sub(1);
                    break;
                }
                // Cross-context dispatch (`0x80`-bit ops): resolve the target
                // byte to a spawned per-actor channel (`ctx[+0x50] == target`,
                // retail `FUN_8003C83C`) and run the op against THAT context -
                // this is how the timeline cues the vignette actors. `0xF8`
                // (player anchor) / `0xFB` (system) keep the timeline's own
                // context (the player pokes route through host hooks).
                //
                // Partition-0 object contexts resolve too: the scene entry
                // spawns an object-bind channel per `.MAP` object script
                // (retail `FUN_8003A55C` writes the gate-0 trigger's flat
                // record index into `actor[+0x50]`), so the Mei beat's `0x01`
                // pokes land on the Vahn's-house door context. An id that
                // STILL matches no channel is skipped by its decoded width
                // instead: running it against the timeline's own ctx
                // corrupted the timeline (a `B1 <id> 00` set the timeline's
                // OWN busy bit, and the `CC <id> A0` busy-wait then hijacked
                // the caller PC into the record header).
                let target = vm::field::peek_extended(&tl.bytecode, pc).and_then(|t| {
                    legaia_engine_field::field_channels::resolve_target(&channels, t)
                        .map(|ci| (t, ci))
                });
                // A touch-resumed record runs on the touched actor's own
                // context, so its plain actor ops move that actor: `cave01`
                // P1[2], engaged by the walk-on `P2[9]`'s `B1 03 08`, closes a
                // quiz stop with `22 09`, `37 03 82`, `23 4F 42`, `22 0A`.
                // Stepped on the timeline's stand-in context they moved nothing
                // and Terra stayed put while her next stop's trigger fired.
                // REF: FUN_8003BC08, FUN_80039B7C, FUN_801DE840 (0x23, 0x22, 0x37 arms)
                let own_engaged = tl
                    .interaction_slot
                    .filter(|_| {
                        matches!(opcode_byte, 0x22 | 0x23 | 0x37 | 0x38 | 0x41 | 0x47)
                            || own_acquire.is_some()
                    })
                    .and_then(|slot| {
                        channels
                            .iter()
                            .position(|c| !c.object_bind && c.placement_index == usize::from(slot))
                    });
                let target = target.or(own_engaged.map(|ci| (0, ci)));
                // Where the op's operands start, past the target byte if any.
                let operands = pc + if opcode_byte & 0x80 != 0 { 2 } else { 1 };
                if target.is_none()
                    && let Some(t) = vm::field::peek_extended(&tl.bytecode, pc)
                    && t != 0xF8
                    && t != 0xFB
                    && let Ok(insn) = legaia_scene_formats::field_disasm::decode(&tl.bytecode, pc)
                {
                    if pc < tl.visited.len() {
                        tl.visited[pc] = true;
                    }
                    tl.pc = pc + insn.size;
                    continue;
                }
                // The VM prologue's busy gate (`0x801DE90C..0x801DE944`): a
                // cross-context op whose target carries the halt bit
                // `+0x10 & 0x400` returns the unadvanced PC, so the record
                // waits there. An NPC halt-acquire (`C3 <id> 0/1 ..`, the
                // scripted arc) raises that bit on its target until the arc's
                // release helper `0x801D5D60` lands it; the acquire itself
                // advances, and the record parks at its next op aimed at the
                // arced actor. `eddoman` P2[7] arcs placement `0x16` over 36
                // frames (`C3 16 01 68 63 46 00 24 00`) and then verifies it
                // with `B3 16 0A`: holding there is what keeps its white flash
                // up as long as the retail film does. The halt clear
                // `32 <id> 0A` is exempt (`0x801DE8E0..0x801DE904`) and lowers
                // the bit while the arc flies on, so the ops after it run
                // mid-flight: `edson` P2[0] clears both Seru arcs
                // (`B2 0C 0A`, `B2 0D 0A`) and re-stages them at once, and
                // its aerial shot lasts the camera glide, not the arcs.
                // REF: FUN_801DE840 (0x801DE90C..0x801DE944), FUN_801D5D60
                // A CLUT-cell fade's halt-acquire (`CC <id> 61 .. <frames>`)
                // holds its target the same way until the fade has run its
                // frames ([`crate::world::ClutFadeHolder`]).
                // REF: FUN_801DE840 (0x801E1B9C..0x801E1C58), FUN_801E4794
                if let Some((_, ci)) = target {
                    use crate::world::ClutFadeHolder;
                    let key = channels[ci].placement_index;
                    let holder = if channels[ci].object_bind {
                        u16::try_from(key).ok().map(ClutFadeHolder::Object)
                    } else {
                        u8::try_from(key).ok().map(ClutFadeHolder::Npc)
                    };
                    if let Some(h) = holder {
                        if opcode_byte & 0x7F == 0x32 && tl.bytecode.get(pc + 2) == Some(&0x0A) {
                            host.world.clear_clut_fade_hold(h);
                        } else if host.world.clut_fade_holds(h) {
                            tl.frames = tl.frames.saturating_sub(1);
                            break;
                        }
                    }
                }
                if let Some((_, ci)) = target
                    && !channels[ci].object_bind
                    && let Ok(slot) = u8::try_from(channels[ci].placement_index)
                {
                    let arced =
                        legaia_engine_field::field_script_actor_state::ScriptActorRef::Npc(slot);
                    if opcode_byte & 0x7F == 0x32 && tl.bytecode.get(pc + 2) == Some(&0x0A) {
                        host.world.clear_script_arc_halt(arced);
                    } else if host.world.script_arc_halts(arced) {
                        tl.frames = tl.frames.saturating_sub(1);
                        break;
                    }
                }
                // An NPC end-latch spin (`AD <id> 08`) re-tests on game frames
                // only. The placement's anim tick latches `+0x62 & 0x100`
                // after the record's script slice (the placements tick on
                // `_DAT_8007C354`, behind the records on `_DAT_8007C34C`), so
                // the record sees the latch on the next game frame, never on a
                // vsync between two. A per-vsync capture of `opdeene` `P2[18]`
                // holds its spins on flat 5 for `27` / `57` / `27` vsyncs at
                // step `3`, each ending on a game frame.
                // REF: FUN_8003BC08 (0x8003BDC4), FUN_800204F8, FUN_8002519C
                if grid == 0
                    && grid_live
                    && opcode_byte == 0xAD
                    && tl.bytecode.get(pc + 2) == Some(&8)
                    && target.is_some_and(|(_, ci)| {
                        !channels[ci].object_bind
                            && host
                                .world
                                .npc_clip_cursor_bound(channels[ci].placement_index as u8)
                    })
                {
                    tl.frames = tl.frames.saturating_sub(1);
                    break;
                }
                // Player-anchor channel (`0xF8`) ExecMove / halt-acquire
                // completion model. Retail resolves `0xF8` to the live player
                // object (`_DAT_8007C364`, the `FUN_8003C83C` special-target
                // arm) - not a spawned channel - so `resolve_target` keeps its
                // `None` contract, and the two ops the door-cutscene records
                // drive the player with are modelled here instead of falling
                // through to the timeline's own ctx:
                //
                // - `A2 F8 <move_id>` (op 0x22 ExecMove): retail pokes the
                //   move-table clip onto the player and lets it play out over
                //   the following frames. Emit the same `ExecMove` field
                //   event and arm a short completion countdown standing in
                //   for the playout.
                // - `C3 F8 <sub> …` (op 0x43 sub-0/1/A/B halt-acquire):
                //   retail halts the caller and state-resumes it at the
                //   operand s16 once the player move completes. That resume
                //   PC points BACKWARD into the poke loop (jou `P2[5]`:
                //   `C3 F8 00 5E E2 50` at `+0x60` resumes at `+0x50`), so
                //   taking the VM's yield here spins the timeline until the
                //   frame cap kills it WITHOUT the trailing `0x3F` scene
                //   change. Instead PARK at the op until the armed countdown
                //   drains (the pre-step gate above), then step PAST it by
                //   encoded width - the completion side of the handshake. A
                //   halt-acquire with no move in flight completes at once.
                //   (The op-0x38 halt-acquire variant resumes FORWARD at its
                //   post-instruction PC, so its yield is already
                //   completion-shaped and needs no special case.)
                // REF: FUN_8003C83C
                // REF: FUN_8003BDE0
                // Cross-context walk-to-tile yield (`C7 <id|F8> <tx> <tz>
                // <mode>`): retail parks the record and the walk kernel
                // (`FUN_8003774C` case 0x47) moves the TARGET toward the tile
                // in place. Arm the walk + park; the pre-step gate resumes
                // past the op on arrival. The despawn form (tile 127,127)
                // seats instantly - walking to the off-map box is invisible.
                // REF: FUN_8003774C (case 0x47)
                if opcode_byte & 0x7F == 0x47
                    && (opcode_byte & 0x80 != 0 || own_engaged.is_some())
                    && let (Some(&b0), Some(&b1), Some(&b2)) = (
                        tl.bytecode.get(operands),
                        tl.bytecode.get(operands + 1),
                        tl.bytecode.get(operands + 2),
                    )
                {
                    let ext = vm::field::peek_extended(&tl.bytecode, pc);
                    let decode = |b: u8| -> i16 {
                        i16::from(b & 0x7F) * 0x80 + 0x40 + if b & 0x80 != 0 { 0x40 } else { 0 }
                    };
                    let (tx, tz) = (decode(b0), decode(b1));
                    let speed = crate::world::field_npc_walk_step_speed(0x80, b2 & 7);
                    let parked_sentinel = (b0 & 0x7F, b1 & 0x7F)
                        == legaia_engine_field::man_field_scripts::PARKED_SENTINEL_TILE;
                    let walk_slot: Option<Option<u8>> = if ext == Some(0xF8) {
                        Some(None) // player anchor
                    } else if let Some((_, ci)) = target {
                        (!channels[ci].object_bind)
                            .then_some(Some(channels[ci].placement_index as u8))
                    } else {
                        None
                    };
                    if let Some(slot) = walk_slot {
                        if pc < tl.visited.len() {
                            tl.visited[pc] = true;
                        }
                        if let Some(s) = slot {
                            if let Some((_, ci)) = target {
                                // An actor nothing has moved yet walks from
                                // where its context was seated, as the compass
                                // walk below does: `deroa`'s moving block
                                // (flat 15) stands on its spawn seat until
                                // a record's `C7 0F 3A 66 31`, and without the
                                // seat it stood on the far tile at once and
                                // the record never waited for it.
                                // REF: FUN_8003774C (case 0x47)
                                host.world.npcs.positions.entry(s).or_insert((
                                    channels[ci].ctx.world_x as i16,
                                    channels[ci].ctx.world_z as i16,
                                ));
                                channels[ci].ctx.world_x = tx as u16;
                                channels[ci].ctx.world_z = tz as u16;
                            }
                            if parked_sentinel {
                                // Despawn: seat at the hide box, no playout.
                                host.world.npcs.positions.insert(
                                    s,
                                    (
                                        legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ,
                                        legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ,
                                    ),
                                );
                                tl.pc = operands + 3;
                                continue;
                            }
                            if host.world.start_field_npc_motion(s, tx, tz) {
                                if let Some(m) = host.world.npcs.motions.get_mut(&s) {
                                    m.state.speed = speed;
                                    // The mode byte's high nibble picks the
                                    // walk kernel's approach (`srl a1,a1,0x4`
                                    // at `0x80037BEC`).
                                    m.state.approach = b2 >> 4;
                                }
                                host.world.step_npc_motion_armed_behind_walk(s);
                                // The record runs on past the walk (`li s7,4`
                                // in the delay slot at `0x801DF030`), the
                                // player's as well as an NPC's.
                                tl.npc_walks.retain(|&w| w != s);
                                tl.npc_walks.push(s);
                                tl.pc = operands + 3;
                                continue;
                            } else {
                                // No surfaced live position to glide from:
                                // seat directly (the pre-park fallback).
                                host.world.npcs.positions.insert(s, (tx, tz));
                                tl.pc = operands + 3;
                                continue;
                            }
                        } else if parked_sentinel {
                            tl.pc = operands + 3;
                            continue;
                        }
                        // The kernel takes the player's first step in the
                        // frame that armed the leg, after the script slice;
                        // the record runs on past the op.
                        if pc < tl.visited.len() {
                            tl.visited[pc] = true;
                        }
                        tl.pc = operands + 3;
                        glide_hold = true;
                        if grid > 0
                            && grid_live
                            && host
                                .world
                                .step_player_walk_leg((tx, tz), speed, grid, b2 >> 4)
                        {
                            // A leg that lands on the frame that armed it
                            // clears the caller's halt and `+0x54` after the
                            // slice, as any landing does: a `4A` the record
                            // ran on into loses this frame's count.
                            // `tunnelc` `P2[5]` walks the player onto the
                            // tile he stands on (`C7 F8 37 11 33`) and its
                            // `4A 2D` holds `46` vsyncs on retail, not `44`.
                            // REF: FUN_8003774C (0x80037FF8..0x80038028)
                            tl.player_landed_hold = true;
                            face_landed = true;
                        } else {
                            tl.player_halt_cleared = false;
                            tl.walk_wait =
                                Some(legaia_engine_field::cutscene_timeline::TimelineWalk {
                                    slot,
                                    target: (tx, tz),
                                    resume_pc: operands + 3,
                                    speed,
                                    approach: b2 >> 4,
                                    frames: 0,
                                });
                        }
                        continue;
                    }
                }
                // Halt clear on an NPC (`B2 <id> 0A`, op 0x32 bit 10): the
                // actor tick runs the walk kernel only while `+0x10 & 0x400`
                // is up (`FUN_8003BC08`), so clearing the bit ends whatever
                // leg this context armed on it, where it stands. `opdeene`
                // cuts the two Seru's `C1` legs this way before their next
                // beat; leaving them running held every later op on both
                // actors for the rest of the legs.
                // REF: FUN_8003BC08, FUN_8003774C
                if opcode_byte == 0xB2
                    && tl.bytecode.get(pc + 2) == Some(&0x0A)
                    && let Some((_, ci)) = target
                    && !channels[ci].object_bind
                {
                    let slot = channels[ci].placement_index as u8;
                    tl.npc_glides.retain(|g| g.slot != slot);
                    tl.npc_facings.retain(|f| f.slot != Some(slot));
                    tl.npc_faces.retain(|f| f.slot != slot);
                    if tl.npc_walks.contains(&slot) {
                        tl.npc_walks.retain(|&w| w != slot);
                        host.world.npcs.motions.remove(&slot);
                    }
                    npc_glide_hold.retain(|&s| s != slot);
                }
                // Cross-context compass walk on an NPC (`B7 <id> <b0> <b1>` /
                // `C1 <id> ..` = op 0x37 / 0x41 against a placement channel):
                // retail's arm seats the op on the target's `+0x94`, raises
                // its `0x400` and advances the record past the op - the same
                // `s7 = 3` exit the player target takes - so arm the leg and
                // run on; the record's next op on this actor waits for it
                // (the refusal above). The leg replaces any walk the actor
                // had in flight: retail overwrites `+0x94`. Dropping it left
                // bylon's Maya at the top of the shrine stairs, out of frame,
                // for her whole first conversation.
                // REF: FUN_801DE840 (0x801DEE90..0x801DEF1C), FUN_8003774C (the 0x37 / 0x41 arm)
                if matches!(opcode_byte & 0x7F, 0x37 | 0x41)
                    && (opcode_byte & 0x80 != 0 || own_engaged.is_some())
                    && let (Some(&body0), Some(&body1)) =
                        (tl.bytecode.get(operands), tl.bytecode.get(operands + 1))
                    && let Some((_, ci)) = target
                    && !channels[ci].object_bind
                {
                    let slot = channels[ci].placement_index as u8;
                    if pc < tl.visited.len() {
                        tl.visited[pc] = true;
                    }
                    host.world.npcs.motions.remove(&slot);
                    // An actor nothing has moved yet stands where its context
                    // was seated (retail's kernel walks the live `+0x14` /
                    // `+0x18`, which the spawn wrote). Without the seat the
                    // leg had no start and was dropped: `opdeene`'s vignette
                    // actor `0x05` never took its `C1 05 00 C4` step.
                    host.world.npcs.positions.entry(slot).or_insert((
                        channels[ci].ctx.world_x as i16,
                        channels[ci].ctx.world_z as i16,
                    ));
                    let mut glide = legaia_engine_field::cutscene_timeline::TimelineNpcGlide {
                        slot,
                        state: legaia_engine_motion_vm::motion_vm::MotionState {
                            speed: 1,
                            ..Default::default()
                        },
                        body0,
                        body1,
                        rate: if opcode_byte & 0x7F == 0x37 {
                            0x80
                        } else {
                            0x40
                        },
                        frames: 0,
                    };
                    // Retail's kernel runs after the script in the same actor
                    // tick, so the leg spends its first unit on the arming
                    // frame (the player arm does the same).
                    tl.npc_glides.retain(|g| g.slot != slot);
                    glide.state.speed = grid;
                    let from = host.world.npcs.positions.get(&slot).copied();
                    if grid == 0 || host.world.step_npc_glide(&mut glide) {
                        tl.npc_glides.push(glide);
                    } else {
                        tl.npc_landed_hold.push(slot);
                    }
                    if grid != 0
                        && let Some(from) = from
                        && let Some(&to) = host.world.npcs.positions.get(&slot)
                    {
                        glided_from.push((slot, from, to));
                    }
                    npc_glide_hold.push(slot);
                    tl.pc = operands + 2;
                    continue;
                }
                // The same arm on a placed object (`taiku2`'s `P2[0]` walks
                // its sky dome, record 20, with `C1 14 84 4A` as the shot
                // starts): the op seats on the object actor's `+0x94` under
                // its halt bit, and the record runs on.
                // REF: FUN_801DE840 (0x801DEE90..0x801DEF1C), FUN_8003774C (the 0x37 / 0x41 arm)
                if opcode_byte & 0x80 != 0
                    && let Some(leg) =
                        super::field_channels::compass_walk_operands(&tl.bytecode, pc)
                    && let Some((_, ci)) = target
                    && channels[ci].object_bind
                {
                    if pc < tl.visited.len() {
                        tl.visited[pc] = true;
                    }
                    channels[ci].ctx.flags |= 0x400;
                    let record = channels[ci].ctx.script_id;
                    host.world.arm_object_glide_leg(record, leg);
                    tl.pc = pc + 4;
                    continue;
                }
                // Cross-context facing op (`B8 <id> <op0> <op1>` = op 0x38
                // CAM_CFG against a spawned NPC channel).
                //
                // - Simple path (`op1 & 0x7F == 0`): retail copies the
                //   compass-LUT entry `0x80073F04 + (op0 & 0xF) * 2` straight
                //   into the target's `+0x26` - an instant scripted pose.
                // - Budget path: the halt-acquire arm parks the record and
                //   the op bytes run in place as the walk kernel's `0x38`
                //   RotateToAngle leg - a linear ramp at the op's own
                //   `arc / budget` rate with an exact terminal compass snap
                //   (the town01 Mei dinner beat authors seven of these at
                //   budgets 0x12..0x20). The record runs on past the op.
                // REF: FUN_801DE840 (case 0x38), FUN_8003774C (case 0x38)
                //
                // The player (`B8 F8 ..`, `FUN_8003C83C` resolving `0xF8` to
                // the player object) takes both paths the same way, on its
                // own heading - every story beat turns the hero with these.
                let facing_target = match target {
                    Some((_, ci)) if !channels[ci].object_bind => {
                        Some(Some(channels[ci].placement_index as u8))
                    }
                    None if vm::field::peek_extended(&tl.bytecode, pc) == Some(0xF8) => Some(None),
                    _ => None,
                };
                if opcode_byte & 0x7F == 0x38
                    && (opcode_byte & 0x80 != 0 || own_engaged.is_some())
                    && let (Some(&op0), Some(&op1)) =
                        (tl.bytecode.get(operands), tl.bytecode.get(operands + 1))
                    && let Some(slot) = facing_target
                {
                    if pc < tl.visited.len() {
                        tl.visited[pc] = true;
                    }
                    if op1 & 0x7F == 0 {
                        if let Some(h) =
                            legaia_engine_field::man_field_scripts::facing_index_to_engine_heading(
                                op0 & 0xF,
                            )
                        {
                            host.world.set_timeline_facing(slot, h);
                        }
                        tl.pc = operands + 2;
                        continue;
                    }
                    // Seed from the target's live heading (retail reads the
                    // live `+0x26`); a never-posed NPC stands at the retail
                    // spawn default 0 = engine 0x800.
                    let cur = host.world.timeline_facing(slot).unwrap_or(0x800);
                    let leg = legaia_engine_field::cutscene_timeline::TimelineFacing {
                        slot,
                        state: legaia_engine_motion_vm::motion_vm::MotionState {
                            yaw: (cur as u16) & 0x0FFF,
                            // The timeline ticks once per retail display
                            // frame, so speed 1 maps the operand budget 1:1
                            // to parked ticks (retail consumes the same
                            // budget at `_DAT_1F800393` per actor tick).
                            speed: 1,
                            ..Default::default()
                        },
                        program: [0x38, op0, op1],
                        frames: 0,
                    };
                    // The turn plays out while the record runs on, for every
                    // target (`li s7,3` in the delay slot at `0x801DEEFC`). A
                    // player target also raises the caller's `0x400`, which
                    // only ops aimed at it refuse. The placements tick after
                    // the spawned records, so on the game-frame grid the
                    // kernel takes the turn's first frame in the frame that
                    // armed it, as it does a walk's.
                    tl.npc_facings.retain(|f| f.slot != slot);
                    let mut leg = leg;
                    let live =
                        !(grid > 0 && grid_live) || host.world.step_timeline_facing(&mut leg, grid);
                    if live {
                        tl.npc_facings.push(leg);
                    }
                    match slot {
                        Some(npc) => {
                            npc_glide_hold.push(npc);
                            if !live {
                                tl.npc_landed_hold.push(npc);
                            }
                        }
                        None => {
                            tl.ctx.flags |= 0x400;
                            tl.player_halt_cleared = false;
                            glide_hold = true;
                            if !live {
                                tl.player_landed_hold = true;
                                face_landed = true;
                            }
                        }
                    }
                    tl.pc = operands + 2;
                    continue;
                }
                // Halt-acquire of an NPC (`CC <id> 85|8E|8F <lo> <hi> <bind>`
                // against a placement channel): the target turns to face the
                // bind over the op's budget while the record runs on past the
                // op (`CutsceneTimeline::npc_faces`). Run as a plain
                // halt-acquire on the channel context, it set a flag and
                // nothing turned: Noa and Gala faced wherever their last
                // walk left them through every "turns to Vahn" beat.
                // REF: FUN_801DE840 (0x801E2148..0x801E21DC)
                if let Some((_, ci)) = target
                    && !channels[ci].object_bind
                    && let Some(ramp) = own_acquire.or_else(|| {
                        legaia_engine_field::inline_dialogue::TalkFaceRamp::from_npc_acquire(
                            &tl.bytecode,
                            pc,
                        )
                        .map(|(_, ramp)| ramp)
                    })
                {
                    if pc < tl.visited.len() {
                        tl.visited[pc] = true;
                    }
                    let slot = channels[ci].placement_index as u8;
                    host.world.npcs.positions.entry(slot).or_insert((
                        channels[ci].ctx.world_x as i16,
                        channels[ci].ctx.world_z as i16,
                    ));
                    // The kernel runs in the target's own actor tick, which
                    // follows the spawned record's on the list (a spawned
                    // context goes in ahead of the placements), so the leg
                    // takes its first frame once this slice is done
                    // (`armed_faces` below) and aims at where the rest of the
                    // slice put the bind: `urudre2`'s Jette beat turns Jette
                    // and the baby to the King (`CC 23 85 00 00 22`) before
                    // the King's own seat `A3 22 6F 54`, and aimed at once
                    // they faced his park seat (heading `218` against
                    // retail's `5120`).
                    let face = legaia_engine_field::cutscene_timeline::TimelineNpcFace {
                        slot,
                        ramp,
                        frames: 1,
                    };
                    tl.npc_faces.retain(|f| f.slot != slot);
                    tl.npc_facings.retain(|f| f.slot != Some(slot));
                    tl.npc_faces.push(face);
                    if arm_step != 0 {
                        armed_faces.push(slot);
                    }
                    npc_glide_hold.push(slot);
                    // The plain form carries no target byte.
                    tl.pc = pc + if own_acquire.is_some() { 5 } else { 6 };
                    continue;
                }
                if vm::field::peek_extended(&tl.bytecode, pc) == Some(0xF8) {
                    let op = opcode_byte & 0x7F;
                    // `AB F8 <bit>` / `AC F8 <bit>`: the bit is the player's
                    // `+0x62` - the clamp a one-shot gesture raises before its
                    // `A2 F8 <id>` - which the player's clip tick reads. The
                    // op still runs below as before; the end-latch wait
                    // (`AD F8 08`) keeps its clip-length countdown.
                    // REF: FUN_8003C83C, FUN_801DE840 (ops 0x2B / 0x2C)
                    if matches!(op, 0x2B | 0x2C)
                        && let Some(&bit) = tl.bytecode.get(pc + 2)
                    {
                        host.world.player_clip_flag_op(op == 0x2B, bit);
                        if bit == 8 {
                            tl.player_latch_lowered = op == 0x2C;
                            // With the clip's own countdown spent, the latch
                            // the spin waits for is the next one the cursor
                            // reaches. The double nod of a Yes answer plays
                            // clip `4` to its clamp, lets the clamp go for
                            // `4A 03` (the cursor wraps), raises it again and
                            // spins on the second pass.
                            if op == 0x2C && tl.player_clip_ticks == 0 {
                                tl.player_clip_ticks =
                                    host.world.player_clip_vsyncs_to_end().unwrap_or(0);
                            }
                        }
                    }
                    // Halt-acquire of the player (`CC F8 85|8E|8F`): the
                    // player turns to face the op's actor bind, and the record
                    // runs on (`CutsceneTimeline::player_face`). `jouine` `P2[5]`
                    // turns Vahn toward Cort this way before the evolved-Cort
                    // fight; stepped as a plain halt on the record's own
                    // context, the player kept facing the camera.
                    // REF: FUN_801DE840 (0x801E2148..0x801E21DC)
                    if let Some(mut ramp) =
                        legaia_engine_field::inline_dialogue::TalkFaceRamp::from_acquire(
                            &tl.bytecode,
                            pc,
                        )
                    {
                        if pc < tl.visited.len() {
                            tl.visited[pc] = true;
                        }
                        tl.pc = pc + 6;
                        tl.ctx.flags |= 0x400;
                        tl.player_halt_cleared = false;
                        glide_hold = true;
                        let landed = if grid_live {
                            grid > 0 && host.world.step_player_face_leg_by(&mut ramp, grid)
                        } else {
                            host.world.step_player_face_leg(&mut ramp)
                        };
                        if landed {
                            tl.player_landed_hold = true;
                            face_landed = true;
                        } else {
                            tl.player_face = Some((ramp, 1));
                        }
                        continue;
                    }
                    // Player seats (`A3 F8 x z` MOVE_TO, `CC F8 51 x z ..`
                    // NPC-run): `FUN_8003C83C` resolves `0xF8` to the player
                    // object, so the op runs with the PLAYER as its context
                    // and takes the player arm (`0x801DEC7C` compares the
                    // context pointer against `_DAT_8007C364`). Stepping
                    // them on the record's own context instead dropped the
                    // seat: `urudre1` `P2[1]` walks the player to (97,8) for
                    // the shot and closes with `A3 F8 60 0D`, and without it
                    // free roam resumed on a tile no direction leaves.
                    // REF: FUN_8003C83C, FUN_801DE840 (0x23 / 4C 51 arms)
                    if op == 0x23
                        || (op == 0x4C
                            && matches!(tl.bytecode.get(pc + 2), Some(&0x51) | Some(&0xE3)))
                    {
                        let mut player_ctx = legaia_engine_vm::field::FieldCtx {
                            script_id: 0xF8,
                            flags: 0x0100_0000,
                            ..Default::default()
                        };
                        let r = vm::field::step(&mut host, &mut player_ctx, &tl.bytecode, pc);
                        // The `4C E3` copy lands the source's height as it
                        // is (`0x801E3134`): no floor sample after it.
                        let copy = op == 0x4C && tl.bytecode.get(pc + 2) == Some(&0xE3);
                        if let FieldStepResult::Advance { next_pc } = r {
                            // A leg in flight steps on from the seat: the
                            // kernel's step this frame comes after the slice.
                            // `deroa` `P2[9]` seats Vahn with `A3 F8 0F 75`
                            // under its `C1 F8 00 54` leg and the retail film
                            // has him a step past the seat on that frame.
                            if op == 0x23
                                && let Some((dx, dz)) = player_glide_step.take()
                                && let Some(slot) = host.world.player_actor_slot
                                && let Some(a) = host.world.actors.get_mut(slot as usize)
                            {
                                a.move_state.world_x = a.move_state.world_x.wrapping_add(dx);
                                a.move_state.world_z = a.move_state.world_z.wrapping_add(dz);
                            }
                            // Both seats' floor gates (`0x801DEC28..0x801DEC68`,
                            // `0x801E1904..0x801E1934`) skip an actor under the
                            // script-held height `0x20000000`: the player keeps
                            // the `-(+0x8E)` a `4C 42` sub-2 pinned. `deroa`
                            // `P2[9]` seats Vahn with `CC F8 51 8F 73 ..` right
                            // after `CC F8 42 4C FF`, and retail's film holds
                            // him at `Y = 180` on the seat's frame.
                            let held = crate::world::field_loop::PLAYER_Y_FROM_8E;
                            if !copy
                                && let Some(slot) = host.world.player_actor_slot
                                && let Some(actor) = host.world.actors.get(slot as usize)
                                && actor.move_state.flags & held == 0
                            {
                                let (x, z) = (actor.move_state.world_x, actor.move_state.world_z);
                                let y = host
                                    .world
                                    .sample_field_floor_height(i32::from(x), i32::from(z))
                                    as i16;
                                if let Some(a) = host.world.actors.get_mut(slot as usize) {
                                    a.move_state.world_y = y;
                                }
                            }
                            if pc < tl.visited.len() {
                                tl.visited[pc] = true;
                            }
                            tl.pc = next_pc;
                            continue;
                        }
                    }
                    // `CC F8 C0`: the player's clip starts at a random frame,
                    // one `rand()` drawn (arm `0x801E260C` on `s5`, the
                    // player object).
                    // REF: FUN_801DE840 (`0x801E260C..0x801E2670`)
                    if op == 0x4C && tl.bytecode.get(pc + 2) == Some(&0xC0) {
                        host.world.randomize_player_clip_phase();
                        if pc < tl.visited.len() {
                            tl.visited[pc] = true;
                        }
                        tl.pc = pc + 3;
                        continue;
                    }
                    // The player's box test (`CD F8 x0 z0 x1 z1 ..`): the
                    // `0x4D` arm reads `s5`'s `+0x14` / `+0x18`, and `s5` is
                    // the player object `FUN_8003C83C(0xF8)` resolved, so the
                    // test reads where the player stands. Stepped on the
                    // record's own context it read the record's words and
                    // took the outside arm wherever the party stood: `conc3`
                    // `P2[10]` re-runs the plaza room test (`CD F8 00 00 38
                    // 48` at `+0x181E`) after clearing `0x527..0x52E`, and
                    // the room bit `0x528` stayed down.
                    // REF: FUN_801DE840 (case 0x4D), FUN_8003C83C
                    if op == 0x4D
                        && let Some(slot) = host.world.player_actor_slot
                        && let Some(actor) = host.world.actors.get(slot as usize)
                    {
                        let mut player_ctx = legaia_engine_vm::field::FieldCtx {
                            script_id: 0xF8,
                            flags: 0x0100_0000,
                            world_x: actor.move_state.world_x as u16,
                            world_z: actor.move_state.world_z as u16,
                            ..Default::default()
                        };
                        if let FieldStepResult::Advance { next_pc } =
                            vm::field::step(&mut host, &mut player_ctx, &tl.bytecode, pc)
                        {
                            if pc < tl.visited.len() {
                                tl.visited[pc] = true;
                            }
                            tl.pc = next_pc;
                            continue;
                        }
                    }
                    if op == 0x22
                        && let Some(&move_id) = tl.bytecode.get(pc + 2)
                    {
                        host.world
                            .pending_field_events
                            .push(FieldEvent::ExecMove { move_id });
                        // Retail's player arm of op 0x22: the move id becomes
                        // the clip base and is picked + bound at once.
                        let pick = host.world.field_player_script_clip(move_id);
                        // The end latch a following `AD F8 08` waits on lands
                        // when the clip has played its frames, whichever
                        // bank it binds from: `FUN_800204F8` latches at the
                        // end of a pass for a clamp and a wrap alike
                        // (`0x800206E4..0x8002072C`).
                        use legaia_engine_field::field_player_clip::ClipBank;
                        tl.player_clip_ticks = match pick.bound() {
                            Some((ClipBank::Scene, record)) => {
                                host.world.player_scene_clip_end_ticks(record)
                            }
                            Some((ClipBank::Party, record)) => {
                                host.world.player_party_clip_end_ticks(record)
                            }
                            _ => 0,
                        };
                        // The op's consumer call binds and steps the clip
                        // before the record's next op: the step it takes is
                        // one off the countdown, and the stale end latch of
                        // the clip before is cleared (`andi v0,v1,0xfeff`
                        // at `0x80020638`).
                        if host.world.clock.game_tick_live {
                            tl.player_clip_ticks = tl
                                .player_clip_ticks
                                .saturating_sub(u32::from(host.world.clock.frame_step.max(1)));
                        }
                        host.world.clear_player_clip_end_latch();
                        tl.player_latch_lowered = false;
                        host.world.seat_player_poked_party_clip(&pick);
                        // Cue the scripted player clip: the windowed host
                        // resolves scene-ANM record `move_id - 1` and plays
                        // it once over idle/walk (live-pinned: the town01
                        // post-naming `A2 F8 30`/`31` land the retail anim
                        // pointer on scene records 47/48 for one playthrough
                        // each). Only a pick that binds the scene bank plays
                        // a scene record: with the party-bank bit up the id
                        // strides into the leader's own bank, which the
                        // settle's slot pick already plays.
                        if let Some(id) = host.world.player_move_cue(&pick) {
                            host.world.queue_player_move_cue(id);
                        }
                        tl.player_move_frames = CHANNEL_WAIT_PARK_TIMEOUT;
                        if pc < tl.visited.len() {
                            tl.visited[pc] = true;
                        }
                        tl.pc = pc + 3;
                        continue;
                    }
                    // Compass walk on the player (`B7 F8 b0 b1` / `C1 F8
                    // b0 b1`): arm the leg and run on; the walk kernel plays
                    // it while the record's next op on the player waits.
                    //
                    // Modal timelines and concurrent helpers alike: both run
                    // under the player's engaged bit, so the pad is refused
                    // while the script walks the player
                    // (`World::script_context_engages_player`; `korout`'s
                    // first-visit walk is the helper case).
                    // REF: FUN_8003774C (the 0x37 / 0x41 arm)
                    if matches!(op, 0x37 | 0x41)
                        && let (Some(&body0), Some(&body1)) =
                            (tl.bytecode.get(pc + 2), tl.bytecode.get(pc + 3))
                    {
                        if pc < tl.visited.len() {
                            tl.visited[pc] = true;
                        }
                        let mut glide =
                            legaia_engine_field::cutscene_timeline::TimelinePlayerGlide {
                                state: legaia_engine_motion_vm::motion_vm::MotionState {
                                    speed: 1,
                                    ..Default::default()
                                },
                                body0,
                                body1,
                                rate: if op == 0x37 { 0x80 } else { 0x40 },
                                resume_pc: pc + 4,
                                frames: 0,
                            };
                        glide.state.speed = grid;
                        tl.player_halt_cleared = false;
                        if grid == 0 || host.world.step_player_glide(&mut glide) {
                            tl.player_glide = Some(glide);
                        } else {
                            tl.player_landed_hold = true;
                        }
                        glide_hold = true;
                        tl.pc = pc + 4;
                        continue;
                    }
                    if tl.player_arc_halted {
                        // The dispatcher prelude parks an extended op on the
                        // halted player until the arc's watcher releases it
                        // on landing; `B2 F8 0A` clears the bit itself.
                        // REF: FUN_801DE840 (0x801DE90C..0x801DE944)
                        if !host.world.player_script_arc_live()
                            || (op == 0x32 && tl.bytecode.get(pc + 2) == Some(&0x0A))
                        {
                            tl.player_arc_halted = false;
                        } else {
                            tl.frames = tl.frames.saturating_sub(1);
                            break;
                        }
                    }
                    // End-latch spin on the player (`AD F8 08`): park while
                    // the poked scene-bank clip is still playing, and for the
                    // one visit a latch the record lowered in this same slice
                    // costs. A record that waits past its clip's end and then
                    // runs `AC F8 08` / `AD F8 08` reads the bit it just
                    // cleared; the player's tick raises it again on the next
                    // frame. `nilboa` P2[7] lands the hop on clip `7`, waits
                    // `4A 21` and spins this way: retail binds the next clip
                    // one game frame after the wait passes.
                    // REF: FUN_801DE840 (ops 0x2C / 0x2D), FUN_800204F8
                    if op == 0x2D
                        && tl.bytecode.get(pc + 2) == Some(&8)
                        && (tl.player_clip_ticks > 0 || tl.player_latch_lowered)
                        && !host.world.player_clip_end_latched()
                    {
                        if pc < tl.visited.len() {
                            tl.visited[pc] = true;
                        }
                        tl.player_clip_wait = Some(3);
                        break;
                    }
                    if op == 0x43
                        && let Some(&sub) = tl.bytecode.get(pc + 2)
                        && matches!(sub, 0 | 1 | 0xA | 0xB)
                    {
                        // Encoded width: extended header (2) + sub-0/1
                        // operand (7) or sub-A/B operand (9) - the VM's own
                        // stride (`overlay_0897` `0x801DF5B8` `addiu s8,s8,8`
                        // plus the `sub >= 0xA` `+2` at `0x801DF534`, over an
                        // `s8` the prologue already advanced past the extended
                        // channel byte).
                        let width = if sub == 0xA || sub == 0xB { 11 } else { 9 };
                        if pc < tl.visited.len() {
                            tl.visited[pc] = true;
                        }
                        // The halt is the arc's: retail arcs the player
                        // (`FUN_801D25EC`, `0x801DF5AC`) and its watcher
                        // releases the halted caller on landing
                        // (`FUN_801D5D60`), so the park lasts exactly the
                        // clip. The move countdown is the fallback only when
                        // no arc could start.
                        // REF: FUN_801d25ec
                        if let Some(req) = tl
                            .bytecode
                            .get(pc + 2..)
                            .and_then(vm::field_ledge_hop_arc::ScriptArcRequest::decode)
                            && host.world.start_field_script_arc(
                                legaia_engine_field::field_script_actor_state::ScriptActorRef::Player,
                                &req,
                                None,
                            )
                        {
                            // The arm raises the halt bit on the player and
                            // on the caller, and the context keeps stepping:
                            // only an extended op that names the halted
                            // player waits (the prelude below). `town01`
                            // P2[12]'s `4A 18 00` counts under the flight.
                            tl.player_move_frames = 0;
                            tl.player_arc_halted = true;
                            tl.ctx.wait_accum = 0;
                            if pc < tl.visited.len() {
                                tl.visited[pc] = true;
                            }
                            tl.pc = pc + width;
                            continue;
                        }
                        if tl.player_move_frames == 0 {
                            tl.pc = pc + width;
                            continue;
                        }
                        tl.player_wait = Some(width);
                        break;
                    }
                }
                let result = if let Some((_, ci)) = target {
                    // Object-bind channels are poke targets, but their
                    // `placement_index` is a flat record index - never
                    // attribute placement-keyed side effects (anim cues,
                    // seat write-throughs) to them.
                    host.world.field_vm.executing_channel =
                        (!channels[ci].object_bind).then_some(channels[ci].placement_index as u8);
                    host.world.field_vm.executing_object = channels[ci]
                        .object_bind
                        .then_some(channels[ci].placement_index as u16);
                    // The timeline is the acquirer: it halt-acquired these
                    // channels earlier (the `4C 85` freeze sweep) and now
                    // drives them beat by beat. A poke from the owner is the
                    // resume signal, so clear the target's halt bit before the
                    // op runs - otherwise the dispatcher prelude parks the
                    // caller on its own frozen actor and the camera beats
                    // after the sweep never play.
                    channels[ci].ctx.flags &= !0x400;
                    // The op reads the placement where it stands
                    // ([`World::seat_ctx_on_live_npc`]).
                    // A seat this slice already wrote is newer than the
                    // live one and stays; the seat read is no move for the
                    // slice-end write-through to carry.
                    if !channels[ci].object_bind
                        && (channels[ci].ctx.world_x, channels[ci].ctx.world_z)
                            == channel_pre_pos[ci]
                        && let Ok(slot) = u8::try_from(channels[ci].placement_index)
                    {
                        host.world.seat_ctx_on_live_npc(slot, &mut channels[ci].ctx);
                        channel_pre_pos[ci] = (channels[ci].ctx.world_x, channels[ci].ctx.world_z);
                    }
                    let before = (channels[ci].ctx.world_x, channels[ci].ctx.world_z);
                    if channels[ci].object_bind {
                        let key = channels[ci].placement_index;
                        host.world
                            .mirror_object_tick_bits(key, &mut channels[ci].ctx.local_flags);
                    }
                    let clip_words = (channels[ci].ctx.local_flags, channels[ci].ctx.field_6a);
                    let class_before = channels[ci].ctx.flags;
                    let y_before = channels[ci].ctx.world_y;
                    let r = vm::field::step_with_caller(
                        &mut host,
                        &mut channels[ci].ctx,
                        &mut tl.ctx,
                        false,
                        &tl.bytecode,
                        pc,
                    );
                    host.world.field_vm.executing_channel = None;
                    host.world.field_vm.executing_object = None;
                    // A record's `B1 <id> 08` engages the placement as the
                    // system script's does: the per-actor tick runs any
                    // context carrying `+0x10 & 0x100` through the dialog SM
                    // from its parked PC, whoever raised the bit. `cave01`
                    // P2[9] walks the player up to Terra and engages her
                    // (`B1 03 08`); her stage talk is the conversation.
                    // REF: FUN_8003BC08 (`0x8003BD10..0x8003BD38`), FUN_80039B7C
                    if opcode_byte == 0xB1
                        && tl.bytecode.get(pc + 2).is_some_and(|b| b & 0x1F == 8)
                        && !channels[ci].object_bind
                        && !host
                            .world
                            .field_vm
                            .pending_engagements
                            .contains(&channels[ci].placement_index)
                    {
                        channels[ci].ctx.saved_26 = channels[ci].ctx.field_26;
                        host.world
                            .field_vm
                            .pending_engagements
                            .push(channels[ci].placement_index);
                    }
                    // A held height (`CC <id> 42` under `+0x10 & 0x20000000`)
                    // is the placement's `+0x16` at once: a clone this slice
                    // takes stands at it, before the placement's own tick.
                    if !channels[ci].object_bind
                        && channels[ci].ctx.flags & 0x2000_0000 != 0
                        && channels[ci].ctx.world_y != y_before
                        && let Ok(slot) = u8::try_from(channels[ci].placement_index)
                    {
                        host.world
                            .npcs
                            .glide_y
                            .insert(slot, channels[ci].ctx.world_y as i16);
                    }
                    // A poke at a placed object's clip words reaches the
                    // clip it already plays - no `A2` needs to follow.
                    if channels[ci].object_bind {
                        let key = channels[ci].placement_index;
                        let c = &channels[ci].ctx;
                        host.world.poke_object_prop_words(
                            key,
                            (clip_words.0, c.local_flags),
                            (clip_words.1, c.field_6a),
                        );
                        // And at its `+0x10`, the word the collision list
                        // reads: `cave01` P2[13], the end of Terra's
                        // training, opens the camp's rock (object 0) with
                        // `B1 00 00`; landed on the channel alone, the rock
                        // stood shut and the party could not leave.
                        host.world
                            .poke_object_prop_cflags(key, class_before, c.flags);
                    }
                    // A poke that moved the actor (`A3 <id>` seat, `CC <id> 37`
                    // copy-from-player, ...) lands on retail's `+0x14`/`+0x18`
                    // at once; surface it now rather than at the slice's end,
                    // so a walk later in the same slice starts from it.
                    let c = &channels[ci];
                    let after = (c.ctx.world_x, c.ctx.world_z);
                    if !c.object_bind
                        && after != before
                        && let Ok(slot) = u8::try_from(c.placement_index)
                    {
                        host.world
                            .npcs
                            .positions
                            .insert(slot, (after.0 as i16, after.1 as i16));
                        host.world.npcs.motions.remove(&slot);
                    }
                    r
                } else {
                    host.world.note_route_fallthrough(
                        crate::world::route_census::RouteRunner::Spawned,
                        Some(
                            tl.interaction_slot
                                .map_or(tl.ctx.script_id, |s| 0x100 | u16::from(s)),
                        ),
                        &tl.bytecode,
                        pc,
                    );
                    // The touched placement's class bit `0x400000` (`31 16` /
                    // `32 16`) decides the dialog SM's heading restore, which
                    // reads the placement's own word.
                    // REF: FUN_80039B7C (0x80039EAC..0x80039EB4)
                    if matches!(opcode_byte, 0x31 | 0x32)
                        && tl.bytecode.get(pc + 1).is_some_and(|b| b & 0x1F == 0x16)
                        && let Some(slot) = tl.interaction_slot
                        && let Some(c) = channels
                            .iter_mut()
                            .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
                    {
                        if opcode_byte == 0x31 {
                            c.ctx.flags |= 0x0040_0000;
                        } else {
                            c.ctx.flags &= !0x0040_0000;
                        }
                    }
                    field_step_routed(&mut host, &mut tl.ctx, &tl.bytecode, pc)
                };
                let (mut next_pc, kind, mut stop) = match result {
                    FieldStepResult::Advance { next_pc } => (
                        next_pc,
                        legaia_engine_field::cutscene_timeline::TraceResult::Advance,
                        false,
                    ),
                    FieldStepResult::Yield { resume_pc } => (
                        resume_pc,
                        legaia_engine_field::cutscene_timeline::TraceResult::Yield,
                        true,
                    ),
                    // WAIT_FRAMES and conditional holds return `Halt` at the
                    // same PC: end the frame and resume there next tick.
                    FieldStepResult::Halt { final_pc } => (
                        final_pc,
                        legaia_engine_field::cutscene_timeline::TraceResult::Halt,
                        true,
                    ),
                    // An op this port can't advance past: stop and let the
                    // safety net below arm the hand-off.
                    FieldStepResult::Pending { pc, .. } => (
                        pc,
                        legaia_engine_field::cutscene_timeline::TraceResult::Pending,
                        true,
                    ),
                    FieldStepResult::Unknown { pc, .. } => (
                        pc,
                        legaia_engine_field::cutscene_timeline::TraceResult::Unknown,
                        true,
                    ),
                };
                // An `0x43` halt-acquire (sub `0` / `1` / `A` / `B`) aimed at
                // a placement halts that placement, not the record: the arm
                // raises `0x400` on the target `s5` (`0x801DF3D0..0x801DF3E0`)
                // and on the caller `s1` only when the target is the player
                // (`0x801DF3E4..0x801DF408`), then spawns the arc and runs on.
                // `edson` `P2[0]` arcs flats `12` and `13` at `+0x1E7` and
                // `+0x1F9` and reaches its `4A 34` at `+0x216` in the same
                // pass in the retail film; ending the slice on each cost the
                // record two passes.
                // REF: FUN_801DE840 (0x801DF384..0x801DF5B8)
                if target.is_some()
                    && opcode_byte & 0x7F == 0x43
                    && matches!(
                        kind,
                        legaia_engine_field::cutscene_timeline::TraceResult::Yield
                    )
                    && tl
                        .bytecode
                        .get(pc + 2)
                        .is_some_and(|s| matches!(s, 0 | 1 | 0xA | 0xB))
                {
                    stop = false;
                }
                // Step past the timeline's conditional-wait parks that are NOT
                // the modelled channel handshake. Retail Halts at PC on these -
                // a flag a spawned sub-context sets - so advancing by the op's
                // encoded width (these flag-tests read one operand byte,
                // `header_size + 1`) keeps the timeline flowing toward its
                // camera / move / STATE_RESUME ops. The step-past ops are the
                // flag-tests `0x2D` (LFLAG), `0x30` (GFLAG) and the `0x4C`
                // nibble-C `script_alloc` / globals-gate - all 2-byte (3
                // extended), so a fixed step-past is correct-width for them.
                // The cross-context CFLAG_TST `0x33` (`B3 <id> <bit>` = the
                // timeline waiting on a vignette channel's completion flag) is
                // now PARKED instead (handled just above): it holds the PC until
                // the channel raises the bit - the halt-acquire / state-resume
                // handshake - and only the `B3 <id> 0A` halt-bit *verify* form
                // (bit 10) still steps past here. A bare (non-cross-context)
                // `0x33` also steps past. Other cross-context ops (the `4C`/`23`
                // action pokes) are NOT stepped past - they run against the
                // target and advance by their real width. Two parks are kept:
                // `0x4A` WAIT_FRAMES (a real timed wait that plays out via the
                // wait accumulator) and `0x49` STATE_RESUME (the name-entry
                // suspend, driven by the op-49 host hooks).
                let op = opcode_byte & 0x7F;
                // A cross-context `4C A0` (`CC <ch> A0 <bit> <s16>`) is not a
                // busy-wait: it is nibble A's conditional skip, run against
                // the target's context like any other cross-context op, and
                // its `s16` is relative to the end of the instruction
                // (`LAB_801E360C`). `town01` P2[4] pairs it with the 3-byte
                // `JmpRel` that follows (`CC 01 A0 00 05 00`, `26 1D 00`):
                // while Mei's door is open (`+0x10` bit 0) the skip lands on
                // the close sequence that follows. Forcing the fall-through
                // here jumped over the close, and the door stood open behind
                // her for the rest of the day.
                // REF: FUN_801DE840 (0x801E2568, LAB_801E360C)
                // Cross-context channel wait (`B3 <id> <bit>`, CFLAG_TST against
                // a spawned channel): PARK the timeline while the awaited
                // channel's bit is set (`0x801DEE44`), rather than
                // stepping past by width. The park persists across ticks and is
                // resolved by the pre-step gate above. Bit 10 (0x400, the
                // halt/busy bit the acquire sweep toggles) is a suspension
                // *verify*, not a completion wait, so it falls through to the
                // width step-past below.
                if op == 0x33
                    && matches!(
                        kind,
                        legaia_engine_field::cutscene_timeline::TraceResult::Halt
                    )
                    && next_pc == pc
                    && let Some((tid, _)) = target
                {
                    let bit = tl.bytecode.get(pc + 2).copied().unwrap_or(0) & 0x1F;
                    if bit != 10 {
                        tl.channel_wait =
                            Some(legaia_engine_field::cutscene_timeline::ChannelWait {
                                target_id: tid,
                                bit,
                                frames: 0,
                            });
                        // Leave PC on the op; the pre-step gate resolves the park.
                        break;
                    }
                }
                // `4C CD` halts only while the camera mover's glide is in
                // flight (the VM advances it otherwise), so its park is a
                // timed wait to hold, not a handshake to step past.
                let glide_wait = op == 0x4C && tl.bytecode.get(pc + 1) == Some(&0xCD);
                // `4C C5` / `4C C6` hold while a system flag is clear / set.
                // Its raiser is a move-VM part the record itself spawned
                // (`2F 1C` / `2F 1D` in a stager record, ticked by the frame
                // tail) or the scripted-scene actor, so it is a timed wait
                // too: `town01` P2[25] fires `B4 29 30 09` and holds on
                // `0x0A` until that record's `2F 1C 0A`.
                // REF: FUN_801DE840 (`0x801E2894` / `0x801E28B0`)
                let flag_wait = op == 0x4C
                    && target.is_none()
                    && matches!(tl.bytecode.get(pc + 1), Some(&(0xC5 | 0xC6)));
                // `4C 53` / `4C 54` poll the staged mode switch
                // `FUN_801D65D8(1)` / `(0)`: the arm joins `0x801E28C4`, which
                // restores the PC while the switch is in flight, and each call
                // steps it one stage (`_DAT_8007B9C0`, the stage-`1` arm on
                // `FUN_8003DE7C(1)`). Its clock is the switch's own, so it is
                // a timed wait too. Stepped past by width, the record ran on a
                // pass after the poll's first call and left the switch parked
                // at stage `1`: `nilboa`'s `P2[85]` holds `4C 53` from vsync
                // `930` to `940` in the retail film of
                // `nivora_cutscene_delilas_intro`, and the port cut to the next
                // shot `12` vsyncs ahead of it.
                // REF: FUN_801DE840 (`0x801E28C4`), FUN_801D65D8
                let mode_switch_wait = op == 0x4C
                    && target.is_none()
                    && matches!(tl.bytecode.get(pc + 1), Some(&(0x53 | 0x54)));
                // Op `0x35` held by the BGM swap poller re-runs its own PC
                // (`0x801DEE4C`): sub-op `0xA` until the load-settled bit 3,
                // sub-op 9 while a walk is in flight. Its release is the
                // poller's clock, not a flag a sub-context raises, so it is a
                // timed wait to hold. Stepping it by width skipped the commit:
                // the select's bit 0 then held the poller at stage 4 for the
                // rest of the scene, and every later sub-op 9 parked behind it
                // (`geremi` P2[1]'s closing `35 FF 07 09` / `35 00 00 0A`, then
                // the warp tiles' P0[14..16] selects).
                // REF: FUN_801DE840 (`0x801E0238`, `0x801E0284..0x801E0288`), FUN_800243F0
                let bgm_wait = op == 0x35 && target.is_none();
                // Op `0x36` holds the same way, on clocks rather than flags: the
                // seek-ahead `FUN_80019794` while its starter steps
                // (`0x801E0438`), `36 FF FF` while a field XA one-shot is still
                // reading (`0x801E02F0..0x801E0308`), and the stream-pair
                // gates. Stepping it by width ran a voice line's beat on with
                // no hold (`garmel` P2[12], where retail holds the seek five
                // passes before its one-shot).
                // REF: FUN_801DE840 (op `0x36`), FUN_80019794
                let sound_wait = op == 0x36 && target.is_none();
                // NPC end-latch spin (`AD <id> 08`): the record re-tests the
                // poked actor's `+0x62 & 0x100` every frame until its clip
                // tick latches it - the clip's remaining length for a
                // clamped clip, the time to the next wrap for a looping one.
                // Held only where the world owns that actor's clip cursor
                // (the `0x22` poke binds one); a held clip, which never
                // latches, falls back to the step-past after
                // [`NPC_CLIP_SPIN_TIMEOUT`] frames.
                // REF: FUN_800204F8 (0x800206E4..0x8002072C), FUN_801DE840 (op 0x2D)
                let npc_clip_spin = op == 0x2D
                    && opcode_byte & 0x80 != 0
                    && tl.bytecode.get(pc + 2) == Some(&8)
                    && matches!(
                        kind,
                        legaia_engine_field::cutscene_timeline::TraceResult::Halt
                    )
                    && next_pc == pc
                    && target.is_some_and(|(_, ci)| {
                        if channels[ci].object_bind {
                            // A placed object's spin waits on its prop's own
                            // clip: `edbylon` P2[19] swings the dojo door
                            // (`AC 04 07`, `AC 04 01`, `AB 04 03`, `B1 04 00`)
                            // and holds the shot on it with `AC 04 08` /
                            // `AD 04 08` before the pull-back.
                            host.world
                                .object_prop_clip_running(channels[ci].ctx.script_id)
                        } else {
                            host.world
                                .npc_clip_cursor_bound(channels[ci].placement_index as u8)
                        }
                    });
                // Morph end spin (`AD <id> 0B`): the record waits on the
                // poked actor's envelope ADVANCE bit `+0x62 & 0x800`, which
                // the ramp envelope `FUN_80020740` raises when its lanes have
                // drained (or, under HOLD, peaked). `edlast`'s lily closes on
                // it: `AC 00 0A` drops HOLD, `AB 00 0D` re-primes the lanes,
                // `AC 00 0B` clears the bit and `AD 00 0B` holds the shot on
                // the flower while the seven lanes unwind - about 520 frames
                // in the retail film, where a step-past cut to the pull-back
                // at once. Held only while the world runs that actor's
                // envelope, bounded like the clip spin.
                // REF: FUN_80020740, FUN_801DE840 (op 0x2D)
                let morph_spin = op == 0x2D
                    && opcode_byte & 0x80 != 0
                    && tl.bytecode.get(pc + 2) == Some(&11)
                    && matches!(
                        kind,
                        legaia_engine_field::cutscene_timeline::TraceResult::Halt
                    )
                    && next_pc == pc
                    && target.is_some_and(|(_, ci)| {
                        host.world.channel_morph_envelope_live(&channels[ci])
                    });
                if morph_spin && tl.npc_clip_spin_frames < MORPH_ADVANCE_SPIN_TIMEOUT {
                    tl.npc_clip_spin_frames += 1;
                    tl.frames = tl.frames.saturating_sub(1);
                    break;
                }
                if npc_clip_spin && tl.npc_clip_spin_frames < NPC_CLIP_SPIN_TIMEOUT {
                    tl.npc_clip_spin_frames += 1;
                    tl.frames = tl.frames.saturating_sub(1);
                    break;
                }
                tl.npc_clip_spin_frames = 0;
                let is_flag_test_handshake = matches!(op, 0x2D | 0x30 | 0x33)
                    || (op == 0x4C
                        && target.is_none()
                        && !glide_wait
                        && !flag_wait
                        && !mode_switch_wait);
                if matches!(
                    kind,
                    legaia_engine_field::cutscene_timeline::TraceResult::Halt
                ) && next_pc == pc
                    && op != 0x4A
                    && op != 0x49
                    && !glide_wait
                    && !flag_wait
                    && !mode_switch_wait
                    && !bgm_wait
                    && !sound_wait
                    && (target.is_none() || is_flag_test_handshake)
                {
                    // By the op's own width: the flag tests are two bytes
                    // (three extended), but a `0x4C` park is not always -
                    // `4C D2 <ch>` is three, and stepping it by two read its
                    // channel byte as the next opcode (`rayman` `P2[19]`'s
                    // `4C D2 53 .. 4C D2 59` run then lost the `44 7A` that
                    // re-seats the village after the quake).
                    let header_size = if opcode_byte & 0x80 != 0 { 2 } else { 1 };
                    next_pc = legaia_scene_formats::field_disasm::decode(&tl.bytecode, pc)
                        .map_or(pc + header_size + 1, |insn| pc + insn.size);
                    stop = false;
                }
                // Natural termination: the record's choreography **wrapped**.
                // On-disc partition-2 records have no end opcode - they finish
                // by parking in a tight `Nop`+`JmpRel`-to-self spin (the fog /
                // flag-reset ambients) or by looping back to their top as a
                // resident actor-driver (the Mei beat's op-`0x45` APPLY jump
                // back to its conversation loop). Retail leaves both spinning
                // as *parallel* contexts, invisible to the player; the modal
                // timeline completes instead so control returns. The signal is
                // an `Advance` jumping backward onto an already-executed PC -
                // real waits `Halt` at their own PC and never trip this.
                if pc < tl.visited.len() {
                    tl.visited[pc] = true;
                }
                // One backward jump is NOT a wrap: a loop that polls the held
                // pad (`42 01 <button>`) is the record waiting for the player.
                // `edlast`'s ending record closes that way - `4A 08 00` then
                // `42 01 08` / `42 01 09` (Circle / Cross held) and a `26`
                // back to the wait - and retail sits in it until the press;
                // reading it as a wrap dropped the record and handed the
                // player the pad in the ending's last scene. A loop through a
                // picker is the same wait: `rikuroa` `P2[54]`'s No arm jumps
                // back to ask Noa's question again until the answer is Yes.
                if matches!(
                    kind,
                    legaia_engine_field::cutscene_timeline::TraceResult::Advance
                ) && next_pc <= pc
                    && tl.visited.get(next_pc).copied().unwrap_or(false)
                    && !loop_waits_on_player(&tl.bytecode, next_pc, pc)
                {
                    // There used to be a carve-out here for a `45 C0 <s16>`
                    // "camera-apply loop-back", on the reading that retail's
                    // sub-`0xC0` arm jumps to the operand `s16`. It does not:
                    // the arm is a four-byte fall-through and the `s16` is the
                    // apply trigger (`docs/subsystems/script-vm.md`,
                    // "0x45 CAMERA arm widths"). With the VM's arm corrected
                    // the op can no longer produce a backward `Advance` at all,
                    // so the carve-out was rescuing a loop the port invented.
                    // REF: FUN_801dab90
                    tl.done = true;
                    stop = true;
                }
                // Every context this runner steps ends its run at the first
                // raw `0x21` it executes (`FUN_80039B7C`: the loop exits on
                // `0x21` at `0x80039E20` and `0x80039E68..0x80039E7C` clears
                // the engaged bit that `FUN_8003BC08` tests before stepping
                // the script again). A touch-resumed placement context ends
                // its interaction there: the Rim Elm bee beat (`town0c` /
                // `town0b` `P1[21]`) is `50 00` (the scripted-loss latch),
                // `3E FF 03`, `21`, then a jump back to its flag dispatch, and
                // the `21` is what stops the fight re-firing until the next
                // touch. A spawned record is the same context kind (its
                // template's tick is `FUN_8003BC08`, engaged at `0x8003C0A4`),
                // so it ends there too: `rikuroa` `P2[54]`'s Yes arm plays
                // the join and stops on a `21`, and the No arm's brooding and
                // second ask after it run only by the first picker's jump.
                if opcode_byte == 0x21
                    && matches!(
                        kind,
                        legaia_engine_field::cutscene_timeline::TraceResult::Advance
                    )
                {
                    tl.done = true;
                    stop = true;
                }
                if tl.trace_enabled {
                    if std::env::var_os("LEGAIA_DIAG_TIMELINE").is_some()
                        && !(matches!(
                            kind,
                            legaia_engine_field::cutscene_timeline::TraceResult::Halt
                        ) && next_pc == pc)
                    {
                        eprintln!(
                            "DIAG timeline: frame {} pc {pc:#06x} op {opcode_byte:#04x} \
                             ({:#04x}) -> {next_pc:#06x} {kind:?} bytes {:02x?}",
                            tl.frames,
                            opcode_byte & 0x7F,
                            &tl.bytecode[pc..(pc + 12).min(tl.bytecode.len())]
                        );
                    }
                    tl.trace
                        .push(legaia_engine_field::cutscene_timeline::TraceEntry {
                            pc,
                            opcode_byte,
                            opcode: opcode_byte & 0x7F,
                            next_pc,
                            result: kind,
                        });
                }
                tl.pc = next_pc;
                if matches!(
                    kind,
                    legaia_engine_field::cutscene_timeline::TraceResult::Pending
                        | legaia_engine_field::cutscene_timeline::TraceResult::Unknown
                ) {
                    tl.done = true;
                }
                if stop {
                    // An authored `0x4A WAIT_FRAMES` hold is real playout, not
                    // a hang - the same carve-out the walk / rotate / narration
                    // parks above take. The op is bounded by construction
                    // (`ctx.wait_accum` grows by `frame_delta` every tick until
                    // it reaches the operand, then the op advances), so it
                    // cannot spin, and a record that spends its time in one is
                    // playing, not stuck. Counting those ticks made the
                    // anti-hang cap a *record-length* cap instead: `urudre3`
                    // P2[0] and `jouine` P2[16] need ~5400 and ~4900 stepping
                    // frames to reach their exits and were cut at 1200, so the
                    // forced completion dropped both records before their tail
                    // and those rooms read as one-way.
                    // A `4C CD` camera-glide wait is the same kind of hold:
                    // bounded by the glide's own frame count, which the
                    // mover spends one display frame at a time.
                    // A commit (`35 .. 0A`) waiting out the swap poller's
                    // read is bounded the same way: the walk reaches bit 3
                    // on its own clock. A select's hold (sub-op 9) can wait on
                    // a commit another context owes, and keeps counting.
                    let commit_wait = bgm_wait && tl.bytecode.get(pc + 3) == Some(&0x0A);
                    if ((opcode_byte & 0x7F) == 0x4A || glide_wait || commit_wait)
                        && matches!(
                            kind,
                            legaia_engine_field::cutscene_timeline::TraceResult::Halt
                        )
                        && next_pc == pc
                    {
                        tl.frames = tl.frames.saturating_sub(1);
                    }
                    // Same carve-out for an op-`0x43` halt-acquire park
                    // (sub-0/1/A/B). Retail's arm raises the context's halt bit
                    // and hands the actor its walk target
                    // (`FUN_801D25EC`); the context then sits out however many
                    // frames the actor's leg takes. That is authored playout,
                    // and it cannot spin here - the port's arm advances the PC
                    // past the op, so the parks a record can spend are bounded
                    // by its own instruction count. Counting them turned the
                    // anti-hang cap back into a length cap on exactly the
                    // record the cap's own note names: `jouine` `P2[16]`
                    // stopped three bytes short of its `4C E2 08` FMV tail.
                    if (opcode_byte & 0x7F) == 0x43
                        && matches!(
                            kind,
                            legaia_engine_field::cutscene_timeline::TraceResult::Yield
                        )
                        && tl
                            .bytecode
                            .get(pc + if opcode_byte & 0x80 != 0 { 2 } else { 1 })
                            .is_some_and(|s| matches!(s, 0 | 1 | 0xA | 0xB))
                    {
                        tl.frames = tl.frames.saturating_sub(1);
                    }
                    break;
                }
            }
        }
        // The leg's terminal frame clears the caller's halt and its `+0x54`
        // (`0x80037FFC`, `0x80038020..0x80038028`) after this frame's script
        // ran: a `4A` under the turn loses what it had counted.
        // REF: FUN_8003774C, FUN_8003BC08
        if face_landed {
            tl.ctx.flags &= !0x400;
            tl.ctx.wait_accum = 0;
        }
        // Timeline pokes that moved a channel context (cross-context MoveTo)
        // write through to the field NPC render/probe state. Object-bind
        // channels never write through: their `placement_index` is a FLAT
        // record index, not a placement slot, and the NPC surfaces are
        // placement-keyed.
        // A placement a compass walk moved in this slice keeps the walk's
        // position: the kernel steps the live `+0x14` / `+0x18` after any
        // seat the same slice wrote (`town0c` `P1[21]` seats Nene with
        // `CC 3B 51` and walks her with `C1 3B 02 46` on one game frame).
        let walked: Vec<u8> = tl
            .npc_glides
            .iter()
            .map(|g| g.slot)
            .chain(tl.npc_landed_hold.iter().copied())
            .collect();
        // Nor is a walk-to-tile's target a move: the `0x47` arm seats the op
        // on `+0x94`, zeroes `+0x54` and raises `0x400`
        // (`0x801DF00C..0x801DF044`), and the walk kernel steps `+0x14` /
        // `+0x18` from where the actor stands. Written through, the target
        // stood as the walker's seat until its first step, and a face-at
        // armed in the same slice took its first step toward the tile the
        // walker was bound for (`kor5` `P2[3]`, `CC 17 85 0A 00 0F` before
        // `C7 0F 20 5D 33`).
        let walk_targets: Vec<(u8, (u16, u16))> = tl
            .npc_walks
            .iter()
            .filter_map(|&s| {
                let m = self.npcs.motions.get(&s)?;
                Some((s, (m.target.0 as u16, m.target.1 as u16)))
            })
            .collect();
        let walk_target = |slot: u8, at: (u16, u16)| walk_targets.contains(&(slot, at));
        for (c, pre) in channels.iter().zip(channel_pre_pos) {
            let at = (c.ctx.world_x, c.ctx.world_z);
            if !c.object_bind
                && at != pre
                && !walked.contains(&(c.placement_index as u8))
                && !walk_target(c.placement_index as u8, at)
            {
                self.npcs.positions.insert(
                    c.placement_index as u8,
                    (c.ctx.world_x as i16, c.ctx.world_z as i16),
                );
            }
        }
        self.field_vm.channels = channels;
        // A face-at on the player reads where the record's ops left the
        // player: the record's node runs ahead of the placements' in the
        // list, and the player's ahead of theirs, so a walk the record armed
        // on the player this frame has taken its first step when the
        // placements' kernels read it. The port steps the legs ahead of the
        // record's ops, so a step whose player moved since is taken again
        // from where it began. `bubu2` `P2[2]` turns flats 23 and 24 onto
        // the player (`CC 17 85 28 00 F8`, `CC 18 85 3C 00 F8`) and walks him
        // with `C1 F8 03 42`: on the walk's first frame retail's turns step
        // toward his new seat (`+13` against `+10`).
        // REF: FUN_8002519C, FUN_8003BC08, FUN_8003774C
        for (slot, yaw, mut ramp, at) in faced_player {
            if let Some((px, pz)) = self.player_field_position()
                && (px, pz) != at
                && let Some((x, z)) = self.placement_seat(slot)
            {
                let (yaw, _) = ramp.step(x, z, yaw, px, pz, grid);
                self.set_timeline_facing(Some(slot), yaw as i16);
            }
        }
        // The armed face legs' first frame, in the targets' own ticks after
        // the record's (see the arm). A bind whose compass walk stepped above
        // and sits behind the turner in the actor list has not taken that
        // step yet when the turner's kernel reads it: `taiku` `P2[24]` walks
        // flat 39 (`C1 27 04 41`, seated to the tail by `A3 27 ..`) and turns
        // flat 38 onto it (`CC 26 85 13 00 27`), and retail's first step
        // aims at the walker's seat before its step (`+16` against `+15`).
        // A bind the record then moved itself reads where the move put it:
        // `opdeene` `P2[18]` ends flat 10's flight, seats him over the camp
        // (`A3 0A 4F 4A`) and turns the eight people below up to him (`CC xx
        // 85 00 00 0A`) in one slice.
        // REF: FUN_8002519C, FUN_8003BC08, FUN_8003774C
        if !armed_faces.is_empty() {
            for mut face in std::mem::take(&mut tl.npc_faces) {
                let behind = self
                    .talk_face_bind_slot(face.ramp.program[4])
                    .filter(|&b| self.actor_list_key(b) > self.actor_list_key(face.slot))
                    .and_then(|b| {
                        let walked_to = self.npcs.positions.get(&b).copied();
                        glided_from
                            .iter()
                            .find(|g| g.0 == b && Some(g.2) == walked_to)
                            .map(|g| g.1)
                    });
                if armed_faces.contains(&face.slot)
                    && self.step_npc_face_leg_toward(face.slot, &mut face.ramp, arm_step, behind)
                {
                    tl.npc_landed_hold.push(face.slot);
                    // The kernel's terminal stores run on its own caller:
                    // the record's `+0x54` is this leg's, so a `4A` under
                    // the turn starts over once it lands.
                    // REF: FUN_8003774C (`0x80038020`)
                    if tl.interaction_slot == Some(face.slot) {
                        tl.ctx.wait_accum = 0;
                    }
                } else {
                    tl.npc_faces.push(face);
                }
            }
        }
        self.field_vm.stepping_view.clear();
        self.cutscene.in_timeline = false;
        self.field_vm.in_spawned_record_slice = false;
        true
    }
}

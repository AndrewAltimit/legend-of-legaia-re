//! The redraw's pre-render half: the capture harness's per-frame seating,
//! the field view sync, the windowed movie, the battle render edge, the
//! cutscene camera and the frame-local draw inputs taken out of `self`
//! before the renderer borrow.

use super::super::*;
use super::redraw_passes::CutsceneCam;

/// The frame-local draw inputs [`PlayWindowApp::take_frame_prep`] takes out
/// of `self` (or builds) before the renderer borrow, in the order it took
/// them.
pub(super) struct FramePrep {
    /// VDF vertex-morph pack meshes to re-upload this frame.
    pub field_morph_rebuilds: Vec<field_render::prop_animation::MorphedSlotMesh>,
    /// Op-`0x4B` morphs on clip-less placed NPCs.
    pub npc_morph_rebuilds: Vec<(
        u8,
        Option<(legaia_tmd::mesh::VramMesh, legaia_tmd::mesh::ColorMesh)>,
    )>,
    /// The field-to-battle transition emitter, put back after the render.
    pub battle_intro: Option<legaia_render_kernels::battle_intro::BattleIntro>,
    /// The transition's screen primitives.
    pub battle_intro_prims: Vec<legaia_render_kernels::screen_prim::ScreenPrim>,
    /// The field fog sheets.
    pub field_fog_prims: Vec<legaia_render_kernels::screen_prim::ScreenPrim>,
    /// The move-VM strip spans.
    pub move_strip_prims: Vec<legaia_render_kernels::screen_prim::ScreenPrim>,
    /// The fishing line and the fishing HUD's sprites.
    pub fishing_line_prims: Vec<legaia_render_kernels::screen_prim::ScreenPrim>,
    /// The slot machine's cabinet.
    pub slot_prims: Vec<legaia_render_kernels::screen_prim::ScreenPrim>,
}

impl PlayWindowApp {
    /// The capture harness's per-frame seating: on the frame a capture is
    /// due, the retail state's own fog sheets, sprite arms, glide alignment,
    /// HUD glides, clear colour, panel, object models, walkers and morphs;
    /// and the battle idle orbit's phase alignment.
    pub(super) fn seat_capture_frame(&mut self) {
        // `LEGAIA_DIAG_CAST_HIDE=<va>,..`: the cast recorder's per-part draw
        // toggle - parts seated from these records stay out of the draw
        // lists (their simulation runs on), to name the part a frame shows.
        if let Some(hide) = diag_cast_hide()
            && let Some(scene) = self.session.host.world.casting.active_summon.as_mut()
            && scene.diag_hidden != *hide
        {
            scene.diag_hidden = hide.clone();
        }
        // Capture harness: on the frame the capture is taken, the fog pool
        // shows the retail state's own sheets (`LEGAIA_SEAT_FOG`). The tick
        // has already stepped the engine's own pool, so the frame's fog draw
        // installs the records and re-runs the frame's step over them
        // (`take_field_fog_prims`, `BootSession::seat_field_fog`).
        if let Some(sc) = self.screenshot.as_ref() {
            let gated = sc.phase_gate.is_some()
                || sc.arrival_gate.is_some()
                || sc.script_gate.is_some()
                || sc.battle_drive.is_some();
            let due = if gated {
                self.capture_phase_met()
            } else {
                self.tick_no >= sc.capture_tick
            };
            if due {
                sc.seat_fog_due.set(true);
                sc.popup_cells_due.set(true);
            }
            // ... and the ambient tree's sprite-arm sheets where retail's
            // emitters had put them (`LEGAIA_SEAT_SPRITE_ARMS`).
            if due && let Some(arms) = sc.seat_sprite_arms.take() {
                self.session.host.world.install_sprite_arm_snapshot(&arms);
            }
            // ... and its mesh parts (`juui1`'s vortex shards) where retail's
            // rolls had put them (`LEGAIA_SEAT_MESH_PARTS`).
            if due && let Some(parts) = sc.seat_mesh_parts.take() {
                self.session.host.world.install_mesh_part_snapshot(&parts);
            }
            // ... and the turning ambient parts' banks as the displayed frame
            // drew them: their angle is time since the entry
            // (`LEGAIA_SEAT_TURNING_PARTS`).
            if due && let Some(parts) = sc.seat_turning_parts.take() {
                self.session.host.world.seat_ambient_part_banks(&parts);
            }
            // ... and, on the first field frame after a battle state's return,
            // the field's ambient parts where the battle parked them
            // (`LEGAIA_DIAG_RETURN_PART_VM`): the fresh tree the replay seated
            // under the battle starts every program at its head.
            let mode = self.session.host.world.mode;
            if mode == legaia_engine_mode::mode::SceneMode::Battle {
                sc.seat_return_part_vm_armed.set(true);
                // A film's encounter step counter, the RAM's
                // (`LEGAIA_DIAG_RETURN_STEP_COUNTER`): no fight writes it, and
                // the return tops up one below 487 with two `rand()` draws.
                if let Some(row) = sc.seat_return_title_row.take() {
                    self.session.mode_seat.set_title_row(row);
                }
                if let Some(n) = sc.seat_return_step_counter.take() {
                    self.session.host.world.set_encounter_step_counter(n);
                    log::info!("capture: seated the encounter step counter {n}");
                }
                // ... and its live fog sheets (`LEGAIA_SEAT_RETURN_FOG_LIVE`):
                // only the field's render walk writes the count.
                if let Some(n) = sc.seat_return_fog_live.take() {
                    self.session.host.world.fog.live = n as _;
                }
            } else if sc.seat_return_part_vm_armed.get()
                && mode == legaia_engine_mode::mode::SceneMode::Field
                && let Some(mut parts) = sc.seat_return_part_vm.take()
            {
                let world = &mut self.session.host.world;
                match world.rebase_part_vm_seeds(&mut parts) {
                    Some(base) => {
                        let mut whole = sc.seat_return_whole_parts.take();
                        whole.retain_mut(|p| rebase_record(&mut p.record_off, base));
                        let mut posed = sc.seat_return_part_keyframes.take();
                        posed.retain_mut(|p| rebase_record(&mut p.record_off, base));
                        world.retire_unparked_ambient_parts(&parts);
                        world.stand_up_ambient_parts(&whole);
                        let (seated, of) = world.seat_ambient_part_vm(&parts);
                        world.seat_ambient_sheet_words(&whole);
                        world.seat_ambient_part_turns(&whole);
                        world.seat_ambient_part_keyframes(&posed);
                        log::info!(
                            "capture: seated {seated} of {of} returned ambient parts (bundle base {base:#x})"
                        );
                    }
                    None => log::info!(
                        "capture: {} returned ambient parts name no bundle base; not seated",
                        parts.len()
                    ),
                }
            }
            // ... with the visible-tile window the field had: the replay
            // enters by the scene's own door, past the region records that
            // set it (`LEGAIA_DIAG_RETURN_VIEW_WINDOW`).
            if mode == legaia_engine_mode::mode::SceneMode::Field
                && sc.seat_return_part_vm_armed.get()
                && let Some(w) = sc.seat_return_view_window.take()
            {
                let views = self.session.host.world.npcs.published_views_mut();
                self.session.camera.seat_unset_view_window(views, w);
            }
            // ... and the walk-region box it had latched
            // (`LEGAIA_DIAG_RETURN_REGION_BOX`).
            if mode == legaia_engine_mode::mode::SceneMode::Field
                && sc.seat_return_part_vm_armed.get()
                && let Some(b) = sc.seat_return_region_box.take()
                && self.session.host.world.seat_region_box(b)
            {
                log::info!("capture: seated the returned field's walk-region box {b:?}");
            }
            // ... with its placements' streams where the fight stopped them
            // (`LEGAIA_DIAG_RETURN_STREAMS`): the replay's own field ran a
            // few seeded ticks ahead of the battle, so its streams resume in
            // another phase.
            if mode == legaia_engine_mode::mode::SceneMode::Field
                && sc.seat_return_part_vm_armed.get()
                && let Some(rows) = sc.seat_return_streams.take()
            {
                let world = &mut self.session.host.world;
                world.seed_ambient_order(&rows.iter().map(|r| r.0.flat).collect::<Vec<_>>());
                let mut seated = 0;
                for (seat, x, z, heading) in &rows {
                    world.seed_ambient_walker(seat.flat, *x, *z, *heading);
                    seated += usize::from(world.seed_ambient_stream(seat));
                }
                log::info!(
                    "capture: seated {seated} of {} returned motion streams",
                    rows.len()
                );
            }
            // On the overworld the player's heading alone
            // (`LEGAIA_DIAG_RETURN_FIELD_HEADING`): its clips and streams are
            // the field's records.
            if mode == legaia_engine_mode::mode::SceneMode::WorldMap
                && sc.seat_return_part_vm_armed.get()
                && let Some(h) = sc.seat_return_field.take().and_then(|s| s.heading)
            {
                self.session.host.world.seed_player_heading(h);
                log::info!("capture: seated the overworld player's heading {h}");
            }
            // ... and its clip words, morph lanes and player
            // (`LEGAIA_DIAG_RETURN_FIELD_*`): touch, walk and cutscene
            // history the replay's fresh scene does not hold.
            if mode == legaia_engine_mode::mode::SceneMode::Field
                && sc.seat_return_part_vm_armed.get()
                && let Some(seat) = sc.seat_return_field.take()
            {
                let world = &mut self.session.host.world;
                let mut rebound = Vec::new();
                for c in &seat.clips {
                    // A placement on another clip is bound to the parked
                    // one first; its cursor lands once the host has taken
                    // the bind.
                    if world.seed_placement_clip_bind(usize::from(c.record), c.clip, c.flags) {
                        rebound.push(*c);
                    }
                    world.seed_object_prop_clip(
                        usize::from(c.record),
                        c.clip,
                        c.cursor,
                        c.flags,
                        c.rate,
                    );
                }
                sc.seat_return_rebinds.set(rebound);
                for m in &seat.morphs {
                    world.seed_field_morph(m.flat, &m.weights, &m.lanes, m.done_mask, m.env);
                }
                if let Some(c) = seat.player_clip {
                    world.seed_player_clip(c.clip, c.cursor, c.flags, c.rate, c.record == 1);
                }
                if let Some(h) = seat.heading {
                    world.seed_player_heading(h);
                }
                log::info!(
                    "capture: seated {} returned clips, {} morphs, heading {:?}",
                    seat.clips.len(),
                    seat.morphs.len(),
                    seat.heading
                );
            }
            // ... and the cursors of the placements that seat re-bound, on
            // the first tick each stands on its parked clip.
            if mode == legaia_engine_mode::mode::SceneMode::Field {
                let mut waiting = sc.seat_return_rebinds.take();
                if !waiting.is_empty() {
                    let world = &mut self.session.host.world;
                    waiting.retain(|c| {
                        let bound = u8::try_from(c.record)
                            .ok()
                            .and_then(|t| world.npc_clip_for_target(t))
                            .is_some_and(|(clip, _)| clip == c.clip);
                        if bound {
                            world.seed_object_prop_clip(
                                usize::from(c.record),
                                c.clip,
                                c.cursor,
                                c.flags,
                                c.rate,
                            );
                        }
                        !bound
                    });
                    sc.seat_return_rebinds.set(waiting);
                }
            }
            // ... and the dance's marker tiles on the steps the displayed frame
            // drew (`LEGAIA_SEAT_DANCE_MARKERS`).
            if due
                && let Some(rows) = sc.seat_dance_markers.take()
                && let Some(g) = self.session.host.world.minigames.dance.as_mut()
            {
                for (class, [cursor, timer, mesh]) in rows {
                    g.seat_step_marker(class, cursor as u16, timer, mesh);
                }
            }
            // ... and the hall's animated props on the clip cursors the
            // displayed frame drew (`LEGAIA_SEAT_DANCE_PROPS`).
            if due
                && let Some(clips) = sc.seat_dance_props.take()
                && let Some(g) = self.session.host.world.minigames.dance.as_mut()
            {
                for (clip, cursor, passes) in clips {
                    g.seat_hall_prop_displayed(clip, cursor, passes);
                }
            }
            // ... and the pond's water on the displayed frame's swell
            // (`LEGAIA_DIAG_FISHING_SWELL`).
            if due && let Some(angle) = sc.seat_fishing_swell.take() {
                let mg = &mut self.session.host.world.minigames;
                mg.fishing_venue.seat_swell(angle);
            }
            // ... and the shore party on the displayed frame's clip cursors
            // (`LEGAIA_DIAG_FISHING_PARTY`).
            if due && let Some(c) = sc.seat_fishing_party.take() {
                self.session.host.world.minigames.fishing_venue.party_seat = Some(c);
            }
            // ... and the text balloon the displayed frame drew, or none
            // (`LEGAIA_SEAT_BALLOON`).
            if due && let Some(b) = sc.seat_balloon.take() {
                self.session.host.world.cutscene.text_balloon = b;
                // A seated balloon arrives unmeasured, as a spawned one
                // does, and the tick's own measure pass has already run
                // this frame: retail's spawner measures before the first
                // draw (`FUN_8003C764` -> `FUN_80035F04`), so measure now
                // or the captured frame shows the window without its line.
                legaia_engine_screens::field_messages::commit_text_balloon_measure(
                    &mut self.session.host.world,
                    &self.font,
                );
            }
            // ... and a captured cast's parts where retail's passes had put
            // them (`LEGAIA_SEAT_CAST_PARTS`).
            if due
                && let Some(parts) = sc.seat_cast_parts.take()
                && let Some(scene) = self.session.host.world.casting.active_summon.as_mut()
            {
                scene.install_part_snapshot(&parts);
            }
            // ... and the effect-script table parts' rotation clocks
            // (`LEGAIA_SEAT_ACTION_FX_PARTS`).
            if due && let Some(parts) = sc.seat_action_fx_parts.take() {
                self.session
                    .host
                    .world
                    .install_action_fx_part_snapshot(&parts);
            }
            // ... and the after-image ghosts where the capture's history
            // ring stood them (`LEGAIA_SEAT_GHOST_RING`).
            if due && let Some(ghosts) = sc.seat_ghost_ring.take() {
                legaia_engine_capture::ghost_ring::apply_ghost_ring(
                    &mut self.session.host.world,
                    &ghosts,
                );
            }
            // ... and the arrival's columns off a frame whose RAM holds none
            // (`LEGAIA_SEAT_ARRIVAL_GONE`): a replay reaches its first strike
            // inside their life, a fight rounds further on does not.
            if due && sc.seat_arrival_gone.take() {
                self.session.host.world.retire_stage_spawns();
            }
            // ... and the party's rotted limbs on the capture's status words.
            if due && sc.sweep.is_none() {
                for b in sc.battle_bars.iter().filter(|b| b.slot < 3) {
                    legaia_engine_capture::bar_seeds::reseat_rot(
                        &mut self.session.host.world,
                        b.slot,
                        b.status,
                    );
                }
            }
            // ... and the effect pool's billboards where retail's walker had
            // put them (`LEGAIA_SEAT_EFFECT_CHILDREN`).
            if due && let Some(children) = sc.seat_effect_children.take() {
                self.session
                    .host
                    .world
                    .install_effect_child_snapshot(&children);
            }
            // A capture taken mid-glide shows the shot as far along as
            // retail's mover had come (its frame-skip history, which no
            // replay reproduces): the gate carries the frames it had left on
            // the displayed frame, and this frame's view lands exactly there.
            if due
                && let Some(left) = sc.script_gate.as_ref().and_then(|g| g.glide_left)
                && left > 0
            {
                if let Some(pairs) = &sc.seat_glide_pairs {
                    self.session.camera.seat_glide_pairs(pairs);
                }
                self.session.camera.align_glide_frames_left(left);
            }
            // A scripted shot stands on the capture's eye X / Y and jitter
            // pair: the pair live when the shot snapped stays taken out of
            // it, and that is `rand()` history (`LEGAIA_SEAT_SHAKE`).
            if due && let Some([x, y, px, py]) = sc.seat_shake {
                self.session.camera.seat_shake([x, y], [px, py]);
            }
            // A capture no pose reaches stands the camera on this frame's
            // seats, and the tick's ghost bits read the pose before them: the
            // pass walks a table, and a seat's jump is none of retail's.
            //
            // Not on a sweep: a sweep films the play path on a pad script and
            // seats nothing, and re-running the pass after the tick there
            // ran it after the anim pass too - a defeat fade's first frame
            // drew additive one frame before the play path (and the page)
            // draws it, retail's order being ghost pass, presentation tick,
            // then the walker that raises the fade.
            if due && sc.sweep.is_none() && sc.battle_ghost_pose.is_none() {
                self.session.host.world.refresh_battle_camera_ghost();
            }
            if due && !sc.seat_battle_clips.is_empty() {
                legaia_engine_capture::clip_cursors::apply_clip_cursors(
                    &mut self.session.host.world,
                    &sc.seat_battle_clips,
                );
            }
            // A round prompt caught with its far framing still walking
            // stands the engine's arm as many frames short of its end
            // (`LEGAIA_SEAT_MENU_GLIDE_LEFT`).
            if due
                && let Some(left) = sc.seat_menu_glide_left
                && let Some(cam) = self.session.host.world.battle.camera.as_mut()
            {
                cam.align_menu_glide_frames_left(left);
                if let Some(shown) = sc.seat_menu_glide_pose {
                    cam.align_menu_glide_pose(shown, left);
                }
                // ... and on the pose the displayed pass's view build read,
                // where the state's sidecar holds it: its pitch and yaw too,
                // which the table's walk-back leaves to the engine's arm.
                if let Some(drawn) = drawn_capture_pose() {
                    cam.stand_on_pose(drawn);
                }
            }
            if sc.seat_recompiler {
                self.session.host.world.casting.recompiler_seat = true;
            }
            if sc.seat_sideband_seek.is_some() {
                self.session.host.world.casting.sideband_first_seek_seat = sc.seat_sideband_seek;
            }
            if sc.seat_sideband_stage.is_some() {
                self.session.host.world.casting.sideband_stage_seat = sc.seat_sideband_stage;
            }
            if sc.seat_drive_seek.is_some() {
                self.session.host.world.casting.drive_seek_seat = sc.seat_drive_seek;
            }
            if sc.seat_summon_read.is_some() {
                self.session.host.world.casting.summon_read_seat = sc.seat_summon_read;
            }
            if sc.seat_capture_read.is_some() {
                self.session.host.world.casting.capture_read_seat = sc.seat_capture_read;
            }
            // A capture child replays a recorded fight up to its gate, whose
            // depth words were seated against the recording drive's short
            // `0x6F` hold, not the modelled seek. A sweep films the play path
            // and seats nothing (lane E): the host pair's page plays the
            // modelled seek, so a seated window left the `0x6F` hold
            // first and every seeded cast parted from the page there.
            // Past the gate nothing is seated any more, so a recording made on
            // a drive that takes time to seek plays that drive's waits.
            use legaia_engine_core::world::CdTiming;
            if self.capture_gate_met()
                && self.session.host.world.toggles.battle_cd_timing != CdTiming::PcsxRedux
            {
                sc.recorded_seek_over.set(true);
            }
            self.session.host.world.casting.capture_seek_recorded =
                sc.sweep.is_none() && !sc.recorded_seek_over.get();
            // On the gate itself, not the frame a forced capture tick takes:
            // the seek runs from the state's instant.
            if self.capture_gate_met()
                && let Some(left) = sc.seat_capture_seek_left.take()
            {
                self.session.host.world.seat_capture_seek_left(left);
            }
            // `LEGAIA_CAPTURE_ARRIVAL=cue:<level>`: the gate opens on the
            // first frame at or past the capture's column level, up to a
            // frame's ramp over it; the columns stand on the capture's own
            // (`World::seat_arrival_cue`).
            if let Some(legaia_engine_capture::arrival_gate::ArrivalGate::Cue(level)) =
                sc.arrival_gate
                && std::env::var_os("LEGAIA_DIAG_ARRIVAL_CUE_UNSEATED").is_none()
                && self.capture_gate_met()
            {
                let was = self.session.host.world.seat_arrival_cue(level);
                if !was.is_empty() {
                    eprintln!("arrival cue: {was:?} seated on {level}");
                }
                // `LEGAIA_SEAT_ARRIVAL_POS=x,y,z`: and where the capture's
                // own columns stand (`World::seat_arrival_position`).
                static AT: std::sync::OnceLock<Option<[i16; 3]>> = std::sync::OnceLock::new();
                if let Some(at) = *AT.get_or_init(|| {
                    let v = std::env::var("LEGAIA_SEAT_ARRIVAL_POS").ok()?;
                    let mut it = v.split(',').map(|x| x.trim().parse::<i16>());
                    Some([it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?])
                }) {
                    let moved = self.session.host.world.seat_arrival_position(at);
                    if moved > 0 {
                        eprintln!("arrival position: {moved} spawns seated on {at:?}");
                    }
                }
            }
            // Ahead of the cast it forks: battle init clears the word.
            if let Some(n) = sc.seat_ai_counter
                && self.session.host.world.casting.active_summon.is_none()
            {
                self.session
                    .host
                    .world
                    .battle
                    .monster_ai_state
                    .set_counter(n);
            }
            if due {
                for &(slot, blend, lanes) in &sc.seat_tint_blends {
                    self.session
                        .host
                        .world
                        .seat_battle_tint_blend(slot, blend, lanes);
                }
                for &(slot, blend, lanes) in &sc.seat_dim_lanes {
                    self.session.host.world.seat_battle_dim(slot, blend, lanes);
                }
                for &(slot, lanes) in &sc.seat_arm_lanes {
                    self.session.host.world.seat_battle_arm_lanes(slot, lanes);
                }
            }
            if due && sc.seat_hud_glides_landed {
                self.session.host.world.battle.land_battle_hud_glides();
            }
            if due && sc.seat_move_label_unseen {
                self.session.host.world.battle.move_label_closed = true;
                self.session.host.world.battle.monster_move_label = None;
            }
            if due && let Some((actor, member, struck)) = sc.seat_hud_close {
                let targets: Vec<[i16; 2]> = sc.seat_hud_glides.iter().map(|g| g.target).collect();
                self.session
                    .host
                    .world
                    .seat_battle_hud_close(actor, member, struck, &targets);
            }
            if due {
                for g in &sc.seat_hud_glides {
                    // The combo cluster's anchor (placement record 80) glides
                    // in from `x = 328` onto `x = 168`
                    // (`battle_melee_hit_spark`'s record reads `(168, 168)`);
                    // the host owns its age.
                    if g.target[0] == 168 && (160..=176).contains(&g.target[1]) {
                        if let Some(c) = self.battle_hud.combo.as_mut() {
                            c.age = u16::from(g.elapsed);
                        }
                    } else if g.target == [328, 168]
                        && let Some((hits, total)) = sc.seat_combo_close
                    {
                        // The `0x51` close sends it back out to seat A; a
                        // replay that starts on the next actor never
                        // counted its hits, so the capture names them.
                        use legaia_engine_battle_vm::battle_value_readout::ComboStyle;
                        self.battle_hud.combo =
                            Some(legaia_engine_battle::battle_hud_state::ComboReadout {
                                style: if hits > 1 {
                                    ComboStyle::HitTotal
                                } else {
                                    ComboStyle::Damage
                                },
                                hits,
                                total,
                                age: u16::from(g.elapsed),
                                closing: true,
                                hidden: false,
                            });
                    } else {
                        // A row-aimed cast's value window: each row's name
                        // plate (records `0x60..`, seat B on row `192`) opens
                        // with its value record (`0x5C..`) on the same frame
                        // (`0x801E8128..`), so the plates' elapsed is the
                        // rows' glide too, which the host owns.
                        // The rows rest at `x = 16 / 92 / 168 / 244`
                        // (the value readout's `MULTI_ROW_X`).
                        if g.target[1] == 192
                            && [16, 92, 168, 244].contains(&g.target[0])
                            && let Some(m) =
                                self.battle_hud.multi_readout.as_mut().filter(|m| m.open)
                        {
                            m.age = u16::from(g.elapsed);
                        }
                        self.session
                            .host
                            .world
                            .seat_battle_hud_glide(g.target, g.elapsed);
                    }
                }
            }
            // The newest numeral on the struck slot, aged to the rise
            // retail's displayed frame drew (`LEGAIA_SEAT_POPUP_AGE`). Only
            // the age is seated: the renderer `FUN_801DF6B8` reads the struck
            // body's display trio `+0x3C..+0x40` on every draw
            // (`0x801DF758..0x801DF780`), so the anchor is the frame's own
            // readout trio, not the one the popup was pushed over.
            if let Some((slot, age)) = sc.seat_popup_age
                && due
                && !sc.popup_age_seated.get()
                && let Some(p) = self
                    .battle_hud
                    .popups
                    .iter_mut()
                    .filter(|p| p.slot == slot && p.status.is_none())
                    .min_by_key(|p| p.vsyncs)
            {
                p.vsyncs = age;
                // The renderer draws `0x10 * (age + step)` on a frame of
                // `step` vsyncs, its anchor `0x10 * age`.
                let w = &self.session.host.world;
                let step = if w.toggles.battle_sm_frame_cadence {
                    w.battle_frame_step()
                } else {
                    1
                };
                p.timer = (i32::from(age) + i32::from(step.max(1))) * 0x10;
                p.drawn_step = step.max(1);
                sc.popup_age_seated.set(true);
            }
            if due && let Some((page, slide)) = sc.seat_arts_list {
                self.session.host.world.battle.seat_arts_list(page, slide);
            }
            if due && let Some((width, plate)) = sc.seat_spirit_gauge {
                let ctx = &mut self.session.host.world.battle_ctx;
                ctx.spirit_bar_width = width;
                ctx.spirit_plate_value = plate;
            }
            if due && let Some(rgb) = sc.seat_clear {
                self.session.host.world.presentation.clear_rgb = rgb;
                self.session.host.world.presentation.clear_ramp = None;
            }
            if due && let Some(bias) = sc.seat_curve_bias {
                self.session.host.world.world_map.curve_bias = bias;
            }
            if due && let Some(f) = sc.seat_page_mark {
                self.session.host.world.seat_page_mark_frame(f);
            }
            if due && let Some(v) = sc.seat_play_clock {
                self.session.host.world.seat_play_clock(v);
            }
            if due && let Some(t) = sc.seat_cursor_timers {
                self.session.host.world.seat_pause_cursor_timers(t);
            }
            if due && let Some(t) = sc.seat_grade {
                self.session.host.world.seat_held_scene_grade(t);
            }
            if due && !sc.seat_lights.is_empty() {
                let world = &mut self.session.host.world;
                let step = world.clock.frame_step.max(1);
                for l in &sc.seat_lights {
                    world.seat_attached_light(l, step);
                }
            }
            if due
                && let Some(want) = sc.seat_sprite_wait
                && !sc.sprite_lead_seated.get()
            {
                sc.sprite_lead_seated.set(true);
                let world = &mut self.session.host.world;
                let have = sc
                    .script_gate
                    .as_ref()
                    .and_then(|g| g.context(world))
                    .map_or(want, |c| c.wait);
                let step = world.clock.frame_step.max(1);
                let lead = (want - have).max(0) as u16 / u16::from(step);
                let mut fx = std::mem::take(&mut world.presentation.fx);
                // The RAM's own widgets where the two sides hold as many:
                // the lines' clocks are their spawns' history, which the
                // record's wait only estimates. Run on by the wait otherwise.
                if !fx.seat_sprites(&sc.seat_sprites) {
                    for _ in 0..lead {
                        fx.advance_sprites(step, |i| world.system_flag_test(i));
                    }
                }
                world.presentation.fx_frame = fx.tick(0, |i| world.system_flag_test(i));
                world.presentation.fx = fx;
            }
            if due && let Some(p) = sc.seat_panel {
                let world = &mut self.session.host.world;
                let mut fx = std::mem::take(&mut world.presentation.fx);
                fx.panel = Some(p);
                world.presentation.fx_frame = fx.tick(0, |i| world.system_flag_test(i));
                world.presentation.fx = fx;
            }
            // A placement retail's RAM holds parked may have been parked by the
            // passes between the displayed frame and the capture: the screen
            // still shows it where it stood. The replay runs the same record,
            // so it knows the tile and the tick.
            let parked = |p: (i16, i16)| {
                let hide = legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;
                p.0 >= hide - 64 && p.1 >= hide - 64
            };
            let mut displayed_seats = Vec::new();
            for w in sc.seat_placements.iter().filter(|w| parked((w.x, w.z))) {
                let world = &self.session.host.world;
                let Some((Some(pos), heading, _)) = world.placement_own_seat(w.flat) else {
                    continue;
                };
                let mut seen = sc.last_on_map.borrow_mut();
                if !parked(pos) {
                    let mut stood = *w;
                    (stood.x, stood.z) = pos;
                    stood.heading = heading.map_or(w.heading, |h| h as u16);
                    seen.retain(|(_, s)| s.flat != w.flat);
                    seen.push((self.tick_no, stood));
                } else if due
                    && let Some(&(tick, stood)) = seen.iter().find(|(_, s)| s.flat == w.flat)
                {
                    let lag = 2 * u64::from(world.clock.frame_step.max(1));
                    if self.tick_no - tick <= lag {
                        displayed_seats.push(stood);
                    }
                }
            }
            // A placement the gate's record walks or turns inside the display
            // lag stands on the RAM's pose here, the replay being at the
            // RAM's pass: the screen still shows the one two passes back,
            // which the replay drew on its way. `conc3_mist_night_free`'s
            // Gala turns `0x133` a pass onto `0x800` and reaches it in the
            // newest pass. Only where the replay's pose is the state's to the
            // unit, on a gate parked on an op that drives another actor
            // (`ScriptGate::waits_on_another_actor`), and not on one already
            // taken the lag back (`ScriptGate::takes_displayed_frame`).
            let mut turned_seats = Vec::new();
            if sc
                .script_gate
                .as_ref()
                .is_some_and(|g| g.waits_on_another_actor() && !g.takes_displayed_frame())
            {
                let world = &self.session.host.world;
                let lag = 2 * u64::from(world.clock.frame_step.max(1));
                let mut poses = sc.recent_poses.borrow_mut();
                poses.retain(|(t, _)| t + lag >= self.tick_no);
                let seated: std::collections::BTreeMap<u16, _> = sc
                    .seat_placements
                    .iter()
                    .chain(&sc.seat_headings)
                    .map(|w| (w.flat, *w))
                    .collect();
                for (&flat, w) in &seated {
                    let Some((Some((x, z)), Some(h), _)) = world.placement_own_seat(flat) else {
                        continue;
                    };
                    let own = legaia_engine_capture::field_seeds::WalkerSeed {
                        flat,
                        x,
                        z,
                        heading: h as u16 & 0xFFF,
                    };
                    let ram = (w.x, w.z, w.heading & 0xFFF);
                    if due
                        && (own.x, own.z, own.heading) == ram
                        && let Some((_, then)) = poses
                            .iter()
                            .find(|(t, p)| t + lag == self.tick_no && p.flat == flat)
                        && (then.x, then.z, then.heading) != ram
                        && !parked((own.x, own.z))
                        && !parked((then.x, then.z))
                    {
                        turned_seats.push(*then);
                    }
                    poses.push((self.tick_no, own));
                }
            }
            if due {
                // What the seats below are about to move of the cast: an
                // actor the engine stood, turned or posed elsewhere.
                let world = &self.session.host.world;
                for c in &sc.seat_object_clips {
                    if let Some((_, _, Some(own))) = world.placement_own_seat(c.record)
                        && own != c.clip
                    {
                        eprintln!("capture seat: actor {} clip {own} -> {}", c.record, c.clip);
                    }
                }
                for (kind, list) in [
                    ("placement", &sc.seat_placements),
                    ("heading", &sc.seat_headings),
                    ("walker", &sc.seat_walkers),
                ] {
                    for w in list {
                        let Some((pos, heading, _)) = world.placement_own_seat(w.flat) else {
                            continue;
                        };
                        eprintln!(
                            "capture seat: {kind} {} {pos:?} {heading:?} -> ({}, {}) {}",
                            w.flat, w.x, w.z, w.heading
                        );
                    }
                }
                // A wanderer the engine's own stream has on its other move
                // (walking where retail's stands, or the reverse) takes
                // retail's clip first, so the cursor below lands on it.
                // `LEGAIA_DIAG_NO_WALKER_CLIP=1` keeps the engine's.
                if std::env::var_os("LEGAIA_DIAG_NO_WALKER_CLIP").is_none() {
                    for c in &sc.seat_object_clips {
                        let world = &mut self.session.host.world;
                        let Some(special) = world
                            .ambient_walker_slot(c.record)
                            .and_then(|slot| self.npc_bundle_special.get(&slot).copied())
                        else {
                            continue;
                        };
                        world.seed_ambient_walker_clip(
                            c.record,
                            c.clip,
                            self.npc_anim_bundles.0.as_ref(),
                            self.npc_anim_bundles.1.as_ref(),
                            special,
                        );
                    }
                }
                // A placement whose clip the gate's record changed inside the
                // display lag takes the clip the displayed pass drew, which a
                // capture's sidecar names (`LEGAIA_SEAT_SIDECAR_CLIPS`,
                // the flats).
                let displayed: Vec<u16> = std::env::var("LEGAIA_SEAT_SIDECAR_CLIPS")
                    .map(|v| v.split(',').filter_map(|f| f.trim().parse().ok()).collect())
                    .unwrap_or_default();
                for c in sc
                    .seat_object_clips
                    .iter()
                    .filter(|c| displayed.contains(&c.record))
                {
                    let world = &mut self.session.host.world;
                    let special = world
                        .placement_slot_of_flat(c.record)
                        .and_then(|slot| self.npc_bundle_special.get(&slot).copied())
                        .unwrap_or(false);
                    world.seed_displayed_placement_clip(
                        c.record,
                        c.clip,
                        self.npc_anim_bundles.0.as_ref(),
                        self.npc_anim_bundles.1.as_ref(),
                        special,
                    );
                }
                for c in &sc.seat_object_clips {
                    self.session.host.world.seed_object_prop_clip(
                        usize::from(c.record),
                        c.clip,
                        c.cursor,
                        c.flags,
                        c.rate,
                    );
                }
                if let Some(c) = sc.seat_player_clip {
                    self.session.host.world.seed_player_clip(
                        c.clip,
                        c.cursor,
                        c.flags,
                        c.rate,
                        c.record == 1,
                    );
                }
                if let Some((x, y, z)) = sc.seat_carried_player {
                    let was = self.session.host.world.seed_carried_player_seat(x, y, z);
                    if sc.carried_player_restore.get().is_none() {
                        sc.carried_player_restore.set(was);
                    }
                }
                for &(record, byte) in &sc.seat_object_flags {
                    self.session.host.world.seed_object_draw_flags(record, byte);
                }
                for &(record, model) in &sc.seat_object_models {
                    self.session
                        .host
                        .world
                        .seed_object_live_model(record, model);
                }
                for w in &sc.seat_placements {
                    self.session
                        .host
                        .world
                        .seed_placement_seat(w.flat, w.x, w.z, w.heading);
                }
                for s in &displayed_seats {
                    eprintln!(
                        "capture seat: placement {} parked inside the lag, at ({}, {})",
                        s.flat, s.x, s.z
                    );
                    self.session
                        .host
                        .world
                        .seed_placement_seat(s.flat, s.x, s.z, s.heading);
                }
                for w in &sc.seat_headings {
                    self.session
                        .host
                        .world
                        .seed_placement_heading(w.flat, w.x, w.z, w.heading);
                }
                for s in &turned_seats {
                    eprintln!(
                        "capture seat: placement {} moved inside the lag, at ({}, {}) {}",
                        s.flat, s.x, s.z, s.heading
                    );
                    let world = &mut self.session.host.world;
                    world.seed_placement_seat(s.flat, s.x, s.z, s.heading);
                    world.seed_placement_heading(s.flat, s.x, s.z, s.heading);
                }
                for &(flat, object, angles) in &sc.seat_looks {
                    self.session
                        .host
                        .world
                        .seed_placement_look(flat, object, angles);
                }
                for &(flat, pitch, roll) in &sc.seat_tilts {
                    self.session
                        .host
                        .world
                        .seed_placement_tilt(flat, pitch, roll);
                }
                for &(flat, h) in &sc.seat_object_headings {
                    if let Some(was) = self.session.host.world.seed_object_heading(flat, h)
                        && was != h
                    {
                        eprintln!("capture seat: object {flat} heading {was} -> {h}");
                    }
                }
                for &(flat, scale) in &sc.seat_scales {
                    if let Some(was) = self.session.host.world.seed_actor_scale(flat, scale)
                        && was != scale
                    {
                        eprintln!("capture seat: actor {flat} scale {was} -> {scale}");
                    }
                }
                for &(flat, colour, blend) in &sc.seat_tints {
                    if self.session.host.world.seed_actor_tint(flat, colour, blend) {
                        eprintln!("capture seat: actor {flat} tint {colour:08x} / {blend}");
                    }
                }
                for w in &sc.seat_walkers {
                    self.session
                        .host
                        .world
                        .seed_ambient_walker(w.flat, w.x, w.z, w.heading);
                }
                for m in &sc.seat_morphs {
                    self.session.host.world.seed_field_morph(
                        m.flat,
                        &m.weights,
                        &m.lanes,
                        m.done_mask,
                        m.env,
                    );
                }
                if let Some(b) = sc.seat_region_box
                    && self.session.host.world.seat_region_box(b)
                {
                    eprintln!("capture seat: walk region box {b:?}");
                }
                if let Some(w) = sc.seat_view_window {
                    let views = self.session.host.world.npcs.published_views_mut();
                    self.session.camera.seat_unset_view_window(views, w);
                }
                if let Some(ladder) = sc.seat_floor_ladder {
                    self.session.host.world.seed_floor_rungs(ladder);
                }
                if !sc.seat_floor_bobs.is_empty() {
                    let bobs: Vec<_> = sc
                        .seat_floor_bobs
                        .iter()
                        .map(|b| (b.rung, b.pos, b.vel, b.accel, b.target))
                        .collect();
                    self.session.host.world.seed_floor_ladder(&bobs);
                }
                self.session.host.world.seed_window_spawn_ladder(
                    sc.seat_window_actors
                        .iter()
                        .map(|a| (a.descriptor, (a.x, a.y, a.z))),
                );
                self.session.host.world.seed_morph_weight_actors(
                    sc.seat_morph_weights
                        .iter()
                        .map(|m| (m.up_rate, m.down_rate, m.weight, m.descending)),
                );
            }
        }
        // Capture harness: phase-align the battle idle orbit to the retail
        // state being compared (`LEGAIA_BATTLE_ORBIT_YAW`), on the captured
        // frame alone - the gate's, or the fixed tick's - as the headless
        // seed aligns it only where it samples. Aligned on every redraw, the
        // child's camera stood elsewhere than the seed's between ticks, and
        // a menu drive's glide-landed hold (`BattleDrive::reached`) parted
        // from it.
        let capture_frame = self.screenshot.as_ref().is_some_and(|sc| {
            if sc.battle_drive.is_some()
                || sc.phase_gate.is_some()
                || sc.arrival_gate.is_some()
                || sc.script_gate.is_some()
            {
                self.capture_phase_met()
            } else {
                self.tick_no >= sc.capture_tick
            }
        });
        // Capture harness: a field view off retail's framing
        // (`LEGAIA_CAPTURE_FIELD_KNOBS`), held on every field frame.
        if let Some([orbit, tilt, zoom]) = self.screenshot.as_ref().and_then(|sc| sc.field_knobs)
            && self.session.host.world.mode == SceneMode::Field
        {
            let cam = &mut self.session.camera;
            (cam.manual_orbit, cam.manual_tilt, cam.manual_zoom) = (orbit, tilt, zoom);
        }
        if let Some(yaw) = self.screenshot.as_ref().and_then(|sc| sc.battle_orbit_yaw)
            && self.session.host.world.mode == SceneMode::Battle
            && capture_frame
            && let Some(cam) = self.session.host.world.battle.camera.as_mut()
        {
            cam.align_orbit_yaw(yaw);
        }
        // The backdrop's slot-1 angle is a clock too
        // (`LEGAIA_BATTLE_BACKDROP_YAW`): hold it on the capture's.
        if let Some(yaw) = self
            .screenshot
            .as_ref()
            .and_then(|sc| sc.battle_backdrop_yaw)
            && self.session.host.world.mode == SceneMode::Battle
        {
            self.session.host.world.seed_battle_backdrop_slot_1_yaw(yaw);
            // A film that runs on from the capture's gate
            // (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`) lets go of the angle there:
            // retail's frame driver winds it on every frame after
            // (`World::tick_battle_backdrop_spin`), and held it stood the sky
            // still behind the whole strike.
            // The gate itself, not the capture frame: a film forces its
            // capture tick past the run (`LEGAIA_DIAG_CAPTURE_TICK`).
            // A film from a pre-cast state lets go on the cast's begin, the
            // recorder's own first frame: the state holds the angle the
            // fresh fight's intro would otherwise have wound on, and held to
            // the end it stood `rikuroa`'s horizon mist arc still through
            // the whole Fire Breath, where retail's sweeps across the HP-bar
            // settle `0x51`.
            if std::env::var_os("LEGAIA_DIAG_CAST_SEQ").is_some()
                && self.cast_film_begun()
                && let Some(sc) = self.screenshot.as_mut()
            {
                sc.battle_backdrop_yaw = None;
            }
        }
        // The burning-puff accumulator is a clock too
        // (`LEGAIA_BATTLE_BURN_ACCUM`): seated once, where the cast film
        // begins, then left to the frame driver. Held through the replay
        // before it, the puffs the replayed rounds shed moved the stream the
        // replay reaches its gate on (`balden_orb_v2_strike`).
        if let Some(acc) = self.screenshot.as_ref().and_then(|sc| sc.battle_burn_accum)
            && self.session.host.world.mode == SceneMode::Battle
            && std::env::var_os("LEGAIA_DIAG_CAST_SEQ").is_some()
            && self.cast_film_begun()
        {
            self.session.host.world.battle.burn_emit_accum = acc;
            // ... with the colour-wash block the turns before the cast left in
            // the battle context (`LEGAIA_SEAT_CAST_WASH=<offset>:<value>,..`).
            if let Ok(v) = std::env::var("LEGAIA_SEAT_CAST_WASH") {
                let wash = &mut self.session.host.world.casting.module_pres.wash;
                for (field, value) in v.split(',').filter_map(|e| e.split_once(':')) {
                    if let (Ok(field), Ok(value)) = (field.trim().parse(), value.trim().parse()) {
                        wash.store(field, value);
                    }
                }
            }
            // ... and what the thieves of the fight hold
            // (`LEGAIA_SEAT_STOLEN=<monster>:<item>:<took>,..`, the band at
            // `0x801C8FE0`), which a thief's death gives back with a caption.
            if let Ok(v) = std::env::var("LEGAIA_SEAT_STOLEN") {
                let band = &mut self.session.host.world.battle.steal;
                for cell in v.split(',') {
                    let f: Vec<u32> = cell
                        .split(':')
                        .filter_map(|w| w.trim().parse().ok())
                        .collect();
                    if let [m, item, took] = f[..]
                        && let Some(held) = band.stolen.get_mut(m as usize)
                    {
                        *held = item as u8;
                        band.took[m as usize] = took;
                    }
                }
            }
            // ... and the other members' MP, live and shown
            // (`LEGAIA_SEAT_PARTY_MP=<slot>:<+0x150>:<+0x174>,..`): the
            // recorder tops the live word up and leaves the readout's.
            if let Ok(v) = std::env::var("LEGAIA_SEAT_PARTY_MP") {
                for cell in v.split(',') {
                    let f: Vec<u16> = cell
                        .split(':')
                        .filter_map(|w| w.trim().parse().ok())
                        .collect();
                    if let [slot, live, shown] = f[..]
                        && let Some(a) = self.session.host.world.actors.get_mut(usize::from(slot))
                    {
                        a.battle.mp = live;
                        a.battle.mp_display = Some(shown);
                    }
                }
            }
            // ... and the stats a spell or an item changed earlier in the
            // fight (`LEGAIA_SEAT_PARTY_STATS=<slot>:<+0x158..+0x16A>,..`).
            if let Ok(v) = std::env::var("LEGAIA_SEAT_PARTY_STATS") {
                let b = &mut self.session.host.world.battle;
                for cell in v.split(',') {
                    let f: Vec<u16> = cell
                        .split(':')
                        .filter_map(|w| w.trim().parse().ok())
                        .collect();
                    let [
                        slot,
                        atk,
                        atk_base,
                        udf,
                        udf_base,
                        ldf,
                        ldf_base,
                        spd,
                        spd_base,
                        int,
                        int_base,
                    ] = f[..]
                    else {
                        continue;
                    };
                    let i = usize::from(slot);
                    if i >= b.attack.len() {
                        continue;
                    }
                    (b.attack[i], b.attack_base[i]) = (atk, atk_base);
                    b.defense_split[i] = Some((udf, ldf));
                    b.defense_base[i] = Some((udf_base, ldf_base));
                    b.defense[i] = udf.max(ldf);
                    (b.speed[i], b.speed_base[i]) = (spd, spd_base);
                    (b.accuracy[i], b.accuracy_base[i]) = (int, int_base);
                    b.evasion[i] = int;
                }
            }
            if let Some(sc) = self.screenshot.as_mut() {
                sc.battle_burn_accum = None;
            }
        }
        // An injected turn's drive (`LEGAIA_SEAT_VOICE_HEAD`), where it begins.
        if self
            .screenshot
            .as_ref()
            .is_some_and(|sc| sc.seat_voice_head.is_some())
            && std::env::var_os("LEGAIA_DIAG_CAST_SEQ").is_some()
            && self.cast_film_begun()
            && let Some(clip) = self
                .screenshot
                .as_mut()
                .and_then(|sc| sc.seat_voice_head.take())
        {
            self.session.host.world.stand_voice_seek_head_on_clip(clip);
        }
        // ... and, once a cast capture's gate holds, the summon close-up's
        // accumulator (`PhaseGate::accum_align`).
        // A film on a player's timing that runs on from the gate takes it once,
        // on the gate: the gate stays met for the rest of its state, and held
        // there the close-up stood still through `0x33` and opened the flash a
        // dozen passes behind the recording's.
        let film_on = super::redraw_present::CAST_SEQ_STARTED
            .load(std::sync::atomic::Ordering::Relaxed)
            && self.session.host.world.toggles.battle_cd_timing
                != legaia_engine_core::world::CdTiming::PcsxRedux;
        if let Some(gate) = self.screenshot.as_ref().and_then(|sc| sc.phase_gate)
            && !film_on
            && gate.met(&self.session.host.world)
        {
            gate.align_camera(&mut self.session.host.world);
            // ... then the screen fades as far on as the displayed frame's
            // own table had them (`LEGAIA_SEAT_FADE_LEAD`), past the flash
            // the alignment just re-ran to the gate's age.
            if let Some(n) = self
                .screenshot
                .as_ref()
                .and_then(|sc| sc.seat_fade_lead.take())
            {
                self.session.host.world.lead_screen_fades(n);
            }
        }
        // ... and a module shot still walking, onto the displayed frame's
        // pose (`LEGAIA_BATTLE_MODULE_CAM_ALIGN`,
        // `BattleCamera::align_module_shot`).
        if let Some((live, end)) = self
            .screenshot
            .as_ref()
            .and_then(|sc| sc.battle_module_cam_align)
            && self.session.host.world.mode == SceneMode::Battle
            && self.capture_phase_met()
            && let Some(cam) = self.session.host.world.battle.camera.as_mut()
        {
            cam.align_module_shot(live, end);
        }
        // ... and a summon close-up onto the body pair its displayed frame
        // was framed on (`LEGAIA_BATTLE_SUMMON_FOCUS`,
        // `BattleCamera::align_summon_focus`).
        if let Some(body) = self
            .screenshot
            .as_ref()
            .and_then(|sc| sc.battle_summon_focus)
            && self.session.host.world.mode == SceneMode::Battle
            && self.capture_phase_met()
            && let Some(cam) = self.session.host.world.battle.camera.as_mut()
        {
            cam.align_summon_focus(body);
        }
        // ... and its eye where retail's walker tasks name it
        // (`LEGAIA_BATTLE_SUMMON_EYE`, `BattleCamera::align_summon_eye`).
        if let Some(eye) = self.screenshot.as_ref().and_then(|sc| sc.battle_summon_eye)
            && self.session.host.world.mode == SceneMode::Battle
            && self.capture_phase_met()
            && let Some(cam) = self.session.host.world.battle.camera.as_mut()
        {
            cam.align_summon_eye(eye);
        }
        // ... and the module's victims on the displayed frame's ground
        // (`LEGAIA_BATTLE_MODULE_GROUND`).
        if self
            .screenshot
            .as_ref()
            .is_some_and(|sc| !sc.battle_module_ground.is_empty())
            && self.session.host.world.mode == SceneMode::Battle
            && self.capture_phase_met()
        {
            let snaps = self
                .screenshot
                .as_ref()
                .map(|sc| sc.battle_module_ground.clone())
                .unwrap_or_default();
            let _ = legaia_engine_capture::ground_snap::snap_battle_ground(
                &mut self.session.host.world,
                &snaps,
            );
        }
        // The capture band's stage cue on the captured phase
        // (`LEGAIA_BATTLE_BACKDROP_CUE`, `RetailBattle::capture_band_backdrop_cue`).
        if let Some(w) = self
            .screenshot
            .as_ref()
            .and_then(|sc| sc.battle_backdrop_cue)
            && self.session.host.world.mode == SceneMode::Battle
            && self.capture_phase_met()
        {
            self.session.host.world.seat_battle_backdrop_cue(w);
        }
        // ... and the latch the tint pass reads, down where the displayed
        // frame predates its raise (`LEGAIA_DIAG_DISPLAYED_LATCH_DOWN`,
        // `RetailBattle::displayed_latch_down`), with the bystander dim the
        // same commit raised.
        if self
            .screenshot
            .as_ref()
            .is_some_and(|sc| sc.battle_latch_down)
            && self.session.host.world.mode == SceneMode::Battle
            && self.capture_phase_met()
        {
            self.session.host.world.seat_battle_displayed_precommit();
        }
        if let Some(b) = self
            .screenshot
            .as_ref()
            .and_then(|sc| sc.battle_ambient_base)
            && self.session.host.world.mode == SceneMode::Battle
            && self.capture_phase_met()
        {
            self.session.host.world.battle.ambient_stored = [b; 3];
        }
        // A load-window capture stands the combatants on the capture's ground
        // on the window's first tick and frames on the engine's own law from
        // there (`ScreenshotConfig::seats_load_window`). HARNESS.
        if let Some(sc) = self.screenshot.as_ref().filter(|sc| sc.seats_load_window())
            && !sc.load_window_seated.get()
            && self.session.host.world.mode == SceneMode::Battle
            && legaia_engine_capture::battle_drive::SpanGate::Loading
                .phase_kind_held(&self.session.host.world)
        {
            sc.load_window_seated.set(true);
            let snaps = sc.battle_ground_snap.clone();
            let framed = legaia_engine_capture::ground_snap::snap_battle_ground(
                &mut self.session.host.world,
                &snaps,
            );
            // Retail's camera stands on the stand-off by now: the Done band
            // armed the same case 8 sixty vsyncs before the window opens
            // (`rim_elm_gimard_victory` filmed: the glide starts at vsync
            // `262` and lands at `318`, the window opens at `322`). The
            // replay's glide landed too, on its own ground, so the move
            // carries the camera to the stand-off on the capture's.
            if let (Some(pose), Some(cam)) =
                (framed, self.session.host.world.battle.camera.as_mut())
            {
                cam.stand_on_pose(pose);
            }
        }
        // The cast's own start: retail's camera at the acting seat's `0x0A`,
        // off the capture's pre-cast state (`LEGAIA_BATTLE_CAM_START`), so
        // the replay frames the cast on from where retail's did. HARNESS.
        if let Some(sc) = self.screenshot.as_ref()
            && let Some((slot, (live, _))) = sc.battle_cam_start
            && !sc.cam_start_seated.get()
            && self.session.host.world.mode == SceneMode::Battle
            && self.session.host.world.battle_ctx.action_state == 0x0A
            && self.session.host.world.battle_ctx.active_actor == slot
            && let Some(cam) = self.session.host.world.battle.camera.as_mut()
        {
            sc.cam_start_seated.set(true);
            if std::env::var_os("LEGAIA_DIAG_ROOT_PICK").is_some() {
                eprintln!(
                    "cast start: tick {} {:?} -> {live:?}",
                    self.tick_no,
                    cam.framing_pose()
                );
            }
            cam.stand_on_pose(live);
        }
        // The replay's own framing, pass by pass, for the walk-back's root
        // pick below (`LEGAIA_BATTLE_CAM_ALIGN_ALT`). HARNESS.
        if let Some(sc) = self
            .screenshot
            .as_ref()
            .filter(|sc| sc.battle_cam_align_alt.is_some() || !sc.battle_cam_open_words.is_empty())
            && self.session.host.world.mode == SceneMode::Battle
            && let Some(cam) = self.session.host.world.battle.camera.as_ref()
        {
            let pose = cam.framing_pose();
            let mut h = sc.cam_history.borrow_mut();
            if h.last() != Some(&pose) {
                h.push(pose);
                if h.len() > 8 {
                    h.remove(0);
                }
            }
        }
        // ... and, on the captured phase itself, the glide's origin
        // (`LEGAIA_BATTLE_CAM_ALIGN`, `BattleCamera::align_glide_origin`).
        if let Some((live, end)) = self
            .screenshot
            .as_ref()
            .filter(|sc| !sc.seats_load_window())
            .and_then(|sc| sc.battle_cam_align)
            && self.session.host.world.mode == SceneMode::Battle
            && self.capture_phase_met()
            && self.session.host.world.battle.camera.is_some()
        {
            // The replay's own pose on this tick, for a retake that keeps it
            // (`LEGAIA_BATTLE_CAM_OWN_DISPLAYED`). HARNESS.
            let own_displayed = self
                .screenshot
                .as_ref()
                .is_some_and(|sc| sc.battle_cam_own_displayed)
                .then(|| {
                    self.session
                        .host
                        .world
                        .battle
                        .camera
                        .as_ref()
                        .map(|c| c.framing_pose())
                })
                .flatten();
            // A walk-in capture's walk back across arm 0: the style candidate
            // nearest the replay's own pose stands in for it, every component
            // and the ghost bits alike (`LEGAIA_BATTLE_CAM_WALK_ENTRY`).
            // HARNESS.
            let walk_entry = own_displayed
                .filter(|_| std::env::var_os("LEGAIA_DIAG_CAPTURE_TICK").is_some())
                .and_then(|own| {
                    self.screenshot.as_ref().and_then(|sc| {
                        legaia_engine_capture::camera_align::pick_walk_entry(
                            &sc.battle_cam_walk_entry,
                            own,
                        )
                    })
                });
            let own_displayed = own_displayed.filter(|_| walk_entry.is_none());
            // A magic-band capture whose oldest re-armed pass has two exact
            // roots: each component takes the one the replay's own passes
            // land nearer (`pick_displayed_roots`), the replay's gate pose
            // being the newest entry and the displayed frame's two entries
            // before it. HARNESS.
            let live = match self.screenshot.as_ref().and_then(|sc| {
                let (alt, ram) = sc.battle_cam_align_alt?;
                let h = sc.cam_history.borrow();
                let gate = *h.last()?;
                let back = *h.get(h.len().checked_sub(3)?)?;
                let picked = legaia_engine_capture::camera_align::pick_displayed_roots(
                    live, alt, back, gate, ram,
                );
                if std::env::var_os("LEGAIA_DIAG_ROOT_PICK").is_some() {
                    eprintln!(
                        "root pick: low {live:?} high {alt:?} back {back:?} gate {gate:?} ram {ram:?} -> {picked:?}"
                    );
                }
                Some(picked)
            }) {
                Some(p) => p,
                None => live,
            };
            // Stand the combatants on the capture's own ground first, and
            // align against the framing the camera's law arms there
            // (`LEGAIA_BATTLE_GROUND_SNAP`, `ground_snap`).
            let snaps = self
                .screenshot
                .as_ref()
                .map(|sc| sc.battle_ground_snap.clone())
                .unwrap_or_default();
            let world = &mut self.session.host.world;
            let armed =
                legaia_engine_capture::ground_snap::snap_battle_ground(world, &snaps).map(|t| {
                    legaia_engine_capture::ground_snap::strike_heading_target(world, t, end, None)
                });
            // On a display-lag retake the frame is two game frames older than
            // the RAM the endpoints were read from, and the framing armed
            // here may stand a step of yaw drift or depth ramp short of them;
            // a component the gate tick's framing agrees on (the first run
            // carried it over, `LEGAIA_BATTLE_CAM_GATE_TARGET`) takes the
            // gate's (`retake_align_target`). The gate tick keeps its own for
            // the retake it names.
            let gate_target = self
                .screenshot
                .as_ref()
                .and_then(|sc| sc.battle_cam_gate_target);
            if let Some(sc) = self.screenshot.as_ref()
                && gate_target.is_none()
            {
                sc.gate_cam_target.set(armed);
            }
            let target = match (armed, gate_target) {
                (Some(a), Some(g)) => {
                    Some(legaia_engine_battle_vm::battle_cam_script::retake_align_target(a, g, end))
                }
                (a, _) => a,
            };
            // A Done-band capture's displayed pose, where the glide walks
            // retail's own table (`LEGAIA_BATTLE_CAM_ALIGN_DISPLAYED`).
            let displayed = self
                .screenshot
                .as_ref()
                .and_then(|sc| sc.battle_cam_align_displayed);
            let world = &mut self.session.host.world;
            let mask = match (world.battle.camera.as_mut(), target) {
                (Some(cam), Some(target)) => {
                    let (shown, held) = match displayed {
                        // Judged on the components the walk back moved: one
                        // retail holds still reads the same either way
                        // (`BattleCamera::glide_endpoint_matches_walked`).
                        // A component both framings hold takes the displayed
                        // value whatever the two endpoints read: it is the
                        // strike walk's leftover, not a framing
                        // (`BattleCamera::framing_held_components`).
                        Some((shown, _))
                            if cam.glide_endpoint_matches_walked(end, target, live, shown) =>
                        {
                            (shown, cam.framing_held_components(end, target, live))
                        }
                        _ => (live, 0),
                    };
                    // A capture-band module's own shot still walking (`0x70`
                    // arms no framing; a slot-B arm built the table once)
                    // whose endpoints are retail's where the glide's are
                    // not: its walk takes retail's pose on the shot's
                    // increments, as a summon module's does
                    // (`BattleCamera::align_module_shot`). Otherwise the
                    // glide's origin.
                    let mut glide = cam.clone();
                    let by_glide = glide.align_glide_origin_to(shown, end, target)
                        | glide.seat_pose_components(shown, held);
                    // A yaw the ease band placed short of the engine's own
                    // endpoint draws retail's (`BattleCamera::seat_eased_yaw`).
                    glide.seat_eased_yaw(shown, end, target, by_glide);
                    let mut shot = cam.clone();
                    let by_shot = shot.align_module_shot(live, end);
                    if by_shot.count_ones() > by_glide.count_ones() {
                        *cam = shot;
                        by_shot
                    } else {
                        *cam = glide;
                        by_glide
                    }
                }
                _ => 0,
            };
            let mask = if self
                .screenshot
                .as_ref()
                .is_some_and(|sc| sc.seat_cam_behind_commit)
                && let Some(cam) = world.battle.camera.as_mut()
            {
                cam.align_commit_pass(live);
                0xFF
            } else {
                mask
            };
            // A strike loop: case 7 re-arms every pass, so the RAM's pose
            // walked back is the displayed frame's on every component, whatever
            // the replay's body pairs put the framing on
            // (`RetailBattle::stand_on_displayed_pose`).
            let mask = if let Some(pose) = walk_entry
                && let Some(cam) = self.session.host.world.battle.camera.as_mut()
            {
                cam.stand_on_pose(pose);
                0xFF
            } else if self
                .screenshot
                .as_ref()
                .is_some_and(|sc| sc.battle_cam_stand_displayed)
                && let Some(cam) = self.session.host.world.battle.camera.as_mut()
            {
                let mut shown = displayed.map_or(live, |(shown, _)| shown);
                if let Some(sc) = self.screenshot.as_ref() {
                    shown = legaia_engine_capture::camera_align::pick_open_words(
                        shown,
                        end,
                        &sc.cam_history.borrow(),
                        &sc.battle_cam_open_words,
                    );
                }
                cam.stand_on_pose(shown);
                0xFF
            } else {
                mask
            };
            // A monster's magic-band retake on a shot still walking: the
            // displayed frame is the framing the shot replaced, and `live`
            // is retail's pose walked back onto it along the RAM's table.
            // The replay's own case 6 carries the camera history of its own
            // rounds (`RetailBattle::monster_magic_band_age`).
            // A capture-band retake across the band's entry reads the same
            // pose (`RetailBattle::retake_across_band_entry`).
            if live != end
                && std::env::var_os("LEGAIA_DIAG_CAPTURE_TICK").is_some()
                && self.screenshot.as_ref().is_some_and(|sc| {
                    sc.retake_shot_only
                        || (sc.retake_across_entry
                            && sc
                                .battle_drive
                                .as_ref()
                                .is_some_and(|d| !d.in_action_state(&self.session.host.world)))
                })
                && let Some(cam) = self.session.host.world.battle.camera.as_mut()
            {
                cam.stand_on_pose(live);
            }
            // A turning shot's retake: the yaw it took over.
            if let Some(yaw) = self.screenshot.as_ref().and_then(|sc| sc.retake_yaw)
                && std::env::var_os("LEGAIA_DIAG_CAPTURE_TICK").is_some()
                && let Some(cam) = self.session.host.world.battle.camera.as_mut()
            {
                let mut pose = cam.framing_pose();
                pose.yaw = yaw;
                cam.stand_on_pose(pose);
            }
            // ... or the whole pose it stood on.
            if let Some(pose) = self.screenshot.as_ref().and_then(|sc| sc.retake_pose)
                && std::env::var_os("LEGAIA_DIAG_CAPTURE_TICK").is_some()
                && let Some(cam) = self.session.host.world.battle.camera.as_mut()
            {
                cam.stand_on_pose(pose);
            }
            // A walk that began inside the display lag: the displayed frame
            // is the replay's own, not the walk back's
            // (`RetailBattle::walk_entry_displayed`).
            if let Some(pose) = own_displayed
                && std::env::var_os("LEGAIA_DIAG_CAPTURE_TICK").is_some()
                && let Some(cam) = self.session.host.world.battle.camera.as_mut()
            {
                if std::env::var_os("LEGAIA_DIAG_ROOT_PICK").is_some() {
                    eprintln!("own displayed: {pose:?}");
                }
                cam.stand_on_pose(pose);
            }
            // The walk-in candidate is the displayed pose, and the ghost bits
            // are read on it: the pass behind it walked the band entry's
            // table, which the RAM no longer holds.
            let ghost_pose =
                walk_entry.or_else(|| self.screenshot.as_ref().and_then(|sc| sc.battle_ghost_pose));
            let world = &mut self.session.host.world;
            // The near-camera ghost bits are derived from the pose, and the
            // tick computed them on the unaligned one. Re-derive them only
            // when every component took retail's value: a partly aligned
            // pose is neither retail's camera nor the engine's own.
            if mask == 0xFF {
                // Every component took retail's pose, so the framing no
                // longer reads the engine's bodies: the body pairs a seat
                // stood a pose-mismatched body on served the framing law
                // only, and the frame draws each body where retail's live
                // pair puts it - its pose drawn from the live pair, as
                // `FUN_80048A08` draws it - not shifted by the gap between
                // the two poses' centroids (`battle_vahn_tri_somersault_super`:
                // Vahn `62` and the reacting monster `76` units off retail's
                // pairs on their body snaps).
                if snaps.iter().any(|s| s.body.is_some()) {
                    let live: Vec<_> = snaps
                        .iter()
                        .copied()
                        .map(|mut s| {
                            s.body = None;
                            s
                        })
                        .collect();
                    let _ = legaia_engine_capture::ground_snap::snap_battle_ground(world, &live);
                }
                match ghost_pose {
                    Some(pose) => world.refresh_battle_camera_ghost_on(pose),
                    None => world.refresh_battle_camera_ghost(),
                }
            } else if let Some(pose) = ghost_pose
                && own_displayed.is_none()
                && (0x6E..=0x71).contains(&world.battle_ctx.action_state)
            {
                // In the capture band only the near-camera test sets a bit
                // (the target-selection row arm is `0x28..=0x2E`'s), and it
                // reads the camera it is handed: retail's pose names the bits
                // whatever the alignment took (`battle_uru2_nurga_glare_mid_cast`,
                // the second Nurga faint as retail draws it). A magic-band
                // frame keeps the replay's bits, which its row arm set.
                world.refresh_battle_camera_ghost_on(pose);
            } else if let Some((shown, _)) =
                self.screenshot.as_ref().and_then(|sc| sc.battle_cam_align)
                && (0x1E..=0x20).contains(&world.battle_ctx.action_state)
            {
                // The strike band has no row arm either, so its bits are the
                // near-camera test's on retail's camera rather than on the
                // replay's own glide, which a partial alignment leaves
                // standing (`battle_garmel_party_noa_lizard_tail_mid`: the
                // replay's pose ghosted Vahn, `1624` units from the test
                // point against a radius of `1228` on retail's; the
                // displayed pose and the pass-older ghost pose agree there).
                // The displayed pose is the one the alignment aimed at, and
                // the one `battle_ropeway_party_noa_sonic_javelin_open`'s
                // frame confirms where the two part.
                world.refresh_battle_camera_ghost_on(shown);
            } else if let Some(pose) = ghost_pose
                && world.battle.victory.is_some()
            {
                // Past the battle-end signal the action SM has stopped, so no
                // row arm runs and the bits are the near-camera test's alone,
                // on retail's camera rather than the replay's own: the replay
                // ends its fight on other ground, and its camera's test point
                // ghosted Noa on `battle_jou_gala_finisher_results_retail`
                // where retail's RAM holds every party `+0x08` clear.
                world.refresh_battle_camera_ghost_on(pose);
            }
            // A seat the displayed frame drew elsewhere than the RAM's ground
            // (`LEGAIA_BATTLE_DISPLAYED_SEAT`): moved after the alignment, so
            // the camera keeps the framing the RAM's ground armed.
            let seats = self
                .screenshot
                .as_ref()
                .map(|sc| sc.battle_displayed_seat.clone())
                .unwrap_or_default();
            // ... and posed on the clip that frame shows
            // (`LEGAIA_SEAT_DISPLAYED_CLIPS`).
            let clips = self
                .screenshot
                .as_ref()
                .map(|sc| sc.seat_displayed_clips.clone())
                .unwrap_or_default();
            if !seats.is_empty() || !clips.is_empty() {
                let world = &mut self.session.host.world;
                let _ = legaia_engine_capture::ground_snap::snap_battle_ground(world, &seats);
                legaia_engine_capture::clip_cursors::apply_displayed_clips(world, &clips);
                if mask == 0xFF {
                    match ghost_pose {
                        Some(pose) => world.refresh_battle_camera_ghost_on(pose),
                        None => world.refresh_battle_camera_ghost(),
                    }
                }
            }
            // ... and drawn before its node's floor clip rose
            // (`LEGAIA_SEAT_DISPLAYED_FLOOR_CLIP`): through the dispatcher,
            // not the table renderer.
            let unclipped = self
                .screenshot
                .as_ref()
                .map(|sc| sc.seat_displayed_floor_clip.clone())
                .unwrap_or_default();
            for slot in unclipped {
                if let Some(a) = self.session.host.world.actors.get_mut(slot) {
                    a.battle.floor_clip = false;
                }
            }
            // The frame on screen is the last actor's Done tail, whose ghost
            // bits the capture's setup state has since cleared.
            if let Some(legaia_engine_capture::battle_drive::BattleDrive::Action {
                steer:
                    legaia_engine_capture::battle_drive::ActionSteer {
                        prior: Some(prior), ..
                    },
                ..
            }) = self.screenshot.as_ref().and_then(|sc| sc.battle_drive)
            {
                let world = &mut self.session.host.world;
                let (seat, target) = prior.engine_seats(world.party.party_count.clamp(1, 3));
                world.refresh_prior_action_ghost(seat, prior.category, target);
            }
            // Bystanders the make-way step moved inside the display lag
            // (`LEGAIA_BATTLE_DISPLAYED_BYSTANDERS`), stood on the displayed
            // ground after the ghost bits: those stay the RAM ground's.
            let bystanders = self
                .screenshot
                .as_ref()
                .map(|sc| sc.battle_displayed_bystanders.clone())
                .unwrap_or_default();
            if !bystanders.is_empty() {
                let world = &mut self.session.host.world;
                let _ = legaia_engine_capture::ground_snap::snap_battle_ground(world, &bystanders);
            }
        }
        self.seat_drawn_capture_camera();
        self.seat_drawn_capture_bodies();
        self.seat_drawn_capture_ghosts();
        self.seat_drawn_capture_rand();
        self.nudge_capture_camera();
    }

    /// `LEGAIA_SEAT_DRAW_RAND=<word>`: the BIOS `rand()` stream word a
    /// battle capture's frame deals its draw-time words from (the jittered
    /// default-arm rings, `FUN_80028158` shapes `4` / `5`). The retail-compare
    /// image channel sets it from the state's seed word `0x80009010`, taken
    /// back over the draws of the passes since the displayed one. HARNESS.
    fn seat_drawn_capture_rand(&mut self) {
        static SEED: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
        let Some(seed) = *SEED.get_or_init(|| {
            std::env::var("LEGAIA_SEAT_DRAW_RAND")
                .ok()
                .and_then(|v| v.trim().parse().ok())
        }) else {
            return;
        };
        if self.session.host.world.mode != SceneMode::Battle || !self.capture_phase_met() {
            return;
        }
        self.session.host.world.seat_battle_draw_rand_seed(seed);
    }

    /// `LEGAIA_SEAT_BATTLE_DRAWN_CAM=pitch,yaw,tx,ty,tz,fx,fy,fz,roll`: the
    /// pose a battle capture's frame draws, stood on after every other seat.
    /// The retail-compare image channel sets it from a state's displayed-frame
    /// sidecar: the camera words the displayed pass's view build read
    /// (`FUN_80026F50`), which the RAM's walk-backs can leave a landed word
    /// off. HARNESS.
    fn seat_drawn_capture_camera(&mut self) {
        let Some(p) = drawn_capture_pose() else {
            return;
        };
        if self.session.host.world.mode != SceneMode::Battle || !self.capture_phase_met() {
            return;
        }
        if let Some(cam) = self.session.host.world.battle.camera.as_mut() {
            cam.stand_on_pose(p);
        }
    }

    /// `LEGAIA_SEAT_BATTLE_DRAWN_BODIES=seat:x:z:heading:clip:cursor,..`: where
    /// a battle capture's frame draws each retail seat's body, stood on after
    /// every other seat. The retail-compare image channel sets it from a
    /// state's displayed-frame sidecar (its `body` rows): an approach carries
    /// the attacker's pair, clip and cursor on every pass, so the RAM's words
    /// are two or three passes past the ones on screen. HARNESS.
    fn seat_drawn_capture_bodies(&mut self) {
        static BODIES: std::sync::OnceLock<Vec<[i32; 6]>> = std::sync::OnceLock::new();
        let bodies = BODIES.get_or_init(|| {
            std::env::var("LEGAIA_SEAT_BATTLE_DRAWN_BODIES")
                .unwrap_or_default()
                .split(',')
                .filter_map(|e| {
                    let f: Vec<i32> = e.split(':').filter_map(|t| t.trim().parse().ok()).collect();
                    f.try_into().ok()
                })
                .collect()
        });
        if bodies.is_empty()
            || self.session.host.world.mode != SceneMode::Battle
            || !self.capture_phase_met()
        {
            return;
        }
        let bars = self
            .screenshot
            .as_ref()
            .map(|sc| sc.battle_bars.clone())
            .unwrap_or_default();
        let world = &mut self.session.host.world;
        // A monster the replay's lead-in felled stands up first: its defeat
        // fade draws no body for the pose to land on.
        legaia_engine_capture::bar_seeds::revive_felled_seats(world, &bars);
        let map = world.battle_seat_map();
        for &[seat, x, z, heading, clip, cursor] in bodies {
            let Some(slot) = map.engine(seat as u8) else {
                continue;
            };
            let slot = usize::from(slot);
            if world.seat_battle_clip_cursor(slot, clip as u8, cursor)
                || world.seat_displayed_battle_clip(slot, clip as u8, cursor)
            {
                world.settle_seated_clips();
            }
            let snap = legaia_engine_capture::ground_snap::GroundSnap {
                slot: slot as u8,
                x: x as i16,
                z: z as i16,
                facing: Some(heading as u16),
                body: None,
            };
            let _ = legaia_engine_capture::ground_snap::snap_battle_ground(world, &[snap]);
        }
    }

    /// `LEGAIA_SEAT_BATTLE_DRAWN_GHOSTS=seat,..` (`none` for an empty list):
    /// the retail seats a battle capture's frame draws as near-camera ghosts,
    /// every other body solid. The retail-compare image channel sets it from
    /// a state's displayed-frame sidecar, whose tint rows hold each node's
    /// mode word `+0x08` on the displayed pass; the RAM's word is a later
    /// pass's. HARNESS.
    fn seat_drawn_capture_ghosts(&mut self) {
        static SEATS: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
        let Some(retail) = SEATS.get_or_init(|| {
            let v = std::env::var("LEGAIA_SEAT_BATTLE_DRAWN_GHOSTS").ok()?;
            Some(v.split(',').filter_map(|t| t.trim().parse().ok()).collect())
        }) else {
            return;
        };
        if self.session.host.world.mode != SceneMode::Battle || !self.capture_phase_met() {
            return;
        }
        let world = &mut self.session.host.world;
        let map = world.battle_seat_map();
        let slots: Vec<u8> = retail
            .iter()
            .filter_map(|&r| map.engine(r))
            .map(|e| usize::from(e) as u8)
            .collect();
        world.seat_battle_ghosts(&slots);
    }

    /// `LEGAIA_DIAG_BATTLE_CAM_NUDGE=pitch,yaw,tx,ty,tz,fx,fy,fz`: the pose a
    /// battle capture's frame draws, moved by that many units after every
    /// seat, and printed (`battle cam: ...`). All zeros prints alone. Whether
    /// a still's loss is its camera's is one sweep of this
    /// (`scripts/ci/still-camera-fit.py`). HARNESS.
    fn nudge_capture_camera(&mut self) {
        static NUDGE: std::sync::OnceLock<Option<[f32; 8]>> = std::sync::OnceLock::new();
        let Some(d) = *NUDGE.get_or_init(|| {
            let v: Vec<f32> = std::env::var("LEGAIA_DIAG_BATTLE_CAM_NUDGE")
                .ok()?
                .split(',')
                .filter_map(|t| t.trim().parse().ok())
                .collect();
            v.try_into().ok()
        }) else {
            return;
        };
        if self.session.host.world.mode != SceneMode::Battle || !self.capture_phase_met() {
            return;
        }
        if let Some(cam) = self.session.host.world.battle.camera.as_mut() {
            let mut p = cam.framing_pose();
            eprintln!("battle cam: tick {} {p:?}", self.tick_no);
            p.pitch += d[0];
            p.yaw += d[1];
            for i in 0..3 {
                p.tr[i] += d[2 + i];
                p.focus[i] += d[5 + i];
            }
            cam.stand_on_pose(p);
        }
    }

    /// Fold the script-animated floor-height ladder into the four baked
    /// field draw lists.
    pub(super) fn apply_floor_wave(&mut self) {
        // The scene floor-height ladder is script-animated (op `0x4C`
        // nibble-9): fold whatever the ticks above moved it by into the four
        // baked field draw lists, so the drawn ground undulates with the walk
        // heightfield instead of staying at the disc-static tier. A no-op -
        // and not even an iteration - on a scene whose script leaves the
        // ladder alone.
        {
            let Self {
                field_floor_wave,
                field_terrain_draws,
                field_terrain_color_draws,
                field_placement_draws,
                field_placement_color_draws,
                field_placement_window_keys,
                field_placement_color_window_keys,
                session,
                ..
            } = self;
            field_floor_wave.apply(
                &session.host.world,
                [
                    field_terrain_draws,
                    field_terrain_color_draws,
                    field_placement_draws,
                    field_placement_color_draws,
                ],
                [
                    field_placement_window_keys,
                    field_placement_color_window_keys,
                ],
            );
        }
    }

    /// The visible-tile crop for this frame, with the ground wave, the
    /// cropped ground and the lit env meshes synced to it.
    pub(super) fn sync_field_view(
        &mut self,
    ) -> Option<legaia_engine_scene::field_view_window::ViewCells> {
        // Diag: `LEGAIA_DIAG_FOLLOW_KNOBS=orbit,tilt,zoom` pins the user's
        // follow knobs (radians, radians, factor) every frame - the mouse
        // drag / wheel a screenshot run cannot send.
        if let Some([orbit, tilt, zoom]) =
            std::env::var("LEGAIA_DIAG_FOLLOW_KNOBS")
                .ok()
                .and_then(|s| {
                    let v: Vec<f32> = s.split(',').filter_map(|t| t.trim().parse().ok()).collect();
                    <[f32; 3]>::try_from(v).ok()
                })
        {
            let cam = &mut self.session.camera;
            cam.manual_orbit = orbit.rem_euclid(std::f32::consts::TAU);
            cam.manual_tilt = tilt;
            cam.manual_zoom = zoom;
        }
        // The distance preset comes in where scenery stands behind retail's
        // lens (the shared kernel the browser play page runs too).
        if !self.field_debug_camera {
            legaia_engine_world_views::preset_room::settle(
                &self.session.host.world,
                &mut self.session.camera,
                &self.field_occluders,
            );
        }
        // Retail's visible-tile crop: the cell rectangle the field render
        // library walks this frame (`field_view_window`, the shared kernel the
        // browser play page asks too). The terrain draws are gated per draw
        // below; the ground re-uploads a cropped index list whenever the
        // rectangle moves.
        let framing = legaia_engine_world_views::field_view_window::crop_framing_at(
            &self.session.host.world,
            &self.session.camera,
            self.field_debug_camera,
            self.view_widen(),
        );
        let view_cells = legaia_engine_world_views::field_view_window::field_view_cells_under(
            &self.session.host.world,
            self.session.frame_draw_mode(),
            framing,
        );
        // The ground's own rectangle: the field's, or on the overworld the
        // PROT 0901 emitter's (`floor_view_cells_under`).
        let ground_cells = legaia_engine_world_views::field_view_window::floor_view_cells_under(
            &self.session.host.world,
            self.session.frame_draw_mode(),
            framing,
        );
        self.sync_ground_wave();
        self.sync_ground_crop(ground_cells.as_ref());
        // The env draws' light-source rows follow the live field light
        // (op `4C 8A` mid-scene).
        self.sync_field_lit_meshes();
        view_cells
    }

    /// Start a windowed movie a tick this frame triggered, and draw the
    /// current one. Returns `true` when a movie owns the frame (the scene
    /// render is skipped).
    pub(super) fn service_windowed_cutscene(&mut self) -> bool {
        // A tick this frame may have flipped the world into
        // SceneMode::Cutscene (field-VM FMV-trigger op). Start
        // windowed STR playback if so; a cut/missing slot drains the
        // trigger as a no-op (mirrors the headless `play` loop).
        if self.cutscene.is_none() {
            self.try_start_windowed_cutscene();
            // Its two skip arms (cut slot, undecodable STR) call
            // `finish_cutscene` themselves, and retail transfers control
            // whether or not the movie played - so the hand-off has to drain
            // here too. Safe beside the drain at the top of this handler:
            // both go through `World::take_finished_fmv`, so whichever runs
            // first is the only one that transfers.
            self.apply_fmv_handoff();
        }
        // While a cutscene plays, the window shows the video and the
        // scene render is skipped entirely.
        if self.cutscene.is_some() {
            self.render_windowed_cutscene();
            self.win.request_redraw();
            return true;
        }
        false
    }

    /// The battle render edge, the phase-scripted battle camera and the
    /// battle ground's ambient colour.
    pub(super) fn sync_battle_frame(&mut self) {
        // On a Field<->Battle transition, upload/drop monster meshes
        // and swap the VRAM. Must run before the render borrows
        // `uploaded_vram` below (this method may re-upload it).
        self.sync_battle_render();
        // Step the phase-scripted battle camera (dialogue close-up / far
        // menu framing + idle orbit / submenu close-up, with the measured
        // glides between). After `sync_battle_render` so battle entry sees
        // `battle_stage_mesh`; before the render borrow reads the pose.
        self.tick_battle_camera();
        // A cast recording's opening: the pose retail's recording stood on,
        // on the cast begin, or for a film that opens on the capture's own
        // gate (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`) on that gate's tick.
        // A gate film's drive plays the round through its own `0x28` first,
        // so it seats on the gate alone.
        let on_gate = std::env::var("LEGAIA_DIAG_CAST_SEQ_BEGIN").as_deref() == Ok("gate");
        let seat_now = if on_gate {
            self.capture_gate_met()
        } else {
            {
                let world = &self.session.host.world;
                world.battle.film_begins_on(world.battle_ctx.action_state)
            }
        };
        // A gate film's scroller seed lands on the recording's opening frame
        // (`World::land_vram_rect_seed_at_opening`), before the frame draws.
        if on_gate
            && seat_now
            && let Some(vram) = self.battle_vram.as_mut()
            && self.session.host.world.land_vram_rect_seed_at_opening(vram)
            && let Some(r) = self.win.renderer.as_ref()
        {
            match r.upload_vram(vram) {
                Ok(v) => {
                    self.battle_vram_generation = Some(v.generation());
                    self.uploaded_vram = Some(v);
                }
                Err(e) => log::error!("play-window: seed landing VRAM re-upload: {e:#}"),
            }
        }
        if let Some(sc) = self.screenshot.as_ref() {
            let world = &mut self.session.host.world;
            // Ahead of the seed for a run, which the seed itself frames.
            let party = world.battle_ctx.active_actor < world.party.party_count;
            let pose_now = if on_gate {
                seat_now
            } else {
                world
                    .battle
                    .film_seats_on(world.battle_ctx.action_state, party)
            };
            if pose_now
                && let Some(pose) = sc.cast_seq_seat_pose.take()
                && let Some(cam) = world.battle.camera.as_mut()
            {
                cam.stand_on_pose(pose);
                // A film opening mid shot walks on retail's table.
                if let Some((end, left)) = sc.seat_module_shot.take() {
                    let raw_z = (end.tr[2] * 160.0 / 256.0).ceil() as i32;
                    cam.arm_module_shot(end, raw_z, u32::from(left));
                }
            }
            // A spell film's effect pool: the state's, walked on to the cast
            // begin. The replay's idle clips shed their puffs on its own
            // clock (Garnet's victim, every thirty vsyncs).
            if !on_gate
                && seat_now
                && let Some(sweeps) = sc.film_pool_sweeps.take()
            {
                world.seat_film_effect_pool(
                    &sc.seat_effect_children.take().unwrap_or_default(),
                    &sc.seat_effect_masters.take().unwrap_or_default(),
                    sweeps,
                );
            }
            // A gate film stands the action's plates where the state's glide
            // table holds them (`LEGAIA_SEAT_HUD_GLIDES`, the RAM's records
            // on a film): the replay raised them on its own timing, and a
            // state saved inside the opening glides shows them still rising.
            // The combo cluster's records are the host's and stay as played.
            if on_gate && seat_now && !sc.film_hud_glides_seated.replace(true) {
                // The trail scratch the film's first strike draws onto.
                if let Some(s) = sc.seat_trail_scratch {
                    world.battle.trail_scratch = s;
                }
                for g in &sc.seat_hud_glides {
                    if g.target[0] != 168 && g.target != [328, 168] {
                        world.seat_battle_hud_glide(g.target, g.elapsed);
                    }
                }
            }
            // A gate film seats the acting body's clip cursor on the gate
            // with the pose: the capture's own clip seeds are the displayed
            // frame's, two passes behind the RAM the gate stands on.
            let seat_cursor = if on_gate {
                seat_now
            } else {
                world.battle.film_begins_on(world.battle_ctx.action_state)
            };
            if seat_cursor && let Some((clip, cursor, walks)) = sc.cast_seq_seat_cursor.take() {
                let slot = usize::from(world.battle_ctx.active_actor);
                if world.seat_acting_clip_cursor(slot, clip, cursor)
                    && let Some((effect, cue)) = walks
                {
                    world.seat_battle_walk_cursors(slot, effect, cue);
                }
                // ... and a capture director's saved pairs on the ground the
                // gate stood the seats on.
                if on_gate {
                    world.reseat_capture_pins_on_gate();
                }
            }
            // ... and every other body on its loop as the state's RAM holds it
            // (a gate film), or as retail's cast begin holds it (a spell film,
            // seated with the caster's cursor on the begin).
            // The rates an earlier arm of the capture module left on them.
            if seat_now
                && let Some(rates) = sc.cast_seq_seat_rates.take()
                && (0x6E..=0x71).contains(&world.battle_ctx.action_state)
            {
                for (slot, rate) in rates {
                    if let Some(a) = world.actors.get_mut(usize::from(slot)) {
                        a.battle.anim_rate =
                            legaia_engine_battle_vm::battle_anim_rate::AnimRate(rate);
                    }
                }
            }
            if seat_now && let Some(seeds) = sc.cast_seq_seat_clips.take() {
                legaia_engine_capture::bar_seeds::revive_felled_seats(world, &sc.battle_bars);
                let walks = sc.cast_seq_seat_walks.take().unwrap_or_default();
                for s in seeds {
                    let seated =
                        world.seat_battle_clip_cursor(usize::from(s.slot), s.clip, s.cursor);
                    if !seated {
                        continue;
                    }
                    let slot = usize::from(s.slot);
                    match walks.iter().find(|w| w.0 == s.slot) {
                        Some(&(_, effect, cue)) => {
                            world.seat_battle_walk_cursors(slot, effect, cue);
                        }
                        None => world.seat_battle_walk_cursors_on_loop(slot),
                    }
                }
                // The body pairs `+0x3C` / `+0x40` the state's RAM holds are
                // its own poses' (`FUN_8004998C`), not the replay's: a strike's
                // attacker re-faces every pass onto its target's body pair, so
                // a pair left on the replay's keyframe turned the attacker
                // off retail's bearing from the first pass. Only on the strike
                // band (`0x14..=0x20`), the states that re-face off the pairs:
                // a cast module's gate stands its bodies on the module's own
                // seats. At a cast's begin the pass that follows runs the
                // separation `FUN_80051078` on the pairs: two neighbours read
                // on the replay's keyframes overlapped where retail's do not,
                // and the push stood one of them off for as long as the
                // action hid them both. A harness seat.
                if !on_gate || (0x14..=0x20).contains(&world.battle_ctx.action_state) {
                    world.refresh_battle_body_pairs_now();
                }
            }
            // A gate film's body pairs as the state's RAM holds them
            // (`LEGAIA_SEAT_BODY_PAIRS`): the pass the gate opens reads them
            // before the draw decodes the seated poses. A capture module's
            // arm frames its shot on the caster's pair: the replay's own
            // decode had `battle_map02_ogre_power_charge_mid_cast`'s Ogre on
            // `(-821, -703)` where the state's reads `(-801, -681)`.
            // The strike band re-derives its pairs off the seated poses above
            // (its attacker re-faces on them every pass), so it keeps those -
            // but for `0x14` itself: the seed pass has just moved the
            // formation, no draw has run since, and the pass that follows
            // measures its range (`FUN_8004E2F0`) and separates the bodies
            // (`FUN_80051078`) on the pairs of the draw before it
            // (`battle_jou_approach_m149_06` reads its target out of reach
            // and walks; `battle_garmel_approach_m076_08080909` pushes its
            // target `5` units off).
            // A spell film's come off the image at its cast begin, ahead of
            // that pass's draw: a body the turn's hand-off had just put back
            // on its seat holds the pair of the draw before there, and this
            // pass decodes the new one
            // (`battle_korb2_ghost_knight_strike`'s target, `(-58, -264)` to
            // `(44, -69)`).
            if seat_now
                && let Some(pairs) = sc.seat_body_pairs.take()
                && !(0x15..=0x20).contains(&world.battle_ctx.action_state)
            {
                if on_gate {
                    world.seat_battle_body_pairs(&pairs);
                } else {
                    world.seat_battle_body_pairs_ahead_of_draw(&pairs);
                }
            }
            // A spell film's target bytes as the image at its cast begin holds
            // them (`LEGAIA_BATTLE_SEAT_TARGETS`), the far end of a struck
            // body's root-motion range poll (`jal 0x8004E2F0` at
            // `0x80047D50`). A gate film's land with its ground instead
            // (`release_battle_drive_at_gate`), and a still's bystanders keep
            // the replay's own. A harness seat.
            if seat_now && !on_gate && std::env::var_os("LEGAIA_DIAG_CAST_SEQ").is_some() {
                for &(slot, target) in &sc.battle_seat_targets {
                    if let Some(a) = world.actors.get_mut(usize::from(slot)) {
                        a.battle.active_target = target;
                    }
                }
            }
            // ... and the passes behind the gate in the after-image history
            // (`LEGAIA_DIAG_FILM_GHOST_RING`): the film's first ghosts are
            // drawn off them, where the replay's own ring holds its lead-in.
            // A harness seat.
            if on_gate
                && seat_now
                && let Some(ring) = sc.film_ghost_ring.take()
            {
                legaia_engine_capture::ghost_ring::apply_ghost_ring(world, &ring);
            }
            // ... and the near-camera ghosts as its RAM holds them
            // (`LEGAIA_FILM_GHOSTS`, the ghosted slots): the gate pass's test
            // read the replay's camera, so a body beside the seated pose drew
            // solid until the next pass. A spell film takes the ones of the
            // image at its cast begin. A harness seat.
            if seat_now && let Some(slots) = sc.film_ghosts.take() {
                world.seat_battle_ghosts(&slots);
            }
            // A film with no such image: its first pass tested retail's
            // camera of the pass before, where the child's stood on its own
            // command shot: a body beside the closing command close-up drew
            // solid for a pass. A harness seat.
            if !on_gate
                && seat_now
                && let Some(pose) = sc.film_ghost_pose.take()
            {
                world.refresh_battle_camera_ghost_on(pose);
            }
        }
        // Colour the ground grid from this frame's battle ambient (a summon
        // close-up dims it); re-uploads the grid only when it moved.
        self.sync_battle_ground_ambient();
        self.tick_battle_ribbon_fade();
    }

    /// This frame's cutscene camera (`frame_step::scripted_view`); `None`
    /// while no cutscene timeline owns the camera.
    pub(in crate::window) fn resolve_cutscene_camera(&mut self) -> Option<CutsceneCam> {
        // The cutscene camera also owns the WORLD-MAP frame while the opening
        // chain's map01 leg runs its timeline: retail's Rim Elm fly-in is
        // three op-0x45 beats in map01's opening record (snap to the high
        // aerial shot, then the `45 0B .. apply 900` ease-out descent), driven
        // through the same camera globals as the field cutscenes. Gate on a
        // staged param (`camera_view::cutscene_owns_camera`) so a beat record
        // WITHOUT camera beats - a field taunt, the Drake mist-wall
        // force-walk bands - keeps the ordinary field / walk camera.
        // A battle draws through its own phase camera, never a field shot:
        // the kernel answers no in battle, for both hosts.
        if legaia_engine_world_views::camera_view::cutscene_owns_camera(&self.session.host.world) {
            let (focus, pitch, yaw, roll, h, tr_eye) = self.cutscene_view();
            // The shot is the live camera globals, which the op-`0x45` beats
            // and the mover (`FUN_801DC0BC`) wrote this tick
            // (`frame_step::scripted_view`).
            let target = legaia_engine_camera::psx_camera::FieldCameraView {
                focus,
                pitch,
                yaw,
                roll,
                h,
                tr_eye,
            };
            // Drawn a vsync further into an in-flight glide each vsync under
            // the smooth camera (`HostView::presented`'s lead; `0` off).
            let lead = self.host_view().lead;
            let v = legaia_engine_field::frame_step::scripted_view_led(
                &self.session.camera,
                target,
                lead,
            );
            let mut out = (v.focus, v.pitch, v.yaw, v.roll, v.h, v.tr_eye);
            // `LEGAIA_SEAT_SHOT_EYE=X,Y` (the retail-compare image channel): a
            // shot drawn while the screen shook stands on the eye X / Y the
            // capture recorded for the displayed pass (raw globals, its
            // jitter pair in it), which no replay of `rand()` deals again.
            // Diagnostic: `LEGAIA_DIAG_CUTCAM_EYE=X,Y` draws the shot from
            // this eye X / Y (raw globals) instead of the live pair.
            for var in ["LEGAIA_SEAT_SHOT_EYE", "LEGAIA_DIAG_CUTCAM_EYE"] {
                if let Some([x, y]) = std::env::var(var).ok().and_then(|s| {
                    let v: Vec<f32> = s.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                    <[f32; 2]>::try_from(v).ok()
                }) {
                    use legaia_engine_field::camera::CUTSCENE_WORLD_SCALE as S;
                    out.5[0] = x / S;
                    out.5[1] = y / S;
                }
            }
            let apply = self.session.host.world.camera.state.apply_trigger;
            if std::env::var_os("LEGAIA_DIAG_CUTCAM").is_some() {
                let w = &self.session.host.world;
                eprintln!(
                    "DIAG cutcam: frame {} apply {} target focus={focus:?} pitch={pitch:.3} \
                 yaw={yaw:.3} roll={roll:.3} h={h} tr_eye={tr_eye:?} | eased focus={:?} \
                 pitch={:.3} yaw={:.3} roll={:.3} h={} tr_eye={:?} | params={:?} | shake amp {} pair {:?} globals {:?}",
                    w.frame,
                    apply,
                    out.0,
                    out.1,
                    out.2,
                    out.3,
                    out.4,
                    out.5,
                    w.camera.state.params,
                    w.camera.shake_amplitude,
                    self.session.camera.zone.shake_offset,
                    self.session.camera.globals.0
                );
            }
            Some(out)
        } else {
            None
        }
    }

    /// The frame-local draw inputs taken out of `self` before the renderer
    /// borrow, and the minigame surfaces posed and uploaded ahead of it.
    pub(super) fn take_frame_prep(&mut self) -> FramePrep {
        // VDF vertex morphs (jou's flesh-ground pulse, rikuroa's generator
        // sacs): rebuild the pack meshes whose morph deltas moved this frame
        // (collected outside the renderer borrow; uploaded inside it below).
        let field_morph_rebuilds = self.take_field_morph_rebuilds();
        // Op-`0x4B` morphs on placed NPCs: the clip-less slots' re-staged
        // static meshes (the clip-driven ones re-skin in the pose pass).
        let npc_morph_rebuilds = self.take_npc_morph_rebuilds();
        // Field-to-battle intro: advance the transition emitter and take both
        // it and its screen-space primitives out of `self`, before the
        // renderer borrow below - the same borrow-window pattern as the morph
        // rebuilds above. Both are empty whenever no transition is running,
        // and the emitter is put back after the render. See `window::battle`.
        let (battle_intro, battle_intro_prims) = self.take_battle_intro_frame();
        // Field fog sheets: the quads the last sim tick's render step left
        // (`FUN_8003F348` runs once per retail frame, inside the field render
        // pass, so both hosts step it per tick - `BootSession::step_field_fog`
        // - and the draw only wraps them). Empty outside a gated field scene.
        let field_fog_prims = self.take_field_fog_prims();
        // Move-VM strip spans (`FUN_801D31B0`), through the same camera.
        let move_strip_prims = self.take_move_strip_prims();
        // The fishing line (`FUN_801D26CC`'s packet, clipped by
        // `FUN_801D56E4`): latched here, outside the renderer borrow, through
        // the same follow camera - the session's yaw feedback is a write.
        let mut fishing_line_prims = self.fishing_line_screen_prims();
        // The fishing HUD's sprites (`FUN_801D63B0`'s quads) over the pond.
        fishing_line_prims.extend(self.fishing_hud_screen_prims());
        // The Baka duel's 3D surface: posed and uploaded here, outside the
        // renderer borrow (`window::minigames`).
        self.refresh_baka_duel_gpu();
        // The dance floor's bodies: posed by the engine surface and uploaded
        // here, drawn over the venue below.
        self.refresh_dance_cast_gpu();
        // The Muscle Dome's 3D arena, posed by its engine surface.
        self.refresh_muscle_dome_gpu();
        // The fishing pond + seated party, posed by its engine surface.
        self.refresh_fishing_gpu();
        // The slot machine's own VRAM (its art pack), resident while the
        // machine is on screen.
        self.refresh_slot_cabinet_gpu();
        // The boot logo pass's VRAM, resident while PSX mode draws it.
        self.refresh_boot_logo_gpu();
        let slot_prims = self.slot_cabinet_screen_prims();
        // The hall, cut to what the GPU draws under this frame's camera.
        self.refresh_dance_venue_view();
        FramePrep {
            field_morph_rebuilds,
            npc_morph_rebuilds,
            battle_intro,
            battle_intro_prims,
            field_fog_prims,
            move_strip_prims,
            fishing_line_prims,
            slot_prims,
        }
    }
}

/// The record VAs `LEGAIA_DIAG_CAST_HIDE` names (comma list, hex with or
/// without `0x`), parsed once; `None` when it is unset.
fn diag_cast_hide() -> Option<&'static Vec<u32>> {
    static HIDE: std::sync::OnceLock<Option<Vec<u32>>> = std::sync::OnceLock::new();
    HIDE.get_or_init(|| {
        let v = std::env::var("LEGAIA_DIAG_CAST_HIDE").ok()?;
        Some(
            v.split(',')
                .filter_map(|t| {
                    let t = t.trim();
                    let t = t.strip_prefix("0x").or(t.strip_prefix("0X")).unwrap_or(t);
                    u32::from_str_radix(t, 16).ok()
                })
                .collect(),
        )
    })
    .as_ref()
}

/// `LEGAIA_SEAT_BATTLE_DRAWN_CAM`, read once: the pose a battle capture's
/// displayed pass built its view from. HARNESS.
fn drawn_capture_pose() -> Option<legaia_engine_camera::projection::BattleCamPose> {
    static POSE: std::sync::OnceLock<Option<legaia_engine_camera::projection::BattleCamPose>> =
        std::sync::OnceLock::new();
    *POSE.get_or_init(|| {
        std::env::var("LEGAIA_SEAT_BATTLE_DRAWN_CAM")
            .ok()
            .and_then(|v| legaia_engine_capture::camera_align::cam_pose_from_env(&v))
    })
}

/// A record's absolute address as its offset in the bundle at `base`; `false`
/// for one below it.
fn rebase_record(record: &mut u32, base: u32) -> bool {
    let off = record.checked_sub(base);
    *record = off.unwrap_or(*record);
    off.is_some()
}

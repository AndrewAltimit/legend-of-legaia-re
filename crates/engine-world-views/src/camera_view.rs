//! Per-frame camera resolution: which camera owns this frame, and what its
//! retail GTE inputs are.
//!
//! [`legaia_engine_field::camera::Camera`] holds the ten retail camera globals and the
//! op-`0x45` event routing. This module is the layer above it that every host
//! calls: it reads the live [`World`] and answers with a [`FieldCameraFrame`]
//! (one arm per camera retail runs in a walkable scene) whose view resolves to
//! a [`FieldCameraView`] and, through [`FieldCameraView::vp`], the single
//! column-major matrix the host uploads.
//!
//! The point of the split is that **no host derives a camera angle**. The
//! native `play-window` and the browser play page ship different renderers on
//! one engine, and a camera each of them builds separately is a drift that no
//! gate can see: the two frames diverge without a shared symbol changing. The
//! browser page used to run its own orbit projection here - a spherical
//! `(yaw, pitch, halfWidth)` model that had to *approximate* the retail GTE
//! camera, and that the op-`0x45` cutscene shots were re-mapped onto - while
//! the native window consumed the retail model directly.
//!
//! The projection itself is [`legaia_engine_camera::psx_camera`], whose frame
//! convention (every matrix is for the **Y-up** render frame; a host keeping
//! raw retail Y-down world state post-multiplies one `scale(1,-1,1)`) is the
//! one rule both hosts follow.
//!
//! REF: FUN_801DE084 (the op-`0x45` Configure apply handler), FUN_801DBE9C
//! (the field follow camera), FUN_801E76D4 (the world-map controller).

use legaia_engine_camera::psx_camera::FieldCameraView;
use legaia_engine_core::world::World;
use legaia_engine_field::camera::preset_depth;
use legaia_engine_field::camera::{CUTSCENE_WORLD_SCALE, Camera, DrawLead};
use legaia_engine_field::camera_frame::{
    FIELD_CAM_DEPTH, FIELD_FOLLOW_YAW_UNITS, FIELD_H, FIELD_PITCH_UNITS, FOLLOW_PIVOT_LIFT,
    FieldCameraFrame, to_rad, world_map_view_from_follow, world_map_walk_view,
};
use legaia_engine_mode::mode::SceneMode;

/// The lead actor's world position, or `None` when no player actor is live.
fn lead_actor_xz(world: &World) -> Option<(f32, f32)> {
    world
        .actors
        .first()
        .filter(|a| a.active || a.tmd_binding.is_some())
        .map(|a| (a.move_state.world_x as f32, a.move_state.world_z as f32))
}

/// The **retail field follow camera**'s inputs for this frame.
///
/// While the zone camera is live ([`Camera::zone`] has composed from this
/// scene's terrain), pitch, yaw, `H` and the eye-back depth are the live
/// globals it eases - retail's per-scene / per-tile camera. Otherwise (a
/// world with no field terrain) pitch and yaw are the savestate-pinned
/// fallbacks above and `H` the live global or [`FIELD_H`]. The look-at
/// target is the player anchor with its floor height sampled (retail's
/// follow-cam `FUN_801DBE9C` folds `-(anchor X/Z)` into the focus globals each
/// frame, and the port's `sample_field_floor_height` supplies the Y a raw
/// `world_y` of `0` would put under an elevated town tier). Four user knobs
/// compose onto the base and are all retail-identical at their defaults:
/// [`Camera::distance`] scales the eye-back depth (the coarse preset),
/// [`Camera::manual_orbit`] swings the yaw around the player in the compass
/// sense - the PSX render yaw is its negation - and [`Camera::manual_zoom`]
/// (the continuous wheel) and [`Camera::manual_tilt`] (clamped through
/// [`follow_knobs::composed_pitch`](legaia_engine_field::camera::follow_knobs::composed_pitch))
/// dolly and pitch the pose **about the character's body**
/// ([`FOLLOW_PIVOT_LIFT`]), so the character holds its screen point through
/// both. None of them reaches a cutscene shot -
/// [`resolve_field_camera`] hands a running timeline the
/// [`FieldCameraFrame::Cutscene`] arm, which reads none of the four, and a
/// player-holding helper record's shot, which frames through this arm, runs
/// with all four at identity (`World::scripted_shot_holds_camera`).
///
/// The eye trio is the live `_DAT_800840B8/BC/C0` the ease walks, divided by
/// the 6x world scale retail folds into its camera rotation - eye X
/// (`-(depth >> 7)`), eye Y (`0x200 + depth >> 8` plus the floor-height
/// compensation) and the depth, all of them. See [`FIELD_CAM_DEPTH`] for the
/// `FUN_800172C0` chain that pins the composition.
///
/// `None` when no player actor exists to follow; a host falls back to its own
/// debug vantage there.
///
/// REF: FUN_801DBE9C, FUN_801DAB90
pub fn field_follow_view(cam: &Camera, world: &World) -> Option<FieldCameraView> {
    field_follow_view_led(cam, world, DrawLead::NONE)
}

/// Where in the game frame this frame's **draw** samples an in-flight
/// camera glide ([`Camera::led_delta`]): the share of the frame's vsyncs
/// already shown (`FrameClock::frame_vsync` over the frame's wait) and the
/// credit the next game frame lands, while the smooth camera
/// (`WorldToggles::smooth_camera`) is on and a glide is in flight;
/// [`DrawLead::NONE`] otherwise, and a zero phase on the vsync a game frame
/// opens, so a reader that runs with the game frame sees the stored pose
/// either way. A presentation input only: the hosts pass it to their
/// draw-side camera resolve ([`resolve_field_camera_led`],
/// [`crate::screen_passes::HostView::presented`]) and nothing the
/// simulation reads takes it. A battle draws through its own camera.
///
/// Outside a glide, `lag` is the share of the camera's last stepped move
/// (the follow ease's pass, a re-staged shot) still to draw
/// ([`Camera::present_lag`]): the draw shows such a move over the vsyncs
/// after it rather than on the one it landed.
pub fn camera_present_lead(world: &World, cam: &Camera) -> DrawLead {
    // The smooth field actors draw the bodies one game frame behind
    // (`World::field_draw_root`); the follow focus pinned onto the player
    // rides the drawn player with them.
    let actors = world.field_present_active();
    if !world.toggles.smooth_camera
        || !world.clock.game_tick_live
        || world.mode == SceneMode::Battle
    {
        return DrawLead {
            actors,
            ..DrawLead::NONE
        };
    }
    let lag = cam.present_lag(world.clock.display_frames);
    let settle = cam.present_overshot();
    if cam.mover.is_none() {
        return DrawLead {
            lag,
            settle,
            actors,
            ..DrawLead::NONE
        };
    }
    // The frame's wall length (its step, or the work a long frame waits
    // out) and the credit the next game frame lands: under the seeded
    // frame cost the next step is already resolved.
    let wait = world.clock.game_frame_wait();
    let dt = world
        .clock
        .next_frame_step
        .unwrap_or(world.clock.frame_step)
        .max(1);
    let vsync = world.clock.frame_vsync.min(wait - 1);
    DrawLead {
        phase: f32::from(vsync) / f32::from(wait),
        dt: i32::from(dt),
        lag,
        settle,
        actors,
    }
}

/// [`field_follow_view`] drawn `lead` into the game frame
/// ([`camera_present_lead`]).
pub fn field_follow_view_led(
    cam: &Camera,
    world: &World,
    lead: DrawLead,
) -> Option<FieldCameraView> {
    // A player-holding record's op-`0x45` shot frames through this arm too
    // (`World::scripted_shot_holds_camera`): the settings are as far out of
    // it, or back from it, as `Camera::knob_blend` has them.
    follow_view_with_knobs(
        cam,
        world,
        lead,
        cam.blended_distance_scale(),
        cam.blended_orbit(),
        cam.blended_tilt(),
        cam.blended_zoom(),
    )
}

/// [`field_follow_view`] with the three user follow knobs passed explicitly
/// rather than read off the camera. The overworld walk arm passes identity:
/// the knobs are field-only ([`Camera::follow_knobs_live`]), so a tilt or
/// zoom banked in a town must not frame the kingdom map, where the page can
/// neither see nor undo it. It used to - a town tilt tipped the walk camera
/// toward top-down or under the terrain, and the curvature bend then
/// indexed off that eye.
pub(crate) fn follow_view_with_knobs(
    cam: &Camera,
    world: &World,
    lead: DrawLead,
    depth_scale: f32,
    manual_orbit: f32,
    manual_tilt: f32,
    manual_zoom: f32,
) -> Option<FieldCameraView> {
    let (wx, wz) = lead_actor_xz(world)?;
    let floor_y = world.sample_field_floor_height(wx as i32, wz as i32) as f32;
    // The smooth field actors' carry of the player off its stored root, for
    // a focus pinned onto the player (`Camera::focus_pinned_live`): the
    // frame frames the drawn player, so it holds its screen point while a
    // record walks it. Zero on the stored pose.
    let player_shift = if lead.actors && cam.focus_pinned_live(world) {
        world
            .player_actor_slot
            .and_then(|s| world.field_draw_shift(usize::from(s)))
            .map_or([0.0; 2], |d| [d[0], d[2]])
    } else {
        [0.0; 2]
    };
    let (wx, wz) = (wx + player_shift[0], wz + player_shift[1]);
    let s = CUTSCENE_WORLD_SCALE;
    let g = &cam.globals.0;
    // The smooth camera's carry of an in-flight glide; zeros on the stored
    // pose ([`Camera::led_delta`]).
    let d = cam.led_delta(lead);
    // The coarse distance preset (`depth_scale`) scales the eye-back depth
    // alone (its historical shape, which a `Far` capture baseline pins); the
    // continuous wheel zoom and the tilt re-pivot the pose about the
    // character below.
    // The composed globals frame the view once the zone camera has composed,
    // and whenever a script owns them (`ZoneFollow::script_view`).
    let globals_live = cam.zone.active || cam.zone.script_view;
    let (pitch_units, yaw_units, tr_eye) = if globals_live {
        (
            f32::from(g[0] as i16) + d[0],
            f32::from(g[1] as i16) + d[1],
            // The live eye-space translation trio, reduced by the 6x world
            // scale retail folds into its rotation: the GTE `TR` as staged,
            // sign and all (`FUN_800172C0`). The composer has already folded
            // mode 4's negative depth into the yaw, so a depth still below
            // zero is a real pose: a fixed focus behind the lens with the
            // player in front of it (`dohaty`'s approach, `edkorout`'s
            // window shot).
            [
                (g[3] as f32 + d[3]) / s,
                (g[4] as f32 + d[4]) / s,
                preset_depth((g[5] as f32 + d[5]) / s, depth_scale),
            ],
        )
    } else {
        (
            FIELD_PITCH_UNITS,
            FIELD_FOLLOW_YAW_UNITS,
            [0.0, 0.0, FIELD_CAM_DEPTH * depth_scale],
        )
    };
    let retail = FieldCameraView {
        // Retail's focus trio is `_DAT_80089118/1C/20`, and only X and Z are
        // ever written in the field (`FUN_801DBE9C`'s retail leg and the
        // focus clamp `FUN_801DAA50` both write those two). Its Y global
        // measures `0` on every sampled field frame while the player's
        // footing on those frames is not, so **retail's** focus sits at
        // world Y `0` and the vertical framing rides the composed eye Y
        // alone - see docs/subsystems/renderer.md.
        //
        // Zeroing it moves the focus 128 units vertically in `town01`, which
        // is enough to show any tilt in the walk direction: the page's
        // compass oracle measures a *finite* displacement through the frame's
        // own projection, so a heading that is off by up to 45 degrees prints
        // a cross-term that a floor-anchored focus had been flattening. The
        // heading is now rung at 45 degrees like retail's
        // (`World::decode_field_direction` -> `remap_pad_direction`), which
        // halves that worst case, so the measured framing ships.
        //
        // A world with no terrain has no composed eye trio to ride, so the
        // sampled floor still stands in for it there.
        //
        // With the zone camera live the focus is the globals themselves, not
        // the lead actor: `FUN_800172C0` MVMVAs `-(_DAT_80089118/1C/20)` and
        // nothing else. They equal the player in plain free roam (the
        // follow writeback pins them there after the world tick), but three
        // legs put them elsewhere - the edge clamp `FUN_801DAA50` at a
        // room's rim, a mode-5 fixed shot's anchor, and an op-`0x45` beat's
        // focus slots from a record that is **not** the modal timeline (a
        // spawned helper such as `jouine`'s evolved-Cort arrival stages every
        // shot through them). Framing on the actor there aims the lens at a
        // point the retail frame is not looking at.
        //
        // The overworld is no exception. Its 6x world scale rides the
        // rotation matrix, so the same MVMVA of `-focus` scales the world
        // about the focus, not the player: `R6 (v - focus) + TR`. The two
        // coincide in a plain walk, and part where a record moves the
        // focus off the player - the credits' `map01` walk-away
        // (`ending_vignette_rimelm_walkaway`: focus `(12091, 3449)`, player
        // `(12194, 3550)`), whose frame the actor-anchored scale slid about
        // 25 px sideways at that depth.
        focus: if globals_live {
            [
                -(g[6] as f32 + d[6]) + player_shift[0],
                g[7] as f32,
                -(g[8] as f32 + d[8]) + player_shift[1],
            ]
        } else {
            [wx, floor_y, wz]
        },
        pitch: to_rad(pitch_units),
        // PSX camera yaw is the compass negation, so a positive manual orbit
        // subtracts from the render yaw.
        yaw: to_rad(yaw_units) - manual_orbit,
        // The roll is the third camera angle `FUN_800172C0` hands the Euler
        // kernel (`0x8007B794`, after pitch `0x8007B790` and yaw
        // `0x8007B792`: `addiu a0,a0,-0x4870` before the `jal 0x80026988`
        // at `0x8001730C`). `FUN_80025C24` seeds it to `0` on scene entry,
        // the follow ease's descriptor list has no roll entry, and only an
        // op-`0x45` beat writes it, so a plain follow frame reads `0` (51 of
        // 51 field states) - but a beat's roll is drawn wherever the globals
        // frame the view. `credits_edstati3_fullscreen_pcsx`'s Karisto shot
        // stages roll `10` (about `0.9` degrees, `3` px across the frame).
        roll: if globals_live {
            to_rad(f32::from(g[2] as i16) + d[2])
        } else {
            0.0
        },
        // The live GTE `H` when the camera carries one - retail's scene-entry
        // reset leaves it `0`, so a scene that never staged an `H` falls back
        // to the field default. Reading the pin unconditionally dropped an
        // op-`0x45` slot-`9` beat on the floor.
        // The stored pose draws with what the GTE holds ([`Camera::gte_h`]).
        h: match cam.globals.h() {
            0 => FIELD_H,
            _ if lead.is_stored() => cam.gte_h() as f32,
            v => v as f32 + d[9],
        },
        tr_eye,
    };
    Some(pivot_on_player(
        retail,
        knob_feet(cam, &retail).unwrap_or([wx, floor_y, wz]),
        manual_tilt,
        manual_zoom,
    ))
}

/// The point the tilt and the zoom pivot on while it is not the player's own
/// (`Camera::knob_pivot`).
fn knob_feet(cam: &Camera, view: &FieldCameraView) -> Option<[f32; 3]> {
    let off = cam.knob_pivot()?;
    Some(std::array::from_fn(|k| view.focus[k] + off[k]))
}

/// `view` with the player's tilt and wheel zoom over it, about the character
/// whose feet stand at `feet`.
fn pivot_on_player(view: FieldCameraView, feet: [f32; 3], tilt: f32, zoom: f32) -> FieldCameraView {
    if tilt == 0.0 && zoom == 1.0 {
        // Both knobs at identity: the pose, bit for bit.
        return view;
    }
    // Tilt and zoom pivot about the CHARACTER, not the retail focus. The
    // focus is retail's look target - a floor-level point that sits a tier
    // below the feet on an elevated town tier (`town01`) - so a dolly or a
    // pitch about it walks the character out of frame. Instead the pose is
    // re-expressed about the body's centre `q` (feet lifted by half a
    // character height): the rotation takes the user's tilt, the focus
    // becomes `q`, and `q`'s eye-space position - which alone fixes its
    // screen point - is kept and scaled by the zoom. At identity this
    // re-expression is the retail pose (`R (v - q) + (R (q - focus) + tr)`
    // = `R (v - focus) + tr`), which the early return above keeps exact.
    let pivot = [feet[0], feet[1] - FOLLOW_PIVOT_LIFT, feet[2]];
    let q = view.eye_space(pivot);
    FieldCameraView {
        focus: pivot,
        // The scene's pitch plus the user's tilt, clamped so the lens stays
        // above the floor and short of top-down.
        pitch: legaia_engine_field::camera::follow_knobs::composed_pitch(view.pitch, tilt),
        tr_eye: q.map(|c| c * zoom),
        ..view
    }
}

/// A timeline's shot with what is left of the player's orbit, tilt and zoom
/// over it (`Camera::knob_blend`), as the follow view carries them. The
/// overworld takes none of the three.
fn shot_with_knobs(cam: &Camera, world: &World, shot: FieldCameraView) -> FieldCameraView {
    let (orbit, tilt, zoom) = (cam.blended_orbit(), cam.blended_tilt(), cam.blended_zoom());
    if world.mode != SceneMode::Field || (orbit == 0.0 && tilt == 0.0 && zoom == 1.0) {
        return shot;
    }
    let turned = FieldCameraView {
        yaw: shot.yaw - orbit,
        ..shot
    };
    let feet = knob_feet(cam, &turned).or_else(|| {
        let (x, z) = lead_actor_xz(world)?;
        let floor = world.sample_field_floor_height(x as i32, z as i32) as f32;
        Some([x, floor, z])
    });
    match feet {
        Some(feet) => pivot_on_player(turned, feet, tilt, zoom),
        None => turned,
    }
}

/// An expansion-pack cutscene's shot
/// (`World::expansion_cutscene_camera`): the follow camera's own view with
/// the cutscene's pose laid over it - the focus moved toward the pose's
/// point by its weight, its degrees added to the pitch and the yaw (the yaw
/// in the compass sense, as the manual orbit is), the eye-space translation
/// scaled by its zoom (the shot pulls straight back along its own line of
/// sight), and the shake added to the focus. A shot turned off the follow
/// yaw stays inside the map's walls and ceiling
/// ([`crate::pack_mode_world::room_reach`]). `None` while no cutscene moves
/// the camera, so the follow frame is untouched.
pub fn pack_cutscene_view(cam: &Camera, world: &World) -> Option<FieldCameraView> {
    let (pose, shake) = world.expansion_cutscene_camera()?;
    let base = field_follow_view(cam, world)?;
    let w = pose.focus_weight.clamp(0.0, 1.0);
    let mix = |a: f32, b: f32| a + (b - a) * w;
    let mut view = FieldCameraView {
        focus: [
            mix(base.focus[0], pose.focus[0]) + shake[0],
            base.focus[1],
            mix(base.focus[2], pose.focus[1]) + shake[1],
        ],
        pitch: base.pitch + pose.pitch.to_radians(),
        yaw: base.yaw - pose.yaw.to_radians(),
        tr_eye: base.tr_eye.map(|c| c * pose.zoom),
        ..base
    };
    // The follow yaw looks in over the open front of a map; any other may
    // put the eye behind a wall.
    if pose.yaw.abs() > 1.0 {
        let room = crate::pack_mode_world::room_reach(world, view.focus, view.yaw, view.pitch);
        let away = view.tr_eye[2].abs();
        if away > room {
            view.tr_eye = view.tr_eye.map(|c| c * room / away);
        }
    }
    Some(view)
}

/// Whether a scripted shot owns this frame's camera: a cutscene timeline is
/// running **and** some op-`0x45` beat has staged a camera slot.
///
/// Retail keeps one set of camera globals. A record that issues no camera
/// beat leaves them where the field camera put them, so its frame is the
/// field camera's - `garmel`'s Songi taunt (`P2[62]`, three BGM ops and
/// the text) is captured on the follow framing, pitch / yaw / `H` / eye trio
/// unchanged from the walk. A host that switched to [`cutscene_view`]'s
/// per-slot fallbacks with nothing staged framed an invented shot. Both
/// hosts gate on this one kernel; the world map has always been gated this
/// way (its Drake mist-wall force-walk bands carry no camera beats).
///
/// The shot also holds from a scripted fight's commit until the battle opens
/// ([`World::field_scripts_held_for_battle`]), even when the record ended its
/// run on the `21` after its `3E FF <row>` (East Voz Forest's Songi beat,
/// `vozz` `P2[13]` `+0xF95`). Retail's battle request stores the game mode
/// at once, and the intro overlay loaded over the field pump steps neither
/// the follow camera nor a script, so the intro wipes the frame the shot
/// last drew. Released there, both hosts framed the follow view - the shot's
/// angles and eye trio around the *player* - and the wipe opened inside the
/// tree line.
///
/// A battle never answers yes. It draws through its own phase camera
/// (`battle_cam_script`), and the field's camera globals play no part in it,
/// yet a scene timeline can still be running when its fight starts: a
/// scripted boss arm, or a scene's entry beat under a forced fight
/// (`noaru`'s formation row `4`, Songi). Asked per host, the window used to
/// draw that battle through the field shot and the play page to arm the
/// field pass's `NCLIP` cull over it ([`legaia_engine_field::camera_frame::nclip_cull_mode`]),
/// which dropped Genocidal Cannon's both-sided draw-kind-4 flares and wash.
// REF: FUN_801D1344, FUN_801CE8CC
pub fn cutscene_owns_camera(world: &World) -> bool {
    world.scripted_shot_frames_scene()
}

/// The **op-`0x45` cutscene shot**'s inputs, decoded from the camera state the
/// field VM staged.
///
/// Slot map (`FUN_801DE084` writes the globals, `FUN_800172C0` builds the
/// rotation through `FUN_80026988`): `0` pitch, `1` yaw, `2` roll, `3/4/5` the eye-space translation
/// trio, `6/7/8` the focus (X and Z stored **negated**), `9` GTE `H`. Angles
/// are 12-bit (`4096` = full turn). A beat that omits a slot keeps the prior
/// value, which is what the per-slot fallbacks below encode:
///
/// * focus X/Z fall back to the lead actor - the cutscene anchor - and focus Y
///   to retail's `0` (the vertical framing rides `tr_eye`, not the focus);
/// * pitch falls back to the historical fixed ~24 deg framing so an
///   absent-pitch shot is unchanged;
/// * `H` falls back to the field `512`, and the eye trio to a mid cutscene
///   depth (opdeene always supplies all three).
///
/// `fallback_focus_xz` is used only when there is no lead actor either; hosts
/// pass their scene centre.
///
/// REF: FUN_801DE084
pub fn cutscene_view(world: &World, fallback_focus_xz: [f32; 2]) -> FieldCameraView {
    let params = &world.camera.state.params;
    let param = |slot: u8| {
        params
            .iter()
            .find(|p| p.slot == slot)
            .map(|p| p.value as i16 as f32)
    };
    let (px, pz) = lead_actor_xz(world).unwrap_or((fallback_focus_xz[0], fallback_focus_xz[1]));
    let s = CUTSCENE_WORLD_SCALE;
    FieldCameraView {
        focus: [
            param(6).map(|v| -v).unwrap_or(px),
            param(7).unwrap_or(0.0),
            param(8).map(|v| -v).unwrap_or(pz),
        ],
        pitch: param(0)
            .map(|v| v / 4096.0 * std::f32::consts::TAU)
            .unwrap_or_else(|| 0.45f32.atan()),
        yaw: param(1)
            .map(|v| v / 4096.0 * std::f32::consts::TAU)
            .unwrap_or(0.0),
        roll: param(2)
            .map(|v| v / 4096.0 * std::f32::consts::TAU)
            .unwrap_or(0.0),
        h: param(9).filter(|&h| h > 1.0).unwrap_or(FIELD_H),
        tr_eye: [
            param(3).unwrap_or(0.0) / s,
            param(4).unwrap_or(1200.0) / s,
            param(5).filter(|&z| z.abs() > 1.0).unwrap_or(17000.0) / s,
        ],
    }
}

/// The map display's frame while its survey camera is staged
/// ([`legaia_engine_field::map_display::MapDisplay::camera_staged`]), else
/// `None`. The pose is the three stores at `0x801CE8EC..0x801CE928`; the
/// focus is the display's camera translation, which retail holds negated.
///
/// REF: FUN_801CE850
pub fn map_display_frame(world: &World) -> Option<FieldCameraFrame> {
    use legaia_engine_field::map_display::{CAMERA_H, CAMERA_ROT, CAMERA_TR};
    let d = world.world_map.map_display.as_ref()?;
    if !d.camera_staged {
        return None;
    }
    Some(FieldCameraFrame::WorldMapDisplay {
        view: FieldCameraView {
            focus: [0.0; 3],
            pitch: to_rad(f32::from(CAMERA_ROT[0])),
            yaw: to_rad(f32::from(CAMERA_ROT[1])),
            roll: to_rad(f32::from(CAMERA_ROT[2])),
            h: CAMERA_H as f32,
            tr_eye: CAMERA_TR.map(|c| c as f32),
        },
        player: [-(d.cam_x as f32), 0.0, -(d.cam_z as f32)],
    })
}

/// Resolve this frame's camera from the live world.
///
/// `cutscene` is the scripted shot's view
/// ([`legaia_engine_field::frame_step::scripted_view`]) or `None` when no
/// timeline owns the frame; `scene_center_xz` is the host's fallback focus.
///
/// The world-map gate is the one place a reading is easy to get wrong: a
/// timeline running on the overworld only takes the camera when it actually
/// **staged a param**, so a world-map beat record with no camera beats (the
/// Drake mist-wall force-walk bands) keeps the ordinary walk camera.
pub fn resolve_field_camera(
    world: &World,
    cam: &Camera,
    cutscene: Option<FieldCameraView>,
    scene_center_xz: [f32; 2],
) -> FieldCameraFrame {
    resolve_field_camera_led(world, cam, cutscene, scene_center_xz, DrawLead::NONE)
}

/// [`resolve_field_camera`] for a draw `lead` into the game frame
/// ([`camera_present_lead`]): the follow and overworld walk arms sample an
/// in-flight glide there. `cutscene` is the caller's own (already led with
/// [`legaia_engine_field::frame_step::scripted_view_led`]).
pub fn resolve_field_camera_led(
    world: &World,
    cam: &Camera,
    cutscene: Option<FieldCameraView>,
    scene_center_xz: [f32; 2],
    lead: DrawLead,
) -> FieldCameraFrame {
    if let Some(v) = cutscene {
        return FieldCameraFrame::Cutscene(shot_with_knobs(cam, world, v));
    }
    // The dance floor frames through the pose its overlay entry staged, not
    // the follow camera over the walked-in scene's player.
    if world.mode == SceneMode::Dance
        && let Some(stage) = world.minigames.dance_venue.as_ref()
    {
        return FieldCameraFrame::Venue(stage.camera);
    }
    // A golf round or race played on a pack map frames through its stage's
    // shot (behind the ball down the aim, chasing the racer).
    if let Some(frame) = crate::pack_mode_world::stage_frame(world, cam) {
        return frame;
    }
    // An expansion-pack cutscene's shot: the follow camera moved by the
    // cutscene's pose.
    if let Some(v) = pack_cutscene_view(cam, world) {
        return FieldCameraFrame::Follow(v);
    }
    if world.mode == SceneMode::WorldMap {
        let (az, zoom, px, pz, top_view) = world
            .world_map
            .ctrl
            .as_ref()
            .map(|c| (c.azimuth, c.zoom, c.camera_x, c.camera_z, c.is_top_view()))
            .unwrap_or((0, 0, 0, 0, false));
        if let Some(frame) = map_display_frame(world) {
            return frame;
        }
        if top_view {
            // The controller's scroll words are the focus as retail stores
            // it, X and Z negated; the pan is world units.
            return FieldCameraFrame::WorldMapTopView {
                azimuth: az,
                zoom,
                pan: [-px, -pz],
            };
        }
        // The retail walk camera is the field zone camera (see
        // `camera::zone_camera_scene`): the pose the kingdom MAN's
        // section-3 records compose for the player's tile, eased per region.
        // The user's follow knobs stay out of it (see
        // `follow_view_with_knobs`).
        let depth_scale = cam.blended_distance_scale();
        if cam.zone.active
            && let Some(v) = follow_view_with_knobs(cam, world, lead, depth_scale, 0.0, 0.0, 1.0)
        {
            return FieldCameraFrame::WorldMapWalk {
                view: world_map_view_from_follow(&v, az),
                player: v.focus,
            };
        }
        let player = world
            .player_actor_slot
            .and_then(|s| world.actors.get(s as usize))
            .map(|a| {
                [
                    a.move_state.world_x as f32,
                    0.0,
                    a.move_state.world_z as f32,
                ]
            })
            .unwrap_or([scene_center_xz[0], 0.0, scene_center_xz[1]]);
        // Before the zone camera has composed, the same settings all the same.
        let mut view = world_map_walk_view(az, zoom);
        view.tr_eye[2] = preset_depth(view.tr_eye[2], depth_scale);
        return FieldCameraFrame::WorldMapWalk { view, player };
    }
    match field_follow_view_led(cam, world, lead) {
        Some(v) => FieldCameraFrame::Follow(v),
        None => FieldCameraFrame::HostDebugOrbit,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_field::camera_frame::frame_vp;

    use legaia_engine_vm::Position as ActorVmPosition;

    fn world_with_player(x: i16, z: i16) -> World {
        let mut w = World::default();
        let a = w.spawn_actor(0);
        a.default_pos = ActorVmPosition::new(x, 0);
        a.move_state.world_x = x;
        a.move_state.world_z = z;
        w.player_actor_slot = Some(0);
        w
    }

    #[test]
    fn follow_view_anchors_on_the_player_and_carries_the_pinned_angles() {
        let w = world_with_player(1200, -400);
        let cam = Camera::default();
        let v = field_follow_view(&cam, &w).expect("player actor");
        assert_eq!(v.focus[0], 1200.0);
        assert_eq!(v.focus[2], -400.0);
        assert_eq!(v.h, FIELD_H);
        assert_eq!(v.roll, 0.0);
        assert!((v.pitch - to_rad(FIELD_PITCH_UNITS)).abs() < 1e-6);
        assert!((v.yaw - to_rad(FIELD_FOLLOW_YAW_UNITS)).abs() < 1e-6);
        assert_eq!(v.tr_eye[2], FIELD_CAM_DEPTH);
    }

    /// A composed depth below zero is drawn as staged: `dohaty`'s approach
    /// looks from in front of its fixed focus, with the player ahead.
    #[test]
    fn a_negative_composed_depth_keeps_its_sign_and_far_pulls_back() {
        let w = world_with_player(3008, 3264);
        let mut cam = Camera::default();
        cam.zone.active = true;
        cam.globals.0[5] = -7040;
        let v = field_follow_view(&cam, &w).expect("player actor");
        assert_eq!(v.tr_eye[2], -7040.0 / CUTSCENE_WORLD_SCALE);
        assert!(preset_depth(-100.0, 1.5) > -100.0);
        assert_eq!(preset_depth(-100.0, 1.0), -100.0);
        assert_eq!(preset_depth(100.0, 1.5), 150.0);
    }

    /// While the zone camera drives the frame the whole composed eye trio
    /// reaches the view, divided by the base matrix's 6x world scale -
    /// `FUN_800172C0` uploads that trio as GTE `TR` with no depth constant
    /// anywhere in the chain.
    #[test]
    fn follow_view_feeds_the_whole_composed_trio_reduced_by_the_world_scale() {
        let w = world_with_player(0, 0);
        let mut cam = Camera::default();
        cam.zone.active = true;
        cam.globals.0[0] = 0x1C0;
        cam.globals.0[1] = -0x50;
        cam.globals.0[3] = -84;
        cam.globals.0[4] = 553;
        cam.globals.0[5] = 10712;
        let v = field_follow_view(&cam, &w).expect("player actor");
        let s = CUTSCENE_WORLD_SCALE;
        assert!((v.tr_eye[0] - -84.0 / s).abs() < 1e-3);
        assert!((v.tr_eye[1] - 553.0 / s).abs() < 1e-3);
        assert!((v.tr_eye[2] - 10712.0 / s).abs() < 1e-3);
        assert!((v.pitch - to_rad(448.0)).abs() < 1e-6);
        // The composer negates a mode-4 block's negative depth itself
        // (`camera_zone::compose`), so a depth that reaches the globals below
        // zero, or at it, is the pose.
        for z in [-10712, 0] {
            cam.globals.0[5] = z;
            let f = field_follow_view(&cam, &w).unwrap();
            assert!((f.tr_eye[2] - z as f32 / s).abs() < 1e-3);
        }
    }

    /// The roll global reaches the view wherever the globals frame it: an
    /// op-`0x45` beat's roll is the third angle `FUN_800172C0` hands the
    /// Euler kernel, as `edstati3`'s Karisto shot stages it (`10`). Without
    /// the globals the follow arm stands at roll `0`.
    #[test]
    fn follow_view_carries_a_staged_roll() {
        let w = world_with_player(0, 0);
        let mut cam = Camera::default();
        cam.globals.0[2] = 10;
        assert_eq!(field_follow_view(&cam, &w).unwrap().roll, 0.0);
        cam.zone.script_view = true;
        let v = field_follow_view(&cam, &w).unwrap();
        assert!((v.roll - to_rad(10.0)).abs() < 1e-6);
        cam.globals.0[2] = -10;
        let v = field_follow_view(&cam, &w).unwrap();
        assert!((v.roll - to_rad(-10.0)).abs() < 1e-6);
    }

    /// The manual orbit is the PSX yaw's negation, and the distance preset
    /// scales the eye-back depth only - nothing else in the pose moves.
    #[test]
    fn follow_view_composes_the_two_user_knobs_and_nothing_else() {
        let w = world_with_player(0, 0);
        let base = field_follow_view(&Camera::default(), &w).unwrap();
        let mut cam = Camera::default();
        cam.manual_orbit = 0.5;
        cam.distance = legaia_engine_camera::camera_distance::CameraDistance::Far;
        cam.follow_slot = 0;
        let v = field_follow_view(&cam, &w).unwrap();
        assert!((v.yaw - (base.yaw - 0.5)).abs() < 1e-6);
        assert!((v.tr_eye[2] - FIELD_CAM_DEPTH * 1.35).abs() < 1e-3);
        assert_eq!(v.pitch, base.pitch);
        assert_eq!(v.focus, base.focus);
        assert_eq!(v.h, base.h);
    }

    /// Tilt and zoom pivot about the character's body: its eye-space
    /// position (which alone fixes its screen point) is unchanged by a tilt
    /// and scaled by the zoom, so the character holds its place on screen
    /// while the scene around it turns and gains or loses perspective.
    #[test]
    fn follow_view_tilts_and_zooms_about_the_character() {
        let w = world_with_player(300, -200);
        let mut cam = Camera::default();
        cam.distance = legaia_engine_camera::camera_distance::CameraDistance::Far;
        cam.zone.active = true;
        cam.globals.0[0] = FIELD_PITCH_UNITS as i32;
        cam.globals.0[1] = FIELD_FOLLOW_YAW_UNITS as i32;
        cam.globals.0[3] = -600;
        cam.globals.0[4] = 1200;
        cam.globals.0[5] = 4800;
        let base = field_follow_view(&cam, &w).unwrap();
        let pivot = [300.0, -FOLLOW_PIVOT_LIFT, -200.0];
        let q0 = base.eye_space(pivot);
        let screen = |v: &FieldCameraView| {
            let q = v.eye_space(pivot);
            [q[0] / q[2], q[1] / q[2]]
        };

        cam.manual_tilt = 0.2;
        let t = field_follow_view(&cam, &w).unwrap();
        assert!((t.pitch - (base.pitch + 0.2)).abs() < 1e-6);
        assert_eq!(t.yaw, base.yaw);
        assert_eq!(t.h, base.h);
        let (s0, s1) = (screen(&base), screen(&t));
        assert!(
            (s0[0] - s1[0]).abs() < 1e-4 && (s0[1] - s1[1]).abs() < 1e-4,
            "tilt: {s0:?} vs {s1:?}"
        );
        // The eye moved: steeper means higher above the pivot.
        assert!(t.eye()[1] < base.eye()[1], "a downward tilt lifts the eye");

        cam.manual_tilt = 0.0;
        cam.manual_zoom = 0.5;
        let z = field_follow_view(&cam, &w).unwrap();
        assert_eq!(z.pitch, base.pitch);
        let q1 = z.eye_space(pivot);
        for k in 0..3 {
            assert!(
                (q1[k] - q0[k] * 0.5).abs() < 1e-3,
                "axis {k}: {q1:?} vs {q0:?}"
            );
        }
        let s2 = screen(&z);
        assert!(
            (s0[0] - s2[0]).abs() < 1e-4 && (s0[1] - s2[1]).abs() < 1e-4,
            "zoom: {s0:?} vs {s2:?}"
        );
        let d = |e: [f32; 3]| {
            ((e[0] - pivot[0]).powi(2) + (e[1] - pivot[1]).powi(2) + (e[2] - pivot[2]).powi(2))
                .sqrt()
        };
        assert!(
            (d(z.eye()) - d(base.eye()) * 0.5).abs() < 1e-2,
            "zoom halves the eye distance"
        );
    }

    /// A player-holding helper record's op-`0x45` shot frames through the
    /// follow arm with every user knob at identity: the `Far` preset left on
    /// it scaled the ending vignettes' authored eye depth (`edteien`'s first
    /// shot showed the whole island). Once the record ends the knobs are back.
    #[test]
    fn a_helper_records_scripted_shot_reads_none_of_the_knobs() {
        use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
        let mut w = world_with_player(300, -200);
        let mut cam = Camera::default();
        cam.zone.active = true;
        cam.globals.0[0] = 416;
        cam.globals.0[1] = 75;
        cam.globals.0[5] = 10389;
        let retail = field_follow_view(&cam, &w).unwrap();
        cam.distance = legaia_engine_camera::camera_distance::CameraDistance::Far;
        cam.manual_orbit = 0.4;
        cam.manual_zoom = 0.7;
        let free = field_follow_view(&cam, &w).unwrap();
        assert_ne!(free, retail, "free roam: the knobs steer");
        w.camera
            .state
            .params
            .push(legaia_engine_vm::field::CameraParam {
                slot: 5,
                value: 10389,
            });
        let mut helper = CutsceneTimeline::new(vec![0x4A, 0x40, 0x00], 0);
        helper.stepped = true;
        w.field_vm.helper_contexts.push(helper);
        assert!(w.scripted_shot_holds_camera());
        assert!(!cam.follow_knobs_live(&w));
        // All four ease out of a shot that goes on from the follow pose
        // (`Camera::knob_blend`), the same through either arm; the shot
        // itself reads none.
        assert_eq!(field_follow_view(&cam, &w).unwrap(), free);
        cam.knob_blend = legaia_engine_field::camera::KNOB_BLEND_FULL / 2;
        let leading = field_follow_view(&cam, &w).unwrap();
        assert!(leading.yaw < retail.yaw && leading.yaw > free.yaw);
        let mut plain = cam.clone();
        plain.manual_orbit = 0.0;
        plain.manual_zoom = 1.0;
        w.mode = SceneMode::Field;
        let shot = field_follow_view(&plain, &w).unwrap();
        assert_eq!(
            resolve_field_camera(&w, &cam, Some(shot), [0.0; 2]),
            FieldCameraFrame::Cutscene(leading)
        );
        cam.knob_blend = 0;
        assert_eq!(field_follow_view(&cam, &w).unwrap(), retail);
        assert!(crate::field_view_window::retail_framing(&w, &cam));
        // The scripted trio keeps its sign: a depth glided past zero puts
        // the lens beyond the focus, as GTE `TR` does.
        cam.globals.0[5] = -600;
        let past = field_follow_view(&cam, &w).unwrap();
        assert!((past.tr_eye[2] - -600.0 / CUTSCENE_WORLD_SCALE).abs() < 1e-3);
        cam.globals.0[5] = 10389;
        w.field_vm.helper_contexts.clear();
        cam.knob_blend = legaia_engine_field::camera::KNOB_BLEND_FULL;
        assert_eq!(field_follow_view(&cam, &w).unwrap(), free);
    }

    /// Both knobs at identity return the retail pose bit for bit - no
    /// re-expression about the pivot leaks a rounding into the faithful
    /// frame.
    #[test]
    fn follow_view_is_bit_identical_at_identity_knobs() {
        let w = world_with_player(300, -200);
        let mut cam = Camera::default();
        cam.manual_orbit = 0.3;
        cam.distance = legaia_engine_camera::camera_distance::CameraDistance::Far;
        let a = field_follow_view(&cam, &w).unwrap();
        cam.manual_tilt = 0.0;
        cam.manual_zoom = 1.0;
        let b = field_follow_view(&cam, &w).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.focus[1], w.sample_field_floor_height(300, -200) as f32);
    }

    /// The tilt clamps the composed pitch at both ends of the knob range.
    #[test]
    fn follow_view_tilt_clamps_to_the_knob_range() {
        use legaia_engine_field::camera::follow_knobs::{PITCH_MAX, PITCH_MIN};
        let w = world_with_player(0, 0);
        let mut cam = Camera::default();
        cam.manual_tilt = 5.0;
        assert_eq!(field_follow_view(&cam, &w).unwrap().pitch, PITCH_MAX);
        cam.manual_tilt = -5.0;
        assert_eq!(field_follow_view(&cam, &w).unwrap().pitch, PITCH_MIN);
    }

    /// The follow camera's analytic eye is behind and above the player, in
    /// raw retail Y-down coordinates (up = negative Y).
    #[test]
    fn follow_eye_sits_above_the_focus_in_y_down_world() {
        let w = world_with_player(0, 0);
        let v = field_follow_view(&Camera::default(), &w).unwrap();
        let eye = v.eye();
        assert!(eye[1] < -100.0, "eye Y = {} (should be above)", eye[1]);
        let planar = (eye[0] * eye[0] + eye[2] * eye[2]).sqrt();
        assert!(planar > 100.0, "eye should stand off the focus");
    }

    #[test]
    fn a_player_less_field_frame_falls_through_to_the_host_vantage() {
        let w = World::default();
        let f = resolve_field_camera(&w, &Camera::default(), None, [0.0, 0.0]);
        assert_eq!(f, FieldCameraFrame::HostDebugOrbit);
        assert!(frame_vp(&f, ([0.0; 3], [0.0; 3]), 4.0 / 3.0).is_none());
    }

    #[test]
    fn a_staged_cutscene_view_wins_over_the_follow_camera() {
        let w = world_with_player(10, 20);
        let staged = FieldCameraView {
            focus: [1.0, 2.0, 3.0],
            pitch: 0.1,
            yaw: 0.2,
            roll: 0.3,
            h: 400.0,
            tr_eye: [0.0, 10.0, 900.0],
        };
        let f = resolve_field_camera(&w, &Camera::default(), Some(staged), [0.0, 0.0]);
        assert_eq!(f, FieldCameraFrame::Cutscene(staged));
    }

    /// A running record owns the camera only once a beat staged a slot: a
    /// taunt with no op-`0x45` (garmel's Songi `P2[62]`) keeps the field
    /// camera on both hosts.
    #[test]
    fn a_timeline_owns_the_camera_only_after_a_camera_beat() {
        use legaia_engine_vm::field::CameraParam;
        let mut w = world_with_player(700, 800);
        assert!(!cutscene_owns_camera(&w), "no timeline");
        w.cutscene.timeline = Some(
            legaia_engine_field::cutscene_timeline::CutsceneTimeline::new(
                vec![0x4A, 0xFF, 0x7F],
                0,
            ),
        );
        assert!(w.cutscene_timeline_active());
        assert!(!cutscene_owns_camera(&w), "timeline, nothing staged");
        w.camera.state.params = vec![CameraParam {
            slot: 0,
            value: 300,
        }];
        assert!(cutscene_owns_camera(&w), "timeline + a staged slot");
        // A fight started under the running beat (`noaru` row 4) draws
        // through the battle camera on both hosts.
        w.mode = SceneMode::Battle;
        assert!(!cutscene_owns_camera(&w), "never in battle");
    }

    /// A record that commits its fight and ends its run on the `21` after
    /// `3E FF <row>` (`vozz` `P2[13]`, the Viguro pair) leaves the staged shot
    /// owning the frame until the battle opens: the intro wipes the shot,
    /// not a follow view framed around the player.
    #[test]
    fn a_committed_fight_keeps_the_shot_after_its_record_ends() {
        use legaia_engine_vm::field::CameraParam;
        let mut w = world_with_player(700, 800);
        w.camera.state.params = vec![CameraParam {
            slot: 0,
            value: 300,
        }];
        assert!(!cutscene_owns_camera(&w), "no timeline, no fight");
        w.carriers.pending_battle = Some(10);
        assert!(w.field_scripts_held_for_battle());
        assert!(cutscene_owns_camera(&w), "the fight holds the shot");
        w.camera.state.params.clear();
        assert!(!cutscene_owns_camera(&w), "nothing staged");
    }

    /// The op-`0x45` slot decode: focus X/Z come back **negated** out of the
    /// globals, the eye trio divides by the folded-in 6x world scale, and an
    /// absent slot takes its own fallback rather than voiding the beat.
    #[test]
    fn cutscene_view_decodes_the_op45_slots_per_slot() {
        use legaia_engine_vm::field::CameraParam;
        let mut w = world_with_player(700, 800);
        w.camera.state.params = vec![
            CameraParam {
                slot: 6,
                value: 0x2000u16.wrapping_neg(),
            },
            CameraParam {
                slot: 1,
                value: 1024,
            },
            CameraParam {
                slot: 5,
                value: 12000,
            },
        ];
        let v = cutscene_view(&w, [0.0, 0.0]);
        // Slot 6 held -(-0x2000) = 0x2000 as the world focus X.
        assert_eq!(v.focus[0], 8192.0);
        // Slot 8 absent -> the lead actor's Z.
        assert_eq!(v.focus[2], 800.0);
        assert!((v.yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert!((v.tr_eye[2] - 12000.0 / CUTSCENE_WORLD_SCALE).abs() < 1e-3);
        // Slot 9 absent -> the field H.
        assert_eq!(v.h, FIELD_H);
    }

    /// On the overworld the zone camera owns the walk frame: the resolver
    /// hands back the zone pose's retail words (eye trio in GTE units, focus
    /// on the player), and the field-frame view the screen effects project
    /// through lands every world point on the same screen pixel.
    #[test]
    fn overworld_walk_frame_is_the_zone_pose() {
        let mut w = world_with_player(8266, 8700);
        w.mode = SceneMode::WorldMap;
        let mut cam = Camera::default();
        cam.zone.active = true;
        // The `keikoku_chest_preload` live words: pitch 370, eye
        // (-69, 776, 8875), H 368.
        cam.globals.0[0] = 370;
        cam.globals.0[1] = 0;
        cam.globals.0[3] = -69;
        cam.globals.0[4] = 776;
        cam.globals.0[5] = 8875;
        cam.globals.0[9] = 368;
        // The follow writeback's focus, on the player (stored negated).
        cam.globals.0[6] = -8266;
        cam.globals.0[8] = -8700;
        let frame = resolve_field_camera(&w, &cam, None, [0.0, 0.0]);
        let FieldCameraFrame::WorldMapWalk { view, player } = frame else {
            panic!("expected the walk frame, got {frame:?}");
        };
        assert_eq!(player, [8266.0, 0.0, 8700.0]);
        assert_eq!(view.h, 368.0);
        assert!((view.pitch - to_rad(370.0)).abs() < 1e-6);
        for (got, want) in view.tr_eye.iter().zip([-69.0f32, 776.0, 8875.0]) {
            assert!((got - want).abs() < 1e-2, "{got} vs {want}");
        }
        // Not the pinned fallback.
        assert_ne!(view.tr_eye, world_map_walk_view(0, 0).tr_eye);

        let fv = frame.field_view().expect("field-frame view");
        let a = frame_vp(&frame, ([0.0; 3], [1.0; 3]), 4.0 / 3.0).unwrap();
        let b = fv.vp(4.0 / 3.0);
        let project = |m: &[f32; 16], p: [f32; 3]| {
            let v = [p[0], p[1], p[2], 1.0];
            let mut c = [0.0f32; 4];
            for (r, o) in c.iter_mut().enumerate() {
                *o = m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2] + m[12 + r] * v[3];
            }
            [c[0] / c[3], c[1] / c[3]]
        };
        for p in [
            [8266.0, 0.0, 8700.0],
            [8400.0, 150.0, 9000.0],
            [8000.0, -300.0, 9500.0],
        ] {
            let (pa, pb) = (project(&a, p), project(&b, p));
            assert!(
                (pa[0] - pb[0]).abs() < 1e-4 && (pa[1] - pb[1]).abs() < 1e-4,
                "{p:?}: {pa:?} vs {pb:?}"
            );
        }

        // A focus a record moved off the player is the point the world
        // scales about (`ending_vignette_rimelm_walkaway`'s credits walk).
        cam.globals.0[6] = -8166;
        cam.globals.0[8] = -8600;
        let FieldCameraFrame::WorldMapWalk { player, .. } =
            resolve_field_camera(&w, &cam, None, [0.0, 0.0])
        else {
            panic!("expected the walk frame");
        };
        assert_eq!(player, [8166.0, 0.0, 8600.0]);

        // Without a zone pose the terrain-less fallback still frames it.
        cam.zone.active = false;
        let FieldCameraFrame::WorldMapWalk { view, .. } =
            resolve_field_camera(&w, &cam, None, [0.0, 0.0])
        else {
            panic!("expected the walk frame");
        };
        assert_eq!(view, world_map_walk_view(0, 0));
    }

    /// The follow knobs are field-only, so a tilt / zoom / orbit banked in a
    /// town must not reach the overworld walk frame: the walk pose with every
    /// knob set equals the walk pose with none, and the d-pad compass agrees.
    #[test]
    fn overworld_walk_frame_ignores_banked_follow_knobs() {
        let mut w = world_with_player(8266, 8700);
        w.mode = SceneMode::WorldMap;
        let mut cam = Camera::default();
        cam.zone.active = true;
        cam.globals.0[0] = 370;
        cam.globals.0[3] = -69;
        cam.globals.0[4] = 776;
        cam.globals.0[5] = 8875;
        cam.globals.0[9] = 368;
        let clean = resolve_field_camera(&w, &cam, None, [0.0, 0.0]);
        let clean_az = cam.compass_azimuth_units_for(&w);
        cam.manual_orbit = 0.7;
        cam.manual_tilt = 0.5;
        cam.manual_zoom = 1.8;
        assert_eq!(resolve_field_camera(&w, &cam, None, [0.0, 0.0]), clean);
        assert_eq!(cam.compass_azimuth_units_for(&w), clean_az);
        // Back in the field the same knobs still steer.
        w.mode = SceneMode::Field;
        assert_ne!(
            resolve_field_camera(&w, &cam, None, [0.0, 0.0]).field_view(),
            clean.field_view()
        );
    }

    fn gliding(cam: &mut Camera) {
        let mut mv = legaia_engine_camera::camera_mover::CameraMover::default();
        mv.arm(
            [300, 0, 0, 0, 1200, 12000, -10, 0, -20, 512],
            [200, 400, 0, 0, 1200, 6000, -10, 0, -20, 512],
            120,
            1,
        );
        mv.tick(8);
        mv.write_globals(&mut cam.globals.0);
        cam.mover = Some(mv);
    }

    /// The draw lead is the share of the game frame already shown, under the
    /// smooth camera with a glide in flight; retail (`pin_retail`), the vsync
    /// a frame opens, no glide and a battle all draw the stored pose.
    #[test]
    fn the_draw_lead_follows_the_vsync_inside_the_frame() {
        let mut w = world_with_player(10, 20);
        let mut cam = Camera::default();
        gliding(&mut cam);
        w.clock.game_tick_live = true;
        w.clock.frame_step = 4;
        w.clock.frame_vsync = 2;
        assert!(w.toggles.smooth_camera);
        assert_eq!(
            camera_present_lead(&w, &cam),
            DrawLead {
                phase: 0.5,
                dt: 4,
                lag: 0.0,
                ..DrawLead::NONE
            }
        );
        w.clock.frame_vsync = 0;
        assert_eq!(camera_present_lead(&w, &cam).phase, 0.0);
        // A frame that outlasts its wait holds at the last share.
        w.clock.frame_vsync = 9;
        assert_eq!(camera_present_lead(&w, &cam).phase, 0.75);
        w.clock.frame_vsync = 2;
        let mut settled = cam.clone();
        settled.mover = None;
        assert_eq!(camera_present_lead(&w, &settled), DrawLead::NONE);
        let mode = w.mode;
        w.mode = SceneMode::Battle;
        assert_eq!(camera_present_lead(&w, &cam), DrawLead::NONE);
        w.mode = mode;
        w.toggles.pin_retail();
        assert_eq!(camera_present_lead(&w, &cam), DrawLead::NONE);
    }

    /// A script's glide draws through the follow arm from the globals even
    /// before the zone camera composes (`izumi`'s arrival glide), and the
    /// led draw moves along it while the unled frame - what the simulation
    /// reads - stays on the stored pose.
    #[test]
    fn a_scripted_glide_frames_the_follow_arm_before_the_zone_composes() {
        let w = world_with_player(10, 20);
        let mut cam = Camera::default();
        gliding(&mut cam);
        cam.zone.active = false;
        let fallback = field_follow_view(&cam, &w).unwrap();
        assert_eq!(fallback.pitch, to_rad(FIELD_PITCH_UNITS));
        cam.zone.script_view = true;
        let stored = field_follow_view(&cam, &w).unwrap();
        assert_eq!(stored.pitch, to_rad(f32::from(cam.globals.0[0] as i16)));
        assert_eq!(stored.focus, [10.0, 0.0, 20.0]);
        let led = field_follow_view_led(
            &cam,
            &w,
            DrawLead {
                phase: 0.5,
                dt: 4,
                lag: 0.0,
                ..DrawLead::NONE
            },
        )
        .unwrap();
        assert!(led.pitch < stored.pitch && led.yaw > stored.yaw);
        assert_eq!(
            resolve_field_camera(&w, &cam, None, [0.0, 0.0]),
            FieldCameraFrame::Follow(stored)
        );
    }

    /// A move the globals make in one step outside a glide (the follow
    /// ease's pass) draws over the vsyncs after it, from where the draw
    /// stood; a free-roam focus pin and a cut draw at once, and retail
    /// draws the stored pose.
    #[test]
    fn a_stepped_camera_move_draws_over_the_frame_after_it() {
        let mut w = world_with_player(10, 20);
        w.mode = SceneMode::Field;
        w.clock.game_tick_live = true;
        w.clock.frame_step = 2;
        w.clock.display_frames = 100;
        let mut cam = Camera::default();
        cam.zone.active = true;
        cam.globals.0[1] = 100;
        cam.globals.0[5] = 16000;
        // One ease pass: yaw +40, depth -300, and the focus pinned onto a
        // player who walked 16 units.
        let mark = cam.present_mark();
        cam.globals.0[1] = 140;
        cam.globals.0[5] = 15700;
        cam.globals.0[6] -= 16;
        cam.observe_present(&w, mark);
        let d = cam.led_delta(camera_present_lead(&w, &cam));
        assert_eq!((d[1], d[5], d[6]), (-40.0, 300.0, 0.0));
        w.clock.display_frames = 101;
        let d = cam.led_delta(camera_present_lead(&w, &cam));
        assert_eq!((d[1], d[5]), (-20.0, 150.0));
        // The next pass lands halfway: what was still to show carries in,
        // so the draw does not jump.
        let drawn = cam.globals.0[1] as f32 + d[1];
        let mark = cam.present_mark();
        cam.globals.0[1] = 180;
        cam.observe_present(&w, mark);
        let d = cam.led_delta(camera_present_lead(&w, &cam));
        assert_eq!(cam.globals.0[1] as f32 + d[1], drawn);
        w.clock.display_frames = 103;
        // (The smooth field actors' flag rides every field lead.)
        let none = DrawLead {
            actors: true,
            ..DrawLead::NONE
        };
        assert_eq!(camera_present_lead(&w, &cam), none);
        // A cut draws at once.
        w.clock.display_frames = 104;
        let mark = cam.present_mark();
        cam.globals.0[1] = 180 + 1024;
        cam.observe_present(&w, mark);
        assert_eq!(camera_present_lead(&w, &cam), none);
        // Retail draws the stored pose.
        let mark = cam.present_mark();
        cam.globals.0[1] += 40;
        cam.observe_present(&w, mark);
        assert!(camera_present_lead(&w, &cam).lag > 0.0);
        w.toggles.pin_retail();
        assert_eq!(camera_present_lead(&w, &cam), DrawLead::NONE);
    }
}

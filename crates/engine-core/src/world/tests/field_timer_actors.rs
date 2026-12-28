//! The three field-overlay frame-delta timer templates, driven through the
//! real field VM: the cinematic bar wipe (`43 0C` / `FUN_801DD784`), the
//! eased move (`43 09` with a tick count / `FUN_801DD4C4`) and the
//! floor-height-ladder oscillator (`4C 90` / `FUN_801DA930`).
//!
//! Every script below is the byte sequence a scene MAN actually carries -
//! the operand triples are quoted from the on-disc sites named in each test.

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// Give the world the frame cadence the field tick reads (`DAT_1F800393`).
fn field_world() -> World {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.clock.display_frame_step = 1;
    world
}

/// `43 0C 10 08 10` is the exact instruction `balden` / `balden2` P1[4..61]
/// and `town0c` P1[24] carry (11 / 11 / 7 sites at real opcode boundaries):
/// close over 16 ticks, hold 8, open over 16. The other on-disc flavour is
/// `18 08 A0` (`deroa` P2[9], `station3` P2[0]) - a slow reveal.
///
/// The property the disassembly states, end to end through the VM: the bars
/// grow to the full `0x73`, cover the screen, come back, and the record
/// retires itself.
#[test]
fn op_43_0c_runs_the_camera_shutter_wipe_to_full_and_back() {
    let mut world = field_world();
    world.load_field_script(vec![0x43, 0x0C, 0x10, 0x08, 0x10]);
    let mut heights = Vec::new();
    for _ in 0..64 {
        let _ = world.tick();
        heights.push(world.presentation.cinematic_bar);
    }
    let peak = *heights.iter().max().unwrap();
    assert_eq!(
        peak,
        legaia_engine_field::field_actor_timers::SHUTTER_FULL_BAR,
        "the envelope must reach the full 0x73: {heights:?}"
    );
    assert_eq!(
        *heights.last().unwrap(),
        0,
        "and the record must retire: {heights:?}"
    );
    assert!(world.presentation.cinematic_bars.is_none());
}

/// At full envelope the two bars cover a 224-line screen twice over - the
/// beat is a blackout, not a 2.35:1 crop. Asserted on the emitted rects so
/// the reading cannot drift back.
#[test]
fn the_full_envelope_blacks_out_the_whole_screen() {
    use legaia_engine_field::field_actor_timers as t;
    use legaia_render_kernels::shutter_bars::{SHUTTER_RETAIL_SCREEN_H, shutter_bar_rects};
    let [top, bottom] = shutter_bar_rects(t::SHUTTER_FULL_BAR, SHUTTER_RETAIL_SCREEN_H);
    assert!(bottom.y0 <= top.y1, "{top:?} / {bottom:?} leave a gap");
}

/// `jou`'s scene-entry script installs the ladder with `4C 9E` and then sets
/// rung after rung oscillating with `4C 90 <rung> 50 00 16 00 <phase> 80` -
/// period `0x50`, amplitude `0x16`, and an arm word whose burst count
/// phase-offsets each rung by ten steps. This drives that pair and asserts
/// the rung actually leaves the height the install gave it.
#[test]
fn op_4c_90_oscillates_a_floor_height_rung_the_ladder_installed() {
    let mut world = field_world();
    // `4C 9E` with the linear ramp `i * 0x20` (jou P1[0] `+0x003C`), then
    // `4C 90` on rung 4 (jou P1[0] `+0x0190`).
    let mut script = vec![0x4C, 0x9E];
    for i in 0..16u16 {
        script.extend_from_slice(&(i * 0x20).to_le_bytes());
    }
    script.extend_from_slice(&[0x4C, 0x90, 0x04, 0x50, 0x00, 0x16, 0x00, 0x00, 0x80]);
    world.load_field_script(script);

    let _ = world.tick(); // 4C 9E
    assert_eq!(
        world.terrain.floor_height_lut[4],
        -(4 * 0x20),
        "the install writes the negated ladder, matching the MAN-header seed"
    );
    let installed = world.terrain.floor_height_lut[4];

    let _ = world.tick(); // 4C 90 spawns
    assert_eq!(world.terrain.floor_tier_bobs.len(), 1);
    let mut seen = Vec::new();
    for _ in 0..96 {
        let _ = world.tick();
        seen.push(world.terrain.floor_height_lut[4]);
    }
    let hi = *seen.iter().max().unwrap();
    let lo = *seen.iter().min().unwrap();
    assert!(
        hi > installed,
        "the rung must rise off {installed}: span {lo}..{hi}"
    );
    assert!(lo < hi, "and swing back: span {lo}..{hi}");
    // Untouched rungs stay where the install put them.
    assert_eq!(world.terrain.floor_height_lut[5], -(5 * 0x20));
}

/// `4C 9F` is a retire sweep over the same handler, so it cancels every
/// live rung oscillator - it registers nothing.
#[test]
fn op_4c_9f_cancels_the_running_rung_oscillators() {
    // Two rungs armed, no sweep: both records stand.
    let mut spawn_only = field_world();
    let mut script = vec![0x4C, 0x90, 0x04, 0x50, 0x00, 0x16, 0x00, 0x00, 0x80];
    script.extend_from_slice(&[0x4C, 0x90, 0x05, 0x50, 0x00, 0x16, 0x00, 0x0A, 0x80]);
    spawn_only.load_field_script(script.clone());
    for _ in 0..4 {
        let _ = spawn_only.tick();
    }
    assert_eq!(spawn_only.terrain.floor_tier_bobs.len(), 2);

    // The same script with the sweep appended leaves none - which is the
    // contrast that makes the assertion non-vacuous.
    let mut swept = field_world();
    script.extend_from_slice(&[0x4C, 0x9F]);
    swept.load_field_script(script);
    for _ in 0..4 {
        let _ = swept.tick();
    }
    assert!(
        swept.terrain.floor_tier_bobs.is_empty(),
        "4C 9F sweeps the handler class"
    );
}

/// `43 09` with a non-zero tick count eases the ctx's actor to the target
/// triple over that many ticks, arriving exactly on the end value.
#[test]
fn op_43_09_with_ticks_eases_the_player_to_the_target() {
    let mut world = field_world();
    world.player_actor_slot = Some(1);
    {
        let a = world.spawn_actor(1);
        a.move_state.world_x = 0;
        a.move_state.world_z = 0;
    }
    // `[43, 09, x:i16, y:i16, z:i16, ticks:i16]`. `load_field_script` resets
    // the ctx, so the player class bit goes on afterwards.
    world.load_field_script(vec![
        0x43, 0x09, 0x00, 0x01, 0xFF, 0xFF, 0x00, 0x02, 0x08, 0x00,
    ]);
    world.field_ctx.flags |= 0x0100_0000;
    let _ = world.tick();
    assert_eq!(
        world.field_vm.eased_moves.len(),
        1,
        "the tween record spawned"
    );

    let mut xs = Vec::new();
    for _ in 0..8 {
        let _ = world.tick();
        xs.push(world.actors[1].move_state.world_x);
    }
    assert_eq!(xs.last().copied(), Some(0x0100), "arrives at the end value");
    assert_eq!(world.actors[1].move_state.world_z, 0x0200, "Z arrives too");
    // Quadratic, not linear: the halfway sample is nearer the start than the
    // midpoint would be.
    assert!(
        xs[3] < 0x0080,
        "t^2/d^2 keeps the halfway sample below the midpoint: {xs:?}"
    );
    assert!(
        world.field_vm.eased_moves.is_empty(),
        "the record retires on arrival"
    );
}

/// A `-1` axis in the operand stream disables that axis - the same
/// `0xFFFF` sentinel the zero-tick immediate branch skips. The Y operand
/// above is `0xFFFF`, so the actor's Y must be untouched by the tween.
#[test]
fn op_43_09_leaves_a_minus_one_axis_alone() {
    let mut world = field_world();
    world.player_actor_slot = Some(1);
    {
        let a = world.spawn_actor(1);
        a.physics.world_y = 0x0777;
    }
    world.load_field_script(vec![
        0x43, 0x09, 0x00, 0x01, 0xFF, 0xFF, 0x00, 0x02, 0x04, 0x00,
    ]);
    world.field_ctx.flags |= 0x0100_0000;
    for _ in 0..8 {
        let _ = world.tick();
    }
    assert_eq!(world.actors[1].physics.world_y, 0x0777);
}

/// The MAN loader's retire sweep drops every live timer record: its first
/// arm is `FUN_8003CF40` against `LAB_801DA930`, and a rung bob left running
/// across a scene change would keep writing into the next scene's ladder.
#[test]
fn the_man_load_sweep_drops_every_live_timer_record() {
    let mut world = field_world();
    world.load_field_script(vec![
        0x43, 0x0C, 0x10, 0x08, 0x10, 0x4C, 0x90, 0x04, 0x50, 0x00, 0x16, 0x00, 0x00, 0x80,
    ]);
    let _ = world.tick();
    let _ = world.tick();
    assert!(world.presentation.cinematic_bars.is_some());
    assert_eq!(world.terrain.floor_tier_bobs.len(), 1);
    let _ = world.man_load_actor_reset();
    assert!(world.presentation.cinematic_bars.is_none());
    assert_eq!(world.presentation.cinematic_bar, 0);
    assert!(world.terrain.floor_tier_bobs.is_empty());
    assert!(world.field_vm.eased_moves.is_empty());
}

/// The `+0x8E` inverted-Y mirror reaches a consumer.
///
/// `FUN_801DD4C4` stores `-Y` into the target's `+0x8E` when the target
/// carries `0x20000000` (`0x801DD6A4..0x801DD6B8`), and `FUN_8003BC08`'s
/// height arm reads it back negated into `+0x16` **instead of** sampling the
/// ground (`0x8003BC4C..0x8003BC64` branches past both floor arms). So the
/// property is not "the byte is stored" - it is that an armed mirror wins
/// over the terrain follow, and that the eased Y is what survives.
///
/// The script is `43 09` with a live Y axis and a tick count; the world runs
/// with `follow_terrain_height` on and a floor the player is nowhere near, so
/// an unmirrored move would be dragged onto it every frame.
#[test]
fn op_43_09_mirror_flag_holds_the_eased_y_against_the_terrain_follow() {
    use legaia_engine_field::field_actor_timers::EASE_TARGET_INVERT_Y;

    let script = vec![0x43, 0x09, 0x00, 0x01, 0x00, 0x02, 0x00, 0x03, 0x08, 0x00];

    // Control: no mirror flag. The terrain follow owns Y, and the tween's own
    // Y write (into the physics seat) does not reach `move_state`.
    let mut plain = field_world();
    plain.player_actor_slot = Some(1);
    plain.locomotion.follow_terrain_height = true;
    plain.spawn_actor(1);
    plain.load_field_script(script.clone());
    plain.field_ctx.flags |= 0x0100_0000;
    for _ in 0..4 {
        let _ = plain.tick();
    }
    assert_eq!(plain.locomotion.eased_mirror_y, None, "no flag, no latch");
    let floor = plain.sample_field_floor_height(
        plain.actors[1].move_state.world_x as i32,
        plain.actors[1].move_state.world_z as i32,
    ) as i16;
    assert_eq!(
        plain.actors[1].move_state.world_y, floor,
        "without the mirror the follow owns Y"
    );

    // With the flag: the latch carries `-Y` and the height arm writes `Y`.
    let mut mirrored = field_world();
    mirrored.player_actor_slot = Some(1);
    mirrored.locomotion.follow_terrain_height = true;
    mirrored.spawn_actor(1);
    mirrored.load_field_script(script);
    mirrored.field_ctx.flags |= 0x0100_0000 | EASE_TARGET_INVERT_Y;
    for _ in 0..4 {
        let _ = mirrored.tick();
    }
    let latch = mirrored
        .locomotion
        .eased_mirror_y
        .expect("the mirror flag arms the latch");
    let eased_y = mirrored.actors[1].physics.world_y;
    assert_eq!(latch, eased_y.wrapping_neg(), "the latch is the negated Y");
    assert_eq!(
        mirrored.actors[1].move_state.world_y, eased_y,
        "the height arm writes -(+0x8E) = the eased Y, not the floor"
    );

    // ...and the ease really moved Y off the floor, so the assertion above is
    // not accidentally comparing two zeros.
    assert_ne!(eased_y, 0, "the Y axis is live in this script");

    // The latch drops with the record: nothing left to hold Y once the move
    // has retired, so the follow takes over again.
    for _ in 0..16 {
        let _ = mirrored.tick();
    }
    assert!(
        mirrored.field_vm.eased_moves.is_empty(),
        "the tween retired"
    );
    assert_eq!(
        mirrored.locomotion.eased_mirror_y, None,
        "the latch retired too"
    );
}

/// `town0c`'s `43 0D 11 64 64 64`: a 17-unit grey screen frame (template
/// `0x801F2870`, tick `FUN_801DD9D4`) on OT entry 3, retired by `43 0E`.
#[test]
fn op_43_0d_spawns_a_screen_frame_and_43_0e_retires_it() {
    use crate::world::vm_hosts::{FieldHostImpl, field_step_routed};
    let mut world = World::new();
    let mut ctx = legaia_engine_vm::field::FieldCtx::default();
    let mut host = FieldHostImpl { world: &mut world };
    field_step_routed(
        &mut host,
        &mut ctx,
        &[0x43, 0x0D, 0x11, 0x64, 0x64, 0x64],
        0,
    );
    assert_eq!(
        world.presentation.screen_frames,
        vec![crate::world::ScreenFrame {
            width: 0x11,
            rgb: [0x64; 3],
            ot: 3
        }]
    );
    let prims = legaia_render_kernels::screen_prim::screen_frame_prims(17, [0x64; 3], 3, 320, 224);
    assert_eq!(prims.len(), 8);
    let mut host = FieldHostImpl { world: &mut world };
    field_step_routed(&mut host, &mut ctx, &[0x43, 0x0E], 0);
    assert!(world.presentation.screen_frames.is_empty());
}

/// The back-from-battle return as `tunnelc`'s capture shows it
/// (`captures/w52-G/tunnelc_return`): the MAN loader re-seats the ladder
/// from the header and retires the running oscillators, and the scene system
/// script's re-install (the host reloads `P1[0]`) arms fresh ones. So after a
/// fight the floor moves again, off the header's rest height, with one set of
/// oscillators - not the old set beside the new one.
#[test]
fn the_floor_keeps_moving_after_a_battle_with_one_set_of_oscillators() {
    let mut world = field_world();
    let header: [i16; 16] = std::array::from_fn(|i| -(i as i16) * 0x20);
    world.terrain.floor_height_lut = header;
    world.terrain.floor_height_lut_static = header;
    world.terrain.floor_height_lut_header = header;
    let script = vec![0x4C, 0x90, 0x04, 0x50, 0x00, 0x16, 0x00, 0x00, 0x80, 0x21];
    world.load_field_script(script.clone());
    for _ in 0..40 {
        let _ = world.tick();
    }
    assert_eq!(world.terrain.floor_tier_bobs.len(), 1);
    assert_ne!(
        world.terrain.floor_height_lut[4], header[4],
        "mid-swing at the fight"
    );

    // The fight ends; the host re-runs the entry script on the return.
    world.mode = SceneMode::Battle;
    world.finish_battle();
    assert_eq!(world.mode, SceneMode::Field);
    assert!(
        world.terrain.floor_tier_bobs.is_empty(),
        "the sweep retires them"
    );
    assert_eq!(
        world.terrain.floor_height_lut, header,
        "the ladder re-seated"
    );
    world.load_field_script(script);
    let mut seen = Vec::new();
    for _ in 0..96 {
        let _ = world.tick();
        seen.push(world.terrain.floor_height_lut[4]);
    }
    assert_eq!(world.terrain.floor_tier_bobs.len(), 1, "one set, not two");
    let (lo, hi) = (*seen.iter().min().unwrap(), *seen.iter().max().unwrap());
    assert!(
        lo < hi,
        "the floor keeps moving after the battle: {lo}..{hi}"
    );
    assert_eq!(
        lo, header[4],
        "it swings off the header's rest height, not the old swing's: {lo}..{hi}"
    );
}

/// The return decodes the MAN afresh, so the ladder a `4C 9E` install laid
/// over the shipped one does not survive a fight: the loader re-seats the
/// shipped words into the live rungs and the MAN-header copy alike, and only
/// the system script's re-run installs again. `jou` and `jouinb` show it
/// (`captures/w53-E/jou_return`, `jouinb_return`): the resident header back
/// at the shipped ramp when `FUN_8003AEB0` runs, the rungs there through the
/// fade, the install back on the field's first vsyncs.
#[test]
fn a_battle_return_re_seats_the_shipped_ladder_not_the_install() {
    let mut world = field_world();
    let header: [i16; 16] = std::array::from_fn(|i| -(i as i16) * 0x20);
    world.terrain.floor_height_lut = header;
    world.terrain.floor_height_lut_static = header;
    world.terrain.floor_height_lut_header = header;
    // `4C 9E` with sixteen words `i * 0x40`, then halt.
    let mut script = vec![0x4C, 0x9E];
    for i in 0..16u16 {
        script.extend_from_slice(&(i * 0x40).to_le_bytes());
    }
    script.push(0x21);
    world.load_field_script(script);
    for _ in 0..4 {
        let _ = world.tick();
    }
    let installed: [i16; 16] = std::array::from_fn(|i| -(i as i16) * 0x40);
    assert_eq!(world.terrain.floor_height_lut, installed, "the install ran");
    assert_eq!(world.terrain.floor_height_lut_static, installed);

    world.mode = SceneMode::Battle;
    world.finish_battle();
    assert_eq!(world.mode, SceneMode::Field);
    assert_eq!(world.terrain.floor_height_lut, header, "the live rungs");
    assert_eq!(
        world.terrain.floor_height_lut_static, header,
        "the MAN-header copy the camera composer reads"
    );
}

/// The return re-installs the scene's system script, whose installer tops up
/// an encounter step counter below 487 (`FUN_8003AB2C`,
/// `0x8003AC78..0x8003ACAC`) with half a reroll, two `rand()` draws. One at or
/// above it crosses the fight and leaves the stream alone.
#[test]
fn a_battle_return_tops_up_a_low_encounter_counter() {
    let back = |counter: i32| {
        let mut world = field_world();
        world.set_encounter_step_counter(counter);
        world.mode = SceneMode::Battle;
        world.finish_battle();
        assert_eq!(world.mode, SceneMode::Field);
        assert_eq!(
            world.encounter_step_counter(),
            counter,
            "not before the install slice"
        );
        world.run_entry_script_install_slice();
        (world.encounter_step_counter(), world.next_rand())
    };
    let (kept, word) = back(487);
    assert_eq!(kept, 487);
    let (raised, later) = back(1);
    // Half of `488..=1460`.
    assert!((245..=731).contains(&raised), "{raised}");
    assert_ne!(word, later, "the top-up's draws are on the shared stream");
}

/// A field clone (`4C 14`) remembers the actor it copied: the draw walk
/// draws the source's body for it (`FUN_801D835C` copies `src[+0x4C]`), and
/// the frame-cost model prices that draw off it.
#[test]
fn a_field_clone_names_the_body_it_copied() {
    let mut world = field_world();
    world.player_actor_slot = Some(1);
    world.spawn_actor(1);
    let slot = world
        .spawn_actor_clone(0xF8, 0x001E_2832, 0x0199)
        .expect("the pool seats the clone");
    assert_eq!(world.actors[slot].clone_of, Some(EasedMoveTarget::Player));
    assert_eq!(
        world.actors[slot].handler,
        legaia_engine_field::actor_handler::ActorHandler::ClipFade
    );
}

/// A clone's one handler is its fade (`FUN_801D820C`): the part tick, which
/// drains `+0x54` as a timer, does not run on it, and the fade rate holds.
#[test]
fn a_field_clone_fades_at_a_constant_rate() {
    let mut world = field_world();
    world.player_actor_slot = Some(1);
    world.spawn_actor(1);
    let slot = world
        .spawn_actor_clone(0xF8, 0x0028_3C3C, 178)
        .expect("the pool seats the clone");
    for n in 1..=3 {
        world.clock.frame_step = 2;
        world.tick_actor_physics();
        world.tick_handler_actors(2);
        assert_eq!(world.actors[slot].physics.focal_envelope, n * 356);
    }
}

/// On the retail walk the bars step once a game pass, by the pass's length,
/// and stand between two passes.
#[test]
fn on_the_retail_walk_the_bars_step_once_a_pass() {
    let mut world = field_world();
    world.toggles.smooth_walk = false;
    world.clock.game_tick_live = true;
    world.clock.frame_step = 2;
    world.load_field_script(vec![0x43, 0x0C, 0x10, 0x08, 0x10]);
    let mut moved = Vec::new();
    let mut heights = Vec::new();
    for tick in 0..60 {
        let was = world.presentation.cinematic_bar;
        let _ = world.tick();
        let is = world.presentation.cinematic_bar;
        if is != was {
            moved.push(tick);
            heights.push(is);
        }
    }
    let full = legaia_engine_field::field_actor_timers::SHUTTER_FULL_BAR;
    let closing: Vec<i16> = (1..8).map(|n| n * 2 * full / 16).collect();
    assert_eq!(heights[..7], closing, "two ticks a pass");
    assert!(moved.windows(2).all(|w| w[1] - w[0] >= 2), "{moved:?}");
    assert_eq!(heights.last(), Some(&0));
}

/// The camera's offset ease measures the player's drop from the footing the
/// pass before left. A fresh arrival has none and stands at height `0`: floor
/// `-256` (`concnow`) opens with a step of `12` and floor `-48` (`map01`)
/// with `3`.
#[test]
fn an_arrival_on_raised_ground_opens_with_a_step_of_the_offset_ease() {
    let mut world = field_world();
    world.install_field_player(0);
    let slot = usize::from(world.player_actor_slot.unwrap());
    world.actors[slot].active = true;
    for (floor, step) in [(-256, 12), (-48, 3)] {
        world.actors[slot].move_state.world_y = floor;
        world.camera.ease_prev_yz = None;
        world.camera.offset_ease = 0;
        world.tick_camera_offset_ease();
        assert_eq!(world.camera.offset_ease.unsigned_abs(), step, "{floor}");
    }
    // The field's copy is the pass tail's, on a pass and nowhere else.
    assert_eq!(world.camera.ease_prev_yz, None);
    world.clock.game_tick_fired = false;
    world.keep_ease_footing();
    assert_eq!(world.camera.ease_prev_yz, None);
    world.clock.game_tick_fired = true;
    world.keep_ease_footing();
    assert_eq!(world.camera.ease_prev_yz, world.player_footing_yz());
    world.mode = SceneMode::Battle;
    world.actors[slot].move_state.world_y = 0;
    world.keep_ease_footing();
    assert_eq!(world.camera.ease_prev_yz.unwrap().0, -48);
}

/// The party readout compares the player with where a game pass found him: a
/// display tick between two passes leaves the note alone.
#[test]
fn the_readouts_note_is_taken_on_a_pass() {
    let mut world = field_world();
    world.install_field_player(0);
    let slot = usize::from(world.player_actor_slot.unwrap());
    let mut note = |live: bool, fired: bool, x: i16| {
        world.clock.game_tick_live = live;
        world.clock.game_tick_fired = fired;
        world.actors[slot].move_state.world_x = x;
        world.keep_readout_pos();
        world.locomotion.player_pos_at_readout.unwrap().0
    };
    assert_eq!(note(true, true, 10), 10);
    assert_eq!(note(true, false, 20), 10);
    assert_eq!(note(true, true, 30), 30);
    assert_eq!(note(false, false, 40), 40);
}

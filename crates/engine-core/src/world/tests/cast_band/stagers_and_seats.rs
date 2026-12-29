//! Stager arms run from the cast-band seam, the sweep modules, and the seat-row
//! mapping.

use super::*;

/// PROT 0909 (Viguro) is spell id `0x87` through the action-id dispatcher's
/// own arithmetic (`903 + (id - 0x81)`), so this resolves with no disc: a
/// queued op-`0x20` call to the stager's arm 0 poses the summon seat and
/// advances the module phase.
#[test]
fn the_viguro_stager_runs_from_the_cast_band_seam() {
    let mut world = module_code_world();
    assert_eq!(world.cast_module_for(0x87), Some(909));
    world.casting.summon_actor_slot = Some(7);
    world.actors[7].battle.active_target = 2;
    world.actors[7].battle.render_flag = 0xFF;
    // The stager is reached through a part's op `0x20`, queued for the
    // module's next tick.
    world
        .casting
        .module_stager_calls
        .push((0, Default::default()));

    let run = world
        .run_cast_module_code(0x87, 0)
        .expect("PROT 0909 is a band entry");
    assert_eq!(run.prot_entry, 909);
    assert_eq!(
        world.actors[7].battle.active_target,
        legaia_engine_cast::cast_module_ticks::TARGET_CODE_ENEMY_ROW,
        "arm 0 retargets the summon seat to the enemy row"
    );
    assert_eq!(
        world.actors[7].battle.render_flag, 0,
        "and makes it visible"
    );
    assert_eq!(world.casting.module_phase, 1, "arm 0 advances ctx+0x279");
}

/// Viguro's creature has no node until its stager's arm 0 installs it
/// (`0x801F7B2C`): the seat the port stands before that is hidden, and every
/// other creature's shows from its seat arm.
#[test]
fn viguros_creature_is_hidden_until_its_stager_installs_it() {
    let mut world = module_code_world();
    let seated = |world: &mut World, spell: u8| {
        world.casting.summon_stager = Some(legaia_engine_battle_loop::cast_band::SummonStager {
            caster: 0,
            spell_id: spell,
            phase: legaia_engine_battle_loop::cast_band::SummonPhase::Armed,
            frames: 0,
            spawn: [0; 3],
            goal: [0; 3],
            walked: false,
        });
        world.seat_summon_actor(7);
        world.actors[7].battle.render_flag
    };
    assert_eq!(seated(&mut world, 0x88), 0);
    assert_eq!(seated(&mut world, 0x87), 0xFF);
}

/// A creature seated on a slot a field handler actor still holds draws: the
/// seat is a new node, with no handler and no model of the scene's.
#[test]
fn a_creature_seated_over_a_field_actor_draws() {
    let mut world = module_code_world();
    let a = &mut world.actors[7];
    a.active = true;
    a.tmd_binding = Some(7);
    a.handler = legaia_engine_field::actor_handler::ActorHandler::MorphWeights;
    assert!(!world.actor_slot_drawn(7));
    world.seat_summon_actor(7);
    assert!(world.actor_slot_drawn(7));
}

/// A stager call reads the creature's body point as the pass before drew
/// it: the snapshot taken at the head of the pass, not the pose the pass's
/// anim tick has since advanced to. Retail's draw is what stores
/// `+0x3C..+0x40`, and the part tick that makes the call runs ahead of it.
#[test]
fn a_stager_call_reads_the_body_point_the_pass_before_drew() {
    let mut world = module_code_world();
    world.casting.summon_actor_slot = Some(7);
    world.actors[7].move_state.world_x = 256;
    world.actors[7].move_state.world_z = -2304;
    // No pass snapshot (the per-vsync cadence): the live pose's point.
    assert_eq!(world.stager_creature_body(), Some([256, 0, -2304]));
    world.battle.readout_pairs = vec![None; 8];
    world.battle.readout_trios = vec![None; 8];
    world.battle.readout_pairs[7] = Some((278, -2540));
    world.battle.readout_trios[7] = Some([256.0, -334.0, -2304.0]);
    assert_eq!(world.stager_creature_body(), Some([278, -334, -2540]));
    world.casting.summon_actor_slot = None;
    assert_eq!(world.stager_creature_body(), None);
}

/// PROT 0922 (Puera, spell `0x94`)'s stager writes one byte and nothing
/// else, and only on arm 0 - the `bnez a1` at the routine's head. It is
/// reached through a part's op-`0x20` call, not off the module phase.
#[test]
fn the_puera_stager_writes_ctx_278_only_on_arm_zero() {
    let mut world = module_code_world();
    assert_eq!(world.cast_module_for(0x94), Some(922));
    // Arm 3 of the body writes no `ctx[+0x278]` of its own.
    world.casting.module_phase = 3;
    world
        .casting
        .module_stager_calls
        .push((1, Default::default()));
    world.run_cast_module_code(0x94, 3).unwrap();
    assert_eq!(world.casting.module_ctx_278, 0);
    world.casting.module_phase = 3;
    world
        .casting
        .module_stager_calls
        .push((0, Default::default()));
    world.run_cast_module_code(0x94, 3).unwrap();
    assert_eq!(world.casting.module_ctx_278, 3);
}

/// PROT 0927 (Juggernaut, spell `0x99`) sweeps the enemy row with the
/// never-kill clamp: the party is untouched and no monster drops below 1 HP.
#[test]
fn the_juggernaut_sweep_spares_the_party_and_never_kills() {
    let mut world = module_code_world();
    // A party of three: seats `0..3` are the party, `3..8` the enemy row.
    world.party.party_count = 3;
    assert_eq!(world.cast_module_for(0x99), Some(927));
    for i in 3..8 {
        world.actors[i].battle.hp = 40;
        world.actors[i].battle_monster_id = Some(1);
    }
    world.battle.set_battle_attack(0, 400);
    let run = world
        .run_cast_module_aoe(0x99, 0)
        .expect("PROT 0927 has a never-kill damage shape");
    assert_eq!(run.prot_entry, 927);
    assert!(
        !run.aoe_hits.is_empty(),
        "the sweep reached at least one seat"
    );
    assert!(
        run.aoe_hits.iter().all(|h| h.seat >= 3),
        "the party row is not swept"
    );
    for i in 0..3 {
        assert_eq!(world.actors[i].battle.hp, 100, "party seat {i} untouched");
    }
    for h in &run.aoe_hits {
        assert!(
            world.actors[h.seat as usize].battle.hp >= 1,
            "seat {} was killed by a HP-1 clamp",
            h.seat
        );
    }
    // A spell whose module has no never-kill shape takes the ordinary fold.
    assert!(world.run_cast_module_aoe(0x87, 0).is_none());
}

/// A lone member's monsters sit at engine slots `1..6`, but the kernels walk
/// retail's row, where they sit at `3..8` (`FUN_800513F0` seats monster `k` at
/// `3 + k` for every party size). Juggernaut's sweep over that row reaches
/// every engine monster and reports them by engine slot; nothing lands on the
/// lone member.
#[test]
fn a_lone_members_juggernaut_sweeps_the_engine_monster_row() {
    let mut world = module_code_world();
    assert_eq!(world.party.party_count, 1);
    for i in 1..6 {
        world.actors[i].battle_monster_id = Some(1);
        world.actors[i].battle.hp = 40;
    }
    for i in 6..12 {
        world.actors[i].active = false;
    }
    world.battle.set_battle_attack(0, 400);
    assert_eq!(world.cast_module_ctx().monster_count, 5);
    // A party caster's sweep rolls the summon body (`FUN_801DD0AC(0x12, 7, seat)`).
    let mut creature = legaia_engine_battle::monster_catalog::MonsterDef::new(10, "Evil", 100, 10);
    creature.intel = 200;
    world.tables.summon_creatures.insert(0x99, creature);
    let run = world.run_cast_module_aoe(0x99, 0).expect("PROT 0927");
    let mut seats: Vec<u8> = run.aoe_hits.iter().map(|h| h.seat).collect();
    seats.sort_unstable();
    assert_eq!(seats, vec![1, 2, 3, 4, 5], "every engine monster slot");
    assert_eq!(world.actors[0].battle.hp, 100, "the lone member untouched");
    for i in 1..6 {
        assert!(world.actors[i].battle.hp >= 1);
        assert!(world.actors[i].battle.hp < 40, "monster {i} took the sweep");
    }
}

/// A lone member casting Freed (PROT 0912, spell `0x8A`): the body freezes,
/// hides and hits retail's monster row `3..7`. Through the seam that row is
/// the engine's compacted monsters `1..5`, so every engine monster is hit and
/// the lone member - and the empty table above the monsters - is not.
#[test]
fn a_lone_members_freed_sweeps_the_engine_monster_row() {
    let mut world = module_code_world();
    assert_eq!(world.cast_module_for(0x8A), Some(912));
    for i in 1..5 {
        world.actors[i].battle_monster_id = Some(1);
    }
    for i in 5..12 {
        world.actors[i].active = false;
        world.actors[i].battle.hp = 0;
    }
    world.casting.summon_actor_slot = Some(9);
    world.actors[9].active = true;
    world.actors[9].battle.hp = 100;
    world.actors[0].battle.active_target = 1;
    let mut hit: Vec<u8> = Vec::new();
    let mut froze = false;
    for _ in 0..4000 {
        let run = world.run_cast_module_code(0x8A, 0).expect("PROT 0912");
        hit.extend(run.aoe_hits.iter().map(|h| h.seat));
        froze |= (1..5).all(|i| world.actors[i].battle.anim_rate.get() == 0);
        if !run.busy {
            break;
        }
    }
    hit.sort_unstable();
    hit.dedup();
    assert_eq!(
        hit,
        vec![1, 2, 3, 4],
        "Freed's sweep reached the engine monsters"
    );
    assert!(froze, "arm 0x10 froze every engine monster");
    assert_eq!(
        world.actors[0].battle.anim_rate.get(),
        8,
        "the caster is untouched"
    );
}

/// A full party's seat row is the engine's table unchanged: the kernels see
/// the same views, so the map adds nothing for a party of three.
#[test]
fn a_full_partys_seat_row_is_the_engine_table() {
    let mut world = module_code_world();
    world.party.party_count = 3;
    world.actors[3].battle.active_target = 5;
    let row = world.cast_seat_row();
    assert_eq!(row.len(), world.actors.len());
    for (i, st) in row.iter().enumerate() {
        assert_eq!(*st, world.cast_view(i as u8));
        assert_eq!(st.target_code, world.actors[i].battle.active_target);
    }
}

/// A lone member's row inserts retail's two zeroed empty seats and shifts
/// the monster row (and its target codes) up to `3`; writing the row back
/// drops the empty seats' writes and restores engine target codes.
#[test]
fn a_lone_members_seat_row_round_trips() {
    let mut world = module_code_world();
    world.actors[0].battle.active_target = 2; // engine monster 2 = retail 4
    world.actors[2].battle.active_target = 8; // the party-wide group code
    let row = world.cast_seat_row();
    assert_eq!(row.len(), world.actors.len() + 2);
    assert_eq!(row[1], Default::default());
    assert_eq!(row[2], Default::default());
    assert_eq!(row[0].target_code, 4);
    assert_eq!(row[4].hp, world.actors[2].battle.hp);
    assert_eq!(row[4].target_code, 8);
    let mut edited = row.clone();
    edited[1].hp = 7; // an empty seat: dropped
    edited[3].target_code = 0; // engine monster 1 retargets the member
    world.write_cast_seat_row(&edited);
    assert_eq!(world.actors[0].battle.active_target, 2);
    assert_eq!(world.actors[1].battle.active_target, 0);
    assert_eq!(world.actors[2].battle.active_target, 8);
    assert_eq!(world.actors[1].battle.hp, 100);
}

/// The tick seam the action SM already drives: arming the stager zeroes the
/// module phase (retail's `0x801E4B1C`) and each tick re-enters the module.
#[test]
fn arming_the_stager_zeroes_the_module_phase() {
    let mut world = module_code_world();
    world.casting.module_phase = 9;
    world.casting.module_ctx_278 = 7;
    world.arm_summon_stager(0, 0x87);
    assert_eq!(world.casting.module_phase, 0);
    assert_eq!(world.casting.module_ctx_278, 0);
    world.casting.summon_actor_slot = Some(7);
    assert!(
        world.summon_stager_tick(),
        "the stager is busy from tick one"
    );
    assert_eq!(
        world.casting.module_phase, 1,
        "the stager tick re-entered PROT 0909's module code"
    );
}

/// PROT 0912's arm 4 turns the four crystal triples arm 2 seated in round
/// the creature on its held passes - the first handle of each corner takes
/// the new spot and the other two copy its trio - and kills all twelve on
/// its pass (`0x801F7184..0x801F730C`, `0x801F7158..0x801F7174`).
#[test]
fn freed_arm_4_turns_then_kills_the_crystals() {
    use legaia_engine_cast::cast_module_camera as cam;
    let mut world = module_code_world();
    world.casting.summon_actor_slot = Some(9);
    world.actors[9].active = true;
    world.actors[9].move_state.world_x = 100;
    world.actors[9].move_state.world_z = -800;
    let mut scene = legaia_engine_effects::summon::SummonScene::spawn_parts(&[], &[], 0, [0; 3]);
    for _corner in 0..4 {
        for record in cam::FREED_CRYSTAL_RECORDS {
            scene
                .parts
                .push(legaia_engine_effects::summon::SummonPartRuntime {
                    model_sel: -1,
                    reserved: 0,
                    buf: vec![0x08],
                    state: Default::default(),
                    finished: false,
                    origin: Some([0; 3]),
                    tag: Some(record),
                    seat_pokes: Vec::new(),
                    seat_halve_speed: false,
                    halted_walks: 0,
                    walk_reached: false,
                    after_walk: false,
                    priced: false,
                });
        }
    }
    world.casting.active_summon = Some(scene);
    // Arm 3's pass zeroes the turn word; arm 4's first held pass steps it.
    world.casting.module_freed_turn = 99;
    world.freed_body_effects(3, 4, 0);
    assert_eq!(world.casting.module_freed_turn, 0);
    world.casting.module_settle_countdown = (8 << 6) - 8;
    world.freed_body_effects(4, 4, 0);
    assert_eq!(
        world.casting.module_freed_turn,
        -cam::FREED_CRYSTAL_TURN_STEP
    );
    let corners = cam::freed_crystal_corners(-cam::FREED_CRYSTAL_TURN_STEP, (8 << 6) - 8);
    let parts = &world.casting.active_summon.as_ref().unwrap().parts;
    for (k, &(dx, dz)) in corners.iter().enumerate() {
        for j in 0..3 {
            let s = &parts[3 * k + j].state;
            assert_eq!((s.world_x, s.world_z), (100 + dx, -800 + dz), "corner {k}");
        }
    }
    world.freed_body_effects(4, 5, 0);
    let scene = world.casting.active_summon.as_ref().unwrap();
    assert!(scene.parts[..12].iter().all(|p| p.finished));
    // The pass also seats arm 4's fifteen-part burst; with no pool installed
    // there is nothing to seat.
    assert_eq!(scene.parts.len(), 12);
}

/// A mode-3 cycler takes the part tick's arm on the frame that seats it: the
/// seater's own VM run has armed the gate and stored the rates, so the part
/// leaves the frame one step of its rates on with its gate at `2`
/// (`FUN_80021DF4`'s arm at `0x800226D8`, reached on the seat frame's list
/// walk). PROT 0921's backdrop cyclers read `+0x90 = 4`, `+0x9C = 2` there.
#[test]
fn a_cycler_takes_the_mode_3_arm_on_its_seat_frame() {
    let mut world = module_code_world();
    world.mode = legaia_engine_mode::mode::SceneMode::Battle;
    let mut scene = legaia_engine_effects::summon::SummonScene::spawn_parts(&[], &[], 0, [0; 3]);
    let mut state = vm::move_vm::ActorState {
        pc: 2,
        wait_timer: -1,
        ..Default::default()
    };
    state.move_submode = legaia_engine_effects::summon::RenderMode::Particle.raw();
    scene
        .parts
        .push(legaia_engine_effects::summon::SummonPartRuntime {
            model_sel: 0x4000,
            reserved: 0,
            // `0x2C` capture `(0, 488, 16, 1)`, `0x2E` rates `(2, 0, 0)`,
            // `WAIT_SET 100`, halt.
            buf: vec![0, 0, 0x2C, 0, 488, 16, 1, 0x2E, 2, 0, 0, 0x09, 100, 0x08],
            state,
            finished: false,
            origin: Some([0; 3]),
            tag: None,
            seat_pokes: Vec::new(),
            seat_halve_speed: false,
            halted_walks: 0,
            walk_reached: false,
            after_walk: false,
            priced: false,
        });
    world.casting.active_summon = Some(scene);
    world.seat_run_battle_fx();
    let part = &world.casting.active_summon.as_ref().unwrap().parts[0];
    assert_eq!(
        part.state.tween_scale_x,
        2 << 3,
        "the seater's run stored the rate"
    );
    assert_eq!(part.state.field_9c, 2, "the gate stepped past its arming");
    assert!(
        part.state.tween_src_x > 0,
        "the add took one step of its rate"
    );
    // A second call finds nothing newly seated and leaves the cycler alone.
    let h = part.state.tween_src_x;
    world.seat_run_battle_fx();
    let part = &world.casting.active_summon.as_ref().unwrap().parts[0];
    assert_eq!((part.state.field_9c, part.state.tween_src_x), (2, h));
}

/// PROT 0933 (Terra)'s arms 6 and 7 walk the whirl records by the frame
/// step once a pass (`+0x7A += step`, `+0x16 += 4 * step`,
/// `0x801F70FC..0x801F7124`), and arms `0xA` / `0xC` step the row's orbit
/// once a pass (`speed += 3 * step`, then `angle += speed`,
/// `0x801F75D4..0x801F7600`): the later ticks of a pass add nothing.
#[test]
fn terra_walks_its_whirl_and_orbit_once_a_pass() {
    let mut world = module_code_world();
    let mut scene = legaia_engine_effects::summon::SummonScene::spawn_parts(&[], &[], 0, [0; 3]);
    scene
        .parts
        .push(legaia_engine_effects::summon::SummonPartRuntime {
            model_sel: -1,
            reserved: 0,
            buf: vec![0x08],
            state: legaia_engine_vm::move_vm::ActorState {
                field_78: 0x1000,
                ..Default::default()
            },
            finished: false,
            origin: Some([0; 3]),
            tag: Some(0x801F_8838),
            seat_pokes: Vec::new(),
            seat_halve_speed: false,
            halted_walks: 0,
            walk_reached: false,
            after_walk: false,
            priced: false,
        });
    world.casting.active_summon = Some(scene);
    let step = world.module_frame_step();
    world.casting.module_pass_repeat = false;
    world.apply_terra_writes(6, false, 1, 9);
    world.casting.module_pass_repeat = true;
    world.apply_terra_writes(6, false, 1, 9);
    let s = &world.casting.active_summon.as_ref().unwrap().parts[0].state;
    assert_eq!(s.field_7a, u16::from(step));
    assert_eq!(s.world_y, 4 * i16::from(step));
    // The ring arm `0x11` keeps walks out with the creature in arms `0x13` and
    // `0x14` (`0x801F8168..0x801F817C`, `0x801F84E0..0x801F84F4`).
    world.casting.active_summon.as_mut().unwrap().parts[0].tag = Some(0x801F_903C);
    for (arm, repeat) in [(0x12, false), (0x13, false), (0x13, true), (0x14, false)] {
        world.casting.module_pass_repeat = repeat;
        world.apply_terra_writes(arm, false, 1, 9);
    }
    let s = &world.casting.active_summon.as_ref().unwrap().parts[0].state;
    assert_eq!(s.world_z, 2 * 0x20 * i16::from(step));
    world.casting.module_terra_orbit = (0, 0);
    for repeat in [false, true, true, false] {
        world.casting.module_pass_repeat = repeat;
        world.apply_terra_writes(0xA, false, 1, 9);
    }
    let k = 3 * i32::from(step);
    assert_eq!(world.casting.module_terra_orbit, (2 * k, k + 2 * k));
}

/// PROT 0933 (Terra)'s arm 0 shrinks the row to half scale and halves each
/// living monster's node radius `+0x58` beside it (`0x801F6C38..0x801F6C68`);
/// arm `0x15` doubles it back with the scale (`0x801F86C8..0x801F86E8`). The
/// ground shadow and the tint read that radius.
#[test]
fn terra_halves_the_rows_radius_with_its_scale() {
    let mut world = module_code_world();
    let e = 1usize;
    world.actors[e].battle.render_radius = Some(0x140);
    world.apply_terra_writes(0, true, 1, 9);
    assert_eq!(world.actors[e].battle.render_scale, Some(0x800));
    assert_eq!(world.actors[e].battle.render_radius, Some(0xA0));
    world.apply_terra_writes(0x15, true, 1, 9);
    assert_eq!(world.actors[e].battle.render_scale, None);
    assert_eq!(world.actors[e].battle.render_radius, Some(0x140));
}

/// PROT 0927 (Juggernaut)'s arm 0 does the same to its row
/// (`0x801F6C78..0x801F6CAC`), and arm 27 puts both back
/// (`0x801F80F0..0x801F8110`).
#[test]
fn juggernaut_halves_the_rows_radius_with_its_scale() {
    let mut world = module_code_world();
    let e = 1usize;
    world.actors[e].battle.render_radius = Some(0x140);
    world.apply_juggernaut_writes(0, true, 1, 0x99);
    assert_eq!(world.actors[e].battle.render_scale, Some(0x800));
    assert_eq!(world.actors[e].battle.render_radius, Some(0xA0));
    world.apply_juggernaut_writes(27, true, 1, 0x99);
    assert_eq!(world.actors[e].battle.render_scale, Some(0x1000));
    assert_eq!(world.actors[e].battle.render_radius, Some(0x140));
}

/// PROT 0921 (Iota)'s arm 9 takes `32 * delta` off each living monster's node
/// radius a pass while more than that is left (`0x801F7834..0x801F7858`), a
/// spent one standing at `0x20` (`0x801F787C..0x801F789C`), and arm `0xB`
/// puts the record's back (`0x801F7F84`).
#[test]
fn iota_shrinks_the_rows_radius_by_the_pass() {
    let mut world = module_code_world();
    let e = 1usize;
    let delta = i16::from(world.module_frame_step());
    let fall = 32
        * if world.toggles.battle_sm_frame_cadence {
            delta
        } else {
            1
        };
    world.actors[e].battle.render_radius = Some(2 * fall + 1);
    world.casting.module_cam.countdown.0 = 8 * 0x100;
    for want in [fall + 1, 1, 1] {
        world.apply_iota_writes(9, true, 1, 9);
        assert_eq!(world.actors[e].battle.render_radius, Some(want));
    }
    world.actors[e].battle.render_radius = Some(0);
    world.apply_iota_writes(9, true, 1, 9);
    assert_eq!(world.actors[e].battle.render_radius, Some(0x20));
    world.apply_iota_writes(0xB, true, 1, 9);
    assert_eq!(world.actors[e].battle.render_radius, None);
}

/// A Ra-Seru module's creature rate store (`sb ..,0x21D(s4)`) is on the
/// creature as the module's tick returns, ahead of the frame's anim tick:
/// PROT 0934's arm `0x12` pass stores `4` and the same pass's clip advance
/// already runs at it. Retail's creature cursor reads `388` on that pass
/// where a store held for the next pass's seat writes read `384`.
#[test]
fn ozma_creature_rate_store_lands_on_its_own_pass() {
    let mut world = module_code_world();
    let creature = 7u8;
    world.actors[usize::from(creature)].active = true;
    world.actors[usize::from(creature)].battle.anim_rate =
        legaia_engine_battle_vm::battle_anim_rate::AnimRate(2);
    world.apply_ozma_writes(0x12, true, 1, creature, 3, 0xA0);
    assert_eq!(
        world.actors[usize::from(creature)].battle.anim_rate,
        legaia_engine_battle_vm::battle_anim_rate::AnimRate(4)
    );
    assert_eq!(world.casting.module_cam.creature_rate, None);
}

/// PROT 0913 (Nova) draws its whirlwind on the world `rand()` stream: arm
/// `0x0D`'s pass one yaw a ring (`rand() % 0xFFF`), and every pass of arms
/// `0x0E..=0x10` an `x` and a `z` jitter a ring (`rand() % 63 - 0x20` off the
/// victim's plane pair), stored once the rings are seated.
#[test]
fn nova_draws_its_ring_yaws_and_jitters_on_the_world_stream() {
    use legaia_engine_battle_loop::nova_motion::{nova_ring_jitter, nova_ring_yaw};
    use legaia_engine_cast::cast_module_camera::NOVA_RING_RECORD;
    let mut world = module_code_world();
    world.actors[1].move_state.world_x = 100;
    world.actors[1].move_state.world_z = -800;
    world.casting.active_summon = Some(legaia_engine_effects::summon::SummonScene::spawn_parts(
        &[],
        &[],
        0,
        [0; 3],
    ));
    let mut state = world.rng_state;
    let mut draw = || {
        state = legaia_engine_system::rand::world_lcg_step(state);
        legaia_engine_system::rand::bios_rand_shape(state)
    };
    // Arm 0x0D's pass draws the yaws before the rings are seated.
    world.nova_victim_motion(0x0D, 0x0E, 0, 1);
    let yaws: Vec<i16> = (0..16).map(|_| nova_ring_yaw(draw())).collect();
    let scene = world.casting.active_summon.as_mut().unwrap();
    for _ in 0..16 {
        scene
            .parts
            .push(legaia_engine_effects::summon::SummonPartRuntime {
                model_sel: -1,
                reserved: 0,
                buf: vec![0x08],
                state: Default::default(),
                finished: false,
                origin: Some([0; 3]),
                tag: Some(NOVA_RING_RECORD),
                seat_pokes: Vec::new(),
                seat_halve_speed: false,
                halted_walks: 0,
                walk_reached: false,
                after_walk: false,
                priced: false,
            });
    }
    // Arm 0x0E's one pass jitters all sixteen, x then z, ring by ring.
    world.nova_victim_motion(0x0E, 0x0F, 0, 1);
    let parts = &world.casting.active_summon.as_ref().unwrap().parts;
    for (k, part) in parts.iter().enumerate() {
        let x = 100 + nova_ring_jitter(draw());
        let z = -800 + nova_ring_jitter(draw());
        assert_eq!(part.state.render_26, yaws[k], "ring {k} yaw");
        assert_eq!((part.state.world_x, part.state.world_z), (x, z), "ring {k}");
    }
    // Nothing else drew: the world's next word is the stream's.
    assert_eq!(world.next_rand(), draw());
}

/// Kiss of Death's arm 2 seats its burst ahead of its gate (`0x801F8AB8`) and
/// halts the whole handle list behind it (`0x801F8B14`), so the burst of the
/// leaving pass never steps. A record off that list still seats.
#[test]
fn an_arms_halt_takes_the_record_its_own_pass_seated() {
    use legaia_engine_cast::cast_module_camera as cmc;
    let mut world = World::default();
    let spawn = |r| cmc::ModuleSpawn {
        record: cmc::SpawnRecord::Module(r),
        anchor: cmc::SpawnAnchor::CasterShifted { dy: 0, dz: 0 },
    };
    let other = spawn(0x801F_9440);
    world.casting.module_debris = vec![spawn(cmc::KISS_OF_DEATH_PASS_RECORD), other];
    world.apply_capture_arm_part_writes(955, 1);
    assert_eq!(world.casting.module_debris.len(), 2, "arm 1 halts nothing");
    world.apply_capture_arm_part_writes(955, 2);
    assert_eq!(world.casting.module_debris, vec![other]);
}

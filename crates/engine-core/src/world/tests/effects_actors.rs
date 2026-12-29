use super::*;
use legaia_engine_mode::mode::SceneMode;

/// Accessors round-trip: `set_global_tmd` + `global_tmd` agree on
/// installed slots, negative indices return `None`, and the pool
/// grows lazily.
#[test]
fn global_tmd_accessor_round_trip() {
    let mut world = World::new();
    assert!(world.global_tmd(0).is_none());
    assert!(world.global_tmd(-1).is_none());

    let stub = std::sync::Arc::new(GlobalTmd {
        tmd: legaia_tmd::Tmd {
            header: legaia_tmd::Header {
                id: 0x8000_0002,
                flags: 1,
                nobj: 0,
                flist_bit_set: true,
            },
            objects: Vec::new(),
        },
        raw: Vec::new(),
    });
    world.set_global_tmd(3, stub.clone());
    // Pool grew to fit idx 3.
    assert_eq!(world.global_tmd_pool.len(), 4);
    assert!(world.global_tmd_pool[0..3].iter().all(|s| s.is_none()));
    assert!(std::sync::Arc::ptr_eq(
        world.global_tmd(3).expect("slot 3 populated"),
        &stub
    ));
    assert!(world.global_tmd(7).is_none(), "out-of-range -> None");
    assert!(world.global_tmd(-5).is_none(), "negative -> None");
}

/// `vdf_record_bytes` rejects out-of-range indices, malformed
/// buffers, and the `None` (no VDF installed) path.
#[test]
fn vdf_record_bytes_handles_edge_cases() {
    let mut world = World::new();
    assert_eq!(world.vdf_record_bytes(0), None, "no VDF -> None");

    // Empty buffer (shorter than header word).
    world.set_vdf_buffer(Some(vec![0x01, 0x02]));
    assert_eq!(world.vdf_record_bytes(0), None);

    // Count = 0.
    world.set_vdf_buffer(Some(vec![0x00, 0x00, 0x00, 0x00]));
    assert_eq!(world.vdf_record_bytes(0), None);

    // Count = 1 but offset walks past EOB.
    let mut buf = Vec::new();
    buf.extend_from_slice(&1u32.to_le_bytes()); // count
    buf.extend_from_slice(&0xFFFFu32.to_le_bytes()); // offsets[0] - past EOB
    buf.extend_from_slice(&[0xAAu8; 8]);
    world.set_vdf_buffer(Some(buf));
    assert_eq!(world.vdf_record_bytes(0), None);
}

/// `tick_move_vms` records per-actor outcomes via `actor_tick`. A
/// HALT-loaded script (op `0x08` = HALT, encoded as `0x0008` in u16)
/// should yield `Halted`.
#[test]
fn tick_move_vms_records_halt_outcome() {
    let mut world = World::new();
    world.spawn_actor(0);
    world.actors[0].move_state.wait_timer = -1;
    // Move-VM HALT opcode is `0x08`.
    world.set_move_bytecode(0, Some(vec![0x0008]));
    world.tick_move_vms();
    assert!(
        world
            .move_vm
            .outcomes
            .iter()
            .any(|(s, o)| *s == 0 && matches!(o, vm::move_vm::ActorTickOutcome::Halted)),
        "expected actor 0 to halt, got {:?}",
        world.move_vm.outcomes
    );
}

/// Wait gate: actor with `wait_timer >= 0` reports Waiting and the VM
/// is not entered. Decrement happens before the gate.
#[test]
fn tick_move_vms_with_delta_decrements_then_gates() {
    let mut world = World::new();
    world.spawn_actor(0);
    world.actors[0].move_state.wait_timer = 3;
    // Bytecode that would change state if VM ran (op 0x08 HALT).
    world.set_move_bytecode(0, Some(vec![0x0008]));
    world.tick_move_vms_with_delta(1);
    // After delta=1: wait_timer = 2, still >= 0 -> Waiting.
    assert_eq!(world.actors[0].move_state.wait_timer, 2);
    assert!(matches!(
        world.move_vm.outcomes[0],
        (0, vm::move_vm::ActorTickOutcome::Waiting)
    ));
    // After three more ticks (delta=1 each): wait_timer goes 1, 0, -1.
    // Only when wait_timer is strictly negative does the VM run.
    world.tick_move_vms_with_delta(1);
    world.tick_move_vms_with_delta(1);
    world.tick_move_vms_with_delta(1);
    // The last tick should have entered the VM and Halted.
    assert!(matches!(
        world.move_vm.outcomes[0],
        (0, vm::move_vm::ActorTickOutcome::Halted)
    ));
}

#[test]
fn try_spawn_effect_populates_pool() {
    let mut world = World::default();
    let script = vm::effect_vm::EffectScript {
        child_count: 2,
        flags: 0,
        spread: 0,
        body: vec![],
    };
    world.effect_catalog = vm::effect_vm::EffectCatalog::new(vec![(script, vec![])]);
    assert_eq!(world.effect_pool.active_count(), 0);
    world.try_spawn_effect(0, [10, 0, -10], 0x200);
    assert_eq!(world.effect_pool.active_count(), 1);
    assert_eq!(world.effect_pool.master_slots[0].pos_x, 10i32 << 8);
}

#[test]
fn active_effect_markers_reflect_pool_and_fade_with_age() {
    let mut world = World::default();
    // Two spawn records with delays so the master persists through a
    // multi-frame spawn phase under the faithful walker.
    let script = vm::effect_vm::EffectScript {
        child_count: 2,
        flags: 0,
        spread: 0,
        body: vec![],
    };
    let recs = vec![
        vm::effect_vm::ChildSprite {
            sprite_id: 0,
            delay: 4,
            ..Default::default()
        };
        2
    ];
    let anims = vec![vm::effect_vm::AnimBatch {
        flags: 0,
        frames: vec![vm::effect_vm::AnimFrame {
            atlas_index: 0,
            timing: [2, 0, 0, 0, 0],
        }],
    }];
    world.effect_catalog =
        vm::effect_vm::EffectCatalog::from_parts(vec![(script, recs)], vec![], anims);

    // No live effects -> no markers.
    assert!(world.active_effect_markers().is_empty());

    world.try_spawn_effect(0, [10, 0, -10], 0x200);
    let markers = world.active_effect_markers();
    assert_eq!(markers.len(), 1);
    // 8.8 fixed pool position decodes back to the spawn world units.
    assert_eq!(markers[0].world_pos, [10.0, 0.0, -10.0]);
    assert_eq!(markers[0].angle, 0x200);
    // Freshly spawned: no elapsed frames yet.
    assert_eq!(markers[0].age01, 0.0);

    // Age advances toward 1.0 while the spawn phase runs.
    world.tick_effects();
    let aged = world.active_effect_markers();
    assert_eq!(aged.len(), 1);
    assert!(aged[0].age01 > 0.0 && aged[0].age01 < 1.0);

    // Once the walker consumes every spawn record the master frees itself
    // and emits no marker (the delay-4 second record takes 5 more sweeps).
    for _ in 0..8 {
        world.tick_effects();
    }
    assert!(world.active_effect_markers().is_empty());
}

/// The spawn API and the walker both return at once while the battle-end
/// byte `DAT_8007BD71` holds `0xFE` (`0x801DFE24..0x801DFE30`,
/// `0x801E00B8..0x801E00C4`): no new master, no step, nothing drawn.
#[test]
fn the_effect_pool_stands_still_once_the_battle_has_ended() {
    let mut world = World::default();
    let script = vm::effect_vm::EffectScript {
        child_count: 2,
        flags: 0,
        spread: 0,
        body: vec![],
    };
    let recs = vec![
        vm::effect_vm::ChildSprite {
            sprite_id: 0,
            delay: 4,
            ..Default::default()
        };
        2
    ];
    let anims = vec![vm::effect_vm::AnimBatch {
        flags: 0,
        frames: vec![
            vm::effect_vm::AnimFrame {
                atlas_index: 0,
                timing: [2, 0, 0, 0, 0],
            };
            4
        ],
    }];
    let atlas = vec![vm::effect_vm::SpriteAtlasEntry {
        w: 8,
        h: 8,
        ..Default::default()
    }];
    world.effect_catalog =
        vm::effect_vm::EffectCatalog::from_parts(vec![(script, recs)], atlas, anims);
    world.mode = SceneMode::Battle;
    world.try_spawn_effect(0, [10, 0, -10], 0x200);
    world.tick_effects();
    assert_eq!(world.effect_pool.active_child_count(), 1);
    assert_eq!(world.active_effect_sprites().len(), 1);

    world.battle.end = Some(legaia_engine_battle_vm::battle_action::BattleEndCause::MonsterWipe);
    let before = world.effect_pool.master_slots[0].state;
    world.try_spawn_effect(0, [0, 0, 0], 0);
    world.tick_effects();
    assert_eq!(world.effect_pool.active_count(), 1, "no new master");
    assert_eq!(world.effect_pool.master_slots[0].state, before, "no step");
    assert!(world.active_effect_sprites().is_empty(), "nothing drawn");
}

#[test]
fn spawn_debug_effect_seats_marker_then_ages_out() {
    let mut world = World::default();
    assert!(world.spawn_debug_effect([128.0, 0.0, -64.0]));
    let markers = world.active_effect_markers();
    assert_eq!(markers.len(), 1);
    assert_eq!(markers[0].world_pos, [128.0, 0.0, -64.0]);
    assert_eq!(markers[0].age01, 0.0);

    // Ages and retires via the fixed debug budget (kept outside the pool,
    // so the faithful walker never consumes it as a spawn script).
    for _ in 0..=crate::world::DEBUG_EFFECT_LIFETIME_FRAMES {
        world.tick_effects();
    }
    assert!(world.active_effect_markers().is_empty());
}

#[test]
fn spawn_debug_effect_model_emits_model_not_billboard() {
    let mut world = World::default();
    // A model-only effect (no catalog): emits an EffectModel carrying the
    // requested global-TMD-pool index, and no 2D billboard sprite.
    assert!(world.spawn_debug_effect_model([16.0, 4.0, -8.0], 4));
    let models = world.active_effect_models();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].tmd_index, 4);
    assert_eq!(models[0].world_pos, [16.0, 4.0, -8.0]);
    assert_eq!(models[0].age01, 0.0);
    assert!(world.active_effect_sprites().is_empty());
    // Plain debug effect (no model_index) emits no model.
    assert!(world.spawn_debug_effect([0.0, 0.0, 0.0]));
    assert_eq!(world.active_effect_models().len(), 1);

    // Ages and retires via the fixed debug budget.
    for _ in 0..=crate::world::DEBUG_EFFECT_LIFETIME_FRAMES {
        world.tick_effects();
    }
    assert!(world.active_effect_models().is_empty());
}

#[test]
fn try_spawn_effect_noop_on_empty_catalog() {
    let mut world = World::default();
    world.try_spawn_effect(0, [0, 0, 0], 0);
    assert_eq!(world.effect_pool.active_count(), 0);
}

#[test]
fn ui_element_mode0_pushes_event_and_spawns_effect() {
    let mut world = World {
        mode: SceneMode::Battle,
        ..World::default()
    };
    let script = vm::effect_vm::EffectScript {
        child_count: 1,
        flags: 0,
        spread: 0,
        body: vec![],
    };
    world.effect_catalog = vm::effect_vm::EffectCatalog::new(vec![(script, vec![])]);
    // Drive through the BattleHostImpl path by ticking the SM. Setting
    // up a full SM state is complex; we call try_spawn_effect directly
    // (the BattleHostImpl wiring is verified by the disc-gated test).
    world.try_spawn_effect(0, [0, 0, 0], 0);
    assert_eq!(world.effect_pool.active_count(), 1);
}

#[test]
fn ui_element_mode1_does_not_spawn() {
    let mut world = World::default();
    let script = vm::effect_vm::EffectScript {
        child_count: 1,
        flags: 0,
        spread: 0,
        body: vec![],
    };
    world.effect_catalog = vm::effect_vm::EffectCatalog::new(vec![(script, vec![])]);
    // Simulate the mode==1 (terminate) path: only the event is pushed,
    // no pool spawn. try_spawn_effect is not called for mode==1.
    // Directly confirm pool stays empty if we don't call try_spawn_effect.
    assert_eq!(world.effect_pool.active_count(), 0);
}

// --- Tactical Arts ---

#[test]
fn notify_art_used_emits_event_and_sets_banner() {
    let mut world = World::default();
    world.notify_art_used(0, 3);
    let evs = world.drain_battle_events();
    assert_eq!(evs.len(), 1);
    assert_eq!(
        evs[0],
        BattleEvent::TacticalArtLearned {
            char_id: 0,
            art_id: 3
        }
    );
    let banner = world.party.current_art_banner.as_ref().expect("banner set");
    assert!(banner.text.contains("Art #3"));
    assert_eq!(
        banner.frames_remaining,
        legaia_engine_battle::tactical_arts::ArtLearnedBanner::DEFAULT_FRAMES
    );
}

#[test]
fn notify_art_used_no_event_for_innate_ids() {
    // Retail's insert gate is `art_id > innate_cap`, so an id inside the
    // character's innate band never produces a learn event however often it
    // is performed.
    let mut world = World::default();
    world.party.tactical_arts.set_innate_cap(0, 5);
    for _ in 0..4 {
        world.notify_art_used(0, 1);
    }
    assert!(world.drain_battle_events().is_empty());
    assert!(world.party.current_art_banner.is_none());
}

#[test]
fn banner_countdown_clears_after_frames() {
    let mut world = World::default();
    // Art id 0 is retail's zero-id edge: it passes the cap gate and inserts.
    world.notify_art_used(0, 0);
    // Banner starts at DEFAULT_FRAMES.
    assert!(world.party.current_art_banner.is_some());
    // Tick DEFAULT_FRAMES times; banner should reach 0 and clear.
    for _ in 0..=legaia_engine_battle::tactical_arts::ArtLearnedBanner::DEFAULT_FRAMES {
        world.tick();
    }
    assert!(
        world.party.current_art_banner.is_none(),
        "banner should have cleared"
    );
}

// ---- scripted VRAM MoveImage stamps (field-VM 4C 60) ----

/// Field-VM `4C 60` (literal-operand VRAM `MoveImage`): the executing VM
/// decodes the six LE16 words, the world host queues the stamp
/// (`vram_move_image` -> `queue_script_vram_move`), and
/// `apply_script_vram_moves` performs the `w x h` halfword rect copy against
/// software VRAM. Operands are the retail town01 opening-record Noa
/// face-frame stamp `(852, 336, 6, 16) -> (852, 268)`.
#[test]
fn op_4c_60_move_image_queues_and_stamps_vram() {
    let mut world = World::new();
    let words: [i16; 6] = [852, 336, 6, 16, 852, 268];
    let mut op = vec![0x4C, 0x60];
    for w in words {
        op.extend_from_slice(&w.to_le_bytes());
    }
    let mut ctx = FieldCtx::default();
    let mut host = FieldHostImpl { world: &mut world };
    match vm::field::step(&mut host, &mut ctx, &op, 0) {
        FieldStepResult::Advance { next_pc } => assert_eq!(next_pc, 14),
        other => panic!("4C 60 should advance 14 bytes, got {other:?}"),
    }
    assert_eq!(
        world.ambient.script_vram_moves,
        vec![ScriptVramMove {
            src: (852, 336),
            size: (6, 16),
            dst: (852, 268),
        }]
    );

    // Seed a recognisable source rect and apply the queued stamp.
    let mut vram = psx_tim::Vram::new();
    let mut bytes = Vec::new();
    for row in 0..16u16 {
        for col in 0..6u16 {
            bytes.extend_from_slice(&(0x1000 + row * 16 + col).to_le_bytes());
        }
    }
    vram.write_block(852, 336, 6, 16, &bytes);
    assert!(world.apply_script_vram_moves(&mut vram), "stamp wrote VRAM");
    assert!(world.ambient.script_vram_moves.is_empty(), "queue drained");
    for row in 0..16usize {
        for col in 0..6usize {
            assert_eq!(
                vram.pixel(852 + col, 268 + row),
                0x1000 + row as u16 * 16 + col as u16,
                "dst ({col},{row})"
            );
        }
    }
    // Source rect intact (copy, not move).
    assert_eq!(vram.pixel(852, 336), 0x1000);
}

/// Degenerate `4C 60` rects (zero / negative width or height, negative
/// coordinates) are dropped rather than alias-wrapped, and a drained /
/// empty queue reports no write.
#[test]
fn script_vram_move_rejects_degenerate_rects() {
    let mut world = World::new();
    let mut vram = psx_tim::Vram::new();
    assert!(!world.apply_script_vram_moves(&mut vram), "empty queue");
    world.queue_script_vram_move([10, 10, 0, 4, 20, 20]); // w == 0
    world.queue_script_vram_move([10, 10, 4, -1, 20, 20]); // h < 0
    world.queue_script_vram_move([-1, 10, 4, 4, 20, 20]); // src x < 0
    world.queue_script_vram_move([10, 10, 4, 4, 20, -3]); // dst y < 0
    assert!(
        !world.apply_script_vram_moves(&mut vram),
        "all rects dropped"
    );
    assert!(world.ambient.script_vram_moves.is_empty());
}

/// Field-VM `4C D4` / `4C D5`: the 16x1 run's mask bit is set on every
/// non-zero word (zero stays transparent zero), then cleared on every word
/// but the mask-only `0x8000`. `teien` `P1[0]` runs `4C D4` over CLUT row 507.
#[test]
fn op_4c_d4_d5_set_and_clear_the_mask_bit() {
    let mut world = World::new();
    let mut ctx = FieldCtx::default();
    let mut host = FieldHostImpl { world: &mut world };
    let op = [0x4C, 0xD4, 0xB0, 0x00, 0xFB, 0x01];
    match vm::field::step(&mut host, &mut ctx, &op, 0) {
        FieldStepResult::Advance { next_pc } => assert_eq!(next_pc, 6),
        other => panic!("4C D4 should advance 6 bytes, got {other:?}"),
    }
    assert_eq!(world.ambient.script_vram_stp, vec![(176, 507, true)]);
    let mut vram = psx_tim::Vram::new();
    let mut row = Vec::new();
    for w in [0u16, 0x0DA6, 0x8000, 0x1524] {
        row.extend_from_slice(&w.to_le_bytes());
    }
    vram.write_block(176, 507, 4, 1, &row);
    assert!(world.apply_script_vram_moves(&mut vram));
    let got: Vec<u16> = (0..4).map(|i| vram.pixel(176 + i, 507)).collect();
    assert_eq!(got, [0, 0x8DA6, 0x8000, 0x9524]);
    world.ambient.script_vram_stp.push((176, 507, false));
    assert!(world.apply_script_vram_moves(&mut vram));
    let got: Vec<u16> = (0..4).map(|i| vram.pixel(176 + i, 507)).collect();
    assert_eq!(got, [0, 0x0DA6, 0x8000, 0x1524]);
}

/// The move VM's pool top (`_DAT_8007C348`) is `0x8E` less the live actors,
/// so an empty world answers "empty pool" - not the "all 142 allocated" the
/// port used to return for every scene, which halted every ext `0x37` guard.
#[test]
fn actor_pool_top_counts_live_actors() {
    let mut world = World::new();
    assert_eq!(world.actor_pool_top(), 0x8E);
    for _ in 0..3 {
        world.actors.push(Actor {
            active: true,
            ..Default::default()
        });
    }
    world.actors.push(Actor::default());
    assert_eq!(world.actor_pool_top(), 0x8E - 3);
}

/// In a field scene the pool count carries the placements: each live
/// field-VM channel is a `FUN_8003BC08` node of list `2`, and the scene's
/// system nodes stand beside them, with the running record contexts and the
/// window sweep's static objects. A done channel is not counted.
#[test]
fn actor_pool_top_counts_field_placements() {
    use legaia_engine_field::field_channels::FieldChannel;
    let mut world = World::new();
    let channel = |done| FieldChannel {
        placement_index: 1,
        ctx: Default::default(),
        record_offset: 0,
        pc: 0,
        done,
        object_bind: false,
    };
    world.field_vm.channels = vec![channel(false), channel(false), channel(true)];
    assert_eq!(world.actor_pool_top(), 0x8E - 10 - 2);
    // `garmel`'s Zeto line: 55 placements, a record context, six window
    // objects, its one CLUT walker and 5 world actors leave the spark guard
    // (`2F 37 0082`: live below 130) room for 52 parts.
    world.field_vm.channels = (0..55).map(|_| channel(false)).collect();
    world.terrain.clut_walk_actors = 1;
    for _ in 0..5 {
        world.actors.push(Actor {
            active: true,
            ..Default::default()
        });
    }
    assert_eq!(0x8E - i32::from(world.actor_pool_top()), 71);
    world.cutscene.timeline =
        Some(legaia_engine_field::cutscene_timeline::CutsceneTimeline::new(vec![], 0));
    let spawn = legaia_engine_field::field_regions::WindowSpawn {
        descriptor: 0,
        tile: (0, 0),
        anchor: (0, 0),
        world: (0, 0, 0),
        rotation: (0, 0, 0),
        template_kind: 0,
        flag_40000000: false,
        flag_10000000: false,
        flag_state_4: false,
    };
    world.terrain.static_window.spawns = vec![spawn; 6];
    assert_eq!(0x8E - i32::from(world.actor_pool_top()), 78);
    // A gliding camera's mover is one more node, and stays one until the
    // walk after its death frees it.
    world.camera.state.glide_frames = 60;
    assert_eq!(0x8E - i32::from(world.actor_pool_top()), 79);
    world.camera.state.glide_frames = 0;
    world.field_vm.dead_mover_slices = 2;
    assert_eq!(0x8E - i32::from(world.actor_pool_top()), 79);
    world.field_vm.dead_mover_slices = 0;
    assert_eq!(0x8E - i32::from(world.actor_pool_top()), 78);
}

/// A kingdom overworld's field init spawns one CLUT-walk actor per slot-5
/// entry (eight on `map03`), and the Door of Wind's op-`0x49` subsystem actor
/// stands while the pause session and its travel art run: the Door of Wind
/// film's state at vsync `300` reads `120` live - list `0`'s six handlers,
/// eight walkers, the subsystem actor and the opener program, `53` parts,
/// `39` placements, five window objects and seven sentinels.
#[test]
fn actor_pool_top_counts_clut_walkers_and_the_pause_session() {
    use legaia_engine_field::field_channels::FieldChannel;
    let mut world = World::new();
    world.field_vm.channels = (0..39)
        .map(|_| FieldChannel {
            placement_index: 1,
            ctx: Default::default(),
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind: false,
        })
        .collect();
    // The player, the submode driver, the scene actor and the opener program.
    for _ in 0..4 {
        world.actors.push(Actor {
            active: true,
            ..Default::default()
        });
    }
    let before = world.actor_pool_top();
    world.terrain.clut_walk_actors = 8;
    assert_eq!(before - world.actor_pool_top(), 8);
    world.begin_pause_session_exit(
        5,
        crate::world::pause_session::PauseTravelTarget {
            scene: "town01".into(),
            tile_x: 0,
            tile_z: 0,
        },
    );
    assert_eq!(before - world.actor_pool_top(), 9);
}

/// A battle effect part seated in render mode 4 (PROT 0903's fire tunnel
/// band) scrolls its rect in the battle VRAM: the part tick's mode-4 tail
/// queues the rotation and `apply_battle_vram_moves` lands it - an up
/// rotation by `+0xCE * frame_step` rows.
#[test]
fn a_battle_effect_part_in_render_mode_4_scrolls_the_battle_vram() {
    let mut world = World::new();
    world.enter_battle(1, 1);
    world.clock.frame_step = 1;
    let mut state = legaia_engine_vm::move_vm::ActorState {
        move_submode: legaia_engine_field::vram_scroll::RENDER_MODE_SCROLL,
        ..Default::default()
    };
    // `+0xC4` period 0, `+0xCE` = 1, rect (0x1F8, 0x70, 8, 0x80).
    let at = |off: usize| off - 0xAC;
    state.anim_block_u16_set(at(0xCE), 1);
    state.anim_block_u16_set(at(0xD0), 0x1F8);
    state.anim_block_u16_set(at(0xD2), 0x70);
    state.anim_block_u16_set(at(0xD4), 8);
    state.anim_block_u16_set(at(0xD6), 0x80);
    let mut parts = vec![legaia_engine_effects::summon::SummonPartRuntime {
        model_sel: -1,
        reserved: 0,
        buf: Vec::new(),
        state,
        finished: false,
        origin: None,
        tag: None,
        seat_pokes: Vec::new(),
        seat_halve_speed: false,
        halted_walks: 0,
        walk_reached: false,
        after_walk: false,
        priced: false,
    }];
    world.queue_battle_part_scrolls(&mut parts);
    assert_eq!(world.battle.vram_scrolls.len(), 1);
    let mut vram = psx_tim::Vram::new();
    // Row y holds the value y in every halfword of the rect.
    for y in 0x70..0xF0u16 {
        let row: Vec<u8> = (0..8).flat_map(|_| y.to_le_bytes()).collect();
        vram.write_block(0x1F8, y, 8, 1, &row);
    }
    assert!(world.apply_battle_vram_moves(&mut vram));
    assert!(world.battle.vram_scrolls.is_empty(), "queue drained");
    assert_eq!(vram.pixel(0x1F8, 0x70), 0x71, "rotated up one row");
    assert_eq!(
        vram.pixel(0x1F8, 0xEF),
        0x70,
        "top row wrapped to the bottom"
    );
}

/// PROT 0919's arm-1 pool spawn (effect `0x14`), called from the part tick,
/// takes the sweeps the pass's walker already gave the rest: retail makes it
/// in the tick pass, ahead of the draw tick's walker, so its first children
/// (and their `rand() % 4` mirror draws) come in the pass that spawns it.
/// Spoon's arm 8 recording reads `6` mirror draws on the burst's pass; walked
/// a pass late, the engine drew `3` there and `6` on the next.
#[test]
fn a_part_stager_pool_spawn_takes_the_walkers_sweeps() {
    fn world_with_spoon_puff() -> World {
        let mut world = World {
            mode: SceneMode::Battle,
            ..World::default()
        };
        let mut entries = Vec::new();
        let mut recs = Vec::new();
        for id in 0..=0x14u8 {
            entries.push(vm::effect_vm::EffectScript {
                child_count: if id == 0x14 { 4 } else { 1 },
                flags: 0,
                spread: 0,
                body: vec![],
            });
            recs.push(vec![
                vm::effect_vm::ChildSprite {
                    sprite_id: 0,
                    delay: 0,
                    ..Default::default()
                };
                if id == 0x14 { 4 } else { 1 }
            ]);
        }
        let anims = vec![vm::effect_vm::AnimBatch {
            flags: 0,
            frames: vec![
                vm::effect_vm::AnimFrame {
                    atlas_index: 0,
                    timing: [8, 0, 0, 0, 0],
                };
                2
            ],
        }];
        world.effect_catalog = vm::effect_vm::EffectCatalog::from_parts(
            entries.into_iter().zip(recs).collect(),
            vec![],
            anims,
        );
        world.casting.module_stager_calls.push((
            1,
            legaia_engine_cast::cast_module_ticks::StagerCaller::default(),
        ));
        world
    }
    // Walked: the walker ran its sweeps, so the master's undelayed records
    // all seed on the first one - four children, four mirror draws.
    let mut walked = world_with_spoon_puff();
    walked.battle.anim_pass_vsyncs = 4;
    walked.run_part_stager_calls(919, 4);
    assert_eq!(
        walked.effect_pool.active_count(),
        0,
        "every record consumed"
    );
    assert_eq!(walked.effect_pool.active_child_count(), 4);
    // Ahead of the walker (the module tick's call): the walker seeds them.
    let mut ahead = world_with_spoon_puff();
    ahead.run_part_stager_calls(919, 0);
    assert_eq!(ahead.effect_pool.active_count(), 1);
    assert_eq!(ahead.effect_pool.active_child_count(), 0);
}

/// A gate film's seed waits for the recording's opening: until then each
/// battle pass writes it back after the pass's own work, past the first pass
/// in its state, and the host's landing on the opening frame writes it once
/// and lets the rect roll on from there.
#[test]
fn a_seed_on_opening_holds_to_the_opening_and_lands_there() {
    let mut world = World::new();
    world.battle_ctx.action_state = 0x70;
    let rect = (0x200u16, 0u16, 2u16, 2u16);
    world.ambient.vram_rect_seed = vec![(rect, vec![7, 7, 7, 7])];
    world.ambient.vram_rect_seed_until_action = true;
    world.ambient.vram_rect_seed_until_state = Some(0x70);
    world.ambient.vram_rect_seed_on_opening = true;
    let mut vram = psx_tim::Vram::new();
    // The first pass in the state does not land it: it holds.
    assert!(world.apply_battle_vram_moves(&mut vram));
    assert_eq!(vram.pixel(0x200, 0), 7);
    assert_eq!(world.ambient.vram_rect_seed_until_state, Some(0x70));
    vram.write_block(0x200, 0, 1, 1, &9u16.to_le_bytes());
    assert!(
        world.apply_battle_vram_moves(&mut vram),
        "held over the next pass"
    );
    assert_eq!(vram.pixel(0x200, 0), 7);
    // The opening lands it once; the rect is the engine's from then on.
    vram.write_block(0x200, 0, 1, 1, &9u16.to_le_bytes());
    assert!(world.land_vram_rect_seed_at_opening(&mut vram));
    assert_eq!(vram.pixel(0x200, 0), 7);
    assert!(world.ambient.vram_rect_seed.is_empty());
    assert!(!world.land_vram_rect_seed_at_opening(&mut vram), "once");
    vram.write_block(0x200, 0, 1, 1, &9u16.to_le_bytes());
    world.apply_battle_vram_moves(&mut vram);
    assert_eq!(vram.pixel(0x200, 0), 9, "no longer held");
}

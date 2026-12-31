use super::*;
use legaia_engine_mode::mode::SceneMode;

/// Dialog-advance host hook (`op 0x4C n5 sub-4`): when `current_dialog`
/// is set, the VM halts at the poll site. A just-pressed Cross /
/// Circle clears the request inline and unblocks the VM the same
/// frame, with a `DialogDismissed` event surfaced for downstream
/// HUD consumers.
#[test]
fn dialog_advance_halts_then_clears_on_just_pressed_cross() {
    use legaia_engine_system::input::PadButton;

    let mut world = World::new();
    world.mode = SceneMode::Field;

    // Open dialogue via the interaction path (the real opener), then arm a
    // poll (4C 54) followed by a sentinel op.
    // 0x4C 0x54: dialog-advance poll (2 bytes).
    // 0x00: sentinel that makes `step_field` advance further once the dialog
    //   clears.
    world.npcs.dialog.insert(3, vec![0x1F, b'h', b'i', 0x00]);
    world.trigger_field_interact(0x05, 0x03);
    let bc = vec![0x4C, 0x54, 0x00];
    world.load_field_script(bc);

    // Tick 1: the dialog is open and the 4C 54 poll parks on it.
    let _ = world.tick();
    assert!(world.dialog.current.is_some(), "dialog should be open");

    // No buttons pressed: the poll halts at the same PC.
    world.input.set_pad(0);
    let pc_before = world.field_pc;
    let _ = world.tick();
    assert!(
        world.dialog.current.is_some(),
        "dialog persists with no input"
    );
    assert_eq!(
        world.field_pc, pc_before,
        "VM should halt at the poll PC while dialog is active"
    );

    // Cross just-pressed: the host clears the request inline and
    // advances PC by 2 (past the poll).
    world.input.set_pad(PadButton::Cross.mask());
    let _ = world.tick();
    // The poll re-runs on the next game frame.
    while !world.clock.script_slice_due() {
        let _ = world.tick();
    }
    assert!(
        world.dialog.current.is_none(),
        "dialog should clear on just-pressed Cross",
    );
    let evs = world.drain_field_events();
    assert!(
        evs.iter().any(|e| matches!(e, FieldEvent::DialogDismissed)),
        "expected DialogDismissed event, got {evs:?}",
    );
    assert!(
        world.field_pc > pc_before,
        "VM should advance past poll PC ({} > {})",
        world.field_pc,
        pc_before,
    );
}

/// Dialog-advance hook returns `false` (advance) when no dialog is
/// active. Mirrors the retail dispatcher's behavior when
/// `FUN_801D65D8(0)` returns zero (dialog done).
#[test]
fn dialog_advance_no_op_when_no_dialog() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    // Just the poll + sentinel - no preceding 0x3F.
    let bc = vec![0x4C, 0x54, 0x00];
    world.load_field_script(bc);
    let pc_before = world.field_pc;
    let _ = world.tick();
    assert!(
        world.field_pc > pc_before,
        "VM should advance immediately when no dialog is showing",
    );
}

/// Op 0x3A (add_money) clamps to `[0, 9_999_999]` and emits `AddMoney`.
#[test]
fn field_op_3a_clamps_and_emits_add_money() {
    let mut world = World::new();
    world.party.money = 100;
    world.mode = SceneMode::Field;
    // 0x3A op0=0xFF op1=0xFF op2=0xFF (24-bit -1) → delta = -1.
    // The op handler reads the 3-byte payload; sign-extend to i32.
    let bytecode = vec![0x3A, 0xFF, 0xFF, 0xFF];
    world.load_field_script(bytecode);
    let _ = world.tick();
    assert!(world.party.money >= 0, "money clamps to non-negative");
    let evs = world.drain_field_events();
    assert!(
        evs.iter().any(|e| matches!(e, FieldEvent::AddMoney { .. })),
        "expected AddMoney event, got {evs:?}"
    );
}

/// Op 0x3C (party_add) appends to `party_actor_slots` and seeds the
/// leader on the empty-party path.
#[test]
fn field_op_3c_party_add_first_member_becomes_leader() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    // An empty party (`World::new` defaults to the three-member identity).
    world.party.party_count = 0;
    // 0x3C + char_id (op0).
    let bytecode = vec![0x3C, 0x07];
    world.load_field_script(bytecode);
    let _ = world.tick();
    assert_eq!(world.party.party_actor_slots, vec![Some(7)]);
    assert_eq!(world.party.party_leader_slot, Some(7));
    let evs = world.drain_field_events();
    assert!(
        evs.iter().any(|e| matches!(
            e,
            FieldEvent::PartyAdd {
                char_id: 7,
                accepted: true
            }
        )),
        "expected PartyAdd event, got {evs:?}"
    );
}

/// Drain helper empties the queue.
#[test]
fn drain_field_events_empties_queue() {
    let mut world = World::new();
    world
        .pending_field_events
        .push(FieldEvent::GiveItem { item_id: 1 });
    let drained = world.drain_field_events();
    assert_eq!(drained.len(), 1);
    assert!(world.pending_field_events.is_empty());
}

/// Op `0x4C 0x80` (actor allocator) walks `count` variable-length
/// records using the `FUN_8003CA38` packet-length rule, emits one
/// `ActorAllocate` event, and queues each record's bytecode in
/// `pending_actor_spawns`. Encoding here: count=2, two records each
/// terminated by `0x00`.
#[test]
fn field_op_4c_n8_sub0_walks_records_and_queues_spawns() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    // [4C, 0x80, 2, 0x40, 0x41, 0x00, 0xC1, 0x42, 0x00]
    //   record 0 = [0x40, 0x41] (two normal tokens, terminator 0x00)
    //   record 1 = [0xC1, 0x42] (escape pair via 0xCx high nibble)
    let bytecode = vec![0x4C, 0x80, 0x02, 0x40, 0x41, 0x00, 0xC1, 0x42, 0x00];
    world.load_field_script(bytecode);
    // One *instruction*, not one frame: a frame runs a whole retail slice
    // ([`World::step_field_frame_slice`]) and would carry the PC on into the
    // bytes after them, which says nothing about this opcode's own PC delta.
    let _ = world.step_field();
    // The parent's PC lands past both records (`0x801E1F78..0x801E1FB8`).
    assert_eq!(world.field_pc, 9);
    // Pending queue should hold both records, in emission order.
    let spawns = world.drain_actor_spawns();
    assert_eq!(spawns.len(), 2);
    assert_eq!(spawns[0], vec![0x40, 0x41]);
    assert_eq!(spawns[1], vec![0xC1, 0x42]);
    // The event queue should also carry one ActorAllocate with both
    // records.
    let evs = world.drain_field_events();
    let allocate = evs
        .iter()
        .find_map(|e| match e {
            FieldEvent::ActorAllocate { records } => Some(records.clone()),
            _ => None,
        })
        .expect("expected ActorAllocate event");
    assert_eq!(allocate.len(), 2);
    assert_eq!(allocate[0], vec![0x40, 0x41]);
    assert_eq!(allocate[1], vec![0xC1, 0x42]);
}

/// `count = 0` is a legal degenerate case - no records walked, no
/// event payload, but the event is still emitted to mark the
/// allocator call site.
#[test]
fn field_op_4c_n8_sub0_zero_count_emits_empty_event() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    let bytecode = vec![0x4C, 0x80, 0x00];
    world.load_field_script(bytecode);
    let _ = world.tick();
    assert_eq!(world.field_pc, 3);
    assert!(world.drain_actor_spawns().is_empty());
    let evs = world.drain_field_events();
    assert!(
        evs.iter().any(|e| matches!(
            e,
            FieldEvent::ActorAllocate { records } if records.is_empty()
        )),
        "expected empty ActorAllocate event, got {evs:?}"
    );
}

/// `drain_actor_spawns` empties the queue.
#[test]
fn drain_actor_spawns_empties_queue() {
    let mut world = World::new();
    world.pending_actor_spawns.push(vec![0xAA, 0xBB]);
    let drained = world.drain_actor_spawns();
    assert_eq!(drained, vec![vec![0xAA, 0xBB]]);
    assert!(world.pending_actor_spawns.is_empty());
}

/// `materialize_actor_spawns` allocates a fresh slot from
/// `start_slot..MAX_ACTORS`, populates it with the queued record, and
/// emits an `ActorSpawned` event.
#[test]
fn materialize_actor_spawns_allocates_slot_and_emits_event() {
    let mut world = World::new();
    world.pending_actor_spawns.push(vec![0x10, 0x20, 0x30]);
    let allocated = world.materialize_actor_spawns(8);
    assert_eq!(allocated, 1);
    assert!(world.pending_actor_spawns.is_empty());
    assert!(world.actors[8].active);
    assert_eq!(
        world.actors[8].spawn_record.as_deref(),
        Some(&[0x10, 0x20, 0x30][..])
    );
    assert_eq!(world.actors[8].kind, 0);
    assert_eq!(world.actors[8].variant, 0);
    let evs = world.drain_field_events();
    let spawned = evs
        .iter()
        .find_map(|e| match e {
            FieldEvent::ActorSpawned {
                slot,
                kind,
                variant,
                record,
            } => Some((*slot, *kind, *variant, record.clone())),
            _ => None,
        })
        .expect("expected ActorSpawned event");
    assert_eq!(spawned, (8u8, 0u16, 0u16, vec![0x10, 0x20, 0x30]));
}

/// `materialize_actor_spawns` allocates consecutive inactive slots
/// when several spawn requests are queued.
#[test]
fn materialize_actor_spawns_fills_consecutive_inactive_slots() {
    let mut world = World::new();
    world.pending_actor_spawns.push(vec![0xAA]);
    world.pending_actor_spawns.push(vec![0xBB]);
    world.pending_actor_spawns.push(vec![0xCC]);
    let allocated = world.materialize_actor_spawns(4);
    assert_eq!(allocated, 3);
    assert!(world.actors[4].active);
    assert!(world.actors[5].active);
    assert!(world.actors[6].active);
    assert_eq!(world.actors[4].spawn_record.as_deref(), Some(&[0xAA][..]));
    assert_eq!(world.actors[5].spawn_record.as_deref(), Some(&[0xBB][..]));
    assert_eq!(world.actors[6].spawn_record.as_deref(), Some(&[0xCC][..]));
}

/// Slots below `start_slot` are reserved - even when they are
/// inactive, the materializer doesn't touch them.
#[test]
fn materialize_actor_spawns_skips_reserved_low_slots() {
    let mut world = World::new();
    // Slot 0 is inactive but reserved (start_slot=10).
    world.pending_actor_spawns.push(vec![0xDE, 0xAD]);
    world.materialize_actor_spawns(10);
    assert!(!world.actors[0].active);
    assert!(world.actors[10].active);
}

/// Mirrors retail's "pool exhausted → bail silently" branch of
/// `FUN_801D77F4`. When no inactive slot is available in the
/// allocation range, the record is dropped and a `ActorSpawnFailed`
/// event is emitted instead of `ActorSpawned`.
#[test]
fn materialize_actor_spawns_emits_failure_when_pool_exhausted() {
    let mut world = World::new();
    // Make every slot from index 60 upward active.
    for slot in 60..MAX_ACTORS {
        world.actors[slot].active = true;
    }
    world.pending_actor_spawns.push(vec![0xEE]);
    let allocated = world.materialize_actor_spawns(60);
    assert_eq!(allocated, 0);
    let evs = world.drain_field_events();
    assert!(evs.iter().any(|e| matches!(
        e,
        FieldEvent::ActorSpawnFailed { record } if record == &[0xEE]
    )));
}

/// End-to-end: a field-VM `0x4C 0x80` opcode followed by
/// `materialize_actor_spawns` should land both events
/// (`ActorAllocate` from the opcode, `ActorSpawned` from the
/// materializer) and leave the actor slot populated.
#[test]
fn field_op_4c_n8_sub0_then_materialize_flow_end_to_end() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    // One record `[0x40, 0x41]` terminated by `0x00`.
    let bytecode = vec![0x4C, 0x80, 0x01, 0x40, 0x41, 0x00];
    world.load_field_script(bytecode);
    let _ = world.tick();
    let allocated = world.materialize_actor_spawns(16);
    assert_eq!(allocated, 1);
    assert!(world.actors[16].active);
    assert_eq!(
        world.actors[16].spawn_record.as_deref(),
        Some(&[0x40, 0x41][..])
    );
    let evs = world.drain_field_events();
    // Both the ActorAllocate (from the opcode) and ActorSpawned (from
    // the materializer) should appear in emission order.
    let kinds: Vec<&'static str> = evs
        .iter()
        .filter_map(|e| match e {
            FieldEvent::ActorAllocate { .. } => Some("alloc"),
            FieldEvent::ActorSpawned { .. } => Some("spawned"),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, vec!["alloc", "spawned"]);
}

/// Op `0x4C 0xD8` is the synchronous-spawn sibling of the halt-acquire
/// `0x4C 0x80` path. The dispatcher decodes
/// `[0x4C, 0xD8, vdf_idx, tmd_lo, tmd_hi, kind_lo, kind_hi, var_lo, var_hi]`
/// into `(vdf_idx, [tmd_idx, kind, variant])` and calls the
/// FieldHostImpl override directly - no queue. The actor slot must
/// come out active with `kind` / `variant` mirrored from the operand,
/// and a single `ActorSpawned` event must surface in the queue.
#[test]
fn field_op_4c_d8_spawns_actor_synchronously_with_kind_variant() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    // `[0x4C, 0xD8, vdf_idx=0x07, tmd=0x0102, kind=0xABCD, variant=0xBEEF, 0x00]`.
    // Trailing 0x00 is a HALT so the VM doesn't run off the end.
    let bytecode = vec![0x4C, 0xD8, 0x07, 0x02, 0x01, 0xCD, 0xAB, 0xEF, 0xBE, 0x00];
    world.load_field_script(bytecode);
    let _ = world.tick();

    let slot = FIELD_SPAWN_START_SLOT as usize;
    assert!(
        world.actors[slot].active,
        "0x4C 0xD8 should have spawned synchronously into slot {slot}",
    );
    assert_eq!(world.actors[slot].kind, 0xABCD);
    assert_eq!(world.actors[slot].variant, 0xBEEF);
    // 0x4C 0xD8 doesn't carry packet bytes in the bytecode - the
    // record lives in the VDF buffer at runtime - so spawn_record
    // stays `None` until the VDF / global TMD lift lands.
    assert!(world.actors[slot].spawn_record.is_none());

    let evs = world.drain_field_events();
    let spawned: Vec<_> = evs
        .iter()
        .filter_map(|e| match e {
            FieldEvent::ActorSpawned {
                slot: s,
                kind,
                variant,
                record,
            } => Some((*s, *kind, *variant, record.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        spawned,
        vec![(FIELD_SPAWN_START_SLOT, 0xABCDu16, 0xBEEFu16, Vec::new())]
    );
    // No ActorAllocate event - that one is exclusively the
    // queue-based 0x4C 0x80 path.
    assert!(
        !evs.iter()
            .any(|e| matches!(e, FieldEvent::ActorAllocate { .. })),
        "0x4C 0xD8 must not emit ActorAllocate; got {evs:?}"
    );
    // And nothing was queued on the pending_actor_spawns side - the
    // synchronous path doesn't go through the materializer.
    assert!(world.pending_actor_spawns.is_empty());
}

/// `0x4C 0xD8` with a populated VDF buffer should copy the indexed
/// body bytes onto the spawned actor's `spawn_record` (mirror of
/// retail `actor[+0x4C] = VDF_body_ptr`) and surface them in the
/// `ActorSpawned` event payload.
#[test]
fn field_op_4c_d8_with_vdf_buffer_populates_spawn_record() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    // VDF buffer with two records:
    //   header:  count = 2
    //   table:   offsets[0] = 12, offsets[1] = 16
    //   body 0:  [0xDE, 0xAD, 0xBE, 0xEF] @ off 12 (4 bytes -> 16)
    //   body 1:  [0xCA, 0xFE, 0xBA, 0xBE, 0x42] @ off 16 (to EOB)
    let mut vdf = Vec::new();
    vdf.extend_from_slice(&2u32.to_le_bytes()); // count
    vdf.extend_from_slice(&12u32.to_le_bytes()); // offsets[0]
    vdf.extend_from_slice(&16u32.to_le_bytes()); // offsets[1]
    vdf.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
    vdf.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE, 0x42]);
    world.set_vdf_buffer(Some(vdf));

    // Sanity-check the lookup helper.
    assert_eq!(
        world.vdf_record_bytes(0),
        Some(&[0xDE, 0xAD, 0xBE, 0xEF][..])
    );
    assert_eq!(
        world.vdf_record_bytes(1),
        Some(&[0xCA, 0xFE, 0xBA, 0xBE, 0x42][..])
    );
    assert_eq!(world.vdf_record_bytes(2), None); // idx >= count

    // `[0x4C, 0xD8, vdf_idx=0x01, tmd=0x0102, kind=0x1111, variant=0x2222, 0x00]`.
    let bytecode = vec![0x4C, 0xD8, 0x01, 0x02, 0x01, 0x11, 0x11, 0x22, 0x22, 0x00];
    world.load_field_script(bytecode);
    let _ = world.tick();

    let slot = FIELD_SPAWN_START_SLOT as usize;
    assert!(world.actors[slot].active);
    assert_eq!(world.actors[slot].kind, 0x1111);
    assert_eq!(world.actors[slot].variant, 0x2222);
    assert_eq!(
        world.actors[slot].spawn_record.as_deref(),
        Some(&[0xCA, 0xFE, 0xBA, 0xBE, 0x42][..]),
        "spawn_record should mirror VDF body 1"
    );

    let evs = world.drain_field_events();
    let spawned: Vec<_> = evs
        .iter()
        .filter_map(|e| match e {
            FieldEvent::ActorSpawned { record, .. } => Some(record.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(spawned, vec![vec![0xCA, 0xFE, 0xBA, 0xBE, 0x42]]);
}

/// `0x4C 0xD8` with a populated scene bank should write a matching
/// `Arc<GlobalTmd>` onto the spawned actor's `tmd_ref` (retail
/// `actor[+0x48] = DAT_8007C018[operand + *(u16*)0x8007B6F8]` - the operand
/// is a scene-bank index). Indices the bank hasn't seen leave `tmd_ref` at
/// `None` rather than aborting the spawn.
#[test]
fn field_op_4c_d8_with_global_tmd_pool_populates_tmd_ref() {
    let mut world = World::new();
    world.mode = SceneMode::Field;

    // Install a stub TMD at scene-bank index 5. The Tmd doesn't need to
    // represent realistic mesh data - the host hook only does an
    // Arc::clone and stores the result.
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
        raw: vec![
            0x02, 0x00, 0x00, 0x80, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ],
    });
    let stub_ptr = std::sync::Arc::as_ptr(&stub);
    let mut bank = vec![None; 5];
    bank.push(Some(stub.clone()));
    world.install_field_scene_bank(bank);
    // The raw pool slot the operand used to be read as must not answer: in
    // the field that table holds the battle effect-model library.
    world.set_global_tmd(9, stub.clone());

    // `[0x4C, 0xD8, vdf_idx=0x00, tmd=0x0005, kind=0x1111, variant=0x2222, 0x00]`.
    let bytecode = vec![0x4C, 0xD8, 0x00, 0x05, 0x00, 0x11, 0x11, 0x22, 0x22, 0x00];
    world.load_field_script(bytecode);
    let _ = world.tick();

    let slot = FIELD_SPAWN_START_SLOT as usize;
    assert!(world.actors[slot].active);
    let tmd_ref = world.actors[slot]
        .tmd_ref
        .as_ref()
        .expect("tmd_ref should mirror scene-bank index 5");
    assert_eq!(
        std::sync::Arc::as_ptr(tmd_ref),
        stub_ptr,
        "tmd_ref should reference the installed pool entry by Arc identity",
    );

    // A second spawn with an unpopulated index leaves tmd_ref at None.
    let bytecode2 = vec![0x4C, 0xD8, 0x00, 0x09, 0x00, 0x33, 0x33, 0x44, 0x44, 0x00];
    world.load_field_script(bytecode2);
    let _ = world.tick();
    let slot2 = slot + 1;
    assert!(world.actors[slot2].active);
    assert!(
        world.actors[slot2].tmd_ref.is_none(),
        "empty pool slot should not populate tmd_ref",
    );
}

/// Op `0x4C 0x82 <slot>` is retail's inn / rest heal: it copies each max
/// into its current for the slot named by the *literal* operand.
///
/// Provenance: the outer-nibble-8 sub-2 arm of the field-VM dispatcher
/// writes `+0x106 = +0x104` and `+0x10A = +0x108` inside the 0x414-stride
/// character record - HP and MP current from max.
#[test]
fn field_op_4c_82_restores_the_named_slot_to_full() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.party.roster = legaia_save::Party::zeroed(3);

    // Damage two members so a real restore is observable, and leave a third
    // untouched so the literal-operand addressing is non-vacuous.
    for slot in 0..3usize {
        let Some(m) = world.party.roster.members.get_mut(slot) else {
            continue;
        };
        let mut hms = m.hp_mp_sp();
        hms.hp_max = 100;
        hms.mp_max = 40;
        hms.hp_cur = 7;
        hms.mp_cur = 3;
        (hms.sp_cur, hms.sp_max) = (12, 100);
        m.set_hp_mp_sp(hms);
        m.raw[0x12E..0x130].copy_from_slice(&[0x01, 0x10]);
    }

    // Heal slots 0 and 1 only - exactly what a two-member inn tail emits.
    world.load_field_script(vec![0x4C, 0x82, 0x00, 0x4C, 0x82, 0x01]);
    // The field VM retires one op per tick, so run the script to completion.
    for _ in 0..4 {
        let _ = world.tick();
    }

    for slot in 0..2usize {
        let hms = world.party.roster.members[slot].hp_mp_sp();
        assert_eq!(hms.hp_cur, hms.hp_max, "slot {slot} HP restored to full");
        assert_eq!(hms.mp_cur, hms.mp_max, "slot {slot} MP restored to full");
        // Two halfword stores and nothing else (`0x801E209C`, `0x801E20A4`):
        // the AP gauge and the ailment word stay as they are.
        assert_eq!(hms.sp_cur, 12, "slot {slot} AP");
        let word = &world.party.roster.members[slot].raw[0x12E..0x130];
        assert_eq!(word, [0x01, 0x10], "slot {slot} ailments");
    }
    let untouched = world.party.roster.members[2].hp_mp_sp();
    assert_eq!(
        (untouched.hp_cur, untouched.mp_cur),
        (7, 3),
        "slot 2 was not named by the script, so it must not be healed"
    );
}

/// An operand past the end of the roster is a no-op rather than a panic:
/// retail would write into a record it never populated.
#[test]
fn field_op_4c_82_ignores_a_slot_past_the_roster() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.party.roster = legaia_save::Party::zeroed(2);
    let n = world.party.roster.members.len() as u8;
    world.load_field_script(vec![0x4C, 0x82, n.saturating_add(4)]);
    let _ = world.tick();
}

/// The retail inn stay end to end, as the scene script actually composes
/// it: an op-0x4E gold gate, the op-0x3A debit of the scripted charge,
/// then one `4C 82 <slot>` per party member. There is no inn opcode - this
/// sequence *is* the inn, which is why the price lives in the script and
/// not in a table.
#[test]
fn field_inn_stay_gate_debits_gold_then_restores_the_party() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.party.roster = legaia_save::Party::zeroed(2);
    world.party.money = 1000;
    for slot in 0..2usize {
        let Some(m) = world.party.roster.members.get_mut(slot) else {
            continue;
        };
        let mut hms = m.hp_mp_sp();
        hms.hp_max = 250;
        hms.mp_max = 60;
        hms.hp_cur = 12;
        hms.mp_cur = 0;
        m.set_hp_mp_sp(hms);
    }

    // 0x3A with the 24-bit two's-complement of 240 (0xFFFF10) = -240 G,
    // the `retock` nightly rate, then the per-slot restores.
    let bytecode = vec![
        0x3A, 0x10, 0xFF, 0xFF, // ADD_MONEY -240
        0x4C, 0x82, 0x00, // restore slot 0
        0x4C, 0x82, 0x01, // restore slot 1
    ];
    world.load_field_script(bytecode);
    for _ in 0..6 {
        let _ = world.tick();
    }

    assert_eq!(
        world.party.money, 760,
        "the scripted 240 G charge is debited"
    );
    for slot in 0..2usize {
        let hms = world.party.roster.members[slot].hp_mp_sp();
        assert_eq!(hms.hp_cur, 250, "slot {slot} leaves the inn at full HP");
        assert_eq!(hms.mp_cur, 60, "slot {slot} leaves the inn at full MP");
    }
}

/// Op 0x3C writes the one list battle setup reads: a member who joins
/// mid-scene fights in the next battle. Mt. Rikuroa's Caruban stager
/// (`rikuroa` P1[3]) runs `3C 01` (Noa, "Let me help you!") a few ops
/// before `3E FF 11`; the join has to reach the battle composition, sorted
/// by character id, with the leader kept.
#[test]
fn field_op_3c_party_add_reaches_battle_composition() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.set_active_party(vec![0]);
    world.party.party_actor_slots = vec![Some(0)];
    world.party.party_leader_slot = Some(0);
    world.load_field_script(vec![0x3C, 0x01]);
    let _ = world.tick();
    assert_eq!(world.party.party_actor_slots, vec![Some(0), Some(1)]);
    assert_eq!(world.party.party_count, 2);
    assert_eq!(world.party.active_party, vec![0, 1]);
    assert_eq!(world.party.party_leader_slot, Some(0));
}

/// The same join normalizes the bag once the list reads Vahn and Noa
/// (`0x801E05B0..0x801E05D0`, `FUN_800423E0`): Noa's Healing Leaves, held in
/// her upper half since her solo stretch, fold into Vahn's stack and her other
/// items close up behind his. Without it the Caruban fight listed two Healing
/// Leaf stacks, and emptying Vahn's moved the row (issue #590).
#[test]
fn field_op_3c_vahn_and_noa_join_normalizes_the_bag() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.set_active_party(vec![0]);
    world.party.party_actor_slots = vec![Some(0)];
    world.party.party_leader_slot = Some(0);
    let mut slots = vec![(0u8, 0u8); 256];
    slots[0] = (0x77, 2); // Vahn's Healing Leaf
    slots[1] = (0x78, 1);
    slots[128] = (0x77, 1); // Noa's Healing Leaf
    slots[129] = (0x7A, 1);
    world.party.inventory = legaia_engine_menus::item_bag::ItemBag::from_slots(&slots);
    world.load_field_script(vec![0x3C, 0x01]);
    let _ = world.tick();
    assert_eq!(world.party.active_party, vec![0, 1]);
    let held: Vec<(u8, u8)> = world
        .party
        .inventory
        .iter()
        .map(|(&id, &n)| (id, n))
        .collect();
    assert_eq!(held, vec![(0x77, 3), (0x78, 1), (0x7A, 1)]);
    assert_eq!(
        world.party.inventory.slot(2),
        (0x7A, 1),
        "Noa's item closes up"
    );

    // Any other pair joins without touching the bag.
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.install_present_party_list(vec![0]);
    world.party.inventory = legaia_engine_menus::item_bag::ItemBag::from_slots(&slots);
    world.load_field_script(vec![0x3C, 0x02]);
    let _ = world.tick();
    assert_eq!(world.party.active_party, vec![0, 2]);
    assert_eq!(world.party.inventory.slot(128), (0x77, 1));
}

/// Retail keeps the list sorted (op 0x3C bubbles the new id down), and a
/// New Game world - whose field list was never installed - joins onto the
/// identity composition rather than onto an empty list.
#[test]
fn field_op_3c_party_add_sorts_onto_the_identity_party() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.party.party_count = 1;
    world.party.party_leader_slot = Some(0);
    world.load_field_script(vec![0x3C, 0x02]);
    let _ = world.tick();
    assert_eq!(world.party.party_actor_slots, vec![Some(0), Some(2)]);
    assert_eq!(world.party.party_count, 2);

    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.install_present_party_list(vec![2]);
    world.load_field_script(vec![0x3C, 0x00]);
    let _ = world.tick();
    assert_eq!(world.party.active_party, vec![0, 2]);
}

/// Op 0x3D shrinks the battle composition with the field list.
#[test]
fn field_op_3d_party_remove_reaches_battle_composition() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.install_present_party_list(vec![0, 1, 2]);
    world.party.party_leader_slot = Some(0);
    world.load_field_script(vec![0x3D, 0x01]);
    let _ = world.tick();
    assert_eq!(world.party.party_actor_slots, vec![Some(0), Some(2)]);
    assert_eq!(world.party.party_count, 2);
    assert_eq!(world.party.active_party, vec![0, 2]);
    assert_eq!(world.party.party_leader_slot, Some(0));
}

/// Emptying the list and adding one member back fights with that member
/// alone. Nivora's solo Delilas duels (`nilboa` P2[22], P2[23]) open with
/// `3D 00` / `3D 01` / `3D 02` and then `3C <id>`; retail's count is 0
/// after the removes, so the add leaves a party of one. An empty field list
/// must not fall back to the previous battle composition here, or Gala's
/// duel party rides along into Noa's.
#[test]
fn field_op_3d_emptied_list_then_3c_fights_alone() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.install_present_party_list(vec![2]);
    world.party.party_leader_slot = Some(2);
    world.load_field_script(vec![0x3D, 0x00, 0x3D, 0x01, 0x3D, 0x02, 0x3C, 0x01]);
    for _ in 0..4 {
        let _ = world.tick();
    }
    assert_eq!(world.party.party_actor_slots, vec![Some(1)]);
    assert_eq!(world.party.party_count, 1);
    assert_eq!(world.party.active_party, vec![1]);
    assert_eq!(world.party.party_leader_slot, Some(1));
}

/// Count the sub-op 2 pauses `World::tick` queues over `ticks` frames.
fn release_pauses(world: &mut World, ticks: usize) -> usize {
    let mut pauses = 0;
    for _ in 0..ticks {
        world.tick();
        pauses += world
            .drain_field_events()
            .into_iter()
            .filter(|e| matches!(e, FieldEvent::Bgm { sub_op: 2, .. }))
            .count();
    }
    pauses
}

/// A cutscene's `35 <id> 09 · 35 <n> 05 · 35 00 0A` (korb3's Gaza record,
/// nilboa's duel records, town0d's Songi beat): the timed release armed
/// inside the swap window releases the **outgoing** track, which retail's
/// poller still holds in the slot - and which the port's router holds there
/// too, the incoming one waiting for the commit. So the expiry pauses the
/// slot's occupant inside the window as well as after it.
#[test]
fn a_timed_release_inside_a_pending_swap_releases_the_outgoing_track() {
    use legaia_engine_vm::field::FieldAudioHost;

    let mut world = World::new();
    {
        let mut host = crate::world::vm_hosts::FieldHostImpl { world: &mut world };
        host.bgm(2028, 9);
        host.bgm(4, 5);
    }
    assert!(world.audio.start_pending_commit);
    world.drain_field_events();
    assert_eq!(
        release_pauses(&mut world, 40),
        1,
        "the expiry releases the outgoing track the slot still holds"
    );
    {
        let mut host = crate::world::vm_hosts::FieldHostImpl { world: &mut world };
        host.bgm(0, 0xA);
    }
    assert!(!world.audio.start_pending_commit);

    // Contrast: once committed (jouine's `9 · 0xA · 5`), the release stops
    // the slot's occupant - the new track - as retail's does.
    {
        let mut host = crate::world::vm_hosts::FieldHostImpl { world: &mut world };
        host.bgm(4, 5);
    }
    world.drain_field_events();
    assert_eq!(release_pauses(&mut world, 40), 1);
}

/// The commit and the stop disarm a timed release (`FUN_800266E0`'s
/// `sw zero,0x808(gp)` at `0x800266F4`), and so does the swap's re-attach
/// (`FUN_80026478`, `0x800264A0`): a `9 · 5 (60) · 0xA` committed before the
/// deadline never stops the track the commit brings in. A field init's close
/// disarms one armed before a door; behind sub-op 6 it counts on.
#[test]
fn the_commit_stop_and_field_close_disarm_a_timed_release() {
    use legaia_engine_vm::field::FieldAudioHost;

    let mut world = World::new();
    {
        let mut host = crate::world::vm_hosts::FieldHostImpl { world: &mut world };
        host.bgm(2028, 9);
        host.bgm(60, 5);
    }
    world.drain_field_events();
    assert_eq!(release_pauses(&mut world, 10), 0);
    {
        let mut host = crate::world::vm_hosts::FieldHostImpl { world: &mut world };
        host.bgm(0, 0xA);
    }
    world.drain_field_events();
    assert_eq!(release_pauses(&mut world, 200), 0, "the commit disarmed it");

    let mut world = World::new();
    world.arm_sound_release(60);
    world.release_field_init_voices();
    world.drain_field_events();
    assert_eq!(
        release_pauses(&mut world, 200),
        0,
        "the init's close disarmed it"
    );

    let mut world = World::new();
    world.arm_sound_release(60);
    world.raise_keep_audio_across_field_init();
    world.release_field_init_voices();
    world.drain_field_events();
    assert_eq!(release_pauses(&mut world, 200), 1, "a kept door carries it");
}

/// Sound-flags pause bit 1: sub-ops 2 and 3 raise it; a plain start, the
/// re-attach (4) and the commit (0xA) end it; a held start (9) and a
/// sound-set word leave it alone.
#[test]
fn the_script_pause_bit_follows_the_bgm_sub_ops() {
    use legaia_engine_vm::field::FieldAudioHost;

    fn step(world: &mut World, id: u16, sub: u8) -> bool {
        let mut host = crate::world::vm_hosts::FieldHostImpl { world: &mut *world };
        host.bgm(id, sub);
        world.audio.bgm_script_paused()
    }
    let mut world = World::new();
    assert!(!world.audio.bgm_script_paused());
    for sub in [2u8, 3] {
        assert!(!step(&mut world, 2016, 1), "a start ends the pause");
        assert!(step(&mut world, 0, sub), "sub-op {sub} raises it");
    }
    assert!(step(&mut world, 0x1FF, 7), "a sound-set word leaves it");
    assert!(!step(&mut world, 0, 4), "the re-attach ends it");
    step(&mut world, 0, 2);
    assert!(!step(&mut world, 0, 0xA), "the commit ends it");
    step(&mut world, 0, 3);
    // `0x801E024C..0x801E0260` ORs bit 0 in and clears nothing: a recorded
    // `town01` select over a paused slot reads the word `2` then `3`.
    assert!(step(&mut world, 2017, 9), "a held start leaves it up");
    assert!(!step(&mut world, 0, 0xA), "and its commit ends it");
}

/// The system script runs one slice per **game frame**, not per vsync: a
/// `0x21`-paced loop that adds one to a counter slot each pass counts the
/// install's pass plus one pass every `frame_step` vsyncs. A PCSX-Redux
/// count finds every `FUN_801DE840` entry on a vsync the actor-list walk
/// ran on (`autorun_field_script_cadence.lua`).
#[test]
fn the_system_script_steps_once_per_game_frame() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.clock.frame_step = 2;
    // pc 0: `4C CB 00 01 00` (slot 0 += 1); pc 5: `21`; pc 6: `26` back to 0.
    world.load_field_script(vec![0x4C, 0xCB, 0x00, 0x01, 0x00, 0x21, 0x26, 0xF9, 0xFF]);
    let mut fired = 0;
    for _ in 0..20 {
        let _ = world.tick();
        fired += usize::from(world.clock.game_tick_fired);
    }
    assert_eq!(fired, 10, "a game frame every second vsync");
    assert_eq!(
        world.field_vm.slot_table[0],
        1 + 10,
        "the install's pass, then one pass a game frame"
    );
}

/// The system SM opens a new pass while the player's engaged bit is down
/// (`FUN_801DA51C`, `0x801DA794`), and a walk-on record raises the bit only
/// once its first frame runs (`FUN_80039B7C`, `0x80039DB8`), behind the
/// system node in the frame's walk: the system pass of the record's first
/// frame runs ahead of the record, and from the next frame on the record
/// holds it. Only the tile dispatch's spawn sits there; a fresh record
/// installed any other way keeps the plain order.
#[test]
fn a_walk_on_record_holds_the_system_pass_from_its_second_frame() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    // `50 10` raises flag `0x010`, `0x21` closes the pass.
    world.load_field_script(vec![0x50, 0x10, 0x21]);
    world.field_vm.system_install_pass = false;
    world.field_vm.system_pass_open = false;
    world.cutscene.timeline =
        Some(legaia_engine_field::cutscene_timeline::CutsceneTimeline::new(vec![0x21], 0));
    assert!(
        !world.step_install_slice_ahead_of_records(),
        "a record the tile dispatch did not spawn takes no pass ahead"
    );
    assert!(!world.system_flag_test(0x010));
    world
        .cutscene
        .timeline
        .as_mut()
        .unwrap()
        .tile_dispatch_spawn = true;
    assert!(
        world.step_install_slice_ahead_of_records(),
        "the frame's system slice is spent ahead of the fresh record"
    );
    assert!(
        world.system_flag_test(0x010),
        "the pass opened under the fresh record"
    );
    // The record has run its first slice: the next frame reads its raise.
    world.cutscene.timeline.as_mut().unwrap().stepped = true;
    world.system_flag_clear(0x010);
    world.field_pc = 0;
    world.field_vm.system_pass_open = false;
    assert!(!world.step_install_slice_ahead_of_records());
    world.step_field_frame_slice();
    assert!(
        !world.system_flag_test(0x010),
        "the record now holds the pass"
    );
}

/// The system node stands ahead of the records in the walk, so the pass a
/// closing record frees opens on the next frame: `town0b` `P2[19]` parks on
/// its `21` and the scene script's zone snap lands a game frame later.
#[test]
fn a_record_that_closes_frees_the_system_pass_on_the_next_frame() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.clock.display_frame_step = 1;
    world.load_field_script(vec![0x50, 0x10, 0x21]);
    world.field_vm.system_install_pass = false;
    world.field_vm.system_pass_open = false;
    let mut tl = legaia_engine_field::cutscene_timeline::CutsceneTimeline::new(vec![0x21], 0);
    tl.stepped = true;
    world.cutscene.timeline = Some(tl);
    world.step_spawned_record_contexts();
    assert!(!world.cutscene_timeline_active(), "the record closed");
    world.step_field_frame_slice();
    assert!(
        !world.system_flag_test(0x010),
        "the system node read the bit before the record cleared it"
    );
    world.step_spawned_record_contexts();
    world.step_field_frame_slice();
    assert!(world.system_flag_test(0x010), "the next frame's pass opens");
}

/// A record an arrival tile spawns holds the player engaged while the
/// balloon's handler runs, even when its first slice is its last, so an
/// unlinked place plate ends there (`stone` P2[0], a bare `21`).
#[test]
fn a_one_slice_arrival_record_ends_the_place_plate() {
    use legaia_engine_dialog::text_balloon::TextBalloon;
    let plate = |held: bool| {
        let mut w = World::new();
        w.mode = SceneMode::Field;
        let mut b = TextBalloon::spawn(b"Shadow Gate");
        b.parent_link = false;
        w.cutscene.text_balloon = Some(b);
        w.field_vm.spawn_held_player = held;
        let mut seen = 0;
        for _ in 0..60 {
            let _ = w.tick();
            seen += usize::from(w.text_balloon_drawing().is_some());
        }
        assert!(!w.field_vm.spawn_held_player, "read once");
        seen
    };
    assert_eq!(plate(true), 0);
    assert!(plate(false) > 0);
}

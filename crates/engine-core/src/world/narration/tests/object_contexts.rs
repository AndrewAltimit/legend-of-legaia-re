//! One script context per bound `.MAP` object (`FUN_8003A55C`), several on
//! one record included: what a cross-context op reaches and what each
//! object's draw reads.

use crate::world::World;
use legaia_engine_field::field_channels::object_instance_key;
use legaia_engine_field::man_field_scripts::ObjectScriptBind;
use legaia_scene_formats::man_section::{ManFile, ManHeader, SectionRef};

/// A MAN of one partition-0 record (`[n = 0][anim]`, then an idle loop).
fn one_record_man() -> (ManFile, Vec<u8>) {
    let data_region_offset = 0x40usize;
    let mut man = vec![0u8; data_region_offset];
    man.extend_from_slice(&[0x00, 0x00, 0x21, 0x26, 0xFE, 0xFF]);
    let man_file = ManFile {
        header: ManHeader {
            status_flags: 0,
            low_flag: false,
            depth_lut: [0; 16],
            partition_counts: [1, 0, 0],
            u24_at_28: 0,
        },
        partitions: [vec![0u32], vec![], vec![]],
        data_region_offset,
        sections: std::array::from_fn(|_| SectionRef {
            offset: man.len(),
            length: 0,
        }),
    };
    (man_file, man)
}

fn bind(record: usize, tile: (u8, u8)) -> ObjectScriptBind {
    ObjectScriptBind {
        tile,
        key_tile: tile,
        ..ObjectScriptBind::at(
            record,
            (
                i16::from(tile.0) * 128 + 0x40,
                i16::from(tile.1) * 128 + 0x40,
            ),
        )
    }
}

/// Three objects on record 0 are three contexts with one script id. A
/// `B1 00 03` reaches the first still linked: `rikuroa`'s summit beat
/// retires six of record 0's props, one per `B1 00 03`, eight frames apart.
/// Each object's draw reads its own actor.
#[test]
fn objects_sharing_a_record_are_separate_contexts() {
    let (man_file, man) = one_record_man();
    let mut w = World::default();
    w.seed_field_channels(&man_file, &man);
    let tiles = [(10u8, 10u8), (12, 10), (14, 10)];
    let binds: Vec<_> = tiles.iter().map(|&t| bind(0, t)).collect();
    w.seed_object_channels(&man_file, &man, &binds);
    let keys: Vec<(usize, u16)> = w
        .field_vm
        .channels
        .iter()
        .filter(|c| c.object_bind)
        .map(|c| (c.placement_index, c.ctx.script_id))
        .collect();
    assert_eq!(
        keys,
        [
            (0, 0),
            (object_instance_key(tiles[1]), 0),
            (object_instance_key(tiles[2]), 0)
        ],
        "the first object keeps the record key, the rest their own"
    );
    assert!(w.hidden_object_records().is_empty());

    // The first `B1 00 03`: only the first object leaves.
    w.field_vm.pending_retire_ids.push(0);
    w.sweep_field_channel_lifetimes();
    let hidden = w.hidden_object_records();
    assert!(hidden.contains(&object_instance_key(tiles[0])));
    assert!(!hidden.contains(&object_instance_key(tiles[1])));
    assert!(!hidden.contains(&object_instance_key(tiles[2])));
    // The second reaches the next object, the actor the walk now finds first.
    w.field_vm.pending_retire_ids.push(0);
    w.sweep_field_channel_lifetimes();
    let hidden = w.hidden_object_records();
    assert!(hidden.contains(&object_instance_key(tiles[1])));
    assert!(!hidden.contains(&object_instance_key(tiles[2])));

    // A move on the last object displaces its draw alone.
    let last = w
        .field_vm
        .channels
        .iter_mut()
        .find(|c| c.object_bind)
        .expect("the third object is still linked");
    last.ctx.world_x = last.ctx.world_x.wrapping_add(128);
    let moves = w.object_draw_displacements();
    assert_eq!(
        moves.get(&object_instance_key(tiles[2])),
        Some(&[128, 0, 0])
    );
    assert_eq!(moves.len(), 1);
}

/// A record index past the MAN's record count still spawns a context: the
/// sweep runs the SCUS default record (zeros, nothing to run) under that id.
#[test]
fn an_out_of_range_record_binds_an_inert_context() {
    let (man_file, man) = one_record_man();
    let mut w = World::default();
    w.seed_field_channels(&man_file, &man);
    w.seed_object_channels(&man_file, &man, &[bind(0, (3, 3)), bind(9, (5, 3))]);
    let c = w
        .field_vm
        .channels
        .iter()
        .find(|c| c.object_bind && c.ctx.script_id == 9)
        .expect("record 9 answers its id");
    assert!(c.done, "the default record runs nothing");
    assert_eq!(
        legaia_engine_field::field_channels::resolve_target(&w.field_vm.channels, 9),
        w.field_vm
            .channels
            .iter()
            .position(|c| c.ctx.script_id == 9)
    );
}

/// A floor follower (`+0x10 & 0x20000`, `FUN_8003BC08`'s snap arm) is baked on
/// the floor under the ladder the scene spawned its objects against, and a
/// ladder a script installs later reaches the draw as this frame's
/// displacement - whenever the host built its placed layer. `rikuroa`'s
/// summit arm (`4C 9E`, rung 8 to `-920`) is the case: a cliff baked on the
/// live floor at scene setup stood `664` units under the player.
#[test]
fn a_floor_follower_rides_a_ladder_installed_after_spawn() {
    let (man_file, man) = one_record_man();
    let mut w = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    w.seed_field_channels(&man_file, &man);
    let tile = (10u8, 10u8);
    w.seed_object_channels(&man_file, &man, &[bind(0, tile)]);
    let c = w
        .field_vm
        .channels
        .iter_mut()
        .find(|c| c.object_bind)
        .expect("the object's context");
    c.ctx.flags |= 0x0002_0000;
    // Every tile on tier 8; the spawn ladder is the header's linear ramp.
    w.terrain.collision_grid = vec![8u8; 0x4000];
    w.terrain.object_cells = vec![0u16; 0x4000];
    let linear: [i16; 16] = std::array::from_fn(|i| -(i as i16) * 32);
    w.terrain.placed_spawn_lut = linear;
    w.terrain.floor_height_lut = linear;
    let follow = w.object_floor_follow_records();
    assert!(follow.contains(&0));
    let (x, z) = (
        i32::from(tile.0) * 128 + 0x40,
        i32::from(tile.1) * 128 + 0x40,
    );
    assert_eq!(w.object_floor_follow_y(&follow, 0, x, z), Some(-256));
    assert!(w.object_draw_displacements().is_empty());

    // The script installs the summit ladder: the bake stays, the draw rises.
    w.terrain.floor_height_lut[8] = -920;
    assert_eq!(w.object_floor_follow_y(&follow, 0, x, z), Some(-256));
    assert_eq!(w.object_draw_displacements().get(&0), Some(&[0, -664, 0]));
}

/// A placement's re-run slice that opens a door with `B1 <door> 00` works on
/// the door actor's one `+0x10` word (`0x801DED9C` on `s5`): the collision
/// layer reads it off the prop, so the write has to reach the prop as it
/// does from a spawned record or the system script. Landed on the object's
/// channel alone, the door kept blocking.
#[test]
fn a_placement_prologue_cflag_write_reaches_the_objects_prop() {
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_scene::field_env::{PropAnim, PropAnimState, PropProgram};
    use legaia_engine_vm::field::FieldCtx;

    let mut w = World::new();
    let anchor = (37u8, 24u8);
    w.props.bank.props.insert(
        anchor,
        PropAnimState {
            anim: PropAnim::spawned(1, 4, false, 0),
            program: PropProgram::default(),
            world: (4864, 3208),
            collider: (4832, 3168),
            record: 0,
            record_body: std::sync::Arc::new(vec![0x00, 0x00, 0x21]),
            parked_pc: 2,
            cflags: 0,
        },
    );
    w.install_object_binds(&[ObjectScriptBind {
        key_tile: anchor,
        ..ObjectScriptBind::at(0, (4864, 3208))
    }]);
    // Placement 3's record: the load marker, `B1 00 00`, the slice's end.
    let man = vec![0x24, 0xB1, 0x00, 0x00, 0x21];
    w.field_vm.channels_man = Some(std::sync::Arc::new(man));
    w.field_vm.channels = vec![
        FieldChannel {
            placement_index: 3,
            ctx: FieldCtx {
                script_id: 3,
                field_72: 0x1000,
                ..FieldCtx::default()
            },
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind: false,
        },
        FieldChannel {
            placement_index: 0,
            ctx: FieldCtx {
                script_id: 0,
                world_x: 4864,
                world_z: 3208,
                field_72: 0x1000,
                ..FieldCtx::default()
            },
            record_offset: 0,
            pc: 0,
            done: true,
            object_bind: true,
        },
    ];
    w.step_field_channel_prologues(Some(3));
    assert_eq!(
        w.field_vm.channels[1].ctx.flags & 1,
        1,
        "the channel's copy"
    );
    assert_eq!(
        w.props.bank.props[&anchor].cflags & 1,
        1,
        "the prop the collision layer reads"
    );
}

/// A placement slice's `CD <id> ..` box test on another placement reads that
/// actor where it stands (`FUN_8003C83C` into `s5`, the `0x4D` arm on `s5`'s
/// `+0x14` / `+0x18`), not where its context was last seated; and the seat
/// it read is no move for the slice's write-through to carry.
/// REF: FUN_801DE840 (case 0x4D), FUN_8003C83C
#[test]
fn a_placement_slice_box_test_reads_where_the_other_placement_walked_to() {
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;

    let mut w = World::new();
    // Placement 3's record: the load marker, `CD 05` box (16..18, 16..18),
    // inside: `50 10` (set system flag 0x010); outside skips it.
    let man = vec![
        0x24, 0xCD, 0x05, 0x10, 0x10, 0x12, 0x12, 0x04, 0x00, 0x50, 0x10, 0x21,
    ];
    w.field_vm.channels_man = Some(std::sync::Arc::new(man));
    let chan = |slot: usize, x: u16, done: bool| FieldChannel {
        placement_index: slot,
        ctx: FieldCtx {
            script_id: slot as u16,
            world_x: x,
            world_z: x,
            field_72: 0x1000,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done,
        object_bind: false,
    };
    w.field_vm.channels = vec![chan(3, 0x40, false), chan(5, 0x40, true)];
    // Placement 5 has walked into the box since its context was seated.
    let live = (17 * 128 + 64, 17 * 128 + 64);
    w.npcs.positions.insert(5, live);
    w.step_field_channel_prologues(Some(3));
    assert!(w.system_flag_test(0x010), "the box test read the live seat");
    assert_eq!(w.npcs.positions.get(&5), Some(&live));
}

/// A bind prologue's op on another object lands on that object once the sweep
/// has spawned it; one naming an object still to come stops the prologue.
/// REF: FUN_8003A55C, FUN_801DE840 (`0x801DE8A8..0x801DE8DC`)
#[test]
fn an_object_prologue_op_runs_on_the_object_it_names() {
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;

    let object = |id: u16, record_offset: usize| FieldChannel {
        placement_index: usize::from(id),
        ctx: FieldCtx {
            script_id: id,
            field_72: 0x1000,
            ..FieldCtx::default()
        },
        record_offset,
        pc: 0,
        done: false,
        object_bind: true,
    };
    // Object 1 names object 3, still to come; object 2 names 1, then itself.
    let man = [
        0x25, 0xB1, 0x03, 0x1F, 0x31, 0x02, 0x21, // object 1
        0x25, 0xB1, 0x01, 0x1E, 0xB1, 0x02, 0x1D, 0x21, // object 2
        0x21, // object 3
    ];
    let mut channels = vec![object(1, 0), object(2, 7), object(3, 15)];
    World::new().pre_run_object_channel_prologues(&mut channels, &man);
    assert_eq!(
        [0, 1, 2].map(|i| channels[i].ctx.flags),
        [1 << 30, 1 << 29, 0]
    );
    assert_eq!(channels[0].pc, 1, "held on the op nobody answered");
}

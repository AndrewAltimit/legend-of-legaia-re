//! Unit tests for `man_field_scripts`, extracted verbatim.

use super::*;
use legaia_scene_formats::man_section::{ManFile, ManHeader};

/// Build a minimal one-partition-1-record MAN whose single record is a
/// field-VM script: `[N=0][4-byte header][0x37 yield with inline
/// count=1 id=0x4F][...]`. Exercises the record-walk + arm-site decode
/// without disc data.
fn synthetic_man_with_tetsu_arm() -> (ManFile, Vec<u8>) {
    // data_region_offset is arbitrary for the synthetic test; pick a
    // small value and lay the record body right after it.
    let data_region_offset = 0x40usize;
    let p1_0 = 0u32; // record 0 sits at the start of the data region.
    let script_start = data_region_offset + p1_0 as usize;

    // Record prefix: N=0 -> pc0 = 1 + 0 + 4 = 5.
    // Then a 0x37 yield whose inline window is [0x37][s0][s1][count=1][0x4F].
    let mut man = vec![0u8; script_start];
    man.push(0x00); // N = 0
    man.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]); // 4-byte header
    // pc0 = 5: the yield opcode + inline record.
    man.push(0x37); // +0 yield opcode
    man.push(0x11); // +1 reserved
    man.push(0x22); // +2 reserved
    man.push(0x01); // +3 count = 1
    man.push(0x4F); // +4 monster id = Tetsu
    man.push(0x00); // +5 padding so the window has 8 bytes
    man.push(0x00);
    man.push(0x00);

    let header = ManHeader {
        status_flags: 0,
        low_flag: false,
        depth_lut: [0; 16],
        partition_counts: [0, 1, 0],
        u24_at_28: 0,
    };
    let man_file = ManFile {
        header,
        partitions: [vec![], vec![p1_0], vec![]],
        data_region_offset,
        // Sections all point past the script so they don't bound it.
        sections: std::array::from_fn(|_| legaia_scene_formats::man_section::SectionRef {
            offset: man.len(),
            length: 0,
        }),
    };
    (man_file, man)
}

#[test]
fn walks_partition1_and_decodes_inline_tetsu_arm() {
    let (man_file, man) = synthetic_man_with_tetsu_arm();
    let records = walk_partition1_scripts(&man_file, &man);
    assert_eq!(records.len(), 1);
    let rec = &records[0];
    assert_eq!(rec.index, 0);
    assert_eq!(rec.pc0, 5);
    assert_eq!(rec.arm_sites.len(), 1, "one yield site");
    let site = &rec.arm_sites[0];
    assert_eq!(site.opcode, 0x37);
    assert!(!site.wide);
    let record = site.record.expect("inline window decodes");
    assert_eq!(record.count, 1);
    assert_eq!(record.monster_ids[0], 0x4F);
    assert!(site.matches_tetsu());
}

/// Build a MAN with two partition-1 records: record 0 (the scene
/// controller, skipped by `actor_placements`) and record 1 (a placed actor
/// whose `[N=0][model][actions][tx][tz]` header is followed by `script`).
fn man_with_placement_script(script: &[u8]) -> (ManFile, Vec<u8>) {
    man_with_entry_and_placement(&[0x21], script)
}

/// [`man_with_placement_script`] with the scene-entry record's (`P1[0]`)
/// script given too.
fn man_with_entry_and_placement(entry: &[u8], script: &[u8]) -> (ManFile, Vec<u8>) {
    let data_region_offset = 0x40usize;
    // Record 0: a controller (`N=0`, header, the entry script).
    let mut rec0 = vec![0x00, 0, 0, 0, 0];
    rec0.extend_from_slice(entry);
    // Record 1: N=0, model=5, actions=0, tile (3,4), then the script.
    let mut rec1 = vec![0x00, 0x05, 0x00, 0x03, 0x04];
    rec1.extend_from_slice(script);

    let off0 = 0u32;
    let off1 = rec0.len() as u32;
    let mut man = vec![0u8; data_region_offset];
    man.extend_from_slice(&rec0);
    man.extend_from_slice(&rec1);

    let header = ManHeader {
        status_flags: 0,
        low_flag: false,
        depth_lut: [0; 16],
        partition_counts: [0, 2, 0],
        u24_at_28: 0,
    };
    let man_file = ManFile {
        header,
        partitions: [vec![], vec![off0, off1], vec![]],
        data_region_offset,
        sections: std::array::from_fn(|_| legaia_scene_formats::man_section::SectionRef {
            offset: man.len(),
            length: 0,
        }),
    };
    (man_file, man)
}

#[test]
fn classify_warp_script_is_a_portal() {
    // `0x3E` with op0 = 103 is a genuine door-warp to map id 103 - 100 = 3
    // (within the 7-id `WARP_OP0_RANGE`).
    let (mf, man) = man_with_placement_script(&[0x3E, 103, 0, 0, 0, 0]);
    let placements = mf.actor_placements(&man);
    assert_eq!(placements.len(), 1, "record 0 is the controller");
    assert_eq!(
        classify_placement(&mf, &man, &placements[0]),
        PlacementKind::Portal { target_map: 3 }
    );
}

/// `teien` `P1[6]`'s shape: a wait, a one-character line, the jump back.
#[test]
fn a_one_character_line_makes_a_talker() {
    let (mf, man) =
        man_with_placement_script(&[0x21, 0x4A, 0x46, 0x00, 0x1F, b'9', 0x00, 0x26, 0xF9, 0xFF]);
    let placements = mf.actor_placements(&man);
    let PlacementKind::Npc { dialog_inline, .. } = classify_placement(&mf, &man, &placements[0])
    else {
        panic!("the line makes it a talker");
    };
    assert_eq!(dialog_inline.unwrap()[..3], [0x1F, b'9', 0x00]);
    // The talk enters past the spawn section's `0x21` and runs the wait
    // ahead of the line.
    let talk = placement_interaction_record(&mf, &man, &placements[0]).expect("a talk");
    assert_eq!(
        talk.body[talk.entry_pc..talk.first_segment],
        [0x4A, 0x46, 0x00]
    );
    // A `0x1F` inside an operand is no lead.
    let (mf, man) = man_with_placement_script(&[0x21, 0x4A, 0x1F, 0x00, 0x26, 0xFC, 0xFF]);
    let placements = mf.actor_placements(&man);
    assert_eq!(
        classify_placement(&mf, &man, &placements[0]),
        PlacementKind::Plain
    );
}

#[test]
fn is_genuine_warp_gate() {
    // Base opcode, in-range op0 -> genuine (map_id 0..=6 -> op0 100..=106).
    assert!(is_genuine_warp(100, None)); // map_id 0
    assert!(is_genuine_warp(106, None)); // map_id 6
    // Out-of-range op0 (the desync phantoms: 175 / 179 / 200) -> rejected.
    assert!(!is_genuine_warp(107, None));
    assert!(!is_genuine_warp(200, None));
    // Cross-context `0x80`-prefixed warp -> rejected even with in-range op0.
    assert!(!is_genuine_warp(103, Some(0xF8)));
}

#[test]
fn classify_out_of_range_warp_is_not_a_portal() {
    // `0x3E` with op0 = 200 decodes as `is_warp` (op0 >= 100) but lands far
    // outside the 7-id door-warp range - the signature of a text-desynced
    // read (corpus: `geremi` op0=200, `other7` op0=175/179). With no inline
    // text after it, the actor is Plain, never a phantom portal to map 100.
    let (mf, man) = man_with_placement_script(&[0x3E, 200, 0, 0, 0, 0, 0x21]);
    let placements = mf.actor_placements(&man);
    assert_eq!(
        classify_placement(&mf, &man, &placements[0]),
        PlacementKind::Plain,
        "an out-of-range pseudo-warp must not classify as a portal"
    );
}

#[test]
fn scene_destinations_decodes_named_warp() {
    // A script with a 0x3F named scene-change to "dolk" (index 60, entry
    // tile bytes 0x10/0x20, dir 0x30) followed by a halt.
    let mut script = vec![0x3Fu8, 60, 0, 4];
    script.extend_from_slice(b"dolk");
    script.extend_from_slice(&[0x10, 0x20, 0x30, 0x21]);
    let (mf, man) = man_with_placement_script(&script);
    let dests = scene_destinations(&mf, &man);
    assert_eq!(
        dests,
        vec![SceneDestination {
            scene_name: "dolk".to_string(),
            index: 60,
            entry_x: 0x10,
            entry_z: 0x20,
        }]
    );
}

#[test]
fn scene_destinations_rejects_text_desync_name() {
    // A 0x3F whose "name" is uppercase/punctuation (a literal '?' inside
    // message text) is not a clean CDNAME label and is dropped.
    let mut script = vec![0x3Fu8, 0, 0, 4];
    script.extend_from_slice(b"Hi! ");
    script.extend_from_slice(&[0x00, 0x00, 0x00, 0x21]);
    let (mf, man) = man_with_placement_script(&script);
    assert!(scene_destinations(&mf, &man).is_empty());
}

#[test]
fn classify_interact_script_is_an_npc() {
    // `0x3E` with op0 < 100 is a field interact at index op1.
    let (mf, man) = man_with_placement_script(&[0x3E, 0x05, 0x07, 0x21]);
    let placements = mf.actor_placements(&man);
    assert_eq!(
        classify_placement(&mf, &man, &placements[0]),
        PlacementKind::Npc {
            interact_id: Some(0x07),
            dialog_inline: None,
        }
    );
}

#[test]
fn classify_plain_script_has_no_interaction() {
    // A bare halt: no warp / dialog / interact.
    let (mf, man) = man_with_placement_script(&[0x21]);
    let placements = mf.actor_placements(&man);
    assert_eq!(
        classify_placement(&mf, &man, &placements[0]),
        PlacementKind::Plain
    );
}

#[test]
fn first_inline_dialog_offset_finds_a_printable_segment() {
    // `[noise][0x1F "Hello" 0x00]` -> offset of the 0x1F.
    let body = [0x21u8, 0x25, 0x1F, b'H', b'e', b'l', b'l', b'o', 0x00, 0x21];
    assert_eq!(first_inline_dialog_offset(&body, 0), Some(2));
}

#[test]
fn first_inline_dialog_offset_rejects_a_stray_marker() {
    // A 0x1F followed by non-printable / too-short data is not a segment.
    let body = [0x1Fu8, 0x01, 0x02, 0x00, 0x1F, 0xAB, 0x00];
    assert_eq!(first_inline_dialog_offset(&body, 0), None);
}

#[test]
fn classify_warp_wins_over_a_preceding_dialog() {
    // A talk-then-warp script (interact first, warp after) classifies as a
    // portal - the warp is the defining behaviour.
    let (mf, man) = man_with_placement_script(&[0x3E, 0x01, 0x09, 0x3E, 105, 0, 0, 0, 0]);
    let placements = mf.actor_placements(&man);
    assert_eq!(
        classify_placement(&mf, &man, &placements[0]),
        PlacementKind::Portal { target_map: 5 }
    );
}

/// Build a minimal one-partition-2-record MAN whose single record is a
/// field-VM script ending in `GFLAG_SET 26` (op `0x2E`, operand `0x1A`) -
/// the opening prologue's `town01` hand-off arm.
///
/// Partition-2 records use the **named-record header** (`FUN_8003BDE0`)
/// `[u8 name_len][name_len*2 SJIS][u8 C0][C0][u8 C1][C1*u16][u8 C2][C2*u16]`,
/// the shape `walk_partition_gflag_sites` now decodes via
/// `partition_record_span` (the generic `[u8 N][N*2][4-byte header]` prefix
/// is the partition-0/1 shape).
fn synthetic_man_with_gflag_set_26() -> (ManFile, Vec<u8>) {
    let data_region_offset = 0x40usize;
    let p2_0 = 0u32;
    let script_start = data_region_offset + p2_0 as usize;

    // Named-record header: empty name + three empty cond blocks -> pc0 = 4.
    let mut man = vec![0u8; script_start];
    man.push(0x00); // name_len = 0
    man.push(0x00); // C0 = 0
    man.push(0x00); // C1 = 0
    man.push(0x00); // C2 = 0
    man.push(0x2E); // GFLAG_SET
    man.push(0x1A); // bit 26
    man.push(0x48); // a trailing no-op so the walk has a clean boundary

    let header = ManHeader {
        status_flags: 0,
        low_flag: false,
        depth_lut: [0; 16],
        partition_counts: [0, 0, 1],
        u24_at_28: 0,
    };
    let man_file = ManFile {
        header,
        partitions: [vec![], vec![], vec![p2_0]],
        data_region_offset,
        sections: std::array::from_fn(|_| legaia_scene_formats::man_section::SectionRef {
            offset: man.len(),
            length: 0,
        }),
    };
    (man_file, man)
}

#[test]
fn walks_partition2_and_finds_gflag_set_26() {
    let (man_file, man) = synthetic_man_with_gflag_set_26();
    let sites = walk_partition_gflag_sites(&man_file, &man, 2);
    assert_eq!(sites.len(), 1, "one GFLAG site");
    let site = sites[0];
    assert_eq!(site.partition, 2);
    assert_eq!(site.record, 0);
    assert_eq!(site.opcode, 0x2E);
    assert!(site.set);
    assert_eq!(site.bit, 26);
    // The other partitions carry no records, hence no sites.
    assert!(walk_partition_gflag_sites(&man_file, &man, 0).is_empty());
    assert!(walk_partition_gflag_sites(&man_file, &man, 1).is_empty());
}

/// Build a one-partition-1-record MAN whose script is a SYSTEM-flag SET of
/// flag `0x193` (op `0x51`, operand `0x93` - `idx = (0x51 & 0x8F) << 8 | 0x93`)
/// followed by a SYSTEM-flag TEST of the same flag (op `0x71`), to exercise
/// the `0x50..=0x7F` walker arm + census tagging without disc data.
fn synthetic_man_with_system_flag_0x193() -> (ManFile, Vec<u8>) {
    let data_region_offset = 0x40usize;
    let p1_0 = 0u32;
    let script_start = data_region_offset + p1_0 as usize;

    let mut man = vec![0u8; script_start];
    man.push(0x00); // N = 0 -> pc0 = 5
    man.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]); // 4-byte header
    man.push(0x51); // SYSTEM SET, high nibble 0x01
    man.push(0x93); // operand -> idx 0x0193
    // TEST op is 3 operand bytes wide (`[flag][i16 delta]`); give it a delta.
    man.push(0x71); // SYSTEM TEST, high nibble 0x01
    man.push(0x93); // operand -> idx 0x0193
    man.extend_from_slice(&[0x02, 0x00]); // i16 jump delta
    man.push(0x48); // trailing no-op for a clean boundary

    let header = ManHeader {
        status_flags: 0,
        low_flag: false,
        depth_lut: [0; 16],
        partition_counts: [0, 1, 0],
        u24_at_28: 0,
    };
    let man_file = ManFile {
        header,
        partitions: [vec![], vec![p1_0], vec![]],
        data_region_offset,
        sections: std::array::from_fn(|_| legaia_scene_formats::man_section::SectionRef {
            offset: man.len(),
            length: 0,
        }),
    };
    (man_file, man)
}

#[test]
fn walk_surfaces_system_flag_set_and_test_sites() {
    let (man_file, man) = synthetic_man_with_system_flag_0x193();
    let sites = walk_partition_gflag_sites(&man_file, &man, 1);
    assert_eq!(sites.len(), 2, "one SET + one TEST system-flag site");

    let set = sites[0];
    assert_eq!(set.bank, FlagBank::System);
    assert_eq!(set.opcode, 0x51);
    assert_eq!(set.flag, 0x0193);
    assert_eq!(set.bit, 0x93, "low byte of the flag number");
    assert!(set.set);
    assert_eq!(set.kind, FlagKind::Set);

    let test = sites[1];
    assert_eq!(test.bank, FlagBank::System);
    assert_eq!(test.opcode, 0x71);
    assert_eq!(test.flag, 0x0193);
    assert!(!test.set, "TEST is not a SET");
    assert_eq!(test.kind, FlagKind::Test);
}

#[test]
fn scratchpad_gflag_site_is_tagged_scratchpad_bank() {
    // The existing prologue hand-off arm still reports as a scratchpad SET.
    let (man_file, man) = synthetic_man_with_gflag_set_26();
    let sites = walk_partition_gflag_sites(&man_file, &man, 2);
    assert_eq!(sites.len(), 1);
    assert_eq!(sites[0].bank, FlagBank::Scratchpad);
    assert_eq!(sites[0].flag, 26);
    assert_eq!(sites[0].bit, 26);
    assert!(sites[0].set);
}

#[test]
fn partition2_named_record_script_offset_matches_the_formula() {
    // name_len=6 (12 SJIS bytes), all three cond-blocks empty -> 0x10,
    // the opdeene record-18 shape.
    let mut body = vec![0x06];
    body.extend_from_slice(&[0xAA; 12]); // 6 SJIS chars
    body.extend_from_slice(&[0x00, 0x00, 0x00]); // C0=C1=C2=0
    body.push(0x34); // first opcode
    assert_eq!(partition2_record_script_offset(&body), Some(0x10));

    // Non-empty blocks: name_len=2 (4 bytes), C0=3 (3 bytes), C1=1 (2
    // bytes), C2=2 (4 bytes) -> 1 + 4 + (1+3) + (1+2) + (1+4) = 17.
    let mut body = vec![0x02, 0xAA, 0xAA, 0xAA, 0xAA];
    body.push(0x03); // C0 = 3
    body.extend_from_slice(&[0x11, 0x22, 0x33]);
    body.push(0x01); // C1 = 1 u16
    body.extend_from_slice(&[0x44, 0x55]);
    body.push(0x02); // C2 = 2 u16
    body.extend_from_slice(&[0x66, 0x77, 0x88, 0x99]);
    body.push(0x21); // first opcode
    assert_eq!(partition2_record_script_offset(&body), Some(17));
    assert_eq!(body[17], 0x21);

    // A count byte past the end returns None rather than panicking.
    assert_eq!(partition2_record_script_offset(&[0x06]), None);
}

/// Build a MAN whose partition 1 is `[controller, records...]`. Each
/// `records[i]` is a full placement record body
/// (`[N=0][model][actions][tx][tz][script...]`); `records[0]` is the
/// scene controller (skipped by `actor_placements`).
fn man_with_placements(records: &[Vec<u8>]) -> (ManFile, Vec<u8>) {
    let data_region_offset = 0x40usize;
    let mut man = vec![0u8; data_region_offset];
    let mut offsets = Vec::new();
    for rec in records {
        offsets.push((man.len() - data_region_offset) as u32);
        man.extend_from_slice(rec);
    }
    let header = ManHeader {
        status_flags: 0,
        low_flag: false,
        depth_lut: [0; 16],
        partition_counts: [0, records.len() as i16, 0],
        u24_at_28: 0,
    };
    let man_file = ManFile {
        header,
        partitions: [vec![], offsets, vec![]],
        data_region_offset,
        sections: std::array::from_fn(|_| legaia_scene_formats::man_section::SectionRef {
            offset: man.len(),
            length: 0,
        }),
    };
    (man_file, man)
}

#[test]
fn derive_field_carriers_maps_sparring_carrier_and_npcs() {
    use legaia_scene_formats::encounter_record::{
        RIM_ELM_SPARRING_CARRIER_MODEL, RIM_ELM_SPARRING_CARRIER_TILE,
        RIM_ELM_TRAINING_FORMATION_ID,
    };
    let (tx, tz) = RIM_ELM_SPARRING_CARRIER_TILE;
    // controller (idx 0), sparring carrier (idx 1, pinned tile/model + dialog),
    // a plain talk NPC (idx 2, dialog), a portal (idx 3), a decorative actor
    // (idx 4, halt only).
    let controller = vec![0x00, 0x00, 0x00, 0x00, 0x00, 0x21];
    let mut sparring = vec![0x00, RIM_ELM_SPARRING_CARRIER_MODEL, 0x00, tx, tz];
    sparring.extend_from_slice(&[0x1F, b's', b'p', b'a', b'r', 0x00]);
    // The record's own fight: retail's town01 Tetsu runs `3E FF <row>`.
    sparring.extend_from_slice(&[0x3E, 0xFF, RIM_ELM_TRAINING_FORMATION_ID as u8, 0, 0, 0]);
    let mut npc = vec![0x00, 0x10, 0x00, 10, 12];
    npc.extend_from_slice(&[0x1F, b'h', b'i', b'!', 0x00]);
    let portal = vec![0x00, 0x11, 0x00, 5, 5, 0x3E, 103, 0, 0, 0, 0];
    let decorative = vec![0x00, 0x12, 0x00, 6, 6, 0x21];
    let (mf, man) = man_with_placements(&[controller, sparring, npc, portal, decorative]);

    let carriers = derive_field_carriers(&mf, &man);
    // Portal + decorative carry no engageable carrier; only the sparring
    // partner and the talk NPC survive.
    assert_eq!(carriers.len(), 2, "portal + decorative are skipped");

    // The sparring carrier is first and maps to the training formation.
    assert_eq!(carriers[0].placement_index, 1);
    assert_eq!(carriers[0].tile, RIM_ELM_SPARRING_CARRIER_TILE);
    assert_eq!(carriers[0].model, RIM_ELM_SPARRING_CARRIER_MODEL);
    assert_eq!(
        carriers[0].config,
        FieldCarrierConfig::ScriptedEncounter {
            formation_id: RIM_ELM_TRAINING_FORMATION_ID
        }
    );

    // The plain talk NPC maps to an Npc carrier keyed by its record index.
    assert_eq!(carriers[1].placement_index, 2);
    assert_eq!(
        carriers[1].config,
        FieldCarrierConfig::Npc { interact_id: 2 }
    );
}

#[test]
fn placement_motion_route_keeps_local_own_context_runs_only() {
    // Placement at tile (10, 10) -> world (1344, 1344). Script:
    //   NPC_RUN -> (11, 10)        kept (local)
    //   NPC_RUN -> (11, 10)        dropped (consecutive duplicate)
    //   NPC_RUN -> (10, 11)        kept (local)
    //   NPC_RUN -> (127, 127)      dropped (park sentinel)
    //   NPC_RUN -> (60, 60)        dropped (beyond NPC_ROUTE_LOCALITY)
    //   cross-context NPC_RUN      dropped (drives another channel)
    let script = [
        0x4C, 0x51, 11, 10, 0, 5, //
        0x4C, 0x51, 11, 10, 3, 5, //
        0x4C, 0x51, 10, 11, 0, 5, //
        0x4C, 0x51, 0x7F, 0x7F, 0, 5, //
        0x4C, 0x51, 60, 60, 0, 5, //
        0xCC, 0x07, 0x51, 11, 11, 0, 5, // 0x4C | 0x80 prefix, target 0x07
        0x21,
    ];
    let (mf, man) = man_with_placement_script(&script);
    let placements = mf.actor_placements(&man);
    // Re-anchor the placement world position for the test: the helper
    // places it at tile (3, 4); use a placement-local route instead.
    let mut p = placements[0].clone();
    p.world_x = 10 * 0x80 + 0x40;
    p.world_z = 10 * 0x80 + 0x40;
    let route = placement_motion_route(&mf, &man, &p);
    assert_eq!(
        route,
        vec![
            (grid_byte_to_world(11), grid_byte_to_world(10)),
            (grid_byte_to_world(10), grid_byte_to_world(11)),
        ]
    );
}

#[test]
fn grid_byte_to_world_decodes_half_tiles() {
    assert_eq!(grid_byte_to_world(0), 0x40);
    assert_eq!(grid_byte_to_world(10), 10 * 0x80 + 0x40);
    assert_eq!(grid_byte_to_world(10 | 0x80), 10 * 0x80 + 0x80);
}

#[test]
fn a_player_move_put_back_by_a_position_copy_is_not_a_door() {
    // `chitei2`'s Rapid Transport switches park the player at (44, 47) to
    // watch the car (`A3 F8 2C 2F`), then copy the stand-in actor 0x39's
    // spot back into the player (`CC F8 E3 39`): contact moves nobody.
    let (mf, man) =
        man_with_placement_script(&[0xA3, 0xF8, 0x2C, 0x2F, 0xCC, 0xF8, 0xE3, 0x39, 0x21]);
    let placements = mf.actor_placements(&man);
    assert_eq!(placement_walk_touch_event(&mf, &man, &placements[0]), None);
    // A move after the restore is still where the record leaves the player.
    let (mf, man) = man_with_placement_script(&[
        0xA3, 0xF8, 0x2C, 0x2F, 0xCC, 0xF8, 0xE3, 0x39, 0xA3, 0xF8, 20, 30, 0x21,
    ]);
    let placements = mf.actor_placements(&man);
    assert_eq!(
        placement_walk_touch_event(&mf, &man, &placements[0]),
        Some(WalkTouchEvent::PlayerMoveTo {
            world_x: grid_byte_to_world(20),
            world_z: grid_byte_to_world(30),
            facing: None,
        })
    );
}

#[test]
fn walk_touch_event_classifies_portal_and_player_moveto() {
    // A genuine door-warp placement -> Warp.
    let (mf, man) = man_with_placement_script(&[0x3E, 103, 0, 0, 0, 0]);
    let placements = mf.actor_placements(&man);
    assert_eq!(
        placement_walk_touch_event(&mf, &man, &placements[0]),
        Some(WalkTouchEvent::Warp { sub_id: 3 })
    );

    // A cross-context player-channel MOVE_TO (`0xA3 0xF8 xb zb`) ->
    // PlayerMoveTo at the decoded world coords.
    let (mf, man) = man_with_placement_script(&[0xA3, 0xF8, 20, 30, 0x21]);
    let placements = mf.actor_placements(&man);
    assert_eq!(
        placement_walk_touch_event(&mf, &man, &placements[0]),
        Some(WalkTouchEvent::PlayerMoveTo {
            world_x: grid_byte_to_world(20),
            world_z: grid_byte_to_world(30),
            facing: None,
        })
    );

    // An own-context MOVE_TO (the actor repositioning itself) is NOT a
    // walk-touch event; neither is a bare halt.
    let (mf, man) = man_with_placement_script(&[0x23, 20, 30, 0x21]);
    let placements = mf.actor_placements(&man);
    assert_eq!(placement_walk_touch_event(&mf, &man, &placements[0]), None);
    let (mf, man) = man_with_placement_script(&[0x21]);
    let placements = mf.actor_placements(&man);
    assert_eq!(placement_walk_touch_event(&mf, &man, &placements[0]), None);
}

#[test]
fn initial_facing_reads_spawn_prologue_npc_run_nibble() {
    // 0x25 spawn-prologue marker, then a local `0x4C 0x51` leg whose
    // operand-byte-3 low nibble (6 = retail X+, heading 0xC00) is the
    // facing-LUT index `FUN_801DE840`'s nibble-5 sub-1 arm writes to +0x26.
    let script = [0x25, 0x4C, 0x51, 11, 10, 0x06, 5, 0x21];
    let (mf, man) = man_with_placement_script(&script);
    let p = &mf.actor_placements(&man)[0];
    assert_eq!(placement_initial_facing(&mf, &man, p), Some(6));
}

#[test]
fn initial_facing_requires_the_prologue_marker() {
    // Same leg without the leading 0x24/0x25 marker: retail's spawn pre-run
    // gate (`FUN_8003A1E4` `uVar14 - 0x24 < 2`) never fires.
    let script = [0x4C, 0x51, 11, 10, 0x06, 5, 0x21];
    let (mf, man) = man_with_placement_script(&script);
    let p = &mf.actor_placements(&man)[0];
    assert_eq!(placement_initial_facing(&mf, &man, p), None);
}

#[test]
fn initial_facing_skips_parked_and_cross_context_legs() {
    // A despawn (park-sentinel) branch and a cross-context poke both carry
    // facing nibbles that never show on this actor; the first *visible*
    // local leg's nibble (3) wins.
    let script = [
        0x25, //
        0x4C, 0x51, 0x7F, 0x7F, 0x02, 5, // parked: skipped
        0xCC, 0x07, 0x51, 11, 11, 0x05, 5, // cross-context: skipped
        0x4C, 0x51, 11, 10, 0x03, 5, // first visible local leg
        0x21,
    ];
    let (mf, man) = man_with_placement_script(&script);
    let p = &mf.actor_placements(&man)[0];
    assert_eq!(placement_initial_facing(&mf, &man, p), Some(3));
}

#[test]
fn initial_facing_stops_at_the_prologue_terminator() {
    // A leg after the 0x21 NOP is outside the spawn pre-run (retail breaks
    // on the 0x21) - it must not leak a facing.
    let script = [0x25, 0x31, 0x02, 0x21, 0x4C, 0x51, 11, 10, 0x06, 5, 0x21];
    let (mf, man) = man_with_placement_script(&script);
    let p = &mf.actor_placements(&man)[0];
    assert_eq!(placement_initial_facing(&mf, &man, p), None);
}

/// The town01 running-kid shape: a spawn prologue whose `SysFlag.Test` chain
/// dispatches to one of three arms, each ending in an own-context NPC run -
/// arm A (fall-through / cold) to (20, 30), arm B (flag 0x022E) to (40, 41),
/// arm C (flag 0x0146) to the park sentinel.
fn flag_dispatched_spawn_script() -> Vec<u8> {
    vec![
        0x25, // prologue marker                          body pc 5
        0x71, 0x46, 0x1B, 0x00, // Test 0x0146 -> arm C   body pc 6
        0x72, 0x2E, 0x0E, 0x00, // Test 0x022E -> arm B   body pc 10
        0x26, 0x02, 0x00, // JmpRel -> arm A              body pc 14
        0x4C, 0x51, 20, 30, 0, 5, // arm A                body pc 17
        0x26, 0x11, 0x00, // JmpRel -> end                body pc 23
        0x4C, 0x51, 40, 41, 0, 5, // arm B                body pc 26
        0x26, 0x08, 0x00, // JmpRel -> end                body pc 32
        0x4C, 0x51, 0x7F, 0x7F, 0, 5,    // arm C (parked)   body pc 35
        0x21, // prologue terminator                      body pc 41
    ]
}

#[test]
fn spawn_relocation_takes_the_cold_fall_through_arm() {
    let (mf, man) = man_with_placement_script(&flag_dispatched_spawn_script());
    let p = &mf.actor_placements(&man)[0];
    assert_eq!(
        placement_spawn_relocation(&mf, &man, p, &|_| false),
        Some((20, 30))
    );
}

#[test]
fn spawn_relocation_follows_the_flag_gated_arms() {
    let (mf, man) = man_with_placement_script(&flag_dispatched_spawn_script());
    let p = &mf.actor_placements(&man)[0];
    // Flag 0x022E set -> arm B.
    assert_eq!(
        placement_spawn_relocation(&mf, &man, p, &|idx| idx == 0x022E),
        Some((40, 41))
    );
    // Flag 0x0146 set -> arm C, the park-sentinel despawn (returned as-is:
    // it decodes to the hide box, the caller's conditional-spawn signal).
    assert_eq!(
        placement_spawn_relocation(&mf, &man, p, &|idx| idx == 0x0146),
        Some((0x7F, 0x7F))
    );
}

#[test]
fn spawn_relocation_reads_own_context_move_to() {
    // town01's dev flag-controller shape: cold arm falls through a TEST to
    // an own-context `0x23` MOVE_TO park; the flag-set arm skips it.
    let script = [
        0x25, // marker                              body pc 5
        0x70, 0x1A, 0x06, 0x00, // Test 0x001A -> body pc 14 (skip the park)
        0x23, 0x7F, 0x7F, // cold arm: park          body pc 10
        0x21, // idle                                body pc 13
        0x31, 0x02, // flag-set arm                  body pc 14
        0x21,
    ];
    let (mf, man) = man_with_placement_script(&script);
    let p = &mf.actor_placements(&man)[0];
    assert_eq!(
        placement_spawn_relocation(&mf, &man, p, &|_| false),
        Some((0x7F, 0x7F))
    );
    assert_eq!(
        placement_spawn_relocation(&mf, &man, p, &|idx| idx == 0x001A),
        None
    );
}

#[test]
fn spawn_relocation_requires_the_prologue_marker() {
    // Same record without the 0x24/0x25 lead: retail's spawn pre-run gate
    // (`FUN_8003A1E4` `uVar14 - 0x24 < 2`) never fires.
    let script = flag_dispatched_spawn_script()[1..].to_vec();
    let (mf, man) = man_with_placement_script(&script);
    let p = &mf.actor_placements(&man)[0];
    assert_eq!(placement_spawn_relocation(&mf, &man, p, &|_| false), None);
}

#[test]
fn spawn_relocation_stops_at_the_prologue_terminator() {
    // A run leg after the 0x21 NOP is outside the spawn pre-run.
    let script = [0x25, 0x31, 0x02, 0x21, 0x4C, 0x51, 11, 10, 0x06, 5, 0x21];
    let (mf, man) = man_with_placement_script(&script);
    let p = &mf.actor_placements(&man)[0];
    assert_eq!(placement_spawn_relocation(&mf, &man, p, &|_| false), None);
}

#[test]
fn initial_facing_reads_cam_cfg_simple_path() {
    // `0x38 CAM_CFG` with `op1 & 0x7F == 0` is the other +0x26 LUT write.
    let script = [0x25, 0x38, 0x05, 0x00, 0x21];
    let (mf, man) = man_with_placement_script(&script);
    let p = &mf.actor_placements(&man)[0];
    assert_eq!(placement_initial_facing(&mf, &man, p), Some(5));
}

#[test]
fn facing_index_maps_to_engine_heading_with_half_turn() {
    // Retail LUT entry i = i*0x200 in retail space (0 = Z-, pinned from
    // FUN_801d01b0's pad->facing writes); engine space is retail + 0x800.
    assert_eq!(facing_index_to_engine_heading(0), Some(0x800)); // Z-
    assert_eq!(facing_index_to_engine_heading(2), Some(0xC00)); // X-
    assert_eq!(facing_index_to_engine_heading(4), Some(0x000)); // Z+
    assert_eq!(facing_index_to_engine_heading(6), Some(0x400)); // X+
    assert_eq!(facing_index_to_engine_heading(7), Some(0x600)); // X+ Z-
    assert_eq!(
        facing_index_to_engine_heading(8),
        None,
        "non-direction slot"
    );
}

#[test]
fn parked_placement_carries_no_walk_touch() {
    // Same warp script, but the placement itself parks at the (127, 127)
    // sentinel tile - no touchable body, so no walk-touch event.
    let (mf, man) = man_with_placement_script(&[0x3E, 103, 0, 0, 0, 0]);
    let placements = mf.actor_placements(&man);
    let mut p = placements[0].clone();
    p.tile_x = 0x7F;
    p.tile_z = 0x7F;
    assert_eq!(placement_walk_touch_event(&mf, &man, &p), None);
}

#[test]
fn empty_partition1_yields_no_records() {
    let header = ManHeader {
        status_flags: 0,
        low_flag: false,
        depth_lut: [0; 16],
        partition_counts: [0, 0, 0],
        u24_at_28: 0,
    };
    let man_file = ManFile {
        header,
        partitions: [vec![], vec![], vec![]],
        data_region_offset: 0x2B,
        sections: std::array::from_fn(|_| legaia_scene_formats::man_section::SectionRef {
            offset: 0x2B,
            length: 0,
        }),
    };
    let man = vec![0u8; 0x80];
    assert!(walk_partition1_scripts(&man_file, &man).is_empty());
}

/// `text_alias_suspect` fires on a flag pair embedded in prose: printable
/// operand + a sentence-length printable run in the window.
#[test]
fn text_alias_fires_inside_prose() {
    // Synthetic dialogue: a `74 61` ("ta") pair inside a sentence. The
    // "opcode" sits mid-run, exactly how a US-dialogue bigram aliases
    // `SysFlag.Test 0x461`.
    let mut body = vec![0u8; 8];
    body.extend_from_slice(b"please water the plants soon");
    let pc = 8 + 13; // the 't' of "the"
    assert_eq!(body[pc], b't');
    assert!(text_alias_suspect(&body, pc, 1));
}

/// A non-printable operand is alias-immune regardless of context - no
/// US-dialogue byte pair can mint it (the `62 89` Clear-0x289 rule).
#[test]
fn text_alias_immune_on_non_printable_operand() {
    let mut body = b"a long stretch of prose text ".to_vec();
    body.push(0x62); // Clear lead 'b'
    let pc = body.len() - 1;
    body.push(0x89); // non-printable operand
    body.extend_from_slice(b" and more prose after it");
    assert!(!text_alias_suspect(&body, pc, 1));
}

/// A flag-op ladder is itself printable ASCII (`52 xx` repeats render as
/// `R.R.R.`) but never sustains a long printable run - the run-length
/// discriminator keeps real ladders unmarked where a density heuristic
/// would flag them.
#[test]
fn text_alias_stays_quiet_on_flag_ladders() {
    // Set ladder over a high band (non-printable operands) ending in a
    // printable-operand set - the rikuroa `52 81 .. 51 42` shape.
    let body = vec![
        0x21, 0x52, 0x81, 0x52, 0x82, 0x52, 0x83, 0x52, 0x84, 0x52, 0x86, 0x51, 0x42, 0x21, 0x26,
        0xB9, 0xFF, 0x21, 0x26, 0xB5, 0xFF, 0x62, 0x81, 0x62, 0x82, 0x62, 0x84, 0x61, 0x42, 0x62,
        0xC9, 0x21,
    ];
    let set_pc = 11; // the `51 42` Set with printable operand 'B'
    assert_eq!(body[set_pc], 0x51);
    assert!(!text_alias_suspect(&body, set_pc, 1));
    let clear_pc = 27; // the mirrored `61 42` Clear
    assert_eq!(body[clear_pc], 0x61);
    assert!(!text_alias_suspect(&body, clear_pc, 1));
}

/// Ordinary bytecode around a printable-operand SET stays unmarked - the
/// town01 `4C ED 01 52 25` self-latch shape (operand `'%'` is printable,
/// but the window never reaches a sentence-length printable run).
#[test]
fn text_alias_stays_quiet_in_bytecode() {
    // Synthetic P2-record shape: a short SJIS-lead name field, header
    // bytes, then the documented `4C ED 01 / 52 25` op pair and trailing
    // bytecode.
    let body = vec![
        0x02, 0x82, 0x60, 0x82, 0x61, 0x00, 0x00, 0x01, 0x30, 0x03, 0x00, 0x00, 0x4C, 0xED, 0x01,
        0x52, 0x25, 0x50, 0x20, 0x4C, 0xE8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x2F,
        0x1A,
    ];
    let pc = 15; // the `52 25` Set-0x225
    assert_eq!(body[pc], 0x52);
    assert!(!text_alias_suspect(&body, pc, 1));
}

/// A ladder whose operands are ALSO printable (the `0x527..0x52E` one-hot
/// selector clears) sustains a 16-byte printable run, but it alternates
/// op/operand and never puts two lowercase letters side by side - the
/// adjacent-lowercase condition keeps it unmarked.
#[test]
fn text_alias_stays_quiet_on_printable_operand_ladders() {
    let body = vec![
        0x65, 0x27, 0x65, 0x28, 0x65, 0x29, 0x65, 0x2A, 0x65, 0x2B, 0x65, 0x2C, 0x65, 0x2D, 0x65,
        0x2E, 0x51, 0x28, 0x36, 0x00, 0x80, 0x11, 0x02,
    ];
    assert!(!text_alias_suspect(&body, 0, 1));
    assert!(!text_alias_suspect(&body, 14, 1));
}

#[test]
fn boss_stager_placements_decodes_gate_station_and_row() {
    // The rikuroa P1[3] shape in miniature: park-gate TEST, an own-context
    // station NPC-run, the staged-marker SET, then the scripted-battle op
    // `3E FF 11` (formation row 17).
    let script = [
        0x71, 0x42, 0x00, 0x00, // SysFlag.Test 0x142 (park gate)
        0x4C, 0x51, 69, 75, 6, 24, // NPC_RUN -> tile (69, 75) (station)
        0x52, 0x89, // SysFlag.Set 0x289 (staged marker)
        0x3E, 0xFF, 0x11, // scripted-battle: formation row 17
        0x21,
    ];
    let (mf, man) = man_with_placement_script(&script);
    let sites = boss_stager_placements(&mf, &man);
    assert_eq!(sites.len(), 1, "one stager placement");
    let s = sites[0];
    assert_eq!(s.placement_index, 1);
    assert_eq!(s.formation_row, 17);
    assert_eq!(s.park_gate_flag, Some(0x142));
    assert_eq!(
        s.station_world,
        Some((grid_byte_to_world(69), grid_byte_to_world(75)))
    );
    assert!(!s.spawn_parked, "helper places the actor at tile (3, 4)");

    assert!(
        !s.spawn_prologue,
        "no 0x24 / 0x25 lead: no load-time pre-run"
    );

    // `town0b` `P1[36]`'s shape: a spawn-prologue lead, whose flag arms the
    // installer resolves at load.
    let (mf, man) = man_with_placement_script(&[
        0x25, 0x71, 0x42, 0x00, 0x00, 0x4C, 0x51, 69, 75, 6, 24, 0x3E, 0xFF, 0x11, 0x21,
    ]);
    assert!(boss_stager_placements(&mf, &man)[0].spawn_prologue);

    // A record without the battle op yields no site.
    let (mf, man) = man_with_placement_script(&[0x71, 0x42, 0x00, 0x00, 0x21]);
    assert!(boss_stager_placements(&mf, &man).is_empty());

    // A cross-context `3E FF` (another channel's op) is not a stager.
    let (mf, man) = man_with_placement_script(&[0xBE, 0x07, 0xFF, 0x11, 0x21]);
    assert!(boss_stager_placements(&mf, &man).is_empty());
}

/// Disc-free coverage for the `FUN_8003774C` glide-step operand decode in
/// [`placement_yield_step`] (the on-disc oracle for this lives behind
/// `LEGAIA_DISC_BIN` and skip-passes on CI, so it never exercises the math
/// there). Each case tunes the operand bytes so the field-VM disassembler's
/// yield width lands on the asserted `(op, bits, speed)`; the record's own
/// pre-text script runs from the `man_with_placement_script` (3, 4) spawn
/// anchor and terminates with a `0x21` NOP.
///
/// Math per `ghidra/scripts/funcs/8003774c.txt`:
/// `0x37`/`0x41` `bits = (b0 >> 5 & 4) | (b1 >> 6)`; `0x47` `bits = b2 & 7`;
/// `speed = numerator >> (2 + bits)` floored at 1, with `numerator = 0x40`
/// for `0x41` (half-speed arm) and `0x80` for `0x37` / `0x47`.
#[test]
fn placement_yield_step_decodes_0x41_axis_glide() {
    // 0x41 compass walk (numerator 0x40). Operands: b0 = 0x00 (bit 7 clear ->
    // hi selector 0), b1 = 0x40 (bits 7:6 = 01 -> lo selector 1) => bits = 1.
    // speed = 0x40 >> (2 + 1) = 8.
    let (mf, man) = man_with_placement_script(&[0x41, 0x00, 0x40, 0x21]);
    let p = &mf.actor_placements(&man)[0];
    assert_eq!(
        placement_yield_step(&mf, &man, p),
        Some(PlacementWalkStep {
            op: 0x41,
            bits: 1,
            speed: 8,
        })
    );
}

#[test]
fn placement_yield_step_decodes_0x37_axis_glide() {
    // 0x37 compass walk (numerator 0x80). Operands: b0 = 0x00 (hi selector 0),
    // b1 = 0xC0 (bits 7:6 = 11 -> lo selector 3) => bits = 3.
    // speed = 0x80 >> (2 + 3) = 4.
    let (mf, man) = man_with_placement_script(&[0x37, 0x00, 0xC0, 0x21]);
    let p = &mf.actor_placements(&man)[0];
    assert_eq!(
        placement_yield_step(&mf, &man, p),
        Some(PlacementWalkStep {
            op: 0x37,
            bits: 3,
            speed: 4,
        })
    );
}

#[test]
fn placement_yield_step_decodes_0x47_walk_to_tile() {
    // 0x47 walk-to-tile (numerator 0x80). Operands: [tile_x = 5, tile_z = 6,
    // mode|bits = 0x05] => bits = 0x05 & 7 = 5. speed = 0x80 >> (2 + 5) = 1.
    // Target world (704, 832) is within NPC_ROUTE_LOCALITY (0x300) of the
    // (3, 4) = (448, 576) spawn anchor (dx = dz = 256), so it is a kept leg.
    let (mf, man) = man_with_placement_script(&[0x47, 5, 6, 0x05, 0x21]);
    let p = &mf.actor_placements(&man)[0];
    assert_eq!(
        placement_yield_step(&mf, &man, p),
        Some(PlacementWalkStep {
            op: 0x47,
            bits: 5,
            speed: 1,
        })
    );
}

#[test]
fn placement_yield_step_rejects_far_walk_to_tile() {
    // 0x47 whose target tile (40, 4) = world (5184, 576) is > 0x300 from the
    // (448, 576) anchor: a story-gated relocation, not a local glide leg, so
    // the operand decode is skipped and no step is reported.
    let (mf, man) = man_with_placement_script(&[0x47, 40, 4, 0x02, 0x21]);
    let p = &mf.actor_placements(&man)[0];
    assert_eq!(placement_yield_step(&mf, &man, p), None);
}

/// The retail shape of the sparring arm: dialogue bytes, a wait, three
/// system SETs, then the `3E FF <row>` entry - the SET -> entry pairing is
/// what [`walk_battle_entry_arms`] keys on. The dialogue is one `0x1F` text
/// segment to the walk, so the SET behind it is a clean site too; the
/// pairing does not depend on that.
#[test]
fn battle_entry_arm_pairs_the_flag_set_with_the_entry_row() {
    let mut script = vec![0x1F];
    script.extend_from_slice(b"Come at me! Now you are ready.");
    script.push(0x00);
    // WaitFrames 16, SET 0x019, SET 0x000, SET 0x23C, Interact FF row 4, halt.
    script.extend_from_slice(&[
        0x4A, 0x10, 0x00, 0x50, 0x19, 0x50, 0x00, 0x52, 0x3C, 0x3E, 0xFF, 0x04, 0x21,
    ]);
    let (mf, man) = man_with_placement_script(&script);
    let arms = walk_battle_entry_arms(&mf, &man);
    let flags: Vec<(u16, u8)> = arms.iter().map(|a| (a.flag, a.row)).collect();
    assert!(
        flags.contains(&(0x19, 4)),
        "the 0x19 SET pairs with row 4: {flags:?}"
    );
    assert!(flags.contains(&(0x23C, 4)), "the nearer SET pairs too");
    assert!(
        arms.iter().all(|a| a.partition == 1 && a.record == 1),
        "every arm is in the placement record: {arms:?}"
    );
    // The gflag census reports the same site, and - the text segment being
    // one decoded stride rather than a run the walk resyncs through - as a
    // clean one. (Before the disassembler decoded bare `0x1F` segments the
    // site sat inside the resync window and read as non-clean, which is why
    // the arm census keys on the SET -> entry pairing instead of this bit.)
    let site = walk_partition_gflag_sites(&mf, &man, 1)
        .into_iter()
        .find(|s| s.bank == FlagBank::System && s.flag == 0x19)
        .expect("the census still lists the SET");
    assert!(site.clean, "the SET follows a decoded text segment");
}

/// A SET with no battle entry behind it, one whose entry lies past the
/// window, and one followed by the door-warp form of `0x3E` are not arms.
#[test]
fn battle_entry_arm_needs_a_scripted_entry_within_the_window() {
    // No entry at all.
    let (mf, man) = man_with_placement_script(&[0x50, 0x19, 0x21]);
    assert!(walk_battle_entry_arms(&mf, &man).is_empty());
    // The entry sits BATTLE_ENTRY_ARM_WINDOW + 1 instructions past the SET.
    let mut far = vec![0x50, 0x19];
    far.resize(far.len() + BATTLE_ENTRY_ARM_WINDOW + 1, 0x25); // Nops
    far.extend_from_slice(&[0x3E, 0xFF, 0x04, 0x21]);
    let (mf, man) = man_with_placement_script(&far);
    assert!(walk_battle_entry_arms(&mf, &man).is_empty());
    // A door warp (`op0 >= 100`) is not a battle entry.
    let (mf, man) = man_with_placement_script(&[0x50, 0x19, 0x3E, 103, 0, 0, 0, 0, 0x21]);
    assert!(walk_battle_entry_arms(&mf, &man).is_empty());
}

/// The SETs straight after the entry op are arms of the same row, flagged
/// `after_entry`: `garmel`'s Songi beat reads `3E FF 08 · 51 96`. The run
/// stops at the first instruction that is not a SET.
#[test]
fn battle_entry_arm_takes_the_sets_straight_after_the_entry() {
    // Interact FF row 8, SET 0x196, SET 0x199, WaitFrames 16, SET 0x19A, halt.
    let (mf, man) = man_with_placement_script(&[
        0x3E, 0xFF, 0x08, 0x51, 0x96, 0x51, 0x99, 0x4A, 0x10, 0x00, 0x51, 0x9A, 0x21,
    ]);
    let arms = walk_battle_entry_arms(&mf, &man);
    let flags: Vec<(u16, u8, bool)> = arms
        .iter()
        .map(|a| (a.flag, a.row, a.after_entry))
        .collect();
    assert_eq!(flags, vec![(0x196, 8, true), (0x199, 8, true)]);
}

/// A CLEAR inside the window is an arm with `clears` up, beside the SET:
/// `jouine`'s Cort cutscene reads `55 15 · 66 45 · 3E FF 15`.
#[test]
fn battle_entry_arm_takes_a_clear_in_the_window() {
    let (mf, man) = man_with_placement_script(&[0x55, 0x15, 0x66, 0x45, 0x3E, 0xFF, 0x15, 0x21]);
    let arms = walk_battle_entry_arms(&mf, &man);
    let flags: Vec<(u16, u8, bool)> = arms.iter().map(|a| (a.flag, a.row, a.clears)).collect();
    assert_eq!(flags, vec![(0x515, 0x15, false), (0x645, 0x15, true)]);
}

/// The `op0 < 100` form of `0x3E` is the same battle entry as `3E FF`: the
/// handler falls into one arm for both and reads only the row. `town0b`'s
/// Gimard talk records carry it as `53 0C . 3E 00 02`.
#[test]
fn battle_entry_arm_pairs_through_the_low_op0_entry_form() {
    let (mf, man) =
        man_with_placement_script(&[0x4A, 0x10, 0x00, 0x53, 0x0C, 0x3E, 0x00, 0x02, 0x21]);
    let arms = walk_battle_entry_arms(&mf, &man);
    let flags: Vec<(u16, u8)> = arms.iter().map(|a| (a.flag, a.row)).collect();
    assert_eq!(flags, vec![(0x30C, 2)]);
}

/// A fight's record raises flags far ahead of its entry op (`korb3`'s Gaza
/// record sets `0x41D` a cutscene before `3E FF 0F`): each flag whose last
/// write ahead of the op is a SET is listed, one set and cleared again is not,
/// and nothing past the op counts.
#[test]
fn battle_record_flag_sets_take_the_record_s_earlier_sets() {
    let mut script = vec![0x54, 0x1D, 0x50, 0x0B];
    script.resize(script.len() + BATTLE_ENTRY_ARM_WINDOW + 2, 0x25); // Nops
    script.extend_from_slice(&[0x60, 0x0B, 0x3E, 0xFF, 0x0F, 0x51, 0x96, 0x21]);
    let (mf, man) = man_with_placement_script(&script);
    let sets: Vec<(u16, u8)> = walk_battle_record_flag_sets(&mf, &man)
        .iter()
        .map(|a| (a.flag, a.row))
        .collect();
    assert_eq!(sets, vec![(0x41D, 0x0F)]);
}

/// A record the scene-entry script spawns is not read: `town0b`'s entry
/// spawns its arrival cutscene `P2[26]` while `0x307` is down, and that
/// record's own first op raises `0x307`.
#[test]
fn battle_record_flag_sets_skip_a_record_the_entry_spawns() {
    let script = [
        0x53, 0x07, 0x25, 0x25, 0x25, 0x25, 0x25, 0x3E, 0x00, 0x02, 0x21,
    ];
    // `44 01`: spawn flat record 1, the placement record.
    let (mf, man) = man_with_entry_and_placement(&[0x44, 0x01, 0x21], &script);
    assert!(walk_battle_record_flag_sets(&mf, &man).is_empty());
    let (mf, man) = man_with_placement_script(&script);
    assert_eq!(walk_battle_record_flag_sets(&mf, &man).len(), 1);
}

/// `koin1`'s course pick: `55 09`, the course flag up, the other two down,
/// then the dome door `3E 69`. A jump ends the run, so the SET ahead of it
/// is not the door's.
#[test]
fn minigame_door_flag_sets_take_the_run_into_the_door() {
    let (mf, man) = man_with_placement_script(&[
        0x55, 0x99, 0x26, 0x02, 0x00, // SET 0x599, JmpRel +2 (ends the run)
        0x55, 0x09, 0x55, 0x36, 0x65, 0x37, 0x65, 0x38, 0x4A, 0x1E, 0x00, // the arm
        0x3E, 0x69, 0x00, 0x00, 0x00, 0x00, 0x21,
    ]);
    assert_eq!(
        walk_minigame_door_flag_sets(&mf, &man),
        vec![(0x69, 0x509), (0x69, 0x536)]
    );
}

// ---- developer flag-menu arms (`debug_flag_menu_arm`) ----

/// The shipped two-option toggle: the picker's last label, the `0x21` stop,
/// then `Set <flag> / JmpRel` and `Clear <same flag> / JmpRel`. Byte-for-byte
/// the `keikoku` / `suimon` / `town0b` / `town0c` `0x142` arms and the
/// `doman` P1[2] / `kor5` P1[22] / `jou` P1[6] arms of `0x370` / `0x44D`.
#[test]
fn a_set_clear_toggle_pair_reads_as_a_debug_menu_arm() {
    let mut body = Vec::new();
    body.extend_from_slice(b"\x1fOn\x00\x1fOff\x00\x1fExit\x00");
    body.extend_from_slice(&[0x21]);
    let set_pc = body.len();
    body.extend_from_slice(&[0x51, 0x42, 0x26, 0x07, 0x00]);
    let clear_pc = body.len();
    body.extend_from_slice(&[0x61, 0x42, 0x26, 0x02, 0x00]);
    body.extend_from_slice(b"\x1fThe thick Mist\x00");
    assert!(debug_flag_menu_arm(&body, set_pc), "the ON arm");
    assert!(debug_flag_menu_arm(&body, clear_pc), "the OFF arm");
}

/// `map01` P1[2]'s shape: a "Clear all flags" picker whose arms are single
/// flag ops with **backward** jumps, four in a row.
#[test]
fn a_backward_jumping_flag_ladder_reads_as_a_debug_menu_arm() {
    let mut body = Vec::new();
    body.extend_from_slice(b"\x1fClear all flags\x00");
    body.extend_from_slice(&[0x21, 0x21, 0x26, 0xAD, 0xFD]);
    let first = body.len();
    for (op, operand) in [(0x51u8, 0x41u8), (0x51, 0x42), (0x52, 0xFA), (0x51, 0x9A)] {
        body.extend_from_slice(&[op, operand, 0x26, 0xF8, 0xFF]);
    }
    assert!(debug_flag_menu_arm(&body, first), "the first ladder arm");
    assert!(debug_flag_menu_arm(&body, first + 5), "the second");
}

/// `geremi` P1[1]: the arms carry ordinary ops between the flag writes - an
/// `0x39` in the "Set all flags" arm, a `4C 52` `TAKE_ITEM` in the "Clear"
/// one - so the block can only be walked with the decoder's own widths.
#[test]
fn a_menu_arm_carrying_ordinary_ops_still_reads_as_one() {
    let mut body = Vec::new();
    body.extend_from_slice(b"\x1fSet all flags\x00\x1fClear\x00\x1fExit\x00");
    body.extend_from_slice(&[0x21]);
    let set_pc = body.len();
    body.extend_from_slice(&[
        0x51, 0xBE, 0x51, 0xC9, 0x51, 0xC7, 0x51, 0xBF, 0x39, 0x6A, 0x51, 0xC0, 0x26, 0xE1, 0xFE,
    ]);
    let clear_pc = body.len();
    body.extend_from_slice(&[
        0x61, 0xBE, 0x61, 0xC9, 0x4C, 0x52, 0x6A, 0x61, 0xC0, 0x26, 0xC6, 0xFE,
    ]);
    assert!(debug_flag_menu_arm(&body, set_pc), "the Set-all arm");
    assert!(debug_flag_menu_arm(&body, clear_pc), "the Clear arm");
}

/// A story writer is **not** a menu arm even when it loops back to its own
/// gate test: `doman` P1[15]'s `53 70 21 26 FA CF` is one arm, and one arm is
/// a beat. The `rikuroa` P2[50] post-victory latch (`51 42 62 89` followed by
/// choreography, no jump) is not an arm at all.
#[test]
fn a_lone_set_then_jump_is_not_a_debug_menu_arm() {
    // doman P1[15]: no option-label list, so no picker head to anchor on.
    let mut body = vec![0x4C, 0xCD];
    let set_pc = body.len();
    body.extend_from_slice(&[0x53, 0x70, 0x21, 0x26, 0xFA, 0xCF]);
    body.extend_from_slice(b"\x1fDr. Usha: Do \x00");
    assert!(!debug_flag_menu_arm(&body, set_pc));

    // rikuroa P2[50]: SET, CLEAR, then a cross-context actor command.
    let body2 = [0x51u8, 0x42, 0x62, 0x89, 0xB2, 0x16, 0x1D, 0xCC, 0x16];
    assert!(!debug_flag_menu_arm(&body2, 0));
}

/// `son` P1[22]: the talk body opens `21`, a `Test / Test / JmpRel`
/// dispatch, then `SET 0x3A2 / 44 2D / 21 / JmpRel`. The `21` follows a
/// `JmpRel`'s high `00`, which looks like a label terminator; the tests are
/// the arm's gate, so the lone `SET` arm is a story writer.
#[test]
fn a_gate_test_ahead_of_a_set_is_not_a_debug_menu_arm() {
    let body = [
        0x26, 0x02, 0x00, 0x21, 0x73, 0x80, 0x5B, 0x00, 0x73, 0xA2, 0x0D, 0x00, 0x26, 0x02, 0x00,
        0x53, 0xA2, 0x44, 0x2D, 0x21, 0x26, 0x43, 0x02,
    ];
    assert!(!debug_flag_menu_arm(&body, 15));
}

/// A talk proxy's box test of the player (`ropeway` `P1[22]`'s section): the
/// hand-off runs from inside the tiles and nowhere else.
#[test]
fn a_talk_proxy_tests_the_player_before_it_hands_off() {
    let entry = [0x21];
    // `B1 01 08`: flat id 1 is partition 1's record 1 (no objects here), so
    // the proxy names record 2.
    let proxy = [
        0x25, 0x21, // the spawn section
        0xCD, 0xF8, 5, 113, 11, 114, 0x05, 0x00, // outside -> the 0x21
        0xB1, 0x02, 0x08, 0x21, 0x26, 0xF3, 0xFF,
    ];
    let (mut mf, mut man) = man_with_entry_and_placement(&entry, &proxy);
    let off2 = (man.len() - mf.data_region_offset) as u32;
    man.extend_from_slice(&[0x00, 0x05, 0x00, 0x03, 0x04, 0x21]);
    mf.partitions[1].push(off2);
    let p = mf.actor_placements(&man);
    let t = placement_talk_proxy(&mf, &man, &p[0]).expect("a proxy");
    assert_eq!(t.target, 2);
    let gate = t.gate.expect("tested");
    assert!(gate.hands_off(|_| false, (5, 113)));
    assert!(gate.hands_off(|_| false, (11, 114)));
    assert!(!gate.hands_off(|_| true, (9, 115)), "south of the box");
    assert!(!gate.hands_off(|_| true, (4, 113)), "west of it");
}

/// The same section behind a story flag (`75 AB <skip>`): the test jumps
/// while the flag is set.
#[test]
fn a_talk_proxy_reads_the_story_flag_it_names() {
    let gated = [
        0x25, 0x21, 0x75, 0xAB, 0x05, 0x00, 0xB1, 0x02, 0x08, 0x21, 0x26, 0xF6, 0xFF,
    ];
    let open = [0x25, 0x21, 0xB1, 0x02, 0x08, 0x21, 0x26, 0xFB, 0xFF];
    let read = |script: &[u8]| {
        let (mut mf, mut man) = man_with_entry_and_placement(&[0x21], script);
        let off2 = (man.len() - mf.data_region_offset) as u32;
        man.extend_from_slice(&[0x00, 0x05, 0x00, 0x03, 0x04, 0x21]);
        mf.partitions[1].push(off2);
        let p = mf.actor_placements(&man);
        placement_talk_proxy(&mf, &man, &p[0]).expect("a proxy")
    };
    let gate = read(&gated).gate.expect("tested");
    assert!(gate.hands_off(|_| false, (0, 0)), "clear: the talk runs");
    assert!(
        !gate.hands_off(|idx| idx == 0x5AB, (0, 0)),
        "set: it does not"
    );
    assert_eq!(read(&open).gate, None);
}

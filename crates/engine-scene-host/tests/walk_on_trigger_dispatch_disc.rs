//! Disc-gated: the per-frame **walk-on tile-trigger dispatch** - the retail
//! field loop's tile compare (`FUN_801D1EC4` -> `FUN_801D5630` ->
//! `FUN_8003BDE0`) that makes scene exits and walk-on story beats work
//! during free-roam.
//!
//! Covers the full New-Game journey that used to soft-lock: the prologue
//! hand-off into `town01`, naming, then free-roam where
//!
//! 1. walking onto the post-naming story-beat trigger band spawns its
//!    partition-2 record (its C2 gate reads the flag the opening timeline
//!    set through the field VM's system-flag bank - one store, not two);
//! 2. walking into a house door (a gate-0 tile trigger binding a
//!    partition-0 ＩＮ/ＯＵＴ record) teleports the player through it;
//! 3. walking onto the south-gate exit tiles spawns the partition-2 record
//!    whose `0x3F` leaves Rim Elm for the `map01` overworld, seating the
//!    player at the op's entry tile.
//!
//! Structural assertions only (tiles, coords, mode) - no Sony bytes.
//! Skip-passes without `LEGAIA_DISC_BIN` / `extracted/` (CLAUDE.md
//! convention).

use legaia_engine_core::world::World;
use legaia_engine_menus::name_entry::NameEntryInput;
use legaia_engine_save_state::WorldSaveState;
use legaia_engine_scene_host::scene_host::{SceneHost, SceneTickEvent};
use std::path::PathBuf;

fn extracted_dir() -> Option<PathBuf> {
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

fn open_host() -> Option<SceneHost> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    let extracted = extracted_dir().or_else(|| {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        None
    })?;
    Some(SceneHost::open_extracted(&extracted).expect("open SceneHost"))
}

/// Teleport the player actor to a tile centre (the walk-on dispatch keys off
/// position, so a direct seat exercises the tile-crossing compare).
fn seat_at_tile(world: &mut World, tile_x: i16, tile_z: i16) {
    let slot = world.player_actor_slot.expect("player installed") as usize;
    world.actors[slot].move_state.world_x = tile_x * 128 + 0x40;
    world.actors[slot].move_state.world_z = tile_z * 128 + 0x40;
}

/// Run the `town01` opening to free-roam: prologue hand-off entry, tick to
/// the name-entry park, commit a name, tick the timeline to completion.
fn run_opening_to_freeroam(host: &mut SceneHost) {
    host.world.cutscene.entering_town01_opening = true;
    host.enter_field_scene(legaia_game_tables::new_game::OPENING_SCENE, 0)
        .expect("enter town01");
    let mut ticks = 0u32;
    while !host.world.name_entry_active() && ticks < 4000 {
        host.world.tick();
        ticks += 1;
    }
    assert!(host.world.name_entry_active(), "name entry opens");
    // Type one glyph, go to End; the confirm opens on No (retail), so Up
    // moves the hand to Yes before the committing confirm.
    host.world.party.name_entry.as_mut().unwrap().cursor = 0;
    host.world.step_name_entry(NameEntryInput {
        confirm: true,
        ..Default::default()
    });
    host.world.party.name_entry.as_mut().unwrap().cursor =
        legaia_engine_menus::name_entry::CONTROL_ANCHORS[2];
    host.world.step_name_entry(NameEntryInput {
        confirm: true,
        ..Default::default()
    });
    // The call after the Select press reads no pad (retail's state 2).
    host.world.step_name_entry(NameEntryInput::default());
    host.world.step_name_entry(NameEntryInput {
        up: true,
        ..Default::default()
    });
    host.world.step_name_entry(NameEntryInput {
        confirm: true,
        ..Default::default()
    });
    let mut more = 0u32;
    while host.world.cutscene.timeline.is_some() && more < 12000 {
        tick_pressing_through_dialogs(&mut host.world, more);
        more += 1;
    }
    assert!(
        host.world.cutscene.timeline.is_none(),
        "opening timeline completes"
    );
}

/// The gate-flag store is unified: the opening timeline's flag writes (the
/// field VM's 0x50/0x60/0x70 system-flag bank, retail `DAT_80085758`) are
/// the same bits the partition-2 record dispatcher gates on.
#[test]
fn opening_flags_reach_the_p2_gate_check() {
    let Some(mut host) = open_host() else {
        return;
    };
    run_opening_to_freeroam(&mut host);
    // town01's opening record (P2[3]) lists flag 0x225 (= 549) in its C1
    // one-shot gate and sets it during execution.
    assert!(
        host.world.system_flag_test(549),
        "the opening timeline set its one-shot flag in the system bank"
    );
    assert!(
        host.world.p2_gate_flag_set(549),
        "the P2 gate check reads the same store the VM wrote"
    );
}

/// After naming, walking onto the story-beat trigger band spawns its
/// partition-2 record: the C2 gate (flag 549) passes, the beat plays, and
/// its own C1 one-shot flag (550) is set by execution - the progression
/// that used to dead-end.
#[test]
fn post_naming_story_beat_spawns_on_walk_on() {
    let Some(mut host) = open_host() else {
        return;
    };
    run_opening_to_freeroam(&mut host);
    assert!(!host.world.p2_gate_flag_set(550), "beat not yet played");
    // The (18..=22, 24..=26) trigger band south of the opening's rest
    // position references the post-naming record (P2[4], C1=[550] C2=[549]).
    seat_at_tile(&mut host.world, 20, 26);
    for _ in 0..3 {
        host.tick().expect("tick");
    }
    assert!(
        host.world.cutscene_timeline_active(),
        "walking onto the trigger band spawns the post-naming beat"
    );
    // The beat is the Mei conversation: its inline `0x1F` dialog boxes park
    // the timeline until the player confirms, so mash confirm on alternate
    // ticks (edge-triggered input) while it plays out. The timeline completes
    // at the record's resident loop-back (choreography wrapped), well under
    // the anti-hang frame cap. While it plays, trace Mei (placement 34,
    // channel 0x46) and the player: the record's cross-context walk-to-tile
    // yields must actually WALK them - `C7 46 11 1A 33` brings Mei from her
    // door seat (17,29) to the conversation tile (17,26) = (2240, 3392), and
    // `C7 F8 12 1A 33` walks the player to (18,26) = (2368, 3392), the beat's
    // camera focus. Dropping those walks left Mei standing outside the
    // conversation frame for the whole beat (the "Mei is invisible" report).
    let mut n = 0u32;
    let mut mei_positions: Vec<(i16, i16)> = Vec::new();
    while host.world.cutscene_timeline_active() && n < 20000 {
        let pad = if n.is_multiple_of(2) {
            legaia_engine_system::input::PadButton::Cross.mask()
        } else {
            0
        };
        host.world.set_pad(pad);
        host.tick().expect("tick");
        n += 1;
        if let Some(&p) = host.world.npcs.positions.get(&34)
            && mei_positions.last() != Some(&p)
        {
            mei_positions.push(p);
        }
    }
    host.world.set_pad(0);
    assert!(
        n < 5000,
        "the beat completes naturally (ticked {n}; the walk playouts add \
         ~2s to the pre-walk pacing, still far under the lock cap)"
    );
    let conversation_seat = (17i16 * 128 + 0x40, 26i16 * 128 + 0x40);
    assert!(
        mei_positions.contains(&conversation_seat),
        "the `C7 46` walk-to-tile playout brings Mei to the conversation \
         tile (17,26); observed path: {mei_positions:?}"
    );
    assert!(
        mei_positions
            .iter()
            .any(|&(x, z)| x == 2240 && z > conversation_seat.1 && z < 3776),
        "Mei WALKS in (intermediate positions between her door seat and the \
         conversation tile), not a single-op teleport; observed: {mei_positions:?}"
    );
    {
        let slot = host.world.player_actor_slot.expect("player") as usize;
        let ms = &host.world.actors[slot].move_state;
        assert_eq!(
            (ms.world_x, ms.world_z),
            (18 * 128 + 0x40, 26 * 128 + 0x40),
            "the `C7 F8` walk-to-tile playout walks the player to the beat's \
             camera-focus tile (18,26)"
        );
    }
    assert!(
        host.world.p2_gate_flag_set(550),
        "the beat set its one-shot flag by execution (no re-fire)"
    );
    // Dinner-chain coherence: P2[4] latches 550, but 551 (the dinner beat-2
    // latch, set by P2[5]) stays clear here - P2[5] is a later story beat with
    // no walk-on trigger of its own, so this is the pre-dinner state. The point
    // is that the timeline's `0x50` SET ops DO land in the system bank (550
    // proves it); 551 is simply a beat that has not run yet.
    assert!(
        !host.world.p2_gate_flag_set(551),
        "551 is a later dinner beat (P2[5]); it stays unset in the pre-dinner state"
    );
    // Standing on the band again does not re-spawn: the C1 gate blocks.
    seat_at_tile(&mut host.world, 20, 20);
    for _ in 0..2 {
        host.tick().expect("tick");
    }
    seat_at_tile(&mut host.world, 20, 26);
    for _ in 0..3 {
        host.tick().expect("tick");
    }
    assert!(
        !host.world.cutscene_timeline_active(),
        "the one-shot C1 gate blocks a re-fire"
    );
}

/// Walking onto Rim Elm's south-gate exit tiles leaves for the overworld:
/// the gate-1 trigger spawns P2[0], whose `0x3F` names `map01` and seats
/// the arrival at the op's entry tile (0x60, 0x19).
#[test]
fn town01_exit_tiles_leave_for_the_overworld() {
    let Some(mut host) = open_host() else {
        return;
    };
    host.enter_field_scene("town01", 0).expect("enter town01");
    // Settle at the cold spawn (no trigger there).
    for _ in 0..5 {
        if let SceneTickEvent::SceneEntered { name } = host.tick().expect("tick") {
            panic!("unexpected early transition to {name}")
        }
    }
    seat_at_tile(&mut host.world, 25, 46);
    let mut entered = None;
    for _ in 0..120 {
        if let SceneTickEvent::SceneEntered { name } = host.tick().expect("tick") {
            entered = Some(name);
            break;
        }
    }
    assert_eq!(
        entered.as_deref(),
        Some("map01"),
        "the south-gate trigger's 0x3F record leaves for the overworld"
    );
    let slot = host.world.player_actor_slot.unwrap() as usize;
    let ms = &host.world.actors[slot].move_state;
    assert_eq!(
        ((ms.world_x - 0x40) >> 7, (ms.world_z - 0x40) >> 7),
        (0x60, 0x19),
        "arrival seats the player at the op-0x3F entry tile"
    );
    assert_eq!(
        host.world.mode,
        legaia_engine_mode::mode::SceneMode::WorldMap,
        "map01 routes through the world-map entry"
    );
}

/// House doors: a gate-0 tile trigger binds a MAN record as a touch object;
/// walking into the door teleports the player to the paired endpoint (the
/// record's cross-context player MOVE_TO).
///
/// The bind sits at the door **object's** contact-box centre (`FUN_801CFC40`),
/// resolved through the `.MAP` object layer (`FUN_8003A55C`). The gate-0
/// kind-1 trigger tile is only the record lookup key - it is routinely a
/// collision wall, so binding there was unreachable.
#[test]
fn house_door_binds_teleport_on_contact() {
    let Some(mut host) = open_host() else {
        return;
    };
    host.enter_field_scene("town01", 0).expect("enter town01");
    // Mei's-house ＩＮ door: object contact centre (2240, 3728), interior
    // landing (12480, 6976) = tile (97, 54).
    let bind = host
        .world
        .props
        .walk_touch
        .iter()
        .find(|(s, _)| **s >= World::TRIGGER_WALK_TOUCH_SLOT_BASE)
        .map(|(_, &(pos, event))| (pos, event));
    assert!(bind.is_some(), "town01 installs gate-0 door binds");
    let doorway = (2240i16, 3728i16);
    let target = host
        .world
        .props
        .walk_touch
        .values()
        .find_map(|&((wx, wz), event)| {
            if (wx, wz) != doorway {
                return None;
            }
            match event {
                legaia_engine_field::man_field_scripts::WalkTouchEvent::PlayerMoveTo {
                    world_x,
                    world_z,
                    ..
                } => Some((world_x, world_z)),
                _ => None,
            }
        });
    assert_eq!(
        target,
        Some((12480, 6976)),
        "the Mei's-house door bind decodes the pinned interior landing"
    );
    // Pad-walk into the doorway. The contact resumes the door object's own
    // record (`FUN_801D5B5C`): it washes the screen white (`34 01 FF FF FF
    // 30`), waits out the fade (`4A 30`, `4A 0C`), and only then makes the
    // jump with its own `A3 F8 19 1B`.
    for _ in 0..3 {
        host.tick().expect("tick");
    }
    let slot = host.world.player_actor_slot.unwrap() as usize;
    host.world.actors[slot].move_state.world_x = doorway.0;
    host.world.actors[slot].move_state.world_z = doorway.1 - 200;
    host.world
        .set_pad(legaia_engine_system::input::PadButton::Up.mask());
    let mut touched = None;
    let mut landed = None;
    for f in 0..240 {
        host.tick().expect("tick");
        if touched.is_none()
            && host
                .world
                .dialog
                .inline
                .as_ref()
                .is_some_and(|i| i.prop_anchor.is_some())
        {
            touched = Some(f);
        }
        let ms = &host.world.actors[slot].move_state;
        if (ms.world_x, ms.world_z) == (12480, 6976) {
            landed = Some(f);
            break;
        }
    }
    host.world.set_pad(0);
    eprintln!("[town01] touch at {touched:?}, landing at {landed:?}");
    let (Some(touched), Some(landed)) = (touched, landed) else {
        panic!("walking into the door lands at the interior tile (touch {touched:?})");
    };
    assert!(
        landed - touched >= 48,
        "the jump waits out the record's white fade ({touched} -> {landed})"
    );
}

/// Ambient walk-on records - fog-config / flag-reset parks with empty gates
/// (town01 P2[21]/P2[22] at the north-path tiles, P2[16] at the well row) -
/// complete within a tick: the record does its writes and parks in a
/// `Nop`+`JmpRel`-to-self spin that retail leaves spinning as a parallel
/// context. They must never lock the player (the pre-fix symptom: ~20 s of
/// frozen controls + camera grab on every crossing, read in play-testing as
/// "the opening scene fired again in odd places near doors").
#[test]
fn ambient_records_never_lock_the_player() {
    let Some(mut host) = open_host() else {
        return;
    };
    host.enter_field_scene("town01", 0).expect("enter town01");
    for _ in 0..3 {
        host.tick().expect("tick");
    }
    for (tx, tz) in [(14i16, 8i16), (97, 11), (14, 11)] {
        seat_at_tile(&mut host.world, tx, tz);
        for _ in 0..3 {
            host.tick().expect("tick");
        }
        assert!(
            !host.world.cutscene_timeline_active(),
            "ambient record at ({tx},{tz}) must complete without locking the player"
        );
        // Step off so the next crossing re-arms the tile compare.
        seat_at_tile(&mut host.world, 20, 20);
        host.tick().expect("tick");
    }
}

/// Gate/progression flags survive a full save/load round trip: `save_full`
/// mirrors the system bank into the story-flag window at `+0x158` (the
/// retail RAM overlap) and `load_full` seeds it back. Disc-free.
///
/// The three town01 dinner-latch flags are the fixture: 549 (opening one-shot),
/// 550 (dinner beat 1 latch, set by P2[4]'s `0x50` op), and 551 (dinner beat 2
/// latch, set by P2[5]). Each is a one-shot latch that, once a completed
/// timeline sets it, must persist so the beat never re-fires - including across
/// a save. 552 is an unset control (the chain's next slot is not latched here),
/// keeping the negative assertion non-vacuous.
#[test]
fn gate_flags_survive_save_roundtrip() {
    let mut world = World::new();
    world.system_flag_set(549);
    world.system_flag_set(550);
    world.system_flag_set(551);
    let sf = world.save_full();
    let mut reloaded = World::new();
    reloaded.load_full(sf);
    assert!(reloaded.p2_gate_flag_set(549));
    assert!(reloaded.p2_gate_flag_set(550));
    assert!(
        reloaded.p2_gate_flag_set(551),
        "the dinner beat-2 latch (551) survives a save so the beat stays played"
    );
    assert!(
        !reloaded.p2_gate_flag_set(552),
        "an unset chain flag stays clear across the round trip (control)"
    );
}

/// Press confirm on alternate ticks while the timeline is parked on an inline
/// dialog box - what a player does, and what a headless run cannot do by
/// itself. Retail's opening parks on the elder's first line after naming; the
/// anti-hang cap used to skip the whole conversation instead, which is not a
/// completion, it is a hang recovery.
fn tick_pressing_through_dialogs(world: &mut legaia_engine_core::world::World, tick: u32) {
    let parked = world
        .cutscene
        .timeline
        .as_ref()
        .is_some_and(|t| t.dialog.is_some());
    if parked && tick.is_multiple_of(2) {
        world.set_pad(legaia_engine_system::input::PadButton::Cross.mask());
    } else {
        world.set_pad(0);
    }
    world.tick();
}

/// A walk-on record that raises the re-poll bit (`2E 13`, scratchpad
/// `0x1F800394 & 0x80000`) is re-run every game frame the player stays on its
/// tile (`FUN_801D1EC4` `0x801D2090..0x801D20F8`), which is how Rim Elm's
/// "stand here and press" beats read the pad: `town01` P2[12] at `(30,19)`
/// sets the bit, tests the held d-pad for Down (`42 01 00 ..`, compass
/// entry 0 of `0x801F28D0`), and on a match clears it (`2F 13`) and runs
/// its beat. Fired on the crossing only, the poll would run once - with
/// nothing held - and a later press on the tile would never be seen.
#[test]
fn a_repoll_record_reruns_until_the_press() {
    let Some(mut host) = open_host() else {
        return;
    };
    host.enter_field_scene("town01", 0).expect("enter town01");
    for _ in 0..5 {
        host.tick().expect("tick");
    }
    let repoll = legaia_engine_core::world::WALK_ON_REPOLL_FLAG;
    seat_at_tile(&mut host.world, 30, 19);
    for _ in 0..4 {
        host.tick().expect("tick");
    }
    assert_ne!(
        host.world.flags.story_flags & repoll,
        0,
        "the poll record raised the re-poll bit on the crossing"
    );
    // Stand and wait: the bit stays up while nothing is pressed.
    for _ in 0..20 {
        host.tick().expect("tick");
    }
    assert_ne!(host.world.flags.story_flags & repoll, 0);
    // Each game frame spawns, steps and ends the record, so none stands
    // between frames to hold the player.
    for _ in 0..4 {
        host.tick().expect("tick");
        assert!(host.world.cutscene.timeline.is_none());
        assert!(!host.world.script_context_engages_player());
    }
    assert!(
        host.repoll_record()
            .is_some_and(|bc| bc.windows(3).any(|op| op == [0x42, 0x01, 0x00])),
        "the tile's record polls the pad for Down"
    );
    // Hold Down on the tile: the next re-run sees it, clears the bit and
    // runs the beat. The seat is re-pinned each tick so the held d-pad
    // cannot walk the player off the tile first.
    let slot = host.world.player_actor_slot.expect("player") as usize;
    let seat = (
        host.world.actors[slot].move_state.world_x,
        host.world.actors[slot].move_state.world_z,
    );
    let mut cleared = false;
    for _ in 0..10 {
        host.world
            .set_pad(legaia_engine_system::input::PadButton::Down.mask());
        host.tick().expect("tick");
        host.world.actors[slot].move_state.world_x = seat.0;
        host.world.actors[slot].move_state.world_z = seat.1;
        if host.world.flags.story_flags & repoll == 0 {
            cleared = true;
            break;
        }
    }
    host.world.set_pad(0);
    assert!(
        cleared,
        "a press while standing on the tile reaches the re-run record"
    );
    eprintln!("[ok] town01 (30,19) re-poll record saw the Down press");
}

/// A crossing made while a spawned record holds the player is spent
/// (`FUN_801D1EC4`'s movement-disabled test, `0x801D214C..0x801D2158`, whose
/// failure branch stores the tile with no lookup). `taiku` P2[16] - Zora
/// Castle's post-boss cutscene, a concurrent helper P1[0] spawns on `0x393` -
/// walks the player onto `(16, 28)`, the walk-on tile of P2[15], whose only
/// act is to raise `0x393`. Dispatching there re-spawned P2[16] behind itself
/// and the cutscene never ended.
#[test]
fn a_crossing_under_a_running_helper_is_consumed() {
    const P2_15_TILE: (i16, i16) = (16, 28);
    let Some(mut host) = open_host() else {
        return;
    };
    host.enter_field_scene("taiku", 0).expect("enter taiku");
    for _ in 0..3 {
        host.tick().expect("tick");
    }
    // P2[15]'s C2 gate.
    host.world.system_flag_set(0x38F);
    let helpers = |host: &SceneHost| host.world.field_vm.helper_contexts.len();

    // Contrast: a free crossing dispatches P2[15], and its `0x393` spawns a
    // P2[16] helper through P1[0].
    seat_at_tile(&mut host.world, 20, 20);
    host.tick().expect("tick");
    assert_eq!(helpers(&host), 0, "nothing runs before the crossing");
    // The crossing lands on a vsync with no game frame, so P2[15] first runs
    // on the next game frame behind P1[0]'s pass, which has not seen its
    // `0x393` yet; the pass of the game frame after spawns P2[16].
    seat_at_tile(&mut host.world, P2_15_TILE.0, P2_15_TILE.1);
    for _ in 0..5 {
        host.tick().expect("tick");
    }
    assert!(
        helpers(&host) >= 1,
        "a free crossing of (16,28) runs P2[15] and P1[0] spawns P2[16]"
    );
    let running = helpers(&host);
    assert!(
        host.world.script_context_engages_player(),
        "the helper holds the player"
    );

    // Under the running helper, crossings are spent: stepping off and back
    // onto the tile spawns nothing more.
    // Each seat stands for a game frame (two vsyncs): a crossing is the
    // player tick's, compared once a frame (`FUN_801D1EC4` is called only
    // from the settle `FUN_801D1BA0`), so a seat a vsync long can fall
    // between two compares and never be crossed.
    for _ in 0..3 {
        seat_at_tile(&mut host.world, 20, 20);
        host.tick().expect("tick");
        host.tick().expect("tick");
        seat_at_tile(&mut host.world, P2_15_TILE.0, P2_15_TILE.1);
        host.tick().expect("tick");
        host.tick().expect("tick");
        assert!(
            !host.world.system_flag_test(0x393),
            "P2[15] must not run under the helper"
        );
        assert!(
            helpers(&host) <= running,
            "no second P2[16] behind the first ({} helpers)",
            helpers(&host)
        );
    }

    // The crossing was stored as "last": with the helper gone, standing on
    // the tile fires nothing - only a further crossing would.
    host.world.field_vm.helper_contexts.clear();
    for _ in 0..3 {
        host.tick().expect("tick");
    }
    assert_eq!(helpers(&host), 0, "standing on a spent tile fires nothing");
    eprintln!("[ran] taiku (16,28) crossing consumed under the P2[16] helper");
}

/// A crossing made while a script holds the player is **consumed**, not
/// deferred: retail's dispatcher stores the new tile and returns under the
/// `+0x10 & 0x80000` lock (`0x801D214C..0x801D2158` -> `0x801D2270`).
/// `rugi`'s warp pads are the case that needs it - P2[0] seats the player on
/// P2[1]'s pad at `(28, 106)`, whose record seats it back on P2[0]'s. When the
/// port deferred the compare to the first free frame, the landing pad fired
/// the moment the warp let go and the player bounced between the two pads
/// for good.
#[test]
fn a_scripted_teleport_onto_a_trigger_tile_does_not_fire_it() {
    let Some(mut host) = open_host() else {
        return;
    };
    host.enter_field_scene("rugi", 0).expect("enter rugi");
    for _ in 0..600 {
        host.tick().expect("tick");
    }
    assert!(
        !host.world.cutscene_timeline_active(),
        "rugi's entry settles"
    );
    // Step onto P2[0]'s pad from the tile beside it.
    seat_at_tile(&mut host.world, 33, 91);
    host.tick().expect("tick");
    seat_at_tile(&mut host.world, 34, 91);
    let mut spawned = false;
    for _ in 0..4 {
        host.tick().expect("tick");
        spawned |= host.world.cutscene_timeline_active();
    }
    assert!(spawned, "the pad at (34, 91) spawns its warp record");
    let mut ticks = 0;
    while host.world.cutscene_timeline_active() && ticks < 3000 {
        host.tick().expect("tick");
        ticks += 1;
    }
    assert!(
        !host.world.cutscene_timeline_active(),
        "the warp record finishes"
    );
    let slot = host.world.player_actor_slot.expect("player") as usize;
    let ms = &host.world.actors[slot].move_state;
    let landed = (ms.world_x >> 7, ms.world_z >> 7);
    assert_eq!(
        landed,
        (28, 106),
        "the warp seats the player on P2[1]'s pad"
    );
    // Standing still on the landing pad fires nothing.
    for _ in 0..300 {
        host.tick().expect("tick");
        assert!(
            !host.world.cutscene_timeline_active(),
            "the landing pad must not fire until the player steps onto it"
        );
    }
}

/// A committed battle holds the tile compare: between a `3E FF` and the
/// fight, retail's intro overlay sits over the field overlay's head (frame
/// pump and dispatcher included), so a trigger tile the player stands on
/// fires nothing. `chitei2` P2[13] ends on `3E FF 0D`; when the compare kept
/// running through the intro, a door stepped on in that window spawned its
/// record and carried the player out of the scene before the fight began.
#[test]
fn a_committed_battle_holds_the_tile_compare() {
    let Some(mut host) = open_host() else {
        return;
    };
    host.enter_field_scene("town01", 0).expect("enter town01");
    for _ in 0..5 {
        host.tick().expect("tick");
    }
    assert!(
        host.world.trigger_scripted_battle(4),
        "town01 row 4 is a registered formation"
    );
    // The south-gate exit tile, which leaves for map01 when free.
    seat_at_tile(&mut host.world, 25, 46);
    for _ in 0..60 {
        if let SceneTickEvent::SceneEntered { name } = host.tick().expect("tick") {
            panic!("the exit fired under a committed battle (entered {name})");
        }
        assert!(
            host.world.field_scripts_held_for_battle(),
            "the fight stays committed through its intro"
        );
        assert!(
            !host.world.cutscene_timeline_active(),
            "no walk-on record spawns during the intro"
        );
    }
}

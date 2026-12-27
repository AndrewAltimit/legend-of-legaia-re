//! Disc-gated: the place-name banner end to end.
//!
//! `FUN_8003AEB0`'s tail seats a `4C E1` text balloon carrying the scene MAN's
//! section-2 name when system flag 2 is armed, and clears the flag either way
//! (`legaia_engine_scene_host::place_name_banner`). This drives the real loader path,
//! `SceneHost::load_scene`, over every CDNAME scene with the flag armed and
//! asserts the balloon carries exactly the section-2 bytes, then pins the
//! disarmed case and pins which scene scripts raise the flag: the three
//! kingdom (world-map) MANs, plus one more.
//!
//! Skip-passes without disc data / extracted assets (CLAUDE.md convention).

use std::path::PathBuf;

use legaia_engine_field::man_field_scripts::{FlagBank, walk_partition_gflag_sites};
use legaia_engine_field::world_map_entity_config::WorldMapEntityConfig;
use legaia_engine_scene::scene::{ProtIndex, Scene};
use legaia_engine_scene_host::place_name_banner::{
    PLACE_NAME_BANNER_FLAG, man_scene_name_bytes, record_leading_flag_writes,
};
use legaia_engine_scene_host::scene_host::SceneHost;

fn extracted_dir() -> Option<PathBuf> {
    for p in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(p);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

#[test]
fn every_named_scene_announces_itself_when_the_flag_is_armed() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let mut host = SceneHost::open_extracted(&extracted).expect("open SceneHost");
    let index = ProtIndex::open_extracted(&extracted).expect("open ProtIndex");
    let cdname = legaia_prot::cdname::parse(&extracted.join("CDNAME.TXT")).expect("parse cdname");
    let mut scenes: Vec<String> = cdname.values().cloned().collect();
    scenes.sort();
    scenes.dedup();

    let (mut loaded, mut named, mut announced) = (0usize, 0usize, 0usize);
    let mut setters: Vec<String> = Vec::new();
    for scene in &scenes {
        host.world.system_flag_set(PLACE_NAME_BANNER_FLAG);
        host.world.cutscene.text_balloon = None;
        if host.load_scene(scene).is_err() {
            continue;
        }
        loaded += 1;
        assert!(
            !host.world.system_flag_test(PLACE_NAME_BANNER_FLAG),
            "{scene}: the loader clears flag 2 on every path"
        );
        let man = Scene::load(&index, scene)
            .ok()
            .and_then(|s| s.field_man_payload(&index).ok().flatten());
        let name = man.as_deref().map(man_scene_name_bytes).unwrap_or_default();
        match host.world.cutscene.text_balloon.as_ref() {
            Some(b) => {
                announced += 1;
                assert_eq!(b.text, name, "{scene}: the balloon is the section-2 name");
                assert!(!b.parent_link, "{scene}: the loader stores no parent link");
            }
            None => assert!(name.is_empty(), "{scene}: a named scene must announce"),
        }
        if !name.is_empty() {
            named += 1;
        }
        if let Some(man) = man.as_deref()
            && let Ok(mf) = legaia_scene_formats::man_section::parse(man)
        {
            let sets = (0..3)
                .flat_map(|p| walk_partition_gflag_sites(&mf, man, p))
                .filter(|s| {
                    s.set
                        && s.clean
                        && s.bank == FlagBank::System
                        && s.flag == PLACE_NAME_BANNER_FLAG
                })
                .count();
            if sets > 0 {
                setters.push(format!("{scene}x{sets}"));
            }
        }
    }
    eprintln!(
        "[ok] {loaded} scenes loaded, {named} named, {announced} announced; \
         flag-2 SET sites in {} scene MANs: {setters:?}",
        setters.len()
    );
    assert!(loaded > 50, "the corpus loaded");
    assert_eq!(named, announced, "every named scene announces, no other");
    assert!(named > 0, "non-vacuous: some scene carries a name");
    // Who arms it: the three kingdom (world-map) MANs, i.e. leaving the
    // overworld into a place announces the place.
    for kingdom in ["map01", "map02", "map03"] {
        assert!(
            setters
                .iter()
                .any(|s| s.starts_with(&format!("{kingdom}x"))),
            "{kingdom}'s scripts raise flag 2"
        );
    }

    // Disarmed: no balloon, and a live one is left alone.
    host.world.system_flag_clear(PLACE_NAME_BANNER_FLAG);
    host.world.cutscene.text_balloon = None;
    host.load_scene("town01").expect("town01");
    assert!(host.world.cutscene.text_balloon.is_none());
}

/// Walking off the overworld into Rim Elm announces it: the entrance record's
/// leading `50 02` is replayed by the transition drain
/// (`place_name_banner::record_leading_flag_writes`), and the destination's
/// MAN loader turns the flag into the banner.
#[test]
fn walking_into_rim_elm_from_the_overworld_raises_the_banner() {
    use legaia_engine_scene_host::scene_host::SceneTickEvent;
    use legaia_engine_system::input::PadButton;
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let mut host = SceneHost::open_extracted(&extracted).expect("open SceneHost");
    host.enter_world_map_scene("map01").expect("enter map01");
    for _ in 0..3 {
        host.tick().expect("tick");
    }
    assert!(!host.world.system_flag_test(PLACE_NAME_BANNER_FLAG));
    host.world.cutscene.text_balloon = None;
    // How many of map01's installed entrances announce their destination:
    // the ones whose opening flag operations raise flag 2.
    {
        let index = ProtIndex::open_extracted(&extracted).expect("open ProtIndex");
        let man = Scene::load(&index, "map01")
            .expect("map01")
            .field_man_payload(&index)
            .expect("man")
            .expect("map01 has a MAN");
        let mf = legaia_scene_formats::man_section::parse(&man).expect("walk map01");
        let (mut portals, mut announcing) = (0usize, 0usize);
        for c in &host.world.world_map.entity_configs {
            if let WorldMapEntityConfig::OverworldPortal { record, .. } = c {
                portals += 1;
                let writes = record_leading_flag_writes(&mf, &man, usize::from(*record), |i| {
                    host.world.system_flag_test(i)
                });
                if writes.contains(&(true, PLACE_NAME_BANNER_FLAG)) {
                    announcing += 1;
                }
            }
        }
        eprintln!("[ok] map01: {announcing} of {portals} installed entrances raise flag 2");
        assert!(announcing > 0, "non-vacuous");
    }
    // The Rim Elm entrance, one tile Z- of the exit's arrival seat (the same
    // walk `scene_round_trip_disc` pins the arrival of).
    let slot = host.world.player_actor_slot.expect("player installed") as usize;
    host.world.actors[slot].move_state.world_x = 0x60 * 128 + 0x40;
    host.world.actors[slot].move_state.world_z = 0x19 * 128 + 0x40;
    for _ in 0..2 {
        host.tick().expect("tick");
    }
    let mut entered = None;
    for _ in 0..600 {
        host.world.set_pad(PadButton::Down.mask());
        if let SceneTickEvent::SceneEntered { name } = host.tick().expect("tick") {
            entered = Some(name);
            break;
        }
    }
    host.world.set_pad(0);
    assert_eq!(
        entered.as_deref(),
        Some("town0c"),
        "the walk re-enters Rim Elm"
    );
    let index = ProtIndex::open_extracted(&extracted).expect("open ProtIndex");
    let man = Scene::load(&index, "town0c")
        .expect("town0c")
        .field_man_payload(&index)
        .expect("man")
        .expect("town0c has a MAN");
    let name = man_scene_name_bytes(&man);
    let balloon = host
        .world
        .cutscene
        .text_balloon
        .as_ref()
        .expect("the entrance record raised flag 2 and the loader seated the banner");
    assert_eq!(balloon.text, name);
    assert!(
        !host.world.system_flag_test(PLACE_NAME_BANNER_FLAG),
        "consumed"
    );
    eprintln!("[ok] town0c banner: {:?}", String::from_utf8_lossy(&name));
}

/// Enter `scene` with the plate armed and `flag` (the story flag its entry
/// script reads before it spawns the first-entry record) as given, and count
/// the ticks the plate stands.
fn plate_ticks(extracted: &std::path::Path, scene: &str, flag: Option<(u16, bool)>) -> usize {
    let mut host = SceneHost::open_extracted(extracted).expect("open SceneHost");
    host.world.system_flag_set(PLACE_NAME_BANNER_FLAG);
    match flag {
        Some((f, true)) => host.world.system_flag_set(f),
        Some((f, false)) => host.world.system_flag_clear(f),
        None => {}
    }
    host.enter_field_scene(scene, 0).expect("enter");
    assert!(
        host.world.cutscene.text_balloon.is_some(),
        "{scene}: the loader seats the plate"
    );
    let mut ticks = 0;
    while host.world.cutscene.text_balloon.is_some() && ticks < 600 {
        host.tick().expect("tick");
        ticks += 1;
    }
    ticks
}

/// A first entry whose record holds the player shows no plate; the same door
/// on a later visit does. The plate's handler tests the player's engaged bit
/// (`0x801DA848..0x801DA860`), and the script runner raises that bit for every
/// context it steps, whoever spawned it (`0x80039DB8..0x80039DD4`): these are
/// records the entry script's op `0x44` starts, not the modal timeline.
///
/// Filmed on retail, each door walked from the overworld (`kor` from
/// `korout`) with the flag clear and then set: Mt. Rikuroa, Drake Castle, Uru
/// Mais and the Sol Tower bridge each show the plate on the second visit only.
/// Rim Elm and Mt. Dhini have no such record and always show it.
#[test]
fn a_first_entry_record_hides_the_plate_and_a_later_visit_shows_it() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    // Retail's plate stands 0x78 vsyncs, part of it under the entry fade.
    const SHOWN: std::ops::RangeInclusive<usize> = 100..=600;
    for (scene, flag) in [
        ("rikuroa", 0x2FB),
        ("dolk2", 0x178),
        ("uru2", 0x39D),
        ("korout", 0x408),
    ] {
        let first = plate_ticks(&extracted, scene, Some((flag, false)));
        let again = plate_ticks(&extracted, scene, Some((flag, true)));
        eprintln!("[ok] {scene}: first entry {first} ticks, later visit {again}");
        assert!(first <= 6, "{scene}: gone before the fade lifts ({first})");
        assert!(SHOWN.contains(&again), "{scene}: shown in full ({again})");
    }
    for scene in ["town0c", "deene"] {
        let shown = plate_ticks(&extracted, scene, None);
        assert!(SHOWN.contains(&shown), "{scene}: shown in full ({shown})");
    }
}

/// Four of `map03`'s entrances choose their destination with a flag test and
/// a jump ahead of their `50 02`; the plate is armed on both arms.
#[test]
fn an_entrance_that_branches_first_still_arms_the_plate() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let index = ProtIndex::open_extracted(&extracted).expect("open ProtIndex");
    let man = Scene::load(&index, "map03")
        .expect("map03")
        .field_man_payload(&index)
        .expect("man")
        .expect("map03 has a MAN");
    let mf = legaia_scene_formats::man_section::parse(&man).expect("walk map03");
    for record in [2usize, 3, 5, 7] {
        let writes = record_leading_flag_writes(&mf, &man, record, |_| false);
        assert!(
            writes.contains(&(true, PLACE_NAME_BANNER_FLAG)),
            "P2[{record}]: {writes:?}"
        );
    }
    let taken = record_leading_flag_writes(&mf, &man, 3, |f| f == 0x378);
    assert!(taken.contains(&(true, PLACE_NAME_BANNER_FLAG)), "{taken:?}");
}

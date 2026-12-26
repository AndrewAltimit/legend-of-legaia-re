//! Disc-gated: what a door does to the field BGM, by sound-flag bit 2.
//!
//! Op-`0x35` sub-op `6` ("music not change") raises bit 2 of
//! `_DAT_8007B750`. The next field init (`FUN_801D6704`) then leaves the
//! field-BGM source sounding, and the swap poller `FUN_800243F0` latches the
//! entry script's start onto the loaded index without loading it
//! (`0x80024518..0x8002456C`), so the music the door brought plays on under
//! the new scene's track word. Without the bit the init closes the source
//! (`0x801D7154..0x801D7170`) and the poller loads the scene's track afresh.
//!
//! Sol's floors are the measured case: `kor4` starts `2045`, its rooms
//! `koin6` / `koin4` start `2041`, and every `kor4` door into them carries
//! sub-op `6`. The retail route walks `koin6_field_route_walk` /
//! `koin4_field_route_walk` hold `2045` sounding under the word `2041`.
//!
//! Skips (and passes) when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_scene_host::scene_host::{BgmDirector, SceneHost};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Call {
    Start(u16),
    Stop,
}

#[derive(Default)]
struct Calls(Vec<Call>);

impl BgmDirector for Calls {
    fn start(&mut self, id: u16, _bytes: &[u8]) {
        self.0.push(Call::Start(id));
    }
    fn start_owned_vab(&mut self, id: u16, _bytes: &[u8]) {
        self.0.push(Call::Start(id));
    }
    fn stop(&mut self) {
        self.0.push(Call::Stop);
    }
}

fn host() -> Option<SceneHost> {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return None;
    };
    Some(SceneHost::open_disc(&disc).expect("open disc"))
}

/// Run op `0x35` sub-op `6` through the field VM, as a door record does
/// before its scene change.
fn raise_music_not_change(host: &mut SceneHost) {
    host.world
        .load_field_script_at(vec![0x35, 0x00, 0x00, 0x06, 0x21], 0);
    host.world.step_field();
}

/// Enter `scene` through a door and route its first `frames` ticks.
fn enter(host: &mut SceneHost, scene: &str, frames: usize) -> Calls {
    host.set_entry_seat_tile(10, 10);
    host.enter_field_scene(scene, 0).expect("enter");
    let mut calls = Calls::default();
    for _ in 0..frames {
        let _ = host.tick();
        host.route_bgm_events(&mut calls).expect("route");
    }
    calls
}

#[test]
fn a_kept_door_plays_on_under_the_rooms_word() {
    let Some(mut host) = host() else { return };
    let calls = enter(&mut host, "kor4", 30);
    eprintln!("kor4: {:?}", calls.0);
    assert!(calls.0.contains(&Call::Start(2045)), "kor4 starts 2045");

    raise_music_not_change(&mut host);
    let calls = enter(&mut host, "koin6", 30);
    eprintln!("koin6 behind sub-op 6: {:?}", calls.0);
    assert!(
        calls.0.is_empty(),
        "bit 2: no stop, no load - 2045 plays on: {:?}",
        calls.0
    );
    assert_eq!(
        host.bgm_track_word,
        Some(2041),
        "the word takes the room's id"
    );
}

#[test]
fn a_plain_door_closes_the_score_and_loads_afresh() {
    let Some(mut host) = host() else { return };
    let _ = enter(&mut host, "kor4", 30);
    // Back into the same floor without sub-op 6: the same track restarts.
    let calls = enter(&mut host, "kor4", 30);
    eprintln!("kor4 again: {:?}", calls.0);
    assert_eq!(
        calls.0.first(),
        Some(&Call::Stop),
        "the init closes the source"
    );
    assert!(
        calls.0.contains(&Call::Start(2045)),
        "and loads 2045 afresh"
    );
}

#[test]
fn a_second_kept_door_latches_again() {
    let Some(mut host) = host() else { return };
    let _ = enter(&mut host, "kor4", 30);
    raise_music_not_change(&mut host);
    let _ = enter(&mut host, "koin6", 30);
    // koin6 -> kor4 behind sub-op 6 again: kor4's 2045 is latched too.
    raise_music_not_change(&mut host);
    let calls = enter(&mut host, "kor4", 30);
    assert!(calls.0.is_empty(), "still 2045, untouched: {:?}", calls.0);
    assert_eq!(host.bgm_track_word, Some(2045));
}

/// The ending theme (`0x814`) sounds from sound source 10, which the field
/// init's close (`0x8007052C` only) never touches: the credits vignettes'
/// inits leave it playing.
#[test]
fn a_field_init_leaves_the_ending_theme_alone() {
    let Some(mut host) = host() else { return };
    let _ = enter(&mut host, "edteien", 5);
    host.world
        .load_field_script_at(vec![0x35, 0x14, 0x08, 0x01, 0x21], 0);
    host.world.step_field();
    let mut calls = Calls::default();
    host.route_bgm_events(&mut calls).expect("route");
    assert_eq!(calls.0, vec![Call::Start(0x814)], "the ending theme starts");
    let calls = enter(&mut host, "edbylon", 5);
    assert!(
        !calls.0.contains(&Call::Stop),
        "no close of the ending source: {:?}",
        calls.0
    );
}

/// The whole credits chain plays under the one start `edteien` makes: each
/// later vignette's entry parks on `0x1000` and its init leaves source 10
/// alone, so the ending theme sounds on through the last scene, as every
/// `credits_*_pcsx` library state reads it (`2068` playing, word `0x1000`).
#[test]
fn the_ending_theme_plays_through_every_credits_vignette() {
    let Some(mut host) = host() else { return };
    let _ = enter(&mut host, "edteien", 5);
    host.world
        .load_field_script_at(vec![0x35, 0x14, 0x08, 0x01, 0x21], 0);
    host.world.step_field();
    let mut calls = Calls::default();
    host.route_bgm_events(&mut calls).expect("route");
    assert_eq!(calls.0, vec![Call::Start(0x814)], "the ending theme starts");
    for scene in [
        "edbylon", "edbubu", "edretoin", "edkorout", "eddoman", "edstati3", "edson", "edlast",
    ] {
        let calls = enter(&mut host, scene, 30);
        assert!(
            calls.0.is_empty(),
            "{scene}: the ending theme plays on untouched: {:?}",
            calls.0
        );
        assert_eq!(host.bgm_track_word, Some(0x1000), "{scene} parks");
    }
}

/// The real door, not a synthesized op: `kor4`'s `P2[13]` walk-on door into
/// `koin6` raises sub-op 6 itself, and the room plays on under `2045`.
#[test]
fn kor4s_own_door_keeps_its_music_in_koin6() {
    let Some(mut host) = host() else { return };
    let _ = enter(&mut host, "kor4", 30);
    let taken = host
        .take_door_to("koin6", Some(13))
        .expect("kor4 has the door");
    eprintln!("taken {taken:?}");
    let mut calls = Calls::default();
    // A cutscene record runs some 2700 ticks to its scene change.
    for _ in 0..4000 {
        let _ = host.tick();
        host.route_bgm_events(&mut calls).expect("route");
        if host.scene.as_ref().is_some_and(|s| s.name == "koin6") {
            break;
        }
    }
    assert_eq!(host.scene.as_ref().map(|s| s.name.as_str()), Some("koin6"));
    for _ in 0..30 {
        let _ = host.tick();
        host.route_bgm_events(&mut calls).expect("route");
    }
    assert!(
        !calls
            .0
            .iter()
            .any(|c| matches!(c, Call::Stop | Call::Start(_))),
        "the door kept 2045: {:?}",
        calls.0
    );
    assert_eq!(host.bgm_track_word, Some(2041));
}

/// Enter the overworld scene `scene` and route its first `frames` ticks.
fn enter_overworld(host: &mut SceneHost, scene: &str, frames: usize) -> Calls {
    host.enter_world_map_scene(scene).expect("enter overworld");
    let mut calls = Calls::default();
    for _ in 0..frames {
        let _ = host.tick();
        host.route_bgm_events(&mut calls).expect("route");
    }
    calls
}

/// Take the overworld's partition-2 entrance `record` into `dest` and route until
/// the session holds `dest`, then `after` ticks more.
fn take_overworld_door(host: &mut SceneHost, dest: &str, record: usize, after: usize) -> Calls {
    let taken = host
        .take_door_to(dest, Some(record))
        .expect("map03 has the door");
    eprintln!("taken {taken:?}");
    let mut calls = Calls::default();
    // A cutscene record runs some 2700 ticks to its scene change.
    for _ in 0..4000 {
        let _ = host.tick();
        host.route_bgm_events(&mut calls).expect("route");
        if host.scene.as_ref().is_some_and(|s| s.name == dest) {
            break;
        }
    }
    assert_eq!(host.scene.as_ref().map(|s| s.name.as_str()), Some(dest));
    for _ in 0..after {
        let _ = host.tick();
        host.route_bgm_events(&mut calls).expect("route");
    }
    calls
}

/// An overworld entrance is a door record too. The engine's entity SM keeps
/// only its `0x3F`, so the crossing replays the record's sub-op 6: `map03`'s
/// `P2[13]` raises it before its scene change into `son`, whose entry starts
/// `2058` and parks (`0x1000`). The overworld theme plays on under the park
/// word, as `son_field_door_hop` holds `2000`.
#[test]
fn map03s_son_entrance_keeps_the_overworld_theme() {
    let Some(mut host) = host() else { return };
    let calls = enter_overworld(&mut host, "map03", 30);
    eprintln!("map03: {:?}", calls.0);
    assert!(calls.0.contains(&Call::Start(2000)), "map03 starts 2000");
    let calls = take_overworld_door(&mut host, "son", 13, 30);
    eprintln!("son behind P2[13]: {:?}", calls.0);
    assert!(
        !calls
            .0
            .iter()
            .any(|c| matches!(c, Call::Stop | Call::Start(_))),
        "the entrance kept 2000: {:?}",
        calls.0
    );
    assert_eq!(host.bgm_track_word, Some(0x1000), "son's entry parks");
}

/// `map01`'s `P2[31]` is the cutscene its entry script spawns once flag
/// `0x2C3` is up (`72 C3` at `P1[0]` `+0x107`): the Genesis Tree's revival
/// seen from the overworld, which raises sub-op 6 at `+0x1E8` and changes
/// to `vozz` at `+0x1F6`. Retail keeps the music the overworld brought
/// across that change.
#[test]
fn map01s_tree_cutscene_keeps_its_music_into_vozz() {
    let Some(mut host) = host() else { return };
    let calls = enter_overworld(&mut host, "map01", 30);
    eprintln!("map01: {:?}", calls.0);
    let calls = take_overworld_door(&mut host, "vozz", 31, 30);
    eprintln!("vozz behind P2[31]: {:?}", calls.0);
    assert!(
        !calls
            .0
            .iter()
            .any(|c| matches!(c, Call::Stop | Call::Start(_))),
        "the cutscene kept the overworld's music: {:?}",
        calls.0
    );
}

/// The same cutscene as the story spawns it: `map01`'s entry script tests
/// `0x2C3` (raised by `vozz` `P1[7]` ahead of its own sub-op 6 and scene
/// change) and spawns `P2[31]`, which runs to its scene change into `vozz`.
#[test]
fn map01s_entry_spawns_the_tree_cutscene_and_keeps_its_music() {
    let Some(mut host) = host() else { return };
    host.world.system_flag_set(0x2C3);
    let calls = enter_overworld(&mut host, "map01", 30);
    eprintln!("map01 with 0x2C3: {:?}", calls.0);
    let mut calls = Calls::default();
    for t in 0..4000 {
        let _ = host.tick();
        host.route_bgm_events(&mut calls).expect("route");
        if host.scene.as_ref().is_some_and(|s| s.name == "vozz") {
            eprintln!("vozz after {t} ticks");
            break;
        }
    }
    assert_eq!(host.scene.as_ref().map(|s| s.name.as_str()), Some("vozz"));
    for _ in 0..30 {
        let _ = host.tick();
        host.route_bgm_events(&mut calls).expect("route");
    }
    eprintln!("vozz behind the spawned P2[31]: {:?}", calls.0);
    assert!(
        !calls
            .0
            .iter()
            .any(|c| matches!(c, Call::Stop | Call::Start(_))),
        "the cutscene kept the overworld's music: {:?}",
        calls.0
    );
}

/// The kingdom overworld is a field init too. `vozz` `P1[7]` (the Genesis
/// Tree beat) raises sub-op 6 at `+0x46A` ahead of its scene change into
/// `map01`: the retail chain played on from `vozz_genesis_tree_songi` holds
/// `2035`, `vozz`'s theme, sounding in `map01` under the word `2000`.
#[test]
fn a_kept_door_into_the_overworld_plays_on_under_its_word() {
    let Some(mut host) = host() else { return };
    let calls = enter(&mut host, "vozz", 30);
    eprintln!("vozz: {:?}", calls.0);
    raise_music_not_change(&mut host);
    let calls = enter_overworld(&mut host, "map01", 30);
    eprintln!("map01 behind sub-op 6: {:?}", calls.0);
    assert!(
        !calls
            .0
            .iter()
            .any(|c| matches!(c, Call::Stop | Call::Start(_))),
        "the overworld kept the door's music: {:?}",
        calls.0
    );
    assert_eq!(host.bgm_track_word, Some(2000), "map01's word");
}

/// A park behind a start in the same install slice sounds nothing: the field
/// init's poller loop reads the word once, after the slice, and the park
/// loads nothing. `juui1`'s entry starts `2011` and, with `conc2`'s vortex
/// marker `0x445` up, parks (`+0x0C`, `+0x21`); retail's `juui1_vortex_*`
/// states hold the slot silent under the word `4096`. Without the marker the
/// entry's start is the scene's track.
#[test]
fn a_park_in_the_install_slice_takes_back_its_start() {
    let Some(mut host) = host() else { return };
    host.world.system_flag_set(0x445);
    let calls = enter(&mut host, "juui1", 30);
    eprintln!("juui1 behind the vortex: {:?}", calls.0);
    assert_eq!(calls.0.last(), Some(&Call::Stop), "the park leaves silence");
    assert_eq!(host.bgm_track_word, Some(0x1000));

    let Some(mut host) = self::host() else { return };
    let calls = enter(&mut host, "juui1", 30);
    eprintln!("juui1 without the marker: {:?}", calls.0);
    assert_eq!(calls.0.last(), Some(&Call::Start(2011)));
}

/// `uru`'s own way into the dream, `P2[33]`, raises no sub-op 6: the init
/// closes `uru`'s score and `urudre2`'s entry starts the dream's `2046`. The
/// library's `urudre2_room_*` states hold `tunnelb`'s `2007` there because
/// their capture rewrote a `tunnelb` door that does raise it.
#[test]
fn urus_dream_door_starts_the_dreams_own_track() {
    use legaia_engine_system::input::PadButton;
    let Some(mut host) = host() else { return };
    let _ = enter(&mut host, "uru", 30);
    host.take_door_to("urudre2", Some(33))
        .expect("uru has the door");
    let mut calls = Calls::default();
    let mut behind = 0;
    for t in 0..8000 {
        // The record's lines wait on the pad.
        let talks = host.world.dialogue_owns_input() && t % 2 == 0;
        host.world
            .input
            .set_pad(if talks { PadButton::Cross.mask() } else { 0 });
        let _ = host.tick();
        host.route_bgm_events(&mut calls).expect("route");
        if host.scene.as_ref().is_some_and(|s| s.name == "urudre2") {
            behind += 1;
        }
        if behind > 0 && host.world.field_init_hold == 0 && behind > 400 {
            break;
        }
    }
    assert!(behind > 0, "the door never reached urudre2");
    assert_eq!(host.bgm_track_word, Some(2046));
    assert_eq!(calls.0.last(), Some(&Call::Start(2046)), "{:?}", calls.0);
    assert!(calls.0.contains(&Call::Stop), "uru's score is closed");
}

/// A door inside a scene can change the track: `town0c`'s object at
/// `(25, 29)` is bound to `P0[31]`, whose record selects `2004` with sub-op
/// 9, moves the player and commits. The player walks into it.
#[test]
fn town0cs_inner_door_changes_the_track() {
    use legaia_engine_system::input::PadButton;
    let Some(mut host) = host() else { return };
    let _ = enter(&mut host, "town0c", 30);
    assert_ne!(host.bgm_track_word, Some(2004));
    let mut calls = Calls::default();
    let centre = |t: i16| (t << 7) + 0x40;
    for (dx, dz) in [(128, 0), (-128, 0), (0, 128), (0, -128)] {
        for line in [
            PadButton::Up,
            PadButton::Right,
            PadButton::Down,
            PadButton::Left,
        ] {
            if calls.0.contains(&Call::Start(2004))
                || !host.debug_seat_standing(centre(25) + dx, centre(29) + dz)
            {
                continue;
            }
            for t in 0..300 {
                host.world
                    .input
                    .set_pad(if t < 24 { line.mask() } else { 0 });
                let _ = host.tick();
                host.route_bgm_events(&mut calls).expect("route");
            }
        }
    }
    assert_eq!(calls.0.last(), Some(&Call::Start(2004)), "{:?}", calls.0);
    assert_eq!(host.bgm_track_word, Some(2004));
}

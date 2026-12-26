//! Disc-gated: the two host screens this file pins read their text off the
//! user's disc and run on the world every host ticks.
//!
//! - The fishing venue hub (`engine-core::world::fishing_hub_exits`): the entry every host
//!   shares (`SceneHost::enter_fishing_from_overlay`) decodes the menu rows and
//!   both help pages off PROT 0972, Triangle on the idle shore opens the menu,
//!   row 1 walks the two help pages (`FUN_801D72A0`), and row 4 leaves.
//! - The field floor window (`engine-core::field_submode_flag_window`, handler
//!   slot `0x23`): with the kor warp pad's operand parked, the legend strings
//!   come off the field overlay (PROT 0897) through `SceneHost`.
//!
//! Only structural facts are asserted - counts and non-emptiness, never text.
//! Skips and passes without `LEGAIA_DISC_BIN`.

use legaia_engine_core::field_submode_flag_window::FLAG_WINDOW_SLOT;
use legaia_engine_core::world::World;
use legaia_engine_field::field_submode_flag_window::FLAG_WINDOW_RECORD;
use legaia_engine_fishing::fishing_hub::HubScreen;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_scene_host::scene_host::SceneHost;
use legaia_engine_system::input::PadButton;
use legaia_overlay_images::static_overlay;

fn host() -> Option<SceneHost> {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return None;
    };
    match SceneHost::open_disc(&disc) {
        Ok(h) => Some(h),
        Err(e) => {
            eprintln!("[skip] open_disc failed: {e:#}");
            None
        }
    }
}

fn press(world: &mut World, button: PadButton) {
    world.set_pad(button.mask());
    let _ = world.tick();
    world.set_pad(0);
    let _ = world.tick();
}

fn screen(world: &World) -> Option<HubScreen> {
    world
        .minigames
        .fishing
        .as_ref()
        .and_then(|s| s.hub())
        .map(|h| h.screen)
}

#[test]
fn the_venue_hub_reads_the_disc_and_walks_both_help_pages() {
    let Some(mut host) = host() else {
        return;
    };
    let rec = static_overlay::overlay_map()
        .by_prot_index(legaia_minigame_formats::fishing_species::FISHING_OVERLAY_PROT_INDEX as u32)
        .expect("fishing overlay in static map");
    let raw = host
        .index
        .entry_bytes_extended(rec.prot_index)
        .expect("read PROT 0972");
    let loaded = static_overlay::as_loaded(&raw, rec).expect("as-loaded form");
    host.world.mode = SceneMode::Field;
    assert!(host.enter_fishing_from_overlay(&loaded));

    let text = host
        .world
        .minigames
        .fishing_hub_text
        .clone()
        .expect("the hub text decodes off PROT 0972");
    assert_eq!(text.menu_rows.len(), 5);
    assert!(text.menu_rows.iter().all(|r| !r.is_empty()));
    assert_eq!((text.help[0].len(), text.help[1].len()), (14, 15));
    // Blank lines are real (the tables share one empty string), but most are text.
    assert!(text.help.iter().flatten().filter(|l| !l.is_empty()).count() >= 20);
    assert!(text.footers.iter().all(|f| !f.is_empty()));

    let world = &mut host.world;
    let _ = world.tick();
    // Triangle at the shore opens the menu (state 0x0C's `& 0x110`).
    press(world, PadButton::Triangle);
    assert_eq!(screen(world), Some(HubScreen::Menu));
    assert_eq!(
        world.fishing_hub_lines().len(),
        5 + 1,
        "five rows and the cursor"
    );
    // Row 1: help page 0, then page 1, then back to the menu.
    press(world, PadButton::Down);
    press(world, PadButton::Cross);
    assert_eq!(screen(world), Some(HubScreen::Help(0)));
    assert_eq!(
        world.fishing_hub_lines().len(),
        14 + 1,
        "fourteen lines and the footer"
    );
    press(world, PadButton::Cross);
    assert_eq!(screen(world), Some(HubScreen::Help(1)));
    assert_eq!(world.fishing_hub_lines().len(), 15 + 1);
    press(world, PadButton::Cross);
    assert_eq!(screen(world), Some(HubScreen::Menu));
    // Row 4 (up from row 1 wraps via 0 to 4): leave the venue.
    press(world, PadButton::Up);
    press(world, PadButton::Up);
    press(world, PadButton::Cross);
    // Row 4 is state 200: the venue fades to black (32 frame steps of the
    // counter) and then leaves.
    assert_eq!(world.mode, SceneMode::Fishing, "the exit fades first");
    let mut ticks = 0;
    while world.minigames.fishing.is_some() {
        assert!(ticks < 200, "the fade runs out");
        if world.screen_tint_push_args().is_empty() {
            assert_eq!(ticks, 0, "the fade pushes its grey every frame");
        }
        let _ = world.tick();
        ticks += 1;
    }
    assert_eq!(world.mode, SceneMode::Field, "row 4 leaves the venue");
}

/// A direction held in the hub menu or the point exchange moves that screen's
/// cursor and leaves the lead angler, and the camera behind him, where they
/// stand (`FUN_801D2278` turns him in state `0x0C` alone). The frame is the
/// play hosts': the world tick, then the venue tick on the same pad.
#[test]
fn the_menus_do_not_turn_the_lead() {
    let Some(mut host) = host() else {
        return;
    };
    let rec = static_overlay::overlay_map()
        .by_prot_index(legaia_minigame_formats::fishing_species::FISHING_OVERLAY_PROT_INDEX as u32)
        .expect("fishing overlay in static map");
    let raw = host
        .index
        .entry_bytes_extended(rec.prot_index)
        .expect("read PROT 0972");
    let loaded = static_overlay::as_loaded(&raw, rec).expect("as-loaded form");
    host.world.mode = SceneMode::Field;
    assert!(host.enter_fishing_from_overlay(&loaded));

    let hold = |host: &mut SceneHost, pad: u16, frames: usize| {
        for _ in 0..frames {
            host.world.set_pad(pad);
            let _ = host.world.tick();
            legaia_engine_scene_host::fishing_venue::tick_fishing_venue_on_host(host);
        }
    };
    let tap = |host: &mut SceneHost, b: PadButton| {
        hold(host, b.mask(), 1);
        hold(host, 0, 1);
    };
    let facing = |host: &SceneHost| {
        let venue = &host.world.minigames.fishing_venue;
        venue.wander.as_ref().expect("the lead stands").facing
    };
    let right = PadButton::Right.mask();
    hold(&mut host, 0, 4);
    let start = facing(&host);

    tap(&mut host, PadButton::Triangle);
    assert_eq!(screen(&host.world), Some(HubScreen::Menu));
    hold(&mut host, right, 30);
    assert_eq!(facing(&host), start, "turned under the hub menu");

    // Rows step up from the top and wrap: 4, then 3, the point exchange.
    tap(&mut host, PadButton::Up);
    tap(&mut host, PadButton::Up);
    tap(&mut host, PadButton::Cross);
    assert!(host.world.minigames.fishing_exchange.is_some());
    hold(&mut host, right, 30);
    assert_eq!(facing(&host), start, "turned under the exchange");

    // Back out of both: the shore has the D-pad again.
    tap(&mut host, PadButton::Circle);
    tap(&mut host, PadButton::Circle);
    assert!(host.world.minigames.fishing_exchange.is_none());
    assert_eq!(screen(&host.world), None);
    hold(&mut host, right, 30);
    assert_ne!(facing(&host), start, "the shore does not turn him");
}

#[test]
fn the_floor_window_legend_comes_off_the_field_overlay() {
    let Some(mut host) = host() else {
        return;
    };
    let world = &mut host.world;
    let _ = world.man_load_actor_reset();
    world.open_field_submode_screen(FLAG_WINDOW_SLOT, None);
    world.set_submode_board_entries(&[0x49, 0x04, 0x08, 0x00, 0x08, 0x38, 0x01]);
    world.tick_submode_screen(1);
    assert!(
        world
            .field_vm
            .submode_screen
            .installed_windows
            .contains(&FLAG_WINDOW_RECORD)
    );
    let lines = host.flag_window_lines();
    // Eight plates, seven suffixes, the cursor, two icons, two legend strings.
    assert_eq!(lines.len(), 8 + 7 + 1 + 2 + 2);
    let legend: Vec<_> = lines.iter().rev().take(3).step_by(2).collect();
    assert!(
        legend.iter().all(|l| !l.text.is_empty()),
        "both legend strings read off PROT 0897"
    );
}

/// Back at the shore with the bag's last lure gone, the world's fishing tick
/// runs the lure gate (`FUN_801D712C` at the end of state `0xB`'s fade) and
/// parks the no-lure screen (state `0x96`): the hub line is the overlay's own
/// text, a cast press casts nothing, and a face-button edge leaves the venue
/// (state `200`).
#[test]
fn a_shore_return_with_no_lure_left_parks_the_no_lure_screen_and_leaves() {
    use legaia_engine_fishing::fishing::PondPhase;
    let Some(mut host) = host() else {
        return;
    };
    host.load_scene("town01").expect("town01");
    let rec = static_overlay::overlay_map()
        .by_prot_index(legaia_minigame_formats::fishing_species::FISHING_OVERLAY_PROT_INDEX as u32)
        .expect("fishing overlay in static map");
    let raw = host.index.entry_bytes_extended(rec.prot_index).unwrap();
    let loaded = static_overlay::as_loaded(&raw, rec).unwrap();
    host.world.mode = SceneMode::Field;
    host.world.party.inventory.clear();
    host.world.party.inventory.add(0x9D, 1);
    host.world.party.inventory.add(0xA0, 1);
    assert!(host.enter_fishing_from_overlay(&loaded));
    let text = host.world.minigames.fishing_hub_text.clone().unwrap();
    assert!(
        !text.no_lure.is_empty(),
        "the no-lure line decodes off PROT 0972"
    );
    let world = &mut host.world;
    let phase = |w: &World| w.minigames.fishing.as_ref().map(|s| s.phase());
    // Cast, lock the meter, and wait for the lure to land.
    press(world, PadButton::Cross);
    for _ in 0..64 {
        if phase(world) == Some(PondPhase::Power) {
            break;
        }
        let _ = world.tick();
    }
    // Let the meter run up: a cast that comes down inside `0x136` is an empty
    // line on its landing frame and never waits in the water.
    for _ in 0..400 {
        if world
            .minigames
            .fishing
            .as_ref()
            .is_some_and(|s| s.cast_power() >= 0xC00)
        {
            break;
        }
        let _ = world.tick();
    }
    press(world, PadButton::Cross);
    for _ in 0..2000 {
        if phase(world) == Some(PondPhase::Waiting) {
            break;
        }
        let _ = world.tick();
    }
    assert_eq!(phase(world), Some(PondPhase::Waiting), "the lure lands");
    // The lure goes from the bag; Circle reels the cast back to the shore.
    world.party.inventory.clear();
    // The press is taken on the next game frame, which a landing's splash
    // can hold three vsyncs off.
    press(world, PadButton::Circle);
    for _ in 0..4 {
        if phase(world) == Some(PondPhase::NoLure) {
            break;
        }
        let _ = world.tick();
    }
    assert_eq!(phase(world), Some(PondPhase::NoLure));
    assert_eq!(world.fishing_hub_lines().len(), 1, "the no-lure line");
    // A face-button edge leaves the venue, on the next game frame (the
    // screen's frames span three vsyncs).
    press(world, PadButton::Cross);
    for _ in 0..200 {
        if world.minigames.fishing.is_none() {
            break;
        }
        let _ = world.tick();
    }
    assert!(world.minigames.fishing.is_none(), "the exit fade runs out");
    assert_ne!(world.mode, SceneMode::Fishing);
}

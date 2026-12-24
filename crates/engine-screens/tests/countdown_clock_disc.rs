//! Disc-gated: the collapse beat's countdown shows its clock.
//!
//! `chitei2`'s collapse record `P2[18]` arms a 2400-vsync escape with
//! `4C D3 C7 04 C7 04 60 09 00 00 8E 03 00 00`. Retail's countdown actor
//! `FUN_801D2EBC` draws the remaining time at the top right of the screen on
//! every pass it drains (`0x801D30B4..0x801D316C`), and draws nothing on the
//! passes it sits out. The test spawns the record through `SceneHost::tick`
//! and reads the clock both play hosts draw.

use std::path::PathBuf;

use legaia_engine_field::world_map_panel_actors::HudDecision;
use legaia_engine_scene_host::scene_host::SceneHost;
use legaia_engine_screens::field_screens::{countdown_clock_draws, field_party_hud_tick};

fn extracted_dir() -> Option<PathBuf> {
    ["extracted", "../extracted", "../../extracted"]
        .iter()
        .map(PathBuf::from)
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
}

#[test]
fn the_collapse_countdown_draws_its_clock_or_skip() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        return;
    };
    let mut host = SceneHost::open_extracted(&extracted).expect("open SceneHost");
    host.enter_field_scene("chitei2", 0).expect("enter chitei2");
    for f in [0x4C4, 0x4C5, 0x4C6, 0x471, 0x6A8] {
        host.world.system_flag_set(f);
    }
    let font = legaia_font::Font::placeholder();
    let clock = |host: &SceneHost, panel| {
        countdown_clock_draws(&host.world, &font, None, panel, 320, 240).text
    };
    assert!(clock(&host, false).is_empty());

    // P2[18], by its global record index.
    host.world.field_vm.pending_record_spawns.push(0x61);
    let (mut shown, mut hidden_while_armed, mut inks) = (0u32, 0u32, Vec::new());
    for t in 0..12_000u32 {
        // Cross turns the beat's pages.
        let cross = legaia_engine_system::input::PadButton::Cross.mask();
        host.world
            .input
            .set_pad(if t % 20 == 0 { cross } else { 0 });
        host.tick().expect("tick");
        let armed = host.world.battle.escape_timer_actor.is_some();
        let draws = clock(&host, false);
        if draws.is_empty() {
            hidden_while_armed += u32::from(armed);
            if shown > 0 && !armed {
                break;
            }
            continue;
        }
        shown += 1;
        // Seven cells on one row from `0xC0 + 0x20`, in one ink.
        assert_eq!(draws.len(), 7);
        assert!(draws.iter().all(|d| d.dst.0 >= 0xE0 && d.dst.0 < 0x120));
        let color = draws[0].color;
        assert!(draws.iter().all(|d| d.color == color));
        if inks.last() != Some(&color) {
            inks.push(color);
        }
        // The party readout takes the low row, clear of the clock, however
        // far down the stage the player stands.
        let mut hud = legaia_engine_field::world_map_panel_host::FieldPartyHud::default();
        let fired = std::mem::replace(&mut host.world.clock.game_tick_fired, true);
        for _ in 0..0xA8 {
            field_party_hud_tick(&mut hud, &host.world, false, Some(120));
        }
        host.world.clock.game_tick_fired = fired;
        assert_eq!(hud.decision(), Some(HudDecision::Draw { y: 0xAA }));
        // A pause menu over the field covers it.
        assert!(clock(&host, true).is_empty());
    }
    eprintln!("[ran] clock shown {shown} ticks, hidden while armed {hidden_while_armed}");
    // The low flag (`0x4C7` below 910) starts the rescue beat `P2[16]`, which
    // disarms the clock: it shows from 2400 down to 910, white above 1800 and
    // gold below.
    assert!((1400..=1490 + 10).contains(&shown), "{shown}");
    assert_eq!(
        inks,
        [
            legaia_engine_ui::MENU_TEXT_WHITE,
            legaia_engine_ui::MENU_TEXT_GOLD
        ]
    );
}

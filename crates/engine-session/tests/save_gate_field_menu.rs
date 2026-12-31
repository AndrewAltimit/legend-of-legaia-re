//! Disc-gated: `NativeSession::open_field_menu` carries the scene's save
//! permission onto the pause menu it builds.
//!
//! This is the production path the windowed host and the headless tick share:
//! the Start edge calls `open_field_menu`, which samples the world's
//! `scene_save_allowed` (seeded at scene load from the MAN header bit retail
//! copies into `_DAT_8007B6A8`) into the session's `FieldMenuGate`. The
//! renderer then greys any row the session reports disabled.
//!
//! Rim Elm is a field scene, so its MAN clears the bit and the Save row must
//! come up grey; the Load row beside it must not.
//!
//! Skip-passes without disc data.

use std::path::PathBuf;

use legaia_engine_menus::field_menu::FieldMenuRow;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};

fn extracted_dir() -> Option<PathBuf> {
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

#[test]
fn opening_the_pause_menu_in_a_no_save_scene_greys_the_save_row() {
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        return;
    };

    let cfg = BootConfig {
        scene: "town01".to_string(),
        enable_audio: false,
    };
    let mut session = NativeSession::open(&extracted, &cfg).expect("open extracted boot session");
    session
        .enter_field_live("town01", &FieldLiveOpts::default())
        .expect("enter town01 live");

    assert!(
        !session.host.world.party.scene_save_allowed,
        "town01's MAN clears the save-allow bit"
    );

    session.open_field_menu();
    let menu = session
        .field_menu
        .as_ref()
        .expect("open_field_menu builds a session");

    // The gate arrived from the world, not from a default.
    assert!(!menu.gate().save_allowed);

    let view = menu.view();
    let save = &view.rows[FieldMenuRow::Save.index() as usize];
    let load = &view.rows[FieldMenuRow::Load.index() as usize];
    assert_eq!(save.row, FieldMenuRow::Save, "row 6 is Save");
    assert_eq!(load.row, FieldMenuRow::Load, "row 5 is Load");
    assert!(
        !save.enabled,
        "the renderer greys a disabled row; Save must be disabled in a field scene"
    );
    assert!(
        load.enabled,
        "Load is gated on the entry context, not the MAN"
    );

    // Every other row stays offerable - the gate is one row wide.
    for r in FieldMenuRow::ALL {
        if r != FieldMenuRow::Save {
            assert!(
                view.rows[r.index() as usize].enabled,
                "{r:?} must stay available"
            );
        }
    }

    // Closing and re-opening re-samples rather than caching a stale gate. The
    // close also restarts the battle pre-stage's loader, which the menu load
    // had parked (`DAT_8007B648 = 0` at `0x800243D0`).
    session.host.world.park_battle_prestage();
    session.close_field_menu();
    assert!(!session.host.world.battle_prestage_parked());
    session.open_field_menu();
    assert!(
        !session
            .field_menu
            .as_ref()
            .expect("re-opened")
            .gate()
            .save_allowed
    );
}

/// Start is inert while a dialogue engagement owns the player.
///
/// Retail's menu-open accept lives in the pre-movement header of
/// `FUN_801D01B0`, **after** the engaged-bit branch at `0x801D01F0`
/// (`lw v0,0x10(v0)` / `lui v1,0x8` / `and` / `bne -> 0x801D0334`). With
/// `player+0x10 & 0x80000` raised - which the touch post `FUN_801D5B5C` does
/// on every talk - the pad never reaches the accept, so no menu opens and not
/// even the refusal buzz plays. This asserts the engine refuses through the
/// same production entry point the windowed host's Start edge calls, for both
/// dialogue channels.
#[test]
fn start_is_inert_while_a_dialogue_owns_the_player() {
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        return;
    };
    let cfg = BootConfig {
        scene: "town01".to_string(),
        enable_audio: false,
    };
    let mut session = NativeSession::open(&extracted, &cfg).expect("open extracted boot session");
    session
        .enter_field_live("town01", &FieldLiveOpts::default())
        .expect("enter town01 live");

    // Control: with nothing up, Start opens the menu.
    session.open_field_menu();
    assert!(
        session.field_menu_is_open(),
        "control: Start opens the pause menu in an idle field"
    );
    session.close_field_menu();

    // The inline field-VM runner alone - the ordinary NPC talk, which for a
    // prologue-selected record sets no `current_dialog` at all.
    session
        .host
        .world
        .start_inline_dialogue(vec![0x1F, b'h', b'i', 0x00, 0x21]);
    session.open_field_menu();
    assert!(
        !session.field_menu_is_open(),
        "Start must be refused while the inline dialogue runner owns the player"
    );
    session.host.world.dialog.inline = None;

    // And the simplified request channel.
    session.host.world.dialog.current = Some(legaia_engine_field::dialog_state::DialogRequest {
        text_id: 0,
        inline: Vec::new(),
        world_x: 0,
        world_z: 0,
        depth_id: 0,
    });
    session.open_field_menu();
    assert!(
        !session.field_menu_is_open(),
        "Start must be refused while a dialog request owns the player"
    );

    // Once the box is gone, Start works again.
    session.host.world.dialog.current = None;
    session.open_field_menu();
    assert!(
        session.field_menu_is_open(),
        "the refusal is scoped to the conversation, not permanent"
    );
}

/// The save-anywhere enhancement (`WorldToggles::save_anywhere`, default off)
/// lifts the scene gate and nothing else: off, a field scene's Save row stays
/// grey exactly as retail draws it; on, the same menu offers Save; and the
/// retail switch set holds it off whatever the host asked for.
#[test]
fn save_anywhere_lifts_the_scene_gate_and_retail_holds_it_off() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    if !disc.exists() {
        eprintln!("[skip] disc missing");
        return;
    }
    let cfg = BootConfig {
        scene: "town01".to_string(),
        enable_audio: false,
    };
    let mut session = NativeSession::open_disc(&disc, &cfg).expect("open the disc");
    session
        .enter_field_live("town01", &FieldLiveOpts::default())
        .expect("enter town01 live");
    assert!(!session.host.world.party.scene_save_allowed);
    assert!(
        !session.host.world.toggles.save_anywhere,
        "the enhancement defaults off"
    );
    let save_enabled = |s: &mut NativeSession| {
        s.open_field_menu();
        let menu = s.field_menu.as_ref().expect("menu");
        let on = menu.gate().save_allowed
            && menu.view().rows[FieldMenuRow::Save.index() as usize].enabled;
        s.close_field_menu();
        on
    };
    assert!(
        !save_enabled(&mut session),
        "retail: Save is grey in town01"
    );

    let t = &session.host.world.toggles;
    let mut switches = legaia_engine_session::session_switches::SessionSwitches {
        smart_monsters: t.smarter_monster_targeting,
        world_map_markers: t.overworld_marker_overlay,
        entry_pulse: t.entry_pulse_enabled,
        battle_frame_cadence: t.battle_sm_frame_cadence,
        arts_saved_list: t.arts_saved_list,
        tweaks: legaia_engine_session::session_switches::GameplayTweaks {
            save_anywhere: true,
            ..Default::default()
        },
        pacing: legaia_engine_session::session_switches::Pacing::default(),
        retail: false,
    };
    switches.apply(&mut session.host.world.toggles);
    assert!(
        save_enabled(&mut session),
        "save anywhere offers Save in town01"
    );
    // The scene's own bit is untouched: the camera and locomotion read it.
    assert!(!session.host.world.party.scene_save_allowed);

    switches.retail = true;
    switches.apply(&mut session.host.world.toggles);
    assert!(!session.host.world.toggles.save_anywhere);
    assert!(!save_enabled(&mut session), "retail mode holds it off");
}

/// The pause press ends the place-name banner: retail's menu accept raises
/// the player's engaged bit and the balloon handler fast-forwards a balloon
/// with no parent link to its end on that bit (`FUN_801DA7F0`). The banner
/// used to stay up under the native window's pause wipe and come back with
/// its remaining frames once the menu closed (host pair `pack_menu`, tick
/// `91`: the window drew the banner the page had dropped).
#[test]
fn the_pause_press_ends_the_place_name_banner() {
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        return;
    };
    let cfg = BootConfig {
        scene: "town01".to_string(),
        enable_audio: false,
    };
    let mut session = NativeSession::open(&extracted, &cfg).expect("open extracted boot session");
    session
        .enter_field_live("town01", &FieldLiveOpts::default())
        .expect("enter town01 live");
    let banner = legaia_engine_scene_host::place_name_banner::man_load_banner(b"Rim Elm", true)
        .expect("a named scene raises a banner");
    session.host.world.cutscene.text_balloon = Some(banner);
    session.host.world.commit_text_balloon_width(56);
    for _ in 0..4 {
        session.tick().expect("tick");
    }
    assert!(
        session.host.world.text_balloon_drawing().is_some(),
        "the banner draws before the press"
    );

    session.open_field_menu();
    assert!(session.field_menu.is_some(), "the press opens the menu");
    assert!(
        session.host.world.text_balloon_drawing().is_none(),
        "the accept engages the player: an unlinked balloon draws no more"
    );
    session.close_field_menu();
    for _ in 0..4 {
        session.tick().expect("tick");
    }
    assert!(
        session.host.world.cutscene.text_balloon.is_none(),
        "the banner does not come back when the menu closes"
    );
}

/// A balloon a script spawned from the interaction holding the engagement
/// (parent link set) keeps its handshake through the same press.
#[test]
fn the_pause_press_leaves_a_linked_balloon() {
    let mut world = legaia_engine_core::world::World::new();
    let mut b =
        legaia_engine_scene_host::place_name_banner::man_load_banner(b"x", true).expect("banner");
    b.parent_link = true;
    b.timer = 5;
    world.cutscene.text_balloon = Some(b);
    world.end_unlinked_balloon_on_engage();
    let b = world.cutscene.text_balloon.as_ref().expect("still up");
    assert_eq!(b.timer, 5, "a linked balloon is not fast-forwarded");
}

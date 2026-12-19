//! Disc-gated: a **scene-picker** cold entry stands up the full Vahn / Noa /
//! Gala party (`World::seed_picker_party`, reached through
//! `NewGameDefaults::picker_party`), each member in a starter loadout picked
//! from the disc's equipment table, and all three fight with assembled
//! battle forms, swing clips and art banks. The cheats layered on top move
//! the records through the retail growth tables.
//!
//! The headless `NativeSession` default stays retail's Vahn-alone roster; this
//! test raises the picker flag the way `play-window` and the browser play
//! page do.
//!
//! Skip-passes without `LEGAIA_DISC_BIN` / extracted data.

use std::path::PathBuf;

use legaia_engine_cheats::cheats::WorldCheats;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_scene_formats::encounter_record::RIM_ELM_TRAINING_FORMATION_ID;

const SCENE: &str = "town01";

fn extracted_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(d) = std::env::var_os("LEGAIA_EXTRACTED_DIR") {
        candidates.push(PathBuf::from(d));
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    candidates.push(root.join("extracted"));
    candidates
        .into_iter()
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
}

fn open_picker_session() -> Option<NativeSession> {
    open_picker_session_at(SCENE)
}

fn open_picker_session_at(scene: &str) -> Option<NativeSession> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        return None;
    };
    let cfg = BootConfig {
        scene: SCENE.to_string(),
        enable_audio: false,
    };
    let mut session = NativeSession::open(&extracted, &cfg).expect("open boot session");
    let Some(defaults) = session.host.new_game_defaults.as_mut() else {
        eprintln!("[skip] no SCUS new-game template reachable from {extracted:?}");
        return None;
    };
    defaults.picker_party = true;
    pick(&mut session, scene);
    Some(session)
}

/// A scene pick, as both play hosts make it.
fn pick(session: &mut NativeSession, scene: &str) {
    session.host.world.stage_picker_entry(scene, false);
    session
        .enter_field_live(
            scene,
            &FieldLiveOpts {
                live_loop: true,
                ..Default::default()
            },
        )
        .expect("enter field live");
}

/// The Ra-Seru bytes of Vahn, Noa and Gala.
fn stages(session: &NativeSession) -> [u8; 3] {
    std::array::from_fn(|i| {
        session.host.world.party.roster.members[i].equipment().slots
            [legaia_game_tables::ra_seru::ra_seru_byte(i as u8)]
    })
}

#[test]
fn picker_entry_seeds_three_equipped_members_that_fight() {
    let Some(mut session) = open_picker_session() else {
        return;
    };
    {
        let w = &session.host.world;
        assert_eq!(w.party.party_count, 3, "Vahn, Noa and Gala");
        assert_eq!(w.party.active_party, vec![0, 1, 2]);
        let names: Vec<&str> = (0..3).map(|i| w.party_name(i)).collect();
        assert_eq!(names, ["Vahn", "Noa", "Gala"]);
        for (slot, rec) in w.party.roster.members.iter().enumerate().take(3) {
            let eq = rec.equipment().slots;
            let weapon = eq[legaia_game_tables::ra_seru::weapon_byte(slot as u8)];
            // Vahn Fist, Noa Feral, Gala Mace: the weapons retail starts them
            // with. The weakest weapon-class rows on the disc are the Ra-Seru
            // stages (Meta at ATK 10, Ozma at 24), and those are no weapons.
            assert_eq!(weapon, [0x1A, 0x1C, 0x20][slot], "member {slot}'s weapon");
            assert!(
                eq.iter()
                    .all(|&id| !legaia_game_tables::ra_seru::is_stage(id)),
                "nobody has a Ra-Seru in the opening's Rim Elm"
            );
            assert_ne!(eq[0], 0, "member {slot} wears starter armour");
            eprintln!("[ran] member {slot} loadout {eq:?}");
        }
    }

    // A fight seats all three, each with an assembled battle form.
    assert_eq!(
        session
            .host
            .world
            .install_man_formation(RIM_ELM_TRAINING_FORMATION_ID),
        Some(RIM_ELM_TRAINING_FORMATION_ID),
    );
    assert!(session.host.world.on_field_step(), "forced roll triggers");
    for _ in 0..240 {
        let _ = session.tick().expect("tick");
        if session.host.world.mode == SceneMode::Battle {
            break;
        }
    }
    assert_eq!(session.host.world.mode, SceneMode::Battle);
    let forms = session
        .host
        .battle_party_forms()
        .expect("battle entry built the party forms");
    assert_eq!(forms.forms.len(), 3, "one form per member");
    for f in &forms.forms {
        assert!(
            f.assembled,
            "member {} (cslot {}) assembles from its player battle file with the starter loadout",
            f.member, f.cslot
        );
    }
    for m in 0..3 {
        let a = &session.host.world.actors[m];
        assert!(a.battle.max_hp > 0, "member {m} has a live HP mirror");
        assert!(
            a.battle_action_clips.is_some(),
            "member {m} has swing clips"
        );
        assert!(
            a.battle_art_bank
                .as_ref()
                .is_some_and(|b| b.iter().any(Option::is_some)),
            "member {m} has an art-animation bank"
        );
    }
    eprintln!("[ran] three assembled party forms in the training fight");
}

#[test]
fn level_cheat_applies_retail_growth() {
    let Some(mut session) = open_picker_session() else {
        return;
    };
    let w = &mut session.host.world;
    let before: Vec<_> = (0..3)
        .map(|i| w.party.roster.members[i].live_stats())
        .collect();
    let got = w.cheat_set_party_level(20);
    assert_eq!(got, vec![(0, 20), (1, 20), (2, 20)]);
    for (i, prev) in before.iter().enumerate() {
        let rec = &w.party.roster.members[i];
        let after = rec.live_stats();
        assert!(after.atk > prev.atk, "member {i} ATK grew");
        assert!(after.udf > prev.udf, "member {i} UDF grew");
        // The level byte is `+0x130`, outside the ability bitfield the stat
        // fold rewrites.
        assert_eq!(rec.level(), 20);
        eprintln!(
            "[ran] member {i} Lv20: HP {} ATK {} -> {}",
            rec.hp_mp_sp().hp_max,
            prev.atk,
            after.atk
        );
    }
    let pairs = w.item_name_pairs();
    assert!(!pairs.is_empty(), "item names install from the disc");
    let id = legaia_engine_cheats::cheats::resolve_item(
        "healing leaf",
        pairs.iter().map(|(i, n)| (*i, n.as_str())),
    )
    .expect("Healing Leaf resolves by name");
    assert_eq!(id, 0x77, "Healing Leaf is item 0x77");
    // The item lists of both hosts' cheats name no Ra-Seru stage.
    assert!(pairs.iter().any(|(i, _)| *i == 0x1A), "Vahn Fist is listed");
    assert!(!pairs.iter().any(|(i, _)| *i == 0x01));
    assert_eq!(w.cheat_give_item(0x01, 1), None);
}

/// A picked scene gives each member the Ra-Seru the story has brought them by
/// then, and nothing else: the level, the gear and the spell lists are the
/// starter's, since no first visit holds a final form.
#[test]
fn a_picked_scene_seats_the_ra_seru_of_its_place_in_the_story() {
    use legaia_engine_battle_hud::battle_member_has_raseru;
    let Some(mut session) = open_picker_session_at("vozz") else {
        return;
    };
    assert_eq!(
        stages(&session),
        [0x02, 0x0A, 0],
        "Ozma joins in this scene"
    );
    let gear = |s: &NativeSession| -> Vec<(u8, usize, Vec<u8>)> {
        s.host.world.party.roster.members[..3]
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let mut eq = m.equipment().slots;
                eq[legaia_game_tables::ra_seru::ra_seru_byte(i as u8)] = 0;
                (m.level(), usize::from(m.spell_list().count), eq.to_vec())
            })
            .collect()
    };
    let before = gear(&session);
    assert!(before.iter().all(|g| g.0 == 1 && g.1 == 0), "{before:?}");
    // The next picks move the Ra-Seru both ways along the story.
    for (scene, want) in [
        ("garmel", [0x03, 0x0B, 0x13]),
        ("map01", [0x01, 0, 0]),
        ("urudre3", [0x06, 0x0E, 0]),
        ("jouine", [0x08, 0x10, 0x18]),
        ("town0e", [0, 0, 0]),
    ] {
        pick(&mut session, scene);
        assert_eq!(stages(&session), want, "{scene}");
        assert_eq!(gear(&session), before, "{scene}");
        let w = &session.host.world;
        for (i, stage) in want.iter().enumerate() {
            assert_eq!(battle_member_has_raseru(w, i as u8), *stage != 0);
            let row = w
                .tables
                .equip_stats
                .as_ref()
                .and_then(|t| t.bonus(*stage))
                .map_or(0, |b| b.attack());
            eprintln!("[ran] {scene} member {i}: stage {stage:#04x}, its row's ATK {row}");
        }
    }
}

/// Only a pick moves the Ra-Seru. A door of the same session, a New Game and a
/// loaded save leave them as they are.
#[test]
fn a_door_a_new_game_and_a_save_keep_their_own_ra_seru() {
    use legaia_engine_save_state::WorldSaveState;
    let Some(mut session) = open_picker_session_at("garmel") else {
        return;
    };
    let opts = FieldLiveOpts::default();
    session.enter_field_live("map01", &opts).expect("a door");
    assert_eq!(stages(&session), [0x03, 0x0B, 0x13]);
    let save = session.host.world.save_full();
    session.host.world.load_full(save);
    session.host.world.stage_picker_entry("town01", false);
    assert_eq!(stages(&session), [0x03, 0x0B, 0x13], "the save's own");
    session.start_new_game(&opts);
    session.host.world.stage_picker_entry("noaru", false);
    let w = &session.host.world;
    assert_eq!(w.party.roster.members.len(), 1);
    assert_eq!(w.party.roster.members[0].equipment().slots, [0; 8]);
}

/// The three fight beside their Ra-Seru: every member's battle form assembles
/// with the stage worn, and the arts banks load.
#[test]
fn the_party_of_a_late_scene_fights_with_its_ra_seru() {
    let Some(mut session) = open_picker_session_at("garmel") else {
        return;
    };
    let w = &mut session.host.world;
    let row = (1..40u16)
        .find(|&r| w.install_man_formation(r).is_some())
        .expect("a formation");
    eprintln!("[ran] garmel formation {row}");
    assert!(w.on_field_step(), "forced roll triggers");
    for _ in 0..400 {
        let _ = session.tick().expect("tick");
        if session.host.world.mode == SceneMode::Battle {
            break;
        }
    }
    assert_eq!(session.host.world.mode, SceneMode::Battle);
    let forms = session.host.battle_party_forms().expect("party forms");
    assert_eq!(forms.forms.len(), 3);
    assert!(forms.forms.iter().all(|f| f.assembled));
    assert_eq!(stages(&session), [0x03, 0x0B, 0x13]);
    for m in 0..3 {
        assert!(
            session.host.world.actors[m]
                .battle_art_bank
                .as_ref()
                .is_some_and(|b| b.iter().any(Option::is_some)),
            "member {m} has an art-animation bank"
        );
    }
}

//! The New Game rules screen's Random tab parts that redeal whole tables
//! (*Spell costs*, *Gear stats*, *Gear owners*, *Weapon skill*), played in
//! the native play window's own frame path (`HeadlessPlayWindow`):
//!
//! cold boot -> title -> New Game -> the rules screen, by pad: the
//! Randomizer on, the seed typed (the window's keyboard route into the seed
//! editor), every part off but the four -> Start -> Yes -> the prologue ->
//! free roam in `town01` -> a fight -> Save -> the window dropped -> a fresh
//! window -> Continue.
//!
//! At each stage what a player reads must be the run's redeal: the spell
//! catalog and the menu text's costs, the equipment table the Equip screen
//! and a shop's "who can equip" read their restrictions off, and the fight's
//! swing costs (the AP an arm's press spends). The redeal is the patcher's
//! plan over the same seed string; `parity/tests/run_rules_patcher_parity.rs`
//! pins that plan against a disc the patcher wrote with this seed.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use std::path::Path;

use legaia_engine_mode::mode::SceneMode;
use legaia_engine_run_rules::setup::{SetupOverlay, SetupRow, SetupTab};
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;

use super::native_new_game_save_continue::{
    PadLog, mask, new_game_to_free_roam, relaunch_and_continue, save_into_block_one, scratch_dir,
    title_pad,
};

/// The seed `run_rules_patcher_parity` patches a disc with.
const SEED: &str = "RIM-0042";

/// `Randomizer::parts` indices: Spell costs, Gear stats, Gear owners,
/// Weapon skill.
const PARTS: [usize; 4] = [11, 12, 13, 14];

/// A blade-family weapon Vahn's battle file carries (`weapon_family`).
const VAHN_WEAPON: u8 = 0x22;

/// One rules-screen press toward the four parts on, the rest off, then
/// Start and the confirm's Yes. One edge every eight frames.
fn rules_pad(w: &mut HeadlessPlayWindow, frame: u32) -> u16 {
    if frame % 8 >= 2 {
        return 0;
    }
    let world = &mut w.session_mut().host.world;
    // The seed, typed once the Randomizer is on (the window routes typed
    // characters into the editor; the effect is the same text).
    let needs_seed = world
        .run_rules
        .setup
        .as_ref()
        .and_then(|s| s.setup.rules.randomizer.as_ref())
        .is_some_and(|r| r.seed != SEED);
    if needs_seed {
        legaia_engine_session::run_rules::set_run_rules_seed(world, SEED);
    }
    let Some(seat) = world.run_rules.setup.as_ref() else {
        return 0;
    };
    let s = &seat.setup;
    if let Some(SetupOverlay::Confirm { cursor }) = s.overlay {
        return if cursor != 0 {
            mask(PadButton::Up)
        } else {
            mask(PadButton::Cross)
        };
    }
    if s.tab != SetupTab::Randomizer {
        return mask(PadButton::R1);
    }
    let rows = s.row_list();
    let want = |row: SetupRow| -> Option<bool> {
        match row {
            SetupRow::Randomizer => Some(true),
            SetupRow::Part(i) => Some(PARTS.contains(&i)),
            _ => None,
        }
    };
    let state = |row: SetupRow| -> bool {
        match row {
            SetupRow::Randomizer => s.rules.randomizer.is_some(),
            SetupRow::Part(i) => s.rules.randomizer.as_ref().is_some_and(|r| r.parts()[i].1),
            _ => false,
        }
    };
    let Some(target) = rows
        .iter()
        .position(|&r| want(r).is_some_and(|on| on != state(r)))
    else {
        return mask(PadButton::Start);
    };
    let cursor = s.cursor();
    if cursor < target {
        mask(PadButton::Down)
    } else if cursor > target {
        mask(PadButton::Up)
    } else {
        mask(PadButton::Cross)
    }
}

/// What the run's redeal must show, read off the window's world and menu
/// runtime; panics on the first readout that is the disc's.
fn assert_redeal_in_force(w: &HeadlessPlayWindow, stage: &str) {
    use legaia_engine_menus::equipment::DiscEquipInfo;
    use legaia_game_tables::equip_stats::EquipStatTable;
    let world = &w.session().host.world;
    let r = world
        .run_rules
        .rules
        .randomizer
        .as_ref()
        .unwrap_or_else(|| panic!("{stage}: the run carries no randomizer"));
    assert_eq!(r.seed, SEED, "{stage}: the seed");
    let on: Vec<usize> = (0..r.parts().len()).filter(|&i| r.parts()[i].1).collect();
    assert_eq!(on, PARTS, "{stage}: the parts on");
    let scus = world.tables.scus.as_deref().expect("the executable");

    // Spell costs: the battle catalog and the menu text both hold the plan.
    let costs = world
        .run_redealt_spell_costs()
        .unwrap_or_else(|| panic!("{stage}: no spell-cost redeal"));
    let disc = legaia_game_tables::spell_names::SpellNameTable::from_scus(scus)
        .expect("spell table")
        .costed_named();
    let names = world
        .menu
        .text
        .as_ref()
        .and_then(|t| t.spell_names.as_ref())
        .expect("menu text spell table");
    let mut moved = 0;
    for &(id, mp) in &costs {
        if let Some(def) = world.tables.spell_catalog.get(id) {
            assert_eq!(def.mp_cost, mp, "{stage}: spell {id:#04x} battle cost");
        }
        assert_eq!(names.mp(id), Some(mp), "{stage}: spell {id:#04x} menu cost");
        moved += usize::from(disc.iter().any(|&(d, m)| d == id && m != mp));
    }
    assert!(moved > 0, "{stage}: the seed moved no spell cost");

    // Gear: the equipment table, the modifiers it derives and the menu
    // runtime's restrictions.
    assert!(
        world.run_tables_equip_redealt(),
        "{stage}: gear redeal not in"
    );
    let dealt = world.run_redealt_equip_stats().expect("gear redeal");
    let table = world.tables.equip_stats.as_ref().expect("equip table");
    let disc_table = EquipStatTable::from_scus(scus).expect("disc equip table");
    let (mut bonus_moved, mut owner_moved) = (0, 0);
    for id in 0..=u8::MAX {
        let got = table.bonus(id).map(|b| b.raw);
        assert_eq!(
            got,
            dealt.bonus(id).map(|b| b.raw),
            "{stage}: item {id:#04x} row"
        );
        if let (Some(g), Some(d)) = (got, disc_table.bonus(id).map(|b| b.raw)) {
            bonus_moved += usize::from(g[..5] != d[..5]);
            owner_moved += usize::from(g[6] != d[6]);
        }
    }
    assert!(
        bonus_moved > 0 && owner_moved > 0,
        "{stage}: gear rows unmoved"
    );
    // The Equip screen's candidate lists and a shop's "who can equip" read
    // the restrictions off this table (the Equip builder at every open, the
    // menu runtime on a shop's tick, `run_rules_patcher_parity`'s gear test).
    let want = DiscEquipInfo::from_disc(&dealt);
    let disc_info = DiscEquipInfo::from_disc(&disc_table);
    let owners_differ = (0..=u8::MAX)
        .filter(|&id| want.entry(id) != disc_info.entry(id))
        .count();
    assert!(owners_differ > 0, "{stage}: no item's owners moved");
    eprintln!(
        "[random-live] {stage}: {moved} spell costs, {bonus_moved} bonus rows, {owner_moved} owner masks dealt"
    );
}

/// Arm a fight and run the window until its command prompt: the swing costs it prices each arm with
/// are the weapon skill's.
fn fight_swing_costs(w: &mut HeadlessPlayWindow, log: &mut PadLog) {
    // A New Game Vahn wears nothing; the weapon skill prices a family
    // weapon's swing, so he is handed the Survival Knife's blade family
    // weapon (fixture: an equip a player makes on the Equip screen).
    {
        let rec = &mut w.session_mut().host.world.party.roster.members[0];
        let mut eq = rec.equipment();
        eq.slots[2] = VAHN_WEAPON;
        rec.set_equipment(eq);
    }
    // The hosts' own "start a battle here" (the window's `F12` Tools row,
    // the page's battle tools button); `town01` registers no fight, so the
    // Scenes page takes the party out onto the overworld first.
    if w.session_mut().host.world.force_battle_here().is_none() {
        assert!(w.scenes_go_to("map01"), "the Scenes page lists map01");
        for _ in 0..240 {
            log.frame(w, 0);
        }
        assert!(
            w.session_mut().host.world.force_battle_here().is_some(),
            "map01 arms no fight"
        );
    }
    let mut f = 0u32;
    while w.session().host.world.mode != SceneMode::Battle {
        assert!(f < 4000, "the armed fight never started");
        log.frame(w, 0);
        f += 1;
    }
    for _ in 0..600 {
        if w.session().host.world.battle.command.is_some() {
            break;
        }
        log.frame(w, 0);
    }
    let world = &w.session().host.world;
    let eq = world.member_look_equipment(0);
    let mut priced = 0;
    for i in 0..3 {
        let weapon = eq[i + 2];
        if let Some(want) = world.run_arm_cost(0, weapon) {
            assert_eq!(
                world.battle.swing_costs[0][i],
                u16::from(want),
                "Vahn's arm {i} (weapon {weapon:#04x})"
            );
            priced += 1;
        }
    }
    assert!(priced > 0, "the weapon skill priced none of Vahn's arms");
    eprintln!(
        "[random-live] fight: Vahn wears {:02x?}, swing costs {:?}, {priced} priced by the weapon skill",
        &eq[..5],
        world.battle.swing_costs[0]
    );
}

#[test]
fn random_tab_tables_hold_through_a_new_game_a_fight_and_a_continue() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let disc = Path::new(&disc);
    let save_dir = scratch_dir("random-live");
    let card = save_dir.join("memcard1.mcr");
    let mut log = PadLog::default();
    let mut w = HeadlessPlayWindow::open_boot_ui_in(disc, "town01", None, &save_dir)
        .expect("open the boot-UI window");

    // Title -> New Game -> the rules screen -> Start -> Yes.
    let mut frame = 0u32;
    while w.boot_ui_active() {
        assert!(frame < 12_000, "the title and rules screen never resolved");
        let pad = if w.session().host.world.run_rules.setup.is_some() {
            rules_pad(&mut w, frame)
        } else {
            title_pad(&w, frame, 0)
        };
        log.frame(&mut w, pad);
        frame += 1;
    }
    new_game_to_free_roam(&mut w, &mut log);
    assert_redeal_in_force(&w, "free roam");

    fight_swing_costs(&mut w, &mut log);
    for f in 0..30_000u32 {
        if w.session().host.world.mode == SceneMode::Field {
            break;
        }
        // Begin and confirm through the fight (the town's level-1 foe falls
        // to Vahn's arms), Cross on every results page.
        let pad = if f % 4 < 2 { mask(PadButton::Cross) } else { 0 };
        log.frame(&mut w, pad);
    }
    assert_eq!(
        w.session().host.world.mode,
        SceneMode::Field,
        "the fight ended"
    );
    assert_redeal_in_force(&w, "after the fight");

    // Save anywhere, quit, Continue.
    w.session_mut().host.world.toggles.save_anywhere = true;
    let mut f = 0u32;
    while w.save_select_phase().is_none() {
        assert!(f < 2000, "the pause menu's Save row never opened");
        let pad = if f % 8 >= 2 {
            0
        } else if !w.session().field_menu_is_open() {
            0x0008
        } else if w
            .session()
            .field_menu
            .as_ref()
            .is_some_and(|m| m.cursor() < 6)
        {
            mask(PadButton::Down)
        } else {
            mask(PadButton::Cross)
        };
        log.frame(&mut w, pad);
        f += 1;
    }
    save_into_block_one(&mut w, &mut log, &card);
    drop(w);
    let w = relaunch_and_continue(disc, &save_dir);
    assert_redeal_in_force(&w, "after the Continue");
    let _ = std::fs::remove_dir_all(&save_dir);
}

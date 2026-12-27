use super::*;
use legaia_engine_menus::field_menu::{
    FieldMenuGate, FieldMenuPhase, FieldMenuRow, FieldMenuSession,
};

fn fresh_world() -> World {
    let mut world = World::new();
    // Three placeholder records with non-zero max HP/MP so the
    // status / spell builders include them.
    world.party.roster = legaia_save::Party::zeroed(3);
    for member in &mut world.party.roster.members {
        let mut hms = member.hp_mp_sp();
        hms.hp_cur = 50;
        hms.hp_max = 100;
        hms.mp_cur = 10;
        hms.mp_max = 30;
        member.set_hp_mp_sp(hms);
    }
    world.party.inventory.insert(0x77, 3); // Healing Leaf (real item id)
    world.party.party_leader_slot = Some(0);
    world.set_item_catalog(legaia_engine_menus::items::ItemCatalog::vanilla());
    world
}

fn fresh_save_slots() -> SaveRack {
    SaveRack::Blocks(
        (0..3)
            .map(legaia_engine_menus::save_select::SlotSnapshot::empty)
            .collect(),
    )
}

fn build(row: FieldMenuRow, world: &World) -> FieldMenuSubsession {
    FieldMenuSubsession::build(
        row,
        world,
        &OptionsState::default(),
        &fresh_save_slots(),
        &ChainLibrary::new(),
        &SpellCatalog::vanilla(),
        &EquipmentTable::new(),
    )
}

/// Every pause-menu level readout reads the record's `+0x130` byte, so a
/// level cheat shows on Status and on the Magic caster window alike, and
/// survives the ability-bitfield rebuild (`+0xF4..+0x103`) the battle-stat
/// refresh runs.
#[test]
fn status_and_magic_read_the_live_level() {
    let mut w = fresh_world();
    w.party.roster.members[0].set_level(30);
    w.party.roster.members[0].set_ability_bits([0; legaia_save::ABILITY_BITS_LEN]);
    assert_eq!(status_snapshots(&w)[0].level, 30);
    match build(FieldMenuRow::Magic, &w) {
        FieldMenuSubsession::Spells(s) => {
            let m = legaia_engine_menus::pause_screens::magic_screen_model(&s, None);
            assert_eq!(m.casters[0].1, 30);
        }
        _ => panic!("expected Spells"),
    }
}

#[test]
fn build_items_returns_inventory_session() {
    let w = fresh_world();
    let s = build(FieldMenuRow::Items, &w);
    assert_eq!(s.row(), FieldMenuRow::Items);
    assert!(matches!(s, FieldMenuSubsession::Items(_)));
}

/// A Throw Out discard reaches the world bag through
/// `apply_inventory_outcome` even when the session ends without a
/// completed use (the retail delete zeroes the whole bag-slot pair).
#[test]
fn throw_out_discard_applies_to_world_inventory() {
    use legaia_engine_system::input::PadButton;
    let mut w = fresh_world();
    let FieldMenuSubsession::Items(mut s) = build(FieldMenuRow::Items, &w) else {
        panic!("items session");
    };
    let press = |s: &mut legaia_engine_menus::pause_screens::PauseItemsSession, b: PadButton| {
        s.input_pad_edge(b.mask());
    };
    press(&mut s, PadButton::Down); // -> Throw Out
    press(&mut s, PadButton::Cross); // into the discard list
    press(&mut s, PadButton::Cross); // open the confirm (No)
    press(&mut s, PadButton::Up); // -> Yes
    press(&mut s, PadButton::Cross); // discard the 0x77 stack
    press(&mut s, PadButton::Circle); // back off the command window
    assert!(s.is_done());
    apply_inventory_outcome(&s.inner, &mut w);
    assert!(
        !w.party.inventory.contains_key(&0x77),
        "the whole stack is discarded"
    );
}

/// An equipped slot prints the item's name from the staged item table,
/// not its raw id; an empty slot stays blank.
/// The grid prints the stat block `FUN_801CF650` sums: the record's word plus
/// the worn gear (`menu_status_skills_conc_retail`: ATK 364 over a growth of 150).
#[test]
fn status_grid_folds_the_worn_equipment() {
    use legaia_engine_battle::battle_stats::{EquipmentTable, ItemModifier};
    let mut w = World::new();
    w.party.roster = legaia_save::Party::zeroed(1);
    let member = &mut w.party.roster.members[0];
    let mut hms = member.hp_mp_sp();
    hms.hp_max = 100;
    hms.hp_cur = 100;
    member.set_hp_mp_sp(hms);
    let mut equip = member.equipment();
    equip.slots[2] = 0x30;
    member.set_equipment(equip);
    let mut table = EquipmentTable::new();
    table.set(
        0x30,
        ItemModifier {
            atk: 40,
            ..Default::default()
        },
    );
    w.set_equipment_table(table);
    let base = w.party.roster.members[0].live_stats().atk;
    assert_eq!(status_snapshots(&w)[0].stats[0].0, base + 40);
}

#[test]
fn status_equipment_rows_print_item_names() {
    let mut w = fresh_world();
    let mut names = vec![None; 256];
    names[0x43] = Some("Survival Knife".to_string());
    w.menu.text = Some(legaia_engine_menus::pause_screens::MenuTextTables {
        item_names: Some(legaia_game_tables::item_names::ItemNameTable::from_names(
            names,
        )),
        ..Default::default()
    });
    let mut eq = w.party.roster.members[0].equipment();
    eq.slots.fill(0);
    // Vahn's weapon byte is `2`; byte `1` is the head row.
    eq.slots[2] = 0x43;
    eq.slots[1] = 0x44;
    w.party.roster.members[0].set_equipment(eq);
    let snap = &status_snapshots(&w)[0];
    assert_eq!(snap.equip[0].item_name, "Survival Knife");
    assert_eq!(snap.equip[1].item_name, "#44", "no name staged");
    assert_eq!(snap.equip[2].item_name, "");
}

#[test]
fn build_status_snapshots_skip_empty_roster_slots() {
    let mut w = fresh_world();
    // Zero one member's max HP - they should drop out of the snapshot.
    let mut hms = w.party.roster.members[2].hp_mp_sp();
    hms.hp_max = 0;
    w.party.roster.members[2].set_hp_mp_sp(hms);
    let snaps = status_snapshots(&w);
    assert_eq!(snaps.len(), 2);
}

/// A lone traveller's status list is the lone traveller, even though
/// every roster record is populated (the New Game template seeds all of
/// them), and a non-identity party lists its members in party order.
#[test]
fn status_snapshots_list_the_present_party_only() {
    let mut w = fresh_world();
    w.install_present_party_list(vec![0]);
    let slots: Vec<u8> = status_snapshots(&w).iter().map(|s| s.slot).collect();
    assert_eq!(slots, vec![0]);
    w.install_present_party_list(vec![2, 0]);
    let slots: Vec<u8> = status_snapshots(&w).iter().map(|s| s.slot).collect();
    assert_eq!(slots, vec![2, 0]);
}

/// The Items and Magic pickers list the present party in party-list order,
/// as the Status list does: retail hands the cursor kernel the party count
/// and resolves the picked row through the roster id bytes (`FUN_801D8308`
/// `0x801D83C0` / `0x801D851C`, `FUN_801D9594` `0x801D964C` / `0x801D96BC`).
/// Walking every roster record offered members who are not in the party as
/// targets, and a heal used on one was spent on nobody the player holds.
#[test]
fn item_and_spell_pickers_list_the_present_party_only() {
    let mut w = fresh_world();
    w.install_present_party_list(vec![0]);
    match build(FieldMenuRow::Items, &w) {
        FieldMenuSubsession::Items(p) => {
            let slots: Vec<u8> = p.inner.targets.iter().map(|t| t.slot).collect();
            assert_eq!(slots, vec![0], "a lone traveller is the only item target");
        }
        _ => panic!("expected Items variant"),
    }
    w.install_present_party_list(vec![2, 0]);
    match build(FieldMenuRow::Items, &w) {
        FieldMenuSubsession::Items(p) => {
            let slots: Vec<u8> = p.inner.targets.iter().map(|t| t.slot).collect();
            assert_eq!(slots, vec![2, 0], "party-list order, by roster id");
        }
        _ => panic!("expected Items variant"),
    }
    match build(FieldMenuRow::Magic, &w) {
        FieldMenuSubsession::Spells(sm) => {
            let casters: Vec<u8> = sm.party().iter().map(|c| c.slot).collect();
            let targets: Vec<u8> = sm.targets().iter().map(|t| t.slot).collect();
            assert_eq!(casters, vec![2, 0]);
            assert_eq!(targets, vec![2, 0]);
        }
        _ => panic!("expected Spells variant"),
    }
}

#[test]
fn build_spells_session_population() {
    let w = fresh_world();
    let s = build(FieldMenuRow::Magic, &w);
    match s {
        FieldMenuSubsession::Spells(sm) => {
            assert_eq!(sm.party().len(), 3);
            assert_eq!(sm.targets().len(), 3);
        }
        _ => panic!("expected Spells variant"),
    }
}

#[test]
fn build_save_uses_save_mode() {
    let w = fresh_world();
    let s = build(FieldMenuRow::Save, &w);
    match s {
        FieldMenuSubsession::Save(ss) => {
            assert_eq!(ss.mode(), SaveSelectMode::Save);
            assert_eq!(ss.slots().len(), 3);
        }
        _ => panic!("expected Save"),
    }
}

/// Presses over "Now checking" sound nothing; the press that starts the
/// check does.
#[test]
fn the_card_check_silences_the_pad() {
    use legaia_engine_menus::menu_cues::MenuBlip;
    use legaia_engine_menus::save_select::{SelectInput, SlotSnapshot};
    use legaia_engine_system::input::PadButton;
    let mut session = SaveSelectSession::new(SaveSelectMode::Load, vec![SlotSnapshot::empty(0)]);
    session.set_card_slots_mode(true);
    session.set_now_checking_frames(5);
    let mut sub = FieldMenuSubsession::Save(session);
    let (cross, right) = (PadButton::Cross.mask(), PadButton::Right.mask());
    let blip = |sub: &FieldMenuSubsession, pad| pause_frame_blip(pad, false, None, Some(sub));
    assert_eq!(blip(&sub, cross), Some(MenuBlip::Confirm));
    if let FieldMenuSubsession::Save(s) = &mut sub {
        s.tick(SelectInput {
            cross: true,
            ..Default::default()
        });
        assert!(s.card_busy());
    }
    assert_eq!(blip(&sub, cross), None);
    assert_eq!(blip(&sub, right), None);
}

/// The Equip row opens on retail's character picker (`0x12`): Down walks
/// the present party and re-points the screen at the hovered member,
/// Cross hands the pad to the slot browse, and the browse's cancel comes
/// back to the picker rather than leaving the screen.
#[test]
fn equip_opens_on_the_character_picker() {
    let mut w = fresh_world();
    w.install_present_party_list(vec![0, 1]);
    let mut s = build(FieldMenuRow::Equip, &w);
    let state = |s: &FieldMenuSubsession| match s {
        FieldMenuSubsession::Equip {
            char_slot, picking, ..
        } => (*char_slot, *picking),
        _ => panic!("expected Equip"),
    };
    assert_eq!(state(&s), (0, true));
    tick_open_subsession(&mut s, PadButton::Down.mask(), None, &mut w);
    assert_eq!(state(&s), (1, true));
    tick_open_subsession(&mut s, PadButton::Down.mask(), None, &mut w);
    assert_eq!(state(&s), (0, true), "Down wraps past the last member");
    tick_open_subsession(&mut s, PadButton::Up.mask(), None, &mut w);
    assert_eq!(state(&s), (1, true), "and Up past the first");
    tick_open_subsession(&mut s, PadButton::Cross.mask(), None, &mut w);
    assert_eq!(state(&s), (1, false));
    tick_open_subsession(&mut s, PadButton::Circle.mask(), None, &mut w);
    assert_eq!(state(&s), (1, true));
    assert!(!s.is_done());
    tick_open_subsession(&mut s, PadButton::Circle.mask(), None, &mut w);
    assert!(s.is_done());
}

/// The Status and Equip pickers share retail's party cursor
/// `DAT_801E46C4`: Status left on the third member reopens on it, the Equip
/// picker opens there too and its own walk carries back to Status, and the
/// page does not survive the close (the root picker rewrites
/// `DAT_801E46C0`, so Status always reopens on Condition). The menu's open
/// zeroes the cursor (`FUN_801DC6B4` state 0).
#[test]
fn status_and_equip_reopen_on_the_shared_party_cursor() {
    use legaia_engine_menus::status_screen::STATUS_PAGE_CONDITION;
    let mut w = fresh_world();
    w.install_present_party_list(vec![0, 1, 2]);
    let status = |s: &FieldMenuSubsession| match s {
        FieldMenuSubsession::Status(st) => (st.cursor(), st.page()),
        _ => panic!("expected Status"),
    };
    let equip_slot = |s: &FieldMenuSubsession| match s {
        FieldMenuSubsession::Equip { char_slot, .. } => *char_slot,
        _ => panic!("expected Equip"),
    };
    let mut s = build(FieldMenuRow::Status, &w);
    assert_eq!(status(&s), (0, STATUS_PAGE_CONDITION));
    for edge in [PadButton::Down, PadButton::Down, PadButton::Right] {
        tick_open_subsession(&mut s, edge.mask(), None, &mut w);
    }
    assert_eq!(status(&s), (2, 1));
    tick_open_subsession(&mut s, PadButton::Circle.mask(), None, &mut w);
    assert!(s.is_done());
    let mut s = build(FieldMenuRow::Status, &w);
    assert_eq!(
        status(&s),
        (2, STATUS_PAGE_CONDITION),
        "member kept, page not"
    );
    tick_open_subsession(&mut s, PadButton::Circle.mask(), None, &mut w);

    let mut s = build(FieldMenuRow::Equip, &w);
    assert_eq!(
        equip_slot(&s),
        2,
        "Equip opens where Status left the cursor"
    );
    tick_open_subsession(&mut s, PadButton::Up.mask(), None, &mut w);
    assert_eq!(equip_slot(&s), 1);
    tick_open_subsession(&mut s, PadButton::Circle.mask(), None, &mut w);
    assert!(s.is_done());
    let s = build(FieldMenuRow::Status, &w);
    assert_eq!(status(&s), (1, STATUS_PAGE_CONDITION));

    w.menu.party_cursor = 0;
    let s = build(FieldMenuRow::Status, &w);
    assert_eq!(status(&s), (0, STATUS_PAGE_CONDITION), "a fresh menu");
}

/// The Items single-target picker opens on the shared party cursor
/// (`FUN_801D8308` step 0 only masks it) and its walk carries to the next
/// party screen; the Magic caster picker opens on it too (the root's row-1
/// arm stages `DAT_801E46C8` from it).
#[test]
fn the_item_target_picker_walks_the_shared_party_cursor() {
    use legaia_engine_menus::inventory_use::InventoryUseState;
    let mut w = fresh_world();
    w.install_present_party_list(vec![0, 1, 2]);
    w.menu.party_cursor = 2;
    let mut s = build(FieldMenuRow::Items, &w);
    for edge in [PadButton::Cross, PadButton::Cross] {
        tick_open_subsession(&mut s, edge.mask(), None, &mut w);
    }
    let target = |s: &FieldMenuSubsession| match s {
        FieldMenuSubsession::Items(p) => match p.inner.state {
            InventoryUseState::TargetSelect { cursor, .. } => cursor,
            ref other => panic!("expected the target picker, got {other:?}"),
        },
        _ => panic!("expected Items"),
    };
    assert_eq!(target(&s), 2, "opens where the last picker left the cursor");
    tick_open_subsession(&mut s, PadButton::Up.mask(), None, &mut w);
    assert_eq!(target(&s), 1);
    assert_eq!(w.menu.party_cursor, 1);
    match build(FieldMenuRow::Status, &w) {
        FieldMenuSubsession::Status(st) => assert_eq!(st.cursor(), 1),
        _ => panic!("expected Status"),
    }
    match build(FieldMenuRow::Magic, &w) {
        FieldMenuSubsession::Spells(sm) => assert_eq!(sm.cursor(), 1),
        _ => panic!("expected Spells"),
    }
}

#[test]
fn build_equip_uses_active_leader() {
    let mut w = fresh_world();
    w.party.party_leader_slot = Some(2);
    let s = build(FieldMenuRow::Equip, &w);
    match s {
        FieldMenuSubsession::Equip { char_slot, .. } => assert_eq!(char_slot, 2),
        _ => panic!("expected Equip"),
    }
}

#[test]
fn build_options_seeds_state_from_input() {
    let w = fresh_world();
    let opts = OptionsState {
        bgm_volume: 3,
        ..OptionsState::default()
    };
    let s = FieldMenuSubsession::build(
        FieldMenuRow::Options,
        &w,
        &opts,
        &fresh_save_slots(),
        &ChainLibrary::new(),
        &SpellCatalog::vanilla(),
        &EquipmentTable::new(),
    );
    match s {
        FieldMenuSubsession::Config(o) => assert_eq!(o.state().bgm_volume, 3),
        _ => panic!("expected Config"),
    }
}

#[test]
fn tick_pad_edge_status_circle_closes() {
    let w = fresh_world();
    let mut s = build(FieldMenuRow::Status, &w);
    assert!(!s.is_done());
    s.tick_pad_edge(PadButton::Circle.mask());
    assert!(s.is_done());
}

#[test]
fn triangle_on_status_opens_the_arts_editor_for_the_shown_character() {
    let w = fresh_world();
    let mut s = build(FieldMenuRow::Status, &w);
    assert!(try_open_arts_editor(&mut s, PadButton::Triangle.mask(), &w));
    match &s {
        FieldMenuSubsession::Arts(editor) => {
            // The status panel opens on its first shown snapshot, so the
            // editor must target that member's slot - not a fixed 0.
            let expected = status_snapshots(&w).first().map(|s| s.slot).unwrap_or(0);
            assert_eq!(editor.char_slot(), expected);
        }
        _ => panic!("expected the Status session to be swapped for Arts"),
    }
    // The resume cursor parks back on Status, so closing the editor
    // returns the player where the extension was entered.
    assert_eq!(s.row(), FieldMenuRow::Status);
}

#[test]
fn every_way_out_of_the_arts_editor_lands_on_status() {
    let mut w = fresh_world();
    let mut s = build(FieldMenuRow::Status, &w);
    let press = |s: &mut FieldMenuSubsession, w: &mut World, b: PadButton| {
        let _ = tick_open_subsession(s, b.mask(), None, w);
    };
    let slot = |s: &FieldMenuSubsession| match s {
        FieldMenuSubsession::Status(st) => st.current().map(|c| c.slot),
        _ => None,
    };
    let home = slot(&s);
    press(&mut s, &mut w, PadButton::Triangle);
    assert!(matches!(s, FieldMenuSubsession::Arts(_)));
    press(&mut s, &mut w, PadButton::Circle);
    assert_eq!(slot(&s), home, "Circle on the list");
    // A new chain: three inputs, then the name, then the save.
    press(&mut s, &mut w, PadButton::Triangle);
    press(&mut s, &mut w, PadButton::Cross);
    for _ in 0..3 {
        press(&mut s, &mut w, PadButton::Left);
    }
    press(&mut s, &mut w, PadButton::Cross);
    press(&mut s, &mut w, PadButton::Cross);
    assert_eq!(slot(&s), home, "a saved chain");
    assert_eq!(w.chain_library().total_count(), 1);
}

#[test]
fn arts_editor_open_button_is_inert_outside_the_status_screen() {
    let w = fresh_world();
    for row in [FieldMenuRow::Items, FieldMenuRow::Equip, FieldMenuRow::Save] {
        let mut s = build(row, &w);
        assert!(
            !try_open_arts_editor(&mut s, PadButton::Triangle.mask(), &w),
            "{row:?} must not open the arts editor"
        );
        assert_eq!(s.row(), row);
    }
    // ...and Status itself only reacts to the documented button.
    let mut s = build(FieldMenuRow::Status, &w);
    assert!(!try_open_arts_editor(&mut s, PadButton::Cross.mask(), &w));
    assert!(matches!(s, FieldMenuSubsession::Status(_)));
}

#[test]
fn arts_editor_view_projects_live_library_and_phase() {
    use legaia_art::queue::Command;
    use legaia_engine_battle::tactical_arts_editor::SavedChain;

    let w = fresh_world();
    let mut lib = ChainLibrary::new();
    lib.save(
        0,
        SavedChain::new(
            "Combo A",
            vec![Command::Left, Command::Right, Command::Down],
        ),
    )
    .expect("in-range chain saves");
    let editor = ChainEditor::new(0, &lib);

    let view = arts_editor_view(&editor, &w);
    assert_eq!(view.phase, ArtsEditorPhaseTag::Browsing);
    assert_eq!(view.saved.len(), 1);
    assert_eq!(view.saved[0].0, "Combo A");
    // The pretty sequence is the shared one-line stringification both
    // hosts print, so it is asserted rather than re-derived per host.
    assert_eq!(view.saved[0].1, "L R D");
    assert_eq!(view.character_name, "Vahn");
    assert_eq!(view.min_len, ChainLibrary::MIN_LEN);
    assert_eq!(view.max_len, ChainLibrary::MAX_LEN);
    assert!(view.can_add_new, "1 of 8 slots used leaves room for + New");
}

#[test]
fn arts_editor_view_hides_new_row_once_the_library_is_full() {
    use legaia_art::queue::Command;
    use legaia_engine_battle::tactical_arts_editor::SavedChain;

    let w = fresh_world();
    let mut lib = ChainLibrary::new();
    for i in 0..ChainLibrary::MAX_SLOTS {
        lib.save(
            0,
            SavedChain::new(
                format!("C{i}"),
                vec![Command::Up, Command::Up, Command::Down],
            ),
        )
        .expect("library has room until MAX_SLOTS");
    }
    let view = arts_editor_view(&ChainEditor::new(0, &lib), &w);
    assert_eq!(view.saved.len(), ChainLibrary::MAX_SLOTS);
    assert!(!view.can_add_new);
}

#[test]
fn tick_pad_edge_options_circle_cancels() {
    let w = fresh_world();
    let mut s = build(FieldMenuRow::Options, &w);
    s.tick_pad_edge(PadButton::Circle.mask());
    assert!(s.is_done());
}

#[test]
fn tick_pad_edge_save_circle_cancels() {
    let w = fresh_world();
    let mut s = build(FieldMenuRow::Save, &w);
    s.tick_pad_edge(PadButton::Circle.mask());
    assert!(s.is_done());
}

#[test]
fn tick_pad_edge_equip_circle_cancels() {
    let w = fresh_world();
    let mut s = build(FieldMenuRow::Equip, &w);
    s.tick_pad_edge(PadButton::Circle.mask());
    assert!(s.is_done());
}

#[test]
fn tick_pad_edge_inventory_circle_cancels() {
    let w = fresh_world();
    let mut s = build(FieldMenuRow::Items, &w);
    s.tick_pad_edge(PadButton::Circle.mask());
    assert!(s.is_done());
}

#[test]
fn tick_pad_edge_spells_circle_cancels() {
    let w = fresh_world();
    let mut s = build(FieldMenuRow::Magic, &w);
    s.tick_pad_edge(PadButton::Circle.mask());
    assert!(s.is_done());
}

/// A swap reaches the record on the frame of the press: the character picker
/// rebuilds its session from the live record, so Best Equipment or a slot
/// commit on one member has to survive walking to the next.
#[test]
fn a_commit_is_live_before_the_character_picker_rebuilds() {
    let mut w = fresh_world();
    w.install_present_party_list(vec![0, 1]);
    w.party.inventory.clear();
    w.party.inventory.insert(0x25, 1);
    let mut equip_table = EquipmentTable::new();
    equip_table.set(
        0x25,
        legaia_engine_battle::battle_stats::ItemModifier::default(),
    );
    let mut s = FieldMenuSubsession::build(
        FieldMenuRow::Equip,
        &w,
        &OptionsState::default(),
        &fresh_save_slots(),
        &ChainLibrary::new(),
        &SpellCatalog::vanilla(),
        &equip_table,
    );
    let press = |s: &mut FieldMenuSubsession, w: &mut World, button: PadButton| {
        tick_open_subsession(s, button.mask(), None, w);
    };
    press(&mut s, &mut w, PadButton::Cross);
    press(&mut s, &mut w, PadButton::Down);
    press(&mut s, &mut w, PadButton::Down);
    press(&mut s, &mut w, PadButton::Cross);
    press(&mut s, &mut w, PadButton::Cross);
    assert_eq!(w.party.roster.members[0].equipment().slots[1], 0x25);
    assert_eq!(w.party.inventory.get(&0x25), None);
    press(&mut s, &mut w, PadButton::Circle);
    press(&mut s, &mut w, PadButton::Down);
    press(&mut s, &mut w, PadButton::Up);
    assert_eq!(w.party.roster.members[0].equipment().slots[1], 0x25);
    let FieldMenuSubsession::Equip { session, .. } = &s else {
        panic!("expected Equip variant");
    };
    assert_eq!(session.record().equip[1], 0x25);
}

#[test]
fn apply_equip_swaps_writes_back_to_roster() {
    let mut w = fresh_world();
    // EquipSession's items_for_slot encodes target slot in the upper
    // 3 bits (slot = id >> 5). Use 0x25 for slot 1 so we don't
    // collide with the Healing Leaf (id 0x01, which also sorts into
    // slot 0).
    w.party.inventory.clear();
    w.party.inventory.insert(0x25, 1);
    let mut equip_table = EquipmentTable::new();
    equip_table.set(
        0x25,
        legaia_engine_battle::battle_stats::ItemModifier::default(),
    );
    let mut s = FieldMenuSubsession::build(
        FieldMenuRow::Equip,
        &w,
        &OptionsState::default(),
        &fresh_save_slots(),
        &ChainLibrary::new(),
        &SpellCatalog::vanilla(),
        &equip_table,
    );
    // Slot-browse row 0 is Best Equipment, so slot 1 (where item 0x25
    // lives) is row 2: two steps down, confirm into the item picker,
    // confirm the single item, which commits it.
    // The Equip row opens on its character picker; confirm hands the pad
    // to the slot browse.
    s.tick_pad_edge(PadButton::Cross.mask());
    for _ in 0..2 {
        s.tick_pad_edge(PadButton::Down.mask());
    }
    for _ in 0..2 {
        s.tick_pad_edge(PadButton::Cross.mask());
    }
    assert!(!s.is_done(), "a commit leaves the slot browse up");
    if let FieldMenuSubsession::Equip {
        session, char_slot, ..
    } = &mut s
    {
        assert!(apply_equip_swaps(session, *char_slot, &mut w));
        // Roster member 0's slot 1 byte now matches the equipped id.
        assert_eq!(w.party.roster.members[0].equipment().slots[1], 0x25);
        // ...and the equipped item LEFT the bag (no duplication). Slot 1 was
        // empty, so nothing is returned.
        assert_eq!(
            w.party.inventory.get(&0x25),
            None,
            "equipped item must be removed from the bag (no duplication)"
        );
    } else {
        panic!("expected Equip variant");
    }
}

/// The Best Equipment row (slot-browse row 0) commits on the session's own
/// record and does not end the session, so its swaps reach the world when the
/// session closes - on a cancel as well, since retail's applier
/// (`FUN_801CF760`) has already written the record by then.
#[test]
fn best_equipment_reaches_the_roster_when_the_session_is_cancelled() {
    let mut w = fresh_world();
    w.party.inventory.clear();
    // Without disc restrictions the id's upper bits name the engine slot:
    // `0x45 >> 5` is slot 2, body armour, which ranks on its defence.
    w.party.inventory.insert(0x45, 1);
    let mut equip_table = EquipmentTable::new();
    equip_table.set(
        0x45,
        legaia_engine_battle::battle_stats::ItemModifier {
            udf: 8,
            ldf: 7,
            ..Default::default()
        },
    );
    let mut s = FieldMenuSubsession::build(
        FieldMenuRow::Equip,
        &w,
        &OptionsState::default(),
        &fresh_save_slots(),
        &ChainLibrary::new(),
        &SpellCatalog::vanilla(),
        &equip_table,
    );
    // Character picker, then Best Equipment on row 0, then back out.
    s.tick_pad_edge(PadButton::Cross.mask());
    s.tick_pad_edge(PadButton::Cross.mask());
    for _ in 0..3 {
        if !s.is_done() {
            s.tick_pad_edge(PadButton::Circle.mask());
        }
    }
    assert!(s.is_done());
    let FieldMenuSubsession::Equip {
        session, char_slot, ..
    } = &mut s
    else {
        panic!("expected Equip variant");
    };
    assert_eq!(session.swaps().len(), 1);
    assert!(apply_equip_swaps(session, *char_slot, &mut w));
    assert!(
        w.party.roster.members[0].equipment().slots.contains(&0x45),
        "the swap Best Equipment made must be on the live record"
    );
    assert_eq!(
        w.party.inventory.get(&0x45),
        None,
        "and the item it put on must have left the bag"
    );
}

/// Equipping over an occupied slot returns the swapped-out item to the bag
/// and removes the newly-equipped one - no item loss, no duplication.
#[test]
fn apply_equip_swaps_returns_the_swapped_out_item_to_the_bag() {
    let mut w = fresh_world();
    w.party.inventory.clear();
    w.party.inventory.insert(0x25, 1);
    // Pre-equip a different slot-1 item (0x26 >> 5 == 1) on member 0.
    let mut eq = w.party.roster.members[0].equipment();
    eq.slots[1] = 0x26;
    w.party.roster.members[0].set_equipment(eq);

    let mut equip_table = EquipmentTable::new();
    equip_table.set(
        0x25,
        legaia_engine_battle::battle_stats::ItemModifier::default(),
    );
    equip_table.set(
        0x26,
        legaia_engine_battle::battle_stats::ItemModifier::default(),
    );
    let mut s = FieldMenuSubsession::build(
        FieldMenuRow::Equip,
        &w,
        &OptionsState::default(),
        &fresh_save_slots(),
        &ChainLibrary::new(),
        &SpellCatalog::vanilla(),
        &equip_table,
    );
    // Row 2 is slot 1. The slot is occupied, so its candidate list leads with
    // the Remove row and opens one row below it, on 0x25.
    // The Equip row opens on its character picker; confirm hands the pad
    // to the slot browse.
    s.tick_pad_edge(PadButton::Cross.mask());
    for _ in 0..2 {
        s.tick_pad_edge(PadButton::Down.mask());
    }
    s.tick_pad_edge(PadButton::Cross.mask());
    s.tick_pad_edge(PadButton::Cross.mask());
    assert!(!s.is_done());
    let FieldMenuSubsession::Equip {
        session, char_slot, ..
    } = &mut s
    else {
        panic!("expected Equip variant");
    };
    assert_eq!(session.swaps(), [(1, 0x26, 0x25)]);
    assert!(apply_equip_swaps(session, *char_slot, &mut w));
    assert_eq!(w.party.roster.members[0].equipment().slots[1], 0x25);
    // 0x25 left the bag, 0x26 came back into it.
    assert_eq!(
        w.party.inventory.get(&0x25),
        None,
        "equipped item left the bag"
    );
    assert_eq!(
        w.party.inventory.get(&0x26),
        Some(&1),
        "swapped-out item returned to the bag"
    );
}

/// Op `0x49`'s save-point row (`49 01 00`) opens the pause menu with entry
/// context kind 1; the hosts' root-list step builds the save sub-session.
#[test]
fn kind_one_opens_the_menu_on_the_save_screen_and_its_exit_ends_the_menu() {
    let mut session = FieldMenuSession::new();
    session.set_gate(FieldMenuGate {
        entry_context_kind: Some(1),
        // A field scene: the root Save row is greyed, and the save point
        // must not go through it.
        save_allowed: false,
    });
    session.open_entry_screen();
    assert_eq!(
        session.phase(),
        FieldMenuPhase::Suspended {
            row: FieldMenuRow::Save
        }
    );
    // Every host's root-list step builds the sub-session from this state.
    assert_eq!(tick_root_list(&mut session, 0), Some(FieldMenuRow::Save));
    // The hosts resume with `close = false`; there is no picker to return to.
    let _ = session.resume(false);
    assert!(
        session.outcome().is_some(),
        "the save screen's exit ends the menu"
    );

    // Contrast: the same row reached from the picker returns to the picker.
    let mut session = FieldMenuSession::new();
    session.set_gate(FieldMenuGate {
        entry_context_kind: None,
        save_allowed: true,
    });
    session.open_entry_screen();
    assert!(matches!(session.phase(), FieldMenuPhase::Browsing { .. }));
}

fn expansion_world() -> World {
    let mut world = fresh_world();
    let mut files = legaia_expansion_format::PackFiles::new();
    files.insert(
        "pack.toml".into(),
        b"id = \"t\"\nname = \"Test Pack\"\nversion = \"1.0.0\"\n".to_vec(),
    );
    files.insert(
        "maps/hall.toml".into(),
        b"name = \"Hall\"\nbase = { scene = { kind = \"scene\", name = \"tower\" } }\n[tiles]\nrows = [\".\"]\n[[spawns]]\nid = \"a\"\n".to_vec(),
    );
    files.insert(
        "quests.toml".into(),
        b"[[challenges]]\nid = \"c\"\ntitle = \"Chal\"\n".to_vec(),
    );
    let pack = legaia_expansion_format::ExpansionPack::from_files(&files).expect("parses");
    world
        .activate_expansion(std::sync::Arc::new(pack))
        .expect("activates");
    world
}

/// Select on the root list opens the Journal only while a pack is active,
/// and the root resumes on the row it was opened over.
#[test]
fn select_opens_the_journal_only_with_a_pack() {
    let select = PadButton::Select.mask();
    let mut menu = FieldMenuSession::new();
    assert!(
        journal_on_select(select, &fresh_world()).is_none(),
        "no pack"
    );
    let world = expansion_world();
    assert!(journal_on_select(PadButton::Cross.mask(), &world).is_none());
    let _ = tick_root_list(&mut menu, PadButton::Down.mask());
    let view = journal_on_select(select, &world).expect("a pack is active");
    assert_eq!(view.pack_name, "Test Pack");
    let sub = open_journal(&mut menu, view).expect("opens over the browsing root");
    assert!(matches!(sub, FieldMenuSubsession::Journal { .. }));
    assert_eq!(
        menu.phase(),
        FieldMenuPhase::Suspended {
            row: FieldMenuRow::Magic
        }
    );
    let _ = menu.resume(false);
    assert_eq!(menu.phase(), FieldMenuPhase::Browsing { cursor: 1 });
}

/// The Travel page's pick closes the menu and leaves the request for the
/// scene host; the Challenges page arms its pick. Travel offers a map once
/// the party has entered it (or under the Unlock Travel cheat).
#[test]
fn the_journal_travels_and_arms_challenges() {
    let mut world = expansion_world();
    let mut menu = FieldMenuSession::new();
    let unvisited = journal_on_select(PadButton::Select.mask(), &world).unwrap();
    assert!(unvisited.maps.is_empty(), "no map entered yet");
    assert_eq!(unvisited.maps_total, 1);
    world.toggles.travel_all_maps = true;
    let unlocked = journal_on_select(PadButton::Select.mask(), &world).unwrap();
    assert_eq!(unlocked.maps.len(), 1, "the cheat lists every map");
    world.toggles.travel_all_maps = false;
    world.expansion_notify(legaia_engine_expansion::quest::QuestEvent::SceneEntered(
        "hall".into(),
    ));
    let view = journal_on_select(PadButton::Select.mask(), &world).unwrap();
    assert_eq!(view.maps.len(), 1, "entered once, offered from then on");
    let mut sub = open_journal(&mut menu, view.clone()).unwrap();
    // Left wraps from Quests to the last page (Arts), then Items, then
    // Travel.
    for edge in [
        PadButton::Left.mask(),
        PadButton::Left.mask(),
        PadButton::Left.mask(),
        PadButton::Cross.mask(),
    ] {
        tick_open_subsession(&mut sub, edge, None, &mut world);
    }
    assert!(sub.is_done());
    let done = finish_subsession(sub, &mut world);
    assert!(done.close_menu, "travel closes the menu");
    assert_eq!(
        world.take_expansion_travel(),
        Some(("hall".into(), String::new()))
    );

    let mut sub = open_journal(&mut FieldMenuSession::new(), view).unwrap();
    for edge in [PadButton::Right.mask(), PadButton::Cross.mask()] {
        tick_open_subsession(&mut sub, edge, None, &mut world);
    }
    let done = finish_subsession(sub, &mut world);
    assert!(!done.close_menu);
    assert_eq!(
        world
            .expansion
            .quests
            .challenge
            .as_ref()
            .map(|c| c.id.as_str()),
        Some("c")
    );
}

/// Retail's apply screens step back to their own cursor (`FUN_801D8308`): a
/// heal takes one copy and the screen stays on the target panel while somebody
/// is still short of HP, and the screen does not finish.
#[test]
fn a_use_leaves_the_items_screen_up() {
    let mut w = fresh_world();
    w.party.inventory.insert(0x77, 3);
    {
        let m = &mut w.party.roster.members[0];
        let mut h = m.hp_mp_sp();
        h.hp_max = 1000;
        h.hp_cur = 1;
        m.set_hp_mp_sp(h);
    }
    let mut s = build(FieldMenuRow::Items, &w);
    let cross = PadButton::Cross.mask();
    let _ = tick_open_subsession(&mut s, cross, None, &mut w);
    let _ = tick_open_subsession(&mut s, cross, None, &mut w);
    let FieldMenuSubsession::Items(items) = &s else {
        panic!("Items");
    };
    assert!(items.target_select(), "the target panel opened");
    let _ = tick_open_subsession(&mut s, cross, None, &mut w);
    assert!(!s.is_done(), "the screen outlives the use");
    assert_eq!(w.party.inventory.get(&0x77).copied(), Some(2));
    let FieldMenuSubsession::Items(items) = &s else {
        panic!("Items");
    };
    assert!(items.target_select(), "Vahn is still short of HP");
}

/// The same after an Incense confirm was opened and turned down on the way:
/// the finished route stays readable, and read as a live one it ended the
/// screen on the next item's use.
#[test]
fn a_use_after_a_declined_incense_leaves_the_items_screen_up() {
    let mut w = fresh_world();
    w.party.inventory.clear();
    w.party.inventory.insert(0x77, 3);
    w.party.inventory.insert(0x8A, 3);
    {
        let m = &mut w.party.roster.members[0];
        let mut h = m.hp_mp_sp();
        h.hp_max = 1000;
        h.hp_cur = 1;
        m.set_hp_mp_sp(h);
    }
    let mut s = build(FieldMenuRow::Items, &w);
    let (cross, circle) = (PadButton::Cross.mask(), PadButton::Circle.mask());
    let (up, down) = (PadButton::Up.mask(), PadButton::Down.mask());
    for pad in [cross, down, cross] {
        let _ = tick_open_subsession(&mut s, pad, None, &mut w);
    }
    let FieldMenuSubsession::Items(items) = &s else {
        panic!("Items");
    };
    assert!(items.special_use().is_some(), "the Incense confirm opened");
    for pad in [circle, up, cross] {
        let _ = tick_open_subsession(&mut s, pad, None, &mut w);
    }
    let FieldMenuSubsession::Items(items) = &s else {
        panic!("Items");
    };
    assert!(items.target_select(), "the target panel opened");
    let _ = tick_open_subsession(&mut s, cross, None, &mut w);
    assert!(!s.is_done(), "the screen outlives the use");
    assert_eq!(w.party.inventory.get(&0x77).copied(), Some(2));
    assert_eq!(w.party.inventory.get(&0x8A).copied(), Some(3));
}

/// The target step's confirm sounds the apply screen's own cue: `0x25` on
/// the call after the heal's confirm (`FUN_801D8308`, `0x801D8458` then
/// `0x801D84B8`), `0x23` on a member the validator turns down
/// (`0x801D8480`). Every other edge keeps the pickers' rule.
#[test]
fn an_item_use_sounds_0x25_and_a_refused_member_0x23() {
    use legaia_engine_menus::menu_cues::MenuBlip;
    let mut w = fresh_world();
    {
        let m = &mut w.party.roster.members[1];
        let mut h = m.hp_mp_sp();
        h.hp_cur = 0;
        m.set_hp_mp_sp(h);
    }
    let mut s = build(FieldMenuRow::Items, &w);
    let cross = PadButton::Cross.mask();
    // The command window's Use and the list's row sound the confirm `0x20`
    // (`FUN_801D7C00`, `0x801D7D64`; the kernel's `0x80032D24`).
    assert_eq!(s.confirm_blip(cross), Some(MenuBlip::Confirm));
    let _ = tick_open_subsession(&mut s, cross, None, &mut w);
    assert_eq!(s.confirm_blip(cross), Some(MenuBlip::Confirm));
    let _ = tick_open_subsession(&mut s, cross, None, &mut w);
    let FieldMenuSubsession::Items(items) = &s else {
        panic!("Items");
    };
    assert!(items.target_select(), "the target panel opened");
    // Vahn is short of HP: the confirm uses the leaf, and its call
    // silences the pick (`0x801D8458`).
    assert_eq!(s.confirm_blip(cross), Some(MenuBlip::Silent));
    assert_eq!(pause_frame_blip(cross, false, None, Some(&s)), None);
    assert_eq!(
        pause_frame_blip(PadButton::Down.mask(), false, None, Some(&s)),
        Some(MenuBlip::Cursor)
    );
    // The preview spends nothing.
    assert_eq!(w.party.inventory.get(&0x77).copied(), Some(3));
    // The use lands; the next call pushes `0x25` whatever the pad holds
    // (`0x801D84B8`), and the call after it is the picker's again.
    let _ = tick_open_subsession(&mut s, cross, None, &mut w);
    assert_eq!(w.party.inventory.get(&0x77).copied(), Some(2));
    assert_eq!(
        pause_frame_blip(0, false, None, Some(&s)),
        Some(MenuBlip::Use)
    );
    let _ = tick_open_subsession(&mut s, 0, None, &mut w);
    assert_eq!(pause_frame_blip(0, false, None, Some(&s)), None);
    // Noa has fallen: a leaf cannot reach her.
    let _ = tick_open_subsession(&mut s, PadButton::Down.mask(), None, &mut w);
    assert_eq!(s.confirm_blip(cross), Some(MenuBlip::Refuse));
}

/// Arrange sorts the bag itself (`FUN_801D64A8` swaps the physical slot
/// pairs), so the order outlives the screen: the next Items screen, the
/// battle window and the save all read the sorted bag.
#[test]
fn arrange_sorts_the_bag_not_only_the_screen() {
    let mut w = fresh_world();
    w.party.inventory = legaia_engine_menus::item_bag::ItemBag::from_slots(&[
        (0x79, 1),
        (0x00, 0),
        (0x78, 2),
        (0x77, 3),
    ]);
    let mut s = build(FieldMenuRow::Items, &w);
    tick_open_subsession(&mut s, PadButton::Down.mask(), None, &mut w);
    tick_open_subsession(&mut s, PadButton::Down.mask(), None, &mut w);
    tick_open_subsession(&mut s, PadButton::Cross.mask(), None, &mut w);
    // No rank table installed: the id order.
    assert_eq!(
        &w.party.inventory.slots()[..4],
        &[(0x77, 3), (0x78, 2), (0x79, 1), (0x00, 0)]
    );
    let FieldMenuSubsession::Items(items) = &s else {
        panic!("expected Items");
    };
    let ids: Vec<u8> = items.rows.iter().map(|r| r.id).collect();
    assert_eq!(
        ids,
        vec![0x77, 0x78, 0x79],
        "the rows are rebuilt over the sorted bag"
    );
}

/// A direction the open screen's picker does not read makes no sound: the
/// row picker `FUN_801D688C` reads Up and Down only, the list kernel
/// `FUN_80032A44` turns a page only where there is one, and the status pager
/// reads all four.
#[test]
fn a_direction_sounds_only_where_the_screen_reads_it() {
    use legaia_engine_menus::menu_cues::MenuBlip;
    let mut w = fresh_world();
    let blip =
        |b: PadButton, s: &FieldMenuSubsession| pause_frame_blip(b.mask(), false, None, Some(s));
    // The root list.
    let root = legaia_engine_menus::field_menu::FieldMenuSession::new();
    let at_root = |b: PadButton| pause_frame_blip(b.mask(), true, Some(&root), None);
    assert_eq!(at_root(PadButton::Down), Some(MenuBlip::Cursor));
    assert_eq!(at_root(PadButton::Right), None);
    // Options: Left and Right are silent, a row opens its popup with 0x36
    // and the popup commits with 0x20.
    let mut s = build(FieldMenuRow::Options, &w);
    assert_eq!(blip(PadButton::Left, &s), None);
    assert_eq!(blip(PadButton::Up, &s), Some(MenuBlip::Cursor));
    assert_eq!(blip(PadButton::Cross, &s), Some(MenuBlip::Pick));
    let _ = tick_open_subsession(&mut s, PadButton::Cross.mask(), None, &mut w);
    assert_eq!(blip(PadButton::Right, &s), None);
    assert_eq!(blip(PadButton::Cross, &s), Some(MenuBlip::Confirm));
    // Items: the command window, then a one-page list with nowhere to turn.
    let mut s = build(FieldMenuRow::Items, &w);
    assert_eq!(blip(PadButton::Right, &s), None);
    let _ = tick_open_subsession(&mut s, PadButton::Cross.mask(), None, &mut w);
    assert_eq!(blip(PadButton::Right, &s), None);
    assert_eq!(blip(PadButton::Down, &s), Some(MenuBlip::Cursor));
    // Status: the pager sounds all four, and the Skills page has no list.
    let mut s = build(FieldMenuRow::Status, &w);
    assert_eq!(blip(PadButton::Cross, &s), Some(MenuBlip::Confirm));
    assert_eq!(blip(PadButton::Right, &s), Some(MenuBlip::Cursor));
    let _ = tick_open_subsession(&mut s, PadButton::Right.mask(), None, &mut w);
    assert_eq!(blip(PadButton::Cross, &s), Some(MenuBlip::Refuse));
}

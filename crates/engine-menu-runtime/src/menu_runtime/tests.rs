use super::*;
use legaia_save::{CharacterRecord, EquipmentSlots, SpellList};

#[test]
fn an_empty_bag_greys_every_shop_root_row_below_buy() {
    use legaia_engine_menus::shop::{SHOP_INK_GREY, SHOP_INK_NORMAL, ShopLabel, ShopLabels};
    let labels = ShopLabels {
        picker: [
            ShopLabel(b"b".to_vec()),
            ShopLabel(b"s".to_vec()),
            ShopLabel(b"q".to_vec()),
        ],
        ..Default::default()
    };
    let full = shop_root_labels(&labels, false, true);
    let rows: Vec<_> = full.iter().map(|r| (r.0.as_str(), r.1)).collect();
    assert_eq!(
        rows,
        vec![
            ("b", SHOP_INK_NORMAL),
            ("s", SHOP_INK_NORMAL),
            ("q", SHOP_INK_NORMAL)
        ]
    );
    let empty = shop_root_labels(&labels, true, false);
    let names: Vec<_> = empty.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(names, ["b", "s", "Trade Seru", "q"]);
    assert_eq!(empty[0].1, SHOP_INK_NORMAL);
    assert!(empty[1..].iter().all(|r| r.1 == SHOP_INK_GREY));
    // Without the overlay the rows carry no invented text.
    assert!(
        shop_root_labels(&ShopLabels::default(), false, true)
            .iter()
            .all(|r| r.0.is_empty())
    );
}

fn world_with_party(n: usize) -> World {
    let members = (0..n).map(|_| CharacterRecord::zeroed()).collect();
    let mut world = World::default();
    world.load_party(Party { members });
    world
}

/// A shop is a menu-overlay session: the field runs on under its closing
/// curtain and stops when the overlay is swapped in.
#[test]
fn a_shop_takes_the_field_once_its_curtain_has_closed() {
    let mut rt = MenuRuntime::new("/tmp/legaia-test");
    let mut world = World::default();
    world.toggles.skip_load_holds = false;
    world.clock.frame_step = 2;
    assert!(!rt.suspends_field(), "nothing open");
    open_empty_shop(&mut rt);
    assert!(rt.is_open() && !rt.suspends_field());
    let mut levels = Vec::new();
    while !rt.suspends_field() {
        rt.tick(&mut world, MenuInput::default());
        levels.extend(rt.shop_curtain());
        assert!(!rt.covers_field() && rt.shop_slides().is_empty());
        assert!(levels.len() < 40, "the field never stops");
    }
    levels.dedup();
    assert_eq!(levels, [0, 20, 40, 60, 80, 100, 120, 140, 160]);
    // The overlay's load: the last field frame, then the shut curtain, and
    // the windows on the overlay's third pass.
    let mut held = 0;
    while let Some(level) = rt.shop_curtain() {
        assert!(rt.suspends_field() && rt.shop_slides().is_empty());
        assert!([160, 242].contains(&level));
        rt.tick(&mut world, MenuInput::default());
        held += 1;
        assert!(held < 80, "the shop never opens");
    }
    assert!((58..=62).contains(&held), "{held}");
    assert!(rt.covers_field());
    assert_eq!(rt.shop_slides()[0].1, 1, "the first slide frame");
}

/// The curtain waits for the merchant's box to fold shut (`FUN_801F159C`
/// tests the pager word before it runs anything).
#[test]
fn a_shops_curtain_waits_for_the_box_to_fold() {
    let mut rt = MenuRuntime::new("/tmp/legaia-test");
    let mut world = World::default();
    world.clock.frame_step = 2;
    world.dialog.pager_rest.collapse();
    open_empty_shop(&mut rt);
    for _ in 0..30 {
        rt.tick(&mut world, MenuInput::default());
        assert_eq!(rt.shop_curtain(), Some(0));
    }
    world.dialog.pager_rest.clear();
    for _ in 0..3 {
        rt.tick(&mut world, MenuInput::default());
    }
    assert_eq!(rt.shop_curtain(), Some(20));
}

fn open_empty_shop(rt: &mut MenuRuntime) {
    rt.open_shop_menu(legaia_engine_menus::shop::ShopSession::new(
        legaia_engine_menus::shop::ShopInventory::new(0, Vec::new()),
    ));
}

/// A shop's close holds black while the field overlay reloads (retail-faithful
/// mode, [`SHOP_LOAD_HOLD_CLOSE`]), then hands the field back at once under
/// the curtain the world lifts.
#[test]
fn a_shop_close_gives_the_field_back_under_its_lifting_curtain() {
    for skip in [false, true] {
        let mut rt = MenuRuntime::new("/tmp/legaia-test");
        let mut world = World::default();
        world.toggles.skip_load_holds = skip;
        open_empty_shop(&mut rt);
        let idle = MenuInput::default();
        for _ in 0..120 {
            rt.tick(&mut world, idle);
        }
        rt.tick(
            &mut world,
            MenuInput {
                circle: true,
                ..idle
            },
        );
        let mut black = 0;
        while rt.suspends_field() {
            assert!(rt.covers_field());
            assert!(!world.menu_return_lift_running());
            rt.tick(&mut world, idle);
            black += 1;
            assert!(black < 200, "the shop never closes");
        }
        assert_eq!(black > SHOP_LOAD_HOLD_CLOSE, !skip, "{black}");
        assert!(rt.is_open(), "the menu still runs its closing beats");
        assert!(!rt.covers_field());
        assert_eq!(world.menu_return_curtain(), Some(242), "shut at first");
        for _ in 0..40 {
            rt.tick(&mut world, idle);
        }
        assert!(!rt.is_open() && !rt.suspends_field());
    }
}

#[test]
fn menu_input_from_pad_edges_inverts_the_pad_word_fold() {
    // Every single button and a chord survive the round trip, so the two
    // decodes cannot drift apart on a bit.
    for bit in 0..16u16 {
        let word = 1u16 << bit;
        let back = menu_input_pad_word(menu_input_from_pad_edges(word));
        assert_eq!(
            back,
            word & menu_input_pad_word(menu_input_from_pad_edges(0xFFFF))
        );
    }
    let chord = 0x4000 | 0x0040;
    assert_eq!(menu_input_pad_word(menu_input_from_pad_edges(chord)), chord);
    assert_eq!(menu_input_from_pad_edges(0), MenuInput::default());
}

#[test]
fn save_then_load_round_trips_through_disk() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let runtime = MenuRuntime::new(tmp.path().to_path_buf());

    let mut world = world_with_party(3);
    // Mutate one HP value so we can detect round-trip drift.
    world.actors[0].battle.hp = 0x1234;
    let _ = runtime.save_to_slot(&mut world, 1).expect("save_to_slot");
    let path = runtime.slot_path(1);
    assert!(path.exists());

    // Load into a fresh world; HP should match.
    let mut fresh = world_with_party(3);
    runtime
        .load_from_slot(&mut fresh, 1)
        .expect("load_from_slot");
    // The mirrored HP propagates through the BattleActor.
    assert_eq!(fresh.actors[0].battle.hp, 0x1234);
}

#[test]
fn current_label_changes_with_state() {
    let mut runtime = MenuRuntime::new("/tmp/legaia-doesnt-need-this-dir");
    runtime.ctx.state = MenuState::SavePickSlot.as_byte();
    assert_eq!(runtime.current_label(), "SAVE - PICK SLOT");
    runtime.ctx.state = MenuState::Closed.as_byte();
    assert_eq!(runtime.current_label(), "");
}

#[test]
fn slot_path_uses_save_ext() {
    let runtime = MenuRuntime::new("/tmp/legaia-test-save");
    let p = runtime.slot_path(7);
    assert!(p.to_string_lossy().ends_with("slot_07.bin"));
}

#[test]
fn status_character_commit_sets_selected_char() {
    let mut world = world_with_party(3);
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.ctx.state = MenuState::StatusCharacter.as_byte();
    runtime.ctx.cursor = 2;
    runtime.tick(
        &mut world,
        MenuInput {
            cross: true,
            ..Default::default()
        },
    );
    assert_eq!(runtime.selected_char, 2);
}

#[test]
fn equipment_commit_unequips_slot() {
    let mut world = world_with_party(1);
    let equip = EquipmentSlots {
        slots: [1, 2, 3, 4, 5, 6, 7, 8],
    };
    world.party.roster.members[0].set_equipment(equip);

    // Slot 2 holds item id 3; it must come back to the bag on unequip.
    let before = world.party.inventory.get(&3).copied().unwrap_or(0);

    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.selected_char = 0;
    runtime.ctx.state = MenuState::StatusEquipment.as_byte();
    runtime.ctx.cursor = 2;
    runtime.tick(
        &mut world,
        MenuInput {
            cross: true,
            ..Default::default()
        },
    );

    let updated = world.party.roster.members[0].equipment();
    assert_eq!(updated.slots[2], 0, "slot 2 unequipped");
    assert_eq!(updated.slots[0], 1, "other slots unchanged");
    assert_eq!(updated.slots[7], 8, "other slots unchanged");
    // The unequipped item returned to the bag (not destroyed).
    assert_eq!(
        world.party.inventory.get(&3).copied().unwrap_or(0),
        before + 1,
        "unequipped item 3 returned to inventory"
    );
}

#[test]
fn equipment_commit_out_of_bounds_char_is_noop() {
    let mut world = world_with_party(1);
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.selected_char = 99; // no such char
    runtime.ctx.state = MenuState::StatusEquipment.as_byte();
    runtime.ctx.cursor = 0;
    // Should not panic.
    runtime.tick(
        &mut world,
        MenuInput {
            cross: true,
            ..Default::default()
        },
    );
}

#[test]
fn inventory_commit_decrements_item_count() {
    let mut world = World::default();
    world.party.inventory.insert(5, 3);

    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.ctx.state = MenuState::StatusInventory.as_byte();
    runtime.ctx.cursor = 0;
    runtime.tick(
        &mut world,
        MenuInput {
            cross: true,
            ..Default::default()
        },
    );

    assert_eq!(world.party.inventory.get(&5), Some(&2));
}

#[test]
fn inventory_commit_removes_last_item() {
    let mut world = World::default();
    world.party.inventory.insert(10, 1);

    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.ctx.state = MenuState::StatusInventory.as_byte();
    runtime.ctx.cursor = 0;
    runtime.tick(
        &mut world,
        MenuInput {
            cross: true,
            ..Default::default()
        },
    );

    assert!(!world.party.inventory.contains_key(&10));
}

#[test]
fn inventory_commit_empty_inventory_is_noop() {
    let mut world = World::default();
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.ctx.state = MenuState::StatusInventory.as_byte();
    runtime.ctx.cursor = 0;
    // Should not panic on empty inventory.
    runtime.tick(
        &mut world,
        MenuInput {
            cross: true,
            ..Default::default()
        },
    );
}

#[test]
fn spell_view_returns_selected_char_spells() {
    let mut world = world_with_party(2);
    let mut list = SpellList {
        count: 2,
        ..SpellList::default()
    };
    list.ids[0] = 7;
    list.ids[1] = 14;
    world.party.roster.members[1].set_spell_list(list);

    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.selected_char = 1;

    let view = runtime.spell_view(&world).expect("char 1 exists");
    assert_eq!(view.count, 2);
    assert_eq!(view.ids[0], 7);
    assert_eq!(view.ids[1], 14);
}

#[test]
fn spell_view_out_of_bounds_returns_none() {
    let world = world_with_party(1);
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.selected_char = 5;
    assert!(runtime.spell_view(&world).is_none());
}

#[test]
fn equipment_view_returns_selected_char_equipment() {
    let mut world = world_with_party(2);
    let equip = EquipmentSlots {
        slots: [9, 8, 7, 6, 5, 4, 3, 2],
    };
    world.party.roster.members[0].set_equipment(equip);

    let runtime = MenuRuntime::new("/tmp/legaia-test");
    let view = runtime.equipment_view(&world).expect("char 0 exists");
    assert_eq!(view.slots, [9, 8, 7, 6, 5, 4, 3, 2]);
}

#[test]
fn inventory_items_sorted_by_id_filters_zeros() {
    let mut world = World::default();
    world.party.inventory.insert(30, 5);
    world.party.inventory.insert(2, 1);
    world.party.inventory.insert(15, 3);

    let items = MenuRuntime::inventory_items(&world);
    assert_eq!(items, vec![(2, 1), (15, 3), (30, 5)]);
}

#[test]
fn screen_item_count_for_character_clamps_cursor_to_party_size() {
    let mut world = world_with_party(2);
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.ctx.state = MenuState::StatusCharacter.as_byte();
    runtime.ctx.cursor = 0;
    // Down 3 times with 2 members: 0 -> 1 -> 0 -> 1
    for _ in 0..3 {
        runtime.tick(
            &mut world,
            MenuInput {
                down: true,
                ..Default::default()
            },
        );
    }
    assert_eq!(runtime.ctx.cursor, 1);
}

/// Idle until the shop's windows have landed: a purchase, and the step between
/// the root and the sell list, wait for them.
/// Idle until the curtain has closed and the screen's first frame has run.
fn stand_open(rt: &mut MenuRuntime, w: &mut World) {
    for _ in 0..120 {
        if rt.shop_curtain().is_none() {
            return;
        }
        rt.tick(w, MenuInput::default());
    }
    panic!("the screen never opened");
}

fn idle_shop(rt: &mut MenuRuntime, world: &mut World) {
    for _ in 0..30 {
        rt.tick(world, MenuInput::default());
    }
}

fn cross() -> MenuInput {
    MenuInput {
        cross: true,
        ..Default::default()
    }
}

fn triangle() -> MenuInput {
    MenuInput {
        triangle: true,
        ..Default::default()
    }
}

fn down() -> MenuInput {
    MenuInput {
        down: true,
        ..Default::default()
    }
}

#[test]
fn shop_menu_trade_row_drives_a_seru_swap() {
    use legaia_engine_menus::shop::{ShopInventory, ShopSession};

    // A shop on a disc with seru trading enabled; the lead owns the seru
    // the seed's bucket-0 offer wants (the bucket model trades a type the
    // party holds) plus an unrelated one.
    let seed = 0xABCDu64;
    let bucket0 = legaia_game_tables::seru_trade::bucket_offer(
        seed,
        0,
        &legaia_game_tables::seru_trade::default_pool(),
    );
    let mut world = World::new();
    world.tables.seru_trade_config = Some(legaia_game_tables::seru_trade::SeruTradeConfig {
        enabled: true,
        seed,
        max_offers: 4,
    });
    let mut lead = CharacterRecord::zeroed();
    let mut list = SpellList::default();
    list.ids[0] = bucket0.want_id;
    list.count = 1;
    lead.set_spell_list(list);
    world.load_party(Party {
        members: vec![lead],
    });

    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    let mut shop = ShopSession::new(ShopInventory::new(0, vec![]));
    shop.vendor_id = 7;
    runtime.open_shop_menu(shop);
    stand_open(&mut runtime, &mut world);
    assert_eq!(runtime.ctx.state, MenuState::ShopMenu.as_byte());

    // Rows = [Buy, Sell, Trade, Exit]; move to Trade (idx 2) and commit.
    runtime.tick(&mut world, down());
    runtime.tick(&mut world, down());
    assert_eq!(runtime.ctx.cursor, 2);
    runtime.tick(&mut world, cross());
    assert_eq!(runtime.ctx.state, MenuState::ShopTrade.as_byte());
    let offer = runtime
        .trade_session
        .as_ref()
        .and_then(|t| t.offers.first().copied())
        .expect("the vendor offers a trade");

    // Pick the first offer, then confirm Yes.
    runtime.tick(&mut world, cross());
    assert_eq!(runtime.ctx.state, MenuState::ShopTradeConfirm.as_byte());
    runtime.tick(&mut world, cross());
    assert_eq!(
        runtime.ctx.state,
        MenuState::ShopTrade.as_byte(),
        "after a trade the menu returns to the offer list"
    );

    // The owner's spell list now holds the received seru - at the offered
    // level - and no longer the given one.
    let list = world.party.roster.members[offer.owner_slot as usize].spell_list();
    let ids = &list.ids[..list.count as usize];
    let pos = ids
        .iter()
        .position(|&id| id == offer.received_id)
        .expect("received seru added");
    assert_eq!(
        list.levels[pos], offer.received_level,
        "received seru arrives at the offered level"
    );
    assert!(!ids.contains(&offer.given_id), "given seru removed");
}

#[test]
fn shop_menu_hides_trade_row_when_trading_disabled() {
    use legaia_engine_menus::shop::{ShopInventory, ShopSession};

    let mut world = World::default(); // no seru_trade_config -> disabled
    world.load_party(Party {
        members: vec![CharacterRecord::zeroed()],
    });
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.open_shop_menu(ShopSession::new(ShopInventory::new(0, vec![])));
    stand_open(&mut runtime, &mut world);

    // Rows = [Buy, Sell, Exit] (no Trade). Slot 2 routes to ShopExit.
    runtime.tick(&mut world, down());
    runtime.tick(&mut world, down());
    assert_eq!(runtime.ctx.cursor, 2);
    runtime.tick(&mut world, cross());
    assert_eq!(runtime.ctx.state, MenuState::ShopExit.as_byte());
}

#[test]
fn shop_buy_flow_drives_through_tick_and_grants_item() {
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};

    let mut world = world_with_party(1);
    world.party.money = 500;
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.open_shop(ShopSession::new(ShopInventory::new(
        1,
        vec![ShopItem {
            item_id: 10,
            price: 100,
        }],
    )));
    runtime.ctx.state = MenuState::ShopBuy.as_byte();

    // ShopBuy (cursor 0 = item 10) -> ShopQuantity, where the retail
    // stepper takes the pad; confirming it commits with no Yes/No
    // screen in between, over the phases the picker carries.
    runtime.tick(&mut world, cross());
    assert_eq!(runtime.ctx.state, MenuState::ShopQuantity.as_byte());
    runtime.tick(&mut world, MenuInput::default());
    assert_eq!(runtime.quantity_view().map(|v| v.quantity), Some(1));
    runtime.tick(&mut world, cross());
    for _ in 0..40 {
        if runtime.quantity_view().is_none() {
            break;
        }
        runtime.tick(&mut world, MenuInput::default());
    }
    assert_eq!(runtime.ctx.state, MenuState::ShopBuy.as_byte());

    assert_eq!(world.party.money, 400, "100 gold deducted");
    assert_eq!(
        world.party.inventory.get(&10),
        Some(&1),
        "one item 10 granted"
    );
    assert!(runtime.shop_session.is_some(), "still shopping");
}

/// A purchase only subtracts (`FUN_801DB380`, `FUN_801DB7F4`): a purse past
/// the sale's 9,999,999 clamp, which battle spoils can reach, pays the price
/// and nothing more, by every way a shop sells.
#[test]
fn a_purchase_does_not_clamp_a_full_purse() {
    let full = legaia_engine_core::world::BATTLE_GOLD_CAP;
    let mut world = world_with_party(1);
    world.party.money = full;
    assert!(MenuRuntime::apply_quantity_buy(&mut world, 10, 2, 200));
    assert_eq!(world.party.money, full - 200);
    assert!(MenuRuntime::apply_recipient_bag_buy(&mut world, 10, 4200));
    assert_eq!(world.party.money, full - 4400);
}

/// Retail keeps one page and row pair for both shop lists and a row of its
/// own for the picker: the buy list is found where it was left, unless the
/// sell list was opened in between (filmed at Retock's Items Shop).
#[test]
fn the_shop_lists_and_the_picker_keep_their_rows() {
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};
    let mut world = world_with_party(1);
    world.party.money = 500;
    world.party.inventory.insert(10, 3);
    let stock = (10..20)
        .map(|item_id| ShopItem {
            item_id,
            price: 100,
        })
        .collect();
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.open_shop_menu(ShopSession::new(ShopInventory::new(1, stock)));
    runtime.shop_wipe.reset();
    runtime.shop_wipe_waits = false;
    runtime.shop_dispatch_in = 0;
    let down = MenuInput {
        down: true,
        ..Default::default()
    };
    let circle = MenuInput {
        circle: true,
        ..Default::default()
    };
    let at = |r: &MenuRuntime| (MenuState::from_byte(r.ctx.state), r.ctx.cursor);
    runtime.tick(&mut world, cross());
    runtime.tick(&mut world, down);
    runtime.tick(&mut world, down);
    runtime.tick(&mut world, circle);
    assert_eq!(at(&runtime), (Some(MenuState::ShopMenu), 0));
    assert_eq!(runtime.shop_buy_row(), 2, "the list under the picker");
    runtime.tick(&mut world, cross());
    assert_eq!(at(&runtime), (Some(MenuState::ShopBuy), 2));
    runtime.tick(&mut world, circle);
    runtime.tick(&mut world, down);
    runtime.tick(&mut world, cross());
    idle_shop(&mut runtime, &mut world);
    assert_eq!(at(&runtime), (Some(MenuState::ShopSell), 0));
    runtime.tick(&mut world, circle);
    idle_shop(&mut runtime, &mut world);
    assert_eq!(at(&runtime), (Some(MenuState::ShopMenu), 1), "on Sell");
    assert_eq!(runtime.shop_buy_row(), 0, "the sell list took the pair");
}

/// The buy commit's Point Card accrual (`FUN_801DB7F4` case 2) and the
/// window-31 beat that follows it (cases 3 + 4): a party carrying item
/// `0xFE` banks 5% of the gold spent and the runtime holds the toast
/// until a press, which the menu VM never sees.
#[test]
fn shop_buy_credits_the_point_card_and_holds_the_window_31_toast() {
    use legaia_engine_menus::shop::{POINT_CARD_ITEM_ID, ShopInventory, ShopItem, ShopSession};

    let mut world = world_with_party(1);
    world.party.money = 500;
    world.party.inventory.insert(POINT_CARD_ITEM_ID, 1);
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.open_shop(ShopSession::new(ShopInventory::new(
        1,
        vec![ShopItem {
            item_id: 10,
            price: 100,
        }],
    )));
    runtime.ctx.state = MenuState::ShopBuy.as_byte();

    runtime.tick(&mut world, cross()); // ShopBuy -> ShopQuantity
    runtime.tick(&mut world, MenuInput::default()); // picker phase 0
    runtime.tick(&mut world, cross()); // confirm the stepped quantity
    runtime.tick(&mut world, MenuInput::default()); // the accrual frame
    assert_eq!(world.party.money, 500, "the commit waits for the slides");
    idle_shop(&mut runtime, &mut world);

    assert_eq!(world.party.money, 400, "the gold debit still runs");
    assert_eq!(world.minigames.point_card, 5, "100 / 20 * 1 banked");
    assert_eq!(
        runtime.point_card_toast(),
        Some(5),
        "the toast is up with this purchase's credit"
    );

    // While the toast is up the screen is frozen: a d-pad frame moves
    // nothing, because retail's toast phase only tests the confirm /
    // cancel masks.
    let state_before = runtime.ctx.state;
    runtime.tick(&mut world, down());
    assert!(runtime.point_card_toast().is_some(), "d-pad does not clear");
    assert_eq!(runtime.ctx.state, state_before);

    // The press the picker consumes is the one that dismisses it, and
    // the flag goes out with the session rather than outliving it.
    runtime.tick(&mut world, cross());
    for _ in 0..4 {
        if runtime.quantity_view().is_none() {
            break;
        }
        runtime.tick(&mut world, MenuInput::default());
    }
    assert_eq!(runtime.point_card_toast(), None, "a press dismisses it");
    assert_eq!(runtime.ctx.state, MenuState::ShopBuy.as_byte());
}

/// The window-7 beat: an armed spell level-up notice freezes the menu
/// VM (a d-pad frame moves nothing) and holds until a confirm / cancel
/// press - the same stall the retail cast sub-screens run after the
/// widget-VM `[open window 7]` script.
#[test]
fn spell_level_notice_holds_until_a_press() {
    let mut world = world_with_party(1);
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.open();
    runtime.arm_spell_level_notice(legaia_engine_battle::magic_xp::SpellLevelNotice {
        caster_slot: 0,
        spell_index: 0,
        spell_id: 0x83,
        new_level: 2,
        line: "Gimard's magic level increased.".into(),
    });
    assert!(runtime.spell_level_notice().is_some());

    let state_before = runtime.ctx.state;
    runtime.tick(&mut world, down());
    assert!(
        runtime.spell_level_notice().is_some(),
        "d-pad does not clear"
    );
    assert_eq!(runtime.ctx.state, state_before, "the VM is frozen");

    runtime.tick(&mut world, cross());
    assert_eq!(runtime.spell_level_notice(), None, "a press dismisses it");
    assert_eq!(runtime.ctx.state, state_before, "the press is consumed");
}

/// A book's use keys `0x25` on the notice's first frame and the press that
/// closes the notice `0x36`, on either mask; the spell notice closes silently.
#[test]
fn a_notice_keys_its_own_cues() {
    use legaia_engine_menus::menu_cues::MenuBlip;
    use legaia_engine_system::input::PadButton;
    let mut world = world_with_party(1);
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    world.menu.pending_art_notice = Some(legaia_engine_menus::pause_screens::ArtLearnedNotice {
        character: 0,
        art_id: 1,
        lines: vec![b"line".to_vec()],
    });
    runtime.arm_raised_notices(&mut world);
    assert_eq!(runtime.notice_blip(0), Some(MenuBlip::Use));
    assert_eq!(runtime.notice_blip(PadButton::Up.mask()), None);
    assert_eq!(
        runtime.notice_blip(PadButton::Circle.mask()),
        Some(MenuBlip::Pick)
    );
    assert!(runtime.dismiss_menu_notice(&mut world, false, true, false));
    assert!(!runtime.notice_held() && !world.menu.apply_notice);

    runtime.arm_spell_level_notice(legaia_engine_battle::magic_xp::SpellLevelNotice {
        caster_slot: 0,
        spell_index: 0,
        spell_id: 0x83,
        new_level: 2,
        line: "line".into(),
    });
    assert_eq!(runtime.notice_blip(PadButton::Cross.mask()), None);
}

/// Without the card in the bag the accrual short-circuits and so does
/// the beat - retail's case 3 returns straight to sub-screen `0x1B`.
#[test]
fn shop_buy_without_the_point_card_neither_credits_nor_toasts() {
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};

    let mut world = world_with_party(1);
    world.party.money = 500;
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.open_shop(ShopSession::new(ShopInventory::new(
        1,
        vec![ShopItem {
            item_id: 10,
            price: 100,
        }],
    )));
    runtime.ctx.state = MenuState::ShopBuy.as_byte();
    runtime.tick(&mut world, cross()); // ShopBuy -> ShopQuantity
    runtime.tick(&mut world, MenuInput::default()); // picker phase 0
    runtime.tick(&mut world, cross()); // confirm
    for _ in 0..40 {
        if runtime.quantity_view().is_none() {
            break;
        }
        runtime.tick(&mut world, MenuInput::default());
    }

    assert_eq!(
        world.party.inventory.get(&10),
        Some(&1),
        "the buy still lands"
    );
    assert_eq!(world.minigames.point_card, 0);
    assert_eq!(runtime.point_card_toast(), None);
    assert_eq!(
        runtime.ctx.state,
        MenuState::ShopBuy.as_byte(),
        "and the list is reachable on the very next frame"
    );
}

/// A refused buy (short purse) must not bank points: retail's case 2
/// is only reached from the quantity screen a affordable row opened.
#[test]
fn a_refused_buy_banks_no_points() {
    use legaia_engine_menus::shop::{POINT_CARD_ITEM_ID, ShopInventory, ShopItem, ShopSession};

    let mut world = world_with_party(1);
    world.party.money = 50;
    world.party.inventory.insert(POINT_CARD_ITEM_ID, 1);
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.open_shop(ShopSession::new(ShopInventory::new(
        1,
        vec![ShopItem {
            item_id: 10,
            price: 100,
        }],
    )));
    runtime.ctx.state = MenuState::ShopBuy.as_byte();
    runtime.tick(&mut world, cross());

    assert_eq!(world.minigames.point_card, 0);
    assert_eq!(runtime.point_card_toast(), None);
}

/// Sell over an empty bag window buzzes and keeps the mode select open:
/// `FUN_801DAFD4` row 1 walks the window for a slot with an id and a count
/// (`0x801DB11C..0x801DB178`) and on none replaces the cue with `0x23`.
#[test]
fn sell_over_an_empty_bag_buzzes_and_stays_on_the_mode_select() {
    use legaia_engine_menus::shop::{ShopInventory, ShopSession};

    for stocked in [false, true] {
        let mut world = world_with_party(1);
        if stocked {
            world.party.inventory.insert(0x77, 1);
        }
        let mut runtime = MenuRuntime::new("/tmp/legaia-test");
        runtime.open_shop(ShopSession::new(ShopInventory::new(1, Vec::new())));
        runtime.ctx.state = MenuState::ShopMenu.as_byte();
        runtime.tick(&mut world, down());
        let _ = runtime.take_ui_cue();
        runtime.tick(&mut world, cross());
        let sounded = runtime.take_ui_cue();
        idle_shop(&mut runtime, &mut world);
        let (state, cue) = if stocked {
            (
                MenuState::ShopSell,
                // The mode select keeps its picker's bare pick
                // (`FUN_801D688C`, `0x36`; `FUN_801DAFD4` writes nothing over it).
                Some(legaia_engine_menus::menu_cues::MENU_PICK_CUE),
            )
        } else {
            (
                MenuState::ShopMenu,
                Some(legaia_engine_menus::shop_cues::SHOP_REFUSAL_CUE),
            )
        };
        assert_eq!(
            MenuState::from_byte(runtime.ctx.state),
            Some(state),
            "stocked {stocked}"
        );
        assert_eq!(sounded, cue, "stocked {stocked}");
        if !stocked {
            assert_eq!(runtime.ctx.cursor, 1, "the hand stays on Sell");
        }
    }
}

/// The mode select's Buy keeps the picker's `0x36` and its Quit sounds the
/// cancel `0x37` it pushes (`FUN_801DAFD4`, `0x801DB0D8`).
#[test]
fn the_shop_mode_select_sounds_pick_for_buy_and_cancel_for_quit() {
    use legaia_engine_menus::shop::{ShopInventory, ShopSession};
    for (downs, cue) in [(0, 0x36), (2, 0x37)] {
        let mut world = world_with_party(1);
        let mut runtime = MenuRuntime::new("/tmp/legaia-test");
        runtime.open_shop(ShopSession::new(ShopInventory::new(1, Vec::new())));
        runtime.ctx.state = MenuState::ShopMenu.as_byte();
        for _ in 0..downs {
            runtime.tick(&mut world, down());
        }
        let _ = runtime.take_ui_cue();
        runtime.tick(&mut world, cross());
        assert_eq!(runtime.take_ui_cue(), Some(cue), "row {downs}");
    }
}

#[test]
fn shop_buy_refusal_beat_stays_on_the_list_row() {
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};

    // 50 gold against a 100-gold row: the retail state-2 dispatch
    // refuses at the list (`slt gold, price` + buzz) - no pending
    // item, no quantity screen, hand still on the confirmed row.
    let mut world = world_with_party(1);
    world.party.money = 50;
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.open_shop(ShopSession::new(ShopInventory::new(
        1,
        vec![
            ShopItem {
                item_id: 9,
                price: 10,
            },
            ShopItem {
                item_id: 10,
                price: 100,
            },
        ],
    )));
    runtime.ctx.state = MenuState::ShopBuy.as_byte();
    runtime.tick(&mut world, down());
    assert_eq!(runtime.ctx.cursor, 1);
    runtime.tick(&mut world, cross());
    assert_eq!(
        runtime.ctx.state,
        MenuState::ShopBuy.as_byte(),
        "refused buy stays on the list"
    );
    assert_eq!(runtime.ctx.cursor, 1, "hand stays on the refused row");
    assert!(
        runtime
            .shop_session
            .as_ref()
            .is_some_and(|s| s.pending_item_id.is_none()),
        "no pending item was staged"
    );
    // An affordable row still routes into the quantity picker.
    world.party.money = 500;
    runtime.tick(&mut world, cross());
    assert_eq!(runtime.ctx.state, MenuState::ShopQuantity.as_byte());
}

#[test]
fn shop_buy_list_pages_seven_rows_like_the_kernel() {
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};

    let mut world = world_with_party(1);
    world.party.money = 100_000;
    let items = (0..10u8)
        .map(|i| ShopItem {
            item_id: 0x40 + i,
            price: 10,
        })
        .collect();
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.open_shop(ShopSession::new(ShopInventory::new(1, items)));
    runtime.ctx.state = MenuState::ShopBuy.as_byte();
    let right = MenuInput {
        right: true,
        ..Default::default()
    };
    let up = MenuInput {
        up: true,
        ..Default::default()
    };
    // Up at the page top wraps to the page's last row, not the list's.
    runtime.tick(&mut world, up);
    assert_eq!(runtime.ctx.cursor, 6);
    // Right flips to page 2, clamped to the last row.
    runtime.tick(&mut world, right);
    assert_eq!(runtime.ctx.cursor, 9);
    // Down past the last row wraps to the page top.
    runtime.tick(&mut world, down());
    assert_eq!(runtime.ctx.cursor, 7);
}

#[test]
fn shop_buy_full_stack_row_is_refused_at_the_list() {
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};

    // A stack already at 99 is a disabled row (`0x800`): the list
    // kernel buzzes it before the state-2 dispatch - a purse that can
    // afford it changes nothing, and no quantity / confirm screen opens.
    let mut world = world_with_party(1);
    world.party.money = 100_000;
    world.party.inventory.insert(9, 99);
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.open_shop(ShopSession::new(ShopInventory::new(
        1,
        vec![ShopItem {
            item_id: 9,
            price: 10,
        }],
    )));
    runtime.ctx.state = MenuState::ShopBuy.as_byte();
    runtime.tick(&mut world, cross());
    assert_eq!(runtime.ctx.state, MenuState::ShopBuy.as_byte());
    assert!(runtime.quantity_view().is_none());
    assert_eq!(world.party.inventory.get(&9), Some(&99));
}

/// The shop keys retail's list-kernel cues: a step only when the hand
/// moved, the dim-row buzz for a refused buy, a confirm for an accepted
/// one, then the quantity stepper's own step / cancel.
#[test]
fn shop_ticks_raise_the_list_kernel_cues() {
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};

    let mut world = world_with_party(1);
    world.party.money = 50;
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.open_shop(ShopSession::new(ShopInventory::new(
        1,
        vec![
            ShopItem {
                item_id: 9,
                price: 10,
            },
            ShopItem {
                item_id: 10,
                price: 100,
            },
        ],
    )));
    runtime.ctx.state = MenuState::ShopBuy.as_byte();
    runtime.tick(&mut world, down());
    assert_eq!(runtime.take_ui_cue(), Some(0x21), "the hand moved");
    assert_eq!(runtime.take_ui_cue(), None, "a cue is taken once");
    assert_eq!(runtime.ctx.cursor, 1);
    runtime.tick(&mut world, MenuInput::default());
    assert_eq!(runtime.take_ui_cue(), None, "an idle tick is silent");
    runtime.tick(&mut world, cross());
    assert_eq!(runtime.take_ui_cue(), Some(SHOP_REFUSAL_CUE));
    world.party.money = 500;
    runtime.tick(&mut world, cross());
    assert_eq!(runtime.ctx.state, MenuState::ShopQuantity.as_byte());
    assert_eq!(runtime.take_ui_cue(), Some(0x20));
    // The stepper: its first frame stages, then a step moves the number.
    runtime.tick(&mut world, MenuInput::default());
    runtime.tick(
        &mut world,
        MenuInput {
            right: true,
            ..MenuInput::default()
        },
    );
    assert_eq!(runtime.take_ui_cue(), Some(0x21));
    runtime.tick(
        &mut world,
        MenuInput {
            circle: true,
            ..MenuInput::default()
        },
    );
    assert_eq!(runtime.take_ui_cue(), Some(0x37));
}

/// On the retail pad a list's confirm sounds on the press frame and is acted
/// on by the next one: one cue, not one for each.
#[test]
fn a_shop_list_press_sounds_once_on_the_retail_pad() {
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};
    use legaia_engine_system::input::PadButton;

    for (button, cue) in [(PadButton::Cross, 0x20), (PadButton::Circle, 0x37)] {
        let mut world = world_with_party(1);
        world.party.money = 500;
        world.toggles.immediate_pad = false;
        let mut runtime = MenuRuntime::new("/tmp/legaia-test");
        let (item_id, price) = (9, 10);
        runtime.open_shop(ShopSession::new(ShopInventory::new(
            1,
            vec![ShopItem { item_id, price }],
        )));
        let frame = |runtime: &mut MenuRuntime, world: &mut World, pad: u16| {
            world.input.set_pad(pad);
            runtime.step_field_session(world, pad)
        };
        for _ in 0..200 {
            frame(&mut runtime, &mut world, 0);
        }
        runtime.ctx.state = MenuState::ShopBuy.as_byte();
        for _ in 0..40 {
            frame(&mut runtime, &mut world, 0);
        }
        let mut cues: Vec<u8> = Vec::new();
        cues.extend(frame(&mut runtime, &mut world, button.mask()));
        for _ in 0..12 {
            cues.extend(frame(&mut runtime, &mut world, 0));
        }
        assert_eq!(cues, [cue], "{button:?}");
        assert_ne!(runtime.ctx.state, MenuState::ShopBuy.as_byte());
    }
}

#[test]
fn equipment_buy_opens_recipient_picker_and_equips_now() {
    use legaia_engine_menus::equipment::{DiscEquipEntry, DiscEquipInfo};
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};
    use legaia_game_tables::equip_stats::EquipSlot as Disc;

    let mut world = world_with_party(2);
    world.party.money = 300;
    // Party member 1 already wears item 7 as a weapon and item 8 as body
    // armour. Character 1's weapon is record byte 3 (`0x8007B42C` = 2, 3,
    // 2); body armour is byte 0 for everyone.
    let weapon_byte = legaia_engine_menus::equip_session::record_byte_for_category(Disc::Weapon, 1);
    assert_eq!(weapon_byte, 3);
    let mut eq = world.party.roster.members[1].equipment();
    eq.slots[weapon_byte] = 7;
    eq.slots[0] = 8;
    world.party.roster.members[1].set_equipment(eq);

    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.retail_equipment_buy = true;
    runtime.install_equip_info(DiscEquipInfo::from_entries([(
        0x30,
        DiscEquipEntry {
            mask: 0b010, // second party member only
            category: Disc::Weapon,
            is_ra_seru: false,
            passive_index: None,
        },
    )]));
    runtime.open_shop(ShopSession::new(ShopInventory::new(
        1,
        vec![ShopItem {
            item_id: 0x30,
            price: 120,
        }],
    )));
    runtime.ctx.state = MenuState::ShopBuy.as_byte();

    // Confirming the equipment row parks the list under the picker.
    runtime.tick(&mut world, cross());
    assert_eq!(runtime.ctx.state, MenuState::ShopBuy.as_byte());
    let session = runtime.recipient_session.as_ref().expect("picker open");
    assert_eq!(session.can_equip, vec![false, true]);

    // Row 2 = party member 1: buy and equip now. The displaced weapon
    // returns to the bag, the purse debits, the piece never enters it.
    runtime.tick(&mut world, MenuInput::default()); // Init frame
    runtime.tick(&mut world, down());
    runtime.tick(&mut world, down());
    // A confirm on row 1 (member 0, mask-rejected) would buzz and stay;
    // row 2 is the equippable member.
    runtime.tick(&mut world, cross());
    // One exit-beat frame drops back to the buy list (retail's
    // post-commit return).
    runtime.tick(&mut world, MenuInput::default());
    assert!(runtime.recipient_session.is_none(), "picker closed");
    assert_eq!(world.party.money, 180, "120 gold debited");
    let worn = world.party.roster.members[1].equipment().slots;
    assert_eq!(worn[weapon_byte], 0x30, "bought piece equipped directly");
    assert_eq!(worn[0], 8, "the body armour stays on");
    assert_eq!(world.party.inventory.get(&8), None);
    assert_eq!(
        world.party.inventory.get(&7).copied(),
        Some(1),
        "displaced weapon returned to the bag"
    );
    assert_eq!(
        world.party.inventory.get(&0x30),
        None,
        "the purchase never entered the bag"
    );
}

/// Buy-and-equip resolves the record byte from the piece's disc category
/// and the wearer, as retail's `0x801DB5E8..0x801DB670` does: body armour on
/// byte 0, head gear on 1, footwear on 4, the weapon on the character's own
/// byte. Each buy displaces only what that byte held.
#[test]
fn buy_and_equip_writes_the_category_byte_for_each_wearer() {
    use legaia_engine_menus::equipment::{DiscEquipEntry, DiscEquipInfo};
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};
    use legaia_game_tables::equip_stats::EquipSlot as Disc;

    const WANT: [(Disc, [usize; 3]); 4] = [
        (Disc::Body, [0, 0, 0]),
        (Disc::Head, [1, 1, 1]),
        (Disc::Weapon, [2, 3, 2]),
        (Disc::Footwear, [4, 4, 4]),
    ];
    for (category, bytes) in WANT {
        for (ch, &want) in bytes.iter().enumerate() {
            let mut world = world_with_party(3);
            world.party.money = 500;
            // Every byte holds a marker id, so a wrong destination shows as
            // the wrong marker coming back to the bag.
            let mut eq = world.party.roster.members[ch].equipment();
            for (i, s) in eq.slots.iter_mut().enumerate() {
                *s = 0x10 + i as u8;
            }
            world.party.roster.members[ch].set_equipment(eq);

            let mut runtime = MenuRuntime::new("/tmp/legaia-test");
            runtime.retail_equipment_buy = true;
            runtime.install_equip_info(DiscEquipInfo::from_entries([(
                0x44,
                DiscEquipEntry {
                    mask: 0b111,
                    category,
                    is_ra_seru: false,
                    passive_index: None,
                },
            )]));
            runtime.open_shop(ShopSession::new(ShopInventory::new(
                1,
                vec![ShopItem {
                    item_id: 0x44,
                    price: 100,
                }],
            )));
            runtime.ctx.state = MenuState::ShopBuy.as_byte();
            runtime.tick(&mut world, cross());
            runtime.tick(&mut world, MenuInput::default()); // Init frame
            for _ in 0..=ch {
                runtime.tick(&mut world, down());
            }
            runtime.tick(&mut world, cross());
            runtime.tick(&mut world, MenuInput::default());
            assert!(runtime.recipient_session.is_none());

            let worn = world.party.roster.members[ch].equipment().slots;
            for (i, &id) in worn.iter().enumerate() {
                let expect = if i == want { 0x44 } else { 0x10 + i as u8 };
                assert_eq!(id, expect, "{category:?} on character {ch}: byte {i}");
            }
            assert_eq!(
                world.party.inventory.get(&(0x10 + want as u8)).copied(),
                Some(1),
                "{category:?} on character {ch}: the displaced piece is that byte's"
            );
        }
    }
}

#[test]
fn recipient_row_zero_buys_one_copy_into_the_bag() {
    use legaia_engine_menus::equipment::{DiscEquipEntry, DiscEquipInfo};
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};
    use legaia_game_tables::equip_stats::EquipSlot as Disc;

    let mut world = world_with_party(1);
    world.party.money = 200;
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.retail_equipment_buy = true;
    runtime.install_equip_info(DiscEquipInfo::from_entries([(
        0x31,
        DiscEquipEntry {
            mask: 0b111,
            category: Disc::Body,
            is_ra_seru: false,
            passive_index: None,
        },
    )]));
    runtime.open_shop(ShopSession::new(ShopInventory::new(
        1,
        vec![ShopItem {
            item_id: 0x31,
            price: 60,
        }],
    )));
    runtime.ctx.state = MenuState::ShopBuy.as_byte();
    runtime.tick(&mut world, cross());
    assert!(runtime.recipient_session.is_some());
    // Row 0 (the bag) is the seeded cursor; confirm buys one copy.
    runtime.tick(&mut world, MenuInput::default()); // Init frame
    runtime.tick(&mut world, cross());
    assert_eq!(world.party.money, 140);
    assert_eq!(world.party.inventory.get(&0x31).copied(), Some(1));
    runtime.tick(&mut world, MenuInput::default()); // exit beat
    assert!(runtime.recipient_session.is_none());
}

#[test]
fn equipment_buy_keeps_quantity_flow_while_retail_flow_is_off() {
    use legaia_engine_menus::equipment::{DiscEquipEntry, DiscEquipInfo};
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};
    use legaia_game_tables::equip_stats::EquipSlot as Disc;

    let mut world = world_with_party(1);
    world.party.money = 500;
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    // Equip info installed, but the retail flow not opted into: the
    // legacy quantity route must survive (the native window has no
    // picker surface yet).
    runtime.install_equip_info(DiscEquipInfo::from_entries([(
        0x30,
        DiscEquipEntry {
            mask: 0b111,
            category: Disc::Weapon,
            is_ra_seru: false,
            passive_index: None,
        },
    )]));
    runtime.open_shop(ShopSession::new(ShopInventory::new(
        1,
        vec![ShopItem {
            item_id: 0x30,
            price: 100,
        }],
    )));
    runtime.ctx.state = MenuState::ShopBuy.as_byte();
    runtime.tick(&mut world, cross());
    assert_eq!(runtime.ctx.state, MenuState::ShopQuantity.as_byte());
    assert!(runtime.recipient_session.is_none());
}

#[test]
fn shop_triangle_from_list_tears_down_session_and_closes() {
    use legaia_engine_menus::shop::{ShopInventory, ShopSession};

    let mut world = world_with_party(1);
    let mut runtime = MenuRuntime::new("/tmp/legaia-test");
    runtime.open_shop(ShopSession::new(ShopInventory::new(1, vec![])));
    runtime.ctx.state = MenuState::ShopBuy.as_byte();

    // Triangle from the buy list backs up to the top shop menu, and a second
    // Triangle leaves it via the ShopExit teardown screen.
    runtime.tick(&mut world, triangle());
    assert_eq!(runtime.ctx.state, MenuState::ShopMenu.as_byte());
    runtime.tick(&mut world, triangle());
    assert_eq!(runtime.ctx.state, MenuState::ShopExit.as_byte());
    // ShopExit holds while the windows slide out (retail's exit sub-screen
    // waits on the close-all script), with the session they draw from
    // still up.
    let hold = legaia_engine_menus::shop::SHOP_SLIDE_FRAMES;
    for _ in 0..hold - 1 {
        runtime.tick(&mut world, MenuInput::default());
        assert_eq!(runtime.ctx.state, MenuState::ShopExit.as_byte());
        assert!(runtime.shop_session.is_some(), "windows still sliding out");
    }
    // Then closes, and the session goes with the beat.
    runtime.tick(&mut world, MenuInput::default());
    assert_eq!(runtime.ctx.state, MenuState::Closing.as_byte());
    assert!(
        runtime.shop_session.is_none(),
        "session cleared on teardown"
    );
}

#[test]
fn load_from_missing_slot_returns_error() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let runtime = MenuRuntime::new(tmp.path().to_path_buf());
    let mut world = world_with_party(3);
    let err = runtime.load_from_slot(&mut world, 99).unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("read save slot") || msg.contains("No such file"),
        "unexpected error: {msg}"
    );
}

/// A closed runtime's per-tick step leaves the window kernel's auto-repeat
/// alone: the window steps it every field tick and the page skips it, and a
/// list another owner reads (a battle item window) repeats on both. The count
/// starts over only when a screen opens.
#[test]
fn a_closed_session_step_keeps_the_cursor_auto_repeat() {
    use legaia_engine_system::input::PadButton;
    let mut world = World::default();
    let mut runtime = MenuRuntime::new("/tmp/legaia-doesnt-need-this-dir");
    let up = PadButton::Up.mask();
    let mut fired = 0;
    for _ in 0..0x20 {
        world.input.set_pad(up);
        fired += u32::from(world.input.take_menu_repeat() & up != 0);
        assert_eq!(runtime.step_field_session(&mut world, 0), None);
    }
    // `0x14` vsyncs to the first repeat, then one every three.
    assert_eq!(fired, 4, "the held Up repeats through the closed steps");
}

/// The field does not run under a shop, so no pager call retires the box the
/// talk's last press drew for its own frame: the session's step does, on
/// every tick after the opening one (the press's own frame, which still
/// draws it). Left up, the merchant's line stayed over the whole shop.
#[test]
fn a_shop_retires_the_box_its_opening_press_drew_after_that_frame() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut rt = MenuRuntime::new(tmp.path().to_path_buf());
    let mut world = World::default();
    world.start_inline_dialogue(vec![0x1F, b'H', b'i', 0x00, 0x00]);
    let held = |w: &World| {
        w.dialog
            .inline
            .as_ref()
            .and_then(|i| i.held_box.as_ref())
            .map(|h| h.until_next_line)
    };
    let mut guard = 0;
    while held(&world).is_none() {
        world.step_inline_dialogue(true, false, false);
        guard += 1;
        assert!(guard < 200, "the press never left a held box");
    }
    assert_eq!(held(&world), Some(false), "a one-frame box");

    world.shops.pending_shop = Some(legaia_engine_menus::shop::ShopSession::new(
        legaia_engine_menus::shop::ShopInventory::new(0, Vec::new()),
    ));
    world.shops.shop_armed = true;
    world.shops.shop_open = true;
    assert!(rt.poll_field_overlay(&mut world).is_some());
    assert_eq!(held(&world), Some(false), "the press's own frame keeps it");

    // The field runs on under the closing curtain and clears its own box;
    // this world has no field ticking, so the session's step does it once the
    // overlay is in. No pager runs either, so the box has folded by hand.
    world.dialog.pager_rest.clear();
    while !rt.suspends_field() {
        rt.step_field_session(&mut world, 0);
        guard += 1;
        assert!(guard < 300, "the curtain never closed");
    }
    rt.step_field_session(&mut world, 0);
    assert_eq!(held(&world), None, "gone once the press's frame is over");
}

//! The shop **quantity screen** as retail runs it: one number stepping in
//! place, bounded, committing straight into the transaction.
//!
//! Disc-free. What it pins is the wiring, not the arithmetic (the two
//! sessions' own unit tests already cover the decode and the clamps): that
//! `MenuRuntime` installs the retail stepper when a list stages a stack,
//! that the pad reaches it instead of the menu VM's list cursor, that the
//! confirm lands the purchase or sale with no Yes/No screen in between, and
//! that a cancel hands the pad back to the list it came from.

use legaia_engine_core::world::World;
use legaia_engine_menu_runtime::menu_runtime::MenuRuntime;
use legaia_engine_menus::menu::{MenuInput, MenuState};
use legaia_engine_menus::shop::{POINT_CARD_ITEM_ID, ShopInventory, ShopItem, ShopSession};
use legaia_save::{CharacterRecord, Party};

const POTION: u8 = 0x77;
const PRICE: u32 = 50;

fn world_with_gold(gold: i32) -> World {
    let mut world = World::default();
    world.load_party(Party {
        members: vec![CharacterRecord::zeroed()],
    });
    world.party.money = gold;
    world
}

fn shop() -> ShopSession {
    ShopSession::new(ShopInventory::new(
        1,
        vec![ShopItem {
            item_id: POTION,
            price: PRICE,
        }],
    ))
}

fn press(b: fn(&mut MenuInput)) -> MenuInput {
    let mut i = MenuInput::default();
    b(&mut i);
    i
}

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

/// Idle until the menu stands on `want` with no stepper up: the windows of
/// the screen before it close first.
fn idle_until(rt: &mut MenuRuntime, w: &mut World, want: MenuState) {
    for _ in 0..60 {
        if rt.ctx.state == want.as_byte() && rt.quantity_view().is_none() {
            return;
        }
        rt.tick(w, MenuInput::default());
    }
    panic!("the menu never reached {want:?}");
}

fn cross() -> MenuInput {
    press(|i| i.cross = true)
}
fn circle() -> MenuInput {
    press(|i| i.circle = true)
}
fn right() -> MenuInput {
    press(|i| i.right = true)
}
fn down() -> MenuInput {
    press(|i| i.down = true)
}

/// Drive the buy list's first row to the quantity screen.
fn open_buy_quantity(world: &mut World, runtime: &mut MenuRuntime) {
    runtime.open_shop_menu(shop());
    stand_open(runtime, world);
    // Rows = [Buy, Sell, Exit]; row 0 is Buy.
    runtime.tick(world, cross());
    assert_eq!(runtime.ctx.state, MenuState::ShopBuy.as_byte());
    runtime.tick(world, cross());
    assert_eq!(
        runtime.ctx.state,
        MenuState::ShopQuantity.as_byte(),
        "a stackable buy row routes to the quantity screen"
    );
}

#[test]
fn the_buy_list_installs_the_retail_stepper_at_quantity_one() {
    let mut world = world_with_gold(1_000);
    let mut runtime = MenuRuntime::new("/tmp/legaia-w4a");
    open_buy_quantity(&mut world, &mut runtime);
    // One tick of the picker runs retail's phase 0 (seed + window script).
    runtime.tick(&mut world, MenuInput::default());
    let view = runtime
        .quantity_view()
        .expect("the stepper owns the screen");
    assert!(view.buying);
    assert_eq!(view.item_id, POTION);
    assert_eq!(view.quantity, 1, "retail seeds the number at one");
    assert_eq!(view.price as u32, PRICE);
    // `min(gold / price, 99, 99 - held)` = 20 at 1000 gold and price 50.
    assert_eq!(view.max, 20, "the bound is the purse, not a flat nine");
}

#[test]
fn the_pad_steps_the_number_in_place_and_the_list_takes_no_cursor() {
    let mut world = world_with_gold(1_000);
    let mut runtime = MenuRuntime::new("/tmp/legaia-w4a");
    open_buy_quantity(&mut world, &mut runtime);
    runtime.tick(&mut world, MenuInput::default());
    let cursor_before = runtime.ctx.cursor;
    for _ in 0..3 {
        runtime.tick(&mut world, right());
    }
    assert_eq!(runtime.quantity_view().unwrap().quantity, 4);
    // Down is retail's ten-step, clamped to the bound.
    runtime.tick(&mut world, down());
    assert_eq!(runtime.quantity_view().unwrap().quantity, 14);
    for _ in 0..3 {
        runtime.tick(&mut world, down());
    }
    assert_eq!(
        runtime.quantity_view().unwrap().quantity,
        20,
        "a step past the bound clamps instead of wrapping"
    );
    assert_eq!(
        runtime.ctx.cursor, cursor_before,
        "the list cursor is not what the pad is moving"
    );
}

#[test]
fn the_confirm_buys_the_stepped_stack_with_no_confirm_screen() {
    let mut world = world_with_gold(1_000);
    let mut runtime = MenuRuntime::new("/tmp/legaia-w4a");
    open_buy_quantity(&mut world, &mut runtime);
    runtime.tick(&mut world, MenuInput::default());
    for _ in 0..2 {
        runtime.tick(&mut world, right());
    }
    assert_eq!(runtime.quantity_view().unwrap().quantity, 3);
    runtime.tick(&mut world, cross());
    // The commit and the return happen without passing through ShopConfirm.
    // Retail splits the commit across its own phases (accrual, then the bag
    // add and purse store, then the return), so spin frames rather than
    // assuming one.
    for _ in 0..40 {
        if runtime.quantity_view().is_none() {
            break;
        }
        assert_ne!(
            runtime.ctx.state,
            MenuState::ShopConfirm.as_byte(),
            "the stepper never routes through the Yes/No screen"
        );
        runtime.tick(&mut world, MenuInput::default());
    }
    assert!(
        runtime.quantity_view().is_none(),
        "the stepper closed after its commit"
    );
    assert_eq!(
        runtime.ctx.state,
        MenuState::ShopBuy.as_byte(),
        "the flow returns to the list, not to a Yes/No screen"
    );
    assert_eq!(world.party.inventory.get(&POTION).copied(), Some(3));
    assert_eq!(world.party.money, 1_000 - 3 * PRICE as i32);
}

/// A Point Card buy runs retail's toast beat inside the picker: the session
/// holds the press itself, so the flag the host paints window 31 from must
/// go out with the session - otherwise the buy list stalls for a second
/// press nothing is waiting on.
#[test]
fn the_point_card_toast_ends_with_the_picker() {
    let mut world = world_with_gold(1_000);
    world.party.inventory.insert(POINT_CARD_ITEM_ID, 1);
    let mut runtime = MenuRuntime::new("/tmp/legaia-w4a");
    open_buy_quantity(&mut world, &mut runtime);
    runtime.tick(&mut world, MenuInput::default());
    runtime.tick(&mut world, cross());
    // The accrual lands and the toast arms, then the windows land.
    for _ in 0..30 {
        runtime.tick(&mut world, MenuInput::default());
    }
    assert!(runtime.point_card_toast().is_some(), "the toast armed");
    assert!(world.minigames.point_card > 0, "the bank took the credit");
    // The picker consumes the dismissing press itself.
    for _ in 0..4 {
        if runtime.quantity_view().is_none() {
            break;
        }
        runtime.tick(&mut world, cross());
    }
    assert!(runtime.quantity_view().is_none());
    assert!(
        runtime.point_card_toast().is_none(),
        "the toast does not outlive the picker"
    );
    assert_eq!(runtime.ctx.state, MenuState::ShopBuy.as_byte());
}

#[test]
fn a_cancel_hands_the_pad_back_to_the_list_and_buys_nothing() {
    let mut world = world_with_gold(1_000);
    let mut runtime = MenuRuntime::new("/tmp/legaia-w4a");
    open_buy_quantity(&mut world, &mut runtime);
    runtime.tick(&mut world, MenuInput::default());
    runtime.tick(&mut world, right());
    runtime.tick(&mut world, circle());
    assert!(runtime.quantity_view().is_none());
    assert_eq!(runtime.ctx.state, MenuState::ShopBuy.as_byte());
    assert_eq!(world.party.inventory.get(&POTION).copied(), None);
    assert_eq!(world.party.money, 1_000);
}

/// A purse that cannot afford one copy leaves the screen with no stepper -
/// retail's bound is zero there, and a zero-bound stepper would offer a
/// purchase the commit would then refuse.
#[test]
fn a_short_purse_opens_no_stepper() {
    let mut world = world_with_gold(10);
    let mut runtime = MenuRuntime::new("/tmp/legaia-w4a");
    runtime.open_shop_menu(shop());
    stand_open(&mut runtime, &mut world);
    runtime.tick(&mut world, cross());
    runtime.tick(&mut world, cross());
    assert!(runtime.quantity_view().is_none());
    assert_eq!(world.party.money, 10);
}

#[test]
fn the_sell_list_installs_the_stepper_bounded_by_the_staged_stack() {
    let mut world = world_with_gold(0);
    world.party.inventory.insert(POTION, 4);
    let mut runtime = MenuRuntime::new("/tmp/legaia-w4a");
    runtime.open_shop_menu(shop());
    stand_open(&mut runtime, &mut world);
    // Rows = [Buy, Sell, Exit]; row 1 is Sell.
    runtime.tick(&mut world, down());
    runtime.tick(&mut world, cross());
    idle_until(&mut runtime, &mut world, MenuState::ShopSell);
    runtime.tick(&mut world, cross());
    assert_eq!(runtime.ctx.state, MenuState::ShopQuantity.as_byte());
    runtime.tick(&mut world, MenuInput::default());
    let view = runtime.quantity_view().expect("the sell stepper is up");
    assert!(!view.buying);
    assert_eq!(view.max, 4, "the bound is the staged stack's count");

    // Sell two: the purse gains half the list price per copy.
    runtime.tick(&mut world, right());
    runtime.tick(&mut world, cross());
    runtime.tick(&mut world, MenuInput::default());
    assert_eq!(world.party.money, PRICE as i32);
    assert_eq!(world.party.inventory.get(&POTION).copied(), Some(2));
    assert_eq!(runtime.ctx.state, MenuState::ShopSell.as_byte());
}

/// A row with no price is dim and cannot be sold: the list kernel buzzes and
/// hands no pick back (`0x80032D0C`), so no stepper opens and the bag keeps
/// the item. A story item sold for nothing would leave the run stuck.
#[test]
fn an_item_without_a_price_is_refused_at_the_sell_list() {
    const ROD: u8 = 0xF5;
    let mut world = world_with_gold(0);
    world.party.inventory.insert(POTION, 4);
    world.party.inventory.insert(ROD, 1);
    let mut prices = [0u16; 256];
    prices[usize::from(POTION)] = PRICE as u16;
    world.shops.item_shop_data =
        Some(legaia_engine_menus::shop_catalog::ShopItemData::from_prices(prices));
    // A blank executable: its item tables read as zeros, no effect anywhere.
    let mut exe = vec![0u8; 0x800 + 0x7_0000];
    exe[..8].copy_from_slice(b"PS-X EXE");
    exe[0x18..0x1C].copy_from_slice(&0x8001_0000u32.to_le_bytes());
    exe[0x1C..0x20].copy_from_slice(&0x7_0000u32.to_le_bytes());
    world.tables.item_effects = legaia_game_tables::item_effect::ItemEffectTable::from_scus(&exe);
    let mut runtime = MenuRuntime::new("/tmp/legaia-w4a");
    runtime.open_shop_menu(shop());
    stand_open(&mut runtime, &mut world);
    runtime.tick(&mut world, down());
    runtime.tick(&mut world, cross());
    idle_until(&mut runtime, &mut world, MenuState::ShopSell);
    let _ = runtime.take_ui_cue();
    runtime.tick(&mut world, down());
    let rows = MenuRuntime::sell_list_rows(&world);
    assert!(rows[1].dim && rows[1].id == ROD);
    let _ = runtime.take_ui_cue();
    runtime.tick(&mut world, cross());
    assert_eq!(
        runtime.take_ui_cue(),
        Some(legaia_engine_menus::shop_cues::SHOP_REFUSAL_CUE)
    );
    for _ in 0..30 {
        runtime.tick(&mut world, MenuInput::default());
        assert!(runtime.quantity_view().is_none());
    }
    assert_eq!(runtime.ctx.state, MenuState::ShopSell.as_byte());
    assert_eq!(runtime.ctx.cursor, 1, "the hand stays on the row");
    assert_eq!(world.party.inventory.get(&ROD).copied(), Some(1));
}

/// The kind-4 list keeps its selection behind the stepper: after a sale the
/// hand is back on the row it sold from, not on row 0 - and when the sale
/// emptied the last row, on the new last row.
#[test]
fn a_sale_returns_the_hand_to_its_row() {
    const ETHER: u8 = 0x78;
    let mut world = world_with_gold(0);
    world.party.inventory.insert(POTION, 4);
    world.party.inventory.insert(ETHER, 1);
    let two = || {
        ShopSession::new(ShopInventory::new(
            1,
            vec![
                ShopItem {
                    item_id: POTION,
                    price: PRICE,
                },
                ShopItem {
                    item_id: ETHER,
                    price: PRICE,
                },
            ],
        ))
    };
    let mut runtime = MenuRuntime::new("/tmp/legaia-w4a");
    runtime.open_shop_menu(two());
    stand_open(&mut runtime, &mut world);
    runtime.tick(&mut world, down());
    runtime.tick(&mut world, cross());
    idle_until(&mut runtime, &mut world, MenuState::ShopSell);
    let rows = MenuRuntime::sell_list_rows(&world).len();
    assert_eq!(rows, 2);
    runtime.tick(&mut world, down());
    assert_eq!(runtime.ctx.cursor, 1);
    let sold = MenuRuntime::sell_list_rows(&world)[1].id;
    // Sell one copy of row 1.
    runtime.tick(&mut world, cross());
    runtime.tick(&mut world, MenuInput::default());
    runtime.tick(&mut world, cross());
    idle_until(&mut runtime, &mut world, MenuState::ShopSell);
    let after = MenuRuntime::sell_list_rows(&world);
    let expected = if after.iter().any(|r| r.id == sold) {
        1
    } else {
        after.len() - 1
    };
    assert_eq!(runtime.ctx.cursor as usize, expected);
}

/// Issue #645: the sell list under the stepper stays on the page and row it
/// was confirmed on. Retail's stepper only idles the kind-4 list (mode `0`),
/// so window 38 goes on drawing the same page with the hand on the same row;
/// the menu VM's route into `ShopQuantity` drops `ctx.cursor` to `0`, which
/// the list must not follow (it showed page 1, row 0, until the stepper
/// closed).
#[test]
fn the_sell_list_keeps_its_page_and_row_under_the_stepper() {
    let mut world = world_with_gold(0);
    // Fifteen stacks: window 38 pages eleven rows, so two pages.
    for id in 0x60..0x6F {
        world.party.inventory.insert(id, 3);
    }
    let mut runtime = MenuRuntime::new("/tmp/legaia-w4a");
    runtime.open_shop_menu(shop());
    stand_open(&mut runtime, &mut world);
    runtime.tick(&mut world, down());
    runtime.tick(&mut world, cross());
    idle_until(&mut runtime, &mut world, MenuState::ShopSell);
    assert_eq!(MenuRuntime::sell_list_rows(&world).len(), 15);
    // Flip to page two, then step to its third row.
    runtime.tick(&mut world, right());
    runtime.tick(&mut world, down());
    runtime.tick(&mut world, down());
    let row = runtime.ctx.cursor;
    assert!(row >= 11, "the hand is on page two (row {row})");
    assert_eq!(runtime.shop_list_cursor(), row);

    runtime.tick(&mut world, cross());
    assert_eq!(runtime.ctx.state, MenuState::ShopQuantity.as_byte());
    for _ in 0..3 {
        assert!(runtime.quantity_view().is_some());
        assert_eq!(
            runtime.shop_list_cursor(),
            row,
            "the list under the stepper keeps its row and page"
        );
        runtime.tick(&mut world, MenuInput::default());
    }
    // Sell one copy: the stack survives, the hand stays put.
    runtime.tick(&mut world, cross());
    assert_eq!(runtime.shop_list_cursor(), row);
    idle_until(&mut runtime, &mut world, MenuState::ShopSell);
    assert!(runtime.quantity_view().is_none());
    assert_eq!(runtime.ctx.cursor, row);
    assert_eq!(runtime.shop_list_cursor(), row);
}

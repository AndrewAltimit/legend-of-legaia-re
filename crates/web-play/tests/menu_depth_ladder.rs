//! Depth ladder for the **equip / shop / menu-window** surfaces of the
//! browser play page - the rungs `play_compose_ladder` browses past.
//!
//! The composition ladder proves the page *renders* each screen it routes to.
//! It does not push any screen to its commit: its shop rung confirms the
//! second row of the Buy/Sell/Quit picker (Sell), its Equip rung browses the
//! slot list without a Cross, and its Items rung stops at the first confirm.
//! Every one of those beats is where the retail sub-screens this ladder covers
//! actually live, so the whole cluster read never-entered under a ladder that
//! demonstrably opened their parent screens.
//!
//! What each rung drives, and the retail routine it is there to enter:
//!
//! | # | rung | reaches |
//! |---|---|---|
//! | 1 | equipment shop -> buy list -> **recipient picker** | `FUN_801DB21C` buy-list confirm dispatch, `FUN_801DB380` recipient sub-screen, and the three windows it paints: 36 (`FUN_801D56FC`), 41 (`FUN_801D4C28`), the compare chain (`FUN_801D1290`) and its seeder (`FUN_801CF5D0`) |
//! | 2 | shop vendor plate | window 33 (`FUN_801DCF14`) - needs a scene shop with a resolvable vendor name |
//! | 5 | shop **sell** driven to its quantity window | window 37 (`FUN_801D5944`) - the buy side's stepper is a different window with a different painter, so a buy rung never paints it |
//! | 3 | Equip screen driven to a **candidate list + commit** | `FUN_801D9C14` trial-equip preview, `FUN_801CF760` Best Equipment applier |
//! | 4 | Items screen driven past the command window | the throw-out discard confirm (`FUN_801D1B20`) and the Arrange sort (`FUN_801D64A8`) |
//!
//! Every rung composes through the page's own read surface
//! (`play_overlay_draws_json` / `play_menu_draws_json`), so a builder that
//! runs and emits nothing fails the rung instead of passing as "entered" -
//! the distinction the reach report alone cannot make.
//!
//! ## Two defects this ladder found on the field item-use path
//!
//! Neither is fixed here (both live outside this ladder's files) and both are
//! why the Items rung is not scored on the bag:
//!
//! 1. **A field item use is never consumed.**
//!    `field_menu_dispatch::apply_inventory_outcome` applies the effect and
//!    never decrements the stack; nothing outside the *battle* command flow
//!    calls `World::consume_item`. Measured: a completed pause-menu use of a
//!    Healing Leaf leaves the bag count unchanged.
//! 2. **A field heal lands on the wrong record.** `World::use_item` writes
//!    `actors[slot].battle.hp`, the battle mirror, while the field menu (and
//!    every field readout) shows the roster `CharacterRecord`. Measured: the
//!    same completed use returns `HealedHp { amount: 150 }` and leaves the
//!    roster HP exactly where it was.
//!
//! Coverage export (what wires this into the reach report):
//!
//! ```text
//! cargo llvm-cov -p legaia-web-play --test integration menu_depth_ladder:: \
//!     --json --output-path target/cov-menu_depth_ladder.json
//! ```
//!
//! Exported **without** `--release`: an optimised export loses inlined
//! callees to a zero-count out-of-line record, which is indistinguishable
//! from never-called.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset. CI runs without disc data.

#![cfg(not(target_arch = "wasm32"))]

use legaia_engine_system::input::PadButton;
use legaia_web_play::runtime::LegaiaRuntime;

/// 320x240 keeps `stage_transform` at identity, so the JSON pens are raw
/// `engine-ui` output (the contract `menu_parity.rs` relies on).
const W: u32 = 320;
const H: u32 = 240;

fn json(s: &str) -> serde_json::Value {
    serde_json::from_str(s).unwrap_or(serde_json::Value::Null)
}

fn text_count(v: &serde_json::Value) -> usize {
    v["texts"].as_array().map(|a| a.len()).unwrap_or(0)
}

/// The overlay's composed glyph-quad count. The draw JSON carries quads, not
/// strings (`play_menu::quad_json`), so "did this panel paint" is a count
/// question - which is exactly the non-vacuity the reach report cannot ask:
/// a builder that runs and emits nothing reads *entered* to a coverage join
/// and blank to a player.
fn overlay_quads(rt: &mut LegaiaRuntime) -> usize {
    text_count(&json(&rt.play_overlay_draws_json(W, H)))
}

/// Tick the shop with an idle pad until a screen's opening has played out.
/// A merchant open closes a curtain over the field within
/// [`SHOP_OPEN_RAMP_TICKS`](legaia_engine_menu_runtime::menu_runtime::SHOP_OPEN_RAMP_TICKS)
/// with no window up - the overlay draws nothing but the curtain - and
/// every screen's incoming windows then slide in from their park edges over
/// [`SHOP_SLIDE_FRAMES`](legaia_engine_menus::shop::SHOP_SLIDE_FRAMES)
/// (retail's per-vsync captures). A composition read before that is a read
/// of the fade, not of the screen.
fn settle_shop(rt: &mut LegaiaRuntime) {
    let frames = legaia_engine_menu_runtime::menu_runtime::SHOP_OPEN_RAMP_TICKS as usize
        + usize::from(legaia_engine_menus::shop::SHOP_SLIDE_FRAMES)
        + 2;
    for _ in 0..frames {
        // The field runs on until the opening curtain has shut, as the page
        // steps it: the curtain counts the field's own passes.
        if rt.play_shop_is_open() && !rt.debug_menu_runtime().suspends_field() {
            rt.tick_frame().expect("tick_frame");
            rt.play_shop_after_tick(0);
        } else {
            rt.play_shop_input(0);
        }
    }
}

// ---------------------------------------------------------------------------
// Rung 1 + 2 - the shop cluster
// ---------------------------------------------------------------------------

/// Open the equipment shop and walk it to the recipient picker.
///
/// The route is the retail one and every hop is asserted: the top picker's
/// row 0 (Buy) opens the stock list, and a confirm on an equipment row runs
/// `shop::buy_list_confirm_route`. Only the `RecipientPicker` arm parks the
/// list and installs a [`BuyRecipientSession`]; a stackable row would take
/// the quantity picker and a row over the purse would buzz, so reaching
/// `debug_recipient_picker_open()` is proof the kind-1 arm ran and not
/// merely that a shop opened.
fn rung1_recipient_picker(rt: &mut LegaiaRuntime) -> Result<(), String> {
    if !rt.debug_open_equipment_shop() {
        return Err("equipment shop did not open (no equip-stat table?)".into());
    }
    if !rt.play_shop_is_open() {
        return Err("shop session not reported open".into());
    }
    // Top picker row 0 = Buy.
    settle_shop(rt);
    rt.play_shop_input(PadButton::Cross.mask());
    settle_shop(rt);
    // Baseline: the buy list alone, before any recipient window exists.
    let list_frame = rt.play_overlay_draws_json(W, H);
    let list_quads = text_count(&json(&list_frame));
    if list_quads == 0 {
        return Err("buy list composed no glyph quads".into());
    }

    // Confirm rows until one takes the recipient route. Every row this shop
    // stocks is equipment and the purse is at GOLD_CAP, so row 0 should do
    // it; the sweep exists so a stock list whose first row is a quest-item
    // alias does not stall the rung.
    let mut opened = false;
    for _ in 0..4u32 {
        rt.play_shop_input(PadButton::Cross.mask());
        if rt.debug_recipient_picker_open() {
            opened = true;
            break;
        }
        // Back out of whatever sub-screen the row took, then step down one.
        rt.play_shop_input(PadButton::Circle.mask());
        rt.play_shop_input(PadButton::Down.mask());
    }
    if !opened {
        return Err(format!(
            "no buy-list row took the RecipientPicker route (menu state {:#04x})",
            rt.debug_menu_state_byte()
        ));
    }
    settle_shop(rt);

    // The picker is up: its windows must actually paint. Window 36 is the
    // target list (the bag row + one row per member), window 41 the
    // party-wide compare - both come out of `recipient_picker_draws_for`.
    // The picker is a screen of its own, not an overlay on the list: its
    // window set (`shop::shop_screen_windows`, retail's widget script) drops
    // the list window 40 and adds 36, so the frame is scored on a *change*
    // from the list frame rather than on a quad-count delta. Where each
    // window's content lands is `shop_overlay_parity`'s rect assertion.
    let picker_frame = rt.play_overlay_draws_json(W, H);
    let draws = json(&picker_frame);
    if draws["open"] != true {
        return Err("recipient picker open but the overlay reports closed".into());
    }
    let picker_quads = text_count(&draws);
    if picker_quads == 0 || picker_frame == list_frame {
        return Err(format!(
            "the recipient picker drew nothing of its own over the list \
             ({list_quads} quads before, {picker_quads} with the picker up)"
        ));
    }

    // Walk every row of the picker, composing each - the compare column is
    // rebuilt per member, so this is what runs the seeder for each record.
    for _ in 0..4 {
        rt.play_shop_input(PadButton::Down.mask());
        let _ = rt.play_overlay_draws_json(W, H);
    }

    // Confirm rows until the session commits. Retail has three arms here and
    // this loop covers all of them: a party row the mask forbids buzzes and
    // *stays* (so the loop continues), row 0 buys into the bag, an
    // equippable party row buys and equips. Both buying arms debit the
    // purse and end the session on the following frame, so the assertion
    // is the purse - a picker that closed without one is a commit that
    // granted an item for free.
    let gold_before = money(rt);
    let mut committed = false;
    for _ in 0..8 {
        rt.play_shop_input(PadButton::Cross.mask());
        let _ = rt.play_overlay_draws_json(W, H);
        // The commit's `Exit` phase releases on the next frame.
        rt.play_shop_input(0);
        if !rt.debug_recipient_picker_open() {
            committed = true;
            break;
        }
        rt.play_shop_input(PadButton::Down.mask());
        let _ = rt.play_overlay_draws_json(W, H);
    }
    if !committed {
        return Err("no recipient row ever committed (every row buzzed?)".into());
    }
    let gold_after = money(rt);
    if gold_after >= gold_before {
        return Err(format!(
            "recipient commit did not debit the purse ({gold_before} -> {gold_after})"
        ));
    }
    Ok(())
}

/// The party purse off the page's own menu model (the same read the browser
/// overlay prints).
fn money(rt: &mut LegaiaRuntime) -> i64 {
    json(&rt.field_menu_model_json())["gold"]
        .as_i64()
        .unwrap_or(-1)
}

/// Scenes whose MAN carries exactly **one** named merchant record. The
/// vendor plate resolves its label by matching the open session's stock
/// against `World::shops.scene_shops`, and falls back to the sole shop when the
/// scene has exactly one - so a one-shop scene is what lets a debug-opened
/// stock list still carry a real vendor name. Measured off the disc: every
/// other shop-bearing scene ships two or more records.
const ONE_SHOP_SCENES: [&str; 3] = ["town0b", "town0c", "town0d"];

/// Window 33 - the vendor plate (`FUN_801DCF14`). It draws **only** when the
/// shop session resolves a non-empty vendor name, which the synthetic shop in
/// `town01` never does: that scene ships no merchant record, so the name
/// lookup misses and the window is skipped entirely. This rung therefore
/// changes scene first, and asserts the plate by the draw delta between a
/// scene that can name its vendor and one that cannot.
fn rung2_vendor_plate(rt: &mut LegaiaRuntime) -> Result<(), String> {
    close_shop(rt);

    // Baseline: the same stock list in a scene with no merchant record.
    rt.enter_field("town01")
        .map_err(|_| "enter town01 failed".to_string())?;
    if !rt.debug_open_test_shop() {
        return Err("test shop did not open in town01".into());
    }
    settle_shop(rt);
    let unnamed = overlay_quads(rt);
    if unnamed == 0 {
        return Err("shop overlay drew no glyph quads at all".into());
    }
    close_shop(rt);

    for scene in ONE_SHOP_SCENES {
        if rt.enter_field(scene).is_err() {
            continue;
        }
        if !rt.debug_open_test_shop() {
            close_shop(rt);
            continue;
        }
        settle_shop(rt);
        let named = overlay_quads(rt);
        close_shop(rt);
        if named > unnamed {
            return Ok(());
        }
    }
    Err(format!(
        "no one-shop scene added a vendor-plate draw over the {unnamed}-quad \
         baseline - window 33 painted nothing"
    ))
}

/// Back out of the shop to the field. Triangle is the menu cancel; this used
/// to press Circle, which the shop ignores, so no rung ever closed its shop
/// and the pause-menu rungs below ran over a still-open one - which the menu
/// gate now refuses, as retail's does (the shop owns the screen).
///
/// Each cancel steps back one screen and its windows slide out before the
/// next screen's take the pad, so the presses are spaced by idle frames.
fn close_shop(rt: &mut LegaiaRuntime) {
    for _ in 0..12 {
        if !rt.play_shop_is_open() {
            return;
        }
        rt.play_shop_input(PadButton::Triangle.mask());
        settle_shop(rt);
    }
}

// ---------------------------------------------------------------------------
// Rung 5 - the shop's SELL side, driven to its quantity window
// ---------------------------------------------------------------------------

/// Window 37 (`FUN_801D5944`), the sell quantity stepper.
///
/// Every shop rung in the union drives the **buy** branch, and the two sides
/// are different screens with different painters: the buy stepper is window
/// 35 and the sell stepper window 37, each filtered on the live
/// `QuantityPicker`'s own `buying` flag by both hosts. So a ladder that buys
/// however deeply never paints the sell panel, which is what left
/// `sell_quantity_draws_for` never-entered while its buy twin was covered.
///
/// The route is retail's: the root picker's Sell row opens the price-gated
/// slot walk (`MenuRuntime::sell_list_rows`), a confirm on a sellable row
/// routes the widget VM to `ShopQuantity`, and the runtime installs a
/// `SellQuantitySession` on the frame after. A row the shop cannot buy
/// (price zero - retail's quest-item arm) opens no picker at all, so the
/// rung sweeps rows rather than assuming row 0 sells.
fn rung5_sell_quantity(rt: &mut LegaiaRuntime) -> Result<(), String> {
    const SHOP_SELL: u8 = 0x1A;
    const SHOP_QUANTITY: u8 = 0x1B;

    close_shop(rt);
    if !rt.debug_open_test_shop() {
        return Err("test shop did not open for the sell rung".into());
    }
    // Top picker: row 0 Buy, row 1 Sell.
    settle_shop(rt);
    rt.play_shop_input(PadButton::Down.mask());
    rt.play_shop_input(PadButton::Cross.mask());
    settle_shop(rt);
    if rt.debug_menu_state_byte() != SHOP_SELL {
        let got = rt.debug_menu_state_byte();
        close_shop(rt);
        return Err(format!(
            "the Sell row did not open the sell list (menu state {got:#04x})"
        ));
    }
    // Baseline: the parked sell list alone, before any stepper window.
    let list_quads = overlay_quads(rt);
    if list_quads == 0 {
        return Err("the sell list composed no glyph quads".into());
    }

    let mut staged = false;
    for _ in 0..8u32 {
        rt.play_shop_input(PadButton::Cross.mask());
        // The VM routes on the confirm; the picker installs on the next
        // frame, which is what the neutral step below delivers.
        rt.play_shop_input(0);
        if rt.debug_menu_state_byte() == SHOP_QUANTITY {
            staged = true;
            break;
        }
        rt.play_shop_input(PadButton::Down.mask());
    }
    if !staged {
        let got = rt.debug_menu_state_byte();
        close_shop(rt);
        return Err(format!(
            "no sell row reached the quantity screen (menu state {got:#04x})"
        ));
    }
    settle_shop(rt);

    // The stepper screen is not additive over the sell list - it parks the
    // list and draws in its place - so the panel is scored on a *change*
    // rather than on a delta: a non-empty frame that differs from the list
    // frame, and a composed frame that moves when the count does. The second
    // half is what an idempotent readout cannot fake: only a painter reading
    // the live `QuantityPicker` re-lays its quantity, separator, held count
    // and right-packed total.
    let with_panel = rt.play_overlay_draws_json(W, H);
    let panel_quads = text_count(&json(&with_panel));
    if panel_quads == 0 {
        close_shop(rt);
        return Err("the sell quantity screen composed no glyph quads".into());
    }
    if panel_quads == list_quads {
        close_shop(rt);
        return Err(format!(
            "the quantity screen drew the same {list_quads} quads as the \
             parked sell list - window 37 painted nothing"
        ));
    }
    // The picker opens at its bound, so Down is the step that has room.
    rt.play_shop_input(PadButton::Down.mask());
    let stepped = rt.play_overlay_draws_json(W, H);
    if stepped == with_panel {
        close_shop(rt);
        return Err("stepping the sell count did not change the composed panel".into());
    }
    close_shop(rt);
    Ok(())
}

// ---------------------------------------------------------------------------
// Rung 3 - the Equip screen, driven to a commit
// ---------------------------------------------------------------------------

/// Drive the Equip sub-screen past browse: confirm row 0 (Best Equipment),
/// then open a slot's candidate list and move the cursor through it.
///
/// Row 0 runs `equip_session::apply_best_equipment` (`FUN_801CF760`); every
/// other row opens the candidate list, whose open / move / confirm beats each
/// re-run the trial-equip preview `EquipSession::preview_candidate`
/// (`FUN_801D9C14`). Neither is reachable by browsing the slot list, which is
/// all the composition ladder does.
///
/// ## The Equip row opens on the character picker
///
/// Retail's first Equip step is the character picker (sub-screen `0x12`,
/// `FUN_801D98F0`), so the first Cross picks the character and only the
/// **second** reaches the slot browse's row 0. This rung once pressed Cross
/// once, named that press Best Equipment, and never ran the applier - the
/// screen it drew next was the slot browse, which looks like progress.
///
/// Row 0 also needs something to apply: on a cold-start bag every armament
/// slot already holds its best candidate, so the applier changes nothing and
/// retail buzzes. The rung seeds the one piece of state that is - a better
/// sword in the bag, a shop purchase's worth - and scores the confirm on its
/// positive effect: the slot browse must redraw with the new weapon.
fn rung3_equip_depth(rt: &mut LegaiaRuntime) -> Result<(), String> {
    // A sword Vahn can equip that outranks his starting one.
    const BETTER_SWORD: &str = "0x27";
    let _ = rt.cheat_give_item(BETTER_SWORD, 1);
    if !rt.play_menu_open_row("Equip") {
        return Err("Equip row did not open its sub-screen".into());
    }
    let before = json(&rt.play_menu_draws_json(W, H));
    if text_count(&before) == 0 {
        return Err("Equip screen drew nothing on open".into());
    }
    // The character picker: Cross hands the pad to the slot browse.
    rt.play_menu_press(PadButton::Cross.mask());
    let browse = rt.play_menu_draws_json(W, H);
    // Row 0 = Best Equipment.
    rt.play_menu_press(PadButton::Cross.mask());
    if rt.play_menu_draws_json(W, H) == browse {
        return Err("Best Equipment changed nothing with a better sword in the bag".into());
    }

    // Then every armament slot's candidate list: open it, walk it, confirm
    // the hovered row, and answer the Yes/No prompt.
    for slot_row in 1..=5u32 {
        for _ in 0..slot_row {
            rt.play_menu_press(PadButton::Down.mask());
            let _ = rt.play_menu_draws_json(W, H);
        }
        rt.play_menu_press(PadButton::Cross.mask());
        let _ = rt.play_menu_draws_json(W, H);
        for edge in [
            PadButton::Down.mask(),
            PadButton::Down.mask(),
            PadButton::Up.mask(),
        ] {
            rt.play_menu_press(edge);
            let _ = rt.play_menu_draws_json(W, H);
        }
        rt.play_menu_press(PadButton::Cross.mask());
        let _ = rt.play_menu_draws_json(W, H);
        rt.play_menu_press(PadButton::Cross.mask());
        let _ = rt.play_menu_draws_json(W, H);
        // Back to the slot list for the next slot.
        for _ in 0..3 {
            rt.play_menu_press(PadButton::Circle.mask());
            let _ = rt.play_menu_draws_json(W, H);
            if !rt.play_menu_is_open() {
                break;
            }
        }
        if !rt.play_menu_is_open() && !rt.play_menu_open_row("Equip") {
            return Err(format!("Equip did not re-open for slot row {slot_row}"));
        }
    }
    rt.play_menu_close();
    Ok(())
}

// ---------------------------------------------------------------------------
// Rung 4 - the Items screen, driven past the command window
// ---------------------------------------------------------------------------

/// Items, all three command rows driven past the point the composition
/// ladder stops.
///
/// | row | reaches |
/// |---|---|
/// | 0 Use | the item list, then the **field target panel** (`FUN_801D0520`) once a usable row is confirmed |
/// | 1 Throw Out | the throw-out list, then the **discard confirm** (`FUN_801D1B20`) |
/// | 2 Arrange | the bag sort kernel `arrange_bag_slots` (`FUN_801D64A8`) |
///
/// ## The Use row needs a hurt party, and that is retail's rule
///
/// The starting bag's only usable item is a Healing Leaf, and retail's
/// menu-usability gate (`FUN_8003043C`, ported as `item_has_valid_target`)
/// omits a heal entirely while every living ally is at full HP. A pad ladder
/// that boots into town and opens Items therefore has **no** confirmable row
/// and its Use confirm is a legitimate buzz - which is why the target panel
/// stayed unentered under a ladder that opened the Items screen, and why this
/// rung drives the two rows that need no such state. What the Use arm needs
/// is a party that has taken damage, i.e. a fight played to its finish; the
/// browser battle is command-driven and does not resolve under a pad-tap
/// stream, so that stays a reach-triage row rather than a rung here.
///
/// ## Why the throw-out is scored after the unwind
///
/// The bag only moves once the sub-session finishes: retail applies the Items
/// screen's outcome when the hand leaves the command window, and the port
/// keeps that ordering (`apply_inventory_outcome` runs on `is_done`).
/// Measuring before the unwind reads every discard as a no-op.
///
/// ## Arrange runs before the discard, and the order is load-bearing
///
/// Retail's command dispatch scans the bag first and buzzes on an empty one,
/// so **every** row's confirm is a no-op once the bag runs dry - including
/// Arrange. Driven after the discard leg, a cold-boot bag small enough to
/// empty takes that buzz, the sort never runs, and the idempotence check
/// below passes for the wrong reason: a sort that did not happen leaves the
/// drawn list identical to itself. A coverage export measured exactly that,
/// with `arrange_bag_slots` at zero executions while this rung was green.
///
/// So Arrange is driven on the untouched bag, and the confirm is guarded by
/// the row count the screen is drawing - which is the condition retail's own
/// dispatch tests. An idempotence assertion cannot tell "stable sort" from
/// "no sort"; only its precondition can.
fn rung4_items_depth(rt: &mut LegaiaRuntime) -> Result<(), String> {
    // --- Row 2: Arrange, on the bag as the boot left it. ---
    //
    // The sort has no state the page exposes directly, so it is scored on
    // the property a sort has and a shuffle does not: applying it twice must
    // leave the drawn list identical to applying it once.
    if bag_total(rt) <= 0 {
        return Err("the bag is empty before Arrange - the command dispatch \
                    buzzes and the sort cannot run"
            .into());
    }
    if !rt.play_menu_open_row("Items") {
        return Err("Items did not open for Arrange".into());
    }
    rt.play_menu_press(PadButton::Down.mask());
    rt.play_menu_press(PadButton::Down.mask());
    // The windows are read once the press has played out.
    let sort = |rt: &mut LegaiaRuntime| {
        rt.play_menu_press(PadButton::Cross.mask());
        for _ in 0..30 {
            rt.play_menu_press(0);
        }
    };
    sort(rt);
    let once = rt.play_menu_draws_json(W, H);
    if text_count(&json(&once)) == 0 {
        return Err("the Items list drew nothing after Arrange".into());
    }
    sort(rt);
    let twice = rt.play_menu_draws_json(W, H);
    if once != twice {
        return Err(
            "Arrange is not idempotent - a second sort re-ordered the drawn \
             list, so the kernel is not sorting by a stable rank"
                .into(),
        );
    }
    unwind_menu(rt);

    // --- Row 1: Throw Out, to its discard confirm. ---
    let before = bag_total(rt);
    if !rt.play_menu_open_row("Items") {
        return Err("Items did not re-open for Throw Out".into());
    }
    rt.play_menu_press(PadButton::Down.mask());
    rt.play_menu_press(PadButton::Cross.mask());
    let _ = rt.play_menu_draws_json(W, H);
    rt.play_menu_press(PadButton::Cross.mask());
    let confirm = json(&rt.play_menu_draws_json(W, H));
    if text_count(&confirm) == 0 {
        return Err("throw-out confirm drew nothing".into());
    }
    // The confirm seeds on No (retail); Up moves the hand to Yes.
    rt.play_menu_press(PadButton::Up.mask());
    rt.play_menu_press(PadButton::Cross.mask());
    let _ = rt.play_menu_draws_json(W, H);
    unwind_menu(rt);
    let after = bag_total(rt);
    if after >= before {
        return Err(format!(
            "the throw-out confirm's Yes discarded nothing ({before} -> {after})"
        ));
    }

    Ok(())
}

/// Total item count across the bag, off the page's own menu model.
fn bag_total(rt: &mut LegaiaRuntime) -> i64 {
    json(&rt.field_menu_model_json())["items"]
        .as_array()
        .map(|a| a.iter().filter_map(|i| i["count"].as_i64()).sum::<i64>())
        .unwrap_or(0)
}

fn unwind_menu(rt: &mut LegaiaRuntime) {
    for _ in 0..8 {
        if !rt.play_menu_is_open() {
            break;
        }
        rt.play_menu_press(PadButton::Circle.mask());
        let _ = rt.play_menu_draws_json(W, H);
    }
    rt.play_menu_close();
}

// ---------------------------------------------------------------------------
// Runner
// ---------------------------------------------------------------------------

#[test]
fn menu_depth_ladder() {
    let Ok(disc) = std::env::var("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let Ok(bytes) = std::fs::read(&disc) else {
        eprintln!("[skip] disc unreadable (disc-gated)");
        return;
    };
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).expect("load_disc");
    rt.enter_field("town01").expect("enter_field(town01)");
    for _ in 0..8 {
        rt.tick_frame().expect("tick_frame");
    }

    type Rung = (&'static str, fn(&mut LegaiaRuntime) -> Result<(), String>);
    let rungs: [Rung; 5] = [
        ("shop-recipient-picker", rung1_recipient_picker),
        ("shop-vendor-plate", rung2_vendor_plate),
        ("shop-sell-quantity", rung5_sell_quantity),
        ("equip-depth", rung3_equip_depth),
        ("items-depth", rung4_items_depth),
    ];

    let mut failures = Vec::new();
    for (name, rung) in rungs {
        match rung(&mut rt) {
            Ok(()) => eprintln!("[rung] {name}: cleared"),
            Err(why) => {
                eprintln!("[stall] {name}: {why}");
                failures.push(format!("{name}: {why}"));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "w1f2 menu-depth ladder stalled:\n  {}",
        failures.join("\n  ")
    );
}

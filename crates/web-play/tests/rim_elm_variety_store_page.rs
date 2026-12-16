//! Disc-gated: the Rim Elm Variety Store (`town0c`, the village after the
//! Mist) opens its shop on every talk, and the kid's line does not stay over
//! the shop, on the browser page's own frame loop
//! (`LegaiaRuntime::frame_ticks`).
//!
//! Two defects lived here:
//!
//! - **The line over the shop.** The press that closes the kid's last line
//!   runs his talk into op `0x49` on the same tick, and the pager draws that
//!   box for the press's own frame only. The shop suspends the field, so the
//!   talk's next step - which retires the box - did not come until the shop
//!   closed, and the line stayed drawn over every shop screen.
//! - **No shop after the save point.** A save point's `49 01` is a scripted
//!   menu press; its talk ended at the press, and the pause menu's close then
//!   raised a Done with no context to take it. The kid's op `0x49` read it as
//!   its own and went straight to his thank-you line.
//!
//! The merchant and the save point are found by their records, not by slot
//! number. Structural assertions only; skips + passes when `LEGAIA_DISC_BIN`
//! is unset.

#![cfg(not(target_arch = "wasm32"))]

use crate::runtime::LegaiaRuntime;

const CROSS: u16 = 0x4000;
const CIRCLE: u16 = 0x2000;

fn village_after_the_mist() -> Option<LegaiaRuntime> {
    let disc = std::env::var("LEGAIA_DISC_BIN").ok()?;
    let bytes = std::fs::read(&disc).ok()?;
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).ok()?;
    rt.enter_field("town0c").ok()?;
    for _ in 0..120 {
        rt.frame_ticks(1, 0, 0).ok()?;
    }
    Some(rt)
}

/// `(merchant, save point)`: the placement whose talk carries a priced shop
/// record, and the one whose talk carries the `49 01 00 21` press.
fn slots(rt: &LegaiaRuntime) -> (u8, u8) {
    let world = &rt.scene_host.host().expect("scene host").world;
    let mask = world
        .shops
        .item_shop_data
        .as_ref()
        .expect("the shop catalog installs off the disc")
        .sellable_mask();
    let mut merchant = None;
    let mut save = None;
    for (&slot, rec) in &world.npcs.dialog_prologue {
        let body = &rec.body;
        if (0..body.len()).any(|o| {
            body[o] == 0x49
                && legaia_scene_formats::shop_stock::parse_record(&body[o..], 0, Some(&mask))
                    .is_some()
        }) {
            merchant = Some(slot);
        }
        if body.windows(4).any(|w| w == [0x49, 0x01, 0x00, 0x21]) {
            save = Some(slot);
        }
    }
    (
        merchant.expect("town0c's Variety Store merchant"),
        save.expect("town0c's save point"),
    )
}

/// One talk to `slot` on presses every `cadence` frames. Leaves an open shop
/// once its windows are up. Returns whether a shop opened and how many
/// frames after its opening tick the dialog layer still drew.
fn talk(rt: &mut LegaiaRuntime, slot: u8, cadence: u32) -> (bool, u32) {
    rt.debug_talk_to_placement(slot);
    let mut opened_at = None;
    let mut box_over_shop = 0;
    for t in 0..900u32 {
        let e = match opened_at {
            Some(o) if t > o + 90 && t % 10 == 0 => CIRCLE,
            Some(_) => 0,
            None if rt.play_menu_owns_frame() && t % 20 == 0 => CIRCLE,
            None if t % cadence == 0 => CROSS,
            None => 0,
        };
        rt.frame_ticks(1, e, e).expect("frame");
        if rt.menu.is_open() {
            match opened_at {
                None => opened_at = Some(t),
                Some(_) => {
                    if rt
                        .play_dialog_draws_json(320, 240)
                        .starts_with(r#"{"open":true"#)
                    {
                        box_over_shop += 1;
                    }
                }
            }
        }
        let host = rt.scene_host.host().expect("scene host");
        if t > 30
            && !rt.menu.is_open()
            && !rt.play_menu_owns_frame()
            && host.world.dialog.inline.as_ref().is_none_or(|i| i.done)
        {
            break;
        }
    }
    for _ in 0..30 {
        rt.frame_ticks(1, 0, 0).expect("frame");
    }
    (opened_at.is_some(), box_over_shop)
}

#[test]
fn the_variety_store_opens_after_the_save_point_and_its_line_leaves_the_shop() {
    let Some(mut rt) = village_after_the_mist() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let (merchant, save) = slots(&rt);

    // The save point: the menu opens and is backed out of.
    talk(&mut rt, save, 12);
    let screen = &rt.scene_host.host().unwrap().world.field_vm.submode_screen;
    assert!(
        !screen.done,
        "the save point's talk took its menu's Done: none is left over"
    );

    // Press cadences that land the closing press on different frames of the
    // kid's line, the ones that ran the talk into the shop op on the press's
    // own tick among them.
    for cadence in [3, 8, 12, 17, 24] {
        let (opened, box_over_shop) = talk(&mut rt, merchant, cadence);
        assert!(opened, "cadence {cadence}: the Variety Store opened");
        assert_eq!(
            box_over_shop, 0,
            "cadence {cadence}: the kid's line drew over the shop"
        );
    }
}

/// A save point opens its menu straight on the Save screen, so backing out of
/// it closes the menu on the press's own tick, as the native window does: the
/// root command list is not up for a frame on the way out.
#[test]
fn backing_out_of_a_save_point_never_shows_the_root_list() {
    let Some(mut rt) = village_after_the_mist() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let (_, save) = slots(&rt);
    rt.debug_talk_to_placement(save);
    let mut saves = 0;
    for t in 0..900u32 {
        let e = match rt.play_menu_owns_frame() {
            true if saves > 60 && t % 20 == 0 => CIRCLE,
            false if saves == 0 && t % 12 == 0 => CROSS,
            _ => 0,
        };
        rt.frame_ticks(1, e, e).expect("frame");
        if rt.play_menu_sub_is_open() {
            saves += 1;
        } else if saves > 0 {
            assert!(
                !rt.play_menu_is_open(),
                "tick {t}: the root list came up behind the Save screen"
            );
            return;
        }
    }
    panic!("the Save screen was up {saves} ticks and never left");
}

/// PSX mode hands a reading box's fill over apart from the sprites, a row each,
/// for the page's GL pass; the clean picture keeps it among them.
#[test]
fn a_reading_box_hands_its_fill_over_by_the_row_in_psx_mode() {
    let Some(mut rt) = village_after_the_mist() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let (merchant, _) = slots(&rt);
    rt.debug_talk_to_placement(merchant);
    let mut draws = |psx: bool| -> serde_json::Value {
        rt.page_toggles.psx_render = psx;
        for _ in 0..120 {
            let v: serde_json::Value =
                serde_json::from_str(&rt.play_dialog_draws_json(320, 240)).unwrap();
            if v["open"] == true {
                return v;
            }
            rt.frame_ticks(1, 0, 0).expect("frame");
        }
        panic!("no reading box");
    };
    let (clean, psx) = (draws(false), draws(true));
    assert!(clean["fill"].is_null());
    let rows = psx["fill"].as_array().expect("fill rows");
    assert!(rows.len() > 8, "{} rows", rows.len());
    for w in rows.windows(2) {
        assert_eq!(w[1][1].as_i64(), w[0][1].as_i64().map(|y| y + 1));
    }
    let sprites = |v: &serde_json::Value| v["sprites"].as_array().unwrap().len();
    assert_eq!(sprites(&psx) + 1, sprites(&clean), "only the fill left");
}

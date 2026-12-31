//! The editor over synthetic cards: no Sony bytes, every block built here.

use legaia_save::card::{
    self, BLOCK_SIZE, RETAIL_BLOCK_CHECKSUM_OFFSET, RETAIL_CHAR_RECORD_HEADER_SIZE,
    RETAIL_CHAR_RECORD_STRIDE, RETAIL_COINS_OFFSET, RETAIL_GAME_DATA_OFFSET, RETAIL_GOLD_OFFSET,
    RETAIL_INVENTORY_OFFSET, RETAIL_PARTY_COUNT_OFFSET, RETAIL_PARTY_MEMBERS_OFFSET,
    RETAIL_SUMMARY_LEVELS_OFFSET, SAVE_BLOCK_MAGIC, formatted_card_image,
    restamp_sc_block_checksum, sc_block_checksum_valid, write_retail_save_summary,
};
use legaia_save::coin_repair::DELILAS_COIN_OVERFLOW;
use legaia_save::emu::{self, Format, VMP_HEADER_SIZE, VMP_MAGIC};
use legaia_save::minigame_save::{RETAIL_FISHING_POINTS_OFFSET, RETAIL_POINT_CARD_OFFSET};
use serde_json::Value;

use crate::editor::{Edit, apply, diff, export, open};

const BLOCK: u8 = 2;
const NAME: &str = "BASCUS-94254PRO-01";

fn record(n: usize) -> usize {
    RETAIL_GAME_DATA_OFFSET + RETAIL_CHAR_RECORD_HEADER_SIZE + n * RETAIL_CHAR_RECORD_STRIDE
}

/// A pattern-filled Legaia block: Vahn and Noa named and in the party, the
/// summary composed from them, two item stacks, `coins` in the bank, points in
/// both point stores, and a
/// valid checksum.
fn legaia_block(coins: u32) -> Vec<u8> {
    let mut sc: Vec<u8> = (0..BLOCK_SIZE)
        .map(|i| (i as u8).wrapping_mul(29) ^ 0x5A)
        .collect();
    sc[..2].copy_from_slice(&SAVE_BLOCK_MAGIC);
    let w16 =
        |sc: &mut Vec<u8>, at: usize, v: u16| sc[at..at + 2].copy_from_slice(&v.to_le_bytes());
    for (n, name) in [(0usize, &b"Vahn"[..]), (1, b"Noa"), (2, b"")] {
        let r = record(n);
        let at = r + legaia_save::character::NAME_OFFSET;
        sc[at..at + 9].fill(0);
        sc[at..at + name.len()].copy_from_slice(name);
        sc[r + 0x130] = 10 + n as u8;
        sc[r..r + 4].copy_from_slice(&5000u32.to_le_bytes());
        w16(&mut sc, r + 0x104, 300); // max HP (live)
        w16(&mut sc, r + 0x106, 250); // HP
        w16(&mut sc, r + 0x108, 60);
        w16(&mut sc, r + 0x10A, 40);
        for off in (0x11C..=0x12C).step_by(2) {
            w16(&mut sc, r + off, 50);
        }
    }
    sc[RETAIL_PARTY_COUNT_OFFSET] = 2;
    sc[RETAIL_PARTY_MEMBERS_OFFSET] = 0;
    sc[RETAIL_PARTY_MEMBERS_OFFSET + 1] = 1;
    sc[RETAIL_GOLD_OFFSET..RETAIL_GOLD_OFFSET + 4].copy_from_slice(&1234i32.to_le_bytes());
    sc[RETAIL_COINS_OFFSET..RETAIL_COINS_OFFSET + 4].copy_from_slice(&coins.to_le_bytes());
    for (at, v) in [
        (RETAIL_FISHING_POINTS_OFFSET, 640i32),
        (RETAIL_POINT_CARD_OFFSET, 88),
    ] {
        sc[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    let inv = &mut sc[RETAIL_INVENTORY_OFFSET..RETAIL_INVENTORY_OFFSET + 0x200];
    inv.fill(0);
    inv[..4].copy_from_slice(&[0x77, 5, 0x78, 2]);
    write_retail_save_summary(&mut sc).unwrap();
    restamp_sc_block_checksum(&mut sc);
    sc
}

/// A formatted card holding [`legaia_block`] at [`BLOCK`] and a foreign save
/// at block 5.
fn card(coins: u32) -> Vec<u8> {
    let mut c = formatted_card_image();
    let view = emu::detect(&c).unwrap();
    view.claim_block(&mut c, BLOCK, NAME).unwrap();
    view.claim_block(&mut c, 5, "BASLUS-00000OTHER").unwrap();
    let b = BLOCK as usize * BLOCK_SIZE;
    c[b..b + BLOCK_SIZE].copy_from_slice(&legaia_block(coins));
    c[5 * BLOCK_SIZE..5 * BLOCK_SIZE + 2].copy_from_slice(&SAVE_BLOCK_MAGIC);
    c
}

/// The same save in every unsigned container, with the block it sits at.
fn every_format(coins: u32) -> Vec<(Format, Vec<u8>, u8)> {
    let src = card(coins);
    Format::ALL
        .into_iter()
        .filter(|f| !f.is_signed())
        .map(|f| {
            let bytes = export(&src, f.label(), BLOCK, "").unwrap();
            (f, bytes, if f.is_card() { BLOCK } else { 1 })
        })
        .collect()
}

fn edit(block: u8, field: &str, value: i64) -> Edit {
    Edit {
        block,
        field: field.into(),
        value,
    }
}

fn save_of(listing: &Value, block: u8) -> &Value {
    listing["saves"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["block"] == block)
        .unwrap()
}

fn field(save: &Value, id: &str) -> i64 {
    save["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == id)
        .unwrap_or_else(|| panic!("no field {id}"))["value"]
        .as_i64()
        .unwrap()
}

fn changed(a: &[u8], b: &[u8]) -> Vec<usize> {
    (0..a.len()).filter(|&i| a[i] != b[i]).collect()
}

#[test]
fn a_card_lists_its_legaia_save_and_skips_the_other() {
    let c = card(777);
    let l = open(&c, "").unwrap();
    assert_eq!(l["format"], "mcr");
    let s = save_of(&l, BLOCK);
    assert_eq!(s["legaia"], true);
    assert_eq!(s["party"], serde_json::json!(["Vahn", "Noa"]));
    assert_eq!(s["checksum_valid"], true);
    assert_eq!(field(s, "coins"), 777);
    assert_eq!(field(s, "gold"), 1234);
    assert_eq!(field(s, "fishing_points"), 640);
    assert_eq!(field(s, "point_card"), 88);
    assert_eq!(field(s, "char0.level"), 10);
    assert_eq!(field(s, "char1.hp"), 250);
    assert_eq!(field(s, "item.0"), 5);
    assert_eq!(field(s, "item.1"), 2);
    // Gala's record is empty: no group, no fields.
    assert!(
        s["fields"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| !f["id"].as_str().unwrap().starts_with("char2"))
    );
    assert_eq!(s["warnings"].as_array().unwrap().len(), 0);
    assert_eq!(save_of(&l, 5)["legaia"], false);
}

#[test]
fn every_format_round_trips_untouched_and_edits_only_two_words() {
    let words = [
        ("coins", RETAIL_COINS_OFFSET, 777, 4321),
        ("fishing_points", RETAIL_FISHING_POINTS_OFFSET, 640, 999_999),
        ("point_card", RETAIL_POINT_CARD_OFFSET, 88, 9_999_999),
    ];
    for ((format, bytes, block), (id, off, was, now)) in every_format(777)
        .into_iter()
        .flat_map(|f| words.map(|w| (f.clone(), w)))
    {
        // Load, no edit, export in the same format: byte-identical.
        assert_eq!(
            export(&apply(&bytes, &[]).unwrap(), format.label(), block, "").unwrap(),
            bytes,
            "{format:?}"
        );
        let l = open(&bytes, "").unwrap();
        assert_eq!(l["format"], format.label());
        assert_eq!(field(save_of(&l, block), id), was, "{format:?}");

        let edited = apply(&bytes, &[edit(block, id, now)]).unwrap();
        let out = export(&edited, format.label(), block, "").unwrap();
        let view = emu::detect(&out).unwrap();
        let base = view.sc_block_offset(out.len(), block).unwrap();
        let sc = view.sc_block(&out, block).unwrap();
        assert!(sc_block_checksum_valid(sc), "{format:?}");
        let word = base + off;
        let ck = base + RETAIL_BLOCK_CHECKSUM_OFFSET;
        let diffs = changed(&bytes, &out);
        assert!(!diffs.is_empty());
        assert!(
            diffs
                .iter()
                .all(|&i| (word..word + 4).contains(&i) || (ck..ck + 4).contains(&i)),
            "{format:?}: only the {id} and checksum words move: {diffs:?}"
        );
        let s2 = open(&out, "").unwrap();
        assert_eq!(field(save_of(&s2, block), id), now);
        assert!(
            save_of(&s2, block)["warnings"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn an_edited_save_converts_to_every_format_and_back() {
    let src = apply(&card(777), &[edit(BLOCK, "gold", 99_000)]).unwrap();
    let want = emu::detect(&src)
        .unwrap()
        .sc_block(&src, BLOCK)
        .unwrap()
        .to_vec();
    for target in Format::ALL.into_iter().filter(|f| !f.is_signed()) {
        let out = export(&src, target.label(), BLOCK, "").unwrap();
        let block = if target.is_card() { BLOCK } else { 1 };
        let view = emu::detect(&out).unwrap();
        assert_eq!(view.format, target);
        assert_eq!(view.sc_block(&out, block).unwrap(), &want[..], "{target:?}");
        // And back to a raw card.
        let back = export(&out, "mcr", block, "").unwrap();
        let bview = emu::detect(&back).unwrap();
        assert_eq!(
            bview.sc_block(&back, block).unwrap(),
            &want[..],
            "{target:?}"
        );
        let l = open(&back, "").unwrap();
        assert_eq!(field(save_of(&l, block), "gold"), 99_000, "{target:?}");
    }
}

#[test]
fn the_delilas_overflow_warns_and_its_fix_restores_the_bank() {
    let broken = 1234u32.wrapping_add(DELILAS_COIN_OVERFLOW);
    for (format, bytes, block) in every_format(broken) {
        let l = open(&bytes, "").unwrap();
        let s = save_of(&l, block);
        let w = &s["warnings"].as_array().unwrap();
        assert_eq!(w.len(), 1, "{format:?}");
        assert_eq!(w[0]["field"], "coins");
        assert!(w[0]["message"].as_str().unwrap().contains("Delilas"));
        let fix = w[0]["fix"].as_i64().unwrap();
        assert_eq!(fix, 1234 + 5000);

        let fixed = apply(&bytes, &[edit(block, "coins", fix)]).unwrap();
        let s2 = open(&fixed, "").unwrap();
        assert_eq!(save_of(&s2, block)["warnings"].as_array().unwrap().len(), 0);
        let d = diff(&bytes, &fixed).unwrap();
        assert_eq!(d["changes"].as_array().unwrap().len(), 1);
        assert_eq!(d["changes"][0]["field"], "coins");
        assert_eq!(d["changes"][0]["after"], 6234);
        assert_eq!(d["checksum_restamped"], serde_json::json!([block]));
        assert_eq!(d["other_bytes"], 0);
        assert_eq!(d["preview_bytes"], 0);
    }
}

#[test]
fn an_unexplained_bank_clamps_to_the_cap() {
    let c = card(0x7FFF_FFFF);
    let l = open(&c, "").unwrap();
    assert_eq!(save_of(&l, BLOCK)["warnings"][0]["fix"], 9_999_999);
}

#[test]
fn points_past_the_games_most_warn_and_the_fix_clamps_them() {
    let mut c = card(0);
    let base = BLOCK as usize * BLOCK_SIZE;
    let at = base + RETAIL_FISHING_POINTS_OFFSET;
    c[at..at + 4].copy_from_slice(&5_000_000i32.to_le_bytes());
    restamp_sc_block_checksum(&mut c[base..base + BLOCK_SIZE]);
    let l = open(&c, "").unwrap();
    let w = save_of(&l, BLOCK)["warnings"].as_array().unwrap();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0]["field"], "fishing_points");
    assert_eq!(w[0]["fix"], 999_999);
}

#[test]
fn a_level_edit_updates_the_load_screen_preview_too() {
    let c = card(0);
    let out = apply(&c, &[edit(BLOCK, "char1.level", 42)]).unwrap();
    let base = BLOCK as usize * BLOCK_SIZE;
    // Noa is the second present member: preview slot 1.
    assert_eq!(out[base + RETAIL_SUMMARY_LEVELS_OFFSET + 1], 42);
    let d = diff(&c, &out).unwrap();
    assert_eq!(d["changes"][0]["field"], "char1.level");
    assert_eq!(d["preview_bytes"], 1);
    assert_eq!(d["other_bytes"], 0);
    let sc = &out[base..base + BLOCK_SIZE];
    assert_eq!(
        card::read_retail_save_summary(sc).unwrap().members[1].level,
        42
    );
}

#[test]
fn edits_outside_the_rules_are_refused() {
    let c = card(0);
    assert!(apply(&c, &[edit(BLOCK, "coins", 10_000_000)]).is_err());
    assert!(apply(&c, &[edit(BLOCK, "fishing_points", 1_000_000)]).is_err());
    assert!(apply(&c, &[edit(BLOCK, "fishing_points", -1)]).is_err());
    assert!(apply(&c, &[edit(BLOCK, "point_card", 10_000_000)]).is_err());
    assert!(apply(&c, &[edit(BLOCK, "char0.level", 100)]).is_err());
    assert!(apply(&c, &[edit(BLOCK, "char0.level", 0)]).is_err());
    assert!(apply(&c, &[edit(BLOCK, "item.0", 100)]).is_err());
    assert!(
        apply(&c, &[edit(BLOCK, "char0.next", 5)]).is_err(),
        "read-only"
    );
    assert!(apply(&c, &[edit(BLOCK, "nonsense", 5)]).is_err());
    assert!(
        apply(&c, &[edit(5, "coins", 5)]).is_err(),
        "not a Legaia save"
    );
    assert!(apply(&c, &[edit(9, "coins", 5)]).is_err(), "no save there");
}

#[test]
fn hp_above_its_maximum_and_a_stale_checksum_warn() {
    let mut c = card(0);
    let base = BLOCK as usize * BLOCK_SIZE;
    let hp = base + record(0) + 0x106;
    c[hp..hp + 2].copy_from_slice(&400u16.to_le_bytes());
    let s = open(&c, "").unwrap();
    let w: Vec<&Value> = save_of(&s, BLOCK)["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .collect();
    assert!(w.iter().any(|w| w["field"] == "checksum"));
    let hpw = w.iter().find(|w| w["field"] == "char0.hp").unwrap();
    assert_eq!(hpw["fix"], 300);

    let fixed = apply(
        &c,
        &[edit(BLOCK, "char0.hp", 300), edit(BLOCK, "checksum", 0)],
    )
    .unwrap();
    assert!(sc_block_checksum_valid(&fixed[base..base + BLOCK_SIZE]));
    assert!(
        save_of(&open(&fixed, "").unwrap(), BLOCK)["warnings"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_signed_card_is_edited_into_another_format_only() {
    let raw = card(50u32.wrapping_add(DELILAS_COIN_OVERFLOW));
    let mut vmp = vec![0u8; VMP_HEADER_SIZE];
    vmp[..4].copy_from_slice(VMP_MAGIC);
    vmp.extend_from_slice(&raw);
    let l = open(&vmp, "").unwrap();
    assert_eq!(l["signed"], true);
    assert!(
        l["targets"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["label"] != "vmp")
    );
    let fixed = apply(&vmp, &[edit(BLOCK, "coins", 5050)]).unwrap();
    assert!(export(&fixed, "vmp", BLOCK, "").is_err());
    let out = export(&fixed, "mcr", BLOCK, "").unwrap();
    assert_eq!(
        field(save_of(&open(&out, "").unwrap(), BLOCK), "coins"),
        5050
    );
    // The card under the header is the raw card plus exactly the coin edit.
    let want = apply(&raw, &[edit(BLOCK, "coins", 5050)]).unwrap();
    assert_eq!(out, want);
}

#[test]
fn numbers_print_grouped() {
    assert_eq!(crate::editor::grouped(0), "0");
    assert_eq!(crate::editor::grouped(999), "999");
    assert_eq!(crate::editor::grouped(9_999_999), "9,999,999");
    assert_eq!(crate::editor::grouped(-2_145_582_914), "-2,145,582,914");
}

#[test]
fn the_edit_list_parses_from_the_page_json() {
    let e = crate::editor::parse_edits(r#"[{"block":2,"field":"coins","value":5}]"#).unwrap();
    assert_eq!(e, vec![edit(2, "coins", 5)]);
    assert!(crate::editor::parse_edits("{}").is_err());
}

/// An inventory row carries its item id, in the listing and in the diff, so
/// the page can name it from the player's disc; other rows carry none.
#[test]
fn item_rows_carry_their_item_id() {
    let c = card(777);
    let l = open(&c, "").unwrap();
    let s = save_of(&l, BLOCK);
    let row = |id: &str| {
        s["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(row("item.0")["item"], 0x77);
    assert_eq!(row("item.1")["item"], 0x78);
    assert_eq!(row("item.0")["label"], "Slot 0: item 0x77");
    assert!(row("gold")["item"].is_null());
    let after = apply(&c, &[edit(BLOCK, "item.1", 9)]).unwrap();
    let d = diff(&c, &after).unwrap();
    let ch = &d["changes"][0];
    assert_eq!(ch["field"], "item.1");
    assert_eq!(ch["item"], 0x78);
}

/// [`card`] with its save filed as another release's and Vahn named with two
/// of the accents a European disc types.
fn european_card(name: &str) -> Vec<u8> {
    let mut c = formatted_card_image();
    let view = emu::detect(&c).unwrap();
    view.claim_block(&mut c, BLOCK, name).unwrap();
    let mut sc = legaia_block(777);
    let at = record(0) + legaia_save::character::NAME_OFFSET;
    sc[at..at + 4].copy_from_slice(&[b'R', 0x82, 0x81, 0]);
    restamp_sc_block_checksum(&mut sc);
    let b = BLOCK as usize * BLOCK_SIZE;
    c[b..b + BLOCK_SIZE].copy_from_slice(&sc);
    c
}

/// Every European release's save opens under its own name, its accents and its
/// 50 Hz clock, takes an edit, and leaves in every format under that name.
#[test]
fn the_four_european_releases_open_and_keep_their_names() {
    let ticks = |c: &[u8]| {
        let sc = emu::detect(c).unwrap().sc_block(c, BLOCK).unwrap().to_vec();
        card::read_retail_play_counter(&sc).unwrap()
    };
    for (n, label) in [(4, "France"), (5, "Germany"), (6, "Italy"), (7, "Spain")] {
        let name = format!("BESCES-0194{n}PRO-03");
        let c = european_card(&name);
        let l = open(&c, "").unwrap();
        let s = save_of(&l, BLOCK);
        assert_eq!(s["legaia"], true, "{label}");
        assert_eq!(s["release"], label);
        assert_eq!(s["exe"], format!("SCES_019.4{n}"));
        assert_eq!(s["party"], serde_json::json!(["R\u{e9}\u{fc}", "Noa"]));
        let secs = ticks(&c) / 50;
        let want = format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60);
        assert_eq!(s["play_time"], want, "{label}");

        let edited = apply(&c, &[edit(BLOCK, "coins", 42)]).unwrap();
        assert_eq!(diff(&c, &edited).unwrap()["other_bytes"], 0);
        for target in Format::ALL.into_iter().filter(|f| !f.is_signed()) {
            let out = export(&edited, target.label(), BLOCK, "").unwrap();
            let block = if target.is_card() { BLOCK } else { 1 };
            // A raw save has no room for its name; the page hands it back.
            let back = export(&out, "mcr", block, &name).unwrap();
            for (bytes, raw_name) in [(&out, &name[..]), (&back, "")] {
                let l = open(bytes, raw_name).unwrap();
                let s = save_of(&l, block);
                assert_eq!(s["release"], label, "{target:?}");
                assert_eq!(s["play_time"], want, "{target:?}");
                assert_eq!(field(s, "coins"), 42, "{target:?}");
            }
            let saves = emu::detect(&back).unwrap().saves(&back).unwrap();
            assert_eq!(saves[0].product_code, name, "{target:?}");
        }
    }
}

/// A raw save nobody named stays a USA one, and says that it has no name.
#[test]
fn a_raw_save_says_it_has_no_name() {
    let raw = export(&card(5), "raw", BLOCK, "").unwrap();
    let l = open(&raw, "").unwrap();
    assert_eq!(l["nameless"], true);
    assert_eq!(l["releases"].as_array().unwrap().len(), 5);
    assert_eq!(save_of(&l, 1)["legaia"], true);
    assert!(save_of(&l, 1)["release"].is_null());
    assert_eq!(open(&card(5), "").unwrap()["nameless"], false);
}

/// The Japanese save is the game's and is not edited; another game's is neither.
#[test]
fn a_release_nobody_read_is_told_from_another_game() {
    let l = open(&european_card("BISCPS-10059PRO-00"), "").unwrap();
    let s = save_of(&l, BLOCK);
    assert_eq!(s["legaia"], false);
    assert_eq!(s["other_release"], true);
    assert_eq!(
        save_of(&open(&card(5), "").unwrap(), 5)["other_release"],
        false
    );
    // The same save in a file of its own, which says so in its name only.
    let raw = export(&card(5), "raw", 5, "").unwrap();
    let l = open(&raw, "BISCPS-10059PRO-00").unwrap();
    assert_eq!(l["saves"][0]["other_release"], true);
    assert_eq!(l["saves"][0]["legaia"], false);
    assert_eq!(open(&raw, "").unwrap()["saves"][0]["legaia"], true);
}

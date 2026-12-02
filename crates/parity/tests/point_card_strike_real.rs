//! Disc oracle: the **Point Card strike** survives the patcher.
//!
//! Retail reaches the strike by item id, not by effect descriptor: battle
//! action state `0x3E` tests `actor[+0x1DF] == 0xFE` (`0x801E4080`, PROT 0898)
//! and forces the applier selector `actor[+0x1E8] = 0x0E` (`0x801E40C0`), and
//! `FUN_800402F4`'s jump table `0x80014FA0` entry 14 is the discharge arm
//! `0x8004209C..0x800421A0`, which spends `min(bank, 9999)` of the bank at
//! `0x800845B4` as HP damage (`docs/formats/item-effect-table.md`). No
//! descriptor names class 14, so a sweep keyed on descriptors calls the arm
//! dead; a cave placed there turns every Point Card use into whatever the
//! cave runs.
//!
//! Each case patches a scratch image in memory, then (a) holds every byte the
//! strike depends on - the arm, its jump-table word, the card's item record
//! and descriptor, the state-`0x3E` window of the battle overlay and the
//! damage popup push `FUN_801F44A0` the arm calls - to the
//! retail bytes, and (b) runs the patched executable's applier with selector
//! `0x0E` in `psx-retail-exec` and asserts the bank is spent as damage on the
//! target and no item chime is queued. Requires `LEGAIA_DISC_BIN`; skips (and
//! passes) without it.

use legaia_disc_patch::disc::DiscPatcher;
use legaia_game_tables::item_names::file_offset_for_va;
use psx_iso::iso9660::read_file_in_image;
use psx_retail_exec::{A0, Cpu, GP, Stop};
use std::cell::RefCell;
use std::rc::Rc;

const APPLIER: u32 = 0x8004_02F4;
const APPLY_JT: u32 = 0x8001_4FA0;
const STRIKE_ARM: u32 = 0x8004_209C;
const STRIKE_END: u32 = 0x8004_21A0;
const ITEM_TABLE: u32 = 0x8007_4368;
const DESC_TABLE: u32 = 0x8007_52C0;
const POINT_CARD: u32 = 0xFE;
const BANK: u32 = 0x8008_45B4;
const POPUP: u32 = 0x801F_44A0;
const POPUP_END: u32 = 0x801F_452C;
const SFX_CUE: u32 = 0x8004_FCC8;
const CUE_GROUP: u32 = 0x801E_22C8;
const MODE: u32 = 0x8007_B83C;
const CTX_PTR: u32 = 0x8007_BD24;
const ACTORS: u32 = 0x801C_9370;
const SEATS: u32 = 0x8007_BD10;
const CTX: u32 = 0x8012_0000;
const ACTOR: u32 = 0x8013_0000;
const STRIDE: u32 = 0x400;
const BATTLE_OVERLAY: usize = 898;
const OVERLAY_BASE: u32 = 0x801C_E818;
/// State `0x3E`'s id test through its selector store and the state-`0x3F`
/// applier call that follows.
const STATE_3E_WINDOW: (u32, u32) = (0x801E_4060, 0x801E_4140);

fn load_disc() -> Option<Vec<u8>> {
    let p = std::path::PathBuf::from(std::env::var_os("LEGAIA_DISC_BIN")?);
    p.is_file().then(|| std::fs::read(&p).ok()).flatten()
}

fn scus_of(image: &[u8]) -> Vec<u8> {
    read_file_in_image(image, "SCUS_942.54").expect("SCUS in image")
}

fn scus_range(scus: &[u8], lo: u32, hi: u32) -> Vec<u8> {
    let off = file_offset_for_va(scus, lo).expect("SCUS VA");
    scus[off..off + (hi - lo) as usize].to_vec()
}

/// Every byte the strike reads on its way from the item window to the HP
/// write, keyed by what it is.
fn strike_bytes(image: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
    let scus = scus_of(image);
    let record = scus_range(
        &scus,
        ITEM_TABLE + POINT_CARD * 12,
        ITEM_TABLE + POINT_CARD * 12 + 12,
    );
    let sub = u32::from(record[1]);
    let overlay = DiscPatcher::open(image.to_vec())
        .expect("open image")
        .read_entry(BATTLE_OVERLAY)
        .expect("battle overlay");
    let (lo, hi) = STATE_3E_WINDOW;
    vec![
        ("discharge arm", scus_range(&scus, STRIKE_ARM, STRIKE_END)),
        (
            "jump-table entry 14",
            scus_range(&scus, APPLY_JT + 14 * 4, APPLY_JT + 15 * 4),
        ),
        ("item 0xFE record", record),
        (
            "item 0xFE descriptor",
            scus_range(&scus, DESC_TABLE + sub * 4, DESC_TABLE + sub * 4 + 4),
        ),
        (
            "state 0x3E window",
            overlay[(lo - OVERLAY_BASE) as usize..(hi - OVERLAY_BASE) as usize].to_vec(),
        ),
        (
            "damage popup push",
            overlay[(POPUP - OVERLAY_BASE) as usize..(POPUP_END - OVERLAY_BASE) as usize].to_vec(),
        ),
    ]
}

/// Run the image's applier with selector `0x0E` against monster seat 3 and
/// return `(bank after, target HP after, popup amount, sfx cues)`.
fn strike(image: &[u8], bank: u32, hp: u16) -> (u32, u16, Option<u32>, Vec<u32>) {
    let mut cpu = Cpu::new();
    cpu.load_psx_exe(&scus_of(image));
    cpu.regs.r[GP] = 0x8007_B318;
    let popped = Rc::new(RefCell::new(None));
    let pop = popped.clone();
    cpu.hook(POPUP, move |r, _| *pop.borrow_mut() = Some(r.r[A0]));
    let sfx = Rc::new(RefCell::new(Vec::new()));
    let log = sfx.clone();
    cpu.hook(SFX_CUE, move |r, _| log.borrow_mut().push(r.r[A0]));
    cpu.stub(CUE_GROUP, 0);
    cpu.mem.wr32(CTX_PTR, CTX);
    for b in 0..0x900 {
        cpu.mem.wr8(CTX + b, 0);
    }
    cpu.mem.wr8(CTX, 3);
    cpu.mem.wr16(MODE, 0x15);
    for s in 0..8u8 {
        let a = ACTOR + u32::from(s) * STRIDE;
        cpu.mem.wr32(ACTORS + u32::from(s) * 4, a);
        for b in 0..STRIDE {
            cpu.mem.wr8(a + b, 0);
        }
        cpu.mem
            .wr8(SEATS + u32::from(s), if s < 3 { s + 1 } else { 4 });
        cpu.mem.wr16(a + 0x14C, if s == 3 { hp } else { 500 });
        cpu.mem.wr16(a + 0x14E, if s == 3 { hp } else { 500 });
    }
    cpu.mem.wr32(BANK, bank);
    let stop = cpu.call(APPLIER, &[0x0E, 0, 3, 0]);
    assert_eq!(stop, Stop::Returned, "the applier returns");
    let target = ACTOR + 3 * STRIDE;
    let out = (cpu.mem.rd32(BANK), cpu.mem.rd16(target + 0x14C));
    let popped = *popped.borrow();
    let sfx = sfx.borrow().clone();
    (out.0, out.1, popped, sfx)
}

fn assert_strike_intact(retail: &[u8], patched: &[u8], what: &str) {
    // One spend, and the 9999 clamp.
    assert_eq!(
        strike(patched, 1200, 5000),
        (0, 3800, Some(1200), vec![]),
        "{what}: 1200 points"
    );
    assert_eq!(
        strike(patched, 12_345, 20_000),
        (2346, 10_001, Some(9999), vec![]),
        "{what}: the 9999 clamp"
    );
    for ((name, want), (_, got)) in strike_bytes(retail).into_iter().zip(strike_bytes(patched)) {
        assert!(want == got, "{what}: the Point Card's {name} moved");
    }
}

#[test]
fn retail_point_card_strike_baseline() {
    let Some(disc) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    // Non-vacuous: the oracle reads damage off the unpatched image.
    assert_strike_intact(&disc, &disc, "retail");
}

#[test]
fn custom_items_leave_the_point_card_strike_alone() {
    let Some(disc) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let mut patcher = DiscPatcher::open(disc.clone()).expect("open disc");
    assert!(legaia_patcher::apply::inject_custom_items(&mut patcher).expect("custom items"));
    assert_strike_intact(&disc, patcher.image(), "--custom-items");
}

/// The code-hook and battle-tuning features over one image, the custom items
/// and the Delilas Challenge among them: every SCUS cave and PROT 0898 hook a
/// run can stack. The web patcher's byte pin runs the same check over each of
/// its option sets (`byte_pin.rs`), which covers the seeded randomizers.
#[test]
fn every_battle_side_feature_leaves_the_point_card_strike_alone() {
    let Some(disc) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    use legaia_patcher::apply;
    let mut p = DiscPatcher::open(disc.clone()).expect("open disc");
    apply::inject_custom_items(&mut p).expect("custom items");
    apply::inject_equipment_bonus_drop(&mut p, 10).expect("bonus drop");
    apply::inject_flee_exp(&mut p, 25).expect("flee exp");
    apply::inject_enemy_ally(&mut p, 20).expect("enemy ally");
    apply::apply_delilas_challenge(&mut p, true).expect("delilas challenge");
    apply::apply_jewel_fix(&mut p).expect("jewel fix");
    apply::apply_approach_fix(&mut p).expect("approach fix");
    apply::apply_conkram_freeze_fix(&mut p).expect("conkram fix");
    apply::apply_spirit_ap(&mut p, 50).expect("spirit ap");
    apply::apply_damage_ap(&mut p, 150).expect("damage ap");
    apply::inject_enemy_hp_bar(&mut p).expect("enemy hp bar");
    apply::set_seru_catch_rate(&mut p, 50).expect("seru catch rate");
    apply::apply_item_price_edits(&mut p).expect("item prices");
    apply::randomize_weapon_specialty(&mut p, 7).expect("weapon specialty");
    assert_strike_intact(&disc, p.image(), "battle-side features");

    // Shiny Seru, the arts pack, the Super Art list and the challenge share
    // arenas, so each of the first three rides its own image.
    type Feature = fn(&mut DiscPatcher);
    let solo: [(&str, Feature); 3] = [
        ("shiny Seru", |p| {
            apply::inject_shiny_seru(p, 20).expect("shiny seru");
        }),
        ("super arts pack", |p| {
            apply::inject_super_arts_pack(p).expect("super arts pack");
        }),
        ("super art list", |p| {
            apply::inject_super_art_list(p).expect("super art list");
        }),
    ];
    for (what, feature) in solo {
        let mut p = DiscPatcher::open(disc.clone()).expect("open disc");
        apply::inject_custom_item_set(&mut p).expect("custom item set");
        feature(&mut p);
        assert_strike_intact(&disc, p.image(), what);
    }
}

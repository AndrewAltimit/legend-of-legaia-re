//! Disc oracle: the **Delilas Challenge settle** pays its coins and its
//! reward exactly once, and only for a won contest.
//!
//! The arena settle `FUN_801D0F60` (PROT 0977) restores the SC block from the
//! contest-start snapshot (`*(0x8007B85C) + 0x4C400`, `FUN_8001A8B0`),
//! settles the running tally `_DAT_80084440` - keep it and add the final
//! score cell when the cleared latch `DAT_801D1ADC` is up, halve it when it
//! is down, zero it when the ran-away marker `DAT_801D1A74` is up - and
//! tail-calls the minigame exit `FUN_80026018`, which banks the tally into
//! the casino coins `0x800845A4` (saturating at 9,999,999). The Delilas
//! Challenge hooks two points of it: the payout-table load (`0x801D1118`,
//! 5000 for course 3) and the reward grant (`0x801D1148`, the items).
//!
//! Each case patches a scratch image in memory, loads its `SCUS_942.54` and
//! arena overlay into `psx-retail-exec`, stages the arena globals the round
//! routing leaves behind, and runs the patched settle to its return. Only
//! the sound / text / scene-handoff leaves are stubbed; the flag helpers, the
//! give-item routine, both injected routines and the coin bank run as they
//! are on the disc. Requires `LEGAIA_DISC_BIN`; skips (and passes) without
//! it.

use legaia_disc_patch::disc::DiscPatcher;
use legaia_patcher::apply;
use psx_iso::iso9660::read_file_in_image;
use psx_retail_exec::{A0, Cpu, Stop};
use std::cell::RefCell;
use std::rc::Rc;

const ARENA_OVERLAY: usize = 977;
const ARENA_BASE: u32 = 0x801C_E818;
const SETTLE: u32 = 0x801D_0F60;
const INTERMISSION_SCORE: u32 = 0x801D_1184;
const SCORE: u32 = 0x801D_1AAC;
const COURSE: u32 = 0x801D_1A90;
const ROUND: u32 = 0x801D_1A94;
const RAN_AWAY: u32 = 0x801D_1A74;
const WIN_LATCH: u32 = 0x801D_1ADC;
const SC_BLOCK: u32 = 0x8008_4140;
const TALLY: u32 = 0x8008_4440;
const BANK: u32 = 0x8008_45A4;
const GIVE_ITEM: u32 = 0x8004_21D4;
const SNAPSHOT_PTR: u32 = 0x8007_B85C;
const SNAPSHOT: u32 = 0x8015_0000;
const COIN_CAP: u32 = 9_999_999;
const HONEY: u8 = 0x65;
const CUSTOM: [u8; 3] = [0xB9, 0x12, 0x1A];

fn load_disc() -> Option<Vec<u8>> {
    let p = std::path::PathBuf::from(std::env::var_os("LEGAIA_DISC_BIN")?);
    p.is_file().then(|| std::fs::read(&p).ok()).flatten()
}

/// How the routing left the contest.
#[derive(Clone, Copy, Debug)]
enum End {
    Won,
    Lost,
    Ran,
}

#[derive(Debug, PartialEq, Eq)]
struct Settled {
    tally: u32,
    bank: u32,
    /// Every `FUN_800421D4(id, count)` give, in call order.
    gives: Vec<(u8, u32)>,
}

/// Run `image`'s settle for `course` / `round` ended as `end`, from a tally
/// of `tally` and a coin bank of `bank`.
fn settle(image: &[u8], course: u32, round: u32, end: End, tally: u32, bank: u32) -> Settled {
    let scus = read_file_in_image(image, "SCUS_942.54").expect("SCUS in image");
    let arena = DiscPatcher::open(image.to_vec())
        .expect("open image")
        .read_entry(ARENA_OVERLAY)
        .expect("arena overlay");
    let mut cpu = Cpu::new();
    cpu.load_psx_exe(&scus);
    cpu.mem.load(ARENA_BASE, &arena);
    // The settle's sound, debug-print and scene-handoff leaves.
    for leaf in [
        0x8006_BCB4,
        0x8005_67A8,
        0x8004_2558,
        0x8002_66E0,
        0x8002_6520,
    ] {
        cpu.stub(leaf, 0);
    }
    cpu.mem.wr32(COURSE, course);
    cpu.mem.wr32(ROUND, round);
    cpu.mem.wr32(WIN_LATCH, u32::from(matches!(end, End::Won)));
    cpu.mem.wr32(RAN_AWAY, u32::from(matches!(end, End::Ran)));
    cpu.mem.wr32(TALLY, tally);
    cpu.mem.wr32(BANK, bank);
    // The give is observed, not run: its bag walk reads a slot window the
    // field menu keeps in `gp` data, which a bare executable leaves empty.
    let gives = Rc::new(RefCell::new(Vec::new()));
    let log = gives.clone();
    cpu.hook(GIVE_ITEM, move |r, _| {
        log.borrow_mut().push((r.r[A0] as u8, r.r[A0 + 1]))
    });
    // The contest-start snapshot the settle restores the SC block from.
    cpu.mem.wr32(SNAPSHOT_PTR, SNAPSHOT - 0x4_C400);
    let block = cpu.mem.read(SC_BLOCK, 0x2000);
    cpu.mem.load(SNAPSHOT, &block);
    assert_eq!(cpu.call(SETTLE, &[]), Stop::Returned, "the settle returns");
    let gives = gives.borrow().clone();
    Settled {
        tally: cpu.mem.rd32(TALLY),
        bank: cpu.mem.rd32(BANK),
        gives,
    }
}

/// The score `image`'s intermission (`FUN_801D1184`) stages in
/// `DAT_801D1AAC` after leg `round` of `course` - the value the tally screen
/// then pays into the running tally.
fn intermission_score(image: &[u8], course: u32, round: u32) -> u32 {
    let scus = read_file_in_image(image, "SCUS_942.54").expect("SCUS in image");
    let arena = DiscPatcher::open(image.to_vec())
        .expect("open image")
        .read_entry(ARENA_OVERLAY)
        .expect("arena overlay");
    let mut cpu = Cpu::new();
    cpu.load_psx_exe(&scus);
    cpu.mem.load(ARENA_BASE, &arena);
    cpu.mem.wr32(COURSE, course);
    cpu.mem.wr32(ROUND, round);
    cpu.mem.wr32(SCORE, 0xDEAD_BEEF);
    assert_eq!(
        cpu.call(INTERMISSION_SCORE, &[]),
        Stop::Returned,
        "the intermission scorer returns"
    );
    cpu.mem.rd32(SCORE)
}

/// The Delilas course's settles on `image`, whose reward is `rewards`.
fn assert_delilas_settles(image: &[u8], rewards: &[u8], what: &str) {
    let gives: Vec<(u8, u32)> = rewards.iter().map(|&id| (id, 1)).collect();
    // The one intermission (after the Che-and-Lu leg) scores nothing: the
    // course pays its 5000 once, at the settle.
    assert_eq!(intermission_score(image, 3, 1), 0, "{what}: intermission");
    // A full clear: the tally keeps what it held and gains 5000, all of it
    // banked; one of each reward.
    for (tally, bank) in [(0, 0), (0, 1234), (777, 40_000)] {
        assert_eq!(
            settle(image, 3, 2, End::Won, tally, bank),
            Settled {
                tally: tally + 5000,
                bank: bank + tally + 5000,
                gives: gives.clone(),
            },
            "{what}: won, tally {tally}, bank {bank}"
        );
    }
    // The bank's own 9,999,999 ceiling.
    assert_eq!(
        settle(image, 3, 2, End::Won, 0, COIN_CAP - 100).bank,
        COIN_CAP,
        "{what}: the coin cap"
    );
    // A lost contest halves the tally, a run zeroes it; neither touches the
    // bank beyond banking what is left, and neither hands out the reward.
    assert_eq!(
        settle(image, 3, 1, End::Lost, 300, 1234),
        Settled {
            tally: 150,
            bank: 1384,
            gives: vec![],
        },
        "{what}: lost"
    );
    assert_eq!(
        settle(image, 3, 1, End::Ran, 300, 1234),
        Settled {
            tally: 0,
            bank: 1234,
            gives: vec![],
        },
        "{what}: ran"
    );
}

/// The retail courses score and settle on `image` exactly as on the retail
/// disc.
fn assert_retail_courses(retail: &[u8], image: &[u8], what: &str) {
    for (course, legs) in [(0, 8), (1, 8), (2, 13)] {
        for round in 1..legs {
            assert_eq!(
                intermission_score(image, course, round),
                intermission_score(retail, course, round),
                "{what}: course {course} intermission {round}"
            );
        }
    }
    for (course, round) in [(0, 8), (1, 8), (2, 12)] {
        for end in [End::Won, End::Lost, End::Ran] {
            assert_eq!(
                settle(image, course, round, end, 300, 1234),
                settle(retail, course, round, end, 300, 1234),
                "{what}: course {course} {end:?}"
            );
        }
    }
}

#[test]
fn retail_settle_baseline() {
    let Some(disc) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    // Non-vacuous: Beginner's last cell (round 8) is paid and banked on a
    // win, the tally halves on a loss and zeroes on a run.
    let won = settle(&disc, 0, 8, End::Won, 300, 1234);
    assert!(won.tally > 300, "the score cell is paid");
    assert_eq!(won.bank, 1234 + won.tally, "the tally is banked");
    assert_eq!(settle(&disc, 0, 4, End::Lost, 300, 1234).tally, 150);
    // Beginner's intermissions read its score row: positive coin counts.
    for round in 1..8 {
        let score = intermission_score(&disc, 0, round);
        assert!(
            score > 0 && score < 1000,
            "Beginner leg {round} scores {score}"
        );
    }
    assert_eq!(settle(&disc, 0, 4, End::Ran, 300, 1234).tally, 0);
    // Retail has no course 3: its cell index reads past the score table
    // into the round roster, so the stock settle would pay a monster id.
    assert_ne!(settle(&disc, 3, 2, End::Won, 0, 0).tally, 5000);
}

#[test]
fn delilas_challenge_settle_pays_once_and_only_on_a_win() {
    let Some(disc) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    for (custom_items, rewards, what) in [
        (false, &[HONEY][..], "honey reward"),
        (true, &CUSTOM[..], "custom-item reward"),
    ] {
        let mut p = DiscPatcher::open(disc.clone()).expect("open disc");
        apply::apply_delilas_challenge(&mut p, custom_items).expect("delilas challenge");
        assert_delilas_settles(p.image(), rewards, what);
        assert_retail_courses(&disc, p.image(), what);
    }
}

/// The challenge under every other feature that claims a SCUS cave or a
/// battle-overlay hook in the web patcher's Balanced preset.
#[test]
fn delilas_challenge_settle_survives_the_other_cave_features() {
    let Some(disc) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let mut p = DiscPatcher::open(disc.clone()).expect("open disc");
    apply::inject_equipment_bonus_drop(&mut p, 10).expect("bonus drop");
    apply::inject_flee_exp(&mut p, 25).expect("flee exp");
    apply::inject_enemy_ally(&mut p, 20).expect("enemy ally");
    apply::enable_seru_trades(&mut p, 7, 3).expect("seru trade");
    apply::apply_delilas_challenge(&mut p, true).expect("delilas challenge");
    apply::apply_jewel_fix(&mut p).expect("jewel fix");
    apply::apply_approach_fix(&mut p).expect("approach fix");
    apply::apply_conkram_freeze_fix(&mut p).expect("conkram fix");
    apply::inject_enemy_hp_bar(&mut p).expect("enemy hp bar");
    assert_delilas_settles(p.image(), &CUSTOM, "Balanced stack");
    assert_retail_courses(&disc, p.image(), "Balanced stack");
}

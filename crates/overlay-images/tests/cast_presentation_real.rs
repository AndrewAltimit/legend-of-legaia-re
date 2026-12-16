//! Disc-gated: the slot-B band's presentation calls
//! (`legaia_overlay_images::cast_presentation`), decoded off every module and
//! checked against the fades and the CLUT copy three modules carry as hand
//! ports (PROT 0903, 0905, 0966).
//!
//! `LEGAIA_CAST_PRES_DUMP=1` prints every module's switch and sites.
//!
//! Skips (and passes) without `LEGAIA_DISC_BIN` / `extracted/`.

use legaia_overlay_images::cast_presentation::{self, PresentationCall, SiteTiming};
use legaia_overlay_images::slot_b_module::{SLOT_B_LINK_BASE, content_end};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn extracted_dir() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_DISC_BIN")?;
    for base in ["extracted", "../../extracted"] {
        let p = PathBuf::from(base);
        if p.join("PROT.DAT").is_file() {
            return Some(p);
        }
    }
    None
}

fn read_entry(archive: &mut legaia_prot::archive::Archive, idx: u32) -> Vec<u8> {
    let entry = archive.entries[idx as usize].clone();
    let mut bytes = Vec::new();
    archive.read_entry(&entry, &mut bytes).expect("read entry");
    bytes
}

fn dump(p: &cast_presentation::CastPresentation) -> String {
    let mut s = String::new();
    for d in &p.dispatches {
        s += &format!(
            "  body {:08X} load {:08X} arms {:X?} holding {:?}\n",
            d.body, d.load, d.arms, d.holding
        );
    }
    for x in &p.sites {
        s += &format!(
            "  {:08X} body {:08X} arm {:>3} {:?} {:?}{}\n",
            x.va,
            x.body,
            x.arm,
            x.timing,
            x.call,
            x.guard.map_or(String::new(), |g| format!(" guard {g:?}"))
                + if x.conditional { " COND" } else { "" }
        );
    }
    for x in &p.unplaced {
        s += &format!("  {:08X} UNPLACED {:?}\n", x.va, x.call);
    }
    s
}

/// A resolved fade as `(kind, duration, start, end, delay, hold)`.
type Fade = (i16, i16, [i16; 3], [i16; 3], i16, i16);

fn fades_of(p: &cast_presentation::CastPresentation, arm: u8) -> Vec<Fade> {
    p.arm_sites(None, arm)
        .filter_map(|s| match s.call {
            PresentationCall::Fade(f) => f.resolved(),
            _ => None,
        })
        .map(|r| (r.kind, r.duration, r.start_rgb, r.end_rgb, r.delay, r.hold))
        .collect()
}

#[test]
fn decode_every_module() {
    let Some(dir) = extracted_dir() else {
        eprintln!("[skip] cast presentation: no LEGAIA_DISC_BIN / extracted/");
        return;
    };
    let mut archive =
        legaia_prot::archive::Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let verbose = std::env::var_os("LEGAIA_CAST_PRES_DUMP").is_some();
    let (mut placed, mut resolved, mut all_sites) = (0, 0, 0);
    let mut by_entry = BTreeMap::new();
    for idx in 903..=966u32 {
        let bytes = read_entry(&mut archive, idx);
        let own = content_end(&bytes, SLOT_B_LINK_BASE);
        let p = cast_presentation::decode(&bytes, own);
        // Every module but the null stub opens on a phase switch.
        assert_eq!(
            p.dispatches.is_empty(),
            idx == 926,
            "PROT {idx} phase switch"
        );
        let mut seen = BTreeSet::new();
        for s in &p.sites {
            if let PresentationCall::Fade(f) = s.call
                && seen.insert(s.va)
            {
                placed += 1;
                resolved += usize::from(f.resolved().is_some());
            }
        }
        all_sites += seen.len()
            + p.unplaced
                .iter()
                .filter(|u| matches!(u.call, PresentationCall::Fade(_)))
                .count();
        if verbose {
            eprintln!("PROT {idx} own {own:#X}\n{}", dump(&p));
        }
        by_entry.insert(idx, p);
    }
    // Every `jal 0x80024E80` in the band's own code is found, placed or not.
    assert_eq!(all_sites, 258, "fade call sites across the band");
    assert!(placed >= 240, "{placed} fade sites placed on a phase arm");
    assert!(
        resolved + 2 >= placed,
        "{resolved} of {placed} templates resolve"
    );

    // PROT 0905's arm 2 rise and arm 4 pair - the fades Vera's director
    // carries by hand (`cast_module_camera::seru::VERA_RISE_FADE` /
    // `VERA_CUT_FADES`).
    // PROT 0923's arm 11 walks its handle array in two counted loops
    // (`0x801F7C5C..0x801F7CB0`): twelve slots from `0x801FA478`, eight from
    // `0x801FA4B4`, among them the blue and yellow held fades arm 10 parked
    // at `0x801FA4C8` / `0x801FA4CC`. Its arm 4 parks a seated part.
    // PROT 0929's switch tests `0x10` and falls onto the `beq` that takes
    // `0x11` to `0x801F8488`; arm 17's code opens with the kill of the held
    // white arm 15 parked at `ctx[+0x102C]` (`0x801F84C8..0x801F84E4`), read
    // through the context register arm 16's loop reuses.
    let mule = &by_entry[&929];
    assert_eq!(
        mule.dispatches
            .first()
            .and_then(|d| d.exact_arms.get(&0x11)),
        Some(&0x801F_8488)
    );
    assert!(mule.arm_sites(None, 17).any(|s| matches!(
        s.call,
        PresentationCall::ActorKill {
            slot: cast_presentation::HandleSlot::Ctx(0x102C)
        }
    )));
    let gilium = &by_entry[&923];
    let kills: BTreeSet<u32> = gilium
        .arm_sites(None, 11)
        .filter_map(|s| match s.call {
            PresentationCall::ActorKill {
                slot: cast_presentation::HandleSlot::Abs(a),
            } => Some(a),
            _ => None,
        })
        .collect();
    assert_eq!(kills.len(), 20, "arm 11 kills {kills:X?}");
    assert!(kills.contains(&0x801F_A4C8) && kills.contains(&0x801F_A4CC));
    assert!(
        !kills.contains(&0x801F_A4A8),
        "slots 12..14 are the stager's"
    );
    assert!(gilium.arm_sites(None, 4).any(|s| matches!(
        s.call,
        PresentationCall::PartStore {
            slot: cast_presentation::HandleSlot::Abs(0x801F_A478),
            ..
        }
    )));

    // PROT 0930 (Horn) parks arm 3's held white in the part pool's last word
    // `0x801C92EC`, and arm 4's pass flushes the pool (`jal 0x80050E74` at
    // `0x801F6EE8`) - the flush is what ends the white. The arm-3 parts it
    // halts are seated through the pool wrapper; arm 9's `0x801F8F44` goes
    // straight through `FUN_80021B04` and is not among them.
    let horn = &by_entry[&930];
    assert!(horn.arm_sites(None, 3).any(|s| matches!(
        s.call,
        PresentationCall::FadeStore { slot, .. } if slot == cast_presentation::HandleSlot::Abs(0x801C_92EC)
            && slot.in_part_pool()
    )));
    assert!(
        horn.arm_sites(None, 4)
            .any(|s| s.va == 0x801F_6EE8 && s.call == PresentationCall::PoolFlush)
    );
    let pooled = &horn.pooled;
    assert!(pooled.contains(&0x801F_86BC), "arm 3's first pool part");
    assert!(!pooled.contains(&0x801F_8F44), "arm 9's direct spawn");
    assert_eq!(horn.direct, [0x801F_8F44].into());
    // Its stager's arms 2, 5 and 6 share the call at `0x801F8544`,
    // and arm 0 moves its triples into `a2` from a saved register.
    for record in [0x801F_8BEC, 0x801F_9338, 0x801F_9194, 0x801F_859C] {
        assert!(pooled.contains(&record), "a shared stager call");
    }
    // No record of the band is seated both ways, and Terra's stager arms
    // (PROT 0933, the shared call `0x801F8800`) are all pool seats.
    for (entry, p) in &by_entry {
        assert!(p.pooled.is_disjoint(&p.direct), "PROT {entry}");
    }
    assert!(by_entry[&933].pooled.contains(&0x801F_8E88));
    // Evil Seru Magic's two page scrollers (`jal 0x80021B04` at `0x801F729C`
    // and `0x801F84D0`), which arms 26 and 27's flushes leave running.
    assert_eq!(by_entry[&966].direct, [0x801F_98B4, 0x801F_A268].into());

    let vera = &by_entry[&905];
    assert_eq!(
        fades_of(vera, 2),
        vec![(1, 0x20, [0, 0, 0], [0xFF, 0xFF, 0xFF], 0, -1)]
    );
    assert_eq!(
        fades_of(vera, 4),
        vec![
            (1, 0x40, [0xFF, 0xE0, 0x80], [0, 0, 0], 0, 0),
            (1, 0x20, [0, 0x1F, 0x7F], [0, 0, 0], 0, 0),
        ]
    );
    for s in vera.arm_sites(None, 4) {
        if matches!(s.call, PresentationCall::Fade(_)) {
            assert_eq!(s.timing, SiteTiming::Pass, "arm 4 spawns on its pass");
        }
    }
    // PROT 0966's arm 2 / 4 / 26 fades, as its hand port reads them
    // (`world::battle::cast_band::evil_seru_magic_fade`); arm 26 spawns
    // three, the last the delayed white-in.
    let evil = &by_entry[&966];
    assert_eq!(
        fades_of(evil, 2),
        vec![(1, 0x10, [0xFF, 0x40, 0x40], [0, 0, 0], 0, 0)]
    );
    assert_eq!(
        fades_of(evil, 4),
        vec![(1, 0x40, [0, 0, 0], [0xFF, 0xFF, 0xFF], 0, -1)]
    );
    let arm26 = fades_of(evil, 26);
    assert_eq!(arm26.len(), 3);
    assert_eq!(arm26[2], (1, 0x40, [0, 0, 0], [0xFF, 0xFF, 0xFF], 0xC0, -1));
    // PROT 0903's arm 8 effect-CLUT copy - Gimard's director's
    // `GIMARD_BREATH_CLUT_MOVE`.
    let gimard: Vec<_> = by_entry[&903].arm_sites(None, 8).map(|s| s.call).collect();
    assert!(gimard.contains(&PresentationCall::VramMove {
        rect: [Some(0xD0), Some(0x1DC), Some(16), Some(1)],
        dst: [Some(0xE0), Some(0x1DC)],
    }));
    // The stage byte `ctx[+0x278]`, against the retail states that hold it:
    // `cort_mystic_circle_mid_cast` reads `3` (PROT 0938's `0xB7` arm 0,
    // `0x801F6BA0`), `horn_summon_mid_cast` `2` in arm 2 (PROT 0930's arm 0,
    // `0x801F6B54`; arm 7 stores `3` in a `jal` delay slot, `0x801F73CC`),
    // `zeto_big_wave_mid_cast` `2` (PROT 0946's arm 0, `0x801F6BF8`).
    let stage = |entry: u32, va: u32| {
        by_entry[&entry].sites.iter().find_map(|s| match s.call {
            PresentationCall::StageByte { value } if s.va == va => Some((s.arm, value)),
            _ => None,
        })
    };
    assert_eq!(stage(938, 0x801F_6BA0), Some((0, Some(3))));
    assert_eq!(stage(930, 0x801F_6B54), Some((0, Some(2))));
    assert_eq!(stage(930, 0x801F_73CC), Some((7, Some(3))));
    assert_eq!(stage(946, 0x801F_6BF8), Some((0, Some(2))));
    // PROT 0923's arm 3 pass stores `s0`, the `2` the dispatch tree loads
    // in a branch delay slot on the way to it (`li s0,0x2` at
    // `0x801F6A70`; `sb s0,0x278(a0)` at `0x801F6DE4`). Arms 4 and `0x11`
    // store an immediate `2`.
    assert_eq!(stage(923, 0x801F_6DE4), Some((3, Some(2))));
    // PROT 0960's arm 4 stores `s6`, the chain's `li s6,0x3` (`0x801F758C`).
    assert_eq!(stage(960, 0x801F_7A80), Some((4, Some(3))));
    assert_eq!(stage(923, 0x801F_7298), Some((4, Some(2))));
    assert_eq!(stage(923, 0x801F_83A0), Some((0x11, Some(2))));
    // A tick port that writes the byte by hand agrees with the decode:
    // Gimard's cut and tunnel (`GIMARD_CUT_CTX_278` / `GIMARD_TUNNEL_CTX_278`).
    assert_eq!(stage(903, 0x801F_6F2C), Some((4, Some(3))));
    assert_eq!(stage(903, 0x801F_7170), Some((6, Some(2))));

    // The message bar a module raises with a line of its own image: Call
    // Wave's arm 0 points the bar's content word `0x800774AC` at
    // `0x801F7EF4` ("Expect a powerful attack on the next turn!") in the
    // `jal` delay slot and raises element `0x5B` on mode `0`
    // (`0x801F6CAC..0x801F6CE0`), the bar `zeto_call_wave_mid_cast` holds
    // mid-glide. It sits on the way into arm 1 (`0x801F6CF0..0x801F6D00`
    // bump the phase); Big Wave leaves the same arm for arm 4 without it.
    let bars: Vec<(u32, u32, u8, PresentationCall)> = by_entry
        .iter()
        .flat_map(|(&e, p)| p.sites.iter().map(move |s| (e, s.va, s.arm, s.call)))
        .filter(|(_, _, _, c)| matches!(c, PresentationCall::HudElement { .. }))
        .collect();
    if verbose {
        for b in &bars {
            eprintln!(
                "HUD element site: PROT {} {:08X} arm {} {:?}",
                b.0, b.1, b.2, b.3
            );
        }
    }
    assert!(bars.contains(&(
        946,
        0x801F_6CDC,
        0,
        PresentationCall::HudElement {
            element: Some(cast_presentation::MESSAGE_BAR_ELEMENT),
            mode: Some(0),
            text: Some(0x801F_7EF4),
            exit: Some(cast_presentation::PhaseExit::Rel(1)),
        }
    )));
}

/// PROT 0918 (Kemaro)'s arm 8 ramps its colour wash down only once its
/// countdown `0x801F92E4` is at or under `scalar << 7`
/// (`0x801F75C4..0x801F75D0`): both the ramp store and the clear behind it
/// carry the guard, and no site outside a word compare does.
/// PROT 0925's arm 1 advances inside its stream poll and falls through to the
/// kill of the band's flash, so the kill runs on the pass that moved the phase.
#[test]
fn a_site_a_phase_store_falls_through_to_runs_on_the_pass() {
    let Some(dir) = extracted_dir() else {
        eprintln!("[skip] cast presentation: no LEGAIA_DISC_BIN / extracted/");
        return;
    };
    let mut archive =
        legaia_prot::archive::Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let bytes = read_entry(&mut archive, 925);
    let p = cast_presentation::decode(&bytes, content_end(&bytes, SLOT_B_LINK_BASE));
    let kill = p
        .arm_sites(None, 1)
        .find(|s| matches!(s.call, PresentationCall::ActorKill { .. }))
        .expect("arm 1 kills the band's flash");
    assert_eq!(kill.timing, SiteTiming::Every, "{}", dump(&p));
}

/// PROT 0957's Thunder Storm enters arm 4 through `bne v0,zero,0x801F7048`
/// with `lui a0,0x20` in the delay slot (`0x801F6AD4`); the arm ORs `0x2020`
/// into `a0` (`0x801F7050`) and arms the wash with it (`0x801F70A0`).
#[test]
fn thunder_storm_arms_its_arm_four_wash_off_the_switch_delay_slot() {
    let Some(dir) = extracted_dir() else {
        eprintln!("[skip] cast presentation: no LEGAIA_DISC_BIN / extracted/");
        return;
    };
    let mut archive =
        legaia_prot::archive::Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let bytes = read_entry(&mut archive, 957);
    let p = cast_presentation::decode(&bytes, content_end(&bytes, SLOT_B_LINK_BASE));
    let wash = |arm: u8| {
        p.arm_sites(Some(0x801F_6A14), arm)
            .find_map(|s| match s.call {
                PresentationCall::ArmedWash { rgb } => Some(rgb),
                _ => None,
            })
            .unwrap_or_else(|| panic!("arm {arm} arms the wash\n{}", dump(&p)))
    };
    assert_eq!(wash(4), Some(0x20_2020));
    assert_eq!(wash(5), Some(0x10_2010));
    assert_eq!(wash(6), Some(0x10_2010));
}

/// PROT 0923's switch narrows to arms `0xD` and `0x10` one test short of
/// them: each is entered through `beq s?,v0,arm` with `lui a2,0x1f80` in the
/// delay slot (`0x801F6B30`, `0x801F6B4C`), and the arm ORs in `0x314` to read
/// the frame step `0x1F800393` its starfield scroll takes off the wash's
/// `ctx[+0x285]` / `+0x286` each pass (`0x801F7E34..0x801F7E60`).
#[test]
fn gilium_scrolls_its_starfield_off_the_switch_delay_slot() {
    use cast_presentation::WashStore;
    let Some(dir) = extracted_dir() else {
        eprintln!("[skip] cast presentation: no LEGAIA_DISC_BIN / extracted/");
        return;
    };
    let mut archive =
        legaia_prot::archive::Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let bytes = read_entry(&mut archive, 923);
    let p = cast_presentation::decode(&bytes, content_end(&bytes, SLOT_B_LINK_BASE));
    let scroll = |arm: u8, field: u16| {
        p.arm_sites(None, arm)
            .find_map(|s| match s.call {
                PresentationCall::WashField {
                    field: f, store, ..
                } if f == field => Some(store),
                _ => None,
            })
            .unwrap_or_else(|| panic!("arm {arm:#X} stores {field:#X}\n{}", dump(&p)))
    };
    assert_eq!(scroll(0xD, 0x286), Some(WashStore::Add(-2)));
    assert_eq!(scroll(0xD, 0x285), Some(WashStore::Add(-1)));
    for arm in 0xE..=0x11 {
        assert_eq!(scroll(arm, 0x286), Some(WashStore::Add(-1)), "arm {arm:#X}");
        assert_eq!(scroll(arm, 0x285), Some(WashStore::Add(-1)), "arm {arm:#X}");
    }
}

/// A switch leaves constants in registers its arms read: PROT 0965's arm 7
/// takes the frame step through `a1`, whose halves two delay slots of the
/// chain load (`0x801F6AD8`, `0x801F6AE0`), and PROT 0928's arm 3 stores the
/// chain's own `2` (`li t0,0x2` at `0x801F6A9C`) as the wash amplitude. The
/// stores left undecoded are the sample bases three modules compute from
/// their own words each pass, which their ports carry
/// (`cast_module_camera`'s `barra`, `palma` and `mule` backdrops).
#[test]
fn every_literal_wash_store_decodes() {
    use cast_presentation::WashStore;
    let Some(dir) = extracted_dir() else {
        eprintln!("[skip] cast presentation: no LEGAIA_DISC_BIN / extracted/");
        return;
    };
    let mut archive =
        legaia_prot::archive::Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let mut open = BTreeSet::new();
    for idx in 903..=966u32 {
        let bytes = read_entry(&mut archive, idx);
        let p = cast_presentation::decode(&bytes, content_end(&bytes, SLOT_B_LINK_BASE));
        for s in &p.sites {
            let PresentationCall::WashField { field, store, .. } = s.call else {
                continue;
            };
            match (idx, s.va) {
                (965, 0x801F_70C4) => assert_eq!(store, Some(WashStore::Add(-2))),
                (928, 0x801F_6F8C) => assert_eq!(store, Some(WashStore::Set(2))),
                _ => {}
            }
            if store.is_none() {
                open.insert((idx, s.va, field));
            }
        }
    }
    let want = BTreeSet::from([
        (917, 0x801F_8254, 0x285),
        (917, 0x801F_8264, 0x286),
        (928, 0x801F_8D18, 0x285),
        (928, 0x801F_8D98, 0x286),
        (929, 0x801F_8B6C, 0x285),
    ]);
    assert_eq!(open, want);
}

#[test]
fn kemaro_arm_eight_ramps_its_wash_behind_the_countdown() {
    use cast_presentation::{WordGuard, WordTest};
    let Some(dir) = extracted_dir() else {
        eprintln!("[skip] cast presentation: no LEGAIA_DISC_BIN / extracted/");
        return;
    };
    let mut archive =
        legaia_prot::archive::Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let bytes = read_entry(&mut archive, 918);
    let p = cast_presentation::decode(&bytes, content_end(&bytes, SLOT_B_LINK_BASE));
    let want = Some(WordGuard {
        word: 0x801F_92E4,
        test: WordTest::AtMost(cast_presentation::SPEED_SCALAR << 7),
    });
    let wash: Vec<_> = p
        .arm_sites(None, 8)
        .filter(|s| matches!(s.call, PresentationCall::WashField { field: 0x27A, .. }))
        .collect();
    assert_eq!(wash.len(), 2, "{}", dump(&p));
    for s in &wash {
        assert_eq!(s.guard, want, "{:08X}", s.va);
    }
    // Arm 6's ramp up runs on every held pass.
    assert!(
        p.arm_sites(None, 6)
            .filter(|s| matches!(s.call, PresentationCall::WashField { field: 0x27A, .. }))
            .all(|s| s.guard.is_none())
    );
    assert!(
        WordGuard {
            word: 0,
            test: WordTest::AtMost(1024)
        }
        .admits(1024)
    );
    assert!(
        !WordGuard {
            word: 0,
            test: WordTest::AtMost(1024)
        }
        .admits(1032)
    );
}

/// PROT 0928's arm 3 arms its starfield wash only once its word `0x801FA0D0`
/// reaches `scalar * 160` (`slt` / `bne` at `0x801F6F34..0x801F6F38`), off
/// bases loaded ahead of two forward `if` branches the fold runs back across.
#[test]
fn palma_arm_three_arms_its_starfield_behind_its_word() {
    use cast_presentation::{WordGuard, WordTest};
    let Some(dir) = extracted_dir() else {
        eprintln!("[skip] cast presentation: no LEGAIA_DISC_BIN / extracted/");
        return;
    };
    let mut archive =
        legaia_prot::archive::Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let bytes = read_entry(&mut archive, 928);
    let p = cast_presentation::decode(&bytes, content_end(&bytes, SLOT_B_LINK_BASE));
    let want = Some(WordGuard {
        word: 0x801F_A0D0,
        test: WordTest::AtLeast(cast_presentation::SPEED_SCALAR * 160),
    });
    let wash: Vec<_> = p
        .arm_sites(None, 3)
        .filter(|s| matches!(s.call, PresentationCall::WashField { .. }))
        .collect();
    assert_eq!(wash.len(), 6, "{}", dump(&p));
    for s in &wash {
        assert_eq!(s.guard, want, "{:08X}", s.va);
    }
}

/// PROT 0933's table points arm `0xD` at the phase bump every other arm jumps
/// to (`0x801F8614`). That bump is no arm of its own: arm `0x13`'s two kills
/// run on its pass, on retail's `0x801F81BC` / `0x801F81D4`.
#[test]
fn an_arm_that_is_the_shared_bump_does_not_hide_the_phase_store() {
    let Some(root) = extracted_dir() else {
        return;
    };
    let image = std::fs::read(root.join("PROT/0933_xxx_dat.BIN")).expect("PROT 0933");
    let p = cast_presentation::decode(&image, image.len());
    assert!(p.dispatches[0].holding.contains(&0x13));
    let kills: Vec<_> = p
        .arm_sites(None, 0x13)
        .filter(|s| matches!(s.call, PresentationCall::ActorKill { .. }))
        .collect();
    assert_eq!(kills.len(), 2);
    assert!(kills.iter().all(|s| s.timing == SiteTiming::Pass));
}

/// PROT 0921's kill loop (`0x801F7A00..0x801F7A28`) starts its pointer one
/// handle in (`addiu a0,v0,0x4` off `0x801F8C3C`) and runs the counter `1..11`:
/// it halts handles `1..=10`, and the stager caller parked in handle `0`
/// (`0x801F8420`, seated by arm 3) keeps calling through arm 9.
#[test]
fn iota_kill_loop_spares_its_first_handle() {
    let Some(dir) = extracted_dir() else {
        eprintln!("[skip] cast presentation: no LEGAIA_DISC_BIN / extracted/");
        return;
    };
    let mut archive =
        legaia_prot::archive::Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let bytes = read_entry(&mut archive, 921);
    let p = cast_presentation::decode(&bytes, content_end(&bytes, SLOT_B_LINK_BASE));
    let kills: Vec<u32> = p
        .sites
        .iter()
        .filter(|s| s.va == 0x801F_7A20)
        .filter_map(|s| match s.call {
            PresentationCall::ActorKill {
                slot: cast_presentation::HandleSlot::Abs(a),
            } => Some(a),
            _ => None,
        })
        .collect();
    let want: Vec<u32> = (1..=10).map(|k| 0x801F_8C3C + 4 * k).collect();
    assert_eq!(kills, want, "{}", dump(&p));
}

/// A site some passes of its arm steer around is `conditional`: PROT 0932's
/// arm `0x16` flushes its pool, fades to white and clears the stage byte only
/// once its word is spent and the party has settled (`0x801F8208..0x801F8374`),
/// and PROT 0946's arm 8 clears its wash behind its countdown and the settle
/// (`0x801F7650`). A ramp's add and its clamp are the two sides of one test:
/// PROT 0946's arm 6 runs one or the other on every pass (`0x801F7124`).
#[test]
fn a_site_behind_a_countdown_is_conditional() {
    let Some(dir) = extracted_dir() else {
        eprintln!("[skip] cast presentation: no LEGAIA_DISC_BIN / extracted/");
        return;
    };
    let mut archive =
        legaia_prot::archive::Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let decode = |archive: &mut legaia_prot::archive::Archive, idx| {
        let bytes = read_entry(archive, idx);
        cast_presentation::decode(&bytes, content_end(&bytes, SLOT_B_LINK_BASE))
    };
    let meta = decode(&mut archive, 932);
    let gated: Vec<_> = meta
        .arm_sites(None, 0x16)
        .filter(|s| {
            matches!(
                s.call,
                PresentationCall::PoolFlush
                    | PresentationCall::Fade(_)
                    | PresentationCall::StageByte { .. }
            )
        })
        .collect();
    assert_eq!(gated.len(), 3, "{}", dump(&meta));
    assert!(
        gated
            .iter()
            .all(|s| s.conditional && s.timing == SiteTiming::Every)
    );

    let wave = decode(&mut archive, 946);
    let at = |arm: u8, va: u32| {
        wave.arm_sites(None, arm)
            .find(|s| s.va == va)
            .unwrap_or_else(|| panic!("{va:08X}\n{}", dump(&wave)))
            .conditional
    };
    assert!(at(8, 0x801F_7650));
    assert!(!at(6, 0x801F_7124));
}

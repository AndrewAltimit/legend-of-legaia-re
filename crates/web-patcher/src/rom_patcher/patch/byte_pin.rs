//! Disc-gated byte pin for the browser patch run: a fixed seed and option set
//! produces one exact image and one exact summary.
//!
//! Stage order is part of a seed's meaning (later stages read what earlier
//! ones wrote and share the free-space ledger), so a reordering or a dropped
//! stage shows up here as a changed digest. A deliberate change to what a
//! stage writes moves the digests too; re-pin them from the failure output.
//!
//! Skips (and passes) when `LEGAIA_DISC_BIN` is unset.

use super::*;
use sha2::{Digest, Sha256};

fn block_on<F: std::future::Future>(fut: F) -> F::Output {
    let mut fut = std::pin::pin!(fut);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

/// One run through the page's own stage driver, with no progress callback
/// (so no JS value is ever touched and the future never parks).
fn run(image: Vec<u8>, opts: &PatchOptions<'_>) -> (Vec<u8>, String) {
    let mut prog = Progress::new(None, PATCH_ROM_STAGES);
    let run = block_on(run_stages(image, opts, &mut prog)).expect("patch run");
    assert_eq!(prog.index + 1, PATCH_ROM_STAGES, "stage count drifted");
    (run.patcher.into_image(), run.summary)
}

fn disc() -> Option<Vec<u8>> {
    let path = std::env::var("LEGAIA_DISC_BIN").ok()?;
    if path.is_empty() {
        return None;
    }
    std::fs::read(path).ok()
}

fn hex(bytes: &[u8]) -> String {
    let d = Sha256::digest(bytes);
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// The option sets. The arena features are mutually exclusive, so each gets
/// its own run; between them every stage of the run does real work at least
/// once.
fn cases() -> Vec<(&'static str, PatchOptions<'static>)> {
    // Every seeded randomizer, every tuning knob and the arena-free hooks.
    let everything = PatchOptions {
        seed: "byte-pin",
        drops: "random",
        encounters: "random",
        encounter_scope: "world",
        chests: "random",
        shops: "shuffle",
        casino: "random",
        steals: "random",
        arts: "shuffle",
        doors: "shuffle",
        door_coupling: "coupled",
        house_doors: "shuffle",
        starting_items: 10,
        door_of_wind: 1,
        incense: 2,
        speed_chain: 1,
        chicken_heart: 1,
        good_luck_bell: 1,
        all_warps: true,
        unused_enemies: true,
        unused_items: true,
        equipment_drops: true,
        monster_stats: "shuffle",
        move_power: "random",
        element_affinity: "random",
        spell_cost: "shuffle",
        equip_bonus: "shuffle",
        weapon_specialty: true,
        starting_level: 5,
        solo_strong_encounters: true,
        flee_exp: true,
        seru_trade: true,
        enemy_ally: true,
        shiny_seru: true,
        jewel_fix: true,
        approach_softlock_fix: true,
        custom_items: true,
        fishing_prices: "0x6F=500, bogus",
        location_renames: "3=Ancient Fire Cave\nnonsense",
        earth_egg_price: "50000",
        arts_powers: "RDLDL=0x16 nope",
        spirit_ap: "50",
        damage_ap: "150",
        enemy_stat_scale: "regular:0.75|boss:2",
        exp_scale: "2",
        gold_scale: "",
        seru_catch_rate: "50",
        super_art_powers: "Tri-Somersault=0x1A, junk",
        enemy_attack_count: "1.5",
        swing_costs: "Vahn:default=30",
        equip_owners: "0xBA=VNG",
        enemy_hp_bar: true,
        fortress_encounter_fix: true,
        conkram_freeze_fix: true,
        ..Default::default()
    };
    // The Delilas Challenge with its custom-item reward, over the other
    // randomizer modes; shiny Seru yields to the challenge.
    let challenge = PatchOptions {
        seed: "12345",
        drops: "shuffle",
        encounters: "shuffle",
        encounter_scope: "kingdom",
        chests: "shuffle",
        shops: "random",
        casino: "shuffle",
        steals: "shuffle",
        arts: "random",
        doors: "random",
        door_coupling: "decoupled",
        house_doors: "random",
        starting_items: 3,
        monster_stats: "random",
        move_power: "shuffle",
        element_affinity: "shuffle",
        spell_cost: "random",
        equip_bonus: "random",
        equip_mask: "shuffle",
        shiny_seru: true,
        delilas_challenge: true,
        custom_items: true,
        spirit_ap: "-20",
        damage_ap: "999",
        enemy_stat_scale: "hp=2,attack=1.5",
        ..Default::default()
    };
    let party = PatchOptions {
        seed: "party",
        delilas_party: "gi,lu,che",
        delilas_arts_voice: "",
        delilas_moves: "",
        encounters: "random",
        doors: "shuffle",
        ..Default::default()
    };
    let party_arena_taken = PatchOptions {
        seed: "party",
        delilas_party: "lu,che,gi",
        show_super_arts: true,
        ..Default::default()
    };
    let pack = PatchOptions {
        seed: "pack",
        super_arts_pack: true,
        arts: "shuffle",
        ..Default::default()
    };
    let arts_ap = PatchOptions {
        seed: "ap",
        arts_ap_grants: "Vahn:RDLDL=10",
        arts_ap_costs: "Noa:LLRR=30 junk",
        ..Default::default()
    };
    let oscillating = PatchOptions {
        seed: "osc",
        oscillating_ap: "60",
        starting_items: 0,
        door_of_wind: 3,
        ..Default::default()
    };
    let untouched = PatchOptions {
        seed: "none",
        ..Default::default()
    };
    vec![
        ("everything", everything),
        ("challenge", challenge),
        ("party", party),
        ("party_arena_taken", party_arena_taken),
        ("pack", pack),
        ("arts_ap", arts_ap),
        ("oscillating", oscillating),
        ("untouched", untouched),
    ]
}

/// `(case, image sha256, summary sha256)`.
const PINS: &[(&str, &str, &str)] = &[
    (
        "everything",
        "d8e4aefead5a87a4b175a2d9a01f6356ec2932d2575a5be1c37ff3361d8e8130",
        "815e37e97f1237cf285a99dc5d6013e5c88a07b7b17f9e02756907acae4ca972",
    ),
    (
        "challenge",
        "3dc01c25aad7891f834c92e33701c56084ab7b78905947ac21fce8586344012b",
        "f27fff1a6f1339b89b37682d9c757b1266f02c4966dd1bdbed38d4db9a89d1c9",
    ),
    (
        "party",
        "f36692da9d2785feb272aaee6ac16b8d48b03773438411b15efc33e2ef4a2b87",
        "7a8c02b7d4b9ad78420b1e362839a7601ab6ec5f50b4d5f3c1041327c4b9a923",
    ),
    (
        "party_arena_taken",
        "3e90183f0610ad62d02c55273b798eb95b88fb1b4959f38432a62baa960d9bf2",
        "912be3f4e94d67b8c9e1a0780d3d99ed7e76391e7f550331f7bb83f2fb820ab3",
    ),
    (
        "pack",
        "edd9ebee1b01eb0f8e10039158627093df35d38a1c6b8ac0511632d5c0284aba",
        "fca173a3c8756094e9f81ecbe756f4ce18a9d88188731ccbe0f13ed96ff968d8",
    ),
    (
        "arts_ap",
        "cd44254c017bc499cbce39dde8643f908d344e3d8de432b00b3a8ae653506086",
        "a9132c00a187812d81ddbd71f0673b9804ee0d3b69f455be58cfa9047c9c2725",
    ),
    (
        "oscillating",
        "ccb7988a1b62945639ba39ccc75be7627c24c178c4662c1f29f5cab6d84f2ac8",
        "c3652837c6166a9a5febf34bb1046580cb20830b13ea1e89816c8ee88c079dd4",
    ),
    (
        "untouched",
        "e6120a5d70716dd2f026a2da32d0171d52651971b52c4347a68541299f75258c",
        "417bd664a190376363d766bef39d8566c143cfc49789897c6f7174c1f19222db",
    ),
];

/// The Point Card strike's bytes: `FUN_800402F4`'s class-14 arm
/// (`0x8004209C..0x800421A0`) and its jump-table word, the card's item record
/// and effect descriptor, and the battle overlay's state-`0x3E` window that
/// tests the id `0xFE` and forces selector `0x0E`, and the damage popup push
/// `FUN_801F44A0` the arm calls. No descriptor names class
/// 14, so a descriptor-keyed sweep calls the arm dead; a cave there turns every
/// Point Card use into the cave's routine. Every case keeps them retail.
fn point_card_strike_bytes(image: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
    use legaia_game_tables::item_names::file_offset_for_va;
    let scus = psx_iso::iso9660::read_file_in_image(image, "SCUS_942.54").expect("SCUS");
    let at = |lo: u32, len: usize| {
        let off = file_offset_for_va(&scus, lo).expect("SCUS VA");
        scus[off..off + len].to_vec()
    };
    let record = at(0x8007_4368 + 0xFE * 12, 12);
    let sub = u32::from(record[1]);
    let overlay = legaia_disc_patch::disc::DiscPatcher::open(image.to_vec())
        .expect("open image")
        .read_entry(898)
        .expect("battle overlay");
    let base = 0x801C_E818;
    vec![
        ("discharge arm", at(0x8004_209C, 0x104)),
        ("jump-table entry 14", at(0x8001_4FA0 + 14 * 4, 4)),
        ("item 0xFE descriptor", at(0x8007_52C0 + sub * 4, 4)),
        ("item 0xFE record", record),
        (
            "state 0x3E window",
            overlay[0x801E_4060 - base..0x801E_4140 - base].to_vec(),
        ),
        (
            "damage popup push",
            overlay[0x801F_44A0 - base..0x801F_452C - base].to_vec(),
        ),
    ]
}

/// The refusals fire before the image is parsed, so they need no disc.
#[test]
fn conflicting_options_are_refused_before_the_image_is_read() {
    let cases = [
        PatchOptions {
            delilas_challenge: true,
            delilas_party: "gi,lu,che",
            ..Default::default()
        },
        PatchOptions {
            oscillating_ap: "50",
            shiny_seru: true,
            ..Default::default()
        },
        PatchOptions {
            arts_ap_costs: "RDLDL=10",
            delilas_challenge: true,
            ..Default::default()
        },
        PatchOptions {
            show_super_arts: true,
            shiny_seru: true,
            ..Default::default()
        },
        PatchOptions {
            super_arts_pack: true,
            show_super_arts: true,
            ..Default::default()
        },
    ];
    for opts in &cases {
        let mut prog = Progress::new(None, PATCH_ROM_STAGES);
        let got = block_on(run_stages(Vec::new(), opts, &mut prog));
        let Err(msg) = got else {
            panic!("a conflicting option set was accepted");
        };
        assert!(msg.contains("mutually exclusive"), "{msg}");
        assert_eq!(prog.index, 0, "refused before the first stage boundary");
    }
}

/// No two progress stages share a label (the page shows it beside the bar).
#[test]
fn stage_labels_are_distinct() {
    let mut labels: Vec<&str> = STAGES.iter().map(|s| s.label).collect();
    labels.sort_unstable();
    labels.dedup();
    assert_eq!(labels.len(), STAGES.len());
}

#[test]
fn fixed_seed_and_options_produce_pinned_bytes() {
    let Some(image) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    };
    // Each case is an independent run over its own copy of the image, so they
    // run side by side; the table below is still in `cases()` order.
    let image = &image;
    let got: Vec<_> = std::thread::scope(|scope| {
        let runs: Vec<_> = cases()
            .into_iter()
            .map(|(name, opts)| {
                scope.spawn(move || {
                    let (patched, summary) = run(image.clone(), &opts);
                    for ((what, want), (_, got)) in point_card_strike_bytes(image)
                        .into_iter()
                        .zip(point_card_strike_bytes(&patched))
                    {
                        assert!(want == got, "{name}: the Point Card's {what} moved");
                    }
                    if name == "untouched" {
                        assert!(
                            patched == *image,
                            "an all-off run must not change the image"
                        );
                    } else {
                        assert!(
                            patched != *image,
                            "{name}: the run changed nothing\n{summary}"
                        );
                    }
                    (name, hex(&patched), hex(summary.as_bytes()))
                })
            })
            .collect();
        runs.into_iter()
            .map(|run| {
                run.join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    let mut table = String::new();
    for (name, img, sum) in &got {
        table.push_str(&format!("    (\"{name}\", \"{img}\", \"{sum}\"),\n"));
    }
    let matches = got.len() == PINS.len()
        && got
            .iter()
            .zip(PINS)
            .all(|(g, p)| g.0 == p.0 && g.1 == p.1 && g.2 == p.2);
    assert!(matches, "patch output moved; measured digests:\n{table}");
}

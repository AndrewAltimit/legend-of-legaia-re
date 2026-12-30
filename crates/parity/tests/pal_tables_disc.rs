//! Disc-gated sweep of the tables the engine reads off a PAL disc through its
//! relocation map: the numbers are the USA disc's, and no text is missing.
//!
//! `LEGAIA_PAL_DISC_BIN` names a French, German, Italian or Spanish image and
//! `LEGAIA_DISC_BIN` the USA one. Every test skips and passes when its disc is
//! absent. Nothing here prints or pins disc text: counts and equalities only.

use std::fmt::Debug;

use legaia_art::{ActionConstant, Character};
use legaia_engine_battle_vm::battle_party_panel as bp;
use legaia_engine_menus as em;
use legaia_engine_minigames as eg;
use legaia_engine_scene::scene::ProtIndex;
use legaia_engine_scene::vfs::{DiscVfs, Vfs, disc_version};
use legaia_game_tables as gt;
use legaia_minigame_formats as mf;
use legaia_ui_formats as uf;

struct Disc {
    exe: Vec<u8>,
    index: ProtIndex,
}

impl Disc {
    fn open(var: &str) -> Option<Self> {
        let Some(path) = std::env::var_os(var).filter(|v| !v.is_empty()) else {
            eprintln!("[skip] {var} unset");
            return None;
        };
        let vfs = DiscVfs::open(std::path::Path::new(&path)).expect("open the image");
        Some(Self {
            exe: vfs.read("SCUS_942.54").expect("the executable's view"),
            index: ProtIndex::from_bytes(vfs.read("PROT.DAT").expect("PROT.DAT"), None)
                .expect("TOC")
                .with_disc_version(disc_version(&vfs)),
        })
    }

    fn overlay(&self, idx: u32) -> (Vec<u8>, u32) {
        let raw = self.index.entry_bytes(idx).expect("entry").to_vec();
        legaia_overlay_images::static_overlay::overlay_map()
            .by_prot_index(idx)
            .and_then(|r| {
                legaia_overlay_images::static_overlay::as_loaded(&raw, r)
                    .ok()
                    .map(|b| (b, r.base_va))
            })
            .unwrap_or((raw, 0x801C_E818))
    }

    /// A world with this disc's menu text and the three characters' art
    /// animation banks.
    fn arts_world(&self) -> legaia_engine_core::world::World {
        let mut w = legaia_engine_core::world::World::default();
        w.menu.text = Some(em::pause_screens::MenuTextTables::from_scus(&self.exe));
        w.party.party_names = ["Vahn", "Noa", "Gala"].map(String::from).to_vec();
        for (i, character) in CHARACTERS.into_iter().enumerate() {
            let e = self.index.entry_bytes(863 + i as u32).expect("player file");
            let record0 =
                legaia_actor_formats::battle_char_assembly::decode_record0(&e).expect("record 0");
            let bank = legaia_actor_formats::battle_char_assembly::art_animation_bank(&record0)
                .expect("art bank");
            w.install_art_bank_records(character, &bank);
        }
        w
    }
}

const CHARACTERS: [Character; 3] = [Character::Vahn, Character::Noa, Character::Gala];

/// Every table of numbers, by name.
fn number_tables(d: &Disc) -> Vec<(&'static str, String)> {
    fn s(t: impl Debug) -> String {
        format!("{t:?}")
    }
    let exe = &d.exe[..];
    let (field, _) = d.overlay(897);
    let (battle, battle_va) = d.overlay(898);
    let (menu, _) = d.overlay(899);
    let (str_overlay, _) = d.overlay(970);
    let (fishing, _) = d.overlay(972);
    let (slots, _) = d.overlay(975);
    let (baka, _) = d.overlay(976);
    let (dome, _) = d.overlay(977);
    let (dance, _) = d.overlay(980);
    let prices: Vec<_> = (0..=255u8)
        .map(|i| gt::item_names::item_price(exe, i))
        .collect();
    vec![
        ("prices", s(prices)),
        (
            "equipment",
            s(gt::equip_stats::EquipStatTable::from_scus(exe)),
        ),
        (
            "item effects",
            s(gt::item_effect::ItemEffectTable::from_scus(exe)),
        ),
        (
            "experience",
            s(gt::level_up_tables::xp_thresholds_from_scus(exe)),
        ),
        (
            "growth",
            s(gt::level_up_tables::growth_tables_from_scus(exe)),
        ),
        (
            "starting party",
            s(gt::new_game::StartingParty::from_scus(exe)),
        ),
        ("steal", s(gt::steal_table::StealTable::from_scus(exe))),
        ("sounds", s(gt::sfx_table::SfxTable::from_scus(exe))),
        (
            "magic experience",
            s(legaia_engine_battle::magic_xp::thresholds_from_scus(exe)),
        ),
        ("move power", s(gt::move_power::parse(&battle))),
        ("art caps", s(gt::move_power::innate_art_caps(&battle))),
        (
            "spell animations",
            s(gt::spell_anim_pairs::SpellAnimPairs::parse(
                &battle, battle_va,
            )),
        ),
        (
            "item order",
            s(em::menu_arrange::parse_arrange_rank_table(&menu).ok()),
        ),
        (
            "movies",
            s(gt::fmv_dispatch::FmvTable::from_str_overlay(&str_overlay)),
        ),
        ("prizes", s(eg::prize_exchange::parse_blocks(&field))),
        ("fishing exchange", s(mf::fishing_exchange::parse(&fishing))),
        (
            "fish places",
            s(mf::fishing_species::parse_spawn_tables(&fishing)),
        ),
        ("slot payouts", s(mf::slot_payout::parse(&slots))),
        ("Baka opponents", s(mf::baka_opponents::parse(&baka))),
        ("Baka actions", s(mf::baka_opponents::parse_actions(&baka))),
        ("dome scores", s(eg::muscle_dome::parse_score_table(&dome))),
        ("dance charts", s(mf::dance_chart::parse(&dance))),
    ]
}

#[test]
fn the_pal_number_tables_are_the_usa_discs() {
    let (Some(usa), Some(pal)) = (
        Disc::open("LEGAIA_DISC_BIN"),
        Disc::open("LEGAIA_PAL_DISC_BIN"),
    ) else {
        return;
    };
    for ((name, a), (_, b)) in number_tables(&usa).into_iter().zip(number_tables(&pal)) {
        assert!(
            a.len() > 8 && a != "None",
            "{name}: no table on the USA disc"
        );
        assert!(a == b, "{name} differs from the USA disc");
    }
}

#[test]
fn the_pal_minigame_text_is_whole() {
    let Some(pal) = Disc::open("LEGAIA_PAL_DISC_BIN") else {
        return;
    };
    let (fishing, _) = pal.overlay(972);
    let hub = legaia_engine_fishing::fishing_hub::FishingHubText::from_overlay(&fishing)
        .expect("the fishing menu");
    assert!(hub.menu_rows.iter().all(|r| !r.is_empty()));
    assert!(hub.footers.iter().chain(&hub.prize).all(|r| !r.is_empty()));
    assert!(!hub.no_lure.is_empty());
    let captions = mf::fishing_captions::parse(&fishing).expect("the lure row");
    assert!(!captions.lures_left.is_empty());

    let (slots, _) = pal.overlay(975);
    let rules = mf::minigame_slot_scene::parse_rules(&slots).expect("the slot rules");
    assert!(rules.lines.iter().all(|l| !l.is_empty()));
    // A page's footer ends on the Cross button (`CE 00`).
    for footer in [&rules.next, &rules.end] {
        assert!(footer.len() > 3 && footer.ends_with(&[0xCE, 0x00]));
    }

    let (baka, _) = pal.overlay(976);
    let pause = mf::baka_opponents::parse_pause_text(&baka).expect("the Baka pause menu");
    for row in [
        &pause.continue_row,
        &pause.title_row,
        &pause.quit_row,
        &pause.how_to_row,
    ] {
        assert!(!row.is_empty());
    }
}

#[test]
fn the_pal_battle_text_is_whole() {
    use uf::battle_ui_strings::{BattleUiLabel as L, BattleUiStrings};
    let Some(pal) = Disc::open("LEGAIA_PAL_DISC_BIN") else {
        return;
    };
    let (battle, base) = pal.overlay(898);
    let labels = BattleUiStrings::from_images(&pal.exe, &battle, base);
    for label in [
        L::StealStole,
        L::StealTook,
        L::StealRecovered,
        L::StealRecoveredAll,
        L::TimedFightStrip,
        L::SparringIntro,
        L::MagicLevelTail,
    ] {
        assert!(labels.get(label).is_some(), "{label:?}");
    }
    // The strip's numbers stand in the gaps the padded line leaves for them.
    let [turns, hp] = labels.timed_strip_pens();
    assert!(turns < hp);
    // So do the report's two figures, five 8-pixel cells each.
    let text = em::pause_screens::MenuTextTables::from_scus(&pal.exe);
    let [xp, gold] = text.report_figures.expect("the figures' seats");
    assert!(xp > 0 && xp + 5 * 8 < gold && gold + 5 * 8 < 288);
    let drop = uf::screen_elements::drop_line_template(&pal.exe).expect("the drop line");
    assert!(drop.starts_with(b"|") && drop.contains(&0xC2));
    // Each character's absorb line is more than the Ra-Seru's name.
    let absorb = gt::absorb_caption::parse(&battle).expect("the absorb lines");
    assert!(absorb.prefixes.iter().all(|p| p.trim().contains(' ')));
    assert!(bp::VictoryText::parse(&battle).is_some());
    assert!(bp::DefeatText::parse(&battle).is_some());
    assert!(bp::EscapeText::parse(&battle).is_some());
}

/// `World::battle_art_label` against the curated names: the same words on the
/// USA disc, and a name of the disc's own for each of them on a PAL one.
#[test]
fn an_arts_battle_label_is_the_discs_own() {
    let curated = |c, b| {
        ActionConstant::from_byte(b).and_then(|a| legaia_art::tables::art_display_name(c, a))
    };
    if let Some(usa) = Disc::open("LEGAIA_DISC_BIN") {
        let w = usa.arts_world();
        for c in CHARACTERS {
            for b in 0x1B..0x40 {
                assert_eq!(w.battle_art_label(c, b).as_deref(), curated(c, b), "{b:#x}");
            }
        }
        assert_eq!(
            w.unlisted_art_label_measure().as_deref(),
            Some(legaia_art::tables::UNLISTED_ART_LABEL_MEASURE)
        );
    }
    if let Some(pal) = Disc::open("LEGAIA_PAL_DISC_BIN") {
        let w = pal.arts_world();
        let (mut named, mut own) = (0, 0);
        for c in CHARACTERS {
            for b in 0x1B..0x40 {
                let label = w.battle_art_label(c, b);
                assert_eq!(label.is_some(), curated(c, b).is_some(), "{c:?} {b:#x}");
                named += usize::from(label.is_some());
                own += usize::from(label.is_some() && label.as_deref() != curated(c, b));
            }
        }
        assert!(own * 10 > named * 8, "{own} of {named} are translated");
    }
}

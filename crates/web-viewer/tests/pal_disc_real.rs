//! The pages' readers over a French, German, Italian or Spanish disc
//! (`LEGAIA_PAL_DISC_BIN`) find what they find on the USA disc
//! (`LEGAIA_DISC_BIN`): tables in the executable and in the code overlays sit
//! at other addresses there. Skips without either disc.

use legaia_web_viewer::arts_view::LegaiaArts;
use legaia_web_viewer::sfx_view::LegaiaSfx;
use legaia_web_viewer::summon_view::LegaiaSummons;
use legaia_web_viewer::{LegaiaAudio, LegaiaViewer};
use serde_json::Value;

fn disc(var: &str) -> Option<Vec<u8>> {
    let image = std::env::var(var).ok().and_then(|p| std::fs::read(p).ok());
    if image.is_none() {
        eprintln!("[skip] {var} not usable");
    }
    image
}

fn json(s: &str) -> Value {
    serde_json::from_str(s).expect("json")
}

/// How many rows each table of the pages has, by name.
fn rows(image: Vec<u8>) -> Vec<(&'static str, usize)> {
    let mut v = LegaiaViewer::new_headless();
    v.load_disc(image.clone()).expect("the viewer loads");
    let monsters = json(&v.monster_archive_json());
    let list = monsters["records"].as_array().expect("a monster list");
    let mut out = vec![("monsters", list.len())];
    for key in [
        "drop_item_name",
        "steal_item_name",
        "magic",
        "resist_bypass",
    ] {
        let filled = |m: &&Value| match &m[key] {
            Value::Array(a) => !a.is_empty(),
            other => other.is_string(),
        };
        out.push((key, list.iter().filter(filled).count()));
    }
    let count = |j: &Value, key: &str| j[key].as_array().map_or(0, Vec::len);
    out.push((
        "shop items",
        v.shop_item_records_json().matches("\"id\"").count(),
    ));
    let equip = json(&v.equipment_pack_json());
    out.push((
        "equipment",
        equip.to_string().matches("\"name\":\"").count(),
    ));

    let mut sfx = LegaiaSfx::new();
    let s = json(&sfx.load_disc(image.clone()).expect("the cue table"));
    out.push(("cues", count(&s, "cues")));

    let mut arts = LegaiaArts::new();
    arts.load_disc(image.clone())
        .expect("the arts viewer loads");
    for slot in 0..3 {
        let a = json(&arts.set_character(slot));
        out.push(("arts", count(&a, "arts")));
        out.push(("arts with a voice", a.to_string().matches("voice").count()));
    }

    let mut summons = LegaiaSummons::new();
    let s = json(
        &summons
            .load_disc(image.clone())
            .expect("the magic viewer loads"),
    );
    out.push(("entries", s["entries"].as_u64().unwrap() as usize));

    let mut audio = LegaiaAudio::new();
    audio.load_disc(image).expect("the media page loads");
    for (name, j) in [
        ("banks", audio.enumerate_vabs_json()),
        ("tracks", audio.enumerate_bgm_pairs_json()),
        ("sound test", audio.sound_test_json()),
        ("voices", audio.enumerate_xa_files_json()),
    ] {
        out.push((name, json(&j).as_array().map_or(0, Vec::len)));
    }
    out
}

#[test]
fn a_pal_disc_fills_the_pages_as_the_usa_disc_does() {
    let (Some(usa), Some(pal)) = (disc("LEGAIA_DISC_BIN"), disc("LEGAIA_PAL_DISC_BIN")) else {
        return;
    };
    let (usa, pal) = (rows(usa), rows(pal));
    eprintln!("usa {usa:?}\npal {pal:?}");
    assert_eq!(usa, pal);
}

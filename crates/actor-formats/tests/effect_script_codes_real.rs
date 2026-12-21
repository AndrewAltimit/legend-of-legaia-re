//! Disc-gated census: which clip effect scripts name the effect codes that
//! draw effect-model library entry 2.
//!
//! A clip's script (`FUN_801DEA50`, records at entry `+0x14`) indexes the
//! prototype table `0x801F6324`, whose codes `0x25..=0x28` are the only ones on
//! entry 2, the library's one light-source model. No clip on the disc names
//! one: not a monster's, a party member's action, art or weapon swing, nor a
//! summoned creature's. The table's other reader that names them is
//! move-power record 3 (`docs/subsystems/renderer/lighting.md`).
//!
//! Skips when `LEGAIA_DISC_BIN` or `extracted/PROT/` is missing.

use std::collections::BTreeMap;
use std::path::PathBuf;

use legaia_actor_formats::{
    battle_char_assembly, battle_data_pack, monster_archive, summon_readef,
};

/// The table-form codes a script reaches: the walk ends on a zero gate and on
/// a `0x7F` / `0xFF` terminator, and bit 7 is the sprite pool's own space.
fn table_codes(script: &[u8]) -> Vec<u8> {
    script
        .get(0x14..)
        .unwrap_or_default()
        .as_chunks::<8>()
        .0
        .iter()
        .take_while(|r| r[0] != 0 && r[1] & 0x7F != 0x7F)
        .map(|r| r[1])
        .filter(|c| c & 0x80 == 0)
        .collect()
}

#[test]
fn no_clip_script_names_the_lit_effect_model() {
    let dir = ["extracted/PROT", "../../extracted/PROT"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_dir());
    let (Some(_), Some(dir)) = (std::env::var_os("LEGAIA_DISC_BIN"), dir) else {
        eprintln!("[skip] LEGAIA_DISC_BIN or extracted/PROT missing");
        return;
    };
    let read = |f: &str| std::fs::read(dir.join(f)).expect("PROT entry");
    // Scripts read and codes found, by the clips' source.
    let mut scripts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut codes: BTreeMap<u8, usize> = BTreeMap::new();
    let mut take = |source: &'static str, script: &[u8]| {
        *scripts.entry(source).or_default() += 1;
        for c in table_codes(script) {
            *codes.entry(c).or_default() += 1;
        }
    };

    let archive = read("0867_battle_data.BIN");
    for id in 1..=194u16 {
        let Ok(Some(anims)) = monster_archive::animations(&archive, id) else {
            continue;
        };
        anims.iter().for_each(|a| take("monster", &a.effect_script));
    }
    for file in [
        "0863_edstati3.BIN",
        "0864_edstati3.BIN",
        "0865_battle_data.BIN",
        "0866_battle_data.BIN",
    ] {
        let raw = read(file);
        let anims = battle_char_assembly::battle_animations(&raw).expect("action clips");
        anims.iter().for_each(|a| take("action", &a.effect_script));
        let record0 = battle_char_assembly::decode_record0(&raw).expect("record 0");
        let arts = battle_char_assembly::art_animation_bank(&record0).expect("art bank");
        arts.iter().for_each(|a| take("art", &a.effect_script));
        // Every weapon and limb section's swing entries, by the words
        // `swing_battle_animations` follows for the worn ones.
        let pack = battle_data_pack::parse(&raw).expect("descriptor table");
        let mut section = 0;
        for rec in &pack.records {
            let d = battle_data_pack::decode_record(&raw, &pack, rec.index)
                .expect("section")
                .bytes;
            let word = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap()) as usize;
            let words: &[usize] = match section {
                2 | 3 => &[4],
                4 => &[4, 8],
                _ => &[],
            };
            for &w in words {
                take("swing", &d[word(w)..word(w) + 0x54]);
            }
            section += usize::from(rec.id == 0);
        }
    }
    let summon = read("0893_monster_se.BIN");
    for id in summon_readef::PLAYER_CAST_IDS {
        let cast = summon_readef::parse_cast(&summon, id).expect("summon creature");
        cast.clips
            .iter()
            .for_each(|a| take("summon", &a.effect_script));
    }

    eprintln!("scripts {scripts:?}\ntable codes {codes:?}");
    for source in ["monster", "action", "art", "swing", "summon"] {
        assert!(scripts.get(source).copied() > Some(20), "{source} read");
    }
    assert!(codes.contains_key(&0), "the plain ray burst is read");
    let lit: Vec<_> = codes.range(0x25..=0x28).collect();
    assert!(lit.is_empty(), "codes on entry 2: {lit:?}");
}

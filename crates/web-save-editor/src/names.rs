//! Item names for the editor's inventory rows, read from the player's own
//! disc.
//!
//! The names are the game's text, so the site never carries them: the page
//! reads the disc's boot executable out of the image the player picks (or the
//! one the site already caches in their browser), and [`item_names`] decodes
//! its item table with the same reader every other tool uses
//! (`legaia_game_tables::item_names::ItemNameTable::from_exe`). A patched or
//! translated disc names the items the way that disc does.

use anyhow::{Result, bail};
use legaia_font::cell_text::level_mark;
use legaia_game_tables::item_names::{
    DEFAULT_PARTY_NAMES, ITEM_COUNT, ItemNameTable, PARTY_NAMED_ITEMS, USA_EXE, table_va_for_exe,
};
use serde_json::{Value, json};

/// The file name an ISO9660 record or a `BOOT =` line gives, as the item
/// table lookup keys it: no version suffix, upper case.
fn exe_key(name: &str) -> String {
    let base = name.rsplit(['\\', '/', ':']).next().unwrap_or(name);
    base.split(';').next().unwrap_or(base).to_ascii_uppercase()
}

/// Decode the item names of boot executable `exe`, named `exe_name` on the
/// disc (`SCUS_942.54`, or a PAL build whose table base is known).
///
/// `{exe, usa, named, names: [256 x name | null], party_named: [{id, record,
/// rest}]}`. Names read the way the dialog font draws them. A `party_named`
/// row is an item whose name opens with a hero's name (`Vahn` in the
/// template): the page puts the save's own name for record `record` in front
/// of `rest`. A row whose name a patch replaced is not listed.
pub fn item_names(exe: &[u8], exe_name: &str) -> Result<Value> {
    let key = exe_key(exe_name);
    if exe.len() < 8 || &exe[..8] != b"PS-X EXE" {
        bail!("{exe_name} is not a PlayStation executable");
    }
    if table_va_for_exe(&key).is_none() {
        bail!(
            "the item table of {key} is not known; the USA disc ({USA_EXE}) and the French, \
             German, Italian and Spanish discs are"
        );
    }
    let Some(table) = ItemNameTable::from_exe(exe, &key) else {
        bail!("{key} is too short to hold the item table");
    };
    let table = table.drawn(level_mark(Some(&key)));
    if table.named_count() == 0 {
        bail!("{key} holds no item names where the item table should be");
    }
    let names: Vec<Option<&str>> = (0..ITEM_COUNT).map(|id| table.name(id as u8)).collect();
    let party_named: Vec<Value> = PARTY_NAMED_ITEMS
        .iter()
        .filter_map(|&(id, record)| {
            let rest = table.name(id)?.strip_prefix(DEFAULT_PARTY_NAMES[record])?;
            Some(json!({"id": id, "record": record, "rest": rest}))
        })
        .collect();
    Ok(json!({
        "exe": key,
        "usa": key == USA_EXE,
        "named": table.named_count(),
        "names": names,
        "party_named": party_named,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_game_tables::item_names::{RECORD_STRIDE, TABLE_VA, table_va_for_exe};

    /// A minimal PS-X EXE whose item table (at `table_va`) points at
    /// `names`, id by id: synthetic strings, no disc bytes.
    fn synth_exe(table_va: u32, names: &[&[u8]]) -> Vec<u8> {
        const T_ADDR: u32 = 0x8001_0000;
        let table_off = (table_va - T_ADDR) as usize + 0x800;
        let pool_va = table_va + (ITEM_COUNT * RECORD_STRIDE) as u32;
        let pool_off = (pool_va - T_ADDR) as usize + 0x800;
        let mut pool = Vec::new();
        let mut vas = Vec::new();
        for s in names {
            vas.push(pool_va + pool.len() as u32);
            pool.extend_from_slice(s);
            pool.push(0);
        }
        let total = pool_off + pool.len() + 0x40;
        let mut buf = vec![0u8; total];
        buf[..8].copy_from_slice(b"PS-X EXE");
        buf[0x18..0x1C].copy_from_slice(&T_ADDR.to_le_bytes());
        buf[0x1C..0x20].copy_from_slice(&((total - 0x800) as u32).to_le_bytes());
        for (id, va) in vas.iter().enumerate() {
            let rec = table_off + id * RECORD_STRIDE;
            buf[rec..rec + 4].copy_from_slice(&va.to_le_bytes());
        }
        buf[pool_off..pool_off + pool.len()].copy_from_slice(&pool);
        buf
    }

    /// Names for ids `0..=0x21`: `Item NN` except the three party-named
    /// weapons, which open with the `0xC1 record` substitution.
    fn usa_names() -> Vec<Vec<u8>> {
        (0u8..=0x21)
            .map(|id| match id {
                0 => Vec::new(),
                0x1A => b"\xC1\x00 Fist".to_vec(),
                0x1C => b"\xC1\x01 Feral".to_vec(),
                0x20 => b"\xC1\x02 Mace".to_vec(),
                0x05 => b"\x01Ra-Seru Meta $3 ".to_vec(),
                _ => format!("Item {id:02X}").into_bytes(),
            })
            .collect()
    }

    fn exe(names: &[Vec<u8>], va: u32) -> Vec<u8> {
        let refs: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
        synth_exe(va, &refs)
    }

    #[test]
    fn reads_every_id_from_the_usa_table() {
        let exe = exe(&usa_names(), TABLE_VA);
        let v = item_names(&exe, "SCUS_942.54;1").unwrap();
        assert_eq!(v["exe"], "SCUS_942.54");
        assert_eq!(v["usa"], true);
        let names = v["names"].as_array().unwrap();
        assert_eq!(names.len(), ITEM_COUNT);
        assert!(names[0].is_null(), "id 0 is no item");
        assert_eq!(names[0x10], "Item 10");
        // Control bytes dropped, the level mark drawn as the font draws it.
        assert_eq!(names[0x05], "Ra-Seru Meta Lv3");
        assert!(names[0x22].is_null(), "ids past the strings are unnamed");
        assert_eq!(v["named"], 0x21);
    }

    #[test]
    fn party_named_items_carry_the_word_after_the_hero() {
        let exe = exe(&usa_names(), TABLE_VA);
        let v = item_names(&exe, "cdrom:\\SCUS_942.54;1").unwrap();
        assert_eq!(v["names"][0x1C], "Noa Feral");
        let rows = v["party_named"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1]["id"], 0x1C);
        assert_eq!(rows[1]["record"], 1);
        assert_eq!(rows[1]["rest"], " Feral");
    }

    #[test]
    fn a_patched_name_is_kept_and_not_party_named() {
        let mut names = usa_names();
        names[0x20] = b"Hammer".to_vec();
        let v = item_names(&exe(&names, TABLE_VA), "SCUS_942.54").unwrap();
        assert_eq!(v["names"][0x20], "Hammer");
        let ids: Vec<u64> = v["party_named"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].as_u64().unwrap())
            .collect();
        assert_eq!(ids, [0x1A, 0x1C]);
    }

    #[test]
    fn a_pal_build_reads_its_own_table_with_accents() {
        let va = table_va_for_exe("SCES_019.44").unwrap();
        let mut names = usa_names();
        // A high byte draws as the accented letter its font cell holds.
        names[3] = b"Caf\xE9".to_vec();
        let v = item_names(&exe(&names, va), "SCES_019.44").unwrap();
        assert_eq!(v["usa"], false);
        assert_eq!(v["names"][0x10], "Item 10");
        assert!(v["names"][3].as_str().unwrap().starts_with("Caf"));
        // The French font draws the level mark as Nv.
        assert_eq!(v["names"][0x05], "Ra-Seru Meta Nv3");
    }

    #[test]
    fn refuses_what_it_cannot_name() {
        let exe = exe(&usa_names(), TABLE_VA);
        let err = item_names(&exe, "SCPS_100.59").unwrap_err().to_string();
        assert!(err.contains("not known"), "{err}");
        let err = item_names(b"not an exe", "SCUS_942.54").unwrap_err();
        assert!(err.to_string().contains("not a PlayStation executable"));
        // A USA-named executable with nothing at the table address.
        let empty = synth_exe(TABLE_VA, &[]);
        assert!(item_names(&empty, "SCUS_942.54").is_err());
    }
}

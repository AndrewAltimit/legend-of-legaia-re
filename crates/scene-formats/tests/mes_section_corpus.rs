//! The asset dispatcher's `MES` type carries no dialog: every scene bundle's
//! type-`0x04` section decodes to the same 40-byte empty blob
//! (`docs/formats/mes.md`). Skips and passes when the extracted PROT entries
//! aren't on disk (the disc-gated skip pattern).

use legaia_scene_formats::scene_asset_table::decode_slot_by_type;
use std::path::PathBuf;

#[test]
fn every_mes_section_is_the_empty_one_or_skip() {
    let prot = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../extracted/PROT");
    let Ok(dir) = std::fs::read_dir(&prot) else {
        eprintln!("extracted/PROT not present - skipping");
        return;
    };
    let mut empty = [0u8; 40];
    empty[..2].copy_from_slice(&[4, 4]);
    let (mut entries, mut sections) = (0, 0);
    for path in dir.flatten().map(|e| e.path()) {
        if path.extension().is_none_or(|x| x != "BIN") {
            continue;
        }
        entries += 1;
        let buf = std::fs::read(&path).expect("read entry");
        if let Some(Ok(mes)) = decode_slot_by_type(&buf, 0x04) {
            sections += 1;
            assert_eq!(mes, empty, "{}", path.display());
        }
    }
    assert!(entries == 0 || sections > 0, "no MES section found");
}

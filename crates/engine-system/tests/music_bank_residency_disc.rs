//! Disc-gated: the `music_01` bank map
//! ([`music_labels::prot_entry_for_sound_test_index`]) is the one PROT 0974's
//! debug music test loads by, and it points every audio-bearing row at an
//! extraction entry that carries a SEQ. Skips when `extracted/PROT/` is
//! missing.

use std::path::PathBuf;

use legaia_engine_system::music_labels as ml;

fn extracted_prot() -> Option<PathBuf> {
    for p in [
        "extracted/PROT",
        "../extracted/PROT",
        "../../extracted/PROT",
    ] {
        let d = PathBuf::from(p);
        if d.is_dir() {
            return Some(d);
        }
    }
    None
}

/// Rows whose own entry has no score: `68` is the ending's bank (its score is
/// entry `1062`), `78..=80` are placeholder fills.
const NO_AUDIO_ROWS: &[u32] = &[68, 78, 79, 80];

fn entry_has_seq(prot: &std::path::Path, entry: u32) -> Option<bool> {
    let rd = std::fs::read_dir(prot).ok()?;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with(&format!("{entry:04}_")) {
            let bytes = std::fs::read(e.path()).ok()?;
            return Some(bytes.windows(4).any(|w| w == b"pQES"));
        }
    }
    None
}

#[test]
fn bank_map_matches_on_disc_seq_residency() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(prot) = extracted_prot() else {
        eprintln!("[skip] extracted/PROT/ missing - run `legaia-extract` first");
        return;
    };

    let mut checked = 0;
    for i in 0..ml::MUSIC_TRACK_COUNT {
        let entry = ml::prot_entry_for_sound_test_index(i).expect("row in range");
        let Some(has_seq) = entry_has_seq(&prot, entry) else {
            eprintln!("[skip] extraction entry {entry} (row {i}) not found");
            return;
        };
        let expect_audio = !NO_AUDIO_ROWS.contains(&i);
        assert_eq!(
            has_seq, expect_audio,
            "sound-test row {i} -> extraction {entry}: expected audio={expect_audio}, has_seq={has_seq}"
        );
        checked += 1;
    }
    assert_eq!(checked, ml::MUSIC_TRACK_COUNT);

    assert_eq!(entry_has_seq(&prot, ml::ENDING_SCORE_ENTRY), Some(true));
    eprintln!("[music-bank] {checked} rows verified against on-disc SEQ residency");
}

/// PROT 0974's music test forms each load index as `row + 0x3DE` (raw TOC, two
/// past the extraction index), and the ending's score as `row + 0x3E4` for the
/// one row whose kind word is `3`.
#[test]
fn the_debug_music_test_loads_rows_linearly() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(prot) = extracted_prot() else {
        eprintln!("[skip] extracted/PROT/ missing - run `legaia-extract` first");
        return;
    };
    let image = std::fs::read_dir(&prot)
        .expect("extracted/PROT")
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("0974_"))
        .map(|e| std::fs::read(e.path()).expect("PROT 0974"))
        .expect("PROT 0974 extracted");
    let word = |va: u32| {
        let at = (va - 0x801C_E818) as usize;
        u32::from_le_bytes(image[at..at + 4].try_into().unwrap())
    };
    // `addiu a0,a0,imm`
    let imm = |va: u32| {
        let w = word(va);
        assert_eq!(w >> 16, 0x2484, "{va:#x} is not addiu a0,a0");
        w & 0xFFFF
    };
    let row_base = imm(0x801C_EB28);
    assert_eq!(imm(0x801C_EC5C), row_base, "both load arms use one base");
    let score_base = imm(0x801C_EBA0);
    for i in 0..ml::MUSIC_TRACK_COUNT {
        assert_eq!(
            ml::prot_entry_for_sound_test_index(i),
            Some(row_base + i - 2),
            "row {i}"
        );
        let two_part = word(0x801C_EF3C + i * 0x84) == 3;
        assert_eq!(two_part, i == 68, "row {i}'s kind word");
    }
    assert_eq!(score_base + 68 - 2, ml::ENDING_SCORE_ENTRY);
}

//! Disc-gated: the battle bundle `0x36F + N` the intro loads for battle
//! sound set `N` carries a byte-identical copy of the `music_01` track
//! [`battle_bank_bgm_id`] names - the join the engine's battle swap plays.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset (CI has no Sony disc).

use legaia_engine_scene_host::scene_host::SceneHost;
use legaia_engine_system::music_labels::{
    BATTLE_BANK_BASE_ENTRY, BATTLE_BANK_BGM_IDS, battle_bank_bgm_id,
};

/// The first `len` bytes of an entry's SEQ chunk (`pQES` onward).
fn seq_head(bytes: &[u8], len: usize) -> Option<Vec<u8>> {
    let at = bytes.windows(4).position(|w| w == b"pQES")?;
    bytes.get(at..at + len).map(<[u8]>::to_vec)
}

#[test]
fn every_battle_bundle_carries_its_music_bank_track() {
    let Some(host) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .and_then(|d| SceneHost::open_disc(&d).ok())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    for (n, &id) in BATTLE_BANK_BGM_IDS.iter().enumerate() {
        let bundle = host
            .index
            .entry_bytes(BATTLE_BANK_BASE_ENTRY + n as u32)
            .expect("battle bundle");
        let track = host
            .music_bank_entry_bytes(id)
            .expect("read music bank")
            .expect("global id resolves");
        let a = seq_head(&bundle, 256).expect("battle bundle has a SEQ");
        let b = seq_head(&track, 256).expect("music bank entry has a SEQ");
        assert_eq!(a, b, "battle bundle {n} vs global track {id}");
    }
    eprintln!("[ran] {} battle bundles joined", BATTLE_BANK_BGM_IDS.len());
    assert_eq!(battle_bank_bgm_id(-1), None, "sound set -1 loads no track");
}

/// The bytes the intro's completion arm copies out of each battle bundle (its
/// header and score chunks, `FUN_8001E54C`'s byte copies) are the table the
/// opening's first step is priced off
/// (`legaia_engine_battle_loop::frame_clock::BATTLE_BUNDLE_COPY_BYTES`).
#[test]
fn battle_bundle_copy_bytes_match_the_chunk_chains() {
    use legaia_engine_battle_loop::frame_clock::BATTLE_BUNDLE_COPY_BYTES;
    let Some(host) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .and_then(|d| SceneHost::open_disc(&d).ok())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    for (n, &want) in BATTLE_BUNDLE_COPY_BYTES.iter().enumerate() {
        let bundle = host
            .index
            .entry_bytes(BATTLE_BANK_BASE_ENTRY + n as u32)
            .expect("battle bundle");
        // The chain `FUN_8001E54C` walks: a `(kind << 24) | size` word, then
        // `size` bytes, to a zero size.
        let (mut at, mut copied) = (0usize, 0u32);
        while let Some(w) = bundle.get(at..at + 4) {
            let word = u32::from_le_bytes([w[0], w[1], w[2], w[3]]);
            let size = word & 0xFF_FFFF;
            if size == 0 {
                break;
            }
            if matches!(word >> 24, 0 | 2) {
                copied += size;
            }
            at += 4 + size as usize;
        }
        assert_eq!(copied, want, "battle bundle {n}");
    }
    eprintln!(
        "[ran] {} battle bundles' copies",
        BATTLE_BUNDLE_COPY_BYTES.len()
    );
}

//! Disc-gated: a `monster.snd` bank longer than slot `7`'s room loses its
//! tail to the bank loaded into slot `8` after it.
//!
//! Retail's slots stand `0x7800` bytes apart, so in a fight that mixes
//! monster `0x4A` (`0xCAF0` bytes of samples) with `0x50` the second load
//! stores over the first's last two samples; the sound RAM of that fight
//! shows it (`docs/subsystems/audio/loading.md`, "Overlapping banks"). Here
//! the audio director stages the same pair through the hosts' own call and
//! its SPU RAM must hold what retail's holds. With a victory voice in slot
//! `7` the order turns round: the voice is loaded last and keeps its bytes.
//!
//! Skip-passes without `LEGAIA_DISC_BIN` / `extracted/`.

use std::path::PathBuf;

use legaia_container_formats::vab_multi_bank::{MONSTER_SND_PROT_INDEX, bank_bytes};
use legaia_engine_audio::AudioSink;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::BootConfig;

/// Slot `8`'s base less slot `7`'s (`0x6C810 - 0x65010`).
const APART: usize = 0x7800;

fn extracted_dir() -> Option<PathBuf> {
    ["extracted", "../extracted", "../../extracted"]
        .into_iter()
        .map(PathBuf::from)
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
}

#[test]
fn the_bank_loaded_last_holds_the_bytes_two_monster_banks_share() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let cfg = BootConfig {
        scene: "town01".into(),
        enable_audio: true,
    };
    let mut session = NativeSession::open_extracted_detached_audio(&extracted, &cfg).expect("open");
    let archive = session
        .host
        .index
        .entry_bytes(MONSTER_SND_PROT_INDEX as u32)
        .expect("monster.snd");
    // A bank's VAG bodies, straight off the archive.
    let bodies = |bank: u16| -> Vec<u8> {
        let b = bank_bytes(&archive, usize::from(bank)).expect("bank");
        let word = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
        let head = word(0) & 0xFF_FFFF;
        let len = word(4 + head) & 0xFF_FFFF;
        b[8 + head..8 + head + len].to_vec()
    };
    let director = session.bgm.as_mut().expect("director");
    let mut held = |want: &[(u8, u16)], len: usize| -> Vec<u8> {
        director.sync_battle_monster_banks(want, || Some(archive.clone()));
        assert!(director.has_sfx_vab_slot(7) && director.has_sfx_vab_slot(8));
        let base = director.sfx_slot_base(7).expect("slot 7's samples");
        assert_eq!(
            director.sfx_slot_base(8),
            Some(base + APART as u32),
            "the slots stand at retail's distance"
        );
        director
            .audio()
            .with_spu(|spu| spu.ram.slice(base, len as u32).to_vec())
    };

    let (low, high) = (bodies(0x49), bodies(0x4F));
    assert!(low.len() > APART + 0x1000, "a bank over the slot's room");
    let ram = held(&[(7, 0x49), (8, 0x4F)], low.len());
    assert_eq!(ram[..APART], low[..APART], "slot 7's head is its own");
    let shared = low.len().min(APART + high.len());
    assert_eq!(ram[APART..shared], high[..shared - APART]);
    assert_ne!(ram[APART..shared], low[APART..shared]);

    // Noa's longest victory voice, over the same slot 8.
    let voice = bodies(0xC6);
    assert!(voice.len() > APART, "a voice over the slot's room");
    let ram = held(&[(8, 0x4F), (7, 0xC6)], APART + high.len());
    assert_eq!(ram[..voice.len()], voice[..], "the voice is whole");
    assert_eq!(ram[voice.len()..], high[voice.len() - APART..]);
    eprintln!("[ran] {:#x} bytes of slot 7 overwritten", low.len() - APART);
}

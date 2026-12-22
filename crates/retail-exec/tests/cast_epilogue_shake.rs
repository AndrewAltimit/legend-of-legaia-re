//! The camera shake at the foot of PROT 0927's and PROT 0966's cast bodies
//! (`0x801F82D4..0x801F8328`, `0x801F8A94..0x801F8AE8`) off the disc against
//! `juggernaut_shake_step`: TR y moves by eight times the module's shake
//! word, up on an odd word and down on an even one, and the word counts down.

use crate::common::{Rng, disc, scus_cpu};
use legaia_engine_cast::cast_module_ticks::{juggernaut_shake_step, juggernaut_stager_shake};
use psx_retail_exec::Stop;

const JUGGERNAUT: u32 = 0x801F_6A84;
const EVIL_SERU_MAGIC: u32 = 0x801F_6A74;
const MODULE_BASE: u32 = 0x801F_69D8;
const CTX_PTR: u32 = 0x8007_BD24;
const ACTORS: u32 = 0x801C_9370;
const CTX: u32 = 0x8012_0000;
const ACTOR: u32 = 0x8013_0000;
const TR_Y: u32 = 0x8008_40BC;
/// The first phase byte past the bodies' jump tables (`sltiu v0, a1, 0x1D`):
/// it runs the epilogue and no arm.
const PAST_ARMS: u8 = 0x1D;

#[test]
fn the_epilogue_shakes_tr_y_as_the_step_does() {
    differential!(prot(927, JUGGERNAUT), prot(966, EVIL_SERU_MAGIC));
    let (Some(_), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    for (entry, body, word_va, parts_va) in [
        (927, JUGGERNAUT, 0x801F_9C90u32, 0x801F_9CCCu32),
        (966, EVIL_SERU_MAGIC, 0x801F_A468, 0x801F_A4A4),
    ] {
        let mut cpu = scus_cpu().expect("SCUS");
        cpu.mem
            .load(MODULE_BASE, &disc.read_entry(entry).expect("module"));
        cpu.mem.wr32(CTX_PTR, CTX);
        for s in 0..8 {
            cpu.mem.wr32(ACTORS + s * 4, ACTOR + s * 0x400);
        }
        cpu.mem.wr8(CTX + 0x13, 0);
        cpu.mem.wr8(CTX + 0x279, PAST_ARMS);
        // The arm that stands the module's parts is another differential's.
        cpu.mem.wr32(parts_va, 0);
        let mut rng = Rng(0x5348_414B + entry as u64);
        let (mut up, mut down) = (0, 0);
        for round in 0..64 {
            // What the stager's two shaking arms add up to over a cast, and
            // any other start below it.
            let mut word = if round == 0 {
                juggernaut_stager_shake(3) + juggernaut_stager_shake(4)
            } else {
                rng.below(0x40) as i32
            };
            let mut tr_y = rng.below(0x2000) as i32 - 0x1000;
            cpu.mem.wr32(word_va, word as u32);
            cpu.mem.wr32(TR_Y, tr_y as u32);
            for pass in 0..0x42 {
                assert_eq!(cpu.call(body, &[]), Stop::Returned, "{entry} {pass}");
                let d = juggernaut_shake_step(&mut word);
                tr_y += d;
                up += u32::from(d > 0);
                down += u32::from(d < 0);
                let c = format!("PROT {entry} round {round} pass {pass}");
                assert_eq!(cpu.mem.rd32(word_va) as i32, word, "word: {c}");
                assert_eq!(cpu.mem.rd32(TR_Y) as i32, tr_y, "TR y: {c}");
            }
            assert_eq!(word, 0, "the shake settles");
        }
        assert!(up > 100 && down > 100, "{up} {down}");
    }
}

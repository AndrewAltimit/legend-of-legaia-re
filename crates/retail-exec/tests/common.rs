//! What every differential shares: the disc, and a CPU with the executable in.

use psx_retail_exec::Cpu;
use std::sync::OnceLock;

/// The retail executable and PROT reader, once per test binary. `None` skips.
pub fn disc() -> Option<&'static legaia_disc_patch::disc::DiscPatcher> {
    static DISC: OnceLock<Option<legaia_disc_patch::disc::DiscPatcher>> = OnceLock::new();
    DISC.get_or_init(|| {
        let path = std::env::var_os("LEGAIA_DISC_BIN")?;
        let image = std::fs::read(path).ok()?;
        legaia_disc_patch::disc::DiscPatcher::open(image).ok()
    })
    .as_ref()
}

/// The `SCUS_942.54` file off the disc.
pub fn scus() -> Option<Vec<u8>> {
    disc()?.read_named_file("SCUS_942.54")
}

/// A CPU with the executable loaded, or `None` without a disc.
pub fn scus_cpu() -> Option<Cpu> {
    let mut cpu = Cpu::new();
    cpu.load_psx_exe(&scus()?);
    // The header's `gp` is zero; the boot code loads the real one (`0x80026CA8`).
    cpu.regs.r[psx_retail_exec::GP] = 0x8007_B318;
    Some(cpu)
}

/// Where `Cpu::call` puts the stack; a routine's fifth argument sits at
/// `STACK_TOP + 0x10`.
pub const STACK_TOP: u32 = 0x801F_FF00;

/// A small deterministic generator for test inputs.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u32 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) as u32
    }
    pub fn below(&mut self, n: u32) -> u32 {
        self.next() % n
    }
}

/// `id`, or an ordinary weapon in place of a Ra-Seru stage: what a bag slot or
/// any equipment byte but the Ra-Seru one can hold. Retail's lists have no
/// rule for a stage because no save has one there; the port refuses one
/// (`legaia_game_tables::ra_seru`), so an episode that put one there would
/// compare two answers to a question retail never asks.
pub fn bag_id(id: u8) -> u8 {
    use legaia_game_tables::ra_seru::{BLANK_STAGE_SLOT, is_stage};
    if is_stage(id) || id == BLANK_STAGE_SLOT {
        0x22
    } else {
        id
    }
}

/// First byte offsets where two buffers differ, for a failure message.
pub fn diff_offsets(a: &[u8], b: &[u8]) -> Vec<String> {
    a.iter()
        .zip(b)
        .enumerate()
        .filter(|(_, (x, y))| x != y)
        .take(16)
        .map(|(i, (x, y))| format!("+{i:#x}: retail {x:#04x} port {y:#04x}"))
        .collect()
}

/// Tracked kinds and the `+0x16E` bit each packs to.
pub const TRACKED_STATUS: [(legaia_engine_battle_vm::status_effects::StatusKind, u16); 7] = {
    use legaia_engine_battle_vm::status_effects::StatusKind as K;
    [
        (K::Venom, 0x0001),
        (K::Toxic, 0x0002),
        (K::Stone, 0x0004),
        (K::Numb, 0x0400),
        (K::Sleep, 0x0800),
        (K::Curse, 0x1000),
        // The tracker holds the delegation group whole.
        (K::Confuse, 0x0380),
    ]
};

/// Seat a retail `+0x16E` word on the port's actor `slot`, split the way the
/// port can hold one: with `split`, each tracked kind's bit goes into the status
/// tracker, as a hit's status arm leaves it, and the rest stays in the raw
/// half a cast writes. Every reader of the word has to see both halves.
pub fn seat_status(w: &mut legaia_engine_core::world::World, slot: u8, word: u16, split: bool) {
    let mut raw = word;
    if split {
        for (kind, bit) in TRACKED_STATUS {
            if word & bit == bit {
                w.battle.status_effects.apply(slot, kind);
                raw &= !bit;
            }
        }
    }
    w.actors[usize::from(slot)].battle.field_flags = raw;
}

/// [`seat_status`] over every actor the test has seated a raw word on, each
/// split or not by a bit of `salt`.
pub fn split_statuses(w: &mut legaia_engine_core::world::World, salt: u32) {
    for i in 0..w.actors.len().min(32) {
        let word = w.actors[i].battle.field_flags;
        if word != 0 {
            seat_status(w, i as u8, word, salt >> i & 1 != 0);
        }
    }
}

/// One retail routine a differential runs: its entry and the image that holds
/// it. Built by [`differential!`].
#[derive(Debug, Clone, Copy)]
pub struct Routine {
    pub va: u32,
    /// `None` for `SCUS_942.54`, else the PROT entry (extraction index).
    pub prot: Option<usize>,
}

impl Routine {
    pub const fn scus(va: u32) -> Self {
        Self { va, prot: None }
    }
    pub const fn prot(entry: usize, va: u32) -> Self {
        Self {
            va,
            prot: Some(entry),
        }
    }
}

impl std::fmt::Display for Routine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.prot {
            None => write!(f, "SCUS FUN_{:08X}", self.va),
            Some(n) => write!(f, "PROT {n:04} FUN_{:08X}", self.va),
        }
    }
}

/// The guard [`differential!`] plants: when the test ends without a panic and
/// with the disc present, every declared routine must have been entered by a
/// [`Cpu::call`] on this thread, and the bytes it ran at its entry must be its
/// image's. A declaration is therefore checked by the run it describes.
pub struct Proof {
    routines: Vec<Routine>,
    mark: u64,
}

impl Proof {
    pub fn new(routines: &[Routine]) -> Self {
        Self {
            routines: routines.to_vec(),
            mark: psx_retail_exec::ledger::mark(),
        }
    }
}

impl Drop for Proof {
    fn drop(&mut self) {
        if std::thread::panicking() {
            return;
        }
        let Some(d) = disc() else {
            return;
        };
        let entered = psx_retail_exec::ledger::entered_since(self.mark);
        for r in &self.routines {
            // Several slot-B images hold different routines at one VA, and a
            // test may enter more than one of them: any body entered at the VA
            // that is the declared image's proves the declaration.
            let at: Vec<_> = entered.iter().filter(|e| e.entry == r.va).collect();
            if at.is_empty() {
                let ran: Vec<String> = entered.iter().map(|e| format!("{:08X}", e.entry)).collect();
                panic!("differential! declares {r}, which no Cpu::call entered (entered: {ran:?})");
            }
            let image = r.prot.and_then(|n| d.read_entry(n).ok());
            let held = at
                .iter()
                .flat_map(|e| e.bodies.iter())
                .any(|body| match r.prot {
                    None => scus().is_some_and(|exe| {
                        let off = (r.va.wrapping_sub(0x8001_0000) as usize).wrapping_add(0x800);
                        exe.get(off..off + body.len()) == Some(&body[..])
                    }),
                    Some(_) => image
                        .as_ref()
                        .is_some_and(|img| img.windows(body.len()).any(|w| w == &body[..])),
                });
            assert!(
                held,
                "differential! declares {r}, but the bytes entered there are not that image's"
            );
        }
    }
}

/// Declare the retail routines this test compares, as `scus(VA)` or
/// `prot(ENTRY, VA)`:
///
/// ```ignore
/// differential!(scus(0x8004_CE2C), prot(898, ACTION_SM));
/// ```
///
/// Put it first in the `#[test]` body. With the disc present the test fails
/// unless each routine was entered and its bytes are its image's
/// ([`Proof`]); `scripts/ci/differential-coverage.py` reads the declarations
/// statically, so each argument is a literal or a `const` of the file.
macro_rules! differential {
    ($($img:ident ( $($arg:expr),+ )),+ $(,)?) => {
        let _differential_proof = $crate::common::Proof::new(&[
            $($crate::common::Routine::$img($($arg),+)),+
        ]);
    };
}

/// Mark a `#[test]` that runs no routine (a table or data check), with the
/// reason. `scripts/ci/differential-coverage.py` requires one of the two
/// macros in every test.
macro_rules! not_a_differential {
    ($why:literal) => {};
}

/// The `POLY_GT4` packet stream a minigame overlay's sprite emitters write:
/// the packet cursor `0x1F8003A0`, the ordering table at `0x1F8003F4`, and
/// the overlay's own bucket word, which each emitter resets to `3`.
pub mod gt4 {
    use psx_retail_exec::Cpu;

    /// The packet cursor `0x1F800314 + 0x8C` and the ordering table's base
    /// `0x1F800314 + 0xE0`.
    pub const CURSOR: u32 = 0x1F80_03A0;
    pub const OT_BASE: u32 = 0x1F80_03F4;
    pub const PACKETS: u32 = 0x8010_0000;
    pub const OT: u32 = 0x8018_0000;
    pub const OT_LEN: u32 = 8;
    pub const OT_END: u32 = 0x00FF_FFFF;

    /// One `POLY_GT4` as the GPU reads it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Gt4 {
        pub code: u8,
        pub rgb: [[u8; 3]; 4],
        pub xy: [(i16, i16); 4],
        pub uv: [(u8, u8); 4],
        pub clut: u16,
        pub tpage: u16,
    }

    /// Empty the packet buffer and the ordering table, and set the overlay's
    /// bucket word `bucket` to `3`.
    pub fn reset(cpu: &mut Cpu, bucket: u32) {
        cpu.mem.wr32(CURSOR, PACKETS);
        cpu.mem.wr32(OT_BASE, OT);
        for i in 0..OT_LEN {
            cpu.mem.wr32(OT + 4 * i, OT_END);
        }
        cpu.mem.wr32(bucket, 3);
    }

    /// Every packet written since [`reset`], in emission order, after checking
    /// that each is a `0x34`-byte `POLY_GT4` linked into bucket `3` and that the
    /// bucket's chain walks them newest first.
    pub fn packets(cpu: &mut Cpu, bucket: u32) -> Vec<Gt4> {
        let end = cpu.mem.rd32(CURSOR);
        assert_eq!((end - PACKETS) % 0x34, 0, "{end:#x}");
        let n = (end - PACKETS) / 0x34;
        let mut chain = Vec::new();
        let mut link = cpu.mem.rd32(OT + 3 * 4) & 0xFF_FFFF;
        while link != OT_END {
            chain.push(link);
            link = cpu.mem.rd32(0x8000_0000 | link) & 0xFF_FFFF;
            assert!(chain.len() <= n as usize, "a loop in the chain");
        }
        let expect: Vec<u32> = (0..n)
            .rev()
            .map(|i| (PACKETS + i * 0x34) & 0xFF_FFFF)
            .collect();
        assert_eq!(chain, expect, "the bucket's chain");
        for i in (0..OT_LEN).filter(|&i| i != 3) {
            assert_eq!(cpu.mem.rd32(OT + 4 * i), OT_END, "bucket {i} untouched");
        }
        assert_eq!(cpu.mem.rd32(bucket), 3, "the bucket is restored");
        (0..n)
            .map(|i| {
                let p = PACKETS + i * 0x34;
                assert_eq!(cpu.mem.rd8(p + 3), 0x0C, "packet {i}: twelve words");
                let mut g = Gt4 {
                    code: cpu.mem.rd8(p + 7),
                    rgb: [[0; 3]; 4],
                    xy: [(0, 0); 4],
                    uv: [(0, 0); 4],
                    clut: cpu.mem.rd16(p + 0xE),
                    tpage: cpu.mem.rd16(p + 0x1A),
                };
                for v in 0..4u32 {
                    let q = p + 4 + 12 * v;
                    g.rgb[v as usize] = [cpu.mem.rd8(q), cpu.mem.rd8(q + 1), cpu.mem.rd8(q + 2)];
                    g.xy[v as usize] = (cpu.mem.rd16(q + 4) as i16, cpu.mem.rd16(q + 6) as i16);
                    g.uv[v as usize] = (cpu.mem.rd8(q + 8), cpu.mem.rd8(q + 9));
                }
                g
            })
            .collect()
    }
}

/// A PCSX-Redux library state by fingerprint, with the disc to check it
/// against; `None` (the test skips) without either.
pub fn library_state(fingerprint: &str) -> Option<psx_retail_exec::pcsx_state::PcsxState> {
    disc()?;
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../saves/library/pcsx-redux")
        .join(format!("{fingerprint}.sstate"));
    if !path.exists() {
        eprintln!("[skip] library state {fingerprint} absent");
        return None;
    }
    Some(psx_retail_exec::pcsx_state::PcsxState::from_path(&path).expect("state reads"))
}

/// Whether the state's resident code at `va` is the retail image's: the
/// executable's, or PROT entry `prot` loaded at `base`.
pub fn resident_is_retail(
    state: &psx_retail_exec::pcsx_state::PcsxState,
    va: u32,
    prot: Option<(usize, u32)>,
) -> bool {
    let o = (va & 0x1F_FFFF) as usize;
    let held = &state.ram[o..o + 64];
    match prot {
        None => scus().is_some_and(|exe| {
            let off = (va - 0x8001_0000) as usize + 0x800;
            exe.get(off..off + 64) == Some(held)
        }),
        Some((entry, base)) => disc()
            .and_then(|d| d.read_entry(entry).ok())
            .is_some_and(|img| {
                let off = (va - base) as usize;
                img.get(off..off + 64) == Some(held)
            }),
    }
}

/// Lets the battle overlay's glide stepper `FUN_801D9BBC` run for real over the glide table
/// `ctx[+0x11B4]` and has the element spawner register what retail's
/// `FUN_801DB7B0` would for a spawn under the glide flag `ctx[+0x1B] = 0`:
/// a committed pennant (case `0xB`, `0x801D3D3C..0x801D3D48`, over the count
/// `ctx[+0x1C] = 0x18`) and the pennants' retreat (cases `0x26` / `0xF`,
/// `0x801D52E4..0x801D5340`). A flag-0 record does not gate the pass, but
/// while one glides the entry's and the review's cancels are not read (`s4`,
/// the `0x801D0C64` scan, at `0x801D20E4` / `0x801D2304`). The other spawns
/// (flag `1`) are the chips' and the window's, which the stepper's gate and
/// the port's own pad hold cover elsewhere.
pub fn register_flag0_glides(cpu: &mut psx_retail_exec::Cpu) {
    const SPAWN: u32 = 0x801D_8DE8;
    const FRAME_STEP: u32 = 0x1F80_0393;
    const CTX_PTR: u32 = 0x8007_BD24;
    const HANDLES: u32 = 0x8017_0000;
    cpu.mem.wr8(FRAME_STEP, 1);
    cpu.hook(SPAWN, |r, m| {
        let ctx = m.rd32(CTX_PTR);
        // A mode with bit 1 set spawns on its seat with no glide record
        // (`andi v0,s5,0x2` / `bne` at `0x801D93A8..0x801D93B0`): case
        // `0xD`'s re-spawns on a cursor step.
        if m.rd8(ctx + 0x1B) != 0 || r.r[psx_retail_exec::A1] & 2 != 0 {
            return;
        }
        // The spawner takes the first free handle (`0x801D91D4..0x801D9260`).
        let Some(slot) = (0..0x28).find(|&k| m.rd32(ctx + 0x1074 + 4 * k) == 0) else {
            return;
        };
        let rec = ctx + 0x11B4 + 0xC * slot;
        m.load(rec, &[0u8; 0xC]);
        let total = m.rd8(ctx + 0x1C);
        m.wr8(rec, total);
        m.wr8(rec + 2, slot as u8);
        m.wr32(ctx + 0x1074 + 4 * slot, HANDLES + 0x10 * slot);
    });
}

/// What a held square wave sounds like through the port's `Spu` at volume
/// pair `vol`, with libsnd's monaural mode `mono` applied at the mix: the
/// libsnd tests compare retail's key-time fold (`0x801CE330 == 1`) with the
/// port's mix-time one (`Spu::mono`) as sound.
pub fn mono_sound(vol: (i16, i16), mono: bool) -> Vec<(i16, i16)> {
    use legaia_engine_audio::spu::adsr::AdsrConfig;
    use legaia_engine_audio::spu::ram::TransferDirection;
    let mut spu = legaia_engine_audio::Spu::new();
    spu.mono = mono;
    let mut block = [0x79u8; 16];
    block[0] = 0x04;
    block[1] = 0x07;
    spu.ram.set_direction(TransferDirection::CpuToSpu);
    spu.ram.write_at(0x1000, &block);
    let v = &mut spu.voices[0];
    v.start_addr = 0x1000;
    v.vol_left = vol.0;
    v.vol_right = vol.1;
    v.adsr_cfg = AdsrConfig::from_words(0x000F, 0x1F00);
    spu.key_on_mask(0b1);
    (0..48).map(|_| spu.tick()).collect()
}

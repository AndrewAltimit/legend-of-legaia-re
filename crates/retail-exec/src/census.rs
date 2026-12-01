//! An execution census: which retail routines a save state runs, and how
//! often, over a stretch of vsyncs.
//!
//! The state's CPU is resumed where it was saved and runs the game on with
//! the vblank interrupt taken ([`FrameRunner::take_interrupts`]): the master
//! loop, every mode's per-frame handler, the kernel's syscalls and libetc's
//! vblank callbacks. Every `jal` / `jalr` the run executes is a routine entry
//! ([`Cpu::calls`]), so routines nobody has named are counted as readily as
//! cited ones. An entry is keyed by its address and the image hash the
//! branch-coverage table uses (FNV-1a over the first
//! [`ledger::BODY_LEN`](crate::ledger::BODY_LEN) bytes there), so two overlays
//! that put different routines at one address never merge, and a census row
//! joins the differential's own branch record by the same key.
//!
//! The run is cut into game frames at the master loop's per-frame call
//! [`MASTER_TICK`] (`FUN_8003D254`, called before each mode dispatch), and it
//! ends when it has taken the vsyncs it was asked for or a frame stops
//! progressing. Nothing answers the CD-ROM, so a frame that waits on a read
//! (a scene load, a module stream, an XA start) spins until the frame budget
//! runs out: the run ends there as `stalled`, and the routines that stalled
//! frame reached count once each rather than once per spin.
//!
//! The pad is the SIO exchange's buffer, written before every read of it
//! ([`PAD_READER`]) from a [`PadScript`] on the vsync clock: the exchange
//! itself is stubbed (nothing answers the port), so without a script the
//! buttons the state was saved with stay held.
//!
//! No instruction bytes leave the run: addresses, hashes and counts only.

use crate::frame_runner::FrameRunner;
use crate::pcsx_state::PcsxState;
use crate::{Cpu, PCSX_CYCLES_PER_VBLANK, Stop, branch_cov, cdrom, ledger};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

/// The master loop's per-frame call, `FUN_8003D254(frame counter)`, made
/// before each dispatch through the mode table (`docs/subsystems/boot.md`).
pub const MASTER_TICK: u32 = 0x8003_D254;
/// The pad-mask packer, `FUN_8001822C`: it reads the exchange's buffer.
pub const PAD_READER: u32 = 0x8001_822C;
/// The SIO exchange's receive buffer for port 1 (status, type, two
/// active-low button bytes); port 2's is `+0x22`.
pub const PAD_BUFFER: u32 = 0x8008_40F8;

/// Buttons in the game's mask order (`_DAT_8007B850`): the wire's first
/// button byte high, its second low.
pub mod btn {
    pub const SELECT: u16 = 0x0100;
    pub const START: u16 = 0x0800;
    pub const UP: u16 = 0x1000;
    pub const RIGHT: u16 = 0x2000;
    pub const DOWN: u16 = 0x4000;
    pub const LEFT: u16 = 0x8000;
    pub const L2: u16 = 0x0001;
    pub const R2: u16 = 0x0002;
    pub const L1: u16 = 0x0004;
    pub const R1: u16 = 0x0008;
    pub const TRIANGLE: u16 = 0x0010;
    pub const CIRCLE: u16 = 0x0020;
    pub const CROSS: u16 = 0x0040;
    pub const SQUARE: u16 = 0x0080;
}

/// A pad script: the buttons held at each vsync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadScript {
    /// Nothing held.
    None,
    /// Idle, then a walk round a square with a Cross tap every 30 vsyncs
    /// (talk, examine, advance a line).
    Field,
    /// Cross tapped every 16 vsyncs, with a Left / Right / Down tap between
    /// (pick a command, a target, an art).
    Battle,
    /// Down, Cross, Right and Circle taps in turn (move a cursor, open and
    /// back out of a page).
    Menu,
    /// Cross tapped every 20 vsyncs.
    Advance,
    /// Start and Cross tapped in turn every 30 vsyncs: through the logos
    /// and the title's first item (New Game) into the opening. On the title
    /// menu with the cursor on Continue the tap is an Up instead
    /// (`steer_to_new_game`).
    NewGame,
    /// Cross tapped every 20 vsyncs, steered into a load: Continue on the
    /// title menu, then Yes on the load prompt (`steer_to_continue`). Run
    /// with a card holding a save (`--card`).
    Continue,
}

impl PadScript {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "none" => Self::None,
            "field" => Self::Field,
            "battle" => Self::Battle,
            "menu" => Self::Menu,
            "advance" => Self::Advance,
            "newgame" => Self::NewGame,
            "continue" => Self::Continue,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Field => "field",
            Self::Battle => "battle",
            Self::Menu => "menu",
            Self::Advance => "advance",
            Self::NewGame => "newgame",
            Self::Continue => "continue",
        }
    }

    /// The script a scenario's `phase` takes by default.
    pub fn for_phase(phase: &str) -> Self {
        match phase {
            "field" | "world_map" => Self::Field,
            "battle" => Self::Battle,
            "menu" | "shop" | "save" | "title" | "boot" => Self::Menu,
            _ => Self::Advance,
        }
    }

    /// The buttons held at vsync `v` of the run. The first 60 vsyncs hold
    /// nothing, so a run opens on what the state does unattended.
    pub fn held(self, v: u64) -> u16 {
        use btn::*;
        if v < 60 {
            return 0;
        }
        let v = v - 60;
        let tap = |period: u64, len: u64| v % period < len;
        match self {
            Self::None => 0,
            Self::Field => {
                let walk = [UP, RIGHT, DOWN, LEFT][((v / 60) % 4) as usize];
                walk | if tap(30, 2) { CROSS } else { 0 }
            }
            Self::Battle => {
                if tap(16, 2) {
                    CROSS
                } else if v % 16 == 8 {
                    [LEFT, RIGHT, DOWN, UP][((v / 16) % 4) as usize]
                } else {
                    0
                }
            }
            Self::Menu => {
                if v % 12 < 2 {
                    [DOWN, CROSS, RIGHT, DOWN, CIRCLE][((v / 12) % 5) as usize]
                } else {
                    0
                }
            }
            Self::Advance | Self::Continue => {
                if tap(20, 2) {
                    CROSS
                } else {
                    0
                }
            }
            Self::NewGame => {
                if tap(30, 2) {
                    if (v / 30).is_multiple_of(2) {
                        START
                    } else {
                        CROSS
                    }
                } else {
                    0
                }
            }
        }
    }
}

/// Why a census run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// It took the vsyncs it was asked for.
    Done,
    /// A frame ran past its budget without reaching the next frame: a wait
    /// on something the interpreter does not answer (the CD-ROM, mostly).
    Stalled { pc: u32 },
    /// The interpreter stopped on an instruction or access.
    Stopped(Stop),
}

impl End {
    pub fn label(&self) -> String {
        match self {
            Self::Done => "done".into(),
            Self::Stalled { pc } => format!("stalled@{pc:08x}"),
            Self::Stopped(s) => format!("{s:x?}").replace(' ', ""),
        }
    }
}

/// One state's census.
#[derive(Debug, Clone)]
pub struct Census {
    pub vsyncs: u64,
    /// Game frames completed (arrivals at [`MASTER_TICK`]).
    pub frames: u64,
    pub instructions: u64,
    pub end: End,
    /// `(entry, image hash) -> calls`.
    pub hits: HashMap<(u32, u64), u64>,
    /// With a disc: the sectors the drive delivered and the commands it
    /// took.
    pub cd_sectors: u64,
    pub cd_commands: u64,
    /// Jumps through a register other than `ra` - a jump table's dispatch
    /// into one of its arms, mostly - as `(site, target, target image
    /// hash) -> times`. A dispatcher's leaves are entries no call reaches.
    pub jumps: HashMap<(u32, u32, u64), u64>,
    /// `jalr` call sites: `(site, target) -> calls`, the caller of each
    /// routine reached through a pointer.
    pub pointer_calls: HashMap<(u32, u32), u64>,
}

/// Instructions a frame may run before it counts as stalled: about a
/// hundred vsyncs' worth, past any frame a retail state takes.
const FRAME_BUDGET: u64 = 100 * PCSX_CYCLES_PER_VBLANK / 2;
/// With a drive a frame may hold a whole scene load (a few hundred sectors
/// at 150 a second): about twenty seconds' worth.
const LOAD_BUDGET: u64 = 1200 * PCSX_CYCLES_PER_VBLANK / 2;

/// DMA channels' `CHCR` registers: channel `n` at `+0x10 * n`.
const DMA_CHCR: u32 = 0x1F80_1088;

/// The vblanks from `state` to each of the first `count` entries of the
/// field mode's per-frame handler (`0x80025EEC`, one a game frame), run as
/// [`run`] runs a state: interrupts taken, the CD-ROM answered from `disc`
/// when given, no pad. A state saved at phase `0` of its frame opens its next
/// pass `step` vsyncs in unless that frame's work outlasts it; this reads
/// where retail's first passes land without a model of either. `None` where
/// the run stalls first.
pub fn first_passes(
    state: &PcsxState,
    count: usize,
    disc: Option<&std::path::Path>,
) -> Vec<Option<u64>> {
    let mut runner = FrameRunner::with_routines(state, &[]);
    runner.take_interrupts();
    let cpu = &mut runner.cpu;
    for ch in 0..7 {
        let top = DMA_CHCR + 0x10 * ch + 3;
        let v = cpu.mem.rd8(top);
        cpu.mem.wr8(top, v & !0x11);
    }
    if let Some(path) = disc
        && let Ok(mut d) = cdrom::Drive::open(path)
    {
        d.resume(&state.cdrom, cpu.mem.clock);
        cpu.mem.cd = Some(Box::new(d));
    }
    cpu.mem.stand_ins = true;
    let start = cpu.vblanks;
    let mut pc = state.pc;
    let mut out = Vec::new();
    for _ in 0..count {
        let stop = cpu.resume(pc, crate::frame_runner::FRAME_HANDLER, 1, LOAD_BUDGET);
        if !matches!(stop, Stop::Returned) {
            out.push(None);
            break;
        }
        out.push(Some(cpu.vblanks - start));
        pc = crate::frame_runner::FRAME_HANDLER;
        // Step off the entry so the next resume runs to the next frame's.
        let stop = cpu.resume(pc, crate::frame_runner::FRAME_HANDLER + 4, 1, LOAD_BUDGET);
        if !matches!(stop, Stop::Returned) {
            break;
        }
        pc = crate::frame_runner::FRAME_HANDLER + 4;
    }
    out
}

/// Run `state` for `vsyncs` vsyncs under `pad`. With `disc` (a raw `.bin`)
/// a [`cdrom::Drive`] answers the game's CD-ROM commands from it, taken up
/// where the state left the drive, so a load completes instead of stalling
/// the run.
pub fn run(
    state: &PcsxState,
    vsyncs: u64,
    pad: PadScript,
    disc: Option<&std::path::Path>,
    card: Option<Vec<u8>>,
) -> Census {
    let mut runner = FrameRunner::with_routines(state, &[]);
    runner.take_interrupts();
    let cpu = &mut runner.cpu;
    // Every DMA transfer completes at once here, so one the state saved in
    // flight (a GPU list mid-send) is done: its busy bit drops, or a
    // `DrawSync` would wait on it for ever.
    for ch in 0..7 {
        let top = DMA_CHCR + 0x10 * ch + 3;
        let v = cpu.mem.rd8(top);
        cpu.mem.wr8(top, v & !0x11);
    }
    if let Some(path) = disc
        && let Ok(mut d) = cdrom::Drive::open(path)
    {
        d.resume(&state.cdrom, cpu.mem.clock);
        cpu.mem.cd = Some(Box::new(d));
    }
    // The SPU, the SPU DMA's interrupt and the interlaced field bit
    // (`Memory::stand_ins`): libspu's transfers and an interlaced `VSync`
    // would wait on them for ever.
    cpu.mem.stand_ins = true;
    let budget = if cpu.mem.cd.is_some() {
        LOAD_BUDGET
    } else {
        FRAME_BUDGET
    };
    // The memory card (`memcard`): with a card image the BIOS's card calls
    // answer from it, so the title's Continue and the save screens leave
    // their card check; without one the BIOS times out as with no card.
    if let Some(image) = card {
        crate::memcard::CardStandIn::in_port_1(image).install(cpu);
    }
    let held = Rc::new(Cell::new(0u16));
    let h = held.clone();
    cpu.probe(PAD_READER, move |_, m, _| write_pad(m, h.get()));
    let mut census = Census {
        vsyncs: 0,
        frames: 0,
        instructions: 0,
        end: End::Done,
        hits: HashMap::new(),
        cd_sectors: 0,
        cd_commands: 0,
        jumps: HashMap::new(),
        pointer_calls: HashMap::new(),
    };
    cpu.jumps = Some(Vec::new());
    cpu.pointer_calls = Some(Vec::new());
    let cov = branch_cov::enabled();
    let mut noted: std::collections::HashSet<(u32, u64)> = Default::default();
    let start_vblanks = cpu.vblanks;
    let mut pc = state.pc;
    loop {
        let v = cpu.vblanks - start_vblanks;
        held.set(pad.held(v));
        if pad == PadScript::NewGame {
            held.set(steer_to_new_game(&mut cpu.mem, held.get()));
        }
        if pad == PadScript::Continue {
            held.set(steer_to_continue(&mut cpu.mem, held.get()));
        }
        write_pad(&mut cpu.mem, held.get());
        let stop = cpu.resume(pc, MASTER_TICK, 1, budget);
        census.instructions += cpu.steps;
        let stalled = !matches!(stop, Stop::Returned);
        if stalled && std::env::var_os("PSX_RETAIL_EXEC_CENSUS_TAIL").is_some() {
            eprintln!("census: stop {stop:x?}, tail {}", call_tail(&cpu.calls));
            let sp = cpu.regs.r[crate::SP];
            let mut chain = vec![format!("ra={:08X}", cpu.regs.r[crate::RA])];
            for i in 0..0x200u32 {
                let w = cpu.mem.rd32(sp.wrapping_add(4 * i));
                if (0x8001_0000..0x8020_0000).contains(&w) && w & 3 == 0 {
                    let site = w.wrapping_sub(8);
                    let ins = cpu.mem.rd32(site);
                    if ins >> 26 == 3 {
                        chain.push(format!(
                            "{site:08X}->{:08X}",
                            0x8000_0000 | ((ins & 0x03FF_FFFF) << 2)
                        ));
                    } else if ins & 0xFC1F_003F == 0x0000_0009 {
                        chain.push(format!("{site:08X}->jalr"));
                    }
                }
            }
            cpu.mem.bad = None;
            eprintln!("census: stack {}", chain.join(" "));
            let mut first: Vec<u32> = Vec::new();
            for &c in &cpu.calls {
                if !first.contains(&c) {
                    first.push(c);
                }
            }
            eprintln!(
                "census: first calls {}",
                first
                    .iter()
                    .map(|c| format!("{c:08X}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
        drain(cpu, &mut census.hits, &mut noted, cov, stalled);
        drain_jumps(cpu, &mut census, stalled);
        match stop {
            Stop::Returned => {
                pc = MASTER_TICK;
                census.frames += 1;
                census.vsyncs = cpu.vblanks - start_vblanks;
                if census.vsyncs >= vsyncs {
                    break;
                }
            }
            Stop::StepLimit { pc } => {
                census.end = End::Stalled { pc };
                break;
            }
            other => {
                census.end = End::Stopped(other);
                break;
            }
        }
    }
    if let Some(cd) = cpu.mem.cd.as_ref() {
        census.cd_sectors = cd.sectors_read;
        census.cd_commands = cd.commands;
    }
    census
}

/// Fold one frame's register jumps and pointer calls into the census, once
/// each for a stalled frame as [`drain`] does.
fn drain_jumps(cpu: &mut Cpu, census: &mut Census, once: bool) {
    let jumps = cpu.jumps.replace(Vec::new()).unwrap_or_default();
    let mut image: HashMap<u32, u64> = HashMap::new();
    let mut seen: std::collections::HashSet<(u32, u32)> = Default::default();
    for (site, t) in jumps {
        if once && !seen.insert((site, t)) {
            continue;
        }
        let hash = *image.entry(t).or_insert_with(|| {
            let bad = cpu.mem.bad.take();
            let body = cpu.mem.read(t, ledger::BODY_LEN);
            cpu.mem.bad = bad;
            branch_cov::image_hash(&body)
        });
        *census.jumps.entry((site, t, hash)).or_default() += 1;
    }
    seen.clear();
    for (site, t) in cpu.pointer_calls.replace(Vec::new()).unwrap_or_default() {
        if once && !seen.insert((site, t)) {
            continue;
        }
        *census.pointer_calls.entry((site, t)).or_default() += 1;
    }
}

/// The distinct calls a frame made last, newest first.
fn call_tail(calls: &[u32]) -> String {
    let mut tail: Vec<u32> = Vec::new();
    for &c in calls.iter().rev() {
        if !tail.contains(&c) {
            tail.push(c);
        }
        if tail.len() >= 24 {
            break;
        }
    }
    tail.iter()
        .map(|c| format!("{c:08X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The master game-mode word, the title's mode, its menu sub-mode word and
/// the menu's row counter (`docs/subsystems/boot.md`, `engine-title`).
const GAME_MODE: u32 = 0x8007_B83C;
const MODE_TITLE: u16 = 0x17;
const TITLE_SUB_MODE: u32 = 0x801F_0204;
const TITLE_ATTRACT_IDLE: u32 = 0x10;
const TITLE_ROW: u32 = 0x8007_B820;

/// The `newgame` script's one look at the game: a confirm on the title
/// menu with the cursor on Continue (row `1`, where a state saved with a
/// card in the slot rests) becomes an Up, so the next confirm lands on New
/// Game. Continue would take the run into the card check, which the stubbed
/// SIO never answers.
fn steer_to_new_game(m: &mut crate::Memory, held: u16) -> u16 {
    use btn::*;
    if held & (START | CROSS) != 0
        && m.rd16(GAME_MODE) == MODE_TITLE
        && m.rd32(TITLE_SUB_MODE) == TITLE_ATTRACT_IDLE
        && m.rd32(TITLE_ROW) & 1 == 1
    {
        UP
    } else {
        held
    }
}

/// The title's load prompt sub-mode, and its Yes / No cursor
/// (`state[+0x1FC]`, `1` the arm that goes on; `engine-title`'s
/// transitions table).
const TITLE_LOAD_PROMPT: u32 = 0x0E;
const TITLE_PROMPT_CURSOR: u32 = 0x801F_01FC;

/// The `continue` script's look at the game: a confirm on the title menu
/// with the cursor on New Game becomes an Up (onto Continue), and one on the
/// load prompt with the cursor off its going-on row becomes a Down.
fn steer_to_continue(m: &mut crate::Memory, held: u16) -> u16 {
    use btn::*;
    if held & CROSS == 0 || m.rd16(GAME_MODE) != MODE_TITLE {
        return held;
    }
    match m.rd32(TITLE_SUB_MODE) {
        TITLE_ATTRACT_IDLE if m.rd32(TITLE_ROW) & 1 == 0 => UP,
        TITLE_LOAD_PROMPT if m.rd32(TITLE_PROMPT_CURSOR) != 1 => DOWN,
        _ => held,
    }
}

fn write_pad(m: &mut crate::Memory, held: u16) {
    let raw = !held;
    m.wr8(PAD_BUFFER, 0);
    m.wr8(PAD_BUFFER + 1, 0x41);
    m.wr8(PAD_BUFFER + 2, (raw >> 8) as u8);
    m.wr8(PAD_BUFFER + 3, raw as u8);
}

/// Fold one frame's calls into the table. A stalled frame's calls count
/// once per routine: they are mostly the wait's own spin.
fn drain(
    cpu: &mut Cpu,
    hits: &mut HashMap<(u32, u64), u64>,
    noted: &mut std::collections::HashSet<(u32, u64)>,
    cov: bool,
    once: bool,
) {
    let calls = std::mem::take(&mut cpu.calls);
    let mut image: HashMap<u32, u64> = HashMap::new();
    let mut seen: std::collections::HashSet<u32> = Default::default();
    for t in calls {
        if once && !seen.insert(t) {
            continue;
        }
        let hash = *image.entry(t).or_insert_with(|| {
            let bad = cpu.mem.bad.take();
            let body = cpu.mem.read(t, ledger::BODY_LEN);
            cpu.mem.bad = bad;
            branch_cov::image_hash(&body)
        });
        *hits.entry((t, hash)).or_default() += 1;
        if cov && noted.insert((t, hash)) {
            let bad = cpu.mem.bad.take();
            let body = cpu.mem.read(t, ledger::BODY_LEN);
            branch_cov::note_routine(&mut cpu.mem, t, &body);
            cpu.mem.bad = bad;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_script_opens_on_sixty_idle_vsyncs() {
        for s in [
            PadScript::None,
            PadScript::Field,
            PadScript::Battle,
            PadScript::Menu,
            PadScript::Advance,
            PadScript::NewGame,
            PadScript::Continue,
        ] {
            assert!((0..60).all(|v| s.held(v) == 0), "{}", s.name());
            assert_eq!(PadScript::parse(s.name()), Some(s));
        }
    }

    /// On the title menu with the cursor on Continue the confirm becomes an
    /// Up; anywhere else, or on New Game, it stands.
    #[test]
    fn the_newgame_script_steers_off_continue() {
        let mut cpu = crate::Cpu::new();
        let m = &mut cpu.mem;
        m.wr16(GAME_MODE, MODE_TITLE);
        m.wr32(TITLE_SUB_MODE, TITLE_ATTRACT_IDLE);
        m.wr32(TITLE_ROW, 1);
        assert_eq!(steer_to_new_game(m, btn::START), btn::UP);
        assert_eq!(steer_to_new_game(m, 0), 0);
        m.wr32(TITLE_ROW, 2);
        assert_eq!(steer_to_new_game(m, btn::CROSS), btn::CROSS);
        m.wr32(TITLE_ROW, 1);
        m.wr32(TITLE_SUB_MODE, 0x15);
        assert_eq!(steer_to_new_game(m, btn::START), btn::START);
        m.wr32(TITLE_SUB_MODE, TITLE_ATTRACT_IDLE);
        m.wr16(GAME_MODE, 2);
        assert_eq!(steer_to_new_game(m, btn::START), btn::START);
    }

    #[test]
    fn the_field_script_walks_a_square_and_taps_cross() {
        let s = PadScript::Field;
        assert_eq!(s.held(60), btn::UP | btn::CROSS);
        assert_eq!(s.held(62), btn::UP);
        assert_eq!(s.held(120 + 5), btn::RIGHT);
        assert_eq!(s.held(240 + 5), btn::LEFT);
    }

    #[test]
    fn a_phase_picks_its_script() {
        assert_eq!(PadScript::for_phase("battle"), PadScript::Battle);
        assert_eq!(PadScript::for_phase("world_map"), PadScript::Field);
        assert_eq!(PadScript::for_phase("menu"), PadScript::Menu);
        assert_eq!(PadScript::for_phase("cutscene"), PadScript::Advance);
    }

    #[test]
    fn the_pad_buffer_is_active_low() {
        let mut m = crate::Memory::default();
        write_pad(&mut m, btn::CROSS | btn::UP);
        assert_eq!(m.rd8(PAD_BUFFER), 0);
        assert_eq!(m.rd8(PAD_BUFFER + 1), 0x41);
        // The packer's mask is `!((b2 << 8) | b3)`.
        let b2 = u16::from(m.rd8(PAD_BUFFER + 2));
        let b3 = u16::from(m.rd8(PAD_BUFFER + 3));
        assert_eq!(!((b2 << 8) | b3), btn::CROSS | btn::UP);
    }
}

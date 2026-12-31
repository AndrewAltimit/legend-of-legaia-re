//! `retail-exec`: run retail code in the R3000 interpreter off a save state.

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use psx_retail_exec::PCSX_CYCLES_PER_HBLANK;
use psx_retail_exec::frame_runner::{FIELD_ROUTINES, FrameRunner, Routine};
use psx_retail_exec::pcsx_state::PcsxState;
use std::path::PathBuf;

#[derive(Parser)]
#[command(about = "Run retail code in the R3000 interpreter off a save state")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Break the first whole frame's field passes into their repeated units
    /// (loop iterations by path, dispatcher draws and groups, prim-leaf
    /// iterations by kind and outcome), each with its count and its
    /// PCSX-Redux cycles: `pass,unit,count,cycles,cycles_per_unit`.
    FieldUnits(UnitsArgs),
    /// Every entry the field actor render lists walk on the first whole
    /// frame: record, draw kind, flags, origin, view depth, and the
    /// dispatcher draws, groups, primitives and cycles its drawing ran.
    ActorDraws(UnitsArgs),
    /// Every entry the field actor tick passes walk on the first whole
    /// frame: record, tick handler, draw kind, sub-mode, flags and the
    /// cycles its tick ran.
    ActorTicks(UnitsArgs),
    /// Every arrival at one of the named addresses on the first whole frame
    /// (after `--skip`), in order: `pc,clock`. The cost of a routine's path
    /// is the difference between two arrivals on it.
    Marks {
        #[command(flatten)]
        units: UnitsArgs,
        /// The addresses, hex, comma-separated.
        #[arg(long)]
        pcs: String,
    },
    /// The CPU time the frame in progress still has to run at the state, up to
    /// its own cost read (`0x800174CC`), interrupts out: `pc,clock,hblanks`.
    /// Two states inside one frame give the share of the time between them
    /// that went to its own code.
    Remaining {
        #[command(flatten)]
        state: StateArg,
    },
    /// One actor's render-list iteration on the first whole frame (after
    /// `--skip`), broken into the actor pass's units:
    /// `unit,count,cycles,cycles_per_unit`.
    ActorUnits {
        #[command(flatten)]
        units: UnitsArgs,
        /// The actor record, hex.
        #[arg(long)]
        actor: String,
        /// Which of the actor's list entries (`0` the first).
        #[arg(long, default_value_t = 0)]
        entry: usize,
    },
    /// Print where a PCSX-Redux state's CPU stood and the interrupt and
    /// counter registers it saved.
    StateInfo {
        #[command(flatten)]
        state: StateArg,
    },
    /// Resume a PCSX-Redux state (field or battle: both run the per-frame
    /// handler 0x80025EEC) and price each frame's routines on PCSX-Redux's
    /// scale (2 cycles an instruction, 1 a data access): calls,
    /// instructions, accesses by region, cycles, hblanks and the primitives
    /// each linked into the frame's ordering table.
    #[command(alias = "field-frame")]
    FrameCost {
        #[command(flatten)]
        state: StateArg,
        /// Whole frames to run after the state's frame in progress.
        #[arg(long, default_value_t = 4)]
        frames: usize,
        /// Take the vblank interrupt (kernel dispatch and libetc callbacks;
        /// the SIO pad exchange returns at once).
        #[arg(long)]
        interrupts: bool,
        /// With `--interrupts`: charge each vertical blank the pad exchange
        /// PCSX-Redux answers (`FrameRunner::answer_pad_exchange`).
        #[arg(long)]
        pad_exchange: bool,
        /// With `--interrupts`: time the GPU's DMA as PCSX-Redux does and take
        /// its interrupt (`Memory::gpu_dma`, as `battle-cost --mode dma`).
        #[arg(long)]
        gpu_dma: bool,
        /// With `--interrupts`: list each interrupt a frame took, as its bits
        /// in `I_STAT`, where it landed and how long it ran (hblanks from the
        /// frame handler's entry), up to the pacer's own `VSync(1)`.
        #[arg(long)]
        irqs: bool,
        /// One CSV row per routine per frame instead of the table.
        #[arg(long)]
        csv: bool,
        /// Also list every call of a listed routine with its own cost.
        #[arg(long)]
        calls: bool,
        /// Write `pc,hits,accesses` for every instruction run inside this
        /// routine (hex entry) on the first frame to `--hist-out`.
        #[arg(long)]
        hist: Option<String>,
        #[arg(long, default_value = "hist.csv")]
        hist_out: PathBuf,
        /// Log every arrival at these addresses (hex, comma separated) on the
        /// first frame, `pc,clock` to `--marks-out`.
        #[arg(long, value_delimiter = ',')]
        marks: Vec<String>,
        #[arg(long, default_value = "marks.csv")]
        marks_out: PathBuf,
        /// The register each mark records beside the clock.
        #[arg(long, default_value_t = 9)]
        mark_reg: usize,
        /// More routines to price (hex entries, comma separated), beside the
        /// field passes.
        #[arg(long, value_delimiter = ',')]
        funcs: Vec<String>,
        /// RAM words (hex, comma separated) printed at each frame's end,
        /// `name=ADDR` or `ADDR`, read as `u32` (`ADDR:u8` / `ADDR:s16`
        /// for a narrower kind).
        #[arg(long, value_delimiter = ',')]
        watch: Vec<String>,
        /// RAM halfwords written once the state's frame in progress has
        /// run out, `ADDR=VALUE` (hex) or `*PTR+OFF=VALUE` (the word at
        /// `PTR` plus `OFF`): a what-if on a retail state, such as raising
        /// an actor's `+0x42` (`*8007C364+42=1`, the player). Probe only.
        #[arg(long, value_delimiter = ',')]
        poke: Vec<String>,
    },
    /// Execution census: resume each named state for `--vsyncs` vsyncs
    /// (vblank interrupt taken, pad scripted) and append every routine entry
    /// it executed, `(entry, image hash) -> calls`, to `--out` (see
    /// `census` and `docs/tooling/execution-census.md`).
    /// The vblanks from a state to each of the first frame-handler entries
    /// (`0x80025EEC`), interrupts taken and the CD-ROM answered from the disc:
    /// where retail's first game frames open after the save.
    FirstPasses {
        #[command(flatten)]
        state: StateArg,
        #[arg(long, default_value_t = 6)]
        count: usize,
        /// Answer the game's CD-ROM from this raw disc image
        /// (`LEGAIA_DISC_BIN` by default).
        #[arg(long)]
        disc: Option<PathBuf>,
    },
    /// Run whole frames off a state and list every primitive the last
    /// frame linked into its ordering table, far bucket first (the order
    /// `DrawOTag` draws them): `bucket,addr,words,cmd,semi,abr,x0,y0,..`.
    OtDump {
        #[command(flatten)]
        state: StateArg,
        /// Whole frames to run after the state's frame in progress.
        #[arg(long, default_value_t = 1)]
        frames: usize,
    },
    Census {
        /// Labels in `scripts/scenarios.toml` with a PCSX-Redux state.
        #[arg(long, value_delimiter = ',')]
        scenario: Vec<String>,
        /// Read the labels, one per line (`label` or `label<TAB>pad`), from
        /// this file.
        #[arg(long)]
        list: Option<PathBuf>,
        #[arg(long, default_value = "scripts/scenarios.toml")]
        manifest: PathBuf,
        #[arg(long, default_value_t = 300)]
        vsyncs: u64,
        /// `auto` (by the scenario's phase), `none`, `field`, `battle`,
        /// `menu` or `advance`.
        #[arg(long, default_value = "auto")]
        pad: String,
        /// The census table, appended to.
        #[arg(long)]
        out: PathBuf,
        /// Answer the game's CD-ROM from this raw disc image
        /// (`LEGAIA_DISC_BIN` by default); without one a load stalls the
        /// run.
        #[arg(long)]
        disc: Option<PathBuf>,
        /// Run with no CD-ROM drive even when a disc is given.
        #[arg(long)]
        no_cd: bool,
        /// The memory card in port 1: `blank` (a formatted card, the
        /// default), `none` (the BIOS's own timeout, as with no card), or a
        /// 128 KiB card image to read (never written back).
        #[arg(long, default_value = "blank")]
        card: String,
    },
    /// Price a battle frame by unit (see `battle_cost`).
    BattleCost {
        #[command(flatten)]
        state: StateArg,
        /// Whole frames to run after the state's frame in progress.
        #[arg(long, default_value_t = 2)]
        frames: usize,
        /// `parts` (every unit of each frame, its own cycles), `reached`
        /// (every routine a frame reaches, inclusive), `series` (those per
        /// frame with the pool's live children), `walker`, `prims`,
        /// `groups`, `groupcsv`, `bodies`, `builds`, `nodes`, `spans`; `console`
        /// (each pass's CPU window on PCSX-Redux's clock and a console's) and
        /// `irq` (the same with the vblank interrupt taken, each interrupt's
        /// cycles and the calls it reached) and `dma` (`irq` with the GPU's
        /// DMA timed and raising its interrupt, `Memory::gpu_dma`).
        #[arg(long, default_value = "reached")]
        mode: String,
        /// `parts`, `irq`, `dma`: the frame step each frame runs on, comma separated, in
        /// place of the runner's own (a recording's steps from the state's
        /// first whole frame on).
        #[arg(long, value_delimiter = ',')]
        steps: Vec<u8>,
        /// `irq`, `dma`: charge each vertical blank the pad exchange
        /// PCSX-Redux answers (`FrameRunner::answer_pad_exchange`).
        #[arg(long)]
        pad_exchange: bool,
        /// `irq`: answer the CD-ROM from `LEGAIA_DISC_BIN`, each command this
        /// many cycles after it is written, so a pass that waits out its own
        /// commands or a sound bank's install (a battle end's) runs to its
        /// end.
        #[arg(long)]
        cd_ack: Option<u64>,
    },
}

#[derive(clap::Args)]
struct UnitsArgs {
    #[command(flatten)]
    state: StateArg,
    /// Whole frames to run first (`actor-draws`, `actor-ticks`): the rows
    /// are the frame after them.
    #[arg(long, default_value_t = 0)]
    skip: u32,
}

#[derive(clap::Args)]
struct StateArg {
    /// A `.sstate` file.
    #[arg(long, conflicts_with = "scenario")]
    state: Option<PathBuf>,
    /// A label in `scripts/scenarios.toml` with a PCSX-Redux state
    /// (its `backup_fingerprint` under `saves/library/pcsx-redux/`).
    #[arg(long)]
    scenario: Option<String>,
    /// The manifest to resolve `--scenario` against.
    #[arg(long, default_value = "scripts/scenarios.toml")]
    manifest: PathBuf,
    /// A raw RAM + scratchpad image of a battle frame (another emulator's
    /// film) to stand on the state's registers, taken while the CPU waits in
    /// the frame end's `VSync(n)` (`PcsxState::seat_frame_image`).
    #[arg(long)]
    frame_image: Option<PathBuf>,
    /// Price everything on the console clock (`console_clock`, Mednafen's CPU
    /// model) instead of PCSX-Redux's.
    #[arg(long)]
    console_clock: bool,
    /// Price what PCSX-Redux's recompiler charges (`recompiler_clock`), the
    /// core the films are recorded on, instead of its interpreter's scale.
    #[arg(long)]
    recompiler_clock: bool,
}

impl StateArg {
    fn path(&self) -> Result<PathBuf> {
        if let Some(p) = &self.state {
            return Ok(p.clone());
        }
        let Some(label) = &self.scenario else {
            bail!("give --state or --scenario");
        };
        let m = psx_ram_image::ScenarioManifest::from_path(&self.manifest)?;
        let s = m
            .scenarios
            .iter()
            .find(|s| &s.label == label)
            .with_context(|| format!("no scenario {label}"))?;
        if let Some(fp) = &s.backup_fingerprint {
            let p = PathBuf::from(format!("saves/library/pcsx-redux/{fp}.sstate"));
            if p.exists() {
                return Ok(p);
            }
        }
        s.pcsx_redux_sstate
            .clone()
            .with_context(|| format!("{label} has no PCSX-Redux state"))
    }
    fn load(&self) -> Result<PcsxState> {
        let p = self.path()?;
        let mut s = PcsxState::from_path(&p)?;
        if let Some(img) = &self.frame_image {
            let b = std::fs::read(img).with_context(|| format!("reading {}", img.display()))?;
            s.seat_frame_image(&b)?;
        }
        s.console_clock = self.console_clock;
        s.recompiler_clock = self.recompiler_clock;
        Ok(s)
    }
}

fn main() -> Result<()> {
    match Cli::parse().cmd {
        Cmd::OtDump { state, frames } => {
            let s = state.load()?;
            let mut run = FrameRunner::new(&s);
            run.settle()?;
            for _ in 0..frames {
                run.frame()?;
            }
            print!(
                "{}",
                psx_retail_exec::frame_runner::ot_dump(&mut run.cpu.mem)
            );
        }
        Cmd::Census {
            scenario,
            list,
            manifest,
            vsyncs,
            pad,
            out,
            disc,
            no_cd,
            card,
        } => census(
            scenario,
            list,
            &manifest,
            vsyncs,
            &pad,
            &out,
            disc.or_else(|| std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from))
                .filter(|_| !no_cd),
            &card,
        )?,
        Cmd::FirstPasses { state, count, disc } => {
            let s = state.load()?;
            let disc = disc.or_else(|| std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from));
            let v = psx_retail_exec::census::first_passes(&s, count, disc.as_deref());
            let ram = |va: u32| s.ram[(va & 0x1F_FFFF) as usize];
            let rd32 =
                |va: u32| u32::from_le_bytes([ram(va), ram(va + 1), ram(va + 2), ram(va + 3)]);
            println!(
                "phase {} step {} first passes {}",
                rd32(0x8007_A894).wrapping_sub(rd32(0x8007_97D4)),
                s.hardware.get(0x393).copied().unwrap_or(0),
                v.iter()
                    .map(|x| x.map_or("stall".into(), |n| n.to_string()))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
        Cmd::ActorTicks(a) => {
            let s = a.state.load()?;
            println!("actor,handler,kind,submode,flags,cycles");
            for t in psx_retail_exec::field_units::actor_ticks_after(&s, a.skip)? {
                println!(
                    "{:08X},{:08X},{},{},{:08X},{}",
                    t.actor, t.handler, t.kind, t.submode, t.flags, t.cycles
                );
            }
        }
        Cmd::Marks { units, pcs } => {
            let s = units.state.load()?;
            let pcs = pcs
                .split(',')
                .map(|p| u32::from_str_radix(p.trim().trim_start_matches("0x"), 16))
                .collect::<Result<Vec<_>, _>>()?;
            println!("pc,clock");
            for (pc, clock) in psx_retail_exec::field_units::marks_after(&s, units.skip, &pcs)? {
                println!("{pc:08X},{clock}");
            }
        }
        Cmd::Remaining { state } => {
            let s = state.load()?;
            let mut run = FrameRunner::with_routines(&s, &[]);
            let from = run.cpu.mem.clock;
            if run.cpu.resume(s.pc, 0x8001_74CC, 1, run.budget) != psx_retail_exec::Stop::Returned {
                bail!("remaining: the frame never reads its cost");
            }
            let left = run.cpu.mem.clock - from;
            println!("pc,clock,hblanks");
            println!(
                "{:08X},{left},{:.2}",
                s.pc,
                left as f64 / PCSX_CYCLES_PER_HBLANK
            );
        }
        Cmd::ActorDraws(a) => {
            let s = a.state.load()?;
            println!(
                "actor,kind,flags,flags52,x,y,z,depth,draws,groups,prims,cycles,view_x,view_y,morph_vertices,colour"
            );
            for d in psx_retail_exec::field_units::actor_draws_after(&s, a.skip)? {
                println!(
                    "{:08X},{},{:08X},{:04X},{},{},{},{},{},{},{},{},{},{},{},{:08X}",
                    d.actor,
                    d.kind,
                    d.flags,
                    d.flags52,
                    d.pos[0],
                    d.pos[1],
                    d.pos[2],
                    d.depth,
                    d.draws,
                    d.groups,
                    d.prims,
                    d.cycles,
                    d.view[0],
                    d.view[1],
                    d.morph_vertices,
                    d.colour
                );
            }
        }
        Cmd::ActorUnits {
            units,
            actor,
            entry,
        } => {
            let s = units.state.load()?;
            let a = u32::from_str_radix(actor.trim_start_matches("0x"), 16)?;
            let pu = psx_retail_exec::field_units::actor_units_after(&s, units.skip, a, entry)?;
            println!("unit,count,cycles,cycles_per_unit");
            println!("total,1,{},", pu.total);
            for (u, (n, c)) in &pu.units {
                let per = if *n > 0 { *c as f64 / *n as f64 } else { 0.0 };
                println!("{u},{n},{c},{per:.1}");
            }
        }
        Cmd::FieldUnits(a) => {
            let s = a.state.load()?;
            println!("pass,unit,count,cycles,cycles_per_unit");
            for (p, pu) in psx_retail_exec::field_units::field_units(&s)? {
                println!("{p},total,{},{},", pu.calls, pu.total);
                for (u, (n, c)) in &pu.units {
                    let per = if *n > 0 { *c as f64 / *n as f64 } else { 0.0 };
                    println!("{p},{u},{n},{c},{per:.1}");
                }
            }
        }
        Cmd::StateInfo { state } => {
            let s = state.load()?;
            let h = |o: usize| {
                u32::from_le_bytes([
                    s.hardware[o],
                    s.hardware[o + 1],
                    s.hardware[o + 2],
                    s.hardware[o + 3],
                ])
            };
            println!(
                "pc {:08X} in_isr {} ra {:08X} sp {:08X} mode {:#x} epc {:08X} sr {:08X}",
                s.pc,
                s.in_isr,
                s.gpr[31],
                s.gpr[29],
                s.u32_at(0x8007_B83C) & 0xFFFF,
                s.cp0[14],
                s.cp0[12]
            );
            println!(
                "I_STAT {:08X} I_MASK {:08X} rcnt1 {:08X} GPUSTAT {:08X}",
                h(0x1070),
                h(0x1074),
                h(0x1110),
                h(0x1814)
            );
        }
        Cmd::BattleCost {
            state,
            frames,
            mode,
            steps,
            pad_exchange,
            cd_ack,
        } => battle_cost(&state.load()?, frames, &mode, &steps, pad_exchange, cd_ack)?,
        Cmd::FrameCost {
            state,
            frames,
            csv,
            interrupts,
            pad_exchange,
            gpu_dma,
            irqs,
            calls,
            funcs,
            hist,
            hist_out,
            marks,
            marks_out,
            mark_reg,
            watch,
            poke,
        } => {
            let watch = parse_watch(&watch)?;
            let s = state.load()?;
            let extra: Vec<Routine> = funcs
                .iter()
                .map(|h| u32::from_str_radix(h.trim_start_matches("0x"), 16))
                .collect::<Result<Vec<u32>, _>>()?
                .into_iter()
                .filter(|va| !FIELD_ROUTINES.iter().any(|r| r.va == *va))
                .map(|va| Routine {
                    va,
                    name: "(asked)",
                })
                .collect();
            let routines: Vec<Routine> = FIELD_ROUTINES.iter().copied().chain(extra).collect();
            let hist_va = hist
                .map(|h| u32::from_str_radix(h.trim_start_matches("0x"), 16))
                .transpose()?;
            let mut routines = routines;
            if let Some(va) = hist_va
                && !routines.iter().any(|r| r.va == va)
            {
                routines.push(Routine { va, name: "(hist)" });
            }
            let mut run = FrameRunner::with_routines(&s, &routines);
            if interrupts {
                run.take_interrupts();
                if pad_exchange {
                    run.answer_pad_exchange();
                }
                run.cpu.mem.gpu_dma = gpu_dma;
            }
            run.settle()?;
            for spec in &poke {
                apply_poke(&mut run.cpu.mem, spec)?;
            }
            run.cpu.hist_within = hist_va;
            run.cpu.mark_reg = mark_reg;
            for m in &marks {
                run.cpu
                    .marks
                    .insert(u32::from_str_radix(m.trim_start_matches("0x"), 16)?);
            }
            if csv {
                println!(
                    "frame,ring,step,func,name,calls,steps,ram,scratch,io,bios,cycles,hblanks,linked"
                );
            }
            for f in 0..frames {
                run.cpu.irq_log.clear();
                let opened = run.cpu.mem.clock;
                let fc = run.frame()?;
                if irqs {
                    let raw = run.cpu.mem.rd32(0x8007_B6C4);
                    println!("{}", irq_line(f, &run, opened, raw));
                }
                if f == 0 && !run.cpu.marks.is_empty() {
                    let mut out = String::from("pc,clock,reg\n");
                    for (pc, c, r) in &run.cpu.mark_log {
                        out.push_str(&format!("{pc:08X},{c},{r:08X}\n"));
                    }
                    std::fs::write(&marks_out, out)?;
                    run.cpu.marks.clear();
                }
                if f == 0 && hist_va.is_some() {
                    let mut rows: Vec<_> = run.cpu.hist.iter().map(|(k, v)| (*k, *v)).collect();
                    rows.sort();
                    let mut out = String::from("pc,hits,accesses\n");
                    for (pc, (h, a)) in rows {
                        out.push_str(&format!("{pc:08X},{h},{a}\n"));
                    }
                    std::fs::write(&hist_out, out)?;
                    run.cpu.hist_within = None;
                }
                if !csv {
                    println!(
                        "frame {f}: {:.1} hb ({} cycles, {} instructions, VSync waits included), ring {} step {}{}",
                        fc.cycles as f64 / PCSX_CYCLES_PER_HBLANK,
                        fc.cycles,
                        fc.steps,
                        fc.ring,
                        fc.step,
                        watch_line(&mut run.cpu.mem, &watch)
                    );
                }
                for row in &fc.rows {
                    let (r, sp) = (row.routine, row.spent);
                    if sp.calls == 0 {
                        continue;
                    }
                    let a = sp.accesses;
                    if csv {
                        println!(
                            "{f},{},{},{:08X},{},{},{},{},{},{},{},{},{:.2},{}",
                            fc.ring,
                            fc.step,
                            r.va,
                            r.name,
                            sp.calls,
                            sp.steps,
                            a.ram,
                            a.scratch,
                            a.io,
                            a.bios,
                            sp.clock,
                            sp.hblanks(),
                            row.linked
                        );
                    } else {
                        println!(
                            "  {:08X} {:<20} calls {:>3} instr {:>8} ram {:>7} scratch {:>6} io {:>4} -> {:>8} cycles {:>7.1} hb, {:>5} linked",
                            r.va,
                            r.name,
                            sp.calls,
                            sp.steps,
                            a.ram,
                            a.scratch,
                            a.io,
                            sp.clock,
                            sp.hblanks(),
                            row.linked
                        );
                    }
                }
                if calls {
                    for c in &fc.calls {
                        println!(
                            "  call {:08X} {:>8} cycles {:>7.2} hb, linked {}..{}",
                            c.entry,
                            c.spent.clock,
                            c.spent.hblanks(),
                            c.mark.0,
                            c.mark.1
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

/// The interrupts of one frame that fall inside its measured time, `ring`
/// hblanks from `opened`.
fn irq_line(f: usize, run: &FrameRunner, opened: u64, ring: u32) -> String {
    let hb = |c: u64| c as f64 / PCSX_CYCLES_PER_HBLANK;
    let inside: Vec<_> = run
        .cpu
        .irq_log
        .iter()
        .filter(|i| i.at >= opened && hb(i.at - opened) < f64::from(ring))
        .collect();
    let sum: u64 = inside.iter().map(|i| i.cycles).sum();
    let mut s = format!("irqs {f} ring {ring} n {} sum {:.2}", inside.len(), hb(sum));
    for i in inside {
        s += &format!(" {}@{:.1}:{:.2}", i.bits, hb(i.at - opened), hb(i.cycles));
    }
    s
}

fn battle_cost(
    s: &PcsxState,
    frames: usize,
    mode: &str,
    steps: &[u8],
    pad_exchange: bool,
    cd_ack: Option<u64>,
) -> Result<()> {
    use psx_retail_exec::battle_cost as bc;
    match mode {
        "console" | "irq" | "dma" => {
            // Each pass's CPU window, from the frame end's `VSync(n)` return
            // (`0x800171C8`) to the pass's own `VSync(1)` (`0x800174CC`), on
            // PCSX-Redux's clock and on a console's (`console_clock`),
            // interrupts out. The pass ahead of the first window is run out.
            const OPEN: u32 = psx_retail_exec::pcsx_state::FRAME_END_WAIT;
            const CLOSE: u32 = 0x8001_74CC;
            let irq = mode != "console";
            let mut run = FrameRunner::with_routines(s, &[]);
            if irq {
                run.take_interrupts();
                if pad_exchange {
                    run.answer_pad_exchange();
                }
            }
            run.cpu.mem.gpu_dma = mode == "dma";
            if let (Some(ack), Some(disc)) = (cd_ack, std::env::var_os("LEGAIA_DISC_BIN")) {
                let mut d = psx_retail_exec::cdrom::Drive::open(std::path::Path::new(&disc))?;
                d.set_ack_delay(ack);
                run.cpu.mem.cd = Some(Box::new(d));
                // ... and the SPU's transfers, which a bank's install waits on.
                run.cpu.mem.stand_ins = true;
            }
            // What decides which VRAM moves find the channel idle: the frame
            // driver, each actor's tick and the moves it calls, logged with
            // the clock as each is entered.
            if mode == "dma" {
                run.cpu.marks = [0x8004_6A20, 0x8004_7430, 0x8005_8490]
                    .into_iter()
                    .collect();
            }
            let mut pc = s.pc;
            // A seated frame image already stands where its window opens.
            let lead: &[(u32, &str)] = if pc == OPEN {
                &[]
            } else {
                &[(CLOSE, "close"), (OPEN, "open")]
            };
            for &(halt, what) in lead {
                if run.cpu.resume(pc, halt, 1, run.budget) != psx_retail_exec::Stop::Returned {
                    bail!("console: no {what} window before the first pass");
                }
                pc = halt;
            }
            // The vertical blanks the state's frame in progress still takes
            // ahead of the first window: what seats a sequence read off the
            // state (the score's calcs) against the passes below.
            eprintln!(
                "lead-in blanks: {}",
                run.cpu.irq_log.iter().filter(|i| i.bits & 1 != 0).count()
            );
            run.cpu.console_clock = Some(Box::default());
            println!(
                "pass,state,pcsx_cycles,console_cycles,instructions,ratio,pcsx_hb,console_hb,irqs,irq_hb,irq_each,ring,gpu_dma,calls"
            );
            for f in 0..frames {
                let state = {
                    let m = &mut run.cpu.mem;
                    let ctx = m.rd32(0x8007_BD24);
                    if ctx & 0x1FFF_FFFF < 0x20_0000 && ctx != 0 {
                        m.rd8(ctx + 7)
                    } else {
                        0
                    }
                };
                if let Some(&s) = steps.get(f) {
                    run.cpu.mem.wr8(0x1F80_0393, s);
                }
                let p0 = run.cpu.mem.clock;
                let c0 = run.cpu.console_clock.as_ref().map_or(0, |c| c.cycles);
                run.cpu.irq_log.clear();
                run.cpu.mem.gpu_transfers.clear();
                run.cpu.mark_log.clear();
                if run.cpu.resume(pc, CLOSE, 1, run.budget) != psx_retail_exec::Stop::Returned {
                    bail!("console: pass {f} did not reach its VSync(1)");
                }
                let steps = run.cpu.steps;
                let pcsx = run.cpu.mem.clock - p0;
                let console = run.cpu.console_clock.as_ref().map_or(0, |c| c.cycles) - c0;
                let irqs = run.cpu.irq_log.len();
                // Each GPU transfer of the window: cycles into it, and words.
                let dma: Vec<String> = (run.cpu.mem.gpu_transfers.iter())
                    .filter(|t| t.0 >= p0)
                    .map(|t| format!("{}:{}", t.0 - p0, t.1))
                    .collect();
                // Each marked call of the window: `entry:cycles into it`.
                let calls: Vec<String> = (run.cpu.mark_log.iter())
                    .map(|&(va, at, _)| format!("{va:08X}:{}", at - p0))
                    .collect();
                let irq_cycles: u64 = run.cpu.irq_log.iter().map(|i| i.cycles).sum();
                let each: Vec<String> = run
                    .cpu
                    .irq_log
                    .iter()
                    .map(|i| {
                        let mut c = i.calls.clone();
                        c.sort_unstable();
                        c.dedup();
                        let c: Vec<String> = c.iter().map(|v| format!("{v:X}")).collect();
                        format!(
                            "{}:{:.3}:{}",
                            i.bits,
                            i.cycles as f64 / PCSX_CYCLES_PER_HBLANK,
                            c.join("/")
                        )
                    })
                    .collect();
                if run.cpu.resume(CLOSE, OPEN, 1, run.budget) != psx_retail_exec::Stop::Returned {
                    bail!("console: pass {f} did not reach the next frame end");
                }
                let ring = {
                    let m = &mut run.cpu.mem;
                    let cursor = m.rd32(0x8007_B758);
                    m.rd16(0x8008_4098 + (cursor.wrapping_sub(1) % 16) * 2)
                };
                println!(
                    "{f},{state:#04x},{pcsx},{console},{steps},{:.4},{:.1},{:.1},{irqs},{:.1},{},{ring},{},{}",
                    console as f64 / pcsx.max(1) as f64,
                    pcsx as f64 / PCSX_CYCLES_PER_HBLANK,
                    console as f64 / PCSX_CYCLES_PER_HBLANK,
                    irq_cycles as f64 / PCSX_CYCLES_PER_HBLANK,
                    each.join(" "),
                    dma.join(" "),
                    calls.join(" ")
                );
                pc = OPEN;
            }
        }
        "blanks" => {
            // Every vertical blank from the state on, the ones a pass's wait
            // takes with the ones its window does: the index a sequence of
            // score calcs is read by.
            let mut run = FrameRunner::with_routines(s, &[]);
            run.take_interrupts();
            if pad_exchange {
                run.answer_pad_exchange();
            }
            println!("blank,frame,state,cycles,hblanks");
            let mut n = 0usize;
            let mut pc = s.pc;
            for f in 0..=frames {
                if let Some(&step) = f.checked_sub(1).and_then(|f| steps.get(f)) {
                    run.cpu.mem.wr8(0x1F80_0393, step);
                }
                run.cpu.irq_log.clear();
                let open = psx_retail_exec::pcsx_state::FRAME_END_WAIT;
                if run.cpu.resume(pc, open, 1, run.budget) != psx_retail_exec::Stop::Returned {
                    bail!("blanks: frame {f} did not reach its frame end");
                }
                pc = open;
                let ctx = run.cpu.mem.rd32(0x8007_BD24);
                let state = if ctx & 0x1FFF_FFFF < 0x20_0000 && ctx != 0 {
                    run.cpu.mem.rd8(ctx + 7)
                } else {
                    0
                };
                for i in run.cpu.irq_log.iter().filter(|i| i.bits & 1 != 0) {
                    println!(
                        "{n},{f},{state:#04x},{},{:.2}",
                        i.cycles,
                        i.cycles as f64 / PCSX_CYCLES_PER_HBLANK
                    );
                    n += 1;
                }
            }
        }
        "reached" => {
            for (f, rows) in bc::reached_routines(s, frames)?.iter().enumerate() {
                println!("frame {f}");
                let mut rows = rows.clone();
                rows.sort_by_key(|r| std::cmp::Reverse(r.1.cycles_pcsx()));
                for (va, sp, linked) in rows {
                    println!(
                        "  {va:08X} calls {:>5} {:>9} cycles {:>7.1} hb linked {linked} console {}",
                        sp.calls,
                        sp.cycles_pcsx(),
                        sp.hblanks_pcsx(),
                        sp.console
                    );
                }
            }
        }
        "series" => {
            let vas = bc::reached(s, frames)?;
            let routines: Vec<Routine> = vas.iter().map(|&va| Routine { va, name: "" }).collect();
            let mut run = FrameRunner::with_routines(s, &routines);
            run.settle()?;
            println!("frame,ring,step,children,masters,func,calls,cycles,linked");
            for f in 0..frames {
                let (c, m) = bc::pool_live(&mut run.cpu.mem);
                let fc = run.frame()?;
                for row in fc.rows.iter().filter(|r| r.spent.calls > 0) {
                    println!(
                        "{f},{},{},{c},{m},{:08X},{},{},{}",
                        fc.ring,
                        fc.step,
                        row.routine.va,
                        row.spent.calls,
                        row.spent.cycles_pcsx(),
                        row.linked
                    );
                }
            }
        }
        "groupcsv" => {
            let mut run = bc::BattleRunner::new(s, bc::CONTEXTS)?;
            println!("frame,ctx,leaf,ds,top,prims,linked,cycles");
            for f in 0..frames {
                let bf = run.frame()?;
                for g in &bf.groups {
                    let c = bf.context_of(g.at).map_or(0, |s| s.entry);
                    println!(
                        "{f},{c:08X},{:08X},{},{:02X},{},{},{}",
                        g.leaf,
                        u8::from(g.double_sided),
                        g.word >> 24,
                        g.prims,
                        g.linked,
                        g.cycles
                    );
                }
            }
        }
        "walker" => {
            let mut run = FrameRunner::with_routines(
                s,
                &[Routine {
                    va: bc::walker::ENTRY,
                    name: "walker",
                }],
            );
            run.settle()?;
            let probe = bc::WalkerProbe::arm(&mut run);
            println!("frame,ring,step,walker_cycles,sweeps,visit,cycles,advances");
            for f in 0..frames {
                let fc = run.frame()?;
                let (sweeps, visits) = probe.take();
                let w = fc.of(bc::walker::ENTRY).cycles_pcsx();
                println!("{f},{},{},{w},{sweeps},frame,0,0", fc.ring, fc.step);
                for v in visits {
                    match v {
                        bc::Visit::Step { cycles, advances } => {
                            println!(
                                "{f},{},{},{w},{sweeps},step,{cycles},{advances}",
                                fc.ring, fc.step
                            )
                        }
                        bc::Visit::Draw { cycles } => {
                            println!("{f},{},{},{w},{sweeps},draw,{cycles},0", fc.ring, fc.step)
                        }
                    }
                }
            }
        }
        "primhist" => {
            let mut run = bc::BattleRunner::new(s, bc::CONTEXTS)?;
            let probe = bc::LeafProbe::arm(&mut run.run);
            println!("frame,leaf,fate,cycles,n");
            for f in 0..frames {
                run.frame()?;
                let mut agg: std::collections::BTreeMap<(u32, bc::PrimFate, u64), u64> =
                    Default::default();
                for v in probe.take() {
                    *agg.entry((v.leaf, v.fate, v.cycles)).or_default() += 1;
                }
                for ((leaf, fate, c), n) in agg {
                    println!("{f},{leaf:08X},{fate:?},{c},{n}");
                }
            }
        }
        "prims" => {
            let mut run = bc::BattleRunner::new(s, bc::CONTEXTS)?;
            let probe = bc::LeafProbe::arm(&mut run.run);
            println!("frame,leaf,fate,n,cycles,min,max");
            for f in 0..frames {
                run.frame()?;
                let mut agg: std::collections::BTreeMap<(u32, bc::PrimFate), (u64, u64, u64, u64)> =
                    Default::default();
                for v in probe.take() {
                    let e = agg.entry((v.leaf, v.fate)).or_insert((0, 0, u64::MAX, 0));
                    e.0 += 1;
                    e.1 += v.cycles;
                    e.2 = e.2.min(v.cycles);
                    e.3 = e.3.max(v.cycles);
                }
                for ((leaf, fate), (n, c, lo, hi)) in agg {
                    println!("{f},{leaf:08X},{fate:?},{n},{c},{lo},{hi}");
                }
            }
        }
        "parts" => {
            let mut run = bc::PartRunner::new(s)?;
            println!("frame,ring,step,sweeps,part,n,cycles,extra,children,inclusive,st7");
            for f in 0..frames {
                if let Some(&s) = steps.get(f) {
                    run.force_step(s);
                }
                let fp = run.frame()?;
                let (ring, step) = (fp.ring, fp.step);
                for (p, (n, c)) in &fp.parts {
                    let name = match p {
                        bc::Part::Call(va) => format!("call {va:08X}"),
                        bc::Part::Prim(leaf, fate) => format!("prim {leaf:08X} {fate:?}"),
                        other => format!("{other:?}"),
                    };
                    let extra = match p {
                        bc::Part::ChildOverrun => fp.overrun_advances as i64,
                        // Segments of the shape-0 builds; the other shapes'
                        // builds are counted on their own row below.
                        bc::Part::Call(bc::MESH_BUILDER) => fp
                            .builds
                            .iter()
                            .filter(|b| b.0 == 0)
                            .map(|b| i64::from(b.1))
                            .sum(),
                        bc::Part::Call(va) if *va != 0x8004_8A08 => {
                            fp.linked.get(va).copied().unwrap_or(0)
                        }
                        other => fp.objects.get(other).copied().unwrap_or(0) as i64,
                    };
                    println!(
                        "{f},{ring},{step},{},{name},{n},{c},{extra},{},{},{:#04x}",
                        fp.sweeps,
                        fp.children,
                        fp.inclusive.get(p).copied().unwrap_or(0),
                        fp.state
                    );
                }
                let other = fp.builds.iter().filter(|b| b.0 != 0).count();
                if other > 0 {
                    println!(
                        "{f},{ring},{step},{},mesh builds of other shapes,{other},0,0,{},0",
                        fp.sweeps, fp.children
                    );
                }
            }
        }
        "spans" => {
            let vas = bc::reached(s, frames)?;
            let routines: Vec<Routine> = vas.iter().map(|&va| Routine { va, name: "" }).collect();
            let mut run = bc::BattleRunner::new(s, &routines)?;
            println!("frame,entry,start,end,cycles");
            for f in 0..frames {
                let bf = run.frame()?;
                for sp in &bf.spans {
                    println!(
                        "{f},{:08X},{},{},{}",
                        sp.entry,
                        sp.start,
                        sp.end,
                        sp.spent.cycles_pcsx()
                    );
                }
            }
        }
        "nodes" => {
            println!(
                "frame,what,record,kind,submode,flags,flags52,scale,far,shatter,objects,depth,own,probe,facing,morph,ops"
            );
            for n in bc::list_nodes(s, frames, steps)? {
                println!(
                    "{},{},{:08X},{},{},{:08X},{:04X},{:04X},{},{},{},{},{},{},{},{},{}",
                    n.frame,
                    if n.tick { "tick" } else { "walk" },
                    n.record,
                    n.kind,
                    n.submode,
                    n.flags,
                    n.flags52,
                    n.scale,
                    n.far,
                    n.shatter,
                    n.objects,
                    n.depth,
                    n.cycles,
                    n.probe,
                    n.facing,
                    n.morph,
                    n.ops
                        .iter()
                        .map(|(op, c)| format!("{op:02X}:{c}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                );
            }
        }
        "bodies" => {
            let mut run = bc::BattleRunner::new(s, bc::CONTEXTS)?;
            println!("frame,ring,body,cycles,prims,linked,tmd_calls,tmd_cycles");
            for f in 0..frames {
                let bf = run.frame()?;
                for (i, b) in bf.spans_of(0x8004_8A08).enumerate() {
                    let (mut p, mut l) = (0u64, 0u64);
                    for g in bf.groups.iter().filter(|g| b.holds(g.at)) {
                        p += u64::from(g.prims);
                        l += u64::from(g.linked);
                    }
                    let tmd: Vec<_> = bf
                        .spans_of(0x8002_735C)
                        .filter(|t| b.holds(t.start))
                        .collect();
                    let tc: u64 = tmd.iter().map(|t| t.spent.cycles_pcsx()).sum();
                    println!(
                        "{f},{},{i},{},{p},{l},{},{tc}",
                        bf.cost.ring,
                        b.spent.cycles_pcsx(),
                        tmd.len()
                    );
                }
            }
        }
        "builds" => {
            let mut run = bc::BattleRunner::new(s, bc::CONTEXTS)?;
            let args = std::rc::Rc::new(std::cell::RefCell::new(Vec::<(u64, u32, u32)>::new()));
            let a = args.clone();
            run.run.cpu.probe(bc::MESH_BUILDER, move |r, m, _| {
                a.borrow_mut().push((m.clock, r.r[5], r.r[6]))
            });
            println!("frame,shape,mode,count,cycles");
            for f in 0..frames {
                let bf = run.frame()?;
                let got = std::mem::take(&mut *args.borrow_mut());
                for sp in bf.spans_of(bc::MESH_BUILDER) {
                    if let Some(&(_, mode, packed)) = got.iter().find(|g| g.0 == sp.start) {
                        println!(
                            "{f},{},{mode:#x},{},{}",
                            (mode >> 3) & 0xF,
                            packed & 0xFF,
                            sp.spent.cycles_pcsx()
                        );
                    }
                }
            }
        }
        "drawctx" => {
            // Each body draw `FUN_80048A08`: what its actor holds as the call
            // opens (the branches its own work takes) beside its cycles.
            let mut run = bc::BattleRunner::new(s, bc::CONTEXTS)?;
            type Row = (u64, [i32; 13]);
            let args = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Row>::new()));
            let a = args.clone();
            run.run.cpu.probe(0x8004_8A08, move |r, m, _| {
                let s0 = r.r[4];
                let slot = m.rd16(s0 + 0x5A) as i16;
                let model = m.rd32(s0 + 0x4C);
                let stream = m.rd32(model + 0x88);
                let flags = if (0..3).contains(&slot) {
                    let rec = m.rd32(0x801C_9370 + 4 * slot as u32);
                    i32::from(m.rd16(rec + 0x16E))
                } else {
                    -1
                };
                // The clip-morph lanes (`model + 4`, `+ 8`): lanes, records
                // and vertices `FUN_800495C8` blends and `FUN_80049858`
                // restores.
                let mut morph = [0i32; 3];
                for lane in 1..=2u32 {
                    let p = m.rd32(model + 4 * lane);
                    if p == 0 {
                        continue;
                    }
                    morph[0] += 1;
                    let n = m.rd32(p + 8).min(256);
                    let mut rec = p + 0xC;
                    for _ in 0..n {
                        let count = m.rd32(rec + 8).min(4096);
                        morph[1] += 1;
                        morph[2] += count as i32;
                        rec += count * 8 + 0xC;
                    }
                }
                a.borrow_mut().push((
                    m.clock,
                    [
                        i32::from(slot),
                        i32::from(m.rd16(s0 + 0x42) as i16),
                        i32::from(m.rd16(s0 + 0x72)),
                        i32::from(m.rd16(s0 + 0x6A) as i16),
                        i32::from(m.rd16(s0 + 0x7A) as i16),
                        i32::from(m.rd8(stream)),
                        i32::from(m.rd16(s0 + 0x68)),
                        flags,
                        (m.rd32(s0 + 0x10) >> 23 & 1) as i32,
                        i32::from(m.rd16(s0 + 0x16) as i16),
                        morph[0],
                        morph[1],
                        morph[2],
                    ],
                ))
            });
            println!(
                "frame,start,cycles,ghost,slot,f42,f72,f6a,f7a,objs,cursor,flags,f10,f16,mlanes,mrecs,mverts"
            );
            for f in 0..frames {
                let bf = run.frame()?;
                let got = std::mem::take(&mut *args.borrow_mut());
                for sp in bf.spans_of(0x8004_8A08) {
                    if let Some((_, v)) = got.iter().find(|g| g.0 == sp.start) {
                        let ghost = bf
                            .spans_of(0x8004_9348)
                            .any(|w| w.start <= sp.start && sp.end <= w.end);
                        println!(
                            "{f},{},{},{},{}",
                            sp.start,
                            sp.spent.cycles_pcsx(),
                            u8::from(ghost),
                            v.iter().map(i32::to_string).collect::<Vec<_>>().join(",")
                        );
                    }
                }
            }
        }
        "fates" => {
            // Each primitive's fate by the routine it was drawn under and the
            // call's colour-word top byte.
            let mut run = bc::BattleRunner::new(s, bc::CONTEXTS)?;
            let probe = bc::LeafProbe::arm(&mut run.run);
            println!("frame,ctx,call_top,leaf,linked,off_screen,culled,st7");
            for f in 0..frames {
                let st7 = {
                    let m = &mut run.run.cpu.mem;
                    let ctx = m.rd32(0x8007_BD24);
                    if ctx & 0x1FFF_FFFF < 0x20_0000 && ctx != 0 {
                        m.rd8(ctx + 7)
                    } else {
                        0
                    }
                };
                let bf = run.frame()?;
                let mut agg: std::collections::BTreeMap<(u32, u8, u32), [u64; 3]> =
                    Default::default();
                for v in probe.take() {
                    // A body draw is keyed by its order in the frame.
                    let c = match bf.context_of(v.at) {
                        Some(sp) if sp.entry == 0x8004_8A08 => {
                            0x8004_8A08
                                + bf.spans_of(0x8004_8A08)
                                    .filter(|o| o.start < sp.start)
                                    .count() as u32
                        }
                        Some(sp) => sp.entry,
                        None => 0,
                    };
                    let top = bf
                        .groups
                        .iter()
                        .find(|g| g.at <= v.at && v.at < g.at + g.cycles)
                        .map_or(0xFF, |g| g.call_top);
                    let e = agg.entry((c, top, v.leaf)).or_default();
                    e[match v.fate {
                        bc::PrimFate::Linked => 0,
                        bc::PrimFate::OffScreen => 1,
                        bc::PrimFate::Culled => 2,
                    }] += 1;
                }
                for ((c, top, leaf), e) in agg {
                    println!(
                        "{f},{c:08X},{top:02X},{leaf:08X},{},{},{},{st7}",
                        e[0], e[1], e[2]
                    );
                }
            }
        }
        "groups" => {
            let ctx: Vec<Routine> = bc::CONTEXTS.to_vec();
            let mut run = bc::BattleRunner::new(s, &ctx)?;
            for f in 0..frames {
                let bf = run.frame()?;
                println!(
                    "frame {f}: ring {} step {} groups {}",
                    bf.cost.ring,
                    bf.cost.step,
                    bf.groups.len()
                );
                let mut agg: std::collections::BTreeMap<(u32, u32, bool, u8), [u64; 4]> =
                    Default::default();
                for g in &bf.groups {
                    let c = bf.context_of(g.at).map_or(0, |s| s.entry);
                    let e = agg
                        .entry((c, g.leaf, g.double_sided, g.call_top))
                        .or_default();
                    e[0] += 1;
                    e[1] += u64::from(g.prims);
                    e[2] += u64::from(g.linked);
                    e[3] += g.cycles;
                }
                for ((c, leaf, ds, top), e) in agg {
                    println!(
                        "  ctx {c:08X} leaf {leaf:08X} ds {} top {top:02X} groups {:>3} prims {:>5} linked {:>5} cycles {:>8} ({:.1}/prim)",
                        u8::from(ds),
                        e[0],
                        e[1],
                        e[2],
                        e[3],
                        e[3] as f64 / e[1].max(1) as f64
                    );
                }
                for r in bc::CONTEXTS {
                    let sp: Vec<_> = bf.spans_of(r.va).collect();
                    if sp.is_empty() {
                        continue;
                    }
                    let cyc: u64 = sp.iter().map(|s| s.spent.cycles_pcsx()).sum();
                    let inner: u64 = bf.groups_in(r.va).map(|g| g.cycles).sum();
                    println!(
                        "  {:08X} {:<22} calls {:>4} cycles {:>8} ({:>6.1} hb) groups' {:>8}",
                        r.va,
                        r.name,
                        sp.len(),
                        cyc,
                        cyc as f64 / PCSX_CYCLES_PER_HBLANK,
                        inner
                    );
                }
            }
        }
        _ => bail!("unknown mode {mode}"),
    }
    Ok(())
}

/// One `--poke`: `ADDR=VALUE` or `*PTR+OFF=VALUE`, a halfword, hex.
fn apply_poke(mem: &mut psx_retail_exec::Memory, spec: &str) -> Result<()> {
    let hex = |t: &str| u32::from_str_radix(t.trim().trim_start_matches("0x"), 16);
    let (at, value) = spec
        .split_once('=')
        .ok_or_else(|| anyhow::anyhow!("--poke {spec}: no '='"))?;
    let va = match at.strip_prefix('*') {
        Some(rest) => {
            let (ptr, off) = rest.split_once('+').unwrap_or((rest, "0"));
            let b = mem.read(hex(ptr)?, 4);
            u32::from_le_bytes([b[0], b[1], b[2], b[3]]).wrapping_add(hex(off)?)
        }
        None => hex(at)?,
    };
    mem.wr16(va, hex(value)? as u16);
    eprintln!("poke {va:08X} = {}", value.trim());
    Ok(())
}

/// One `--watch` word: its label, address and width.
struct Watch {
    name: String,
    va: u32,
    kind: String,
}

fn parse_watch(specs: &[String]) -> Result<Vec<Watch>> {
    specs
        .iter()
        .map(|spec| {
            let (name, rest) = match spec.split_once('=') {
                Some((n, r)) => (n.to_string(), r),
                None => (spec.clone(), spec.as_str()),
            };
            let (addr, kind) = rest.split_once(':').unwrap_or((rest, "u32"));
            let va = u32::from_str_radix(addr.trim_start_matches("0x"), 16)?;
            Ok(Watch {
                name,
                va,
                kind: kind.to_string(),
            })
        })
        .collect()
}

fn watch_line(mem: &mut psx_retail_exec::Memory, watch: &[Watch]) -> String {
    let mut out = String::new();
    for w in watch {
        let b = mem.read(w.va, 4);
        let v = match w.kind.as_str() {
            "u8" => i64::from(b[0]),
            "s8" => i64::from(b[0] as i8),
            "u16" => i64::from(u16::from_le_bytes([b[0], b[1]])),
            "s16" => i64::from(i16::from_le_bytes([b[0], b[1]])),
            "s32" => i64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]])),
            _ => i64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        };
        out.push_str(&format!(" {}={v:#x}", w.name));
    }
    out
}

/// Run the census over each label in its own thread (named for the label,
/// so a `branch-cov` build writes each state's branch table under its name),
/// one after another, appending `S` (run) and `F` (routine) rows to `out`.
#[allow(clippy::too_many_arguments)]
fn census(
    mut labels: Vec<String>,
    list: Option<PathBuf>,
    manifest: &std::path::Path,
    vsyncs: u64,
    pad: &str,
    out: &std::path::Path,
    disc: Option<PathBuf>,
    card: &str,
) -> Result<()> {
    use psx_retail_exec::census::{self, PadScript};
    let card_image: Option<Vec<u8>> = match card {
        "none" => None,
        "blank" => Some(psx_retail_exec::memcard::formatted()),
        path => {
            let b = std::fs::read(path).with_context(|| format!("card image {path}"))?;
            anyhow::ensure!(
                b.len() == psx_retail_exec::memcard::CARD_SIZE,
                "card image {path}: {} bytes, not {}",
                b.len(),
                psx_retail_exec::memcard::CARD_SIZE
            );
            Some(b)
        }
    };
    use std::io::Write;
    let mut pads: std::collections::HashMap<String, String> = Default::default();
    if let Some(l) = list {
        for line in std::fs::read_to_string(&l)?.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut f = line.split('\t');
            let label = f.next().unwrap_or_default().to_string();
            if let Some(p) = f.next() {
                pads.insert(label.clone(), p.to_string());
            }
            labels.push(label);
        }
    }
    let m = psx_ram_image::ScenarioManifest::from_path(manifest)?;
    for label in labels {
        let Some(s) = m.scenarios.iter().find(|s| s.label == label) else {
            eprintln!("census: no scenario {label}");
            continue;
        };
        let arg = StateArg {
            state: None,
            scenario: Some(label.clone()),
            manifest: manifest.to_path_buf(),
            frame_image: None,
            console_clock: false,
            recompiler_clock: false,
        };
        let path = match arg.path() {
            Ok(p) if p.exists() => p,
            _ => {
                eprintln!("census: {label} has no PCSX-Redux state on disk");
                continue;
            }
        };
        let fp = s.backup_fingerprint.clone().unwrap_or_else(|| "-".into());
        let phase = s.phase.clone().unwrap_or_else(|| "-".into());
        let want = pads.get(&label).map_or(pad, String::as_str);
        let script = if want == "auto" {
            PadScript::for_phase(&phase)
        } else {
            PadScript::parse(want).with_context(|| format!("unknown pad script {want}"))?
        };
        let t0 = std::time::Instant::now();
        let thread_label = label.clone();
        let disc = disc.clone();
        let card_image = card_image.clone();
        let res = std::thread::Builder::new()
            .name(thread_label)
            .stack_size(64 << 20)
            .spawn(move || -> Result<census::Census> {
                let st = PcsxState::from_path(&path)?;
                Ok(census::run(
                    &st,
                    vsyncs,
                    script,
                    disc.as_deref(),
                    card_image,
                ))
            })?
            .join()
            .map_err(|_| anyhow::anyhow!("census thread for {label} panicked"))?;
        let c = match res {
            Ok(c) => c,
            Err(e) => {
                eprintln!("census: {label}: {e:#}");
                continue;
            }
        };
        let ms = t0.elapsed().as_millis();
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(out)?;
        let mut text = format!(
            "S\t{label}\t{fp}\t{phase}\t{}\t{vsyncs}\t{}\t{}\t{}\t{}\t{ms}\t{}\t{}\n",
            script.name(),
            c.vsyncs,
            c.frames,
            c.instructions,
            c.end.label(),
            c.cd_sectors,
            c.cd_commands,
        );
        let mut rows: Vec<_> = c.hits.iter().collect();
        rows.sort();
        for ((entry, hash), n) in rows {
            text.push_str(&format!("F\t{label}\t{entry:08x}\t{hash:016x}\t{n}\n"));
        }
        // `J`: a jump through a register (a jump-table arm), `site target
        // hash count`; `C`: a `jalr` call site, `site target count`.
        let mut jumps: Vec<_> = c.jumps.iter().collect();
        jumps.sort();
        for ((site, t, hash), n) in jumps {
            text.push_str(&format!(
                "J\t{label}\t{site:08x}\t{t:08x}\t{hash:016x}\t{n}\n"
            ));
        }
        let mut calls: Vec<_> = c.pointer_calls.iter().collect();
        calls.sort();
        for ((site, t), n) in calls {
            text.push_str(&format!("C\t{label}\t{site:08x}\t{t:08x}\t{n}\n"));
        }
        f.write_all(text.as_bytes())?;
        eprintln!(
            "census: {label}: {} vsyncs, {} frames, {} routines, {} sectors, {} ({ms} ms)",
            c.vsyncs,
            c.frames,
            c.hits.len(),
            c.cd_sectors,
            c.end.label()
        );
    }
    Ok(())
}

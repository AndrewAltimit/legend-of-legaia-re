//! The frame step a retail recording ran each arm of a summon module at.
//!
//! This table is a measurement, not game data, and it does not model the cause.
//! The frame driver `FUN_80016B6C` sets `DAT_1F800393` from the slowest of the
//! last sixteen frames, capped at `4`
//! (`docs/subsystems/battle-stage-camera/frame-step.md`, "The frame step"), and nothing on
//! the disc says what a frame costs. Each entry is the step one recording
//! (`scripts/ci/cast-sequence.py`, `meta.csv`'s `step`, the Gobu Gobu fight, the
//! value the arm spends the most vsyncs on) on the emulator's cost model. Some
//! arms one battle frame long read that frame's length in vsyncs instead, since
//! the `step` column lags the frame that set it: Gimard's arm 7 reads
//! `1, 1, 1, 4` and its one pass drains `32`. An arm too short to read takes the
//! arm before it; a `0` is an arm no recording has reached.
//!
//! The engine pushes each arm's entry into the frame-cost ring as the cost of the
//! arm's frames, and the ring's step opens the next pass
//! (`World::apply_cast_arm_frame_step`), so an entry is read as a cost. On an arm
//! of several passes the modal step is that cost. An arm one pass long runs on
//! the step the frames before it left, so its `step` column names the arm before
//! it; those entries are the recording's `cost` column instead (the ring's newest
//! entry on the next pass, read through the law): Iota's arm 4 costs the clamp
//! and its arm 5 opens on `4`, where the step column read `1`.
//!
//! What the reading is good for and where it stops is on that page. In short, a
//! whole-screen arm reads the same in every fight, an arm that shows the stage
//! does not, and the step moves inside an arm as the ring empties.
//!
//! The capture band has its own table, [`CAPTURE_ARM_STEPS`].
//!
//! The step matters beyond the camera's rate: a record an arm seats every pass
//! seats half as many at `4` as at `2`.

/// The summon modules whose band runs on its own frames' cost on PCSX-Redux's
/// timing, not on [`ARM_STEPS`]: the census's work, times the stop watch's
/// share from the line's `CdlReadS` to its `Pause`, gives retail's step and
/// frame length arm by arm in more than the one fight the table was read in.
/// Gimard's (PROT `0903`) does on the Gobu Gobu opener and on Gaza's second
/// fight, whose lighter stage retail runs on other steps than the table's. A
/// module stays on the table until its effects' own work is priced: over
/// twenty of the casts the census alone reads retail's step on about four
/// passes in five, the table on nearly all in its own fight.
pub const OWN_COST_SUMMONS: &[u32] = &[903];

/// The capture casts whose band runs on its own frames' cost on a console's
/// clock, not on [`CONSOLE_CAPTURE_ARM_STEPS`]: the console table's price of
/// the census's frame and the stop watch's polls over it. Glare's arm 1 works
/// `428` hblanks under its line (the retail interpreter's console clock over
/// `zora_glare_petrify_pre`'s own frames, a Mednafen RAM film), which a
/// machine's own poll share carries to one side or the other of the `512`
/// rung: `586` and step `3` on Mednafen, where the table's `2`, a PCSX-Redux
/// recording less its polls, ran the arm at `2` on every machine. A module
/// stays on the table until a recording of it on this clock is priced.
pub const OWN_COST_CAPTURES: &[u8] = &[0x3C];

/// `(PROT entry, step by module phase)`, read on PCSX-Redux
/// ([`CdTiming::PcsxRedux`]).
const ARM_STEPS: &[(u32, &[u8])] = &[
    // gimard
    (903, &[0, 0, 1, 1, 4, 4, 4, 4, 4, 4, 4, 4, 4]),
    // theeder
    (904, &[0, 0, 1, 1, 1, 4, 3, 3, 4, 4, 4, 3, 4, 4, 4]),
    // vera
    (905, &[0, 0, 2, 2, 4, 4, 4, 4, 4, 4, 4]),
    // gizam
    (906, &[0, 0, 0, 1, 1, 4, 3, 3, 4, 4, 4, 4, 4, 4, 2]),
    // nighto
    (907, &[0, 0, 0, 1, 1, 4, 3, 4, 3, 3, 3, 4, 4, 4, 4, 4]),
    // zenoir
    (908, &[0, 0, 0, 1, 1, 4, 4, 4, 4, 4, 4, 4, 4]),
    // viguro
    (909, &[0, 0, 1, 1, 2, 2, 2, 2, 2, 2, 4, 4, 4, 4, 4]),
    // swordie
    (910, &[0, 0, 1, 4, 4, 4, 4, 4, 4, 4, 4]),
    // orb
    (911, &[0, 0, 1, 4, 4, 3, 3, 3, 3, 3, 4]),
    // freed
    (
        912,
        &[0, 0, 1, 4, 4, 4, 4, 4, 4, 4, 3, 4, 4, 4, 4, 3, 4, 4, 2, 3],
    ),
    // nova
    (
        913,
        &[
            0, 0, 1, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 2, 2, 2, 3,
        ],
    ),
    // gola
    (914, &[0, 0, 0, 1, 4, 4, 4, 4, 4, 3, 3, 3, 4, 4, 4]),
    // mushura
    (915, &[0, 0, 0, 1, 4, 4, 4, 4, 4, 4, 4, 4, 4, 2]),
    // aluru
    (
        916,
        &[0, 0, 1, 1, 3, 4, 4, 4, 4, 3, 4, 4, 4, 4, 3, 3, 3, 3, 1, 4],
    ),
    // barra
    (917, &[0, 1, 1, 3, 2, 3, 3, 3, 3, 3, 3, 3, 4, 4, 4, 3]),
    // kemaro
    (
        918,
        &[0, 1, 1, 1, 4, 4, 3, 2, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4],
    ),
    // spoon
    (919, &[0, 0, 1, 4, 3, 4, 4, 4, 4]),
    // slippery
    (920, &[0, 0, 1, 3, 3, 3, 4, 4, 4, 4, 4]),
    // iota
    (921, &[0, 0, 1, 2, 4, 4, 4, 4, 4, 4, 4, 4]),
    // puera
    (
        922,
        &[
            0, 0, 1, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 2,
        ],
    ),
    // gilium
    (
        923,
        &[
            0, 0, 1, 4, 4, 4, 4, 2, 3, 4, 3, 4, 3, 2, 2, 2, 3, 3, 3, 3, 4, 4, 2,
        ],
    ),
    // lippian, the flute's
    (924, &[0, 0, 1, 3, 3, 3, 4, 4, 4, 3, 3, 2]),
    // spikefish, the flute's
    (925, &[0, 0, 1, 3, 3, 4, 4, 4, 4]),
    // juggernaut
    (
        927,
        &[
            0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 3, 3, 2,
        ],
    ),
    // palma
    (
        928,
        &[0, 2, 3, 3, 2, 4, 4, 3, 4, 3, 3, 4, 4, 2, 4, 4, 4, 4, 2, 2],
    ),
    // mule
    (
        929,
        &[0, 1, 3, 3, 3, 4, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 3, 3],
    ),
    // horn
    (930, &[0, 0, 2, 2, 4, 4, 4, 4, 4, 4, 4, 2]),
    // jedo
    (
        931,
        &[
            0, 0, 1, 3, 3, 4, 4, 4, 4, 4, 3, 3, 2, 2, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4,
            4, 2, 1,
        ],
    ),
    // meta
    (
        932,
        &[
            0, 1, 1, 1, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 3, 4, 3, 3, 3, 3, 3,
        ],
    ),
    // terra
    (
        933,
        &[
            0, 1, 3, 2, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 2, 2, 2, 2, 2, 2, 2, 2,
        ],
    ),
    // ozma
    (
        934,
        &[
            0, 0, 1, 2, 2, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 3, 4, 4, 3,
        ],
    ),
];

/// Which machine's CD response timing a battle frame's cost is read on.
///
/// While a CD-XA voice clip plays, the clip player's stop watch `FUN_8003D764`
/// (installed as the CdSync callback) polls the drive from interrupt context:
/// each completion issues the next `GetlocL` / `GetStat` (`0x8003D984`,
/// `0x8003D9FC`, `0x8003DA14`) until the head passes the clip's end, so the
/// polls take whatever share of the CPU the drive's response time leaves them,
/// and the frame stretches by it. The two machines this table and the films
/// were read on differ there by an order of magnitude
/// (`docs/subsystems/battle-stage-camera/frame-cost-cd.md`, "The CD stop watch").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CdTiming {
    /// A console's: `GetStat` answers in `0xC4E1` cycles on average (psx-spx,
    /// CDROM response timings), and the polls take [`CONSOLE_POLL_SHARE_PER_MILLE`]
    /// of the CPU. Opt-in (`LEGAIA_BATTLE_CD_TIMING=console`): under it five
    /// enemy casts' cues no longer play in the films, which is open.
    Console,
    /// PCSX-Redux's: every command answers `0x800` cycles after it
    /// (`cdrom.cc`, `AddIrqQueue(m_cmd, 0x800)`), and the polls take about two
    /// thirds of the CPU. The cast films and the PCSX-Redux battle captures
    /// were recorded on it. The engine's default.
    #[default]
    PcsxRedux,
    /// Mednafen's (`1.29.0`, `psx/cdc.cpp`): a command with no argument
    /// answers `20815..23815` cycles after it (`10500 + rand(0, 3000) + 1815`
    /// to its first phase, then `8500`), and the polls take
    /// [`MEDNAFEN_POLL_SHARE_PER_MILLE`] of its CPU, between a console's and
    /// PCSX-Redux's. The comparison children of a Mednafen capture run it
    /// (`LEGAIA_BATTLE_CD_TIMING=mednafen`). A summon whose band a Mednafen
    /// film covers reads that film's steps ([`MEDNAFEN_ARM_STEPS`]), a
    /// census-priced frame its own clock and poll share
    /// ([`mednafen_poll_cost`]), and every other frame prices as a console's:
    /// those tables stand on PCSX-Redux's scale, which Mednafen's CPU runs
    /// cheaper by about what its larger poll share takes back
    /// (`docs/tooling/emulator-timing.md`, "CD response").
    Mednafen,
}

/// The stop watch's share of Mednafen's CPU, per mille, measured: the same
/// frames of `theeder_summon_value_rows_rising` and `_parked` (arms 13 and
/// 14) run with the CdSync callback word `0x800793AC` cleared, so no poll
/// follows the one in flight, cost `0.78` of what they cost with it (`20`
/// frames, median).
pub const MEDNAFEN_POLL_SHARE_PER_MILLE: u32 = 220;

/// The stop watch's share of a console's CPU, per mille: about `3300` cycles
/// of interrupt work a poll (the exception vector to `FUN_8005DAB0`'s exit,
/// measured on PCSX-Redux) over a `0xC4E1`-cycle response.
pub const CONSOLE_POLL_SHARE_PER_MILLE: u32 = 65;

/// What a frame whose own work costs `work` hblanks costs on a console while
/// the stop watch polls: the work over the share the polls leave.
pub const fn console_poll_cost(work: u16) -> u16 {
    let c = work as u32 * 1000 / (1000 - CONSOLE_POLL_SHARE_PER_MILLE);
    if c > u16::MAX as u32 {
        u16::MAX
    } else {
        c as u16
    }
}

/// The polls' share of a console's CPU over a frame priced on its own clock,
/// per mille: the poll's interrupt work on that clock over a command's answer.
/// The work is `6080` cycles a poll, off the `157` fully polled frames of
/// three Mednafen films whose own work the retail interpreter's console clock
/// reads (a share of `.214` at Mednafen's `20815..23815` cycles an answer; the
/// handler runs out of a cold cache between frames of work); a console
/// answers in `0xC4E1` on average (psx-spx). [`CONSOLE_POLL_SHARE_PER_MILLE`]
/// takes PCSX-Redux's `3300` cycles of handler, and stands for a frame read
/// off a PCSX-Redux table: that machine's work is `1 / .93` of a console's,
/// which gives back most of what the larger share takes.
pub const CONSOLE_CLOCK_POLL_SHARE_PER_MILLE: u32 = 108;

/// What a frame whose own work costs `work` hblanks on Mednafen's clock costs
/// there while the stop watch polls. `player_steal_skeleton_pre`'s frames
/// under its two shouts read `1.27` to `1.31` times the interpreter's console
/// clock over the same frames (`476` / `372`, `702` / `543`).
pub const fn mednafen_poll_cost(work: u16) -> u16 {
    let c = work as u32 * 1000 / (1000 - MEDNAFEN_POLL_SHARE_PER_MILLE);
    if c > u16::MAX as u32 {
        u16::MAX
    } else {
        c as u16
    }
}

/// [`ARM_STEPS`] with each arm the voice clip's stop watch polls through read
/// at a console's share ([`CdTiming::Console`]): the recordings' frames less
/// their CD interrupt time, over [`CONSOLE_POLL_SHARE_PER_MILLE`]
/// (`scripts/ci/cd-poll-steps.py` over `--cd-trace` recordings of the same
/// casts). An arm the clip does not span keeps the PCSX-Redux reading.
///
/// Four arms take a Mednafen film's reading instead, whose CPU is a console's:
/// Swordie's `2`, `4` and `5` and Orb's `5`, a rung off here, with nine passes
/// in ten on one side of it both at Mednafen's poll share and at a console's
/// (`scripts/ci/play-clock-films.py --arm-costs`, the GPU's wait in). Of the
/// `28` arms of eight casts those films hold, sixteen agree with this table.
/// Nighto's arm 5 parts from it at a console's share alone and keeps its
/// reading, and seven straddle a rung. The films' fights hold a full party, so
/// its hidden members' ticks are in them.
const CONSOLE_ARM_STEPS: &[(u32, &[u8])] = &[
    // gimard
    (903, &[0, 0, 1, 1, 4, 3, 1, 2, 2, 2, 2, 2, 4]),
    // theeder
    (904, &[0, 0, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3]),
    // vera
    (905, &[0, 0, 2, 2, 2, 4, 4, 4, 2, 2, 4]),
    // gizam
    (906, &[0, 0, 0, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 3, 2]),
    // nighto
    (907, &[0, 0, 0, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 4, 2]),
    // zenoir
    (908, &[0, 0, 0, 1, 1, 3, 2, 2, 2, 2, 2, 2, 4]),
    // viguro
    (909, &[0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 3, 2, 3]),
    // swordie
    (910, &[0, 0, 2, 2, 1, 1, 2, 3, 2, 3, 4]),
    // orb
    (911, &[0, 0, 1, 2, 2, 1, 3, 3, 3, 2, 3]),
    // freed
    (
        912,
        &[0, 0, 1, 2, 2, 2, 2, 3, 4, 4, 2, 2, 2, 3, 3, 2, 2, 3, 2, 3],
    ),
    // nova
    (
        913,
        &[
            0, 0, 1, 3, 3, 3, 3, 2, 2, 2, 2, 2, 2, 2, 3, 3, 4, 2, 2, 2, 3,
        ],
    ),
    // gola
    (914, &[0, 0, 0, 1, 3, 3, 4, 4, 3, 2, 2, 2, 3, 3, 4]),
    // mushura
    (915, &[0, 0, 0, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 2]),
    // aluru
    (
        916,
        &[0, 0, 1, 1, 2, 4, 4, 2, 2, 2, 2, 3, 3, 3, 2, 3, 3, 3, 1, 4],
    ),
    // barra
    (917, &[0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 3, 2, 3, 3]),
    // kemaro
    (
        918,
        &[0, 1, 1, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 4],
    ),
    // spoon
    (919, &[0, 0, 1, 4, 3, 2, 2, 2, 4]),
    // slippery
    (920, &[0, 0, 1, 2, 2, 2, 2, 3, 3, 3, 4]),
    // iota
    (921, &[0, 0, 1, 1, 2, 2, 2, 2, 2, 3, 2, 4]),
    // puera
    (
        922,
        &[
            0, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 4, 3, 4, 3, 4, 2,
        ],
    ),
    // gilium
    (
        923,
        &[
            0, 0, 1, 2, 2, 4, 3, 1, 1, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2,
        ],
    ),
    // juggernaut
    (
        927,
        &[
            0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 3, 2, 3, 2, 2, 2, 2, 3, 3, 2, 4, 2, 3, 3, 3, 3, 2,
        ],
    ),
    // palma
    (
        928,
        &[0, 2, 3, 2, 1, 3, 3, 2, 2, 2, 2, 2, 2, 2, 4, 4, 3, 2, 2, 2],
    ),
    // mule
    (
        929,
        &[0, 2, 3, 1, 2, 2, 2, 1, 1, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3],
    ),
    // horn
    (930, &[0, 0, 2, 3, 3, 2, 2, 4, 3, 3, 4, 2]),
    // jedo
    (
        931,
        &[
            0, 0, 1, 4, 3, 4, 4, 2, 2, 2, 2, 1, 1, 1, 2, 1, 2, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
            2, 2, 1,
        ],
    ),
    // meta
    (
        932,
        &[
            0, 1, 1, 1, 1, 3, 4, 4, 4, 4, 2, 3, 3, 3, 3, 4, 3, 4, 3, 3, 3, 3, 3,
        ],
    ),
    // terra
    (
        933,
        &[
            0, 1, 3, 3, 3, 2, 4, 4, 3, 3, 3, 3, 4, 4, 2, 2, 2, 2, 2, 2, 2, 2,
        ],
    ),
    // ozma
    (
        934,
        &[
            0, 0, 2, 2, 2, 2, 4, 4, 4, 4, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 4, 3, 4, 4, 3,
        ],
    ),
];

/// The step retail runs PROT `entry`'s arm `phase` at on `timing`'s CD,
/// `None` when no recording says (a module the table does not hold, or an
/// arm it passed through inside a frame).
pub fn cast_arm_frame_step(entry: u32, phase: u8, timing: CdTiming) -> Option<u8> {
    let table = match timing {
        CdTiming::Console => CONSOLE_ARM_STEPS,
        CdTiming::PcsxRedux => ARM_STEPS,
        CdTiming::Mednafen => MEDNAFEN_ARM_STEPS,
    };
    let (_, steps) = table
        .iter()
        .find(|(e, _)| *e == entry)
        .or_else(|| match timing {
            CdTiming::Mednafen => CONSOLE_ARM_STEPS.iter().find(|(e, _)| *e == entry),
            _ => None,
        })?;
    steps.get(usize::from(phase)).copied().filter(|&s| s != 0)
}

/// The summon bands a Mednafen recording covers end to end, each arm at the
/// step Mednafen spends the most vsyncs on there: the frame steps
/// `scripts/mednafen/drive-timeline.py --steps-out` logs beside each
/// `audio-pcm` cast recording (`<label>.steps`), from the
/// `*_summon_mid_cast` state. Theeder's agrees arm for arm with a
/// `frame-cost-film.py` run of the same state. A module no recording covers
/// reads [`CONSOLE_ARM_STEPS`] ([`CdTiming::Mednafen`]).
const MEDNAFEN_ARM_STEPS: &[(u32, &[u8])] = &[
    // theeder
    (904, &[0, 2, 1, 1, 2, 3, 1, 1, 1, 2, 2, 2, 2, 3, 3]),
    // zenoir
    (908, &[0, 0, 0, 2, 0, 3, 2, 2, 2, 2, 2, 2, 3]),
    // swordie
    (910, &[0, 2, 3, 3, 2, 1, 2, 2, 2, 3, 2]),
];

/// Summon-band arms whose frames change cost inside the arm:
/// `(PROT entry, module phase, pass, step)`, the arm's frames costing `step`'s
/// rung from its `pass`-th pass (from `0`) on, and its [`ARM_STEPS`] entry
/// before the first row. Read off the same Gobu Gobu recordings as the table,
/// frame by frame, by `scripts/ci/cast-arm-cost-rows.py --rust`: the `cost`
/// column on a frame's first row is the entry that frame's own pass stored
/// (the probe reads it once the pass and its frame end have run), and a step
/// of `4` on that row is a raw cost past the clamp. Run-length coded per arm.
/// PCSX-Redux only, as [`CAPTURE_ARM_READ_TAILS`] is, and a measurement of
/// one emulated machine in one fight, as the table is.
///
/// One modal step an arm cannot say this, and the ring cannot recover it: the
/// ring holds a dear arm's entries for sixteen frames and no longer, so an arm
/// whose own frames turn cheap partway drains its countdown on smaller steps
/// from there and runs more passes. Ozma's arm 21 runs `23` frames at the
/// clamp and `55` under it (`674`..`712` hblanks) where a flat `4` runs `64`;
/// Gimard's arm 6 opens on `16` clamped frames while its cast line still
/// loads and then costs under `0xF1`, so the ring walks `4`, `3`, `1` over
/// `99` frames; Nova's arm 16 and Meta's arm 15 fall as their whirl and their
/// rays leave the frame; Terra's arm 3 climbs as its vortex fills it. An arm
/// can also open on one frame of another cost (Gimard's arm 4, the flame's
/// first frame under the clamp), and a frame that sits on a rung's edge
/// crosses it now and then (Barra's arms 6 and 7). Every frame draws the
/// frame driver's `rand()`, so a pass count is a draw count: one pass off
/// parts the stream for the rest of the cast.
pub const CAST_ARM_COST_TAILS: &[(u32, u8, u16, u8)] = &[
    // gimard
    (903, 4, 0, 3),
    (903, 4, 1, 4),
    (903, 6, 16, 1),
    (903, 12, 20, 3),
    (903, 12, 35, 2),
    (903, 12, 43, 3),
    (903, 12, 46, 2),
    (903, 12, 65, 1),
    // theeder
    (904, 4, 3, 2),
    (904, 4, 4, 3),
    (904, 6, 0, 4),
    (904, 6, 1, 3),
    (904, 8, 0, 3),
    (904, 11, 0, 4),
    (904, 11, 3, 3),
    (904, 14, 11, 3),
    // vera
    (905, 4, 0, 2),
    (905, 4, 2, 4),
    (905, 10, 12, 3),
    (905, 10, 13, 2),
    // gizam
    (906, 5, 0, 2),
    (906, 5, 2, 4),
    (906, 10, 1, 3),
    (906, 10, 2, 4),
    (906, 14, 0, 4),
    (906, 14, 5, 1),
    (906, 14, 10, 2),
    (906, 14, 21, 1),
    (906, 14, 25, 2),
    (906, 14, 56, 1),
    // nighto
    (907, 5, 0, 2),
    (907, 5, 2, 4),
    (907, 5, 13, 3),
    (907, 5, 17, 4),
    (907, 5, 20, 3),
    (907, 5, 23, 4),
    (907, 5, 24, 3),
    (907, 5, 31, 4),
    (907, 5, 32, 3),
    (907, 7, 3, 3),
    (907, 7, 5, 4),
    (907, 8, 0, 4),
    (907, 8, 5, 3),
    // zenoir
    (908, 5, 0, 3),
    (908, 5, 1, 4),
    (908, 6, 32, 3),
    (908, 7, 0, 3),
    (908, 7, 19, 4),
    (908, 7, 52, 3),
    (908, 12, 29, 3),
    (908, 12, 32, 1),
    // viguro
    (909, 7, 60, 1),
    (909, 9, 28, 1),
    (909, 9, 29, 2),
    (909, 14, 30, 2),
    (909, 14, 36, 1),
    // swordie
    (910, 3, 1, 3),
    (910, 3, 2, 4),
    (910, 4, 7, 3),
    (910, 4, 8, 4),
    (910, 4, 9, 3),
    (910, 4, 10, 4),
    (910, 4, 12, 3),
    (910, 4, 13, 4),
    (910, 4, 14, 3),
    (910, 4, 17, 4),
    (910, 5, 4, 3),
    (910, 5, 5, 4),
    (910, 5, 6, 3),
    (910, 5, 8, 4),
    (910, 5, 16, 3),
    (910, 5, 17, 4),
    (910, 5, 18, 3),
    (910, 5, 19, 4),
    (910, 5, 21, 3),
    (910, 5, 22, 4),
    (910, 5, 26, 3),
    (910, 5, 29, 4),
    (910, 5, 30, 3),
    (910, 5, 31, 4),
    (910, 5, 45, 3),
    (910, 5, 47, 4),
    (910, 5, 48, 3),
    (910, 10, 27, 2),
    (910, 10, 56, 1),
    // orb
    (911, 4, 1, 3),
    (911, 4, 3, 4),
    (911, 4, 25, 3),
    (911, 10, 57, 2),
    // freed
    (912, 10, 0, 4),
    (912, 10, 2, 3),
    (912, 10, 5, 4),
    (912, 10, 6, 3),
    (912, 10, 9, 4),
    (912, 10, 10, 3),
    (912, 10, 17, 4),
    (912, 10, 18, 3),
    (912, 10, 25, 4),
    (912, 10, 26, 3),
    (912, 10, 37, 4),
    (912, 10, 39, 3),
    (912, 10, 41, 4),
    (912, 10, 42, 3),
    (912, 12, 1, 3),
    (912, 12, 2, 4),
    (912, 14, 15, 3),
    (912, 15, 0, 4),
    (912, 15, 1, 3),
    (912, 18, 0, 4),
    (912, 18, 2, 2),
    (912, 19, 0, 2),
    (912, 19, 10, 3),
    (912, 19, 15, 2),
    (912, 19, 31, 1),
    // nova
    (913, 16, 29, 3),
    (913, 16, 46, 2),
    (913, 17, 0, 1),
    (913, 18, 0, 1),
    (913, 19, 0, 1),
    (913, 19, 4, 2),
    (913, 19, 6, 1),
    (913, 19, 7, 2),
    (913, 19, 22, 1),
    (913, 19, 23, 2),
    (913, 19, 30, 1),
    (913, 19, 31, 2),
    (913, 19, 37, 1),
    (913, 19, 39, 2),
    (913, 20, 2, 2),
    (913, 20, 5, 3),
    (913, 20, 8, 2),
    (913, 20, 12, 3),
    (913, 20, 20, 2),
    (913, 20, 25, 3),
    (913, 20, 27, 2),
    // gola
    (914, 9, 25, 4),
    (914, 9, 26, 3),
    (914, 9, 27, 4),
    (914, 10, 0, 4),
    (914, 10, 13, 3),
    (914, 11, 65, 4),
    (914, 11, 70, 3),
    (914, 11, 72, 4),
    (914, 11, 73, 3),
    (914, 11, 76, 4),
    (914, 11, 78, 3),
    (914, 13, 21, 3),
    (914, 13, 30, 2),
    (914, 14, 0, 3),
    (914, 14, 1, 4),
    // mushura
    (915, 12, 48, 2),
    (915, 13, 63, 1),
    // aluru
    (916, 8, 0, 3),
    (916, 9, 0, 4),
    (916, 9, 1, 3),
    (916, 9, 12, 4),
    (916, 9, 13, 3),
    (916, 9, 41, 4),
    (916, 14, 0, 2),
    (916, 16, 0, 1),
    (916, 17, 0, 1),
    (916, 19, 0, 1),
    (916, 19, 1, 4),
    // barra
    (917, 3, 1, 2),
    (917, 3, 2, 3),
    (917, 3, 4, 2),
    (917, 4, 3, 1),
    (917, 4, 4, 2),
    (917, 4, 7, 1),
    (917, 4, 8, 2),
    (917, 4, 11, 1),
    (917, 4, 12, 2),
    (917, 4, 14, 1),
    (917, 5, 0, 2),
    (917, 5, 11, 3),
    (917, 6, 0, 4),
    (917, 6, 4, 3),
    (917, 6, 6, 4),
    (917, 6, 8, 3),
    (917, 6, 52, 2),
    (917, 7, 7, 4),
    (917, 7, 12, 3),
    (917, 7, 13, 4),
    (917, 7, 14, 3),
    (917, 7, 18, 4),
    (917, 7, 20, 3),
    (917, 7, 21, 4),
    (917, 7, 22, 3),
    (917, 7, 33, 4),
    (917, 7, 34, 3),
    (917, 7, 36, 4),
    (917, 7, 37, 3),
    (917, 7, 44, 4),
    (917, 7, 45, 3),
    (917, 7, 47, 4),
    (917, 7, 48, 3),
    (917, 7, 55, 4),
    (917, 7, 56, 3),
    (917, 7, 57, 4),
    (917, 7, 58, 3),
    (917, 7, 61, 4),
    (917, 7, 62, 3),
    (917, 7, 65, 4),
    (917, 7, 66, 3),
    (917, 7, 73, 4),
    (917, 7, 74, 3),
    (917, 7, 77, 4),
    (917, 7, 78, 3),
    (917, 8, 31, 4),
    (917, 8, 32, 3),
    (917, 9, 0, 2),
    (917, 9, 1, 3),
    (917, 15, 0, 4),
    (917, 15, 3, 3),
    (917, 15, 16, 4),
    (917, 15, 18, 3),
    (917, 15, 32, 2),
    (917, 15, 36, 1),
    // kemaro
    (918, 5, 15, 3),
    (918, 5, 20, 4),
    (918, 5, 23, 2),
    (918, 5, 26, 3),
    (918, 5, 27, 2),
    (918, 5, 28, 3),
    (918, 5, 29, 2),
    (918, 6, 3, 2),
    (918, 6, 6, 3),
    (918, 7, 0, 3),
    (918, 7, 2, 4),
    (918, 7, 10, 2),
    (918, 19, 11, 3),
    (918, 19, 12, 2),
    // spoon
    (919, 4, 0, 4),
    (919, 4, 3, 3),
    (919, 4, 33, 4),
    (919, 4, 34, 3),
    (919, 4, 41, 4),
    (919, 8, 48, 2),
    // slippery
    (920, 9, 24, 3),
    (920, 10, 0, 3),
    (920, 10, 12, 4),
    (920, 10, 14, 3),
    (920, 10, 16, 4),
    (920, 10, 18, 3),
    (920, 10, 20, 4),
    (920, 10, 22, 3),
    (920, 10, 23, 4),
    (920, 10, 36, 3),
    (920, 10, 37, 4),
    (920, 10, 39, 2),
    // iota
    (921, 3, 8, 1),
    (921, 11, 15, 3),
    (921, 11, 16, 2),
    (921, 11, 20, 3),
    (921, 11, 35, 2),
    (921, 11, 41, 1),
    // puera
    (922, 12, 0, 4),
    (922, 12, 1, 3),
    (922, 12, 9, 2),
    (922, 12, 10, 3),
    (922, 12, 11, 2),
    (922, 12, 12, 3),
    (922, 12, 14, 2),
    (922, 23, 10, 2),
    (922, 23, 51, 4),
    (922, 24, 29, 1),
    (922, 24, 30, 2),
    (922, 24, 61, 1),
    // gilium
    (923, 6, 17, 3),
    (923, 8, 2, 2),
    (923, 8, 3, 3),
    (923, 8, 5, 2),
    (923, 8, 6, 3),
    (923, 8, 13, 2),
    (923, 9, 0, 3),
    (923, 9, 21, 4),
    (923, 12, 0, 2),
    (923, 16, 0, 2),
    (923, 16, 3, 3),
    (923, 22, 0, 4),
    (923, 22, 6, 2),
    (923, 22, 19, 1),
    (923, 22, 24, 2),
    (923, 22, 55, 1),
    // lippian: the rows the Gobu Gobu fight and a full party's agree on
    (924, 9, 0, 4),
    (924, 9, 12, 3),
    (924, 11, 0, 4),
    (924, 11, 6, 2),
    (924, 11, 48, 1),
    // juggernaut
    (927, 25, 30, 3),
    (927, 25, 32, 2),
    (927, 27, 0, 2),
    (927, 27, 27, 3),
    (927, 27, 28, 2),
    (927, 27, 31, 3),
    (927, 27, 32, 2),
    (927, 27, 35, 3),
    (927, 27, 36, 2),
    (927, 27, 39, 3),
    (927, 27, 40, 2),
    (927, 27, 43, 3),
    (927, 27, 44, 2),
    (927, 27, 53, 3),
    (927, 27, 74, 2),
    // palma
    (928, 1, 0, 1),
    (928, 1, 11, 2),
    (928, 1, 12, 1),
    (928, 1, 13, 2),
    (928, 1, 18, 1),
    (928, 1, 19, 2),
    (928, 2, 1, 1),
    (928, 3, 0, 4),
    (928, 3, 21, 3),
    (928, 3, 26, 4),
    (928, 3, 27, 3),
    (928, 3, 36, 2),
    (928, 3, 43, 1),
    (928, 3, 44, 2),
    (928, 7, 0, 4),
    (928, 7, 16, 3),
    (928, 8, 0, 3),
    (928, 8, 7, 4),
    (928, 8, 12, 3),
    (928, 8, 13, 4),
    (928, 9, 0, 4),
    (928, 9, 1, 3),
    (928, 9, 2, 4),
    (928, 9, 5, 3),
    (928, 11, 0, 3),
    (928, 11, 1, 4),
    (928, 12, 15, 1),
    (928, 13, 65, 3),
    (928, 13, 71, 4),
    (928, 13, 82, 3),
    (928, 13, 84, 4),
    (928, 13, 87, 3),
    (928, 13, 89, 4),
    (928, 13, 92, 3),
    (928, 13, 98, 2),
    (928, 13, 100, 4),
    (928, 17, 24, 3),
    (928, 17, 26, 4),
    (928, 17, 28, 3),
    (928, 17, 29, 1),
    (928, 19, 0, 1),
    (928, 19, 1, 2),
    (928, 19, 7, 1),
    (928, 19, 40, 2),
    // mule
    (929, 1, 25, 2),
    (929, 2, 0, 4),
    (929, 2, 1, 1),
    (929, 3, 0, 2),
    (929, 4, 5, 2),
    (929, 6, 0, 4),
    (929, 6, 11, 3),
    (929, 12, 38, 3),
    (929, 12, 39, 4),
    (929, 12, 40, 3),
    (929, 12, 41, 4),
    (929, 18, 0, 4),
    (929, 18, 12, 2),
    (929, 18, 22, 3),
    (929, 19, 13, 2),
    (929, 19, 26, 3),
    (929, 19, 29, 2),
    (929, 19, 48, 1),
    // horn
    (930, 2, 0, 1),
    (930, 2, 11, 2),
    (930, 2, 13, 1),
    (930, 2, 17, 2),
    (930, 3, 0, 3),
    (930, 3, 1, 2),
    (930, 9, 39, 3),
    (930, 9, 40, 2),
    (930, 9, 42, 3),
    (930, 9, 43, 2),
    (930, 9, 46, 3),
    (930, 9, 47, 2),
    (930, 9, 50, 3),
    (930, 10, 0, 3),
    (930, 10, 12, 4),
    (930, 10, 13, 3),
    (930, 10, 15, 4),
    // jedo
    (931, 3, 1, 1),
    (931, 4, 4, 2),
    (931, 4, 9, 3),
    (931, 4, 10, 2),
    (931, 4, 13, 3),
    (931, 4, 28, 2),
    (931, 4, 42, 3),
    (931, 10, 0, 4),
    (931, 10, 31, 3),
    (931, 11, 0, 2),
    (931, 14, 35, 2),
    (931, 15, 0, 2),
    (931, 15, 10, 3),
    (931, 16, 48, 2),
    (931, 16, 50, 3),
    (931, 16, 51, 2),
    (931, 16, 52, 3),
    (931, 16, 54, 2),
    (931, 16, 56, 3),
    (931, 16, 62, 2),
    (931, 18, 7, 2),
    (931, 18, 8, 3),
    (931, 18, 15, 2),
    (931, 18, 16, 3),
    (931, 20, 0, 3),
    (931, 20, 4, 4),
    (931, 23, 0, 3),
    (931, 23, 1, 4),
    (931, 30, 1, 3),
    (931, 30, 7, 2),
    // meta
    (932, 4, 4, 2),
    (932, 4, 22, 1),
    (932, 15, 50, 2),
    (932, 16, 0, 2),
    (932, 16, 12, 3),
    (932, 16, 24, 4),
    (932, 16, 26, 3),
    (932, 16, 36, 4),
    (932, 16, 37, 3),
    (932, 16, 48, 4),
    (932, 16, 49, 3),
    (932, 16, 52, 4),
    (932, 16, 53, 3),
    (932, 16, 60, 4),
    (932, 16, 61, 3),
    (932, 16, 76, 4),
    (932, 16, 77, 3),
    (932, 16, 80, 4),
    (932, 16, 81, 3),
    (932, 17, 0, 3),
    (932, 17, 1, 4),
    (932, 17, 2, 3),
    (932, 17, 17, 4),
    (932, 18, 0, 2),
    (932, 22, 49, 4),
    (932, 22, 52, 3),
    (932, 22, 55, 4),
    (932, 22, 56, 3),
    // terra
    (933, 2, 1, 1),
    (933, 3, 17, 3),
    (933, 3, 33, 4),
    (933, 12, 14, 2),
    (933, 13, 0, 2),
    (933, 14, 120, 1),
    (933, 20, 24, 3),
    (933, 20, 26, 2),
    (933, 20, 119, 1),
    (933, 21, 48, 1),
    // ozma
    (934, 2, 20, 2),
    (934, 2, 21, 1),
    (934, 2, 23, 2),
    (934, 3, 0, 3),
    (934, 3, 1, 1),
    (934, 3, 5, 2),
    (934, 3, 6, 1),
    (934, 3, 7, 2),
    (934, 3, 34, 1),
    (934, 4, 0, 1),
    (934, 21, 23, 3),
    (934, 22, 0, 4),
    (934, 23, 4, 3),
    (934, 23, 9, 4),
    (934, 25, 0, 4),
    (934, 25, 2, 3),
    (934, 25, 25, 4),
    (934, 25, 41, 3),
    (934, 25, 79, 2),
];

/// [`CAST_ARM_COST_TAILS`] on a console ([`CdTiming::Console`]), off the
/// frame-stepped Mednafen recordings
/// (`scripts/ci/play-clock-films.py --arm-rows`): each pass's CPU words with a
/// console's share of the stop watch's polls in place of Mednafen's, or the
/// GPU's wait where the entry stands on it. A stretch the sixteen-entry ring
/// hides takes the step the ring shows, and an arm the recording opens in or
/// skips frames of has a row only where one step holds it throughout. An arm
/// with no row keeps [`CONSOLE_ARM_STEPS`].
pub const CONSOLE_CAST_ARM_COST_TAILS: &[(u32, u8, u16, u8)] = &[
    // vera_summon_mid_cast
    (905, 5, 0, 3),
    (905, 5, 1, 4),
    (905, 5, 11, 3),
    (905, 8, 0, 4),
    (905, 8, 1, 2),
    // nighto_summon_mid_cast
    (907, 6, 0, 1),
    (907, 6, 4, 2),
    // zenoir_summon_mid_cast
    (908, 3, 0, 2),
    (908, 4, 0, 2),
    (908, 5, 23, 2),
    // swordie_summon_mid_cast
    (910, 4, 0, 2),
    (910, 4, 3, 1),
    // orb_summon_mid_cast
    (911, 2, 0, 2),
    (911, 4, 48, 1),
    // freed_summon_mid_cast
    (912, 2, 0, 3),
    (912, 3, 0, 3),
    (912, 3, 1, 2),
    (912, 7, 0, 2),
    (912, 11, 0, 1),
    (912, 11, 12, 2),
    (912, 13, 0, 2),
    (912, 13, 13, 3),
    (912, 13, 33, 2),
    (912, 14, 0, 2),
    (912, 18, 0, 3),
    (912, 19, 9, 2),
    // nova_summon_mid_cast
    (913, 4, 0, 2),
    (913, 5, 0, 2),
    (913, 5, 5, 3),
    (913, 5, 11, 2),
    (913, 6, 0, 2),
    (913, 16, 0, 3),
    (913, 16, 63, 2),
    (913, 20, 0, 4),
    (913, 20, 15, 3),
    // gola_gola_summon_mid_cast
    (914, 3, 0, 2),
    (914, 4, 0, 2),
    (914, 5, 0, 2),
    (914, 6, 0, 2),
    (914, 7, 0, 2),
    (914, 7, 19, 3),
    (914, 7, 20, 2),
    (914, 8, 0, 2),
    (914, 11, 0, 1),
    (914, 11, 178, 2),
    (914, 11, 179, 1),
    (914, 12, 0, 2),
    (914, 14, 0, 3),
    (914, 14, 1, 4),
    // mushura_summon_mid_cast
    (915, 6, 1, 2),
    (915, 7, 0, 2),
    (915, 8, 0, 2),
    (915, 9, 0, 2),
    (915, 10, 0, 2),
    (915, 11, 0, 2),
    (915, 12, 0, 2),
    // aluru_summon_mid_cast
    (916, 6, 0, 3),
    (916, 11, 0, 2),
    (916, 12, 0, 2),
    (916, 13, 0, 2),
    (916, 13, 13, 3),
    (916, 13, 14, 2),
    (916, 17, 0, 2),
    (916, 18, 0, 2),
    (916, 19, 0, 2),
    (916, 19, 33, 3),
    (916, 19, 37, 2),
    // barra_summon_mid_cast
    (917, 6, 0, 1),
    (917, 7, 0, 1),
    (917, 7, 4, 2),
    (917, 7, 17, 3),
    (917, 7, 18, 2),
    (917, 9, 63, 1),
    (917, 10, 0, 1),
    (917, 11, 0, 1),
    (917, 11, 7, 2),
    (917, 12, 0, 2),
    (917, 14, 0, 2),
    (917, 15, 0, 2),
    (917, 15, 3, 3),
    (917, 15, 21, 2),
    // slippery_summon_mid_cast
    (920, 2, 0, 2),
    (920, 6, 61, 3),
    (920, 6, 63, 2),
    (920, 6, 113, 3),
    (920, 10, 5, 3),
    (920, 10, 11, 4),
    (920, 10, 31, 3),
    // iota_summon_mid_cast
    (921, 9, 0, 2),
    (921, 10, 57, 3),
    (921, 11, 0, 2),
    (921, 11, 27, 3),
    // puera_summon_mid_cast
    (922, 2, 18, 2),
    (922, 5, 6, 1),
    (922, 6, 0, 1),
    (922, 7, 0, 1),
    (922, 7, 16, 2),
    (922, 7, 17, 1),
    (922, 7, 36, 2),
    (922, 7, 37, 1),
    (922, 8, 0, 1),
    (922, 8, 43, 2),
    (922, 10, 3, 1),
    (922, 11, 0, 1),
    (922, 12, 0, 1),
    (922, 12, 1, 2),
    (922, 14, 31, 3),
    (922, 15, 0, 2),
    (922, 16, 0, 2),
    (922, 17, 0, 2),
    (922, 18, 0, 2),
    (922, 18, 20, 3),
    (922, 19, 0, 3),
    (922, 23, 0, 2),
    (922, 23, 34, 3),
    // gilium_summon_mid_cast
    (923, 2, 0, 2),
    (923, 4, 0, 3),
    (923, 4, 1, 2),
    (923, 5, 0, 3),
    (923, 9, 0, 1),
    (923, 9, 18, 2),
    (923, 9, 19, 1),
    (923, 9, 35, 2),
    (923, 10, 0, 1),
    (923, 12, 1, 1),
    (923, 16, 8, 2),
    (923, 17, 0, 2),
    (923, 18, 0, 2),
    (923, 22, 30, 3),
    (923, 22, 31, 2),
    // juggernaut_summon_mid_cast
    (927, 2, 0, 2),
    (927, 12, 0, 2),
    (927, 14, 0, 2),
    (927, 19, 0, 2),
    (927, 19, 31, 3),
    (927, 19, 41, 2),
    (927, 20, 0, 2),
    (927, 24, 0, 2),
    (927, 24, 103, 3),
    (927, 28, 0, 3),
    // palma_summon_mid_cast
    (928, 2, 0, 2),
    (928, 4, 0, 2),
    (928, 4, 35, 1),
    (928, 5, 0, 2),
    (928, 5, 136, 3),
    (928, 5, 137, 2),
    (928, 6, 0, 2),
    (928, 12, 31, 1),
    (928, 14, 0, 3),
    (928, 15, 6, 3),
    (928, 16, 0, 2),
    // mule_summon_mid_cast
    (929, 2, 0, 2),
    (929, 3, 0, 2),
    (929, 4, 6, 1),
    (929, 5, 2, 3),
    (929, 5, 3, 4),
    (929, 6, 0, 4),
    (929, 6, 9, 2),
    (929, 10, 0, 1),
    (929, 14, 35, 3),
    (929, 14, 36, 2),
    (929, 15, 84, 3),
    (929, 15, 99, 2),
    (929, 15, 117, 3),
    (929, 16, 3, 2),
    (929, 16, 105, 3),
    (929, 17, 0, 2),
    (929, 18, 0, 2),
    (929, 18, 44, 3),
    // horn_summon_mid_cast
    (930, 4, 0, 4),
    (930, 4, 42, 3),
    (930, 5, 0, 3),
    (930, 6, 0, 3),
    (930, 7, 25, 3),
    (930, 8, 0, 4),
    (930, 10, 0, 3),
    (930, 10, 10, 4),
    (930, 11, 0, 4),
    // jedo_summon_mid_cast
    (931, 3, 0, 1),
    (931, 4, 0, 1),
    (931, 5, 0, 2),
    (931, 5, 12, 3),
    (931, 6, 0, 3),
    (931, 7, 0, 3),
    (931, 7, 17, 2),
    (931, 10, 64, 1),
    (931, 10, 97, 2),
    (931, 10, 111, 1),
    (931, 24, 5, 3),
    (931, 24, 6, 2),
    (931, 25, 20, 3),
    (931, 25, 21, 2),
    (931, 30, 1, 4),
    (931, 30, 6, 3),
];

/// [`CONSOLE_CAST_ARM_COST_TAILS`] at Mednafen's own poll share
/// ([`CdTiming::Mednafen`]).
pub const MEDNAFEN_CAST_ARM_COST_TAILS: &[(u32, u8, u16, u8)] = &[
    // theeder_summon_mid_cast
    (904, 1, 0, 1),
    // vera_summon_mid_cast
    (905, 5, 0, 3),
    (905, 5, 1, 4),
    (905, 5, 11, 3),
    (905, 8, 0, 4),
    (905, 8, 1, 2),
    // zenoir_summon_mid_cast
    (908, 5, 32, 2),
    // swordie_summon_mid_cast
    (910, 1, 0, 3),
    (910, 3, 1, 2),
    (910, 4, 3, 1),
    (910, 4, 32, 2),
    (910, 4, 33, 1),
    (910, 5, 22, 2),
    (910, 5, 23, 1),
    // orb_summon_mid_cast
    (911, 2, 0, 2),
    (911, 4, 48, 1),
    // freed_summon_mid_cast
    (912, 2, 0, 3),
    (912, 3, 0, 3),
    (912, 3, 1, 2),
    (912, 7, 0, 2),
    (912, 13, 0, 2),
    (912, 13, 7, 3),
    (912, 13, 39, 2),
    (912, 14, 0, 2),
    (912, 18, 0, 3),
    (912, 18, 36, 4),
    (912, 19, 0, 4),
    (912, 19, 10, 2),
    (912, 19, 76, 3),
    // nova_summon_mid_cast
    (913, 4, 0, 2),
    (913, 5, 11, 2),
    (913, 6, 0, 2),
    (913, 16, 0, 3),
    (913, 16, 73, 2),
    (913, 20, 0, 4),
    // gola_gola_summon_mid_cast
    (914, 3, 0, 2),
    (914, 4, 0, 2),
    (914, 5, 0, 2),
    (914, 6, 0, 2),
    (914, 6, 24, 3),
    (914, 7, 0, 3),
    (914, 7, 21, 2),
    (914, 8, 0, 2),
    (914, 11, 0, 1),
    (914, 11, 71, 2),
    (914, 11, 72, 1),
    (914, 11, 165, 2),
    (914, 12, 0, 2),
    (914, 12, 19, 3),
    (914, 13, 28, 4),
    // mushura_summon_mid_cast
    (915, 6, 1, 2),
    (915, 7, 0, 2),
    (915, 8, 0, 2),
    (915, 9, 0, 2),
    (915, 10, 0, 2),
    (915, 10, 29, 3),
    (915, 11, 28, 2),
    (915, 12, 0, 2),
    (915, 12, 9, 3),
    (915, 13, 0, 3),
    (915, 13, 3, 2),
    // aluru_summon_mid_cast
    (916, 6, 5, 3),
    (916, 11, 0, 2),
    (916, 11, 27, 3),
    (916, 11, 48, 2),
    (916, 11, 69, 3),
    (916, 14, 0, 3),
    (916, 17, 0, 2),
    (916, 18, 0, 2),
    (916, 19, 0, 2),
    (916, 19, 8, 3),
    // barra_summon_mid_cast
    (917, 6, 0, 1),
    (917, 7, 0, 1),
    (917, 7, 4, 2),
    (917, 7, 17, 3),
    (917, 7, 18, 2),
    (917, 9, 63, 1),
    (917, 10, 0, 1),
    (917, 11, 0, 1),
    (917, 11, 7, 2),
    (917, 12, 0, 2),
    (917, 12, 47, 3),
    (917, 12, 64, 2),
    // slippery_summon_mid_cast
    (920, 2, 0, 2),
    (920, 6, 61, 3),
    (920, 6, 63, 2),
    (920, 6, 113, 3),
    // iota_summon_mid_cast
    (921, 9, 0, 2),
    (921, 10, 47, 3),
    (921, 11, 0, 3),
    (921, 11, 27, 4),
    (921, 11, 34, 3),
    // puera_summon_mid_cast
    (922, 2, 18, 2),
    (922, 5, 6, 1),
    (922, 6, 0, 1),
    (922, 7, 0, 1),
    (922, 7, 16, 2),
    (922, 7, 17, 1),
    (922, 7, 36, 2),
    (922, 7, 37, 1),
    (922, 8, 0, 1),
    (922, 8, 43, 2),
    (922, 10, 3, 1),
    (922, 11, 0, 1),
    (922, 14, 31, 3),
    (922, 15, 10, 2),
    (922, 16, 0, 2),
    (922, 16, 16, 3),
    (922, 16, 39, 2),
    (922, 17, 0, 2),
    (922, 18, 0, 2),
    (922, 18, 7, 3),
    (922, 22, 5, 4),
    (922, 23, 0, 3),
    (922, 23, 46, 4),
    (922, 24, 34, 3),
    (922, 24, 35, 2),
    // gilium_summon_mid_cast
    (923, 2, 0, 2),
    (923, 4, 0, 4),
    (923, 4, 1, 2),
    (923, 5, 0, 3),
    (923, 10, 0, 1),
    (923, 12, 1, 1),
    (923, 16, 8, 2),
    (923, 17, 0, 2),
    (923, 18, 0, 2),
    (923, 22, 30, 3),
    (923, 22, 31, 2),
    // juggernaut_summon_mid_cast
    (927, 2, 0, 2),
    (927, 12, 0, 2),
    (927, 12, 31, 3),
    (927, 12, 32, 2),
    (927, 14, 0, 2),
    (927, 14, 34, 3),
    (927, 14, 35, 2),
    (927, 18, 31, 3),
    (927, 20, 17, 2),
    (927, 24, 0, 2),
    (927, 24, 84, 3),
    (927, 28, 0, 3),
    // palma_summon_mid_cast
    (928, 2, 0, 2),
    (928, 4, 0, 2),
    (928, 4, 35, 1),
    (928, 5, 0, 2),
    (928, 5, 136, 3),
    (928, 6, 0, 2),
    (928, 12, 31, 1),
    (928, 14, 0, 3),
    (928, 14, 1, 4),
    (928, 14, 23, 3),
    (928, 15, 7, 3),
    (928, 16, 0, 2),
    // mule_summon_mid_cast
    (929, 2, 0, 2),
    (929, 3, 0, 2),
    (929, 5, 1, 3),
    (929, 5, 3, 4),
    (929, 6, 0, 4),
    (929, 6, 9, 2),
    (929, 10, 0, 1),
    (929, 14, 0, 3),
    (929, 15, 79, 3),
    (929, 17, 0, 2),
    (929, 18, 0, 2),
    (929, 18, 44, 3),
    // horn_summon_mid_cast
    (930, 4, 0, 4),
    (930, 4, 42, 3),
    (930, 5, 0, 3),
    (930, 6, 0, 3),
    (930, 7, 25, 3),
    (930, 8, 0, 4),
    (930, 11, 0, 4),
    // jedo_summon_mid_cast
    (931, 3, 0, 1),
    (931, 4, 0, 1),
    (931, 5, 0, 3),
    (931, 6, 0, 3),
    (931, 6, 6, 4),
    (931, 6, 17, 3),
    (931, 6, 26, 4),
    (931, 6, 30, 3),
    (931, 7, 0, 3),
    (931, 7, 17, 2),
    (931, 24, 3, 3),
    (931, 25, 0, 3),
    (931, 26, 0, 3),
    (931, 30, 1, 4),
];

/// [`cast_arm_frame_step`] on the `pass`-th pass (from `0`) of the arm, the
/// passes counted through the band's two states, with the arm's frames
/// changing cost inside it ([`CAST_ARM_COST_TAILS`]).
pub fn cast_arm_frame_step_on_pass(
    entry: u32,
    phase: u8,
    pass: u16,
    timing: CdTiming,
) -> Option<u8> {
    let base = cast_arm_frame_step(entry, phase, timing)?;
    let tails = match timing {
        CdTiming::PcsxRedux => CAST_ARM_COST_TAILS,
        CdTiming::Console => CONSOLE_CAST_ARM_COST_TAILS,
        CdTiming::Mednafen => MEDNAFEN_CAST_ARM_COST_TAILS,
    };
    Some(
        tails
            .iter()
            .rfind(|&&(e, p, n, _)| e == entry && p == phase && pass >= n)
            .map_or(base, |&(.., step)| step),
    )
}

/// `(action id, (module phase, step))`, the capture band's reading of the same
/// measurement: a harvest state's cast (`*_pre_*`, `scripts/ci/cast-sequence.py`)
/// with the step each arm spends the most vsyncs on in state `0x70`, merged over
/// the fights a spell was recorded in, an arm under eight vsyncs left out as too short to
/// read. Keyed on the action, since one module's
/// bodies differ (PROT 0941, 0955). A phase no recording reached takes the default.
/// Read on PCSX-Redux ([`CdTiming::PcsxRedux`]).
const CAPTURE_ARM_STEPS: &[(u8, &[(u8, u8)])] = &[
    // earthquake
    (0x4A, &[(1, 4), (2, 4), (3, 4), (4, 4), (5, 4), (6, 3)]),
    // spore_gas
    (0x4F, &[(1, 4), (2, 4), (3, 4), (4, 4), (5, 2)]),
    // power_up
    (0x52, &[(1, 4), (2, 4), (3, 3)]),
    // big_wave: arm 7 (the wave's crest) runs `4` on both of its films,
    // Zeto's (`garmel_zeto_pre_big_wave`) and Slippery's
    // (`battle_jou_slippery_v3_big_wave_mid_cast`); arm 8 splits by fight
    // (`3` and `4`) and keeps `4`
    (0x56, &[(5, 4), (6, 4), (7, 4), (8, 4)]),
    // v_windhash
    (0x57, &[(1, 4), (2, 4), (3, 4), (4, 4), (5, 3)]),
    // cross_beam
    (0x58, &[(0, 3), (1, 4), (2, 4), (3, 4), (4, 4), (5, 3)]),
    // rolling_flare
    (0x5A, &[(3, 4), (4, 4)]),
    // fatal_decision: the wheel's arms draw next to nothing, and a frame costs
    // under a field
    (
        0x5F,
        &[
            (1, 3),
            (2, 2),
            (4, 3),
            (5, 3),
            (6, 1),
            (7, 1),
            (8, 3),
            (9, 3),
            (10, 3),
            (12, 2),
        ],
    ),
    // scythe_wind
    (0x5B, &[(0, 3), (1, 3), (2, 3), (3, 4), (4, 4), (5, 3)]),
    // terror_scream
    (0x70, &[(1, 4), (2, 4), (3, 4), (4, 4)]),
    // void_accessories
    (0x73, &[(1, 4), (2, 4), (3, 4), (4, 4)]),
    // element_change
    (0xAF, &[(1, 4), (2, 3)]),
    // rogue_wind
    (
        0xB0,
        &[
            (1, 4),
            (50, 4),
            (51, 3),
            (52, 4),
            (53, 4),
            (54, 4),
            (55, 4),
            (56, 1),
        ],
    ),
    // rogue_thunder
    (
        0xB1,
        &[
            (1, 4),
            (100, 3),
            (101, 3),
            (102, 3),
            (103, 3),
            (104, 4),
            (105, 4),
            (106, 1),
        ],
    ),
    // rogue_flame
    (
        0xB2,
        &[
            (1, 4),
            (2, 3),
            (3, 3),
            (4, 4),
            (5, 4),
            (6, 4),
            (7, 4),
            (8, 1),
        ],
    ),
    // stone_circle
    (0xB9, &[(1, 4), (2, 4), (3, 4), (4, 3)]),
    // The enemy cast films (`battle_*_mid_cast`, `--physical`, the step each
    // arm of `0x70` spends the most vsyncs on, merged over the films).
    // glare
    (0x3C, &[(1, 4), (2, 4), (3, 4)]),
    // hyper_crush
    (
        0x4B,
        &[
            (1, 4),
            (2, 4),
            (3, 4),
            (4, 4),
            (5, 4),
            (6, 4),
            (7, 4),
            (8, 3),
        ],
    ),
    // hyper_lightning
    (
        0x4C,
        &[(1, 4), (2, 4), (3, 4), (4, 4), (5, 4), (6, 4), (7, 3)],
    ),
    // kiss_of_death: arm 0 and the pull-in run at `4` under the lips, arm 5
    // (the victim alone) at `2`
    (0x6E, &[(1, 4), (2, 4), (3, 4), (4, 4), (5, 2)]),
    // divide
    (0x50, &[(1, 4), (2, 4), (3, 3)]),
    // steal: the thief's dash and the item flash draw next to nothing
    (0x51, &[(1, 3), (2, 3), (3, 3)]),
    // water_column
    (0x54, &[(1, 4), (2, 4), (4, 4), (5, 4), (6, 4), (7, 3)]),
    // water_crystals
    (0x59, &[(1, 4), (2, 4), (3, 4), (4, 4), (5, 2)]),
    // chaos_flare
    (
        0x36,
        &[
            (1, 3),
            (3, 4),
            (4, 4),
            (5, 4),
            (6, 4),
            (7, 4),
            (8, 4),
            (9, 4),
            (10, 4),
            (11, 2),
        ],
    ),
    // terio_punch
    (0x5D, &[(5, 4), (6, 4), (7, 4), (8, 4)]),
    // bull_charge
    (0x5E, &[(2, 4)]),
    // melt_spray
    (0x6F, &[(1, 3), (3, 4), (4, 4)]),
    // water_hazard
    (0x71, &[(1, 4), (2, 4), (3, 4)]),
    // thunder_storm: every arm `4` on all three fights
    (0x77, &[(1, 4), (2, 4), (3, 4), (4, 4), (5, 4), (6, 4)]),
    // bloody_horns (Xain's cast, `battle_tunnelc_xain_strike --monster-pick`)
    (0x5C, &[(3, 4), (4, 4), (5, 4)]),
    // megaton_press: the duel's pull-ins and the closing dive read `4`
    (
        0x7A,
        &[
            (2, 4),
            (3, 4),
            (4, 4),
            (5, 3),
            (7, 3),
            (9, 4),
            (10, 4),
            (11, 4),
            (12, 3),
            (15, 4),
        ],
    ),
    // plasma_strike
    (
        0x7B,
        &[
            (2, 4),
            (3, 4),
            (4, 4),
            (5, 4),
            (6, 4),
            (7, 4),
            (9, 4),
            (11, 4),
            (13, 4),
            (14, 4),
        ],
    ),
    // white_shield
    (0x60, &[(1, 4), (2, 4), (3, 3)]),
    // power_charge
    (0x72, &[(1, 4), (2, 4), (3, 4)]),
    // paralyzing_wave
    (0x75, &[(1, 4), (2, 4), (3, 4)]),
    // death_game: retail runs the dice arms at `1` and `3` (arm 1 `4`, arms
    // 2..3 `3`, 4..8 `1`, 9 and 11 `3`), but the port's arms 3 and 5 score
    // `.94` to `.79` and `.99` to `.78` on those steps against the ordinary
    // one, so the module's bodies still count something per pass that retail
    // counts per vsync. Held at the ordinary step until they do.
    (0x76, &[]),
    // dark_typhoon
    (0xAA, &[(1, 4), (2, 4), (3, 4), (4, 3), (5, 4), (6, 4)]),
    // The boss casts, off their harvest states (`chitei2_cort_pre_*`,
    // `garmel_zeto_pre_*`, `nilboa_koru_pre_*`, `--caster 3`), read as above.
    // guilty_cross: arm 5 (the cut back) splits `2` / `3` near evenly and
    // keeps the ordinary step
    (0x37, &[(1, 4), (2, 4), (3, 4), (4, 4)]),
    // call_wave: arm 1 is too short to read
    (0x55, &[(2, 4), (3, 3)]),
    // blade_breath, thunder_needle, gigaton_press: a lone Vahn's arm 1 runs
    // the ordinary `2`, the breath and the hit `4`; thunder needle's hit
    // mostly runs `3`, and on the ring after arm 3's `4`
    (0xA2, &[(3, 4), (4, 4)]),
    (0xA3, &[(3, 4)]),
    (0xA4, &[(3, 4), (4, 4)]),
    // ultra_charge
    (0xA5, &[(1, 4)]),
    // mystic_shield: the shield's last arms draw the party alone
    (
        0xAC,
        &[(1, 4), (2, 4), (3, 4), (4, 4), (5, 4), (6, 2), (7, 2)],
    ),
    // mystic_circle
    (0xB7, &[(1, 4), (2, 4), (3, 3), (4, 4)]),
    // evil_seru_magic (`chitei2_cort_pre_mystic_circle`, the full party): every
    // arm to the sweeps' end clamps but the gather arm 24, whose cost climbs
    // with its parts ([`CAPTURE_ARM_COST_TAILS`]); arm 28 draws the party alone
    (
        0xAD,
        &[
            (1, 4),
            (2, 4),
            (3, 4),
            (4, 4),
            (10, 4),
            (11, 4),
            (12, 4),
            (13, 4),
            (14, 4),
            (15, 4),
            (16, 4),
            (17, 4),
            (18, 4),
            (19, 4),
            (20, 4),
            (21, 4),
            (22, 4),
            (23, 4),
            (24, 3),
            (25, 4),
            (26, 4),
            (27, 4),
            (28, 2),
        ],
    ),
];

/// [`CAPTURE_ARM_STEPS`] with each arm a voice clip's stop watch polls
/// through read at a console's share ([`CdTiming::Console`]), off `--cd-trace`
/// recordings of the enemy cast films (`scripts/ci/cd-poll-steps.py`). An
/// arm no clip spans keeps the PCSX-Redux reading.
const CONSOLE_CAPTURE_ARM_STEPS: &[(u8, &[(u8, u8)])] = &[
    // earthquake
    (0x4A, &[(1, 3), (2, 3), (3, 3), (4, 4), (5, 4), (6, 3)]),
    // spore_gas
    (0x4F, &[(1, 3), (2, 3), (3, 3), (4, 3), (5, 2)]),
    // power_up
    (0x52, &[(1, 4), (2, 4), (3, 3)]),
    // big_wave
    (0x56, &[(5, 3), (6, 4), (7, 4), (8, 4)]),
    // v_windhash
    (0x57, &[(1, 2), (2, 2), (3, 2), (4, 3), (5, 3)]),
    // cross_beam
    (0x58, &[(0, 3), (1, 3), (2, 3), (3, 3), (4, 3), (5, 2)]),
    // rolling_flare
    (0x5A, &[(3, 3), (4, 3)]),
    // fatal_decision
    (
        0x5F,
        &[
            (1, 3),
            (2, 1),
            (4, 1),
            (5, 2),
            (6, 1),
            (7, 1),
            (8, 3),
            (9, 3),
            (10, 3),
            (12, 2),
        ],
    ),
    // scythe_wind
    (0x5B, &[(0, 3), (1, 3), (2, 3), (3, 4), (4, 4), (5, 3)]),
    // terror_scream
    (0x70, &[(1, 3), (2, 2), (3, 2), (4, 2)]),
    // void_accessories
    (0x73, &[(1, 3), (2, 2), (3, 3), (4, 4)]),
    // element_change
    (0xAF, &[(1, 2), (2, 2)]),
    // rogue_wind
    (
        0xB0,
        &[
            (1, 2),
            (50, 2),
            (51, 2),
            (52, 2),
            (53, 2),
            (54, 4),
            (55, 4),
            (56, 1),
        ],
    ),
    // rogue_thunder
    (
        0xB1,
        &[
            (1, 2),
            (100, 2),
            (101, 2),
            (102, 2),
            (103, 2),
            (104, 4),
            (105, 4),
            (106, 1),
        ],
    ),
    // rogue_flame
    (
        0xB2,
        &[
            (1, 2),
            (2, 2),
            (3, 2),
            (4, 2),
            (5, 2),
            (6, 4),
            (7, 4),
            (8, 1),
        ],
    ),
    // stone_circle
    (0xB9, &[(1, 2), (2, 4), (3, 4), (4, 3)]),
    // glare
    (0x3C, &[(1, 2), (2, 2), (3, 2)]),
    // hyper_crush
    (
        0x4B,
        &[
            (1, 2),
            (2, 3),
            (3, 3),
            (4, 4),
            (5, 4),
            (6, 4),
            (7, 4),
            (8, 3),
        ],
    ),
    // hyper_lightning
    (
        0x4C,
        &[(1, 3), (2, 3), (3, 3), (4, 3), (5, 4), (6, 4), (7, 3)],
    ),
    // kiss_of_death
    (0x6E, &[(1, 2), (2, 3), (3, 3), (4, 3), (5, 2)]),
    // divide
    (0x50, &[(1, 2), (2, 3), (3, 3)]),
    // steal
    (0x51, &[(1, 3), (2, 3), (3, 3)]),
    // water_column
    (0x54, &[(1, 3), (2, 3), (4, 3), (5, 3), (6, 4), (7, 3)]),
    // water_crystals
    (0x59, &[(1, 2), (2, 4), (3, 4), (4, 4), (5, 2)]),
    // chaos_flare
    (
        0x36,
        &[
            (1, 3),
            (3, 4),
            (4, 4),
            (5, 4),
            (6, 4),
            (7, 4),
            (8, 4),
            (9, 4),
            (10, 4),
            (11, 2),
        ],
    ),
    // terio_punch
    (0x5D, &[(5, 3), (6, 3), (7, 4), (8, 4)]),
    // bull_charge
    (0x5E, &[(2, 2)]),
    // melt_spray
    (0x6F, &[(1, 3), (3, 4), (4, 4)]),
    // water_hazard
    (0x71, &[(1, 2), (2, 4), (3, 4)]),
    // thunder_storm
    (0x77, &[(1, 2), (2, 4), (3, 3), (4, 3), (5, 4), (6, 4)]),
    // bloody_horns
    (0x5C, &[(3, 3), (4, 3), (5, 3)]),
    // megaton_press
    (
        0x7A,
        &[
            (2, 3),
            (3, 3),
            (4, 3),
            (5, 3),
            (7, 1),
            (9, 3),
            (10, 4),
            (11, 3),
            (12, 3),
            (15, 4),
        ],
    ),
    // plasma_strike
    (
        0x7B,
        &[
            (2, 4),
            (3, 4),
            (4, 4),
            (5, 3),
            (6, 2),
            (7, 2),
            (9, 2),
            (11, 2),
            (13, 2),
            (14, 2),
        ],
    ),
    // white_shield
    (0x60, &[(1, 4), (2, 3), (3, 3)]),
    // power_charge
    (0x72, &[(1, 2), (2, 2), (3, 3)]),
    // paralyzing_wave
    (0x75, &[(1, 3), (2, 3), (3, 4)]),
    // death_game
    (0x76, &[]),
    // dark_typhoon
    (0xAA, &[(1, 4), (2, 3), (3, 4), (4, 3), (5, 4), (6, 4)]),
    // guilty_cross
    (0x37, &[(1, 3), (2, 3), (3, 3), (4, 3)]),
    // call_wave
    (0x55, &[(2, 4), (3, 3)]),
    // blade_breath
    (0xA2, &[(3, 3), (4, 3)]),
    // thunder_needle
    (0xA3, &[(3, 4)]),
    // gigaton_press
    (0xA4, &[(3, 3), (4, 4)]),
    // ultra_charge
    (0xA5, &[(1, 4)]),
    // mystic_shield
    (
        0xAC,
        &[(1, 3), (2, 3), (3, 3), (4, 4), (5, 4), (6, 2), (7, 2)],
    ),
    // mystic_circle
    (0xB7, &[(1, 4), (2, 4), (3, 3), (4, 4)]),
];

/// The step retail ran module phase `phase` of the capture cast `spell` at:
/// the table's reading for a recorded cast, else `None` (the ordinary step).
/// A cast no film records keeps the ordinary step too. Over the enemy cast
/// films `.62` of such arms' vsyncs run at `4`, but a still whose gate
/// counts passes moves onto another pass at `4` (the boss card casts from
/// `0xA6`, `gaza2_card_neo_star_slash_mid_cast` `.999` to `.739`), so the
/// step waits for a recording of each.
pub fn capture_arm_frame_step(spell: u8, phase: u8, timing: CdTiming) -> Option<u8> {
    let table = match timing {
        CdTiming::Console | CdTiming::Mednafen => CONSOLE_CAPTURE_ARM_STEPS,
        CdTiming::PcsxRedux => CAPTURE_ARM_STEPS,
    };
    let (_, steps) = table.iter().find(|(s, _)| *s == spell)?;
    steps.iter().find(|(p, _)| *p == phase).map(|&(_, s)| s)
}

/// Capture-band arms whose step falls inside the arm when the module's own
/// CD-XA line stops loading the frame: `(spell, phase, passes, step)`, the arm
/// running its [`CAPTURE_ARM_STEPS`] step for its first `passes` passes and
/// `step`, its own frames' cost, from there on. PCSX-Redux only: a console's
/// table already reads the arm at its own cost.
///
/// Kiss of Death's arm 4 (PROT 0955) is the case. The line's read holds the
/// drive word until `444` vsyncs after its start (a `--watch` recording), and
/// both PCSX-Redux recordings (`battle_map01_lippian_kiss_of_death_mid_cast`,
/// `battle_retona_lip_king_kiss_of_death_mid_cast`) drop from `4` to `3` at
/// vsync `445` / `448`, with `28` / `27` of the arm's passes behind them at
/// `4`. The arm drains its countdown `scalar * step` a pass
/// (`0x801F8C6C..0x801F8CA4`) and its one `rand()` past the gate is the
/// hit-or-miss coin (`0x801F8CBC`), so the pass count is the roll: run every
/// pass at `4` the arm is two passes short and both films roll the miss where
/// retail's hit (`26` to `28` passes at `4` roll retail's hit on both).
pub const CAPTURE_ARM_READ_TAILS: &[(u8, u8, u16, u8)] = &[(0x6E, 4, 27, 3)];

/// Capture-band arms whose [`CAPTURE_ARM_STEPS`] `4` is the module's own CD-XA
/// line and not the arm's work: `(spell, phase)`. The stop watch's polls load
/// each frame from the line's `CdlReadS` to its `Pause`
/// (`frame_clock::xa_read_tail_vsyncs`), the frame's raw cost past `0x2D0`
/// for as long, and once they stop the arm's own frames read `3` behind the
/// clamped entries and their own step after. The line is a span of vsyncs, so
/// the pass the arm drops on is the fight's: no pass count holds it across the
/// films of one cast (`cast-arm-cost-rows.py --capture` reads Call Wave's arm
/// 2 as `4x53` then `3` on one Zeto fight and another count on the other).
/// PCSX-Redux only.
///
/// Read off the enemy films' recordings: an arm the line ends inside whose
/// table step is `4`, and whose frames after the line's end run at `4` on
/// under a tenth of retail's vsyncs (Call Wave's arm 2 none of `31`, Big
/// Wave's arm 7 none of `19` and `7` of `70`, White Shield's arm 2 none of
/// `53`). Every other arm a line ends inside keeps its table: Thunder Storm's
/// arm 6 runs `4` on `.98` of its frames after its line, on its work alone,
/// which the census prices under the rung.
pub const CAPTURE_ARM_LINE_CLAMPS: &[(u8, u8)] = &[
    // power_up
    (0x52, 2),
    // spore_gas
    (0x4F, 4),
    // call_wave
    (0x55, 2),
    // big_wave
    (0x56, 7),
    // v_windhash
    (0x57, 4),
    // rolling_flare
    (0x5A, 4),
    // white_shield
    (0x60, 2),
    // melt_spray
    (0x6F, 4),
    // water_hazard
    (0x71, 3),
    // void_accessories
    (0x73, 4),
];

/// Whether `spell`'s capture arm `phase` holds its table step on the module's
/// line alone ([`CAPTURE_ARM_LINE_CLAMPS`]), on PCSX-Redux's timing.
pub fn capture_arm_line_clamped(spell: u8, phase: u8, timing: CdTiming) -> bool {
    timing == CdTiming::PcsxRedux
        && CAPTURE_ARM_LINE_CLAMPS
            .iter()
            .any(|&(s, p)| s == spell && p == phase)
}

/// Capture-band arms whose own draw load changes cost class inside the arm:
/// `(spell, phase, pass, step)`, the arm's frames reading `step` from its
/// `pass`-th pass (from `0`) on, the capture band's
/// [`CAST_ARM_COST_TAILS`]. PCSX-Redux only.
///
/// Evil Seru Magic's gather arm 24 (PROT 0966) is the case. Its recording
/// (`chitei2_cort_pre_mystic_circle`) costs `512`..`548` hblanks for the arm's
/// first `20` frames, `480`..`493` for the next `25`, `533` and up for `29`
/// more and the clamp for the last `43`; behind arm 23's clamped entries the
/// ring reads `3`, `2` for ten frames, `3` and `4`. The arm drains its
/// countdown by the step, so the classes are its pass count: `117` frames on
/// retail, `97` on one step of `4`.
///
/// Fatal Decision's spin arm 6 (PROT 0954) is the other. On its recording
/// (`kor_shade_pre_fatal_decision`, a party victim, the stop prompt up) the
/// arm's first `57` frames cost `549`..`596` hblanks and the rest `180`..`214`,
/// so the ring reads `3` for `72` frames and `1` after: `1202` vsyncs, the
/// countdown `scalar * 1200` drained `scalar * step` a pass
/// (`0x801F75EC..0x801F7630`). On the arm's cheap `1` the port ran the dear
/// frames three vsyncs long on a step of `1`, drained the countdown a third as
/// fast and held the spin `78` vsyncs longer (`1280`); with the rows its arm
/// runs `219` vsyncs at `3` and `983` at `1`. Its arms 1 and 4 open over the
/// step-`3` edge (`525`, `511`) and run just under it (`473`..`508`), so each
/// reads `3` for about the ring's sixteen frames and `2` after, where the
/// table's `3` held the step through arm 1 and into arm 2. The recording's
/// arm 1 opens on two dear frames among cheap ones (`525` on its first pass,
/// `518` on its fourth; `502` and `505` between), and its step reads `3`
/// through the nineteenth pass, sixteen past the fourth's: the row prices
/// the arm's first four passes dear. On three the ring let go a pass early,
/// the arm drained its word `512` to `0` where retail's ran it to `-8`, and
/// arm 2 opened on `1024` against retail's `1016`. The arms' pass
/// counts are the wheel's slot fill: run on the table, arm 1 took two more
/// passes than retail's, and the fill (`rand()` in arm 4) dealt another wheel.
///
/// The rest are read off the recordings' cost column the way the summon
/// band's [`CAST_ARM_COST_TAILS`] are (`scripts/ci/cast-arm-cost-rows.py
/// --capture`): each frame's cost rung, run-length coded per arm, a row where
/// the rung changes for three frames or more. [`CAPTURE_ARM_STEPS`] names the
/// step each arm spends the most vsyncs on, and the engine pushes it into the
/// ring as each frame's cost; but the step is the ring's, and the ring holds a
/// dear frame for sixteen passes, so an arm that opens behind dear frames and
/// runs cheap read the dear step as its cost and held the step sixteen passes
/// past its end. Megaton Press's arm 5 costs `335`..`356` hblanks (rung `2`)
/// from its tenth frame while its step reads `3`: pushed as `3`, the ring held
/// `3` sixteen passes into arm 6, where retail's drops to `2` on its fifth
/// frame, and the stream entered arm 9's rock deal eight words behind. The
/// rule reproduces Fatal Decision's arm 4 and 6 rows and Evil Seru Magic's
/// arm 24 rows to within a pass, and Fatal Decision's arm 1 row to the pass.
/// A cast filmed in more than one fight takes rows only where every film
/// carries a cost column and reads the same rows: an arm that shows the stage
/// costs what the fight draws, and Spore Gas's rows read off one Berserker
/// fight moved the other's film down (`.920` to `.910`).
pub const CAPTURE_ARM_COST_TAILS: &[(u8, u8, u16, u8)] = &[
    (0x5F, 1, 4, 2),
    (0x5F, 4, 1, 2),
    (0x5F, 6, 0, 3),
    (0x5F, 6, 57, 1),
    (0xAD, 24, 20, 2),
    (0xAD, 24, 45, 3),
    (0xAD, 24, 74, 4),
    // Derived from the recordings' cost column by
    // `scripts/ci/cast-arm-cost-rows.py --capture --rust` (the film each arm
    // is read off).
    // chitei2_cort_pre_guilty_cross__37
    (0x37, 4, 50, 3),
    // korb2_medusa_glare
    (0x3C, 3, 27, 2),
    // retona_songi_hyper_lightning
    (0x4C, 6, 9, 2),
    (0x4C, 7, 0, 2),
    (0x4C, 7, 8, 3),
    (0x4C, 7, 23, 2),
    // map01_green_slime_divide
    (0x50, 2, 59, 2),
    (0x50, 3, 0, 2),
    // vozz_gizam_water_column
    (0x54, 5, 28, 3),
    (0x54, 7, 0, 4),
    (0x54, 7, 7, 3),
    (0x54, 7, 13, 2),
    // garmel_zeto_pre_call_wave__55
    (0x55, 3, 13, 2),
    // tunnelc_xain_terio_punch
    (0x5D, 8, 18, 3),
    (0x5D, 8, 24, 2),
    // deroa_iota_v2_paralyzing_wave
    (0x75, 3, 14, 2),
    // nivora_duel_pre_megaton_press__7A
    (0x7A, 5, 10, 2),
    (0x7A, 7, 0, 2),
    (0x7A, 7, 7, 3),
    (0x7A, 12, 0, 2),
    (0x7A, 15, 0, 3),
    (0x7A, 15, 16, 4),
    (0x7A, 15, 52, 3),
    (0x7A, 15, 64, 2),
    // nivora_duel_pre_plasma_strike__7B
    (0x7B, 7, 0, 3),
    (0x7B, 7, 3, 4),
    (0x7B, 9, 0, 2),
    (0x7B, 9, 2, 3),
    (0x7B, 9, 5, 4),
    (0x7B, 14, 30, 2),
    // nilboa_koru_pre_blade_breath__A2
    (0xA2, 4, 39, 2),
    // nilboa_koru_pre_gigaton_press__A4
    (0xA4, 4, 35, 2),
    // taiku_zora_dark_typhoon
    (0xAA, 4, 0, 4),
    (0xAA, 4, 27, 3),
    (0xAA, 6, 20, 3),
    // chitei2_cort_pre_mystic_shield__AC
    (0xAC, 5, 34, 3),
    (0xAC, 5, 43, 2),
    // rugi_rogue_pre_element_change__AF
    (0xAF, 1, 0, 3),
    (0xAF, 1, 20, 4),
    (0xAF, 1, 57, 3),
    // rugi_rogue_pre_rogue_wind__B0
    (0xB0, 1, 1, 3),
    (0xB0, 1, 4, 4),
    (0xB0, 50, 16, 3),
    // rugi_rogue_pre_rogue_thunder__B1
    (0xB1, 1, 0, 3),
    (0xB1, 1, 4, 4),
    (0xB1, 100, 0, 4),
    (0xB1, 100, 17, 3),
    (0xB1, 102, 32, 4),
    (0xB1, 102, 35, 3),
    // rugi_rogue_pre_rogue_flame__B2
    (0xB2, 1, 1, 3),
    (0xB2, 1, 4, 4),
    // chitei2_cort_pre_mystic_circle__B7
    (0xB7, 4, 0, 3),
    (0xB7, 4, 14, 4),
];

/// [`CAPTURE_ARM_COST_TAILS`] on Mednafen ([`CdTiming::Mednafen`]): each
/// frame's cost rung, run-length coded per arm, off the frame-stepped Mednafen
/// recording beside an `audio-pcm` cast WAV (`scripts/mednafen/drive-timeline.py`,
/// the `frame_cost` column the next frame's first row shows). The capture band
/// has no Mednafen table of its own, so an arm with no row reads the console's
/// ([`CONSOLE_CAPTURE_ARM_STEPS`]).
///
/// Guilty Cross (`cort_guilty_cross_mid_cast`): arms 1 and 2 run `3` as the
/// table does, but arm 3's frames cost `2` (`332..335` hblanks) from its first,
/// arm 4's `2` for its first `27` passes and `3` after, and arm 5's `3` for `21`
/// passes and `2` after (the table leaves arm 5 to the ordinary step, which
/// runs it at `3`). Read on the table's `3` throughout, every frame of arm
/// 4's front ran a vsync longer than Mednafen's: its cues keyed two vsyncs into
/// their pass (the ring drain at a step-`3` frame's work) where Mednafen keys
/// them one in, and the countdown's lattice moved under them.
pub const MEDNAFEN_CAPTURE_ARM_COST_TAILS: &[(u8, u8, u16, u8)] = &[
    // cort_guilty_cross_mid_cast
    (0x37, 3, 0, 2),
    (0x37, 4, 0, 2),
    (0x37, 4, 27, 3),
    (0x37, 5, 21, 2),
    // zeto_call_wave_mid_cast
    (0x55, 3, 13, 2),
    // zeto_big_wave_mid_cast
    (0x56, 8, 40, 3),
    // cort_mystic_shield_mid_cast
    (0xAC, 1, 0, 2),
    (0xAC, 2, 0, 2),
    (0xAC, 2, 11, 3),
    (0xAC, 3, 5, 2),
    (0xAC, 4, 0, 3),
    (0xAC, 4, 12, 4),
    (0xAC, 5, 42, 3),
    (0xAC, 6, 0, 3),
    (0xAC, 6, 1, 2),
];

/// [`CONSOLE_CAST_ARM_COST_TAILS`] for the capture band's enemy casts, over
/// [`CONSOLE_CAPTURE_ARM_STEPS`].
pub const CONSOLE_CAPTURE_ARM_COST_TAILS: &[(u8, u8, u16, u8)] = &[
    // cort_guilty_cross_mid_cast
    (0x37, 3, 1, 2),
    (0x37, 4, 0, 2),
    (0x37, 4, 32, 3),
    (0x37, 5, 0, 3),
    (0x37, 5, 20, 2),
    // zeto_call_wave_mid_cast
    (0x55, 3, 11, 2),
    // zeto_big_wave_mid_cast
    (0x56, 7, 0, 3),
    (0x56, 8, 5, 3),
    (0x56, 8, 10, 4),
    (0x56, 8, 39, 3),
    // cort_mystic_shield_mid_cast
    (0xAC, 1, 0, 2),
    (0xAC, 2, 0, 2),
    (0xAC, 2, 11, 3),
    (0xAC, 2, 79, 2),
    (0xAC, 3, 0, 2),
    (0xAC, 4, 0, 2),
    (0xAC, 4, 2, 3),
    (0xAC, 4, 15, 4),
    (0xAC, 5, 42, 3),
    (0xAC, 6, 0, 3),
    (0xAC, 6, 1, 2),
    // cort_mystic_circle_mid_cast
    (0xB7, 4, 0, 3),
    (0xB7, 4, 12, 4),
    (0xB7, 4, 26, 3),
];

/// [`capture_arm_frame_step`] on the `pass`-th pass (from `0`) of the arm,
/// with a line's read ending inside it ([`CAPTURE_ARM_READ_TAILS`]) or the
/// arm's own cost changing class ([`CAPTURE_ARM_COST_TAILS`],
/// [`MEDNAFEN_CAPTURE_ARM_COST_TAILS`]).
pub fn capture_arm_frame_step_on_pass(
    spell: u8,
    phase: u8,
    pass: u16,
    timing: CdTiming,
) -> Option<u8> {
    let tail = (timing == CdTiming::PcsxRedux)
        .then(|| {
            CAPTURE_ARM_READ_TAILS
                .iter()
                .find(|&&(s, p, n, _)| s == spell && p == phase && pass >= n)
        })
        .flatten();
    let tail = tail.or_else(|| {
        (timing == CdTiming::PcsxRedux)
            .then(|| {
                CAPTURE_ARM_COST_TAILS
                    .iter()
                    .rfind(|&&(s, p, n, _)| s == spell && p == phase && pass >= n)
            })
            .flatten()
    });
    let tail = tail.or_else(|| {
        let tails = match timing {
            CdTiming::PcsxRedux => return None,
            CdTiming::Console => CONSOLE_CAPTURE_ARM_COST_TAILS,
            CdTiming::Mednafen => MEDNAFEN_CAPTURE_ARM_COST_TAILS,
        };
        tails
            .iter()
            .rfind(|&&(s, p, n, _)| s == spell && p == phase && pass >= n)
    });
    tail.map(|&(.., step)| step)
        .or_else(|| capture_arm_frame_step(spell, phase, timing))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mednafen_capture_arm_reads_its_own_recordings_rows() {
        let med = CdTiming::Mednafen;
        // Guilty Cross: arms 1 and 2 keep the table's `3`, arm 3 costs `2`,
        // arm 4 `2` then `3`, arm 5 its ordinary step then `2`.
        assert_eq!(capture_arm_frame_step_on_pass(0x37, 1, 10, med), Some(3));
        assert_eq!(capture_arm_frame_step_on_pass(0x37, 3, 0, med), Some(2));
        assert_eq!(capture_arm_frame_step_on_pass(0x37, 4, 26, med), Some(2));
        assert_eq!(capture_arm_frame_step_on_pass(0x37, 4, 27, med), Some(3));
        assert_eq!(capture_arm_frame_step_on_pass(0x37, 5, 20, med), None);
        assert_eq!(capture_arm_frame_step_on_pass(0x37, 5, 21, med), Some(2));
        // A console reads its own rows, off the same recording: arm 4's front
        // is as cheap there and turns dear some passes later.
        let con = CdTiming::Console;
        assert_eq!(capture_arm_frame_step_on_pass(0x37, 4, 27, con), Some(2));
        assert_eq!(capture_arm_frame_step_on_pass(0x37, 4, 40, con), Some(3));
        for t in [
            MEDNAFEN_CAPTURE_ARM_COST_TAILS,
            CONSOLE_CAPTURE_ARM_COST_TAILS,
        ] {
            for w in t.windows(2) {
                let (a, b) = (w[0], w[1]);
                assert!((a.0, a.1, a.2) < (b.0, b.1, b.2), "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn a_line_clamped_arm_is_named_on_pcsx_redux_alone() {
        assert!(capture_arm_line_clamped(0x55, 2, CdTiming::PcsxRedux));
        assert!(!capture_arm_line_clamped(0x55, 3, CdTiming::PcsxRedux));
        assert!(!capture_arm_line_clamped(0x77, 6, CdTiming::PcsxRedux));
        assert!(!capture_arm_line_clamped(0x55, 2, CdTiming::Console));
    }

    #[test]
    fn a_summon_arm_changes_cost_on_its_measured_pass() {
        let pcsx = CdTiming::PcsxRedux;
        assert_eq!(cast_arm_frame_step_on_pass(934, 21, 0, pcsx), Some(4));
        assert_eq!(cast_arm_frame_step_on_pass(934, 21, 22, pcsx), Some(4));
        assert_eq!(cast_arm_frame_step_on_pass(934, 21, 23, pcsx), Some(3));
        assert_eq!(cast_arm_frame_step_on_pass(903, 12, 19, pcsx), Some(4));
        assert_eq!(cast_arm_frame_step_on_pass(903, 12, 20, pcsx), Some(3));
        // An arm can open on one frame of another cost.
        assert_eq!(cast_arm_frame_step_on_pass(903, 4, 0, pcsx), Some(3));
        assert_eq!(cast_arm_frame_step_on_pass(903, 4, 1, pcsx), Some(4));
        assert_eq!(cast_arm_frame_step_on_pass(903, 12, 200, pcsx), Some(1));
        assert_eq!(cast_arm_frame_step_on_pass(933, 3, 0, pcsx), Some(2));
        assert_eq!(cast_arm_frame_step_on_pass(933, 3, 32, pcsx), Some(3));
        assert_eq!(cast_arm_frame_step_on_pass(933, 3, 33, pcsx), Some(4));
        // A frame that overruns its step-1 vsync is read on its own entry:
        // Iota's arm 3 opens on a step-2 frame, Barra's on a step-3 one.
        assert_eq!(cast_arm_frame_step_on_pass(921, 3, 0, pcsx), Some(2));
        assert_eq!(cast_arm_frame_step_on_pass(921, 3, 8, pcsx), Some(1));
        assert_eq!(cast_arm_frame_step_on_pass(917, 3, 0, pcsx), Some(3));
        assert_eq!(cast_arm_frame_step_on_pass(917, 3, 1, pcsx), Some(2));
        // An arm with no row keeps its table step, an unread arm stays unread.
        assert_eq!(cast_arm_frame_step_on_pass(934, 20, 500, pcsx), Some(4));
        assert_eq!(cast_arm_frame_step_on_pass(903, 0, 0, pcsx), None);
        // Every row names an arm the table holds, and an arm's rows climb
        // by pass (the lookup takes the last one at or under the pass).
        for &(e, p, _, s) in CAST_ARM_COST_TAILS {
            assert!(cast_arm_frame_step(e, p, pcsx).is_some(), "{e} arm {p}");
            assert!((1..=4).contains(&s));
        }
        for t in [
            CAST_ARM_COST_TAILS,
            CONSOLE_CAST_ARM_COST_TAILS,
            MEDNAFEN_CAST_ARM_COST_TAILS,
        ] {
            for w in t.windows(2) {
                let (a, b) = (w[0], w[1]);
                assert!((a.0, a.1, a.2) < (b.0, b.1, b.2), "{a:?} before {b:?}");
            }
        }
        for (t, timing) in [
            (CONSOLE_CAST_ARM_COST_TAILS, CdTiming::Console),
            (MEDNAFEN_CAST_ARM_COST_TAILS, CdTiming::Mednafen),
        ] {
            for &(e, p, _, s) in t {
                assert!(cast_arm_frame_step(e, p, timing).is_some(), "{e} arm {p}");
                assert!((1..=4).contains(&s));
            }
        }
    }

    #[test]
    fn a_console_arm_changes_cost_on_its_recordings_pass() {
        // Vera's arm 5 opens on one frame under the clamp (607, then 762),
        // stands on it and falls; Zenoir's arm 5 falls later under Mednafen's polls.
        let con = CdTiming::Console;
        assert_eq!(cast_arm_frame_step_on_pass(905, 5, 0, con), Some(3));
        assert_eq!(cast_arm_frame_step_on_pass(905, 5, 1, con), Some(4));
        assert_eq!(cast_arm_frame_step_on_pass(905, 5, 11, con), Some(3));
        assert_eq!(cast_arm_frame_step_on_pass(908, 5, 23, con), Some(2));
        assert_ne!(
            cast_arm_frame_step_on_pass(908, 5, 23, CdTiming::Mednafen),
            Some(2)
        );
    }

    #[test]
    fn kiss_of_death_arm_4_falls_to_its_own_step_when_the_line_stops_loading() {
        let pcsx = CdTiming::PcsxRedux;
        assert_eq!(capture_arm_frame_step_on_pass(0x6E, 4, 0, pcsx), Some(4));
        assert_eq!(capture_arm_frame_step_on_pass(0x6E, 4, 26, pcsx), Some(4));
        assert_eq!(capture_arm_frame_step_on_pass(0x6E, 4, 27, pcsx), Some(3));
        assert_eq!(capture_arm_frame_step_on_pass(0x6E, 3, 40, pcsx), Some(4));
        assert_eq!(capture_arm_frame_step_on_pass(0x6E, 5, 0, pcsx), Some(2));
        // A console's table reads the arm at its own cost throughout.
        assert_eq!(
            capture_arm_frame_step_on_pass(0x6E, 4, 0, CdTiming::Console),
            Some(3)
        );
    }

    #[test]
    fn a_whole_screen_arm_reads_four_and_the_band_opening_one() {
        let pcsx = CdTiming::PcsxRedux;
        assert_eq!(cast_arm_frame_step(921, 2, pcsx), Some(1));
        // Iota's one-pass arm 4 reads its frame's clamped cost.
        assert_eq!(cast_arm_frame_step(921, 4, pcsx), Some(4));
        assert_eq!(cast_arm_frame_step(921, 5, pcsx), Some(4));
        assert_eq!(cast_arm_frame_step(921, 200, pcsx), None);
        assert_eq!(cast_arm_frame_step(960, 1, pcsx), None);
    }

    #[test]
    fn a_console_reads_the_voice_arms_on_their_own_work() {
        // Freed's arms 3 to 6 poll the drive for the whole voice clip: two
        // thirds of PCSX-Redux's CPU, a sixteenth of a console's.
        for arm in 3..=6 {
            assert_eq!(cast_arm_frame_step(912, arm, CdTiming::PcsxRedux), Some(4));
            assert_eq!(cast_arm_frame_step(912, arm, CdTiming::Console), Some(2));
        }
        // The band's opening arms play no clip and read the same on both.
        assert_eq!(cast_arm_frame_step(912, 2, CdTiming::Console), Some(1));
        assert_eq!(console_poll_cost(400), 427);
    }

    #[test]
    fn mednafen_reads_its_own_recordings_then_the_consoles() {
        let med = CdTiming::Mednafen;
        // Theeder's voiced arms: Mednafen's `3`, `1` and `3` against a
        // console's `2` and PCSX-Redux's `4`, `3` and `4`.
        for (arm, m, c, p) in [(5, 3, 2, 4), (7, 1, 2, 3), (13, 3, 2, 4)] {
            assert_eq!(cast_arm_frame_step(904, arm, med), Some(m), "arm {arm}");
            assert_eq!(cast_arm_frame_step(904, arm, CdTiming::Console), Some(c));
            assert_eq!(cast_arm_frame_step(904, arm, CdTiming::PcsxRedux), Some(p));
        }
        // Zenoir's arms 8 to 11 run at `2` there, as a console's table reads.
        for arm in 8..=11 {
            assert_eq!(cast_arm_frame_step(908, arm, med), Some(2), "arm {arm}");
        }
        // A module no Mednafen recording covers reads the console's row.
        for arm in 0..=20 {
            assert_eq!(
                cast_arm_frame_step(912, arm, med),
                cast_arm_frame_step(912, arm, CdTiming::Console),
                "arm {arm}"
            );
        }
        // An arm the recording passed inside a frame says nothing.
        assert_eq!(cast_arm_frame_step(908, 4, med), None);
        // The capture band reads the console's table, and no tail.
        assert_eq!(
            capture_arm_frame_step_on_pass(0x6E, 4, 0, med),
            capture_arm_frame_step_on_pass(0x6E, 4, 0, CdTiming::Console)
        );
    }

    #[test]
    fn the_capture_band_reads_by_action_and_arm() {
        // V-Windhash's blade arms: a trail seated per pass seats half as many
        // at `4` as at the default `2`.
        let pcsx = CdTiming::PcsxRedux;
        assert_eq!(capture_arm_frame_step(0x57, 3, pcsx), Some(4));
        assert_eq!(capture_arm_frame_step(0x57, 0, pcsx), None);
        assert_eq!(capture_arm_frame_step(0x57, 200, pcsx), None);
        assert_eq!(capture_arm_frame_step(0x76, 5, pcsx), None);
        // Thunder Storm runs every arm at `4` in all three fights recorded.
        assert_eq!(capture_arm_frame_step(0x77, 4, pcsx), Some(4));
        // Steal draws next to nothing; a cast no film records keeps the default.
        assert_eq!(capture_arm_frame_step(0x51, 2, pcsx), Some(3));
        assert_eq!(capture_arm_frame_step(0x01, 1, pcsx), None);
        assert_eq!(capture_arm_frame_step(0x01, 0, pcsx), None);
        // Evil Seru Magic's gather arm changes class three times.
        for (pass, step) in [(0, 3), (19, 3), (20, 2), (44, 2), (45, 3), (74, 4)] {
            assert_eq!(
                capture_arm_frame_step_on_pass(0xAD, 24, pass, pcsx),
                Some(step)
            );
        }
        assert_eq!(
            capture_arm_frame_step_on_pass(0xAD, 24, 80, CdTiming::Console),
            None
        );
        // Guilty Cross's voiced arms read `3` on a console, as mednafen's
        // `cort_guilty_cross_mid_cast` ring does.
        for arm in 1..=4 {
            assert_eq!(capture_arm_frame_step(0x37, arm, pcsx), Some(4));
            assert_eq!(
                capture_arm_frame_step(0x37, arm, CdTiming::Console),
                Some(3)
            );
        }
    }
}

//! The **battle frame**: how the engine's one-vsync ticks group into the
//! frames retail runs the battle on.
//!
//! Retail runs one battle pass a frame and spans each frame with the frame
//! step `DAT_1F800393` vsyncs. `FUN_80016B6C` measures that step every frame
//! from the frame's own cost: the newest `VSync(1)` hblank sample goes into
//! the sixteen-entry ring `0x80084098` (index `gp+0x440`, a sample of
//! `0x2D0` or more clamped to `0x2BC`), and the step is the ring's maximum
//! against the thresholds `0xF1` / `0x1FF` / `0x2D1` (`1` / `2` / `3`, else
//! `4`; `0x80017098..0x8001715C`), raised to the per-mode floor
//! `0x8007B9D8`. The battle's floor is `1` in every catalogued battle state,
//! so its step is the load alone: `2` on a lone member's frame (one field plus
//! the miss), `3` on a full party's or while a summon's creature and effects fill the frame
//! (`theeder_summon_mid_cast`'s ring peaks at `625`, `gimard_burning_attack`'s
//! sits at the `700` clamp). It is not a property of the game state, so the
//! engine runs the same law over a measured cost ([`FrameCostRing`],
//! [`measured_frame_cost`]), the cast arm tables inside a module band, and only
//! a replay that knows retail's step installs another.
//!
//! The engine ticks once a vsync and keeps every per-vsync rate; what the
//! step changes is where the frame boundaries fall - the root-motion carry's
//! truncation (`RootMotionCarry`) and the camera walker's steps
//! (`BattleCamera::set_frame_step`).
//!
//! REF: FUN_80016B6C

pub use legaia_engine_cast::cast_module_frame_step::CdTiming;

/// The engine's battle frame step: retail's step on an ordinary battle frame,
/// the one the camera and the root-motion carry assume by default.
pub const DEFAULT_BATTLE_FRAME_STEP: u8 = 2;

/// What the frame driver's pacing tail reads beside the frame's own cost
/// (`FUN_80016B6C`, `0x80017044..0x800171D8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FramePace {
    /// The forced step `gp+0x5D8`: non-zero stores its low byte as the step
    /// and skips the history (`0x80017050..0x80017090`).
    pub forced: u32,
    /// The frame-rate mode `gp+0x4CE`: only `0x10` reads the step off the
    /// history, every other value stores step `1` (`0x80017108..0x80017164`).
    pub mode: i16,
    /// The step floor `0x8007B9D8` (`0x80017170..0x80017198`).
    pub floor: i32,
}

impl FramePace {
    /// The adaptive mode every catalogued battle state holds: mode `0x10`,
    /// no forced step, a floor the law never reads below.
    pub const ADAPTIVE: Self = Self {
        forced: 0,
        mode: 0x10,
        floor: 1,
    };
}

/// What one frame's pacing tail leaves: the step `0x1F800393` the next frame
/// runs on, and the count it hands `VSync` (`jal 0x8005FB84`), which is the
/// step the frame before stored - `0` (one vsync) while that is under `2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameEnd {
    pub step: u8,
    pub vsync_wait: u32,
}

/// Port of the frame driver's step law (`FUN_80016B6C`): the sixteen-entry
/// history `0x80084098`, its write cursor `gp+0x440`, the step byte
/// `0x1F800393` and the step the frame before left (`0x1F800392`). What
/// feeds it differs. Retail stores the hblanks since the last vsync once the
/// CPU has finished the frame and `DrawSync(0)` has returned
/// (`FUN_800173BC`), so the entry is `max(cpu, gpu of the last table)`; the
/// engine has no such clock and pushes [`measured_frame_cost`].
///
/// REF: FUN_800173BC
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameCostRing {
    entries: [i16; 16],
    /// `gp+0x440` as the last pass left it: masked on the way in, so it
    /// reads `1..=16` after a store.
    cursor: u8,
    step: u8,
    prev_step: u8,
}

impl Default for FrameCostRing {
    fn default() -> Self {
        Self {
            entries: [0; 16],
            cursor: 0,
            step: 1,
            prev_step: 1,
        }
    }
}

impl FrameCostRing {
    /// A ring holding these sixteen entries with the write cursor at
    /// `cursor` (`gp+0x440`, the slot the next pass stores to), as a retail
    /// capture's `0x80084098` holds them.
    ///
    /// A main-RAM image does not hold the step byte itself (it is the
    /// scratchpad's), so the step is read back off the entries. That is
    /// exact but for a newest entry on the clamp `0x2BC`, which the history
    /// stores for a raw duration of `0x2BC` (step `3`), `0x2D0` (step `3`)
    /// and anything longer (step `4`) alike; it is taken as the long frame,
    /// the common case. A capture that holds the byte passes it through
    /// [`Self::with_step`].
    pub fn from_entries(entries: [u16; 16], cursor: u8) -> Self {
        let entries = entries.map(|e| e as i16);
        let cursor = cursor & 0xF;
        let newest = entries[usize::from(cursor.wrapping_sub(1) & 0xF)];
        let step = if newest == 0x2BC {
            4
        } else {
            step_of_cost(entries.iter().copied().max().unwrap_or(0).max(0) as u16)
        };
        Self {
            entries,
            cursor,
            step,
            prev_step: step,
        }
    }

    /// A ring from every byte the law reads: the entries, the cursor word
    /// `gp+0x440`, the step `0x1F800393` and the step before it
    /// (`0x1F800392`).
    pub fn from_state(entries: [i16; 16], cursor: u8, step: u8, prev_step: u8) -> Self {
        Self {
            entries,
            cursor,
            step,
            prev_step,
        }
    }

    /// The same ring with the step byte `0x1F800393` a capture read.
    pub fn with_step(mut self, step: u8) -> Self {
        self.step = step;
        self.prev_step = step;
        self
    }

    /// The sixteen entries as `0x80084098` holds them.
    pub fn entries(&self) -> [i16; 16] {
        self.entries
    }

    /// The cursor word `gp+0x440`.
    pub fn cursor(&self) -> u8 {
        self.cursor
    }

    /// The newest entry: what the last pass's frame cost.
    pub fn newest(&self) -> u16 {
        self.entries[usize::from(self.cursor.wrapping_sub(1) & 0xF)].max(0) as u16
    }

    /// The step byte `0x1F800393`: what the last pass's tail stored for the
    /// next frame.
    pub fn step(&self) -> u8 {
        self.step
    }

    /// The step the frame before the last stored (`0x1F800392`), which the
    /// last tail's `VSync` call waited on.
    pub fn prev_step(&self) -> u8 {
        self.prev_step
    }

    /// One frame's pacing tail: store the frame's raw cost and read the step.
    ///
    /// The cursor is masked to the ring first. A forced step skips
    /// everything else. Otherwise the cost is stored - a frame of `0x2D0`
    /// hblanks or more as `0x2BC` - and the step is read off the largest
    /// entry, or off the **raw** cost when it reached `0x2D0`
    /// (`slti v0,a2,0x2d0` / `move s0,a2` at `0x800170F8..0x80017104`): raw
    /// `0x2D0` reads step `3` like the clamp it stored, `0x2D1` and up step
    /// `4`. The floor raises the result, and the frame waits on the step the
    /// frame before it stored.
    // PORT: FUN_80016B6C (`0x80017044..0x800171D8`, the frame-step law)
    pub fn frame_end(&mut self, raw: i32, pace: FramePace) -> FrameEnd {
        self.cursor &= 0xF;
        if pace.forced != 0 {
            self.step = pace.forced as u8;
            let vsync_wait = if pace.forced == 1 { 0 } else { pace.forced };
            return FrameEnd {
                step: self.step,
                vsync_wait,
            };
        }
        let stored = if raw < 0x2D0 { raw } else { 0x2BC };
        self.entries[usize::from(self.cursor)] = stored as i16;
        self.cursor += 1;
        let mut longest = self
            .entries
            .iter()
            .copied()
            .fold(0i32, |m, e| m.max(i32::from(e)));
        if raw >= 0x2D0 {
            longest = raw;
        }
        let mut step: u8 = match longest {
            _ if pace.mode != 0x10 => 1,
            ..0xF1 => 1,
            0xF1..0x1FF => 2,
            0x1FF..0x2D1 => 3,
            _ => 4,
        };
        if i32::from(step) < pace.floor {
            step = pace.floor as u8;
        }
        let vsync_wait = if self.prev_step >= 2 {
            u32::from(self.prev_step)
        } else {
            0
        };
        self.step = step;
        self.prev_step = step;
        FrameEnd { step, vsync_wait }
    }

    /// Store one frame's cost on the adaptive mode ([`FramePace::ADAPTIVE`])
    /// and read the step the next frame runs on.
    pub fn push(&mut self, cost: u16) -> u8 {
        self.frame_end(i32::from(cost), FramePace::ADAPTIVE).step
    }
}

/// The step a frame cost reads (`0x80017124..0x8001715C`).
pub const fn step_of_cost(cost: u16) -> u8 {
    if cost < 0xF1 {
        1
    } else if cost < 0x1FF {
        2
    } else if cost < 0x2D1 {
        3
    } else {
        4
    }
}

/// A frame's cost as the ring would have stored it, for a party of this size in
/// this action state: the median entry of the library's battle states and of
/// three whole fights recorded on PCSX-Redux (lone member, two, full party).
/// A member adds about `0x7C` hblanks, and on this machine the entry is the CPU's
/// alone: `gp+0x3A8` (CPU done) and `gp+0x3AC` (after `DrawSync`) read the same.
/// It is a measurement of one emulated machine, like the cast arm tables, and no
/// model of a frame's work: Mednafen reads a full party's action about `100` lower.
/// That gap is the CPU's (PCSX-Redux charges two cycles an instruction), not the GPU's,
/// whose wait only ever adds; the GPU's share of a real console's frame is modelled in
/// `docs/subsystems/battle-stage-camera/frame-cost-console.md` ("What a real
/// console's frame costs") and
/// rarely passes this table's CPU figure. No real hardware has been measured.
///
/// The strike states `0x1E..=0x20` of a lone member and a full party are the
/// monster strike recordings' frames with no effect part live (the probe's
/// `cost` column, the ring's newest entry): what a strike's own spark burst
/// and a special clip's ghosts add is [`frame_load_cost`]'s. The library's
/// full-party medians (`700` in `0x1F`, `667` in `0x20`) held that load in
/// the base, where a monster strike on a full party with no part live reads
/// `596`.
///
/// The summon close-up `0x33` and the flash `0x34` are read off the step
/// rather than a ring entry: on every PCSX-Redux summon film of a lone caster
/// the step drops from `2` to `1` sixteen frames after the close-up's first few
/// frames (so those frames cost under `0xF1`), and on a full party's from `3`
/// to `2` sixteen frames after the close-up's first (under `0x1FF`). The
/// two-member figure is the member step between them; no film records it.
/// The close-up's opening frames cost more than the rest
/// ([`measured_frame_cost_at`]).
pub const fn measured_frame_cost(party_count: u8, action_state: u8) -> u16 {
    let row: [u16; 3] = match action_state {
        0x33 | 0x34 => [200, 330, 460],
        0x35 | 0x36 => [SUMMON_BAND_FRAME_COST; 3],
        0x00 => [282, 411, 545],
        0x0A => [340, 457, 527],
        0x0C => [354, 463, 608],
        0x14 => [329, 453, 593],
        0x19 => [379, 483, 594],
        0x1E => [393, 479, 622],
        0x1F => [389, 453, 596],
        0x20 => [386, 540, 596],
        0x29 => [284, 411, 500],
        0x2B => [354, 387, 534],
        0x2E => [354, 494, 560],
        0x50 => [349, 468, 599],
        0x51 => [341, 457, 595],
        0x5A => [310, 452, 428],
        _ => [345, 460, 595],
    };
    row[match party_count {
        0 | 1 => 0,
        2 => 1,
        _ => 2,
    }]
}

/// What a summon band's frame (`0x35` / `0x36`) costs on an arm no arm table
/// prices: the band's opening arms, the page-in pass and the drive's seek.
/// The module draws its own scene with the party and the stage off the frame,
/// so the cost does not read the party: over the lone-caster films of
/// `party_basic_attack_vs_gobu_gobu` the ring's entries on those arms run
/// `122`..`236` hblanks (three casts whose opening is a black frame read under
/// `100`), and the full-party films (`kor`, `tower`) `165`..`221`. All sit
/// under `0xF1`, so the band opens on step `1` once the close-up's entries
/// have left the ring. Priced off the ordinary row instead, each opening pass
/// stored a step-`2` entry (`3` on a full party) and the band's first arm ran
/// sixteen passes on it: Gimard's arm 2 drew `49` frames where retail's draws
/// `64`, and the `rand()` stream stood fifteen frame-driver draws short from
/// there on. One emulated machine's measurement, like the table.
pub const SUMMON_BAND_FRAME_COST: u16 = 200;

/// The longest hold of a summon module's seek arm that leaves its frame's
/// cost alone, in vsyncs: PCSX-Redux's ordinary seek takes `1..4`, inside the
/// frame's own wait for its step. A longer one loads the frame it ends on
/// (the world's cost push). Two full-party recordings place it: a hold of `3`
/// stores no dear entry, one of `9` stores a step-`3` one.
pub const SEEK_HOLD_FREE_VSYNCS: u8 = 4;

/// The passes the summon close-up `0x33` opens on at a higher cost
/// ([`measured_frame_cost_at`]).
pub const CLOSE_UP_OPENING_PASSES: u8 = 6;

/// What each of the close-up's opening passes costs over the state's own
/// entry ([`measured_frame_cost_at`]).
pub const CLOSE_UP_OPENING_EXTRA: u16 = 45;

/// [`measured_frame_cost`] on the `passes`-th pass (from `0`) the action SM
/// has run in `action_state`. The summon close-up `0x33` opens on
/// [`CLOSE_UP_OPENING_PASSES`] frames that cost [`CLOSE_UP_OPENING_EXTRA`]
/// over the rest, which is what places the step's drop on the PCSX-Redux
/// films: thirty-nine lone-caster films of `party_basic_attack_vs_gobu_gobu`
/// drop from `2` to `1` forty-two vsyncs into `0x33` (six opening frames
/// over `0xF1`, then fifteen passes until the ring has none), where a close-up
/// costed flat from its first frame dropped at thirty; the six full-party films (`kor`, `tower`)
/// drop from `3` to `2` forty-nine vsyncs in, which the same extra keeps
/// under `0x1FF` (`460 + 45`). Like the table it is one emulated machine's
/// measurement: the `map01` lone caster drops at fifty-four.
pub const fn measured_frame_cost_at(party_count: u8, action_state: u8, passes: u8) -> u16 {
    let cost = measured_frame_cost(party_count, action_state);
    if action_state == 0x33 && passes < CLOSE_UP_OPENING_PASSES {
        cost + CLOSE_UP_OPENING_EXTRA
    } else {
        cost
    }
}

/// What a frame costs while the CD drive streams a battle CD-XA clip: the
/// clip's sector interrupts run through the CD response dispatcher
/// `FUN_8005DAB0` (`0x8005DAEC`, sampled across the frame on a gate-replay of
/// the town01 fight) on the same CPU as the frame, and the ring's entry reads
/// its clamp (`0x2BC`) for the whole read span (`1063` raw hblanks on an item
/// use's clip, an arts swing's about `1200`, a Spirit's `1411`..`1660`). One
/// emulated machine's measurement, like the table above, and the floor of a
/// loaded frame's cost: what a dearer frame costs is
/// [`XA_POLL_COST_RATIO_MILLI`] times its unloaded cost.
pub const XA_STREAM_FRAME_COST: u16 = 1063;

/// What a frame the clip's polls load costs on PCSX-Redux, in thousandths of the
/// cost the same frame has outside them (the table's and the draw load's, what
/// [`xa_stream_pass_cost`] is handed). The stop watch's polls run back to back
/// from the CD interrupt (`FUN_8003D764` re-issuing `GetStat` / `GetlocL` from
/// its completion callback), and the emulator answers each `0x800` cycles
/// after it (`cdrom.cc`, `AddIrqQueue(m_cmd, 0x800)`). A `--cd-trace`
/// recording of Gala's Flying Knee on a full party
/// (`battle_ropeway_party_gala_flying_knee_mid`) spends `1.63` hblanks of each
/// poll from the exception vector to the dispatcher's exit and leaves `.92`,
/// so its loaded frames cost `2.75`..`2.87` times what runs outside those
/// spans (`681`..`931` hblanks, `1952`..`2584` of cost). That remainder is
/// more than the frame costs unloaded (`620`..`660` on the frames before the
/// cue, `707`..`821` after it): part of each poll runs outside the traced
/// span. Over the unloaded cost the spans read `3.1`..`3.6` times on that film,
/// `3.1`..`3.9` on the full party's heals (`ropeway_orb_pre_heal`,
/// `deene_garnet_pre_heal`, `taiku_topaz_pre_hyper_heal`: frames of `8` and
/// `9` vsyncs over the table's `595`), and `3.0`..`4.5` on Amethyst's on a lone
/// Vahn (`5` and `6` over `345`). The player arts' loaded frames sit at `8`
/// vsyncs at the median over some `620` (Super Ironhead's at `6` to `8`), so
/// `3.1`, the low end the three share, takes the arts' typical frame.
pub const XA_POLL_COST_RATIO_MILLI: u32 = 3100;

/// What a frame of `work` hblanks costs while the clip's polls load it on
/// PCSX-Redux ([`XA_POLL_COST_RATIO_MILLI`]), at least
/// [`XA_STREAM_FRAME_COST`].
pub const fn xa_loaded_frame_cost(work: u16) -> u16 {
    let c = (work as u32 * XA_POLL_COST_RATIO_MILLI + 500) / 1000;
    if c > u16::MAX as u32 {
        u16::MAX
    } else if c < XA_STREAM_FRAME_COST as u32 {
        XA_STREAM_FRAME_COST
    } else {
        c as u16
    }
}

/// Vsyncs a battle clip's polls load the frame past its span on PCSX-Redux. The
/// clip player sets its end sector `span * 150 / 60` sectors on
/// (`0x8003D698..0x8003D6D8`, the drive's double speed) and polls until the
/// head passes it, but the emulator defers a sector while a command's
/// interrupt is pending (`cdrom.cc` `readInterrupt`, `scheduleCDReadIRQ(irqReschedule)`),
/// and the polls keep one pending nearly all the time. Flying Knee's polls
/// (`--cd-trace`) run `18` vsyncs past its `90` from the cue, `3` of them the
/// seek; the full party's heals' loaded frames end `10` to `17` past their
/// `261`; and the stop that clears the drive word once the read is done
/// (`FUN_8003EE00`, `sw zero` at `0x8003EE2C`) runs `20` past Medusa's Glare's
/// `539` (`--watch 0x8007BC20`).
pub const XA_READ_TAIL_VSYNCS: u16 = 20;

/// The read tail [`XA_READ_TAIL_VSYNCS`] stands for, as it grows with the
/// clip: the vsyncs from a battle module's `CdlReadS` to the stop watch's
/// `Pause`, past the clip's `span`, on PCSX-Redux. The clip player puts the end
/// sector `ceil(span * 2.5)` past the start (`(span * 150 + 0x95) / 60` at
/// `0x8003D698..0x8003D6D8`), and the stop watch `FUN_8003D764` polls
/// `GetlocL` / `GetStat` until the head is past it (`slt v1,v1,v0` at
/// `0x8003D9E0`), then pauses the drive (`li a0,0x9` at `0x8003DA6C`). The
/// emulator defers a sector while a poll's interrupt is pending, so the head
/// runs behind the double-speed clock. `--cd-trace` recordings of twelve enemy
/// casts' lines read `13` vsyncs and `13` a thousand of the span within a vsync
/// each, from Gala's Chain (`48`, `14`) to Megaton Press (`1437`, `32`): Call
/// Wave `479` and `19`, Kiss of Death `425` and `16` (its `CdlReadS` before the
/// recording), Rogue Wind `1292` and `29`, Lapis Wave `1061` and `27`. The
/// clamp on the frame cost ends with it: Call Wave's frames read `700` from
/// vsync `37` (its `CdlReadS` at `29`) to `530`, three after its `Pause`.
pub const fn xa_read_tail_vsyncs(span: u16) -> u16 {
    13 + ((span as u32 * 13 + 500) / 1000) as u16
}

/// Hblanks a vsync spans: the NTSC field's `263` lines, the unit of libetc's
/// `VSync(1)` count (`FUN_8005FB84`, root counter 1 less its base at
/// `0x800797D0`).
pub const HBLANKS_PER_VSYNC: u32 = 263;

/// Hblanks a frame spends past its cost word before its `VSync(n)` can see the
/// next vertical blank: the vblank handler and the `VSync` return that open
/// the frame (the counter's base `0x800797D0` is stored after both,
/// `0x8005FCA4..0x8005FCB0`), and the ring update between `FUN_800173BC`'s
/// return and the call (`0x80017044..0x800171C0`). Read off the recordings'
/// own spans: over every PCSX-Redux battle film's step-`2` frames whose entry
/// sits within `30` of the edge (`924` frames), `2` to `9` read `903` spans
/// right, `20` only `693`: retail's frames of `504..516` run in two vsyncs
/// (the ropeway's exit fade among them) and those of `524` and up in three.
/// The Flying Knee `--cd-trace` recording bounds it to `-4..38` from its ten
/// loaded frames of `1952`..`2584` hblanks, `8` to `10` vsyncs long.
pub const FRAME_END_HBLANKS: u32 = 6;

/// The vsyncs a frame spans when it costs `raw` hblanks and waits on `step`.
/// `VSync(n)` (`FUN_8005FB84`) waits for the vsync count to reach the last
/// return's plus `n - 1` (`0x8005FBE8..0x8005FC18`), then for the next vertical
/// blank after that (`0x8005FC2C..0x8005FC38`, the count plus one): a frame
/// that has not finished by its step's last blank runs on to the first blank
/// after its work. A step under `2` waits `VSync(0)`, the next blank. So
/// the span is the larger of the step and the blanks the frame's cost and
/// [`FRAME_END_HBLANKS`] run past.
pub const fn frame_span(raw: u16, step: u8) -> u8 {
    let need = (raw as u32 + FRAME_END_HBLANKS) / HBLANKS_PER_VSYNC + 1;
    let step = if step < 1 { 1 } else { step as u32 };
    let span = if need > step { need } else { step };
    if span > u8::MAX as u32 {
        u8::MAX
    } else {
        span as u8
    }
}

/// The overrun of a frame the XA stream loads at the item's measured cost
/// ([`XA_STREAM_FRAME_COST`]): the frame's raw cost past its step-`4` span, in
/// vsyncs ([`frame_span`]). `1` for the item's and art's `1063`..`1200`
/// (`5`-vsync passes on the capture), which an item use's passes read
/// exactly.
pub const XA_STREAM_SPAN_EXTRA: u8 = frame_span(XA_STREAM_FRAME_COST, 4) - 4;

/// What a battle CD-XA clip adds to the frames after its cue. The cue's own
/// pass carries none: the cue is issued inside it and the drive has yet to
/// stream. The pass after it carries [`XA_STREAM_ONSET_COST`] over its base,
/// and every pass from the second on runs its work under the polls
/// ([`xa_loaded_frame_cost`]). Two
/// PCSX-Redux recordings of a monster's Heal read it: Orb's on a full party
/// (`ropeway_orb_pre_heal`) dispatches the clip `0x20C` on the last `0x3D` pass
/// (from `0x801F3C20`), which costs `621`, and the next pass reads the clamp;
/// Amethyst's on a lone Vahn (`battle_nilboa_amethyst_heal_mid_cast`) costs
/// `392` on the cue's pass, `507` on the next, then the clamp.
///
/// Those are PCSX-Redux's costs ([`CdTiming::PcsxRedux`]): the clip player's
/// stop watch polls the drive from interrupt context for the whole clip, and
/// a frame's work runs in the third of the CPU the polls leave there. On a
/// console ([`CdTiming::Console`]) a pass from the
/// cue's next on costs its base over the console's share
/// ([`legaia_engine_cast::cast_module_frame_step::console_poll_cost`]).
pub const fn xa_stream_pass_cost(
    passes_since_cue: u64,
    base: u16,
    timing: CdTiming,
    poll_share: bool,
) -> u16 {
    if let CdTiming::Console | CdTiming::Mednafen = timing {
        return if passes_since_cue == 0 {
            base
        } else {
            legaia_engine_cast::cast_module_frame_step::console_poll_cost(base)
        };
    }
    match passes_since_cue {
        0 => base,
        1 => base.saturating_add(XA_STREAM_ONSET_COST),
        _ if poll_share => xa_loaded_frame_cost(base),
        _ => {
            if base > XA_STREAM_FRAME_COST {
                base
            } else {
                XA_STREAM_FRAME_COST
            }
        }
    }
}

/// Hblanks of a battle frame's work that do not scale with what it draws, the
/// intercept of [`polygon_frame_work`].
pub const POLY_FRAME_BASE: u16 = 43;

/// Hblanks a battle frame's work spends per polygon it links, in thousandths.
/// Every polygon of a battle object runs through the per-primitive dispatcher
/// `FUN_80043390` (its handler transforms the corners, culls on `NCLIP`, depth
/// sorts and writes the packet into the ordering table), so the CPU half of a
/// frame grows with what it links rather than with the action state. Read off
/// the `--cd-trace` recordings of the enemy casts (the frame's cost from its
/// `VSync` return to the CPU-done mark, less the CD interrupt spans,
/// `scripts/ci/cd-poll-steps.py`) against the polygons the engine's host links
/// for the same state and arm: `43 + .184` a polygon over `171` state-and-arm
/// medians of `32` films, rms `89` hblanks where the action-state table reads
/// `206`; fit on half the films and scored on the other, rms `50` to `114`.
/// One emulated machine (PCSX-Redux, two cycles an instruction).
pub const POLY_WORK_MILLI: u32 = 184;

/// The work a battle frame that links `polys` polygons costs
/// ([`POLY_FRAME_BASE`], [`POLY_WORK_MILLI`]), in hblanks.
pub const fn polygon_frame_work(polys: u32) -> u16 {
    let c = POLY_FRAME_BASE as u32 + (polys as u64 * POLY_WORK_MILLI as u64 / 1000) as u32;
    if c > u16::MAX as u32 {
        u16::MAX
    } else {
        c as u16
    }
}

/// Hblanks of a battle frame's work that do not scale with what it links,
/// the intercept of [`linked_frame_work`]: the frame driver, the battle VMs,
/// the 2D layers the census does not count.
pub const LINKED_FRAME_BASE: u16 = 75;

/// Hblanks a battle frame spends on the backdrop pair and the ground grid
/// while they draw, over the primitives of theirs it links: every backdrop
/// primitive is transformed before the quad leaves' off-screen reject
/// (`FUN_80044798`) or the winding test drops it, and the grid walks its
/// cells to cull them (`battle_ground_grid::grid_walk`), so the
/// pair costs a near-constant share of the frame the census's linked count
/// does not see. Read off the cost-carrying PCSX-Redux recordings of the
/// strike, arts and enemy film sets: the frames that draw neither (a black
/// backdrop's close-ups: Final Crisis's arm 6, Fatal Decision's arms 6 and
/// 7, Blazing Slash's last arms) cost `40` to `60` hblanks under the line
/// [`LINKED_FRAME_BASE`] `+ 42` reads the rest on, and with the term the
/// step those frames read agrees with retail's on `.77` of the enemy films'
/// state-and-arm medians against `.73`, the strikes' and arts' unchanged.
pub const LINKED_BACKDROP_WORK: u16 = 42;

/// Hblanks a battle frame's work spends per primitive it links, in
/// thousandths, over the census of world state
/// (`legaia_engine_scene_host::battle_link_census`), which counts what
/// retail's ordering table holds rather than what a host's draw lists carry.
/// Fitted on retail's unloaded frames (cost under the clamp, frame inside its
/// step plus one, the summon band's arms left out) of half the four film sets
/// against the census on the paired engine tick: scored on the other half, rms
/// `82` hblanks and the step read right on `.80` of frames, where the
/// action-state table reads rms `137` and `.75`
/// (`docs/subsystems/battle-stage-camera/frame-cost-census.md`, "The census").
pub const LINKED_WORK_MILLI: u32 = 200;

/// Hblanks of CPU work PROT 0898's colour wash adds to a frame in its scanline
/// modes (`ctx[+0x27D]` `1` / `2`), which the census does not count (it is a
/// screen layer, linked at the farthest bucket). The emitter
/// (`FUN_801F2410`, `0x801F2958..0x801F2D20`) builds every screen line
/// `0..0xE0` itself: a loop body of `236` instructions with two `div`, two
/// `mult` and a `POLY_FT4` linked per strip through `FUN_8003D2C4` (two or
/// three strips a line), some `580` cycles a line on PCSX-Redux's two cycles an
/// instruction, `224` lines, `60` hblanks of `2152` cycles. The band mode
/// (`0`) links a handful of `POLY_G4` and costs nothing worth pricing. Under
/// it, Genocidal Cannon's caster close-ups (arms 7, 9 and `0x0B`, about `500`
/// primitives) priced `217` on the census, `603` under the line's polls, step
/// `3`, where every retail frame there runs step `4` five vsyncs long.
pub const SCANLINE_WASH_WORK: u16 = 60;

/// The same emitter in cycles, by the strips it links
/// (`legaia_render_kernels::cast_colour_wash::scanline_strips`): `95_147` at
/// `448`, `111_947` at `560` and `128_747` at `672` on the retail interpreter
/// (spells `0x8F` and `0x95`). The wobble's third strip is what moves it.
///
/// REF: FUN_801F2410
pub const fn scanline_wash_cycles(strips: u32) -> u64 {
    if strips == 0 {
        return 0;
    }
    27_947 + 150 * strips as u64
}

/// Packets the battle template's tick `FUN_8004DA00` links on a frame with
/// no command surface up: the HUD's name plates, bars and readouts. The
/// census line's base ([`LINKED_FRAME_BASE`]) was fitted on such frames, so
/// it carries them. `retail-exec battle-cost` on `battle_rugi_barra_strike`
/// (a full party's strike, no surface).
pub const HUD_PACKETS_NO_SURFACE: u16 = 76;

/// Packets `FUN_8004DA00` links while the command flow `ctx[+0x06]` stands
/// on `flow`: the HUD and the surface's own windows, rows and cursors. Read
/// with `retail-exec battle-cost --mode parts` (interrupts out) on the
/// library's full-party menu states of the Gaza and `rugi` fights:
///
/// | Flow | Surface | Packets |
/// |---|---|---:|
/// | `0x1E` | the round prompt | `152..156` |
/// | `0x28` | the command ring | `281` |
/// | `0x32` | the run confirm | `184` |
/// | `0x3C` / `0x46` | the item / magic window | `518` / `501` |
/// | `0x50` | the arts entry | `278` |
/// | `0x5A` | the target cursor | `137..145` |
/// | `0x5C` | the magic window's enemy target | `412` |
/// | `0x64` / `0x66` | the item window's ally target / all-allies confirm | `501` / `456` |
/// | `0x6E` | the commit confirm | `209` |
/// | `0x78` | the Auto / Command prompt | `162` |
///
/// The other target sub-cursors keep their window on screen and take its
/// nearest measured row (`0x5B` the item target's, `0x5D` the all-allies
/// confirm's, `0x5E` / `0x65` / `0x67` the magic target's). Anything else is
/// the HUD alone.
pub const fn surface_hud_packets(flow: u8) -> u16 {
    match flow {
        0x1E => 155,
        0x28 => 281,
        0x32 => 184,
        0x3C => 518,
        0x46 => 501,
        0x50 => 278,
        0x5A => 141,
        0x5B | 0x64 => 501,
        0x5D | 0x66 => 456,
        0x5C | 0x5E | 0x65 | 0x67 => 412,
        0x6E => 209,
        0x78 => 162,
        _ => HUD_PACKETS_NO_SURFACE,
    }
}

/// Hblanks a command surface adds to a battle frame over the census line,
/// whose base holds the HUD of a frame with no surface: its packets over
/// [`HUD_PACKETS_NO_SURFACE`] at the template tick's cost a packet
/// ([`TEMPLATE_TICK_PACKET_CYCLES`](crate::derived_cost::TEMPLATE_TICK_PACKET_CYCLES)).
/// The item window adds `54`, the round prompt `10`. The command flow
/// `FUN_801D0748` itself runs about `2000` cycles a frame (one hblank), and
/// is in the base.
pub const fn surface_frame_work(flow: u8) -> u16 {
    let packets = surface_hud_packets(flow);
    if packets <= HUD_PACKETS_NO_SURFACE {
        return 0;
    }
    let cycles = (packets - HUD_PACKETS_NO_SURFACE) as u32
        * crate::derived_cost::TEMPLATE_TICK_PACKET_CYCLES;
    ((cycles + CYCLES_PER_HBLANK / 2) / CYCLES_PER_HBLANK) as u16
}

/// The battle HUD's retained surfaces on a frame with no command surface
/// up, as the template tick `FUN_8004DA00` walks them (the retained widget
/// list `FUN_80031D00`): each one links its plate and its glyphs, so a
/// frame's HUD costs what it shows. Counted by the battle HUD's own
/// predicates (`legaia_engine_battle_hud::battle_hud_surfaces`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HudSurfaces {
    /// The roster panels (placement records 6 / `0x4E` / `0x4F`) up, one a
    /// seated member; `0` while they are parked.
    pub panels: u8,
    /// The readout bar (placement record 7) is up.
    pub readout: bool,
    /// Digits the readout bar draws: its member's HP, HP ceiling, MP and MP
    /// ceiling.
    pub readout_numerals: u8,
    /// The acting plaque's name, in glyphs.
    pub plaque: Option<u8>,
    /// The target plaque's name, in glyphs.
    pub target: Option<u8>,
    /// The move name, in glyphs.
    pub move_name: Option<u8>,
    /// The message bar's line, in glyphs.
    pub message: Option<u8>,
    /// The top banner's line (elements `0x59` / `0x65` / `0x66`: the escape
    /// line, an absorbed Seru), in glyphs, spaces out.
    pub banner: Option<u8>,
    /// The battle end's report window (element `0x41`): its sentences and
    /// figures, in glyphs, spaces out.
    pub report_window: Option<u8>,
    /// The level-up window over it (element `0x44` and up), the same.
    pub level_window: Option<u8>,
    /// The loss window (element `0x42`), the same.
    pub loss_window: Option<u8>,
}

/// Packets the template tick links with no retained surface up, and a
/// plaque's plate over its glyphs: an arts frame (the acting and target
/// plaques alone, `battle_garmel_party_gala_flying_knee_mid`) links `31`.
pub const HUD_PACKETS_EMPTY: u16 = 13;
/// See [`HUD_PACKETS_EMPTY`].
pub const HUD_PLAQUE_PACKETS: u16 = 2;
/// Packets a roster panel adds while it is up: its plate, the member's
/// name, `LV`, `HP` and `MP` labels, separators and numerals. A full
/// party's three link `127`.
pub const HUD_PANEL_PACKETS: u16 = 42;
/// Packets the readout bar adds over its numerals: its plate, the member's
/// name, the `HP` / `MP` labels and the separators.
pub const HUD_READOUT_PACKETS: u16 = 23;
/// Packets a digit of the readout bar's four figures links. The interpreter's
/// count on the strike states falls `2.6` packets a digit the bar drops
/// (fourteen digits on a late party's member, ten on Vahn's first fights):
/// with the bar at one level, Frog's strike read `77` packets against the
/// `69` retail links and Worm's `68` against `60`.
pub const HUD_READOUT_DIGIT_PACKETS: u16 = 2;
/// Packets the message bar adds over its glyphs: its plate.
pub const HUD_MESSAGE_PACKETS: u16 = 40;
/// Packets the top banner adds over its glyphs: the window emitter
/// `FUN_8002C69C`'s frame and fill. The interpreter's battle-end states link
/// `43` round the escape line and `41` round an absorbed Seru's.
pub const HUD_BANNER_PACKETS: u16 = 41;
/// Packets the report window adds over its glyphs: the window emitter's `57`
/// and the figures' own records. With the two plaques behind it the lone
/// lead's window links `131`, a party's `152`, one under a level-up window
/// `194`. The text emitter `FUN_80036888` links nothing for a space.
pub const HUD_REPORT_WINDOW_PACKETS: u16 = 61;
/// See [`HUD_REPORT_WINDOW_PACKETS`]: the level-up window, one line high.
pub const HUD_LEVEL_WINDOW_PACKETS: u16 = 36;
/// See [`HUD_REPORT_WINDOW_PACKETS`]: the loss window of a party wipe (`140`
/// linked behind two plaques, `battle_map01_gobu_gobu_strike`'s end).
pub const HUD_LOSS_WINDOW_PACKETS: u16 = 91;
/// The packets a census-priced frame's HUD links at the leaves' intercept
/// ([`LEAF_FRAME_BASE`]), which was fitted over the party-arts,
/// monster-strike and enemy-cast frames together and so holds their HUD at
/// this level, not at a strike's alone ([`HUD_PACKETS_NO_SURFACE`]).
pub const LEAF_HUD_PACKETS: u16 = 92;

/// Packets the template tick links for `s`: [`HUD_PACKETS_EMPTY`] and each
/// surface's plate, a packet a glyph.
pub const fn hud_template_packets(s: &HudSurfaces) -> u16 {
    const fn glyphs(n: Option<u8>, plate: u16) -> u16 {
        match n {
            Some(g) => plate + g as u16,
            None => 0,
        }
    }
    // The level of an empty HUD is the plaques' own; the banner's frames
    // with no plaque up link the banner alone.
    let empty = if s.banner.is_some()
        && s.panels == 0
        && !s.readout
        && s.plaque.is_none()
        && s.target.is_none()
    {
        0
    } else {
        HUD_PACKETS_EMPTY
    };
    empty
        + glyphs(s.banner, HUD_BANNER_PACKETS)
        + glyphs(s.report_window, HUD_REPORT_WINDOW_PACKETS)
        + glyphs(s.level_window, HUD_LEVEL_WINDOW_PACKETS)
        + glyphs(s.loss_window, HUD_LOSS_WINDOW_PACKETS)
        + s.panels as u16 * HUD_PANEL_PACKETS
        + if s.readout {
            HUD_READOUT_PACKETS + HUD_READOUT_DIGIT_PACKETS * s.readout_numerals as u16
        } else {
            0
        }
        + glyphs(s.plaque, HUD_PLAQUE_PACKETS)
        + glyphs(s.target, HUD_PLAQUE_PACKETS)
        + glyphs(s.move_name, 0)
        + glyphs(s.message, HUD_MESSAGE_PACKETS)
}

/// Hblanks a census-priced battle frame's HUD costs over what the leaves'
/// intercept holds ([`LEAF_HUD_PACKETS`]), at the template tick's cost a
/// packet; negative for a frame that shows less.
pub const fn hud_template_work(s: &HudSurfaces) -> i32 {
    let d = hud_template_packets(s) as i32 - LEAF_HUD_PACKETS as i32;
    let c = d * crate::derived_cost::TEMPLATE_TICK_PACKET_CYCLES as i32;
    let h = CYCLES_PER_HBLANK as i32;
    if c >= 0 {
        (c + h / 2) / h
    } else {
        -((-c + h / 2) / h)
    }
}

/// Thousandths of an hblank a live move-VM part adds to a leaf-priced frame
/// for the actor render's list walk `FUN_8001ADA4`, which visits every node
/// of the five actor lists each frame (its view cull and set-up), the parts
/// among them. The retail interpreter (`retail-exec battle-cost --mode
/// parts`, the library's `2754` battle frames) reads the walk at `4777`
/// cycles a frame and `1764` a live part (correlation `.74`; `2298` on the
/// arts states, `2356` on the strikes'), `.82` hblanks a part that no
/// census unit carries. The leaves' fitted tick weight ([`LEAF_TICK_MILLI`])
/// holds part of it; this is the rest, fitted on the `--retail-steps` arts
/// films' `0x1E` / `0x1F` frames, which read `+.59` hblanks a live part
/// under retail with the HUD priced.
pub const LEAF_PART_WALK_MILLI: u32 = 300;

/// [`LEAF_PART_WALK_MILLI`] for `parts` live move-VM parts, in hblanks.
pub const fn leaf_part_walk_work(parts: u16) -> u16 {
    ((parts as u32 * LEAF_PART_WALK_MILLI + 500) / 1000) as u16
}

/// Hblanks a floor-clipped body's full-TMD walk costs a primitive of its
/// drawn objects, over what the census prices its linked primitives at.
/// A sinking body (`+0x42` non-zero, stored beside the sink's height at
/// `0x800504AC`) leaves the dispatcher's leaves: `FUN_80048A08` sends each of
/// its objects through `FUN_8001C204` and the TMD renderer `FUN_8002735C`,
/// which runs its GTE ops on every primitive. PCSX-Redux recordings sampled
/// a vsync at a time (`--gpu-cost`) put the pass inside `0x8002735C..` and
/// `0x8001C2xx` through the dead target's sink in state `0x20`, and nowhere
/// else; the arts films' unloaded `0x20` frames under a sink read over the
/// census by `.13` to `.19` hblanks a mesh primitive (Gimard-class `318`,
/// Orb `518`) against the same films' `0x51` frames.
pub const FLOOR_CLIP_WALK_MILLI: u32 = 160;

/// The work [`FLOOR_CLIP_WALK_MILLI`] adds for `prims` walked primitives.
pub const fn floor_clip_walk_work(prims: u32) -> u16 {
    let c = prims as u64 * FLOOR_CLIP_WALK_MILLI as u64 / 1000;
    if c > u16::MAX as u64 {
        u16::MAX
    } else {
        c as u16
    }
}

/// Instructions the `"ME"` archive reader `FUN_8002B28C` (with its
/// channel-delta codec `FUN_8002A9CC`) executes a decoded part-frame: the
/// anim commit `FUN_8004AD80` decodes a bank record's keyframe stream out of
/// the side-band slot on every party commit of a staged id `>= 0x10` (`jal
/// 0x8002B28C` at `0x8004BCC8`). Run in the retail interpreter over
/// every entry of the `readef.DAT` archives, the reader's instruction count
/// is `512` per part-frame to within `3%` (Gala's `13`-frame entries
/// `98k`, Noa's `60`-frame `481k`).
pub const ME_DECODE_STEPS_PER_PART_FRAME: u32 = 512;

/// Thousandths of a cycle the `"ME"` reader `FUN_8002B28C` spends an
/// instruction on PCSX-Redux: two an instruction and one a data access, and
/// the reader's codec works out of the scratchpad, about one access in seven
/// instructions. The retail interpreter's clock reads `2.270` to `2.281`
/// over every `readef.DAT` entry (`retail-exec`'s
/// `the_archive_reader_costs_its_cycles`).
pub const ME_DECODE_CYCLES_PER_STEP_MILLI: u64 = 2275;

/// Thousandths of a cycle the reader spends an instruction on a console's
/// and Mednafen's timing ([`CdTiming::Console`], [`CdTiming::Mednafen`]),
/// over `2152` cycles an hblank. There the reader runs out of the R3000's
/// instruction cache at one cycle an issued instruction, its codec's data on
/// the scratchpad, and the rest is main-RAM loads and cold line fills: the
/// retail interpreter's console clock (`console_clock`, Mednafen `1.29.0`'s
/// cache and load model) reads `1.153` to `1.186` over every `readef.DAT`
/// entry (`retail-exec`'s `the_archive_reader_costs_its_console_cycles`).
pub const ME_DECODE_CONSOLE_CYCLES_PER_STEP_MILLI: u64 = 1165;

/// The hblanks a bank commit's `"ME"` decode of `steps` instructions
/// (`legaia_actor_formats::me_archive::reader_steps`) adds to its pass on
/// PCSX-Redux, at the reader's cycles ([`ME_DECODE_CYCLES_PER_STEP_MILLI`]).
/// The vblank interrupts the longer frame takes are its pass's
/// ([`with_uncounted_work`]). Breakpoints on the reader's entry and on the
/// commit's return from it (`0x8004BCD0`) in the battle-end films'
/// `--cd-trace` recordings read the call at `417.6` hblanks (`gimard_solo`,
/// Vahn's `0x12`, `386200` instructions, `409` here and one interrupt inside),
/// `418.8` (`garmel`), `494.0` (Gala's `0x11`), `528.9` (`ropeway`, Noa's
/// `0x12`) and `631.8` / `632.1` (Vahn's `0x14`), where two cycles an
/// instruction read them `14` to `16` per cent under.
pub const fn me_decode_steps_work(steps: u32, timing: CdTiming) -> u16 {
    let c = match timing {
        CdTiming::PcsxRedux => {
            crate::derived_cost::hblanks(steps as u64 * ME_DECODE_CYCLES_PER_STEP_MILLI / 1000)
        }
        CdTiming::Console | CdTiming::Mednafen => {
            (steps as u64 * ME_DECODE_CONSOLE_CYCLES_PER_STEP_MILLI / 1000 + 1076) / 2152
        }
    };
    if c > u16::MAX as u64 {
        u16::MAX
    } else {
        c as u16
    }
}

/// Hblanks a party art's anim commit spends outside its `"ME"` decode on a
/// console's and Mednafen's timing: the commit `FUN_8004AD80`'s own work under
/// the member's tick `FUN_8002519C` and the seek-ahead selector's longer pass
/// (`FUN_8004DA00`). The retail interpreter's console clock on the two `0x11`
/// commit frames of a Mednafen film of `player_steal_skeleton_pre`
/// (`retail-exec battle-cost --frame-image --console-clock --mode parts`)
/// reads the tick's own cycles `39755` and `38781` where the frames before
/// read `22066` and `26327`, and the selector's `10466` against `8236` and
/// `8243`: `7.0` and `1.0` hblanks. With the decode's `61.2` the commit pass
/// costs `411` where its neighbour costs `337`, and under a shout's polls
/// that is the frame's third vsync at step `2`.
pub const ART_COMMIT_OWN_HBLANKS: u16 = 8;

/// A pass's census-priced `work` with `added` hblanks of work the census does
/// not count (an art commit's decode, the results sequencer's own passes) and
/// the vblank interrupts the added work carries the frame across: one
/// [`crate::derived_cost::VBLANK_IRQ_CYCLES`] for each vblank edge the frame
/// reaches past the ones `work` alone reaches (the census prices the
/// interrupts of the frame it was fitted on). The commit passes of the
/// battle-end films read retail's `732`, `1079` and `926` at `731`, `1079`
/// and `931`; Gala's Chain's first commit (`jou_gala_chain_open`, retail
/// `717`) stays under the step-`4` edge, where an interrupt share charged on
/// the decode alone tipped it over.
///
/// On a console's and Mednafen's timing the blanks and their handlers are
/// that clock's ([`crate::console_cost::with_added_work`]).
pub fn with_uncounted_work(work: u16, added: u16, timing: CdTiming) -> u16 {
    if added == 0 {
        return work;
    }
    if timing != CdTiming::PcsxRedux {
        return crate::console_cost::with_added_work(work, added);
    }
    let irq = crate::derived_cost::VBLANK_IRQ_CYCLES as u64;
    let hb = |c: u64| crate::derived_cost::hblanks(c);
    let base = u64::from(work);
    let edges = |w: u64| w / u64::from(HBLANKS_PER_VSYNC);
    let mut total = base + u64::from(added);
    loop {
        let crossed = edges(total).saturating_sub(edges(base));
        let next = base + u64::from(added) + hb(crossed * irq);
        if next == total {
            break;
        }
        total = next;
    }
    total.min(u64::from(u16::MAX)) as u16
}

/// [`me_decode_steps_work`] on the per-part-frame law
/// ([`ME_DECODE_STEPS_PER_PART_FRAME`]), for a clip whose entry's own count
/// is not known.
pub const fn me_decode_work(parts: u32, frames: u32, timing: CdTiming) -> u16 {
    let steps = parts as u64 * frames as u64 * ME_DECODE_STEPS_PER_PART_FRAME as u64;
    me_decode_steps_work(
        if steps > u32::MAX as u64 {
            u32::MAX
        } else {
            steps as u32
        },
        timing,
    )
}

/// The results sequencer `FUN_8004E568`'s own work on its two heavy passes,
/// in hblanks over the `2` an ordinary pass spends returning from its head:
/// phase 2's (the voice bank's install, `jal 0x8001E54C` at `0x8004ED68`,
/// and the second read's start) and the results frame's (the spoils, the
/// reward windows' build). Breakpoints on the sequencer's call and return in
/// the frame driver (`jal 0x8004E568` at `0x800470E4`, then `0x800470EC`) in
/// seven battle-end films' `--cd-trace` recordings read the two at `33.2` to
/// `35.0` and `31.8` to `34.0`, every other sequencer pass under `12`. The
/// first is the pass that moves the phase word `2 -> 4`: ten won films cost
/// `29` to `43` over their load hold's median there, and within `10` of it
/// on the pose pick's. The results frame is often the pose's commit pass
/// (`gimard_solo`, `ropeway`, Gala's, Rikuroa's), where these hblanks belong
/// to the frame the decode carries over the step-`4` edge.
pub const VICTORY_BANK_PASS_WORK: u16 = 32;
/// See [`VICTORY_BANK_PASS_WORK`].
pub const VICTORY_RESULTS_PASS_WORK: u16 = 31;

/// One battle frame's linked primitives by class, as the scene host's census
/// counts them on the dispatcher leaves' own rules
/// (`legaia_engine_scene_host::battle_link_census::LinkCount`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LinkClasses {
    pub stage: u32,
    pub grid: u32,
    pub bodies: u32,
    pub ghosts: u32,
    pub shadows: u32,
    pub effects: u32,
    pub sprites: u32,
    pub trails: u32,
}

/// The intercept of [`leaf_frame_work`]: the frame's work that no counted
/// unit carries, in hblanks.
pub const LEAF_FRAME_BASE: u16 = 34;
/// What the ground grid's walk of every cell adds while the grid draws
/// (`FUN_801D02C0`'s first pass, [`crate::derived_cost::GRID_FIXED_CYCLES`]
/// on the retail interpreter; `FUN_8001D058` skips the routine while bit 3
/// of `0x1F800394` is clear). Fitted on a flag that also read the backdrop
/// pair; a frame that draws the pair without the grid does not carry it
/// (`WorldToggles::battle_leaf_grid_walk`).
pub const LEAF_BACKDROP_WORK: u16 = 74;
/// Thousandths of an hblank per unit, in the order of [`leaf_units`]:
/// triangles linked, off screen, culled; quads linked, off screen, culled;
/// dispatcher objects; ghost draws; visible grid cells; swept-band packets;
/// ground-shadow packets.
pub const LEAF_UNIT_MILLI: [u32; 11] = [138, 132, 49, 103, 118, 30, 605, 717, 290, 1259, 438];
/// Thousandths of the effects' tick price (`World::battle_frame_tick_cost`)
/// the fit reads on these frames.
pub const LEAF_TICK_MILLI: u32 = 426;

/// What a seated party member adds to a battle frame outside the units
/// [`leaf_frame_work`] counts, in cycles: its actor's pass through the tick
/// walk `FUN_8002519C`, its share of the frame driver `FUN_80046A20` and
/// its HUD row's packets in the template tick `FUN_8004DA00`. The retail
/// interpreter (`retail-exec battle-cost --mode parts`) reads those three at
/// `16231` / `11752` / `6969` cycles on a lone Vahn
/// (`battle_rikuroa_party_vahn_chain_open`) and `34671` / `18446` / `9484`
/// on a full party (`battle_jou_party_vahn_chain_open`), `13825` a member.
/// The leaves' fit stands on full parties, so its intercept holds three;
/// unpriced, every film of a one-member party read `11..12` hblanks over
/// retail on its unloaded census frames, against `1.2` on full parties.
pub const LEAF_PARTY_MEMBER_CYCLES: u32 = 13_825;

/// [`LEAF_PARTY_MEMBER_CYCLES`] for the seats a party of `members` leaves
/// empty, in hblanks: what [`leaf_frame_work`]'s full-party intercept
/// overcounts.
pub const fn leaf_party_shortfall(members: u8) -> u16 {
    let empty = 3u32.saturating_sub(if members == 0 { 1 } else { members as u32 });
    ((empty * LEAF_PARTY_MEMBER_CYCLES + CYCLES_PER_HBLANK / 2) / CYCLES_PER_HBLANK) as u16
}

/// The effect walker's share of a leaf-priced battle frame, in hblanks: the
/// branches its walks took since the last priced pass at the retail walker's
/// own cycles ([`crate::derived_cost::walker_cycles`], counted in
/// `retail-exec`), less the call and the one sweep every frame makes, which
/// [`LEAF_FRAME_BASE`] already holds. Unscaled: these are instruction counts,
/// not a fitted weight.
///
/// The flat price a live child ([`EFFECT_POOL_CHILD_COST_MILLI`] at
/// [`LEAF_TICK_MILLI`]) sees no retired child, and the walker's dearest
/// branch is a retired child's overrun advance: inside Caruban's Fire Breath
/// on a lone Vahn (a recording's state at vsync `132`, `retail-exec
/// battle-cost --mode parts`) `506` of them cost `35` hblanks of a `549`
/// frame, the census reads the runner's primitives within a few, and the
/// flat price read the breath's flame frames `30` to `70` under retail's.
pub fn leaf_walker_work(c: &EffectWalkCounts) -> u16 {
    use crate::derived_cost as d;
    let fixed = u64::from(d::WALKER_CALL_CYCLES) + u64::from(d::WALKER_SWEEP_CYCLES);
    d::hblanks(d::walker_cycles(c).saturating_sub(fixed)).min(u64::from(u16::MAX)) as u16
}

/// The kind-4 ring builds of a leaf-priced battle frame past the bodies'
/// ground shadows, in hblanks: each effect node the ring builder
/// `FUN_80028158` meshes this frame at its own cycles
/// ([`crate::derived_cost::DerivedUnits::effect_build_cycles`]). The leaves'
/// fit prices such a node's links and its part's tick, not its build, and
/// the fit's frames hold a shadow's build a body. Unscaled, like
/// [`leaf_walker_work`]: on the retail runner inside Zeto's Call Wave
/// (`garmel_zeto_pre_call_wave`, states at vsyncs `104`, `404` and `560`)
/// the builder runs `27` to `38` times a frame for `74` to `107` hblanks,
/// which the leaves read `60` to `100` under.
pub fn leaf_build_work(u: &crate::derived_cost::DerivedUnits) -> u16 {
    crate::derived_cost::hblanks(u64::from(u.effect_build_cycles)).min(u64::from(u16::MAX)) as u16
}

/// What [`leaf_frame_work`]'s own terms carry of the bank-2 saving
/// ([`crate::derived_cost::PrimTally::bank2_saved_cycles`]), in millionths of
/// an hblank: [`leaf_units`]' eleven, the base and the ground grid. About half
/// the library's kind-18 / kind-19 links run on bank 2, so a price fitted over
/// them holds the average saving already; only a frame's departure from it is
/// left to take off. Each is the least-squares weight of the saving on the
/// fit's own terms over the fit's own film sets, from the census's counts
/// alone: no recorded frame cost and no film score enters it.
pub const LEAF_BANK2_HELD_MICRO: [i32; 13] = [
    1491, -1884, 639, 8172, -2286, -4824, -31_947, 696_453, 75_407, 4598, 27_539, -1_829_194,
    -8_702_304,
];
/// [`LEAF_BANK2_HELD_MICRO`] for every leaf's passes at their own paths
/// ([`crate::derived_cost::PrimTally::path_cycles`]): what is left is how a
/// frame's primitives depart, inside a topology and fate, from the average
/// leaf and path the fitted price stands on.
pub const LEAF_PATH_HELD_MICRO: [i32; 13] = [
    134_835, 127_855, 34_845, 92_490, 102_062, 56_735, 39_450, -2_354_482, -143_322, -61_293,
    -74_515, 3_207_542, 19_997_605,
];

/// `cycles` less what the leaves' own terms hold of them, in hblanks.
fn leaf_departure(
    cycles: u32,
    held: &[i32; 13],
    u: &crate::derived_cost::DerivedUnits,
    shadows: u32,
) -> i32 {
    use crate::derived_cost as d;
    let own = u64::from(cycles) * 1_000_000 * d::PCSX_CYCLES_PER_HBLANK_DEN
        / d::PCSX_CYCLES_PER_HBLANK_NUM;
    let mut micro = own as i64 - i64::from(held[11]);
    if u.grid_cells.is_some() {
        micro -= i64::from(held[12]);
    }
    for (n, h) in leaf_units(u, shadows).iter().zip(held) {
        micro -= i64::from(*n) * i64::from(*h);
    }
    (micro + 500_000).div_euclid(1_000_000) as i32
}

/// What a leaf-priced frame's bank-2 bodies move its work, in hblanks: the
/// cycles handler bank 2's shorter leaves save on them
/// ([`crate::derived_cost::PrimTally::bank2_saved_cycles`], the dispatcher's
/// pick at `0x800434D8..0x800434E8`) past the share the fitted prices hold
/// ([`LEAF_BANK2_HELD_MICRO`]). Positive on a frame with fewer bank-2
/// primitives than its units stand for.
pub fn leaf_bank2_work(u: &crate::derived_cost::DerivedUnits, shadows: u32) -> i32 {
    -leaf_departure(
        u.prims.bank2_saved_cycles,
        &LEAF_BANK2_HELD_MICRO,
        u,
        shadows,
    )
}

/// What a leaf-priced frame's primitives move its work at each one's own leaf
/// and path, in hblanks, past what the fitted prices hold
/// ([`LEAF_PATH_HELD_MICRO`]): [`leaf_bank2_work`] for every leaf, its near
/// rejects and off-screen tests in.
pub fn leaf_path_work(u: &crate::derived_cost::DerivedUnits, shadows: u32) -> i32 {
    leaf_departure(u.prims.path_cycles, &LEAF_PATH_HELD_MICRO, u, shadows)
}

/// What a leaf-priced frame's weapon trails cost over the swept-band unit
/// their packets are priced at ([`LEAF_UNIT_MILLI`]), in hblanks: the sweep
/// driver's capture walk and its band calls at their own cycles
/// ([`crate::derived_cost::DerivedUnits::trail_sweep_cycles`],
/// [`crate::derived_cost::TRAIL_BAND_CYCLES`] a pair of packets), less the
/// fitted unit on the same packets. Unscaled, like [`leaf_walker_work`].
///
/// The fitted unit is a price a packet, and the walk is not one: the driver
/// decodes the body's pose again at up to sixteen cursors a frame
/// (`FUN_80048310`, `jal 0x8004998c` at `0x8004836C`), each decode on the
/// stream's objects and on whether its cursor stands between two keyframes.
/// Inside Tri-Somersault's slow motion the walk and its bands cost `81` to
/// `106` hblanks a frame on the retail interpreter, where the unit prices
/// the frame's `34` packets `43`.
pub fn leaf_trail_sweep_work(u: &crate::derived_cost::DerivedUnits) -> i32 {
    use crate::derived_cost as d;
    let own = u64::from(u.trail_sweep_cycles)
        + u64::from(u.weapon_trail_packets / 2) * u64::from(d::TRAIL_BAND_CYCLES);
    let unit = (u64::from(u.weapon_trail_packets) * u64::from(LEAF_UNIT_MILLI[9]) + 500) / 1000;
    d::hblanks(own) as i32 - unit as i32
}

/// The units [`leaf_frame_work`] prices, in [`LEAF_UNIT_MILLI`]'s order.
pub const fn leaf_units(u: &crate::derived_cost::DerivedUnits, shadows: u32) -> [u32; 11] {
    [
        u.prims.tris_linked,
        u.prims.tris_off_screen,
        u.prims.tris_culled,
        u.prims.quads_linked,
        u.prims.quads_off_screen,
        u.prims.quads_culled,
        u.objects,
        u.ghosts,
        match u.grid_cells {
            Some(n) => n,
            None => 0,
        },
        u.trail_packets,
        shadows,
    ]
}

/// A census-priced battle frame's work on the dispatcher leaves' own counts
/// (`WorldToggles::battle_census_retail_culls`): each primitive by its fate
/// and topology, the objects, ghosts, grid cells, swept bands and shadows,
/// with the effects' tick price scaled by [`LEAF_TICK_MILLI`].
///
/// Fitted on the PCSX-Redux recordings' unpolled census-priced frames of the
/// party-arts, monster-strike and enemy-cast film sets against the census on
/// the paired engine tick, whose counts on these rules land within a few
/// primitives of the GPU table's (`--gpu-cost`). Each set held out of the fit
/// reads rms `24` / `14` / `30` hblanks against the one-price line's `30` /
/// `27` / `39`, and the step right on `.96` / `.98` / `.92` of frames against
/// `.93` / `.97` / `.91` (`docs/subsystems/battle-stage-camera/frame-cost-leaves.md`, "Priced
/// unit by unit").
pub const fn leaf_frame_work(
    u: &crate::derived_cost::DerivedUnits,
    shadows: u32,
    backdrop: bool,
    tick_cost: u16,
) -> u16 {
    let n = leaf_units(u, shadows);
    let mut milli = tick_cost as u64 * LEAF_TICK_MILLI as u64;
    let mut i = 0;
    while i < n.len() {
        milli += n[i] as u64 * LEAF_UNIT_MILLI[i] as u64;
        i += 1;
    }
    let base = LEAF_FRAME_BASE as u64
        + if backdrop {
            LEAF_BACKDROP_WORK as u64
        } else {
            0
        };
    let w = base + (milli + 500) / 1000;
    if w > u16::MAX as u64 {
        u16::MAX
    } else {
        w as u16
    }
}

/// The intercept of [`regrounded_leaf_frame_work`], in hblanks: the frame's
/// work no counted unit carries, interrupts in.
pub const REGROUNDED_LEAF_BASE_MILLI: u32 = 64_789;
/// Thousandths of an hblank per unit of [`regrounded_leaf_frame_work`], in
/// [`leaf_units`]' order. The primitives, objects and ghosts are fitted on the
/// retail interpreter's own frames; the grid's cells are the walk's own cycles
/// ([`crate::derived_cost::GRID_CELL_CYCLES`]); the swept bands keep
/// [`LEAF_UNIT_MILLI`]'s price; a ground shadow's packet is the ring builder's
/// own (`FUN_80028158`, `10.8` hblanks for three bodies' `72` packets).
pub const REGROUNDED_LEAF_UNIT_MILLI: [u32; 11] =
    [115, 118, 50, 105, 93, 36, 280, 9958, 181, 1259, 150];
/// Thousandths of an hblank each drawn body adds outside the dispatcher: its
/// draw `FUN_80048A08`, its pose decode `FUN_8004998C` and its pass through
/// the tick walk. The interpreter reads the first two at about `9` hblanks a
/// body on the ropeway exit fade; fitted beside the other units, `12.1`.
pub const REGROUNDED_LEAF_BODY_MILLI: u32 = 12_139;

/// A census-priced battle frame's work on the retail interpreter's own frames
/// (`WorldToggles::battle_leaf_regrounded`): [`leaf_frame_work`]'s units with
/// the ground grid at its walk's own cycles
/// ([`crate::derived_cost::GRID_FIXED_CYCLES`] while it draws, and a cell's),
/// a shadow packet at its builder's, and each drawn body's draw, decode and
/// tick as their own term, which the fitted line's shadow price stood in for.
///
/// Fitted by least squares on the interpreter's frames (`retail-exec
/// battle-cost --mode parts`) of the library's battle states and the states
/// recorded inside films, frames with no live effect child and outside the
/// summon and capture bands, against the ring entry with the interrupts the
/// frame's window crosses (`derived_cost::with_vblank_irqs`) and the party
/// shortfall ([`leaf_party_shortfall`]) added back. Half the fights fit, the
/// other half held out: the fitted line reads the held half `+4.2` over at rms
/// `15.8` hblanks, this `-0.8` at `14.3`; on the effect frames (walker and
/// effect builds taken out) `+3.9` at `19.7` against `-4.6` at `19.1`, before
/// the effects' tick price both add.
pub const fn regrounded_leaf_frame_work(
    u: &crate::derived_cost::DerivedUnits,
    shadows: u32,
    backdrop: bool,
    tick_cost: u16,
) -> u16 {
    let n = leaf_units(u, shadows);
    let mut milli = tick_cost as u64 * LEAF_TICK_MILLI as u64
        + REGROUNDED_LEAF_BASE_MILLI as u64
        + u.bodies as u64 * REGROUNDED_LEAF_BODY_MILLI as u64;
    let mut i = 0;
    while i < n.len() {
        milli += n[i] as u64 * REGROUNDED_LEAF_UNIT_MILLI[i] as u64;
        i += 1;
    }
    if backdrop {
        milli += crate::derived_cost::GRID_FIXED_CYCLES as u64 * 1000 / CYCLES_PER_HBLANK as u64;
    }
    let w = (milli + 500) / 1000;
    if w > u16::MAX as u64 {
        u16::MAX
    } else {
        w as u16
    }
}

/// Hblanks a battle-end pass that starts a data read costs over its work:
/// `CdlSetloc`, `CdlSetmode` (`0xA0`) and `CdlReadN`, each `CdControl` waiting in
/// `CdSync` on its acknowledge interrupt, through the queue `FUN_8003E800`. The
/// ropeway battle end's `--cd-trace` recording reads such passes `7` to `44`
/// over their neighbours, `22` on the mean of ten.
pub const END_READ_START_WORK: u16 = 22;

/// A battle end's data read as the pricing times it: the win-pose archive,
/// the pose's voice clip and the reward bank under the load hold, and the
/// teardown staging's six under the results or behind a flee
/// (`legaia_engine_battle::victory::TeardownLoad`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndRead {
    /// The display tick of the pass that issued it.
    pub at: u64,
    /// Where in that pass its command goes out, in cycles
    /// (`grounded_cost::END_READ_AT_CYCLES`, or the side-band transfer SM's
    /// `grounded_cost::SIDE_BAND_READ_AT_CYCLES`).
    pub sent: u64,
    /// Its sectors.
    pub sectors: u32,
    /// Where the head stood and where the read opens, on a drive that takes
    /// time to seek.
    pub place: Option<(u32, u32)>,
}

/// The work a battle frame whose census counts `linked` primitives costs
/// ([`LINKED_FRAME_BASE`], [`LINKED_WORK_MILLI`]), in hblanks, with
/// [`LINKED_BACKDROP_WORK`] while the backdrop pair or the grid draws.
pub const fn linked_frame_work(linked: u32, backdrop: bool) -> u16 {
    let base = LINKED_FRAME_BASE as u32
        + if backdrop {
            LINKED_BACKDROP_WORK as u32
        } else {
            0
        };
    let c = base + (linked as u64 * LINKED_WORK_MILLI as u64 / 1000) as u32;
    if c > u16::MAX as u32 {
        u16::MAX
    } else {
        c as u16
    }
}

/// What a frame the clip's polls load costs over its work, in thousandths,
/// when the work is the frame's own ([`polygon_frame_work`]): the median of
/// the `--cd-trace` recordings' polled state-and-arm medians, cost over cost
/// less the CD interrupt spans (`2.78`, tenth to ninetieth percentile of the
/// fully polled `2.70..2.85`). [`XA_POLL_COST_RATIO_MILLI`] is the same
/// measurement over the action-state table, which reads such frames low.
pub const XA_POLL_WORK_RATIO_MILLI: u32 = 2780;

/// What a frame of `work` hblanks of its own costs under a clip's polls on
/// PCSX-Redux ([`XA_POLL_WORK_RATIO_MILLI`]).
pub const fn xa_polled_work_cost(work: u16) -> u16 {
    let c = (work as u32 * XA_POLL_WORK_RATIO_MILLI + 500) / 1000;
    if c > u16::MAX as u32 {
        u16::MAX
    } else {
        c as u16
    }
}

/// What a frame of `work` hblanks of its own costs under a module line's polls
/// at `ratio_milli` thousandths of it ([`xa_polled_work_cost`] at
/// [`XA_POLL_WORK_RATIO_MILLI`]).
pub const fn module_line_polled_cost(work: u16, ratio_milli: u32) -> u16 {
    let c = (work as u32 * ratio_milli + 500) / 1000;
    if c > u16::MAX as u32 {
        u16::MAX
    } else {
        c as u16
    }
}

/// What a frame an arts shout's polls load costs over the census's work of the
/// same pass ([`linked_frame_work`]), in thousandths. The census prices a pass's
/// own work, which under the polls reads below retail's: the work left between
/// the CD interrupt spans carries the exception exits too
/// ([`ARTS_SHOUT_POLL_WORK_RATIO_MILLI`]). Fitted over `--cd-trace` recordings of
/// four arts (Flying Knee, Tri-Somersault, Gala's Chain, Sonic Javelin), each
/// polled frame's cost over the engine's census work on the paired tick: the
/// films' medians read `3.06` to `3.38`, and over their `73` polled frames
/// `3.2` puts the frame's span on retail's vsync count for `35` where
/// [`XA_POLL_WORK_RATIO_MILLI`] puts `21`, short on `51` of them.
pub const ARTS_SHOUT_CENSUS_RATIO_MILLI: u32 = 3200;

/// What a frame of census `work` hblanks costs under an arts shout's polls
/// ([`ARTS_SHOUT_CENSUS_RATIO_MILLI`]).
pub const fn arts_shout_census_cost(work: u16) -> u16 {
    let c = (work as u32 * ARTS_SHOUT_CENSUS_RATIO_MILLI + 500) / 1000;
    if c > u16::MAX as u32 {
        u16::MAX
    } else {
        c as u16
    }
}

/// What a pass of the battle-entry sweep costs ahead of the stage load: the
/// frame driver's own work with no stage, model or HUD up yet. The passes
/// that open at entry counters `0x80` to `0x83` read `95..98` hblanks on
/// every PCSX-Redux film of an opening (`rim_elm_queen_bee_battle`,
/// `vozz_genesis_tree_songi`, a walked `noaru` fight), so they run at step
/// `1` until the loader's pass.
pub const ENTRY_PRE_LOAD_PASS_COST: u16 = 96;

/// PCSX-Redux cycles the sound-source loader's copy `FUN_8001A8B0` spends a
/// byte: its loop is six instructions and two data accesses
/// (`lbu` / `addiu` / `addiu` / `sb` / `bne` / `addiu`, `0x8001A8BC..0x8001A8D0`).
pub const SOUND_ATTACH_COPY_CYCLES_PER_BYTE: u32 = 14;

/// The bytes the battle-track attach copies out of each battle bundle
/// `0x36F + N` (extraction `877 + N`): its VAB header chunk (type `0`) and its
/// SEQ chunk (type `2`). The VAG bodies (type `1`) go to the SPU by DMA
/// (`FUN_8002630C`) and cost the CPU a few hblanks whatever their size. Pinned
/// against the disc by `engine-scene-host/tests/battle_bank_bgm_disc.rs`.
pub const BATTLE_BUNDLE_COPY_BYTES: [u32; 10] = [
    17964, 25720, 26728, 29804, 32172, 23844, 27808, 28576, 31464, 31068,
];

/// Hblanks of the completion arm's attach beside its copies: the bodies' SPU
/// transfer, the source stop `FUN_800266E0` and the attach `FUN_80026478`.
/// The retail interpreter (`crates/retail-exec`) reads `9.7` on a walked
/// `noaru` fight's completion frame, where the whole arm costs `126.9` and the
/// copies `117.2`.
pub const SOUND_ATTACH_OVERHEAD_HBLANKS: u32 = 10;

/// What the battle intro's completion arm adds to its frame when it attaches
/// battle bundle `bundle` (`0` for `0x36F`): `FUN_8001E54C(5, bundle, 0)`
/// walks the bundle's chunk chain and copies the header and the score into
/// the sound source byte by byte (`0x801CF91C..0x801CF930`).
pub fn battle_bundle_attach_cost(bundle: usize) -> Option<u16> {
    let bytes = *BATTLE_BUNDLE_COPY_BYTES.get(bundle)?;
    use crate::derived_cost::{
        PCSX_CYCLES_PER_HBLANK_DEN as DEN, PCSX_CYCLES_PER_HBLANK_NUM as NUM,
    };
    let cycles = u64::from(bytes) * u64::from(SOUND_ATTACH_COPY_CYCLES_PER_BYTE);
    let hblanks = (cycles * DEN + NUM / 2) / NUM;
    Some(hblanks as u16 + SOUND_ATTACH_OVERHEAD_HBLANKS as u16)
}

/// PCSX-Redux cycles the tile shatter's per-record emitter `FUN_801D0E54`
/// spends on a record it draws: its ten-primitive object build (`1013`) and
/// the dispatcher `FUN_80043390` over it (`1336`). The retail interpreter
/// (`crates/retail-exec`) reads `2343..2350` a drawn record on every step-`1`
/// frame of a walked `noaru` fight's shatter; the early frames, whose records
/// still face the camera flat, link more faces and read `2500..2700`.
pub const SHATTER_TILE_DRAWN_CYCLES: u32 = 2349;

/// PCSX-Redux cycles `FUN_801D0E54` spends on a retired record: the progress
/// gate (`slti v0,v0,0x1000` at `0x801D0E84`) and the epilogue, `48` on
/// every retired record the interpreter walked.
pub const SHATTER_TILE_RETIRED_CYCLES: u32 = 48;

/// Records the shatter walks a frame (`FUN_801D0D24`, `0x100` at `0x5C`).
pub const SHATTER_TILE_RECORDS: u32 = 256;

/// Hblanks of an intro frame beside its style's emitter on a step of `1`: the
/// frame driver, the transition tick and the tile walk's own loop. The retail
/// interpreter reads `53.7..54.9` over every step-`1` frame of the walked
/// `noaru` fight's shatter (the frame's ring entry less its records).
pub const INTRO_FRAME_BASE_HBLANKS: u32 = 54;

/// The tile shatter's own work on its completion frame, from the records
/// that frame's walk still draws (`render-kernels`
/// `battle_intro_tiles::shatter_live_at_completion`): the frame's base, each
/// record at its emitter's cost, and the vblank interrupt the frame's work
/// spans ([`crate::derived_cost::VBLANK_IRQ_CYCLES`]: the interpreter takes
/// none). The walked `noaru` fight's `35` records read `109` (PCSX-Redux's
/// frame less its attach: `106`).
pub fn shatter_completion_work(drawn: u16) -> u16 {
    use crate::derived_cost::{VBLANK_IRQ_CYCLES, hblanks};
    let drawn = u32::from(drawn).min(SHATTER_TILE_RECORDS);
    let records = u64::from(drawn * SHATTER_TILE_DRAWN_CYCLES)
        + u64::from((SHATTER_TILE_RECORDS - drawn) * SHATTER_TILE_RETIRED_CYCLES)
        + u64::from(VBLANK_IRQ_CYCLES);
    (u64::from(INTRO_FRAME_BASE_HBLANKS) + hblanks(records)) as u16
}

/// The intro's own work on its completion frame, by style (`DAT_801D2460`)
/// and sub-style (`DAT_801D2464`), beside the attach. The tile shatter (style
/// `2`) is priced from the records its walk still draws on that frame
/// (`drawn`, [`shatter_completion_work`]); with no count it takes the films'
/// measurements, `109` for sub-styles `0` / `1` (three walked random fights,
/// `106..112`) and `217` for sub-style `2` (`rim_elm_queen_bee_battle`). The spin-up's is
/// one constant for every fight: `FUN_801D0370` builds a packet for all `0x488`
/// records each frame whether a record still draws, so its walk costs `413.5`
/// hblanks on `vozz_genesis_tree_songi`'s completion frame (the interpreter on
/// the seeder's grid, `431..433` over four seeds) beside about `157` of the
/// frame driver's other work; the film's frame clamps and its last whole
/// intro frame reads `575`.
///
/// The scatter, the curtain and the swirl are measured on one walked `map03`
/// fight whose init was handed another first monster
/// (`autorun_battle_entry_timeline.lua`), the attach of bundle `0x36F` taken
/// off: the scatter's completion frames store `591`, `639` and `716` on
/// sub-styles `0..=2` and open the fight on step `3`, the curtain's `329` on
/// step `2`, and the swirl's frames stand on the ring's clamp from its late
/// phase on and open it on step `4`.
pub fn intro_completion_work(style: u8, sub_style: u8, drawn: Option<u16>) -> Option<u16> {
    match (style, sub_style, drawn) {
        (2, 0..=2, Some(n)) => Some(shatter_completion_work(n)),
        (2, 0 | 1, None) => Some(109),
        (2, 2, None) => Some(217),
        (1, _, _) => Some(575),
        (0, 0, _) => Some(464),
        (0, 1, _) => Some(512),
        (0, 2, _) => Some(589),
        (3, _, _) => Some(202),
        (4, _, _) => Some(700),
        _ => None,
    }
}

/// What the battle intro's completion frame costs: the intro's own work and
/// the attach of the battle track, when the sound set loads one. The step that
/// frame reads is the one the battle-entry sweep's first pass runs on: the
/// game-mode transition `FUN_80016230` zeroes the cost ring and leaves
/// `0x1F800393` as the frame left it.
/// REF: FUN_801CF5BC (`0x801CF8BC..0x801CF930`), FUN_8001E54C, FUN_80016230
pub fn intro_completion_frame_cost(
    style: u8,
    sub_style: u8,
    bundle: Option<usize>,
    drawn: Option<u16>,
) -> Option<u16> {
    let work = intro_completion_work(style, sub_style, drawn)?;
    let attach = match bundle {
        Some(b) => battle_bundle_attach_cost(b)?,
        None => 0,
    };
    Some(work.saturating_add(attach))
}

/// What the pass after a clip's cue costs over its base: Amethyst's Heal's
/// `507` against the lone member's `0x3E` frames near `385`.
pub const XA_STREAM_ONSET_COST: u16 = 122;

/// Hblanks from the opening of an arts shout's pass to the clip's first poll
/// on PCSX-Redux when the drive already stands on the clip's file. The battle
/// seek-ahead selector (`FUN_8004DA00`) parks the head on the acting member's
/// long bank `(char - 1) * 2` (`0x8004DAFC`) for an Attack whenever the drive
/// is idle, so a shout from that bank (`FUN_8004C140` -> `FUN_8003D53C`) seeks
/// nowhere: `--cd-trace` recordings of Frost Breath, Dragon Fangs' third line,
/// Tri-Somersault's third and Rogue Flame issue the `CdlSeekL` `35k..50k`
/// cycles into the frame and `CdlReadS` `21k` after it, so the polls load the
/// shout's own pass (Frost Breath's runs `8` vsyncs).
pub const ARTS_SHOUT_PARKED_POLL_HBLANKS: u32 = 31;

/// Hblanks from the opening of an arts shout's pass to the clip's first poll
/// on PCSX-Redux when the clip lies in another file than the parked bank:
/// PCSX-Redux answers the seek in `1827k` cycles whatever its distance (every
/// such seek of the arts and enemy `--cd-trace` recordings), issued `255k..320k`
/// cycles into the frame. The shout's own pass runs out unloaded and the
/// polls open part way into the next (Dragon Fangs' first line: `CdlReadS`
/// `0.66` vsyncs into the pass after the cue, which runs `7` vsyncs).
pub const ARTS_SHOUT_SEEK_POLL_HBLANKS: u32 = 983;

/// Vsyncs an arts shout's polls run past its span, counted from its
/// `CdlReadS`: the stop watch `FUN_8003D764` polls `GetlocL` / `GetStat` until
/// the head passes the end sector the player set `span * 150 / 60` sectors on
/// (`0x8003D698..0x8003D6D8`), then issues the `Pause`. `--cd-trace`
/// recordings of Gala's Chain (`jou_gala_chain_open`, span `48`) and Sonic
/// Javelin (`ropeway_noa_sonic_javelin_open`, span `44`) read `62.3` and
/// `58.2` vsyncs from `CdlReadS` to `Pause`, both `14` past the span; the
/// seek's `3.24` vsyncs come before the read. [`XA_READ_TAIL_VSYNCS`] is the
/// drive word's later clear, counted from the cue.
pub const ARTS_SHOUT_READ_TAIL_VSYNCS: u16 = 14;

/// Hblanks from an arts shout's `CdlReadS` to the stop watch's `Pause`, past
/// the clip's span, on PCSX-Redux, before the span's own share
/// ([`ARTS_SHOUT_SPAN_MILLI_HBLANKS`]): `13.7` vsyncs. `--cd-trace`
/// recordings of the party-arts film set time twenty-six shouts, spans `44`
/// to `366` vsyncs (Sonic Javelin, Flying Knee, the Chains, Slash Kick, the
/// Hyper Arts' lines, the Super Arts' four each): the `Pause` goes out `14`
/// vsyncs past a `44`-vsync span, `16` past the Super Arts' `180` and `18`
/// past Frost Breath's `366`, the same law a module line's tail reads
/// ([`xa_read_tail_vsyncs`]).
pub const ARTS_SHOUT_READ_TAIL_HBLANKS: u32 = 3606;

/// Thousandths of an hblank an arts shout's read takes a vsync of its span:
/// `1.012` vsyncs. The emulator defers a sector while a poll's interrupt is
/// pending, so the head runs that far behind the double-speed clock
/// ([`ARTS_SHOUT_READ_TAIL_HBLANKS`]).
pub const ARTS_SHOUT_SPAN_MILLI_HBLANKS: u32 = 266_140;

/// Hblanks an arts shout's polls load the frame for, counted from the
/// opening of the cue's pass: the `wait` hblanks to the read
/// ([`ARTS_SHOUT_PARKED_POLL_HBLANKS`], [`ARTS_SHOUT_SEEK_POLL_HBLANKS`]),
/// the clip's `span` at the head's pace and the tail to the `Pause`
/// ([`ARTS_SHOUT_READ_TAIL_HBLANKS`]). About `span * 1.012 + 14` vsyncs on a
/// parked shout and `span * 1.012 + 17.5` on a seeking one, where the cue's
/// span plus the drive word's tail ([`XA_READ_TAIL_VSYNCS`]) reads
/// `span + 20` for both. Sonic Javelin's `44`-vsync shout pauses in the
/// last hblanks of the vsync `61` after its commit frame opens, and the
/// frame that opens on the next runs unloaded; Dragon Fangs' parked
/// `180`-vsync line pauses `196` after its own.
pub const fn arts_shout_window_hblanks(wait: u32, span: u16) -> u32 {
    wait + ARTS_SHOUT_READ_TAIL_HBLANKS + (span as u32 * ARTS_SHOUT_SPAN_MILLI_HBLANKS + 500) / 1000
}

/// Hblanks from an arts shout's `CdlReadS` to the stop watch's `Pause`, past
/// the clip's sectors, before the sectors' own share
/// ([`ARTS_SHOUT_SECTOR_MILLI_HBLANKS`]): `13.6` vsyncs
/// ([`arts_shout_sector_window_hblanks`]).
pub const ARTS_SHOUT_SECTOR_TAIL_HBLANKS: u32 = 3589;

/// Thousandths of an hblank an arts shout's read takes a sector of its clip:
/// `1.013` double-speed sector periods, the emulator deferring a sector
/// while a poll's interrupt is pending.
pub const ARTS_SHOUT_SECTOR_MILLI_HBLANKS: u32 = 106_592;

/// The sectors the clip player sets an arts shout's end on: `span * 150 / 60`
/// whole sectors past the clip's first (`0x8003D698..0x8003D6D8`). The
/// division truncates, so a clip of an odd span ends half a sector, a fifth
/// of a vsync, sooner than its span reads.
pub const fn arts_shout_sectors(span: u16) -> u32 {
    span as u32 * 150 / 60
}

/// [`arts_shout_window_hblanks`] counted in the clip's sectors, the law the
/// grounded frame cost ends a shout's polls on. `--cd-trace` recordings of
/// thirty-one shouts, spans `44` to `366` vsyncs (the party-arts set's, and
/// Cyclone, Side Kick and Hyper Elbow), read the `CdlReadS` to `Pause` time
/// at `18` hblanks rms on this line (`10` on the spans under `100`) and `46`
/// on the span's own: the odd spans (`45`, `51`, `61`, `75`, `77`, `87`)
/// pause `.13` to `.25` vsyncs under the even ones. A quarter vsync decides
/// whether the pass behind the last polled one runs loaded: Cyclone's `75`
/// pauses `89.36` vsyncs past its read, `89.4` here and `89.6` on the span.
pub const fn arts_shout_sector_window_hblanks(wait: u32, span: u16) -> u32 {
    wait + ARTS_SHOUT_SECTOR_TAIL_HBLANKS
        + (arts_shout_sectors(span) * ARTS_SHOUT_SECTOR_MILLI_HBLANKS + 500) / 1000
}

/// Hblanks into a pass that its anim commit reaches the voice site on a
/// console's clock, outside the commit's `"ME"` decode: the retail
/// interpreter's clock at the clip player's `CdlSetloc` on the steal's two
/// shout commits (`178185` and `176776` cycles of the pass, `135123` of them
/// the decode, `retail-exec frame-cost --frame-image --console-clock --marks`).
pub const COMMIT_VOICE_HBLANKS: u32 = 20;

/// What a frame an arts shout's polls load costs over the work of the same
/// pass unloaded, in thousandths. The same two recordings' fully polled
/// frames run `1851..1930` hblanks (eight vsyncs) where the passes beside the
/// line cost `624..671`: `2.85` to `3.04`, median `2.97`.
/// [`XA_POLL_WORK_RATIO_MILLI`] reads lower because it divides by the cost
/// less the CD interrupt spans, which here is `511..577`, under the
/// unloaded passes' own work: the exception exits are the poll's too.
pub const ARTS_SHOUT_POLL_WORK_RATIO_MILLI: u32 = 2970;

/// What a frame of `work` hblanks costs under an arts shout's polls
/// ([`ARTS_SHOUT_POLL_WORK_RATIO_MILLI`]).
pub const fn arts_shout_polled_work_cost(work: u16) -> u16 {
    let c = (work as u32 * ARTS_SHOUT_POLL_WORK_RATIO_MILLI + 500) / 1000;
    if c > u16::MAX as u32 {
        u16::MAX
    } else {
        c as u16
    }
}

/// What a frame of `work` hblanks costs when the clip's polls open `wait`
/// hblanks into it, `polled` pricing the work they load: the work before the
/// first poll runs at full speed, the rest under the polls' share.
pub fn xa_partly_polled_cost(wait: u32, work: u16, polled: impl Fn(u16) -> u16) -> u16 {
    match u16::try_from(wait) {
        Ok(w) if w < work => w.saturating_add(polled(work - w)),
        _ => work,
    }
}

/// What a frame the polls load from its opening costs when the read ends
/// `left` vsyncs into it: the stop watch's sequencer `FUN_8003D764` issues the
/// `Pause` once the head passes the end sector, and the frame's work past that
/// point runs at full speed. `loaded` is the frame's cost polled throughout,
/// `work` its own work; the share of `work` done inside the first `left`
/// vsyncs is `left / loaded` of it.
pub fn xa_poll_tail_cost(left: u32, work: u16, loaded: u16) -> u16 {
    xa_poll_tail_cost_hblanks(left * HBLANKS_PER_VSYNC, work, loaded)
}

/// [`xa_poll_tail_cost`] with the read's end `left` hblanks into the frame.
pub fn xa_poll_tail_cost_hblanks(left: u32, work: u16, loaded: u16) -> u16 {
    if loaded <= work || u32::from(loaded) <= left {
        return loaded;
    }
    let done = left * u32::from(work) / u32::from(loaded);
    (left + (u32::from(work) - done)).min(u32::from(u16::MAX)) as u16
}

/// Hblanks one after-image ghost adds to a frame: the draw tick's walk
/// `FUN_80049348` re-runs the body's whole object draw `FUN_80048A08` per
/// ghost. Read off `battle_vell_nighto_49_strike`'s recording, whose two
/// ghosts raise a lone member's `0x20` frame by `37` and `35` on the frames
/// they appear, before any effect part is live.
pub const GHOST_DRAW_COST: u16 = 36;

/// Hblanks one after-image ghost of a party member adds to a frame. PCSX-Redux
/// recordings of the three Super Arts on a full party
/// (`battle_jou_party_*_super_open`, `--ghost-trace`) hold five frames that
/// draw one ghost beside frames that draw none, outside any clip's polls:
/// Vahn's cost `687` and `685` over `596`..`608`, Gala's `535` and `537` over
/// `442`, Noa's `716` over `620`: `85` to `96` a ghost whoever draws it, and
/// Gala's body, the lightest of the three by triangles, costs the most. So a
/// flat price, not the mesh's: two ghosts carry a full party's `0x1E` frame
/// over `0x2D0` (step `4`) and one leaves it under (step `3`), as the frame
/// that draws the slow motion's first ghost alone reads (`692`, then a
/// step-`3` pass). One emulated machine's measurement.
pub const PARTY_GHOST_DRAW_COST: u16 = 90;

/// Hblanks one live move-VM effect part adds to a frame (its tick
/// `FUN_80021DF4` and its sprite or mesh draw). Read off the lone-member strike
/// recordings: each hit's spark burst of about sixteen parts raises
/// `battle_dolk_drake_ghost_strike`'s frames from `390` to `424`, and the
/// cost falls back as the burst's parts retire.
pub const EFFECT_PART_COST: u16 = 2;

/// What a frame's draw load adds over [`measured_frame_cost`]: `parts` live
/// effect parts and `ghosts` after-image ghosts. The base rows of the strike
/// states `0x1E..=0x20` are the recordings' frames with no part live, so a
/// strike's burst and a special clip's ghosts are what lift its frames.
pub const fn frame_load_cost(parts: u16, ghosts: u16) -> u16 {
    parts
        .saturating_mul(EFFECT_PART_COST)
        .saturating_add(ghosts.saturating_mul(GHOST_DRAW_COST))
}

/// Hblanks one triangle of a body costs each time the draw tick re-runs it
/// for an after-image ghost, in thousandths. The ghost walk `FUN_80049348`
/// calls the body's whole object draw `FUN_80048A08` once per ghost
/// (`jal 0x80048A08` at `0x8004950C`, inside the loop `0x80049458..0x80049544`),
/// so what a ghost costs is the body's polygon load: Caruban's two ghosts
/// (`842` triangles) lift a lone Vahn's breath frames from `348` to `427` and
/// `504` on the two frames they appear, `78` each (`.092` a triangle), and the
/// strike recordings read `.087` on Caruban and `.081` on Frog (`608`). One
/// emulated machine's measurement, like the base table.
pub const GHOST_TRIANGLE_COST_MILLI: u32 = 92;

/// Hblanks one live child of the effect pool `_DAT_8007BD30` adds to a frame
/// (the 2D sprites the effect VM walks and draws: a breath's flames, a
/// burning body's puffs), in thousandths. Caruban's Fire Breath on a lone
/// Vahn runs its pool from `0` to `50` children with the body and its ghosts
/// unchanged, and its frames' cost follows at `1.6` a child (`R^2` `.71`).
/// The action-state table's price, which counts no link of the child's; the
/// census line prices the walker's branches instead ([`effect_walk_cost`]).
pub const EFFECT_POOL_CHILD_COST_MILLI: u32 = 1600;

/// CPU cycles in one hblank on PCSX-Redux's clock: `3413` video cycles a
/// scanline, `3413 * 7 / 11` CPU cycles (psx-spx).
pub const CYCLES_PER_HBLANK: u32 = 2172;

/// What the effect walker `FUN_801E0080` spends on each branch it takes, in
/// PCSX-Redux CPU cycles (two an instruction, one more a load or store, the
/// GTE free). Counted, not fitted to the films: the retail walker run in
/// `retail-exec` over `3600` random walks at steps `1..=4`, the projector
/// `FUN_800195A8` and the ordering-table link `FUN_8003D2C4` included, against
/// the port's pool counting the branches each walk took
/// (`legaia_engine_vm::effect_vm::WalkWork`), fits to `1.2` hblanks rms
/// (`the_walker_costs_its_branches`). The branches:
///
/// - a **sweep** of the first pass, which visits all `32` master and `128`
///   child slots whatever they hold (`0x801E0104..0x801E06CC`), once per vsync
///   of the frame step while anything is live;
/// - an active **master** visit, a **spawn** record consumed, a **child** on
///   its countdown branch (with its motion step), a **frame advance** (with
///   its motion step);
/// - an **overrun** advance: retiring a child zeroes its wait and count but
///   the advance loop tests the wait alone, so retail steps on through the
///   `efect.dat` bytes after the batch until a delay byte reads non-zero
///   (`EffectCatalog::anim_overrun`); the port does not step them, but they
///   cost the frame;
/// - a **drawn** child of the second pass: one `POLY_FT4` built, projected
///   and linked a child, no cull (`0x801E06D8..0x801E09C0`).
pub const EFFECT_WALK_SWEEP_CYCLES: u32 = 4243;
/// See [`EFFECT_WALK_SWEEP_CYCLES`].
pub const EFFECT_WALK_MASTER_CYCLES: u32 = 108;
/// See [`EFFECT_WALK_SWEEP_CYCLES`].
pub const EFFECT_WALK_SPAWN_CYCLES: u32 = 179;
/// See [`EFFECT_WALK_SWEEP_CYCLES`].
pub const EFFECT_WALK_CHILD_WAIT_CYCLES: u32 = 157;
/// See [`EFFECT_WALK_SWEEP_CYCLES`].
pub const EFFECT_WALK_ADVANCE_CYCLES: u32 = 166;
/// See [`EFFECT_WALK_SWEEP_CYCLES`].
pub const EFFECT_WALK_OVERRUN_CYCLES: u32 = 149;
/// See [`EFFECT_WALK_SWEEP_CYCLES`].
pub const EFFECT_WALK_DRAWN_CYCLES: u32 = 652;

/// The branches one battle frame's walks took, as [`effect_walk_cost`]
/// prices them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EffectWalkCounts {
    pub live_sweeps: u32,
    pub masters: u32,
    pub spawns: u32,
    pub child_waits: u32,
    pub advances: u32,
    pub overruns: u32,
    pub drawn: u32,
}

/// What one battle frame's effect walk costs over the census line, in
/// hblanks. An idle pool's walk (one call, one early-out sweep) is in the
/// line's base already, so the first live sweep is too; and the census
/// prices each drawn child's linked `POLY_FT4` at [`LINKED_WORK_MILLI`], so a
/// drawn child adds only its second-pass work over that.
pub const fn effect_walk_cost(c: EffectWalkCounts) -> u16 {
    let sweeps = c.live_sweeps.saturating_sub(1);
    let link = LINKED_WORK_MILLI * CYCLES_PER_HBLANK / 1000;
    let drawn = EFFECT_WALK_DRAWN_CYCLES.saturating_sub(link);
    let cycles = sweeps as u64 * EFFECT_WALK_SWEEP_CYCLES as u64
        + c.masters as u64 * EFFECT_WALK_MASTER_CYCLES as u64
        + c.spawns as u64 * EFFECT_WALK_SPAWN_CYCLES as u64
        + c.child_waits as u64 * EFFECT_WALK_CHILD_WAIT_CYCLES as u64
        + c.advances as u64 * EFFECT_WALK_ADVANCE_CYCLES as u64
        + c.overruns as u64 * EFFECT_WALK_OVERRUN_CYCLES as u64
        + c.drawn as u64 * drawn as u64;
    let h = (cycles + CYCLES_PER_HBLANK as u64 / 2) / CYCLES_PER_HBLANK as u64;
    if h > u16::MAX as u64 {
        u16::MAX
    } else {
        h as u16
    }
}

/// What one after-image ghost of a body of `triangles` costs a frame
/// ([`GHOST_TRIANGLE_COST_MILLI`]); [`GHOST_DRAW_COST`] for a body whose
/// polygon count the frame does not know. A monster's price: a party
/// member's ghost is [`PARTY_GHOST_DRAW_COST`].
pub const fn ghost_draw_cost(triangles: Option<u16>) -> u16 {
    match triangles {
        Some(t) => {
            let c = (t as u32 * GHOST_TRIANGLE_COST_MILLI + 500) / 1000;
            if c > u16::MAX as u32 {
                u16::MAX
            } else {
                c as u16
            }
        }
        None => GHOST_DRAW_COST,
    }
}

/// What `children` live effect-pool children cost a frame
/// ([`EFFECT_POOL_CHILD_COST_MILLI`]).
pub const fn effect_pool_cost(children: u16) -> u16 {
    let c = (children as u32 * EFFECT_POOL_CHILD_COST_MILLI + 500) / 1000;
    if c > u16::MAX as u32 {
        u16::MAX
    } else {
        c as u16
    }
}

/// The cost a frame an arm table names its step for leaves in the ring, so the
/// frames after a whole-screen arm read what its cost left there: the mid-rung
/// of that step.
pub const fn cost_of_step(step: u8) -> u16 {
    match step {
        0 | 1 => 200,
        2 => 400,
        3 => 600,
        _ => 0x2D1,
    }
}

/// The step a full fight of this party settles on, for a caller with no action
/// state to read.
pub const fn steady_battle_frame_step(party_count: u8) -> u8 {
    step_of_cost(measured_frame_cost(party_count, 0xFF))
}

/// Groups display ticks into battle frames of [`Self::step`] vsyncs.
///
/// The default clock is `display_frames / 2`; a step change starts a fresh
/// frame on the tick it is made and counts from there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleFrameClock {
    /// `DAT_1F800393`, the step a frame's counters and clips advance by.
    pub step: u8,
    /// Vsyncs a frame runs past [`Self::step`]: an overrun. Retail's frame
    /// reads its step from the ring and spans what its work costs, so a
    /// frame the ring clamps at step `4` runs on to the next vsync after
    /// its cost.
    pub span_extra: u8,
    /// The display tick the current step took effect on.
    origin_tick: u64,
    /// The battle frame id at [`Self::origin_tick`].
    origin_frame: u64,
}

impl Default for BattleFrameClock {
    fn default() -> Self {
        Self {
            step: DEFAULT_BATTLE_FRAME_STEP,
            span_extra: 0,
            origin_tick: 0,
            origin_frame: 0,
        }
    }
}

impl BattleFrameClock {
    /// The battle frame display tick `tick` falls in.
    pub fn frame_of(&self, tick: u64) -> u64 {
        self.origin_frame + tick.saturating_sub(self.origin_tick) / self.span()
    }

    /// The vsyncs one frame spans: the step, plus any overrun.
    pub fn span(&self) -> u64 {
        u64::from(self.step.max(1)) + u64::from(self.span_extra)
    }

    /// Run the frame `tick` opens with an overrun of `extra` vsyncs,
    /// keeping its id and step.
    pub fn retime_span(&mut self, tick: u64, extra: u8) {
        if extra == self.span_extra {
            return;
        }
        let id = self.frame_of(tick);
        *self = Self {
            step: self.step,
            span_extra: extra,
            origin_tick: tick,
            origin_frame: id,
        };
    }

    /// Re-time the frame `tick` opens to `step` vsyncs, keeping its id: the
    /// pass that ran on `tick` belongs to a frame whose length retail
    /// measures only at its end (`FUN_80016B6C` samples the frame's cost at
    /// the frame-end pass and waits `VSync(step)` before the next pass), so
    /// a step taken on the pass's own tick spans that pass's frame. A new
    /// id here would open a second frame on the same tick, and the next
    /// tick would claim it for a second pass.
    pub fn retime_frame(&mut self, tick: u64, step: u8) {
        let step = step.max(1);
        if step == self.step {
            return;
        }
        let id = self.frame_of(tick);
        *self = Self {
            step,
            span_extra: self.span_extra,
            origin_tick: tick,
            origin_frame: id,
        };
    }

    /// Re-time the frame display tick `tick` falls in to `step` vsyncs from
    /// the tick it opened on, keeping its id: a step learned after the frame
    /// opened, which [`Self::retime_frame`] would count from `tick` instead.
    pub fn retime_open_frame(&mut self, tick: u64, step: u8) {
        let step = step.max(1);
        if step == self.step && self.span_extra == 0 {
            return;
        }
        let id = self.frame_of(tick);
        let opened = self.origin_tick + (id - self.origin_frame) * self.span();
        *self = Self {
            step,
            span_extra: 0,
            origin_tick: opened,
            origin_frame: id,
        };
    }

    /// Run frames of `step` vsyncs from display tick `tick` on, the first one
    /// opening on `tick`.
    /// Open a new frame of `step` vsyncs on `tick`, whatever the phase of
    /// the frame `tick` would otherwise fall in: the battle-entry sweep's
    /// first pass, whose frame starts on the tick after the entry's
    /// whichever vsync of a field frame the entry landed on.
    pub fn open_frame_at(&mut self, tick: u64, step: u8) {
        let next = self.frame_of(tick) + 1;
        *self = Self {
            step: step.max(1),
            span_extra: 0,
            origin_tick: tick,
            origin_frame: next,
        };
    }

    pub fn set_step(&mut self, tick: u64, step: u8) {
        let step = step.max(1);
        if step == self.step {
            return;
        }
        let next = self.frame_of(tick) + 1;
        *self = Self {
            step,
            span_extra: self.span_extra,
            origin_tick: tick,
            origin_frame: next,
        };
    }
}

impl BattleFrameClock {
    /// How many display ticks into its battle frame `tick` falls.
    pub fn ticks_into_frame(&self, tick: u64) -> u64 {
        tick.saturating_sub(self.origin_tick) % self.span()
    }
}

/// One retail frame of a [`RetailStepTrack`]: its step and, where the track
/// has it, its measured time in hblanks.
type TrackFrame = (u8, Option<u16>);

/// A retail recording's frame steps, per action-SM key, for a film that wants
/// the frame's cost taken out of what it scores (`--retail-steps` in
/// `scripts/ci/cast-sequence.py`). Retail's step is the emulated machine's
/// measure of each frame ([`crate::frame_clock`]), which the engine does not
/// model, so a recording's camera and timers walk on steps the engine's table
/// only samples. A harness seat: no play path installs one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RetailStepTrack {
    /// `(action state, module phase)` to the step of each retail frame under
    /// it, with the frame's measured time in hblanks where the track has it.
    frames: std::collections::BTreeMap<(u8, u8), Vec<TrackFrame>>,
    /// Every frame's key, in film order.
    order: Vec<(u8, u8)>,
    /// The frame time [`Self::next_step`] last handed out.
    last_cost: Option<u16>,
    /// Passes the engine has run under each key since the film began.
    passes: std::collections::BTreeMap<(u8, u8), usize>,
    /// The step of the frame just ahead of each key's first frame, in film
    /// order: the frame whose pass left the action SM in that key. The pass
    /// that arms the track ([`Self::arm`]) is that frame's.
    entry_steps: std::collections::BTreeMap<(u8, u8), u8>,
    /// The key [`Self::next_step`] last counted a pass under, for
    /// [`Self::rekey_last`].
    last_key: Option<(u8, u8)>,
    /// Whether the film has begun ([`Self::arm`]). The recording's frames
    /// start at its own first vsync, while the engine runs the whole fight up
    /// to it: the rounds a drive replays and, for a state held mid-cast, the
    /// cast's opening passes. Before the film begins the engine keeps its own
    /// step, so those passes neither spend the recording's frames nor run on
    /// them.
    armed: bool,
    /// Vsyncs each frame's pass ran past its step, beside `frames`.
    late: std::collections::BTreeMap<(u8, u8), Vec<u16>>,
    /// The late vsyncs of every frame handed out ahead of the last one.
    late_total: u64,
    /// The last one's.
    late_last: u16,
    /// Vsyncs each frame ran past its step on the recording's own vsync
    /// count (`over=n`), beside `frames`: the span the frame took, not only
    /// the drive's share of it.
    over: std::collections::BTreeMap<(u8, u8), Vec<u8>>,
    /// The overrun of the frame [`Self::next_step`] last handed out.
    over_last: u8,
    /// Vsyncs each frame's pass ran past its step on the wall clock alone
    /// (`wall=n`), beside `frames`: the film still spends the step on it.
    wall: std::collections::BTreeMap<(u8, u8), Vec<u16>>,
    /// The wall vsyncs of the frames that ended since
    /// [`Self::take_wall_vsyncs`].
    wall_due: u16,
    /// The wall vsyncs of every frame that has ended.
    wall_total: u64,
    /// The last handed-out frame's.
    wall_last: u16,
    /// Past the battle: the vsyncs left of the field frame in flight, the
    /// step of the one after it and how many of the first are past the
    /// frame's own step ([`Self::field_vsync`]).
    field: Option<(u8, u8, u8)>,
}

/// The state byte a film's rows carry for the field behind a battle's return.
pub const FILM_FIELD_STATE: u8 = 0xE9;

impl RetailStepTrack {
    /// Parse `state phase step [cost]` lines, one retail frame each, in film
    /// order. `cost` is the frame's time in hblanks as the pacer stored it
    /// (`DAT_80084098`, `scripts/mednafen/drive-timeline.py`). A trailing
    /// `late=n` says the frame's pass ran `n` vsyncs past its step
    /// ([`Self::late_vsyncs`]).
    pub fn parse(text: &str) -> Self {
        let mut track = Self::default();
        let mut prev_step: Option<u8> = None;
        for line in text.lines() {
            let f: Vec<u16> = line
                .split_whitespace()
                .filter_map(|w| w.parse().ok())
                .collect();
            let (key, step, cost) = match f[..] {
                [state, phase, step] => ((state, phase), step, None),
                [state, phase, step, cost] => ((state, phase), step, Some(cost)),
                _ => continue,
            };
            let (Ok(state), Ok(phase), Ok(step)) =
                (u8::try_from(key.0), u8::try_from(key.1), u8::try_from(step))
            else {
                continue;
            };
            if !track.frames.contains_key(&(state, phase))
                && let Some(prev) = prev_step
            {
                track.entry_steps.insert((state, phase), prev);
            }
            track.order.push((state, phase));
            track
                .frames
                .entry((state, phase))
                .or_default()
                .push((step.max(1), cost));
            let late = line
                .split_whitespace()
                .find_map(|w| w.strip_prefix("late=")?.parse().ok())
                .unwrap_or(0);
            track.late.entry((state, phase)).or_default().push(late);
            let over = line
                .split_whitespace()
                .find_map(|w| w.strip_prefix("over=")?.parse().ok())
                .unwrap_or(0);
            track.over.entry((state, phase)).or_default().push(over);
            let wall = line
                .split_whitespace()
                .find_map(|w| w.strip_prefix("wall=")?.parse().ok())
                .unwrap_or(0);
            track.wall.entry((state, phase)).or_default().push(wall);
            prev_step = Some(step.max(1));
        }
        track
    }

    /// The step of the recording's frame whose pass left the action SM in
    /// `(state, phase)` for the first time: the frame just ahead of the key's
    /// first frame. `None` for a key the film opens on or never saw.
    pub fn entry_step(&self, state: u8, phase: u8) -> Option<u8> {
        self.entry_steps.get(&(state, phase)).copied()
    }

    /// The measured time (hblanks) of the frame whose step
    /// [`Self::next_step`] or [`Self::arm`] last returned.
    pub fn last_cost(&self) -> Option<u16> {
        self.last_cost
    }

    /// The step of the pass that opens after one just run under this key:
    /// retail's frame of the same ordinal among those opening on the key (a
    /// track line is the state a frame's pass opens on, which is the state
    /// the pass before it left), its last one past that, `None` for a key
    /// the film never saw. The step a pass leaves is the next pass's, which
    /// both drains by it and spans it, as retail's frame does.
    pub fn next_step(&mut self, state: u8, phase: u8) -> Option<u8> {
        if !self.armed {
            return None;
        }
        let frames = self.frames.get(&(state, phase))?;
        let n = self.passes.entry((state, phase)).or_default();
        let frame = frames.get(*n).or(frames.last()).copied();
        self.late_total += u64::from(self.late_last);
        self.late_last = self
            .late
            .get(&(state, phase))
            .and_then(|l| l.get(*n))
            .copied()
            .unwrap_or(0);
        self.over_last = self
            .over
            .get(&(state, phase))
            .and_then(|o| o.get(*n))
            .copied()
            .unwrap_or(0);
        self.wall_due = self.wall_due.saturating_add(self.wall_last);
        self.wall_total += u64::from(self.wall_last);
        self.wall_last = self
            .wall
            .get(&(state, phase))
            .and_then(|w| w.get(*n))
            .copied()
            .unwrap_or(0);
        *n += 1;
        self.last_key = Some((state, phase));
        self.last_cost = frame.and_then(|(_, c)| c);
        frame.map(|(step, _)| step)
    }

    /// Whether the recording holds a frame under a battle-end state (`0xE0`
    /// and up).
    pub fn names_the_end(&self) -> bool {
        self.frames.keys().any(|&(state, _)| state >= 0xE0)
    }

    /// One vsync of the field behind the battle's return on the recording's
    /// own frames: whether a frame opens on it, and the step in force. `free`
    /// is the engine's own answer for the first one: whether it opens on this
    /// vsync, and the step the battle left it. That frame credits the
    /// battle's step and lasts as long as the pacer then measured it, which
    /// is the step it hands the next frame; every later frame lasts its own.
    /// `None` before the first frame, and for a film without field rows.
    pub fn field_vsync(&mut self, free: (bool, u8)) -> Option<(bool, u8)> {
        if !self.armed || !self.frames.contains_key(&(FILM_FIELD_STATE, 0)) {
            return None;
        }
        let (left, step, next) = match self.field {
            None if !free.0 => return None,
            None => {
                let next = self.next_step(FILM_FIELD_STATE, 0)?;
                (free.1.max(next), free.1, next)
            }
            Some((left, next, over)) if left > 1 => {
                self.field = Some((left - 1, next, over));
                return Some((false, free.1));
            }
            Some((_, step, _)) => (step, step, self.next_step(FILM_FIELD_STATE, 0)?),
        };
        self.field = Some((left.max(1), next, left.saturating_sub(step.max(1))));
        Some((true, step.max(1)))
    }

    /// Whether the last [`Self::field_vsync`] fell past its frame's own step,
    /// so the film's clock does not count it.
    pub fn field_over(&self) -> bool {
        self.field.is_some_and(|(left, _, over)| left <= over)
    }

    /// The pass [`Self::next_step`] last counted left the action SM under
    /// another key than the one it was asked on: a part's stager call stepped
    /// the module's phase in the frame tail, after the SM half of the pass
    /// had taken its step (PROT 0909's rendezvous). The pass is taken back
    /// from the key it was counted under and counted under `(state, phase)`,
    /// whose step is returned for the next pass. `None`, with nothing moved,
    /// when no pass was counted, the key is the same one or the film never
    /// saw it.
    pub fn rekey_last(&mut self, state: u8, phase: u8) -> Option<u8> {
        let last = self.last_key?;
        if last == (state, phase) || !self.frames.contains_key(&(state, phase)) {
            return None;
        }
        if let Some(n) = self.passes.get_mut(&last) {
            *n = n.saturating_sub(1);
        }
        self.late_last = 0;
        self.wall_last = 0;
        self.next_step(state, phase)
    }

    /// The film began on a pass the engine has just run, which left the
    /// action SM under `(state, phase)`: the recording's first frame opens
    /// on that state, so its step is the next pass's, returned here for the
    /// caller to hand on. Every key counts from there.
    pub fn arm(&mut self, state: u8, phase: u8) -> Option<u8> {
        self.passes.clear();
        // The recording's frames ahead of the film's first belong to passes the
        // film does not run: a later visit to their keys takes the next ones
        // (a second action's `0x0A` / `0x0C` behind a cast begun at `0x28`).
        if let Some(lead) = self.order.iter().position(|&k| k == (state, phase)) {
            for &key in &self.order[..lead] {
                *self.passes.entry(key).or_default() += 1;
            }
        }
        self.armed = true;
        self.next_step(state, phase)
    }

    /// Vsyncs the recording's passes have run past their steps so far. A pass
    /// here spans exactly its step, so a drive read that retail times on the
    /// wall clock lands this many vsyncs sooner than the ticks say. The `0x9C`
    /// recording has one, in the summon's last slot: a pass that drains `1`
    /// and takes `2`.
    pub fn late_vsyncs(&self) -> u64 {
        self.late_total
    }

    /// Vsyncs the frame whose step [`Self::next_step`] or [`Self::arm`] last
    /// returned ran past that step on the recording's vsync count (`over=n`,
    /// `scripts/mednafen/vsync-step-track.py`). `VSync(n)` (`FUN_8005FB84`)
    /// waits on the step the frame before stored, so a frame whose work is
    /// not done by that step's last blank runs on to the first blank after
    /// it: the first frame of a costlier run. A frame past the key's last
    /// line reads `0`.
    pub fn last_over(&self) -> u8 {
        self.over_last
    }

    /// The vsyncs the frames that ended since the last call ran past their
    /// steps on the recording's wall clock (`wall=n`). The film spends each
    /// frame's step on it and no more, so a clip the drive plays by the wall
    /// clock would end that much later on it than on the recording.
    pub fn take_wall_vsyncs(&mut self) -> u16 {
        std::mem::take(&mut self.wall_due)
    }

    /// The same over every frame of the film that has ended: how far the
    /// recording's clock is ahead of the steps the film has spent.
    pub fn wall_vsyncs(&self) -> u64 {
        self.wall_total
    }

    /// Whether the film has begun.
    pub fn armed(&self) -> bool {
        self.armed
    }
}

/// A retail recording's `rand()` seed word going into each battle frame, per
/// action-SM key, for a film whose arms draw on every pass (`--rand-track` in
/// `scripts/ci/cast-sequence.py`). PROT 0935's Earthquake bursts a rock pair
/// a frame off `rand()`, and retail's other passes make tens of draws the
/// engine does not, so one held seed (`LEGAIA_CAST_RAND_SEED`) deals the first
/// pair and leaves the rest on the engine's own stream. The track hands the
/// frame driver's pass, ahead of its discarded draw (`0x80046D2C`), the word
/// retail's generator held at the end of the frame before. A harness seat: no
/// play path installs one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RetailRandTrack {
    /// `(action state, module phase)` to the word each retail frame under it
    /// ended on, in film order.
    words: std::collections::BTreeMap<(u8, u8), Vec<u32>>,
    /// Passes the engine has opened under each key since the band began.
    passes: std::collections::BTreeMap<(u8, u8), usize>,
    /// Whether the last pass stood in a module band.
    in_band: bool,
    /// The track covers every pass of the film, not the module bands alone
    /// (a leading [`Self::EVERY_PASS`] line).
    every_pass: bool,
    /// Whether the film has begun ([`Self::arm`]); read by an every-pass
    /// track only.
    armed: bool,
    /// The word the film's first pass opens on, whatever key it opens under
    /// (an [`Self::OPENING`] line).
    opening: Option<u32>,
    /// The words of the passes between two turns of a round
    /// ([`Self::TURN`] lines), last first.
    turns: Vec<u32>,
    /// Whether a pass has opened under an action's key: `0` ahead of that is
    /// the command menu's.
    acted: bool,
}

impl RetailRandTrack {
    /// The line that makes a track cover every pass of the film.
    pub const EVERY_PASS: &'static str = "every-pass";
    /// The head of the line that holds the first pass's word.
    pub const OPENING: &'static str = "opening";
    /// The head of a line that holds the word of a turn change: the pass
    /// that deals the next fighter's action, where retail's action byte reads
    /// `0x5A` and the port's `0`.
    pub const TURN: &'static str = "turn";

    /// Parse `state phase word` lines, one retail frame each, in film order.
    pub fn parse(text: &str) -> Self {
        let mut track = Self::default();
        for line in text.lines() {
            track.every_pass |= line.trim() == Self::EVERY_PASS;
            if let Some(word) = line.trim().strip_prefix(Self::OPENING) {
                track.opening = word.trim().parse().ok();
                continue;
            }
            if let Some(word) = line.trim().strip_prefix(Self::TURN) {
                track.turns.extend(word.trim().parse::<u32>().ok());
                continue;
            }
            let f: Vec<u32> = line
                .split_whitespace()
                .filter_map(|w| w.parse().ok())
                .collect();
            if let [state, phase, word] = f[..]
                && let (Ok(state), Ok(phase)) = (u8::try_from(state), u8::try_from(phase))
            {
                track.words.entry((state, phase)).or_default().push(word);
            }
        }
        track.turns.reverse();
        track
    }

    /// The word to seat for the pass that opens under this key: retail's
    /// frame of the same ordinal under it, `None` past the recording's last
    /// or for a key it never saw (the engine's own stream runs on).
    pub fn next_word(&mut self, state: u8, phase: u8) -> Option<u32> {
        let words = self.words.get(&(state, phase))?;
        let n = self.passes.entry((state, phase)).or_default();
        let word = words.get(*n).copied();
        *n += 1;
        word
    }

    /// Start every key's count again: a new cast band opened, and the
    /// recording's frames are the last band's.
    pub fn restart(&mut self) {
        self.passes.clear();
    }

    /// The film began: an every-pass track counts from the next pass.
    pub fn arm(&mut self) {
        if !self.armed {
            self.passes.clear();
            self.armed = true;
        }
    }

    /// Whether the track still waits for its film to begin.
    pub fn waiting(&self) -> bool {
        self.every_pass && !self.armed
    }

    /// Whether the track covers every pass of the film.
    pub fn covers_every_pass(&self) -> bool {
        self.every_pass
    }

    /// The word for a pass opening under `(state, phase)`, the phase counted
    /// only inside a module band. The track covers the bands alone: a drive
    /// that replays rounds passes through other states the recording never
    /// held, and a band entered afresh restarts the counts.
    ///
    /// An every-pass track has no bands: it counts each key's passes from the
    /// film's begin, as the step track does, and seats nothing before it.
    pub fn pass_word(&mut self, state: u8, phase: u8, band: bool) -> Option<u32> {
        if self.every_pass {
            if !self.armed {
                return None;
            }
            self.acted |= state != 0;
            if let Some(word) = self.opening.take() {
                return Some(word);
            }
            if state == 0 && self.acted && !self.turns.is_empty() {
                return self.turns.pop();
            }
            return self.next_word(state, phase);
        }
        if band && !self.in_band {
            self.restart();
        }
        self.in_band = band;
        band.then(|| self.next_word(state, phase)).flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A late pass counts once the pass behind it opens, and a rekeyed pass
    /// hands its own back.
    /// The steal's first `0x11` commit under its shout's polls: the pass
    /// before costs the port `343` hblanks of work and the decode `59`, which
    /// Mednafen's poll share carries to `515`, a two-vsync frame at step `2`.
    /// With the commit's own work the frame runs its third vsync, as
    /// retail's `541` does.
    #[test]
    fn an_art_commits_own_work_carries_its_polled_pass_a_vsync() {
        use legaia_engine_cast::cast_module_frame_step::mednafen_poll_cost;
        let (work, decode) = (343u16, 59u16);
        assert_eq!(frame_span(mednafen_poll_cost(work + decode), 2), 2);
        let with = mednafen_poll_cost(work + decode + ART_COMMIT_OWN_HBLANKS);
        assert!((520..=541).contains(&with), "{with}");
        assert_eq!(frame_span(with, 2), 3);
    }

    #[test]
    fn a_step_track_counts_the_passes_that_ran_late() {
        let mut t = RetailStepTrack::parse("53 2 1\n53 2 1 late=1\n53 2 2\n53 3 2\n");
        assert_eq!(t.arm(53, 2), Some(1));
        assert_eq!((t.next_step(53, 2), t.late_vsyncs()), (Some(1), 0));
        assert_eq!((t.next_step(53, 2), t.late_vsyncs()), (Some(2), 1));
        let mut t = RetailStepTrack::parse("53 2 1 late=1\n53 3 2\n53 3 2\n");
        t.arm(53, 2);
        assert_eq!((t.rekey_last(53, 3), t.late_vsyncs()), (Some(2), 0));
    }

    /// A `wall=n` word falls due once, when its frame has ended, and never on
    /// a pass taken back.
    #[test]
    fn a_step_track_hands_over_the_wall_vsyncs_of_ended_frames() {
        let mut t = RetailStepTrack::parse("112 6 4 wall=9\n112 6 4\n112 6 4 wall=2\n");
        assert_eq!((t.arm(112, 6), t.take_wall_vsyncs()), (Some(4), 0));
        assert_eq!((t.next_step(112, 6), t.take_wall_vsyncs()), (Some(4), 9));
        assert_eq!((t.next_step(112, 6), t.take_wall_vsyncs()), (Some(4), 0));
        assert_eq!((t.next_step(112, 6), t.take_wall_vsyncs()), (Some(4), 2));
        assert_eq!(t.wall_vsyncs(), 11);
        let mut t = RetailStepTrack::parse("53 2 1 wall=3\n53 3 2\n");
        t.arm(53, 2);
        assert_eq!((t.rekey_last(53, 3), t.take_wall_vsyncs()), (Some(2), 0));
    }

    /// An `over=n` word rides with its frame, and a frame past the key's
    /// recorded ones runs its step whole.
    #[test]
    fn a_step_track_hands_each_frame_its_overrun() {
        let mut t = RetailStepTrack::parse("30 0 3 699\n30 0 3 842 over=1\n30 0 4 841\n");
        assert_eq!((t.arm(30, 0), t.last_over()), (Some(3), 0));
        assert_eq!((t.next_step(30, 0), t.last_over()), (Some(3), 1));
        assert_eq!((t.next_step(30, 0), t.last_over()), (Some(4), 0));
        assert_eq!((t.next_step(30, 0), t.last_over()), (Some(4), 0));
        assert_eq!(t.last_cost(), Some(841));
    }

    /// The intro's completion frame reads retail's first sweep step on the
    /// three filmed openings: a walked random fight's tile shatter with the
    /// default bundle under `0xF1` (`1`), the Queen Bee's sub-style `2` with
    /// bundle `4` (`2`), and Songi's spin-up with bundle `0x370` past `0x2D0`
    /// (`4`). The attach alone is the copies' `14` cycles a byte.
    #[test]
    fn the_intro_completion_frame_reads_the_filmed_first_steps() {
        assert_eq!(battle_bundle_attach_cost(0), Some(127));
        assert_eq!(battle_bundle_attach_cost(1), Some(178));
        assert_eq!(battle_bundle_attach_cost(10), None);
        let step = |style, sub, bundle, drawn| {
            intro_completion_frame_cost(style, sub, bundle, drawn).map(step_of_cost)
        };
        // The walked `noaru` fight's `35` records; the Queen Bee's radial
        // sub-style draws `96` on its completion frame.
        assert_eq!(step(2, 0, Some(0), Some(35)), Some(1));
        assert_eq!(step(2, 2, Some(4), Some(96)), Some(2));
        assert_eq!(step(2, 2, Some(4), None), Some(2));
        assert_eq!(step(1, 0, Some(1), None), Some(4));
        assert_eq!(intro_completion_frame_cost(2, 0, None, None), Some(109));
        // The scatter, the curtain and the swirl on bundle `0x36F`.
        for sub in 0..3 {
            assert_eq!(step(0, sub, Some(0), None), Some(3));
        }
        assert_eq!(step(3, 0, Some(0), None), Some(2));
        assert_eq!(step(4, 0, Some(0), None), Some(4));
        assert_eq!(intro_completion_frame_cost(5, 0, Some(0), None), None);
    }

    /// The shatter's completion work from its drawn records: the walked
    /// `noaru` fight's `35` read `109`, its PCSX-Redux frame less the attach
    /// `106`; the retail interpreter's own frame (no interrupt) reads `97`
    /// (`54` and the records' `43.1`).
    #[test]
    fn the_shatter_completion_work_follows_its_drawn_records() {
        assert_eq!(shatter_completion_work(35), 109);
        assert_eq!(shatter_completion_work(0), 71);
        assert_eq!(shatter_completion_work(96), 174);
        assert_eq!(shatter_completion_work(300), shatter_completion_work(256));
    }

    /// Work the census does not count carries its interrupts only past the
    /// vblank edges the census's own frame reaches: `gimard_solo`'s commit
    /// (`279` + the sequencer's `31`, Vahn's `0x12` at `386200`
    /// instructions) reads retail's `732` within one, and Gala's Chain's
    /// first commit (`611` + `107`) stays under the step-`4` edge as
    /// retail's `717` does.
    #[test]
    fn uncounted_work_carries_the_interrupts_of_the_edges_it_crosses() {
        let p = CdTiming::PcsxRedux;
        assert_eq!(me_decode_steps_work(386_200, p), 409);
        assert_eq!(with_uncounted_work(279 + 31, 409, p), 731);
        assert_eq!(with_uncounted_work(611, 107, p), 718);
        assert_eq!(with_uncounted_work(400, 0, p), 400);
        assert_eq!(with_uncounted_work(500, 20, p), 520);
        assert_eq!(with_uncounted_work(520, 20, p), 540 + 12);
        // A console's and Mednafen's timing run the reader out of the
        // instruction cache and add the work plainly.
        for t in [CdTiming::Console, CdTiming::Mednafen] {
            assert_eq!(me_decode_steps_work(386_200, t), 209);
            assert_eq!(with_uncounted_work(520, 20, t), 540);
        }
    }

    /// A full party is the leaves' fit; each empty seat comes off at the
    /// interpreter's `13825` cycles, and an empty count reads as one member.
    #[test]
    fn a_short_party_takes_its_empty_seats_off_the_leaves() {
        assert_eq!(leaf_party_shortfall(3), 0);
        assert_eq!(leaf_party_shortfall(2), 6);
        assert_eq!(leaf_party_shortfall(1), 13);
        assert_eq!(leaf_party_shortfall(0), 13);
        assert_eq!(leaf_party_shortfall(4), 0);
    }

    /// Bank 2's saving past what the fitted units hold: a body moved to bank 2
    /// takes its own cycles off whatever else the frame draws, and the share
    /// the units carry comes back with them.
    #[test]
    fn a_bank_two_body_takes_its_own_cycles_off() {
        use crate::derived_cost::{DerivedUnits, hblanks};
        // Garmel struck down (`garmel_vahn_tornado_flame_kill` 405 vsyncs in).
        let mut u = DerivedUnits {
            objects: 98,
            ghosts: 2,
            grid_cells: Some(115),
            ..Default::default()
        };
        u.prims.tris_linked = 1062;
        u.prims.tris_off_screen = 161;
        u.prims.tris_culled = 1089;
        u.prims.quads_linked = 1674;
        u.prims.quads_off_screen = 310;
        u.prims.quads_culled = 914;
        let none = leaf_bank2_work(&u, 72);
        u.prims.bank2_saved_cycles = 6 * (1042 + 127) + 16 * 1516;
        let all = leaf_bank2_work(&u, 72);
        let own = hblanks(u64::from(u.prims.bank2_saved_cycles)) as i32;
        assert_eq!(own, 15);
        assert!((none - all - own).abs() <= 1);
        // Most of it is in the fitted prices already.
        assert!((-6..=-2).contains(&all), "{all}");
    }

    /// The path term is zero-sum over a topology's average: a dearer path in
    /// the same counts raises the frame by its own cycles.
    #[test]
    fn a_dearer_path_raises_the_frame_by_its_own_cycles() {
        use crate::derived_cost::DerivedUnits;
        let mut u = DerivedUnits::default();
        u.prims.path_cycles = 600_000;
        let a = leaf_path_work(&u, 0);
        u.prims.path_cycles += 21_460;
        assert_eq!(leaf_path_work(&u, 0) - a, 10);
    }

    /// An idle walk (one call, one sweep) is the leaves' base already; every
    /// other branch costs the walker's own cycles, unscaled.
    #[test]
    fn the_leaves_price_the_walker_past_its_idle_walk() {
        let idle = EffectWalkCounts {
            live_sweeps: 1,
            ..Default::default()
        };
        assert_eq!(leaf_walker_work(&idle), 0);
        assert_eq!(leaf_walker_work(&EffectWalkCounts::default()), 0);
        // Inside Caruban's breath on a lone Vahn the runner reads `506`
        // overrun advances of seventeen retired children, `75751` cycles.
        let breath = EffectWalkCounts {
            live_sweeps: 1,
            overruns: 506,
            ..Default::default()
        };
        assert_eq!(leaf_walker_work(&breath), 35);
        // Two more sweeps at step `3`.
        let step3 = EffectWalkCounts {
            live_sweeps: 3,
            ..Default::default()
        };
        assert_eq!(leaf_walker_work(&step3), 4);
    }

    /// The leaves take an effect node's ring build at the builder's cycles:
    /// a Call Wave frame's `206936` (thirty-five calls) less its two shadows'
    /// `7768` each is `89` hblanks.
    #[test]
    fn the_leaves_price_effect_ring_builds_unscaled() {
        assert_eq!(
            leaf_build_work(&crate::derived_cost::DerivedUnits::default()),
            0
        );
        let u = crate::derived_cost::DerivedUnits {
            builds: 35,
            effect_build_cycles: 206_936 - 2 * 7768,
            ..Default::default()
        };
        assert_eq!(leaf_build_work(&u), 89);
    }

    /// The `--cd-trace` recordings' `CdlReadS`-to-`Pause` spans, each within a
    /// vsync of the tail.
    #[test]
    fn a_lines_read_tail_grows_with_its_span() {
        for (span, read) in [
            (180u16, 195u16),
            (408, 427),
            (425, 443),
            (479, 498),
            (539, 559),
            (849, 874),
            (1061, 1088),
            (1292, 1321),
            (1437, 1469),
        ] {
            let fit = span + xa_read_tail_vsyncs(span);
            assert!(fit.abs_diff(read) <= 1, "{span}: {fit} for {read}");
        }
    }

    /// The regrounded price's intercept and the grid's walk at its own cycles.
    #[test]
    fn the_regrounded_price_holds_the_grid_at_its_walk() {
        use crate::derived_cost::DerivedUnits;
        let none = DerivedUnits::default();
        assert_eq!(regrounded_leaf_frame_work(&none, 0, false, 0), 65);
        assert_eq!(regrounded_leaf_frame_work(&none, 0, true, 0), 132);
        let body = DerivedUnits { bodies: 1, ..none };
        assert_eq!(regrounded_leaf_frame_work(&body, 24, false, 0), 81);
    }

    #[test]
    fn leaf_pricing_reads_each_unit_at_its_own_price() {
        use crate::derived_cost::{DerivedUnits, PrimTally};
        let none = DerivedUnits::default();
        assert_eq!(leaf_frame_work(&none, 0, false, 0), LEAF_FRAME_BASE);
        assert_eq!(
            leaf_frame_work(&none, 0, true, 0),
            LEAF_FRAME_BASE + LEAF_BACKDROP_WORK
        );
        // A ghost draw is priced on its own beside the primitives it links.
        let u = DerivedUnits {
            prims: PrimTally {
                tris_linked: 1130,
                quads_linked: 836,
                ..Default::default()
            },
            objects: 120,
            ghosts: 1,
            grid_cells: Some(118),
            ..Default::default()
        };
        let one = leaf_frame_work(&u, 120, true, 0);
        let two = leaf_frame_work(&DerivedUnits { ghosts: 2, ..u }, 120, true, 0);
        assert_eq!(leaf_units(&u, 120)[7], 1);
        assert!(two > one && two - one <= 1 + (LEAF_UNIT_MILLI[7] / 1000) as u16);
    }

    /// A module line's share at its default is the stop watch's poll ratio.
    #[test]
    fn a_module_lines_default_share_is_the_poll_ratio() {
        for work in [0u16, 331, 665, 2000, u16::MAX] {
            assert_eq!(
                module_line_polled_cost(work, XA_POLL_WORK_RATIO_MILLI),
                xa_polled_work_cost(work)
            );
        }
        assert!(module_line_polled_cost(665, 2900) > xa_polled_work_cost(665));
    }

    /// An arts shout's window: the read's lead, the span at the head's pace
    /// and the tail to the `Pause`.
    #[test]
    fn an_arts_shouts_sector_window_reads_the_recorded_pauses() {
        // (span, vsyncs from `CdlReadS` to `Pause` in hundredths): Sonic
        // Javelin, Gala's Chain, Flying Knee, Slash Kick, Cyclone, Side Kick,
        // Dragon Fangs' third line, Frost Breath.
        for (span, t) in [
            (44u16, 5816u32),
            (48, 6229),
            (51, 6519),
            (61, 7520),
            (75, 8936),
            (78, 9271),
            (180, 19607),
            (366, 38447),
        ] {
            let h = arts_shout_sector_window_hblanks(0, span);
            let want = t * HBLANKS_PER_VSYNC / 100;
            assert!(h.abs_diff(want) < 40, "span {span}: {h} for {want}");
        }
        // An odd span ends half a sector sooner than the span's own line.
        assert_eq!(arts_shout_sectors(75), 187);
        assert!(arts_shout_sector_window_hblanks(0, 75) + 40 < arts_shout_window_hblanks(0, 75));
    }

    #[test]
    fn an_arts_shouts_window_ends_at_the_pause() {
        let v = |wait, span| arts_shout_window_hblanks(wait, span) / HBLANKS_PER_VSYNC;
        // Sonic Javelin: the pause lands inside vsync 61 past the commit.
        assert_eq!(v(ARTS_SHOUT_SEEK_POLL_HBLANKS, 44), 61);
        // A Super Art's parked line: 196 vsyncs.
        assert_eq!(v(ARTS_SHOUT_PARKED_POLL_HBLANKS, 180), 195);
        assert!(arts_shout_window_hblanks(ARTS_SHOUT_PARKED_POLL_HBLANKS, 180) % 263 > 250);
        // Frost Breath's 366: 18 past the span.
        assert_eq!(v(ARTS_SHOUT_PARKED_POLL_HBLANKS, 366), 366 + 18);
        assert!(v(ARTS_SHOUT_SEEK_POLL_HBLANKS, 44) < 44 + u32::from(XA_READ_TAIL_VSYNCS));
    }

    /// A window that ends part way into a vsync: the tail's cost takes the
    /// hblanks, not the whole vsync.
    #[test]
    fn the_poll_tail_reads_hblanks() {
        assert_eq!(
            xa_poll_tail_cost_hblanks(2 * HBLANKS_PER_VSYNC, 600, 1900),
            xa_poll_tail_cost(2, 600, 1900)
        );
        assert!(
            xa_poll_tail_cost_hblanks(10, 600, 1900) < 600 + 10,
            "a pause ten hblanks in barely loads the frame"
        );
        assert_eq!(xa_poll_tail_cost_hblanks(0, 600, 1900), 600);
    }

    /// Frost Breath on a full party: the shout from Noa's parked bank loads
    /// its own pass (retail `8` vsyncs), where a seek leaves it to its step
    /// and opens the polls part way into the next (Dragon Fangs' first line:
    /// its cue pass runs `3`, the next `7`).
    #[test]
    fn an_arts_shout_loads_from_where_its_seek_ends() {
        let polled = xa_polled_work_cost;
        let parked = xa_partly_polled_cost(ARTS_SHOUT_PARKED_POLL_HBLANKS, 542, polled);
        assert!(frame_span(parked, 3) >= 6, "parked cue pass {parked}");
        let seek = xa_partly_polled_cost(ARTS_SHOUT_SEEK_POLL_HBLANKS, 600, polled);
        assert_eq!(seek, 600, "the seek outlasts the cue pass's work");
        assert_eq!(frame_span(seek, 3), 3);
        let next = ARTS_SHOUT_SEEK_POLL_HBLANKS - 3 * HBLANKS_PER_VSYNC;
        let onset = xa_partly_polled_cost(next, 620, polled);
        assert!(
            frame_span(onset, 3) >= 6,
            "pass after the seek's cue {onset}"
        );
        assert_eq!(xa_partly_polled_cost(0, 620, polled), polled(620));
    }

    #[test]
    fn the_step_track_counts_from_the_films_first_pass() {
        let mut t = RetailStepTrack::parse("112 1 3\n112 1 4\n112 1 4\n81 0 2\n");
        // The rounds and the cast's opening passes before the film run on
        // the engine's own step and spend nothing.
        assert_eq!(t.next_step(81, 0), None);
        assert_eq!(t.next_step(112, 1), None);
        // The film opens on a pass that left 112:1: the recording's first
        // frame opens there, and its step is the next pass's.
        assert_eq!(t.arm(112, 1), Some(3));
        assert_eq!(t.next_step(112, 1), Some(4));
        assert_eq!(t.next_step(112, 1), Some(4));
        assert_eq!(t.next_step(112, 1), Some(4));
        assert_eq!(t.next_step(81, 0), Some(2));
    }

    /// The field behind the return: the first frame credits the battle's step
    /// and lasts the recording's, every later one opens on its own.
    #[test]
    fn the_step_track_paces_the_field_behind_the_return() {
        let mut t = RetailStepTrack::parse("81 0 2\n233 0 4\n233 0 3\n233 0 2\n");
        assert_eq!(t.field_vsync((true, 2)), None, "not before the film begins");
        t.arm(81, 0);
        assert_eq!(t.field_vsync((false, 2)), None);
        let opens: Vec<(usize, u8)> = (0..14)
            .filter_map(|v| Some((v, t.field_vsync((true, 2))?)))
            .filter_map(|(v, (opens, step))| opens.then_some((v, step)))
            .collect();
        assert_eq!(opens, [(0, 2), (4, 4), (8, 3), (11, 2), (13, 2)]);
        let mut late = RetailStepTrack::parse("81 0 2\n233 0 4\n233 0 3\n");
        late.arm(81, 0);
        let over: Vec<bool> = (0..6)
            .map(|_| {
                late.field_vsync((true, 2));
                late.field_over()
            })
            .collect();
        assert_eq!(over, [false, false, true, true, false, false]);
        let mut bare = RetailStepTrack::parse("81 0 2\n");
        bare.arm(81, 0);
        assert_eq!(bare.field_vsync((true, 2)), None);
    }

    /// The frames ahead of the film's first are spent when it begins.
    #[test]
    fn the_step_track_skips_the_frames_ahead_of_the_films_first() {
        let mut t = RetailStepTrack::parse("10 0 3\n12 0 3\n40 0 2\n10 0 1\n12 0 2\n");
        assert_eq!(t.arm(40, 0), Some(2));
        assert_eq!(t.next_step(10, 0), Some(1));
        assert_eq!(t.next_step(12, 0), Some(2));
    }

    /// A pass counted under the key it opened on, whose frame tail then
    /// stepped the module's phase, is counted under the key it left instead.
    #[test]
    fn the_step_track_rekeys_a_pass_its_frame_tail_moved() {
        let mut t = RetailStepTrack::parse("54 3 1\n54 3 1\n54 4 2\n54 4 3\n");
        assert_eq!(t.arm(54, 3), Some(1));
        assert_eq!(t.next_step(54, 3), Some(1));
        // The third pass was asked on 54:3 (past its last frame) and left 54:4.
        assert_eq!(t.next_step(54, 3), Some(1));
        assert_eq!(t.rekey_last(54, 4), Some(2));
        assert_eq!(t.next_step(54, 4), Some(3));
        // Asked again on the same key, or on one the film never saw: nothing.
        assert_eq!(t.rekey_last(54, 4), None);
        assert_eq!(t.rekey_last(54, 9), None);
    }

    /// The frame whose pass first left the SM in a key is the line just
    /// ahead of that key's first: the inject pass's frame for `0x28`.
    #[test]
    fn the_step_track_names_the_frame_that_entered_each_key() {
        let t = RetailStepTrack::parse("10 0 2\n12 0 3\n40 0 2\n41 0 2\n40 0 4\n");
        assert_eq!(t.entry_step(10, 0), None);
        assert_eq!(t.entry_step(12, 0), Some(2));
        assert_eq!(t.entry_step(40, 0), Some(3));
        assert_eq!(t.entry_step(41, 0), Some(2));
        assert_eq!(t.entry_step(99, 0), None);
    }

    /// A step learned after a frame opened re-times that frame from the tick
    /// it opened on, keeping its id.
    #[test]
    fn a_frame_retimed_after_it_opened_keeps_its_opening_tick() {
        let mut c = BattleFrameClock::default();
        c.set_step(100, 3);
        let id = c.frame_of(101);
        assert_eq!(c.frame_of(103), id + 1);
        c.retime_open_frame(101, 2);
        assert_eq!(c.frame_of(101), id);
        assert_eq!(c.frame_of(102), id + 1);
        assert_eq!(c.frame_of(103), id + 1);
        assert_eq!(c.frame_of(104), id + 2);
    }

    /// A line's fourth column is the frame's measured time, handed out with
    /// its step; a three-column line carries none.
    #[test]
    fn the_step_track_carries_each_frames_time() {
        let mut t = RetailStepTrack::parse("30 0 2 408\n30 0 3\n30 0 3 702\n");
        assert_eq!(t.arm(30, 0), Some(2));
        assert_eq!(t.last_cost(), Some(408));
        assert_eq!(t.next_step(30, 0), Some(3));
        assert_eq!(t.last_cost(), None);
        assert_eq!(t.next_step(30, 0), Some(3));
        assert_eq!(t.last_cost(), Some(702));
    }

    #[test]
    fn the_rand_track_hands_out_each_keys_words_in_order() {
        let mut t = RetailRandTrack::parse("112 4 10\n112 4 11\n112 5 20\nbad line\n");
        assert_eq!(t.next_word(112, 4), Some(10));
        assert_eq!(t.next_word(112, 5), Some(20));
        assert_eq!(t.next_word(112, 4), Some(11));
        assert_eq!(t.next_word(112, 4), None);
        assert_eq!(t.next_word(112, 3), None);
        t.restart();
        assert_eq!(t.next_word(112, 4), Some(10));
        // Outside a band nothing is seated; a band entered afresh counts again.
        assert_eq!(t.pass_word(0x51, 0, false), None);
        assert_eq!(t.pass_word(112, 4, true), Some(10));
        assert_eq!(t.pass_word(112, 4, true), Some(11));
    }

    /// Behind the first action `0` is a turn change, not the menu.
    #[test]
    fn a_turn_change_takes_its_own_word() {
        let mut t =
            RetailRandTrack::parse("every-pass\n0 0 1\n0 0 1\n0 0 1\n10 0 2\nturn 7\nturn 8\n");
        t.arm();
        let got: Vec<_> = [0, 0, 10, 0, 0].map(|s| t.pass_word(s, 0, false)).into();
        assert_eq!(got, [1, 1, 2, 7, 8].map(Some));
    }

    #[test]
    fn an_opening_word_goes_to_the_first_pass_under_any_key() {
        let mut t = RetailRandTrack::parse("every-pass\nopening 9\n112 1 10\n112 1 11\n");
        assert_eq!(t.pass_word(112, 0, true), None, "the film has not begun");
        t.arm();
        // Opened in arm 0 and handing over to arm 1: it spends no word of 1's.
        assert_eq!(t.pass_word(112, 0, true), Some(9));
        assert_eq!(t.pass_word(112, 1, true), Some(10));
        assert_eq!(t.pass_word(112, 1, true), Some(11));
    }

    #[test]
    fn ticks_into_frame_counts_from_the_step_origin() {
        let mut c = BattleFrameClock::default();
        assert_eq!(
            (10..14).map(|t| c.ticks_into_frame(t)).collect::<Vec<_>>(),
            [0, 1, 0, 1]
        );
        c.set_step(7, 3);
        assert_eq!(
            (7..11).map(|t| c.ticks_into_frame(t)).collect::<Vec<_>>(),
            [0, 1, 2, 0]
        );
    }

    /// A step retimed on the tick a pass ran keeps that pass's frame: the
    /// next tick is still inside it, so no second pass opens there.
    #[test]
    fn a_retimed_frame_keeps_its_id() {
        let mut c = BattleFrameClock::default();
        let id = c.frame_of(10);
        c.retime_frame(10, 3);
        assert_eq!(c.frame_of(10), id);
        assert_eq!(c.frame_of(11), id);
        assert_eq!(c.frame_of(12), id);
        assert_eq!(c.frame_of(13), id + 1);
        assert_eq!(c.ticks_into_frame(13), 0);
    }

    #[test]
    fn the_default_clock_is_two_vsync_frames() {
        let c = BattleFrameClock::default();
        for t in 0..20u64 {
            assert_eq!(c.frame_of(t), t / 2);
        }
    }

    #[test]
    fn a_step_change_opens_a_fresh_frame_and_counts_on() {
        let mut c = BattleFrameClock::default();
        // Tick 7 is in frame 3; frame 4 opens on tick 7 at step 3.
        c.set_step(7, 3);
        assert_eq!(c.frame_of(7), 4);
        assert_eq!(c.frame_of(9), 4);
        assert_eq!(c.frame_of(10), 5);
        // Ids never run backwards across a change.
        c.set_step(11, 2);
        assert_eq!(c.frame_of(11), 6);
        assert_eq!(c.frame_of(13), 7);
    }
}

#[cfg(test)]
mod frame_cost_tests {
    use super::*;

    /// A full sweep's walk and bands over the fitted unit on its packets:
    /// Tri-Somersault's `34` packets price `43` at the unit, where the
    /// runner's sweep costs `81` and `106` hblanks.
    #[test]
    fn a_trail_sweep_costs_its_walk_over_the_unit() {
        use crate::derived_cost::{DerivedUnits, trail_sweep_cycles};
        let walk = |cursor: i16| -> Vec<i16> { (0..16).map(|k| cursor - 8 * k).collect() };
        let u = |cursor: i16| DerivedUnits {
            trail_packets: 34,
            weapon_trail_packets: 34,
            trail_sweep_cycles: trail_sweep_cycles(15, &walk(cursor)),
            ..Default::default()
        };
        assert_eq!(leaf_trail_sweep_work(&u(168)), 78 - 43);
        assert_eq!(leaf_trail_sweep_work(&u(180)), 99 - 43);
        // No trail, no term; a streak's packets keep the unit.
        assert_eq!(leaf_trail_sweep_work(&DerivedUnits::default()), 0);
        let streaks = DerivedUnits {
            trail_packets: 12,
            ..Default::default()
        };
        assert_eq!(leaf_trail_sweep_work(&streaks), 0);
    }

    /// A command surface's packets price over the HUD the census base holds:
    /// the item window's `518` against the bare HUD's `76` is the `54`
    /// hblanks `retail-exec battle-cost` reads between the template tick's
    /// cycles on `battle_item_window_gaza2_retail` and on
    /// `battle_rugi_barra_strike` (`137893` against `18816`).
    #[test]
    fn a_surfaces_packets_price_over_the_bare_hud() {
        assert_eq!(surface_frame_work(0x00), 0);
        assert_eq!(surface_frame_work(0xFF), 0);
        assert_eq!(surface_frame_work(0x3C), 54);
        assert_eq!(surface_frame_work(0x1E), 10);
        assert_eq!(surface_frame_work(0x50), 25);
        assert_eq!(
            surface_frame_work(0x3C),
            ((137_893u32 - 18_816) / 2172) as u16
        );
    }

    /// The template tick's packets by the surfaces up, against the retail
    /// interpreter's linked count of `FUN_80031D00` (`retail-exec
    /// battle-cost --mode reached`): Zenoir's Grand Claw (three roster
    /// panels, the plaque `Zenoir Lv3 C`, the move name) links `166`,
    /// Zenoir's Fire Claw (the readout bar, the plaque, the move name) `80`,
    /// an arts frame (the acting and target plaques) `31`. A glyph is a
    /// packet, spaces included.
    #[test]
    fn hud_packets_follow_the_surfaces_up() {
        let wide = HudSurfaces {
            panels: 3,
            plaque: Some(12),
            move_name: Some(10),
            ..HudSurfaces::default()
        };
        assert_eq!(hud_template_packets(&wide), 13 + 126 + 14 + 10);
        let single = HudSurfaces {
            readout: true,
            readout_numerals: 13,
            plaque: Some(6),
            move_name: Some(9),
            ..HudSurfaces::default()
        };
        assert_eq!(hud_template_packets(&single), 13 + 49 + 8 + 9);
        // A first-fight member's bar draws four digits fewer than a late
        // party's: Frog's strike links `69`.
        let early = HudSurfaces {
            readout_numerals: 10,
            ..single
        };
        assert_eq!(
            hud_template_packets(&single) - hud_template_packets(&early),
            6
        );
        let arts = HudSurfaces {
            plaque: Some(4),
            target: Some(10),
            ..HudSurfaces::default()
        };
        assert_eq!(hud_template_packets(&arts), 31);
        // Over the intercept's HUD a party-wide cast costs more, an arts
        // frame less, at the template tick's `266` cycles a packet.
        assert_eq!(hud_template_work(&wide), 9);
        assert_eq!(hud_template_work(&single), -2);
        assert_eq!(hud_template_work(&arts), -7);
        assert_eq!(hud_template_work(&HudSurfaces::default()), -10);
    }

    /// A battle end's HUD against the interpreter's linked counts of
    /// `FUN_80031D00` on states inside the results: the plaques behind the
    /// signal, the report window over them, the level-up window over both,
    /// and the escape line, which stands alone.
    #[test]
    fn a_battle_ends_windows_link_their_packets() {
        let near = |s: &HudSurfaces, retail: u16| {
            let n = hud_template_packets(s);
            assert!(n.abs_diff(retail) <= 4, "{n} against {retail}");
        };
        let gate = HudSurfaces {
            plaque: Some(4),
            target: Some(6),
            ..HudSurfaces::default()
        };
        near(&gate, 27);
        let solo = HudSurfaces {
            report_window: Some(42),
            ..gate
        };
        near(&solo, 131);
        let party = HudSurfaces {
            report_window: Some(50),
            level_window: Some(21),
            ..gate
        };
        near(&party, 194);
        let fled = HudSurfaces {
            banner: Some(30),
            ..HudSurfaces::default()
        };
        near(&fled, 74);
    }

    /// The list walk's share a live part: `.3` hblanks, rounded over the
    /// frame's parts.
    #[test]
    fn the_list_walk_prices_each_live_part() {
        assert_eq!(leaf_part_walk_work(0), 0);
        assert_eq!(leaf_part_walk_work(1), 0);
        assert_eq!(leaf_part_walk_work(2), 1);
        assert_eq!(leaf_part_walk_work(13), 4);
        assert_eq!(leaf_part_walk_work(18), 5);
    }

    /// A ghost costs its body's polygon load: Caruban's two ghosts take a
    /// lone Vahn's breath frame (`0x2B`) to the step-`3` edge, and the
    /// breath's first pool children carry it over; an unknown body keeps the
    /// flat walk cost.
    #[test]
    fn a_frames_work_follows_its_polygons_and_the_polls_multiply_it() {
        assert_eq!(polygon_frame_work(0), POLY_FRAME_BASE);
        assert_eq!(polygon_frame_work(1000), 43 + 184);
        // Tail Flare's flight (`3884` linked) reads retail's step `4`.
        assert_eq!(step_of_cost(polygon_frame_work(3884)), 4);
        // Kiss of Death's arm 4 under its line: an eight-vsync frame.
        assert_eq!(frame_span(xa_polled_work_cost(665), 4), 8);
        // An arts shout's polled frames over the census's work: Sonic
        // Javelin's `600` spans retail's eight vsyncs, Tri-Somersault's first
        // line's `666` its nine.
        assert_eq!(frame_span(arts_shout_census_cost(600), 4), 8);
        assert_eq!(frame_span(arts_shout_census_cost(666), 4), 9);
        assert_eq!(polygon_frame_work(u32::MAX), u16::MAX);
    }

    #[test]
    fn a_ghost_costs_its_bodys_triangles() {
        assert_eq!(ghost_draw_cost(Some(842)), 77);
        assert_eq!(ghost_draw_cost(Some(608)), 56);
        assert_eq!(ghost_draw_cost(None), GHOST_DRAW_COST);
        let breath = measured_frame_cost(1, 0x2B) + 2 * ghost_draw_cost(Some(842));
        assert_eq!(step_of_cost(breath), 2);
        assert_eq!(step_of_cost(breath + effect_pool_cost(2)), 3);
        assert_eq!(effect_pool_cost(50), 80);
    }

    #[test]
    fn the_ring_holds_a_costly_frame_for_sixteen_passes() {
        let mut ring = FrameCostRing::default();
        assert_eq!(ring.push(400), 2);
        assert_eq!(ring.push(600), 3);
        for _ in 0..14 {
            assert_eq!(ring.push(400), 3);
        }
        assert_eq!(
            ring.push(400),
            3,
            "the costly entry is one write from its slot"
        );
        assert_eq!(ring.push(400), 2);
    }

    #[test]
    fn a_frame_past_the_clamp_reads_step_four_and_stores_the_clamp() {
        let mut ring = FrameCostRing::default();
        assert_eq!(ring.push(0x2D1), 4);
        assert_eq!(ring.step(), 4);
        assert_eq!(ring.push(400), 3, "the clamp `0x2BC` reads step 3 after it");
    }

    #[test]
    fn a_raw_cost_on_the_clamps_edge_reads_step_three() {
        let mut ring = FrameCostRing::default();
        assert_eq!(ring.push(0x2D0), 3, "the raw cost is compared, under 0x2D1");
        assert_eq!(ring.newest(), 0x2BC);
        assert_eq!(
            ring.step(),
            3,
            "the stored step, not a reading of the clamp"
        );
        assert_eq!(ring.push(0x2BC), 3, "a raw 0x2BC is stored as it is");
        assert_eq!(ring.step(), 3);
    }

    #[test]
    fn the_frame_waits_on_the_step_before_it() {
        let mut ring = FrameCostRing::default();
        assert_eq!(ring.frame_end(600, FramePace::ADAPTIVE).vsync_wait, 0);
        assert_eq!(ring.frame_end(100, FramePace::ADAPTIVE).vsync_wait, 3);
        let forced = FramePace {
            forced: 2,
            ..FramePace::ADAPTIVE
        };
        let cursor = ring.cursor();
        assert_eq!(
            ring.frame_end(100, forced),
            FrameEnd {
                step: 2,
                vsync_wait: 2
            }
        );
        assert_eq!(ring.cursor(), cursor, "a forced step stores no cost");
    }

    #[test]
    fn an_overrun_stretches_the_frame_and_leaves_the_step() {
        let mut clock = BattleFrameClock {
            step: 4,
            ..BattleFrameClock::default()
        };
        clock.retime_span(100, XA_STREAM_SPAN_EXTRA);
        assert_eq!(clock.step, 4, "the counters advance by the step");
        let id = clock.frame_of(100);
        assert_eq!(clock.frame_of(104), id, "frame spans the step + 1");
        assert_eq!(clock.frame_of(105), id + 1);
    }

    /// The spans the Flying Knee `--cd-trace` recording and the strike
    /// recordings read: `VSync(n)` runs a frame past its step to the first
    /// blank after its cost.
    #[test]
    fn a_frame_spans_the_larger_of_its_step_and_its_cost() {
        assert_eq!(frame_span(630, 3), 3);
        assert_eq!(frame_span(750, 3), 3);
        assert_eq!(frame_span(796, 3), 4);
        assert_eq!(frame_span(707, 4), 4);
        assert_eq!(frame_span(1120, 4), 5);
        assert_eq!(frame_span(1952, 4), 8);
        assert_eq!(frame_span(2113, 4), 9);
        assert_eq!(frame_span(2584, 4), 10);
        assert_eq!(frame_span(200, 0), 1);
        // Retail's step-1 frames of `246` and `249` run in one vsync, its
        // step-2 frames of `516` in two and of `524` in three.
        assert_eq!(frame_span(249, 1), 1);
        assert_eq!(frame_span(258, 1), 2);
        assert_eq!(frame_span(516, 2), 2);
        assert_eq!(frame_span(524, 2), 3);
        assert_eq!(XA_STREAM_SPAN_EXTRA, 1);
    }

    #[test]
    fn a_loaded_frame_costs_its_work_over_the_polls_share() {
        assert_eq!(xa_loaded_frame_cost(282), XA_STREAM_FRAME_COST);
        // A full party's heal: eight- and nine-vsync frames over the table's `595`.
        assert_eq!(frame_span(xa_loaded_frame_cost(595), 4), 8);
        // A lone member's: five over `345`.
        assert_eq!(frame_span(xa_loaded_frame_cost(345), 4), 5);
        // The player arts' typical eight over some `630`.
        assert_eq!(frame_span(xa_loaded_frame_cost(630), 4), 8);
        assert_eq!(
            xa_stream_pass_cost(5, 630, CdTiming::PcsxRedux, true),
            xa_loaded_frame_cost(630)
        );
    }

    #[test]
    fn a_full_partys_fight_settles_on_three_and_a_lone_members_on_two() {
        assert_eq!(steady_battle_frame_step(3), 3);
        assert_eq!(steady_battle_frame_step(2), 2);
        assert_eq!(steady_battle_frame_step(1), 2);
    }
}

//! The battle-end presentation's `World`-free half: the results sequencer's
//! phase constants, the [`VictorySequence`] state the engine walks, and the
//! win-pose tier and pick (`0x8004E78C..0x8004EAEC`).
//!
//! The walk itself, over a `World`, is `legaia_engine_core`'s
//! `world::battle::victory`, which also carries the measured retail timeline.
//!
//! REF: FUN_8004e568 (the results sequencer these constants and kernels are read from)

use legaia_engine_battle_vm::battle_action::BattleEndCause;
use legaia_game_tables::victory_pose::VictoryPoseTable;

/// Vsyncs the pose-8 hold lasts while retail streams the hero voice clip and
/// the reward bank (phases `0 -> 2 -> 4 -> 5`). Measured once on
/// `rim_elm_gimard_victory` under PCSX-Redux (signal v322 -> results v402);
/// a real drive varies it, the engine keeps the measured span.
pub const VICTORY_LOAD_FRAMES: u16 = 80;

/// Vsyncs the side-band stream request `ctx[+0x26B]` stays raised at the
/// head of the load hold: `FUN_80055B4C` raises it with the battle-end
/// signal and the stream tick `FUN_801F17F8` clears it on landing, and the
/// sequencer holds at `0x8004E5C0` until it does - the pose-archive stream,
/// before the phase walk's own two CD waits. Measured on
/// `rim_elm_gimard_victory` under PCSX-Redux (`autorun_victory_timeline.lua`:
/// raised v322..v349 with the signal at v322, the phase walk from v350).
pub const VICTORY_STREAM_FRAMES: u16 = 28;

/// [`VICTORY_LOAD_FRAMES`] on a drive that takes time to seek. The hold is
/// three CD waits and nothing else: the win-pose archive's stream
/// (`ctx[+0x26B]`, the hold at `0x8004E5C0`), the hero's `monster.snd` clip
/// (`FUN_8003E104` at `0x8004ECE4`, waited out by `FUN_8003DE7C(1)` at
/// `0x8004ED4C`) and PROT 0889 (`FUN_8001FC00(0x37B, 0xB, ..)` at
/// `0x8004ED98`, waited out at `0x8004EDA8`). Frame-stepped under Mednafen
/// (`scripts/mednafen/drive-timeline.py --end-out`), the results frame
/// stands `117` vsyncs past the end signal from `noa_levelup_fight_pre` and
/// from `party_battle_gobu_gobu` (played to its win on Cross taps), and
/// `114` from `rim_elm_gimard_seru_capture_before`: each wait opens on a seek
/// of `19` to `23` vsyncs (`DriveStatus` `2`), where PCSX-Redux's drive
/// answers a seek at once. The cause word `_DAT_8007BD2C` reads `0` for
/// `44` vsyncs on all three, `2` for `28`, `28` and `26`, `4` for `45`, `45`
/// and `44`. This is the hold at two vsyncs a pass:
/// [`VICTORY_STREAM_FRAMES_SEEKING`], the pass that drops the request, the
/// pick's pass and [`VICTORY_REST_FRAMES_SEEKING`].
pub const VICTORY_LOAD_FRAMES_SEEKING: u16 = 117;

/// [`VICTORY_STREAM_FRAMES`] on a drive that takes time to seek: the three
/// Mednafen recordings read the request `ctx[+0x26B]` down `42` vsyncs past
/// the signal, on the pass after the one `40` past it, and the pose stored
/// on the next (`44`).
pub const VICTORY_STREAM_FRAMES_SEEKING: u16 = 41;

/// The load hold and the head of it the side-band request stays raised for,
/// `(load, stream)`, on a drive that seeks in time (`seeking`: a console's or
/// Mednafen's) or one that does not (PCSX-Redux's).
pub fn victory_load_window(seeking: bool) -> (u16, u16) {
    if seeking {
        (VICTORY_LOAD_FRAMES_SEEKING, VICTORY_STREAM_FRAMES_SEEKING)
    } else {
        (VICTORY_LOAD_FRAMES, VICTORY_STREAM_FRAMES)
    }
}

/// Sectors of the win-pose archive the end signal's request streams: one
/// `readef.DAT` slot (`FUN_80055B4C(char * 3 - 1)`, `0x801E678C`).
const VICTORY_STREAM_SECTORS: u32 = 33;

/// First sector of the `readef.DAT` slot that holds 1-based character
/// `char_id`'s win poses.
pub fn victory_stream_lba(char_id: u8) -> u32 {
    legaia_engine_battle_vm::battle_cd_drive::READEF_LBA
        + (u32::from(char_id.max(1)) * 3 - 1) * VICTORY_STREAM_SECTORS
}

/// Where a read of [`victory_stream_lba`]'s slot leaves the head.
pub fn victory_stream_end_lba(char_id: u8) -> u32 {
    victory_stream_lba(char_id) + VICTORY_STREAM_SECTORS
}

/// [`victory_load_window`] on a drive that takes time to seek, with the head
/// at `head` as the end signal goes up and the pose of 1-based character
/// `char_id` to stream.
///
/// [`VICTORY_STREAM_FRAMES_SEEKING`] was read off fights whose selector had
/// already sent the head to a voice file. Where it sent it nowhere, the head
/// still stands behind the `0x51` band's read of the same slot and the
/// request's read opens on no long seek: `minigame_muscle_dome` and
/// `overworld_battle_bg_angle_a` start the pose's voice read `26` and `25`
/// vsyncs past the signal, where a head on a voice file starts it `46` past
/// (`frame-cost-film.py`, Mednafen). The window moves by the read law's own
/// difference between the two heads.
///
/// PORT: FUN_8004E568 (the `ctx[+0x26B]` wait at `0x8004E5C0..0x8004E638`)
pub fn victory_load_window_from(head: u32, char_id: u8) -> (u16, u16) {
    use legaia_engine_battle_vm::battle_cd_drive as cd;
    let slot = victory_stream_lba(char_id);
    let read = |from| cd::seeking_read_vsyncs_milli(from, slot, VICTORY_STREAM_SECTORS);
    let saved = read(cd::XA_FILE_LBA[0]).saturating_sub(read(head));
    let saved = ((saved + 500) / 1000) as u16;
    (
        VICTORY_LOAD_FRAMES_SEEKING.saturating_sub(saved),
        VICTORY_STREAM_FRAMES_SEEKING.saturating_sub(saved),
    )
}

/// Vsyncs from the pass that runs phase 0 (the pose pick) to the results
/// frame: the two CD waits the pick starts, the hero's `monster.snd` clip
/// (`0x8004ECE4`, waited out at `0x8004ED4C`) and PROT 0889 (`0x8004ED98`,
/// waited out at `0x8004EDA8`). Under PCSX-Redux the cause word
/// `_DAT_8007BD2C` reads `2` for `16` vsyncs and `4` for `34` on
/// `rim_elm_gimard_victory` at two vsyncs a pass (an end film,
/// `cast-sequence.py --battle-end`); a longer clip holds the first `18` to
/// `21`.
pub const VICTORY_REST_FRAMES: u16 = VICTORY_LOAD_FRAMES - VICTORY_STREAM_FRAMES - 2;

/// Vsyncs from the pass that starts one of the load hold's two reads to its
/// wait's end on PCSX-Redux, for a read of `sectors`: the drive's first sector
/// lands `12` to `13` vsyncs past the `CdlReadN` and the rest at the double
/// speed's `2.5` a vsync. Seven `--cd-trace` end films read the voice clip at
/// `6`, `12`, `13` and `21` sectors (the clip bank's own span in
/// `monster.snd`'s index table: Vahn's `0x12` and `0x14`, Gala's `0x11` and
/// `0x12`, Noa's `0x12`) and the cause word `_DAT_8007BD2C` moving `2 -> 4`
/// on the first pass `15`, `17`, `18` and `21` vsyncs past the pick's, at two
/// vsyncs a pass and at three; the second read, `50` sectors on all seven,
/// ends `33` past its own pass, which is the results frame's pass at three
/// vsyncs a pass and the one after at two.
pub const fn victory_cd_wait_vsyncs(sectors: u16) -> u16 {
    13 + sectors * 2 / 5
}

/// The load hold's count for a wait of `wait` vsyncs started on a pass of
/// `step` vsyncs. The sequencer stands behind the pass's work, so it starts a
/// read and polls it that far into the pass: across 47 end films with a frame
/// counter the cause word moves one vsync past the pass's start at two vsyncs
/// a pass and two past it at three, and the wait runs from the one poll to the
/// other. The count takes the starting pass's step here and gives back the
/// polling pass's, so only a pass length that changes in between moves the
/// end: `preemptive_gala_theeder_end` starts its second read at two vsyncs a
/// pass and opens the results `32` past that pass's start at three, where a
/// count from start to start waited one more pass.
pub fn victory_wait_from_pass(wait: u16, step: u8) -> u16 {
    wait + u16::from(step)
}

/// Sectors of the load hold's second read, the one phase 2 starts and
/// phase 4 waits out (`0x8004ED98` / `0x8004EDA8`): `50` on every traced end
/// film.
pub const VICTORY_REWARD_READ_SECTORS: u16 = 50;

/// [`VICTORY_REST_FRAMES`] on a drive that takes time to seek: each wait
/// opens on its seek. The three Mednafen recordings run `73`, `73` and `70`
/// vsyncs from the pose's pass to the results frame.
pub const VICTORY_REST_FRAMES_SEEKING: u16 = 73;

/// [`VICTORY_REST_FRAMES`] for the drive ([`victory_load_window`]).
pub fn victory_rest_window(seeking: bool) -> u16 {
    if seeking {
        VICTORY_REST_FRAMES_SEEKING
    } else {
        VICTORY_REST_FRAMES
    }
}

/// Where `monster.snd` (raw TOC entry `0x37D`) opens on the disc.
pub const MONSTER_SND_LBA: u32 = 242 + 38_042;
/// Where the reward bank PROT 0889 (raw TOC entry `0x37B`) opens on the disc.
pub const REWARD_BANK_LBA: u32 = 242 + 37_958;

/// [`victory_cd_wait_vsyncs`] on a drive that takes time to seek: the read of
/// `sectors` at `lba` from where the last one left the head. Three Mednafen
/// recordings wait `28`, `28` and `26` vsyncs at two vsyncs a pass on clips of
/// `12`, `12` and `6` sectors behind the pose's archive (the law reads `27.1`
/// and `24.7`), and `45`, `45` and `44` on the reward bank's `50` behind
/// those (`42.0`, behind the clip's transfer to the SPU: `late` cycles into
/// the pass). The `44` is a fight at two vsyncs a pass throughout; the other
/// two pass to three on the transfer.
pub fn victory_cd_wait_seeking(head: u32, lba: u32, sectors: u16, late: u64) -> u16 {
    use legaia_engine_battle_vm::battle_cd_drive as cd;
    let cycles = late + cd::seeking_read_cycles(head, lba, u32::from(sectors));
    cycles.div_ceil(cd::CONSOLE_VSYNC_CYCLES) as u16
}

/// Sectors of PROT 0978, the field back-read overlay the teardown staging
/// loads first (`overlay_loader_b(0x53, 0)`).
const TEARDOWN_OVERLAY_SECTORS: u32 = 2;
/// Sectors of each of the four strips the overlay reads from PROT `0x36C`
/// (`func_0x8003e800(.., 0x10, 1)`).
const TEARDOWN_STRIP_SECTORS: u32 = 0x10;
/// Sectors of the scene pack the overlay reads back last: the largest free
/// heap block over `0x800`, at most `0xC5` (`FUN_8002B790`, state `2`; the
/// word `_DAT_8007B6FC`). The port keeps no such heap, so this is the
/// recorded word: `145` leaving the Rugi fight, `144` leaving a walked
/// `map03` fight, under half a vsync of reading apart.
const TEARDOWN_PACK_SECTORS: u32 = 145;
/// Where PROT 0978 opens on the disc.
const TEARDOWN_OVERLAY_LBA: u32 = 242 + 47_772;
/// Where raw TOC entry `0x36C` opens on the disc, the four strips' file.
const TEARDOWN_STRIP_LBA: u32 = 242 + 37_002;
/// Sectors into the scene's first entry the last read opens at
/// (`0x801F727C`).
const TEARDOWN_PACK_OFFSET: u32 = 0x20;

/// The drive under the teardown staging where it takes time to seek (a
/// console's, Mednafen's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeardownSeek {
    /// Where the last read left the head.
    pub head: u32,
    /// Where the scene's first TOC entry (`*0x80084540`) opens on the disc.
    pub scene_lba: u32,
}

/// The teardown staging: the loader of PROT 0978 that a flee's sequencer arm
/// ticks once a pass (`ctx[+0xC]` `1 -> 2`, `0x8004E64C..0x8004E6E4`) and a
/// won fight's results arm on every pass whose drive word is clear
/// (`0x8004F800..0x8004F8B0`), storing its still-loading return in
/// `ctx[+0xB]`. The frame driver will not leave the battle while that byte is
/// set: with the phase halfword at `0x43` or over it stores `0x42` back and
/// runs the frame (`0x80046DC0..0x80046DD4`); the results hold does not end
/// on it either (`0x8004F784`). A flee has no results hold to cover the
/// reads, so the black screen behind the exit fade stands until they land.
/// The annihilated arm runs none.
///
/// The loader steps one state a pass and polls each read (`FUN_8003DE7C(1)`)
/// on the passes behind the one that issued it, so its length follows the
/// step the passes run at: `190` vsyncs of loading byte on a flee at two
/// vsyncs a pass, `207` at three. State for state, both PCSX-Redux recordings
/// are this walk.
///
/// PORT: FUN_80025358, FUN_801F6B24 (the states and their polls; the reads
/// and uploads themselves are resident in the port)
/// REF: FUN_8004E568, FUN_80046A20
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TeardownLoad {
    /// The state word `DAT_8007B6C8`.
    pub state: u8,
    /// Vsyncs since the pass that issued the read in flight.
    pub waited: u32,
    /// That read's length, in thousandths of a vsync.
    pub read: u32,
    /// That read's length in sectors.
    pub sectors: u32,
    /// Where that read opens on the disc and where the head stood ahead of
    /// it; `None` where the drive answers a seek at once.
    pub place: Option<(u32, u32)>,
    /// The drive, where it takes time to seek.
    pub seek: Option<TeardownSeek>,
}

impl TeardownLoad {
    /// The staging as the end signal arms it.
    pub fn new(seek: Option<TeardownSeek>) -> Self {
        Self {
            seek,
            ..Self::default()
        }
    }

    /// One vsync of the drive's time.
    pub fn tick(&mut self) {
        self.waited = self.waited.saturating_add(1);
    }

    /// One sequencer pass of the loader. Returns the byte `ctx[+0xB]`: `true`
    /// while it is still loading. `drive_busy` is the drive word
    /// `_DAT_8007BC20`: a sounding CD-XA clip holds the whole walk.
    pub fn step(&mut self, drive_busy: bool) -> bool {
        use legaia_engine_battle_vm::battle_cd_drive as cd;
        if drive_busy {
            return true;
        }
        let scene = self.seek.map_or(0, |s| s.scene_lba);
        let issue = match self.state {
            0 => (TEARDOWN_OVERLAY_LBA, TEARDOWN_OVERLAY_SECTORS),
            s @ (6 | 8 | 0xA | 0xC) => (
                TEARDOWN_STRIP_LBA + u32::from((s - 6) / 2) * TEARDOWN_STRIP_SECTORS,
                TEARDOWN_STRIP_SECTORS,
            ),
            0x10 => (scene + TEARDOWN_PACK_OFFSET, TEARDOWN_PACK_SECTORS),
            1 | 7 | 9 | 0xB | 0xD | 0x11 => {
                if self.waited.saturating_mul(1000) < self.read {
                    return true;
                }
                (0, 0)
            }
            0x12.. => return false,
            // `2..=5`, `0xE`, `0xF`: a pass of work, or a poll of an idle drive.
            _ => (0, 0),
        };
        if let (lba, sectors @ 1..) = issue {
            self.sectors = sectors;
            self.waited = 0;
            self.place = self.seek.map(|s| (s.head, lba));
            self.read = match self.seek.as_mut() {
                Some(seek) => {
                    let from = std::mem::replace(&mut seek.head, lba + sectors);
                    cd::seeking_read_vsyncs_milli(from, lba, sectors)
                }
                None => cd::pcsx_read_vsyncs_milli(sectors),
            };
        }
        self.state += 1;
        true
    }
}

/// The results hold: `gp+0xA54` counts one per vsync and the exit fade is
/// spawned once it reaches `0x100` (`0x8004F778` / `0x8004FAF8`).
pub const VICTORY_RESULTS_HOLD_FRAMES: u16 = 0x100;

/// The phase halfword's exit threshold in `FUN_80046A20`
/// (`slti v0,v0,0x43` at `0x80046DAC`).
pub const VICTORY_EXIT_PHASE: u16 = 0x43;

/// The phase halfword's value on the frame the exit fade is spawned
/// (`li v0,0x2; sh v0,0x6ce(a0)` at `0x8004F7A0` / `0x8004FC44`).
pub const VICTORY_FADE_PHASE_SEED: u16 = 2;

/// The level-up jingle - the single category-`11` descriptor, keyed on PROT
/// 0889 in VAB slot 11 (`FUN_8004FCC8(0x50)` at `0x8004F6E8`).
pub const LEVEL_UP_CUE: u16 = 0x50;

/// Story flag the results frame sets (`FUN_8003CE08(0x35)` at
/// `0x8004EECC`) - a "won a battle" latch in the system-flag bank.
pub const VICTORY_STORY_FLAG: u16 = 0x35;

/// Status bits at actor `+0x16E` that force the weak-pose tier
/// (`andi v0,v0,0x107b` at `0x8004E830`).
pub const WEAK_POSE_STATUS_MASK: u16 = 0x107B;

/// Where the sequence is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VictoryPhase {
    /// Phases `0..=4`: the CD loads. The pose actor holds framing 8.
    Loading { frames_left: u16 },
    /// Phase 5 with `ctx[+0x6CE] == 1`: windows up, pose clip playing,
    /// `hold` = `gp+0xA54`.
    Results { hold: u16 },
    /// `ctx[+0x6CE] >= 2`: the exit fade is running; `phase` is the
    /// halfword the exit gate reads.
    Exit { phase: u16 },
}

/// The armed end-of-battle presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VictorySequence {
    pub cause: BattleEndCause,
    pub phase: VictoryPhase,
    /// Seat the sequencer frames and poses (`ctx[+0x13]`, the acting slot):
    /// the member who finished a won fight, the actor that landed the
    /// wiping blow - usually a monster - on a party wipe.
    pub pose_actor: usize,
    /// The chosen win-pose action id, `0x11..=0x18` (`gp+0xA4C`), once
    /// phase 0 has picked it. `None` for a wipe / escape or without the
    /// SCUS table.
    pub pose_id: Option<u8>,
    /// The `monster.snd` bank phase 0 streams into VAB slot 7 for the pose -
    /// the hero's victory voice ([`legaia_game_tables::victory_pose::victory_voice_bank`]),
    /// which the pose clip's cue `0xA1` keys. `None` for a wipe / escape or
    /// without the SCUS table.
    pub voice_bank: Option<u16>,
    /// Whether the sequencer's phase 0 (the pose pick, the voice stream, the
    /// framing depth) has run: it waits out the side-band stream hold at the
    /// sequencer's head.
    pub phase_zero_ran: bool,
    /// Whether the results frame opened its window - the result window
    /// `FUN_801D8DE8(0x41, 0)` on a win (`0x8004F65C`), the loss window
    /// `FUN_801D8DE8(0x42, 0)` on a wipe (`0x8004F900`). A non-zero
    /// special-battle word skips both calls (`0x8004F614` / `0x8004F8F0`),
    /// so an arena leg or a Ra-Seru-forbidden fight ends on the bare scene.
    /// `false` until the results frame runs.
    pub window_opened: bool,
    /// The load hold's `frames_left` at which the win-pose archive has landed
    /// and `ctx[+0x26B]` drops: the hold less its stream head
    /// ([`victory_load_window`]).
    pub stream_landed_at: u16,
    /// Whether the win-pose archive has landed and the stream tick has
    /// dropped the request `ctx[+0x26B]`. The frame driver runs the
    /// sequencer ahead of the loader step that lands the stream
    /// (`0x800470E4`, then `FUN_800520F0`), so the pass the archive lands in
    /// has already returned from the sequencer's head, and phase 0 runs on
    /// the pass after it. Two end films at three vsyncs a pass read the
    /// request down on the pass `30` vsyncs past the signal and the pose
    /// stored `33` past it; at two a pass, `28` and `30`.
    pub stream_cleared: bool,
    /// The step of the pass that raised the signal and with it the stream's
    /// request ([`Self::land_stream`]).
    pub signal_step: u8,
    /// Vsyncs from the pass that runs phase 0 to the results frame
    /// ([`victory_rest_window`]); with the clip's sector count known, to the
    /// end of the voice clip's read alone ([`victory_cd_wait_vsyncs`],
    /// [`victory_cd_wait_seeking`]), with [`Self::reward_wait`] behind it.
    pub rest_after_pick: u16,
    /// Vsyncs of the second read (phase 2's, waited out by phase 4), started
    /// on the first pass once [`Self::rest_after_pick`] has run out; the
    /// results frame opens on the first pass once it has. `0` where the
    /// hold is the one span (no `monster.snd` table).
    pub reward_wait: u16,
    /// The teardown staging's loader ([`TeardownLoad`]) from a flee's signal
    /// or a win's results frame: the exit gate and the results hold wait
    /// while it stands. `None` once it is through, on a wipe, and where the
    /// port skips its load holds.
    pub teardown_load: Option<TeardownLoad>,
    /// The side-band request `ctx[+0x26B]` as the sequencer's head read it
    /// on the latest pass, or `None` on the signal's own pass. The yaw
    /// counter `ctx[+0x6DA]` follows the head's reading, not the request's
    /// state at the pass's tail: the action SM steps it at its own head on
    /// the pass that raises the signal (`0x801E29E4..0x801E2A24`), before the
    /// sequencer runs, and the sequencer skips its step on the pass the
    /// archive lands in, since the loader drops the request behind it
    /// (`0x8004E5C8`, then `FUN_800520F0`).
    pub head_request_up: Option<bool>,
    /// The victory counter `gp+0x9EA` the pose actor's face runs on: zeroed
    /// by the win arm's results frame (`0x8004EF18`), the frame step added at
    /// the head of every battle pass (`0x80046A58..0x80046A7C`).
    pub face_counter: u16,
}

impl VictorySequence {
    /// `ctx[+0x26B]` as retail holds it through this sequence: raised from a
    /// victory's end signal to the first pass [`VICTORY_STREAM_FRAMES`]
    /// vsyncs or more past it (the win-pose archive streaming in;
    /// [`VICTORY_STREAM_FRAMES_SEEKING`] on a drive that seeks in time), idle
    /// from then on and on every other end.
    pub fn side_band_request_up(&self) -> bool {
        matches!(
            (self.cause, self.phase),
            (BattleEndCause::MonsterWipe, VictoryPhase::Loading { .. })
        ) && !self.stream_cleared
    }

    /// The stream tick's half of a load-hold pass, behind the sequencer's:
    /// drop the request once the archive has landed, `frames_left` being the
    /// hold's count as the pass leaves it.
    ///
    /// `step` is the polling pass's step. The read starts and is polled at
    /// the pass's own depth ([`victory_wait_from_pass`]), so a hold that opens
    /// at three vsyncs a pass and drops to two waits one vsync longer: a
    /// signal raised on a three-vsync pass reads the request still up on the
    /// two-vsync pass `28` behind it and down on the next.
    pub fn land_stream(&mut self, frames_left: u16, step: u8) {
        if frames_left + u16::from(self.signal_step)
            <= self.stream_landed_at + u16::from(step.max(1))
        {
            self.stream_cleared = true;
        }
    }
}

impl VictorySequence {
    /// The victory counter while the facial animator reads it in place of a
    /// clip's cursor (`0x8004C808..0x8004C840`): the end signal up,
    /// `ctx[+0x6CE]` past `0` and the celebration bit `0x80` of the module
    /// flags up, which a wipe clears and an escape never raises.
    ///
    /// REF: FUN_8004C7B4
    pub fn face_window(&self) -> Option<u16> {
        (self.cause == BattleEndCause::MonsterWipe
            && matches!(
                self.phase,
                VictoryPhase::Results { .. } | VictoryPhase::Exit { .. }
            ))
        .then_some(self.face_counter)
    }

    /// `true` while the result windows are on screen (results frame through
    /// the exit).
    pub fn results_shown(&self) -> bool {
        matches!(
            self.cause,
            BattleEndCause::MonsterWipe | BattleEndCause::PartyWipe
        ) && matches!(
            self.phase,
            VictoryPhase::Results { .. } | VictoryPhase::Exit { .. }
        )
    }
}

/// The pose **tier** from the pose actor's HP, the round count and its
/// status word (`0x8004E78C..0x8004E83C`): `0` healthy (`hp >= 3/4 max`),
/// `1` (`>= 1/2`), `2` (`>= 1/4`), `3` below that. Two passes then age the
/// tier by one while `round >= tier * 2 + 2` and `tier < 3` - a long fight
/// degrades the pose - and any status in [`WEAK_POSE_STATUS_MASK`] forces
/// tier `4`.
pub fn victory_pose_tier(hp: u16, hp_max: u16, round: u8, status: u16) -> u8 {
    let hp = u32::from(hp);
    let max = u32::from(hp_max);
    let mut tier: u8 = if hp < max >> 1 {
        if hp < max >> 2 { 3 } else { 2 }
    } else if hp < (max * 3) >> 2 {
        1
    } else {
        0
    };
    for _ in 0..2 {
        if u32::from(round) >= u32::from(tier) * 2 + 2 && tier < 3 {
            tier += 1;
        }
    }
    if status & WEAK_POSE_STATUS_MASK != 0 {
        tier = 4;
    }
    tier
}

/// The pose **column** for a tier (`0x8004E870..0x8004EAEC`): each arm draws
/// one `rand()` to choose between its two pairs and a second for the pair's
/// member, so the call order is the retail one.
///
/// | tier | first roll | pair when it passes / fails |
/// |---|---|---|
/// | 0 | `rand & 3 != 0` | healthy / alternate |
/// | 1 | `rand & 1 != 0` | healthy / alternate |
/// | 2 | `rand & 1 != 0` | alternate / weak |
/// | 3 | `rand & 3 != 0` | weak / alternate |
/// | 4 | - | weak |
pub fn victory_pose_column(tier: u8, rng: &mut dyn FnMut() -> u32) -> usize {
    let pair_base = match tier {
        0 => {
            if rng() & 3 != 0 {
                0
            } else {
                2
            }
        }
        1 => {
            if rng() & 1 != 0 {
                0
            } else {
                2
            }
        }
        2 => {
            if rng() & 1 != 0 {
                2
            } else {
                4
            }
        }
        3 => {
            if rng() & 3 != 0 {
                4
            } else {
                2
            }
        }
        _ => 4,
    };
    pair_base + (rng() % 2) as usize
}

/// The win-pose action id for `char_id` (1-based, `DAT_8007BD10[seat]`).
pub fn victory_pose_id(
    table: &VictoryPoseTable,
    char_id: u8,
    tier: u8,
    rng: &mut dyn FnMut() -> u32,
) -> Option<u8> {
    let row = table.get(usize::from(char_id.checked_sub(1)?))?;
    Some(row[victory_pose_column(tier, rng)])
}

/// Packed-pad bit that arms the held-button pose select (Start).
pub const POSE_SELECT_ARM: u32 = 0x0800;

/// The held-button pose select (`0x8004EAF4..0x8004EB8C`): with Start held
/// (`_DAT_8007B850 & 0x800`) as the pose is picked, each held button below
/// overwrites the pick in this order, so the last one held wins:
/// Up `0x11`, Left `0x12`, Down `0x13`, Right `0x14`, L1 `0x15`, L2 `0x16`,
/// R1 + Cross + Select together `0x17`, R2 `0x18`. `held` is the packed
/// per-frame mask (`FUN_8001822C`'s layout). Runs after the table pick and
/// its two `rand()` draws, which it does not undo.
pub fn victory_pose_pad_select(pose: u8, held: u32) -> u8 {
    if held & POSE_SELECT_ARM == 0 {
        return pose;
    }
    let mut pose = pose;
    for (mask, id) in [
        (0x1000u32, 0x11u8),
        (0x8000, 0x12),
        (0x4000, 0x13),
        (0x2000, 0x14),
        (0x0004, 0x15),
        (0x0001, 0x16),
    ] {
        if held & mask != 0 {
            pose = id;
        }
    }
    if held & 0x0148 == 0x0148 {
        pose = 0x17;
    }
    if held & 0x0002 != 0 {
        pose = 0x18;
    }
    pose
}

/// The formation override (`0x8004EB90..0x8004EBAC`): when the battle's first
/// monster id `gp[+0x9F4]` (`0x8007BD0C`) is `0xB3` or `0xB4` - Songi's
/// fights - the pose is forced to `0x17` (`(id + 0x4D) & 0xFF < 2`). Runs
/// after [`victory_pose_pad_select`].
pub fn victory_pose_formation_override(pose: u8, first_monster: u8) -> u8 {
    if first_monster.wrapping_add(0x4D) < 2 {
        0x17
    } else {
        pose
    }
}

/// The framing depth `ctx[+0x6D0]` the win arm leaves at the end of its
/// pose pick (phase 0, `0x8004ED04..0x8004ED48`): under the Battle Camera
/// option's `Close` (config word `0x800846C0 == 0`) the depth halves
/// (`sra` after the sign bias, rounding toward zero), and a pose seat whose
/// character id is `4` (`DAT_8007BD10[seat]`) adds `0x100`; any other option
/// leaves it.
///
/// PORT: FUN_8004E568 (`0x8004ED04..0x8004ED48`)
pub fn victory_pose_camera_depth(depth: i16, camera_close: bool, seat_char: u8) -> i16 {
    if !camera_close {
        return depth;
    }
    let half = depth / 2;
    if seat_char == 4 {
        half.wrapping_add(0x100)
    } else {
        half
    }
}

/// The camera the win arm's results frame seats (`0x8004EF1C..0x8004EF4C`):
/// the yaw counter `ctx[+0x6DA]` at `0x800` when the pose seat's character id
/// is `2` (Noa), else `0x780`, and the framing depth `ctx[+0x6D0] = 0x4E0`.
/// Returns `(yaw, depth)`.
///
/// PORT: FUN_8004E568 (`0x8004EF1C..0x8004EF4C`)
pub fn victory_results_camera(seat_char: u8) -> (i32, i16) {
    (if seat_char == 2 { 0x800 } else { 0x780 }, 0x4E0)
}

/// The boss bark the annihilated arm fires once on its results frame
/// (`0x8004FA24..0x8004FAE8`, through the cue dispatcher `FUN_8004FCC8`, an
/// id `>= 0x100` being a CD-XA voice): keyed on the battle's first monster id
/// `gp[+0x9F4]`. `rand` is drawn only for `0xA9`, which picks one of two
/// barks. `None` for every other formation.
pub fn party_wipe_bark(first_monster: u8, rand: &mut dyn FnMut() -> i32) -> Option<u16> {
    Some(match first_monster {
        0x4C => 0x1A0,
        0x88 => 0x19F,
        0xA2 => 0x1A4,
        0xA3 => 0x1A5,
        0xA4 => 0x1A6,
        0xA5 => 0x1A1,
        0xA6 => 0x1AF,
        // `rand() % 2` on the signed draw (`srl v1,v0,0x1f` .. `subu`).
        0xA9 => (0x1A2 + rand() % 2) as u16,
        0xB4 => 0x1A7,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cause word's `2 -> 4` on the traced end films, from the pick's
    /// pass, is the first pass the clip's wait has run out on; the results
    /// frame is the first pass the second read's has.
    #[test]
    fn the_load_hold_waits_end_on_the_traced_passes() {
        let up = |v: u16, step: u16| v.div_ceil(step) * step;
        // (clip sectors, vsyncs a pass, cause 2 -> 4, pick -> results)
        for (sectors, step, four, results) in [
            (6, 2, 16, 50),
            (12, 2, 18, 52),
            (13, 2, 18, 52),
            (13, 3, 18, 51),
            (21, 3, 21, 54),
        ] {
            let p4 = up(victory_cd_wait_vsyncs(sectors), step);
            assert_eq!(p4, four, "{sectors} sectors at {step}");
            let r = up(
                p4 + victory_cd_wait_vsyncs(VICTORY_REWARD_READ_SECTORS),
                step,
            );
            assert_eq!(r, results, "{sectors} sectors at {step}");
        }
    }

    /// The seeking drive's waits against the three Mednafen recordings': the
    /// clips of Noa's `12` and Vahn's `6` sectors behind the pose's archive,
    /// and the reward bank behind them, each polled on the first pass past it.
    #[test]
    fn the_seeking_drives_waits_are_the_recorded_ones() {
        let up = |n: u16, step: u16| n.div_ceil(step) * step;
        for (char_id, start, sectors, step, clip, reward) in [
            (2u8, 2_648u32, 12u16, 3u16, 28u16, 45u16),
            (1, 2_672, 6, 2, 26, 44),
        ] {
            let lba = MONSTER_SND_LBA + start;
            let w = victory_cd_wait_seeking(victory_stream_end_lba(char_id), lba, sectors, 0);
            assert_eq!(up(w, 2), clip);
            // `110` hblanks of transfer ahead of the second read.
            let end = lba + u32::from(sectors);
            let w =
                victory_cd_wait_seeking(end, REWARD_BANK_LBA, VICTORY_REWARD_READ_SECTORS, 236_000);
            assert_eq!(up(w, step), reward);
        }
    }

    /// A head left behind the round's last side-band read saves the request
    /// its long seek; one on a voice file does not, whichever file it is.
    #[test]
    fn the_win_pose_read_is_short_from_the_side_band() {
        use legaia_engine_battle_vm::battle_cd_drive::XA_FILE_LBA;
        let (load, stream) = victory_load_window(true);
        assert_eq!(victory_load_window_from(XA_FILE_LBA[1], 1), (load, stream));
        assert_eq!(
            victory_load_window_from(victory_stream_end_lba(1), 1),
            (load - 18, stream - 18)
        );
    }

    #[test]
    fn the_side_band_request_covers_the_head_of_the_load_hold_only() {
        let seq = |cause, phase| VictorySequence {
            cause,
            phase,
            pose_actor: 0,
            pose_id: None,
            voice_bank: None,
            phase_zero_ran: false,
            window_opened: false,
            stream_landed_at: VICTORY_LOAD_FRAMES - VICTORY_STREAM_FRAMES,
            stream_cleared: false,
            signal_step: 2,
            rest_after_pick: VICTORY_REST_FRAMES,
            reward_wait: 0,
            teardown_load: None,
            head_request_up: None,
            face_counter: 0,
        };
        // The request drops on the first pass that leaves the hold
        // VICTORY_STREAM_FRAMES vsyncs or more in, whatever the pass's step:
        // at two vsyncs a pass the pass 28 in, at three the pass 30 in.
        for (step, landed) in [(2u16, 28u16), (3, 30)] {
            let mut s = seq(
                BattleEndCause::MonsterWipe,
                VictoryPhase::Loading {
                    frames_left: VICTORY_LOAD_FRAMES,
                },
            );
            s.signal_step = step as u8;
            let mut cleared_at = None;
            for k in (step..=VICTORY_LOAD_FRAMES).step_by(usize::from(step)) {
                assert!(
                    s.side_band_request_up(),
                    "step {step}: down ahead of pass {k}"
                );
                s.land_stream(VICTORY_LOAD_FRAMES - k, step as u8);
                if !s.side_band_request_up() {
                    cleared_at = Some(k);
                    break;
                }
            }
            assert_eq!(cleared_at, Some(landed), "step {step}");
        }
        // Four passes at three and the rest at two: the pass 28 in polls a
        // vsync earlier in itself than the signal's pass asked, so the
        // request stands until the pass 30 in.
        let mut s = seq(
            BattleEndCause::MonsterWipe,
            VictoryPhase::Loading {
                frames_left: VICTORY_LOAD_FRAMES,
            },
        );
        s.signal_step = 3;
        s.land_stream(VICTORY_LOAD_FRAMES - 28, 2);
        assert!(s.side_band_request_up());
        s.land_stream(VICTORY_LOAD_FRAMES - 30, 2);
        assert!(!s.side_band_request_up());
        assert!(
            !seq(
                BattleEndCause::MonsterWipe,
                VictoryPhase::Results { hold: 0 }
            )
            .side_band_request_up()
        );
        assert!(
            !seq(BattleEndCause::PartyWipe, VictoryPhase::Results { hold: 0 })
                .side_band_request_up()
        );
    }

    #[test]
    fn the_pad_select_needs_start_and_the_last_held_button_wins() {
        assert_eq!(victory_pose_pad_select(0x13, 0x1000), 0x13);
        assert_eq!(victory_pose_pad_select(0x13, 0x0800 | 0x1000), 0x11);
        assert_eq!(
            victory_pose_pad_select(0x13, 0x0800 | 0x1000 | 0x0004),
            0x15
        );
        // R1 + Cross + Select together, then R2 over it.
        assert_eq!(victory_pose_pad_select(0x11, 0x0800 | 0x0148), 0x17);
        assert_eq!(victory_pose_pad_select(0x11, 0x0800 | 0x0140), 0x11);
        assert_eq!(
            victory_pose_pad_select(0x11, 0x0800 | 0x0148 | 0x0002),
            0x18
        );
    }

    #[test]
    fn songi_forces_pose_0x17_and_the_wipe_bark_keys_on_the_first_monster() {
        assert_eq!(victory_pose_formation_override(0x12, 0xB3), 0x17);
        assert_eq!(victory_pose_formation_override(0x12, 0xB4), 0x17);
        assert_eq!(victory_pose_formation_override(0x12, 0xB5), 0x12);
        assert_eq!(victory_pose_formation_override(0x12, 0xB2), 0x12);
        let rng = |v: i32| move || v;
        assert_eq!(party_wipe_bark(0xA4, &mut rng(0)), Some(0x1A6));
        assert_eq!(party_wipe_bark(0xA9, &mut rng(7)), Some(0x1A3));
        assert_eq!(party_wipe_bark(0xA9, &mut rng(8)), Some(0x1A2));
        assert_eq!(party_wipe_bark(0x49, &mut rng(0)), None);
    }

    #[test]
    fn tier_follows_hp_quarters_then_ages_with_rounds() {
        assert_eq!(victory_pose_tier(100, 100, 0, 0), 0);
        assert_eq!(victory_pose_tier(75, 100, 0, 0), 0);
        assert_eq!(victory_pose_tier(74, 100, 0, 0), 1);
        assert_eq!(victory_pose_tier(50, 100, 0, 0), 1);
        assert_eq!(victory_pose_tier(49, 100, 0, 0), 2);
        assert_eq!(victory_pose_tier(25, 100, 0, 0), 2);
        assert_eq!(victory_pose_tier(24, 100, 0, 0), 3);
        // Round 2 ages tier 0 to 1; the second pass needs round >= 4.
        assert_eq!(victory_pose_tier(100, 100, 2, 0), 1);
        assert_eq!(victory_pose_tier(100, 100, 4, 0), 2);
        assert_eq!(victory_pose_tier(100, 100, 6, 0), 2);
        // Tier 3 never ages; a status forces 4.
        assert_eq!(victory_pose_tier(1, 100, 9, 0), 3);
        assert_eq!(victory_pose_tier(100, 100, 0, 0x1000), 4);
    }

    #[test]
    fn column_picks_the_pair_then_the_member() {
        // First roll passes (`& 3 != 0`), second roll odd -> healthy col 1.
        let mut rolls = vec![1u32, 1].into_iter();
        let mut rng = || rolls.next().unwrap();
        assert_eq!(victory_pose_column(0, &mut rng), 1);
        // First roll fails -> alternate pair, even member.
        let mut rolls = vec![4u32, 2].into_iter();
        let mut rng = || rolls.next().unwrap();
        assert_eq!(victory_pose_column(0, &mut rng), 2);
        // Tier 3: pass -> weak pair.
        let mut rolls = vec![1u32, 0].into_iter();
        let mut rng = || rolls.next().unwrap();
        assert_eq!(victory_pose_column(3, &mut rng), 4);
        // Tier 4 draws only the member roll.
        let mut rolls = vec![7u32].into_iter();
        let mut rng = || rolls.next().unwrap();
        assert_eq!(victory_pose_column(4, &mut rng), 5);
    }

    #[test]
    fn pose_id_indexes_the_one_based_character_row() {
        let table: VictoryPoseTable = [
            [0x13, 0x14, 0x11, 0x12, 0x15, 0x16],
            [0x11, 0x13, 0x12, 0x14, 0x15, 0x16],
            [0x13, 0x14, 0x11, 0x12, 0x15, 0x16],
            [0x11, 0x12, 0x13, 0x14, 0x15, 0x16],
        ];
        let mut rolls = vec![1u32, 1].into_iter();
        let mut rng = || rolls.next().unwrap();
        assert_eq!(victory_pose_id(&table, 2, 0, &mut rng), Some(0x13));
        let mut rng = || 0;
        assert_eq!(victory_pose_id(&table, 0, 0, &mut rng), None);
        assert_eq!(victory_pose_id(&table, 5, 0, &mut rng), None);
    }
}

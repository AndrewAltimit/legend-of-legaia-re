//! How long the CD drive keeps a slot-B summon module waiting before its voice.
//!
//! A summon module parks the drive on its voice's `XA*.XA` file on one arm
//! (`FUN_8003EAE4(0, slot)`, `CdlSetloc` + `CdlSeekL`) and polls the seek on a
//! later one (`FUN_8003F2B8(1)`, `CdSync(1)`), returning busy until the drive
//! reports it done; only then does the arm call the head cue. The battle's own
//! seek-ahead selector (`FUN_8004DA00`, [`crate::battle_voice`]) has
//! parked the head on the caster's fanfare file a moment before, and the
//! module's seek waits that one out first. The port's streams are resident, so
//! nothing reads, but the wait is retail's: a module that passed it at once
//! started its voice up to a second early.
//!
//! [`seek_vsyncs`] is the drive's seek time over the sector distance, fitted to
//! mednafen's CD controller across the library's summon states
//! (`scripts/mednafen/drive-timeline.py`, `PSRCounter` at the seek's first
//! frame): a fixed `0.3` s for a seek of `2250` sectors or more, plus a full-disc
//! traverse of `72 * 60 * 75` sectors a second, plus two vsyncs of the logical
//! seek (`DriveStatus` `3`, then `-2`) before the command completes. Orb's
//! `XA27 -> XA13` (`53944` sectors) reads `15.60M..16.17M` cycles at its first
//! frame against `15.80M` here; the `XA8` seeks from the side-band region
//! (`25147`, `25444`, `25741` sectors) `12.44M..13.07M` against `12.79M..12.85M`;
//! `XA8 -> XA13` `11.17M` in `11.14M..11.71M`; `XA8 -> XA7` `10.53M` in
//! `10.12M..10.68M`. This is the emulator's drive, which the real-PCM oracle
//! scores against; no console has been timed.
//!
//! [`cd_sync_wait`] is the poll itself, the SCUS wrapper every one of those
//! arms calls; [`CdDrive::poll_busy`] is that call against the modelled drive.
//!
//! REF: FUN_8003EAE4, FUN_8004DA00

/// The R3000's clock, cycles a second.
pub const CPU_HZ: u64 = 33_868_800;
/// The console's vsync in millihertz (`59.8261` Hz).
pub const VSYNC_MILLIHZ: u64 = 59_826;
/// Every seek of [`LONG_SEEK_SECTORS`] or more costs this much on top of its
/// distance: `0.3` s.
pub const LONG_SEEK_CYCLES: u64 = CPU_HZ * 3 / 10;
/// The distance from which a seek takes [`LONG_SEEK_CYCLES`].
pub const LONG_SEEK_SECTORS: u32 = 2250;
/// The sled crosses the whole disc in a second: `72 * 60 * 75` sectors.
pub const TRAVERSE_SECTORS_PER_SECOND: u64 = 72 * 60 * 75;
/// The shortest seek, cycles.
pub const MIN_SEEK_CYCLES: u64 = 20_000;
/// The logical seek's vsyncs after the physical one, before `CdSync` reports
/// the command complete.
pub const LOGICAL_SEEK_VSYNCS: u32 = 2;

/// Absolute start LBA of `XA1.XA` .. `XA34.XA` on the USA disc (the ISO9660
/// directory; `disc-extract list`). The seek table `0x801C6ED8 + n * 8` that
/// `FUN_8003EAE4` reads holds file `XA<n + 1>` at index `n`: the summon states'
/// seeks to clip `0x1A`, `0xC`, `0xD`, `7` and `6` land on `XA27`, `XA13`,
/// `XA14`, `XA8` and `XA7`'s first sectors.
pub const XA_FILE_LBA: [u32; 34] = [
    59449, 60513, 61025, 62001, 62369, 63265, 63697, 67185, 69273, 70785, 72337, 74297, 76833,
    80913, 86441, 93673, 95393, 98865, 103153, 104505, 108265, 108913, 117089, 121665, 123873,
    128649, 130777, 131449, 132161, 132833, 133153, 133697, 134065, 134497,
];

/// Where the head stands once a cast's side-band read is done: the start of
/// `summon.dat` (extraction PROT 0893, raw TOC index `0x37F`, relative LBA
/// `41006` past `PROT.DAT` at `242`). The summon states read `41347..42104`
/// there just before their fanfare seek; the slot's own offset moves a seek by
/// well under a vsync.
pub const SIDE_BAND_LBA: u32 = 242 + 41006;

/// `readef.DAT` (extraction PROT 0894, relative LBA `44405`): the turn picks'
/// side-band slots, `33` sectors each from the base slot.
pub const READEF_LBA: u32 = 242 + 44405;

/// Where the head stands behind the read of a summon's module, the images PROT
/// `0903..=0934` (relative LBA `47306..=47471`).
pub const CAST_MODULE_LBA: u32 = 242 + 47306;

/// Where the head stands when a capture-class cast's band seeks its voice
/// file: past the cast module the band's `0x28` read paged in, the capture
/// images PROT `0935..=0966` (relative LBA `47471..=47605`, `134` sectors, a
/// fortieth of a vsync of travel end to end).
pub const CAPTURE_MODULE_LBA: u32 = 242 + 47471;

/// Vsyncs state `0x6F` polls the capture band's seek: `0x6E` issues
/// `FUN_8003EAE4(0, clip)` (`jal 0x8003EAE4` at `0x801E4F40`, `CdlSetloc` +
/// `CdlSeekL`) to the acting monster's voice file, `clip` the byte
/// `0x800787AF[DAT_8007BD09[seat]]` (`0x801E4F18..0x801E4F3C`), and `0x6F`
/// waits on `FUN_8003F2B8(1)` until the drive reports it done. Frame-stepped,
/// `zora_glare_petrify_pre` and `cort_evil_seru_magic_mid_cast` stand in `0x6F`
/// with mednafen's `CdlSeekL` (`0x15`) in flight to `XA23` and `XA22`'s first
/// sectors, `9.64M` and `15.58M` cycles of the physical seek left, under this
/// law's `17.4M` and `16.6M` from the module's head.
pub fn capture_seek_vsyncs(clip: u32) -> Option<u32> {
    clip_lba(clip).map(|lba| seek_vsyncs(CAPTURE_MODULE_LBA, lba))
}

/// The seek-table clip a CD-XA cue id plays from: `(id - 0x100) >> 3`, with
/// slots `1`, `3` and `5` remapped onto the streamed banks `0x1A`, `0x1B` and
/// `0x1C` (`FUN_8004FCC8`, `0x8004FD04..0x8004FD34`). `None` below `0x100`,
/// the ring's ids.
///
/// REF: FUN_8004FCC8
pub fn voice_cue_clip(id: u16) -> Option<u32> {
    let slot = u32::from(id.checked_sub(0x100)?) >> 3;
    Some(match slot {
        1 => 0x1A,
        3 => 0x1B,
        5 => 0x1C,
        other => other,
    })
}

/// The battle seek-ahead selector's clip for a party seat's Magic action
/// (`FUN_8004DA00`, class `2`): the seat's fanfare file `0x19 + slot` when the
/// spell's class byte (`DAT_800754C8`) is below `0x14`, the shared `7`
/// otherwise. `slot` is the seat's 1-based party slot (`DAT_8007BD10`). Orb's
/// Vahn seeks `0x1A` (`XA27`); Swordie, Theeder, Nighto and Gilium's casts `7`
/// (`XA8`).
pub fn party_magic_seek_clip(slot: u8, spell_class: u8) -> u8 {
    if spell_class < 0x14 {
        slot.wrapping_add(0x19)
    } else {
        7
    }
}

/// The battle seek-ahead selector's seek on PCSX-Redux's drive, as state
/// `0x0A`'s poll sees it: none. Through `battle_item_target_gaza2_retail`'s
/// round (two attack strings, an item, a fourth action) every `0x0A` leaves on
/// its first pass, `2..3` vsyncs after it opens (the arena watch's path log,
/// `docs/tooling/randomizer-internals.md`). Mednafen's drive, and a
/// console's, take [`seek_vsyncs`]. A PCSX-Redux battle (`CdTiming::PcsxRedux`)
/// times the selector's seek on this.
pub const PCSX_REDUX_SEEK_VSYNCS: u32 = 0;

/// CPU cycles from a data read's `CdlReadN` to its second sector on
/// PCSX-Redux, whatever the distance from the head: the drive answers the
/// first sector a single-speed sector time in, then waits thirty
/// double-speed sector times once the location has changed
/// (`cdrom.cc`, `readInterrupt`'s `m_locationChanged`). The field's
/// `autorun_field_cd_trace.lua` recordings read `7_229_8xx` on every chunk
/// (`legaia_engine_field::scene_transition_actor::READ_SECOND_SECTOR_CYCLES`).
pub const PCSX_READ_SECOND_SECTOR_CYCLES: u64 = 7_229_850;

/// CPU cycles a sector takes at double speed (`150` a second): the game's
/// driver `FUN_8003DAA8` issues `CdlSetmode` `0xA0` ahead of every read.
pub const PCSX_READ_SECTOR_CYCLES: u64 = CPU_HZ / 150;

/// CPU cycles from the last sector to the driver state `6` the poll
/// `FUN_8003DE7C(1)` reads as idle: the `CdlPause` the last sector's
/// interrupt issues, and its completion.
pub const PCSX_READ_PAUSE_CYCLES: u64 = 16_000;

/// CPU cycles a vsync spans on PCSX-Redux (`60` Hz).
pub const PCSX_VSYNC_CYCLES: u64 = CPU_HZ / 60;

/// CPU cycles a data read of `sectors` runs on PCSX-Redux, from the
/// `CdlReadN` to the poll's idle: the wait to the second sector
/// ([`PCSX_READ_SECOND_SECTOR_CYCLES`]), the rest at double speed and the
/// pause. The field's chunk stream reads the same drive on the same law.
pub const fn pcsx_read_cycles(sectors: u32) -> u64 {
    if sectors == 0 {
        return 0;
    }
    let last = if sectors == 1 {
        2 * PCSX_READ_SECTOR_CYCLES
    } else {
        PCSX_READ_SECOND_SECTOR_CYCLES + (sectors as u64 - 2) * PCSX_READ_SECTOR_CYCLES
    };
    last + PCSX_READ_PAUSE_CYCLES
}

/// Cycles a seeking drive takes to start reading again from a pause, where the
/// head stays inside [`LONG_SEEK_SECTORS`] (a longer seek pays
/// [`LONG_SEEK_CYCLES`] in its place).
pub const READ_RESTART_CYCLES: u64 = 1_237_952;

/// Cycles of a seeking drive's `CdlPause` behind a read's last sector, at the
/// disc's inner edge; [`read_pause_cycles`] adds the head's distance out.
pub const READ_PAUSE_BASE_CYCLES: u64 = 1_124_584;

/// Cycles of a data read outside the fixed parts of the law. About `50_000`
/// are the mean of the random `0` to `100_000` Mednafen adds to each
/// `CdlPause`; the rest covers the commands' responses and the interrupt that
/// sends the pause.
/// `33` Mednafen reads ([`seeking_read_cycles`]) run this much past the rest
/// of the law, give or take `0.15` of a vsync.
pub const READ_COMMAND_CYCLES: u64 = 80_000;

/// CPU cycles a vsync spans on an NTSC console ([`VSYNC_MILLIHZ`]).
pub const CONSOLE_VSYNC_CYCLES: u64 = CPU_HZ * 1000 / VSYNC_MILLIHZ;

/// Cycles of the `CdlPause` that ends a double-speed read at `lba`: it grows
/// with the head's distance from the disc's centre, so a read out at PROT's
/// end pauses `2.9` vsyncs where one in the first scenes' blocks takes `2.0`.
pub const fn read_pause_cycles(lba: u32) -> u64 {
    READ_PAUSE_BASE_CYCLES + lba as u64 * 42_596 / (60 * 75)
}

/// CPU cycles a data read of `sectors` at `to` runs on a drive that takes time
/// to seek, from the command to the poll's idle, with the head paused at
/// `from`: the sled's travel ([`physical_seek_cycles`]) or the restart, a
/// sector to settle and one to find the header, the sectors, and the pause.
///
/// This is Mednafen's drive, whose rules are its author's console
/// measurements; no console has been timed here. Frame-stepped
/// (`scripts/mednafen/drive-timeline.py`), every read of two battle ends and
/// returns (`1` to `181` sectors, from a pause and across half of PROT) and of
/// five summons' side-band slots lands within `0.3` of a vsync of it: a
/// `33`-sector slot behind another `19.0` vsyncs against PCSX-Redux's `25.6`
/// ([`pcsx_read_cycles`]), and the same slot from a voice file `38`.
pub fn seeking_read_cycles(from: u32, to: u32, sectors: u32) -> u64 {
    if sectors == 0 {
        return 0;
    }
    let travel = physical_seek_cycles(from, to);
    let restart = if from.abs_diff(to) < LONG_SEEK_SECTORS {
        READ_RESTART_CYCLES
    } else {
        0
    };
    READ_COMMAND_CYCLES
        + travel
        + restart
        + (2 + u64::from(sectors)) * SECTOR_CYCLES
        + read_pause_cycles(to + sectors)
}

/// Cycles from a read's `CdlSetloc` to its first sector on the drive of
/// [`seeking_read_cycles`]: the read less its `CdlPause` and the sectors
/// behind the first.
pub fn seeking_first_sector_cycles(from: u32, to: u32) -> u64 {
    seeking_read_cycles(from, to, 1).saturating_sub(read_pause_cycles(to))
}

/// [`seeking_read_cycles`] in thousandths of a console's vsync.
pub fn seeking_read_vsyncs_milli(from: u32, to: u32, sectors: u32) -> u32 {
    (seeking_read_cycles(from, to, sectors) * 1000 / CONSOLE_VSYNC_CYCLES) as u32
}

/// [`pcsx_read_cycles`] in thousandths of PCSX-Redux's vsync.
pub const fn pcsx_read_vsyncs_milli(sectors: u32) -> u32 {
    (pcsx_read_cycles(sectors) * 1000 / PCSX_VSYNC_CYCLES) as u32
}

/// `CdSync`'s answer for a command that has completed (`CdlComplete`).
pub const CD_SYNC_COMPLETE: u32 = 2;
/// `CdSync`'s answer while the command is still running (`CdlNoIntr`).
pub const CD_SYNC_NO_INTR: u32 = 0;

/// The game's wait on the drive's last command (`FUN_8003F2B8(mode)`), over
/// `sync` = `CdSync(1, 0x8007BC10)`, the library's non-blocking status read.
///
/// - `mode == 0` blocks: it reads the status until it is
///   [`CD_SYNC_COMPLETE`], calling `vsync` (`VSync(0)`) after every read that
///   is not, and returns that status (`2`).
/// - any other mode polls once: `0` when the command is complete, `1` while
///   it is not - the busy return the cast arms branch on. With the debug word
///   `0x8007B6D0` bit 0 set (`debug`), a busy poll hands the status to
///   `trace` first (the `"Cd Check %d"` print, whose `%d` is the status still
///   standing in `a1`).
///
/// A status that is neither complete nor running (`CdlDiskError`, `5`) is
/// busy to both arms: the blocking one spins on it for good.
///
/// PORT: FUN_8003F2B8
pub fn cd_sync_wait(
    mode: u32,
    debug: bool,
    mut sync: impl FnMut() -> u32,
    mut vsync: impl FnMut(),
    mut trace: impl FnMut(u32),
) -> u32 {
    if mode == 0 {
        loop {
            let status = sync();
            if status == CD_SYNC_COMPLETE {
                return status;
            }
            vsync();
        }
    }
    let status = sync();
    if status == CD_SYNC_COMPLETE {
        return 0;
    }
    if debug {
        trace(status);
    }
    1
}

/// The drive's start LBA for seek-table clip `index` (`XA<index + 1>`).
pub fn clip_lba(index: u32) -> Option<u32> {
    XA_FILE_LBA.get(index as usize).copied()
}

/// Cycles of the sled's own travel from `from` to `to`.
pub fn physical_seek_cycles(from: u32, to: u32) -> u64 {
    let d = from.abs_diff(to);
    let cycles = (u64::from(d) * CPU_HZ / TRAVERSE_SECTORS_PER_SECOND).max(MIN_SEEK_CYCLES);
    if d >= LONG_SEEK_SECTORS {
        cycles + LONG_SEEK_CYCLES
    } else {
        cycles
    }
}

/// Where the head stands as the Muscle Dome hub raises its ROUND card: the end
/// of the battle's pre-stage reads in `PROT.DAT` (`minigame_muscle_dome`).
pub const DOME_PRESTAGE_LBA: u32 = 28_690;

/// Cycles the drive takes to reach the ROUND card's line (clip `0x1F`) past a
/// start on a parked head. The pre-stage's last act parks the head on `XA1`
/// about four vsyncs ahead of the line, the line's own `CdlSetloc` waits that
/// seek out, and the sled then runs to `XA32`. Frame-stepped,
/// `minigame_muscle_dome` seeks `59449` on vsync `97`, raises the line on
/// `101`, seeks `133697` on `121` and is heard on `164`.
pub fn dome_round_line_cycles() -> u64 {
    const AHEAD: u64 = 4 * CPU_HZ / 60;
    let (xa1, line) = (XA_FILE_LBA[0], XA_FILE_LBA[0x1F]);
    physical_seek_cycles(DOME_PRESTAGE_LBA, xa1) - AHEAD + physical_seek_cycles(xa1, line)
}

/// CPU cycles a sector takes at double speed.
pub const SECTOR_CYCLES: u64 = CPU_HZ / 150;

/// Mednafen's cycles from the clip player's `CdlSetloc` (`FUN_8003D53C`) to
/// its `CdlSeekL`'s completion, outside the sled's travel: the two commands'
/// responses, the logical seek's sector and the interrupts between them.
/// `frame-cost-film.py` on `player_steal_skeleton_pre`: the drive's own
/// `PSRCounter` puts the completion `203` and `198` hblanks past the issue on
/// the two shouts, `52` of them the travel from `XA1` to `XA2`.
pub const MEDNAFEN_CLIP_SEEK_CYCLES: u64 = 320_000;

/// Mednafen's cycles from that completion to the stop watch's `Pause` outside
/// the clip's own sectors: the four commands to `CdlReadS`, the spin back up
/// from a paused drive (`1237952` cycles, `psx/cdc.cpp`) and the sectors the
/// head runs past the end before a `GetlocL` reads it. `4.5` vsyncs on
/// the first shout, off the `Pause`'s own count; the second's falls in the
/// same vsync.
pub const MEDNAFEN_CLIP_READ_CYCLES: u64 = 2_550_000;

/// Mednafen's cycles from a clip's `CdlSeekL` completion to its file's first
/// sector sounding at the CD input, on the clock the cast's ring cues key on.
/// The `CdlReadS` restart from a paused drive ([`READ_RESTART_CYCLES`],
/// `psx/cdc.cpp`) and one sector ([`SECTOR_CYCLES`]) read `1_463_744`, and the
/// steal's two shouts (`XA2` channels `9` and `14`, frame-stepped from
/// `player_steal_skeleton_pre`, each channel `n` sounding `n` sectors later)
/// sound `1901` and `1871` SPU samples past their seeks' completion
/// ([`mednafen_clip_open_cycles`] after the `CdlSetloc`), mean `1_448_500`.
///
/// That mean is on the frame's clock, and the recording hears the voice
/// against the cues beside it, which a vertical blank's sound tick keys
/// (`FUN_80065BAC`). Held against the cue key-ons of the same cast, sample
/// for sample (`audio-pcm.py`'s `cast_steps` run, the cues on retail's own
/// vsyncs), the four shouts of the plain and the cast-core recordings stand
/// `39`, `52`, `44` and `77` samples ahead of that mean, `53` at theirs:
/// `40_700` cycles. A shout's waveform correlates only within a few samples
/// (`0.94` on its own lag and `0.0` nine samples off), so the row reads which
/// side of that spread a recording's shout fell on. The four stand apart by
/// about the drive's random seek term (`0..25_000` cycles a seek).
pub const MEDNAFEN_CLIP_FIRST_SECTOR_CYCLES: u64 = 1_407_800;

/// Mednafen's cycles from a clip's `CdlSetloc` to the first of the commands
/// that run back to back until its `Pause`. The sequencer `FUN_8003D764` sends
/// nothing while the `CdlSeekL` runs (state `1`); from its completion on each
/// command goes out of the last one's interrupt, the read's own
/// (`0x0E`, `0x02`, `0x0D`, `0x1B`, then `CdlGetstat` until the drive reads)
/// as the stop watch's after it.
pub fn mednafen_clip_open_cycles(from: u32, to: u32) -> u64 {
    MEDNAFEN_CLIP_SEEK_CYCLES + physical_seek_cycles(from, to)
}

/// Where a field scene leaves the drive's head: the end of its last read out
/// of `PROT.DAT`. Read back off seven one-shots started without a seek-ahead
/// from a `town01` state standing in play, whose files lie `59449` to `128649`
/// sectors in: with this head [`field_clip_start_cycles`] gives each start
/// within `0.1` ms of the others. `PROT.DAT` ends at sector `59449`, so another
/// scene's head moves a start by `90` ms at most.
pub const FIELD_HEAD_LBA: u32 = 23_500;

/// Mednafen's cycles from a field one-shot's start (`FUN_8003D53C`) to its
/// file's first sector at the CD input, when no seek-ahead (`FUN_80019794`)
/// parked the head on the file. `None` for a clip outside the table.
///
/// REF: FUN_8003D53C, FUN_8003D764
pub fn field_clip_start_cycles(clip: u32) -> Option<u64> {
    let to = clip_lba(clip)?;
    Some(mednafen_clip_open_cycles(FIELD_HEAD_LBA, to) + MEDNAFEN_CLIP_FIRST_SECTOR_CYCLES)
}

/// Mednafen's cycles from that point to the `Pause` on a clip of `span`
/// vsyncs, whose end sector the player puts `ceil(span * 2.5)` past its first
/// (`0x8003D698..0x8003D6D8`).
pub fn mednafen_clip_load_cycles(span: u32) -> u64 {
    MEDNAFEN_CLIP_READ_CYCLES + u64::from(span * 5).div_ceil(2) * SECTOR_CYCLES
}

/// Mednafen's cycles from a clip's `Pause` at `sector` to the drive's answer,
/// which the stop watch waits for before `FUN_8003EE00` clears the drive word
/// (`psx/cdc.cpp`, at double speed: a fixed part and one that grows along the
/// disc). `garmel`'s `534`-vsync line, frame-stepped, sends the `Pause` `539`
/// vsyncs past its op and clears the word `3` behind it.
pub fn mednafen_pause_cycles(sector: u32) -> u64 {
    1_124_584 + u64::from(sector) * 42_596 / (75 * 60)
}

/// Mednafen's cycles from a clip's `CdlSetloc` to the answer of the `Pause`
/// past its end sector, the head at `from`: how long the drive word
/// `0x8007BC20` stays up for a clip of `span` vsyncs in the file at `to`.
pub fn mednafen_clip_word_cycles(from: u32, to: u32, span: u32) -> u64 {
    mednafen_clip_open_cycles(from, to)
        + mednafen_clip_load_cycles(span)
        + mednafen_pause_cycles(to + (span * 5).div_ceil(2))
}

/// Vsyncs from issuing a seek from `from` to `to` to the command's completion.
pub fn seek_vsyncs(from: u32, to: u32) -> u32 {
    let cycles = physical_seek_cycles(from, to);
    let per_vsync_milli = CPU_HZ * 1000;
    // cycles * vsync_hz / cpu_hz, rounded up.
    let v = (cycles * VSYNC_MILLIHZ).div_ceil(per_vsync_milli);
    v as u32 + LOGICAL_SEEK_VSYNCS
}

/// Vsyncs from the pass that sends the seek-ahead selector's seek to the first
/// whose poll in state `0x0A` (`FUN_8003F2B8(1)`) finds it answered: the
/// physical seek and the one sector the head settles over behind it. The
/// selector and the poll stand at the same place in their passes, `0.3` of a
/// vsync in. Eight turns of three Mednafen step recordings
/// (`overworld_battle_bg_angle_a`, `minigame_muscle_dome`,
/// `party_battle_gobu_gobu`) take `21.07` vsyncs over the `14_700` sectors
/// from the side-band file to `XA1.XA`, `20.67` of them travel.
pub fn selector_seek_vsyncs(from: u32, to: u32) -> u32 {
    let cycles = physical_seek_cycles(from, to) + SECTOR_CYCLES;
    cycles.div_ceil(CONSOLE_VSYNC_CYCLES) as u32
}

/// CPU cycles from a `CdlSeekL` to its answer on PCSX-Redux where the head
/// stands on another sector, whatever the distance: `1_811_513` and
/// `1_811_524` on two summons' recordings (`cast-sequence.py --cd-trace`),
/// the `CdlSetmode` that waits on it read as the end.
pub const PCSX_SEEK_ANSWER_CYCLES: u64 = 1_811_520;

/// The same where the head stands on the sector already: `6_175`.
pub const PCSX_PARKED_SEEK_CYCLES: u64 = 6_175;

/// CPU cycles from a `CdlSeekL` to the library sending the next command, which
/// `CdControl` holds until the drive has answered: `1_817_573` and
/// `1_817_662` on Horn's and Mule's recordings.
pub const PCSX_SEEK_HOLD_CYCLES: u64 = 1_817_600;

/// CPU cycles into its pass that a summon module's arm reaches the drive: its
/// `FUN_8003F2B8(1)` poll, or the `CdlSetloc` of its seek (`7.3` to `8.3`
/// hblanks on seven recordings, `13.5` on an eighth).
pub const PCSX_MODULE_COMMAND_CYCLES: u64 = 17_000;

/// CPU cycles from that `CdlSetloc` to the arm's `CdlSeekL`.
pub const PCSX_MODULE_SEEK_ISSUE_CYCLES: u64 = 11_800;

/// CPU cycles into its pass that the battle seek-ahead selector sends its
/// `CdlSeekL` (`FUN_8004DA00`, behind the modules): `24.6` to `28.3` hblanks
/// on eight recordings.
pub const PCSX_SELECTOR_SEEK_CYCLES: u64 = 56_000;

/// The last `CdlSeekL` of a cast on PCSX-Redux, timed in CPU cycles.
///
/// REF: FUN_8003EAE4, FUN_8003F2B8, FUN_8004DA00
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcsxSeek {
    /// The sector it stands the head on.
    pub lba: u32,
    /// When it went out, in cycles of the world's vsync clock.
    pub sent: u64,
    /// Whether the head stood there already.
    pub parked: bool,
}

impl PcsxSeek {
    /// A seek sent at `at` behind `last`.
    pub fn sent(last: Option<Self>, lba: u32, at: u64) -> Self {
        Self {
            lba,
            sent: at,
            parked: last.is_some_and(|s| s.lba == lba),
        }
    }

    /// `CdSync(1)` at `now`: the seek still runs.
    pub fn busy(&self, now: u64) -> bool {
        let takes = if self.parked {
            PCSX_PARKED_SEEK_CYCLES
        } else {
            PCSX_SEEK_ANSWER_CYCLES
        };
        now < self.sent + takes
    }

    /// Cycles a command issued at `now` waits for this seek.
    pub fn holds(&self, now: u64) -> u64 {
        let takes = if self.parked {
            PCSX_PARKED_SEEK_CYCLES
        } else {
            PCSX_SEEK_HOLD_CYCLES
        };
        (self.sent + takes).saturating_sub(now)
    }
}

/// The drive as a cast sees it: where the head is bound and how many vsyncs
/// the commands already issued still take. A seek issued while one runs
/// starts when it ends (the module's `CdlSetloc` waits on the drive).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CdDrive {
    /// The LBA the last seek issued targets.
    pub lba: u32,
    /// Vsyncs until every issued command has completed.
    pub busy: u32,
    /// A capture harness seat: every seek takes this many vsyncs in place of
    /// [`seek_vsyncs`]'s law. A film recorded on a drive that answers a seek
    /// in a few vsyncs (PCSX-Redux) reads its own; no play path sets it.
    pub seek_seat: Option<u32>,
}

impl CdDrive {
    /// A drive standing at `lba` with nothing in flight.
    pub fn at(lba: u32) -> Self {
        Self {
            lba,
            busy: 0,
            seek_seat: None,
        }
    }

    /// Issue a seek to `to`, after whatever is in flight.
    pub fn seek(&mut self, to: u32) {
        self.busy += self.seek_seat.unwrap_or_else(|| seek_vsyncs(self.lba, to));
        self.lba = to;
    }

    /// Issue the module's own seek from the arm's blocking `CdlSetloc`. The
    /// library's wait on the drive ends with the physical seek, ahead of the
    /// logical seek's tail, so a `CdlSeekL` issued out of [`Self::ready`] drops
    /// what is left of that tail and starts at once. Orb's arm 1 leaves `35`
    /// vsyncs after the selector's `XA27` seek issues, Theeder's `24`, Swordie's
    /// `23` (`scripts/mednafen/drive-timeline.py`), each the seek without its
    /// logical `2`; the poll arm's own `CdSync(1)` does wait for the tail.
    pub fn seek_when_ready(&mut self, to: u32) {
        if self.ready() {
            self.busy = 0;
        }
        self.seek(to);
    }

    /// `CdControl` accepts a new command: nothing is left in flight but the
    /// logical seek's tail.
    pub fn ready(&self) -> bool {
        self.busy <= LOGICAL_SEEK_VSYNCS
    }

    /// One vsync passes.
    pub fn tick(&mut self) {
        self.busy = self.busy.saturating_sub(1);
    }

    /// `CdSync(1)` would report the last command complete.
    pub fn idle(&self) -> bool {
        self.busy == 0
    }

    /// What `CdSync(1)` reads off this drive: [`CD_SYNC_COMPLETE`] once every
    /// issued command has finished, [`CD_SYNC_NO_INTR`] before.
    pub fn sync_status(&self) -> u32 {
        if self.idle() {
            CD_SYNC_COMPLETE
        } else {
            CD_SYNC_NO_INTR
        }
    }

    /// A cast arm's poll of the drive, `FUN_8003F2B8(1)`: `true` is the busy
    /// return the arm leaves on (`bne v0,zero`).
    pub fn poll_busy(&self) -> bool {
        cd_sync_wait(1, false, || self.sync_status(), || {}, |_| {}) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Horn's module seeks on the pass behind the selector's and Mule's two
    /// vsyncs behind it: their recordings hold the `CdlSetloc` for `592.2` and
    /// `339.1` hblanks, and the poll after them finds the drive done.
    #[test]
    fn a_seek_holds_the_command_behind_it() {
        let hb = |cycles: u64| cycles as f64 / 2146.3;
        let selector = PcsxSeek::sent(None, 1, PCSX_SELECTOR_SEEK_CYCLES);
        for (vsyncs, recorded) in [(1u64, 592.2), (2, 339.1)] {
            let at = vsyncs * PCSX_VSYNC_CYCLES + PCSX_MODULE_COMMAND_CYCLES;
            let held = selector.holds(at);
            assert!((hb(held) - recorded).abs() < 11.0, "{}", hb(held));
            let own = PcsxSeek::sent(Some(selector), 2, at + held);
            assert!(own.busy(at + held + 3 * PCSX_VSYNC_CYCLES));
            assert!(!own.busy(at + held + 4 * PCSX_VSYNC_CYCLES));
        }
        // Five vsyncs on, nothing is left to wait for; a seek to the sector
        // the head stands on answers at once.
        assert_eq!(selector.holds(5 * PCSX_VSYNC_CYCLES), 0);
        let same = PcsxSeek::sent(Some(selector), 1, 5 * PCSX_VSYNC_CYCLES);
        assert!(same.parked && !same.busy(6 * PCSX_VSYNC_CYCLES));
    }

    /// Frame-stepped Mednafen reads, command to the pause's end:
    /// `rim_elm_gimard_seru_capture_after`'s results and return (the first
    /// nine), `noa_levelup_fight_pre`'s and `theeder_summon_mid_cast`'s.
    #[test]
    fn a_seeking_read_takes_what_mednafens_drive_takes() {
        for (from, to, sectors, vsyncs) in [
            (40_968, 38_200, 50, 42.0),
            (1_075, 47_314, 74, 59.7),
            (47_386, 973, 113, 74.5),
            (1_084, 933, 40, 21.2),
            (971, 1_086, 181, 77.4),
            (1_265, 37_359, 110, 72.1),
            (37_467, 47_543, 5, 25.5),
            (47_546, 48_704, 105, 48.1),
            (48_807, 57_398, 105, 65.3),
            (59_449, 44_713, 33, 37.5),
            (62_369, 44_713, 33, 38.1),
            (37_258, 37_260, 16, 12.3),
            (41_378, 41_380, 33, 19.0),
            (41_411, 41_413, 33, 19.1),
        ] {
            let law = f64::from(seeking_read_vsyncs_milli(from, to, sectors)) / 1000.0;
            assert!(
                (law - vsyncs).abs() < 0.35,
                "{from} -> {to} x{sectors}: {law} against {vsyncs}"
            );
        }
        assert_eq!(seeking_read_cycles(0, 0, 0), 0);
        assert_eq!(pcsx_read_vsyncs_milli(33), 25_236);
    }

    /// One vsync of CPU cycles, `CPU_HZ / 59.8261`.
    const VSYNC_CYCLES: f64 = 33_868_800.0 / 59.8261;

    #[test]
    fn the_seeks_the_summon_states_measure() {
        // (from, to, cycles left at the seek's first logged frame), from the
        // library's mednafen summon states: the seek was issued inside that
        // frame, so the model's length lies within a vsync above it.
        for (from, to, first_frame) in [
            (130_777, 76_833, 15_600_590.0),
            (42_038, 67_185, 12_437_513.0),
            (41_444, 67_185, 12_502_914.0),
            (41_741, 67_185, 12_458_544.0),
            (67_185, 76_833, 11_140_330.0),
            (67_185, 63_697, 10_115_092.0),
        ] {
            let physical = f64::from(seek_vsyncs(from, to) - LOGICAL_SEEK_VSYNCS);
            let lo = (first_frame / VSYNC_CYCLES).floor();
            assert!(
                physical >= lo && physical <= lo + 2.0,
                "{from} -> {to}: {physical} vsyncs against {first_frame} cycles"
            );
        }
    }

    /// The steal's two shouts on Mednafen, `75` vsyncs of `XA2` from the bank
    /// the selector parks on: the seek completes about `200` hblanks past the
    /// cue and the `Pause` goes out `79.5` vsyncs after that.
    #[test]
    fn a_shout_loads_a_mednafen_frame_from_its_seeks_end() {
        let open = mednafen_clip_open_cycles(XA_FILE_LBA[0], XA_FILE_LBA[1]) as f64 / 2152.6;
        assert!((open - 200.5).abs() < 3.0, "{open}");
        let load = mednafen_clip_load_cycles(75) as f64 / VSYNC_CYCLES;
        assert!((load - 79.5).abs() < 0.2, "{load}");
    }

    /// Seven field one-shots recorded from the starter's call, no seek ahead
    /// of them: milliseconds to the file's first sector.
    #[test]
    fn a_field_one_shot_seeks_from_the_scene_to_its_file() {
        for (file, ms) in [
            (1u32, 462.0),
            (4, 469.9),
            (8, 485.9),
            (12, 507.8),
            (17, 572.9),
            (21, 612.6),
            (26, 675.5),
        ] {
            let cycles = field_clip_start_cycles(file - 1).unwrap() as f64;
            let got = cycles * 1000.0 / CPU_HZ as f64;
            assert!((got - ms).abs() < 1.0, "XA{file}: {got} against {ms}");
        }
    }

    /// The same shouts sound where their channels' first sectors reach the
    /// CD input: channel `9` `7.24` vsyncs and channel `14` `9.19` past the
    /// opening of the pass whose `CdlSetloc` sits `83` hblanks in (the commit
    /// and its `"ME"` decode), each within a tenth of a vsync on the frame's
    /// clock, the constant standing `53` samples ahead of it for the cues'.
    /// The attacker's grunt over a blocked strike, `XA30.XA` from the parked
    /// `XA1.XA`: two step recordings hold the drive word from vsync `1157.3`
    /// to `1236.2` and from `1705.3` to `1784.2`.
    #[test]
    fn a_grunt_holds_the_drive_word_past_its_pause() {
        let cycles = mednafen_clip_word_cycles(XA_FILE_LBA[0], XA_FILE_LBA[29], 0x26);
        let vsyncs = cycles as f64 / CONSOLE_VSYNC_CYCLES as f64;
        assert!((vsyncs - 78.9).abs() < 0.5, "{vsyncs}");
    }

    #[test]
    fn a_shout_sounds_where_mednafen_reads_its_channel() {
        let spu = |cycles: f64| cycles * 44_100.0 / CPU_HZ as f64;
        let open = 83.0 * 2152.6 + mednafen_clip_open_cycles(XA_FILE_LBA[0], XA_FILE_LBA[1]) as f64;
        let start = spu(open + MEDNAFEN_CLIP_FIRST_SECTOR_CYCLES as f64);
        for (channel, vsyncs) in [(9.0, 7.24), (14.0, 9.19)] {
            let at = (start + channel * 294.0) / 737.1365;
            assert!((at - vsyncs).abs() < 0.1, "channel {channel}: {at}");
        }
    }

    /// The capture band's seek from the module's head to the two voice files
    /// the frame-stepped states seek: each state's cycles left lie under the
    /// law's whole seek.
    #[test]
    fn the_capture_band_seeks_the_states_stand_in() {
        for (clip, left) in [(22, 9_644_438.0), (21, 15_582_168.0)] {
            let physical = f64::from(capture_seek_vsyncs(clip).unwrap() - LOGICAL_SEEK_VSYNCS);
            assert!(
                physical >= (left / VSYNC_CYCLES).ceil(),
                "clip {clip}: {physical}"
            );
            assert!(physical <= 40.0, "clip {clip}: {physical}");
        }
        assert_eq!(capture_seek_vsyncs(99), None);
        // Glare's head cue plays `XA23` channel `7`, the file its seek parks on.
        assert_eq!(voice_cue_clip(0x1B7), Some(22));
        assert_eq!(voice_cue_clip(0x108), Some(0x1A));
        assert_eq!(voice_cue_clip(0xFF), None);
    }

    /// A module's poll arm holds for exactly the vsyncs its seek takes, and
    /// the blocking wait spends one `VSync` per busy read.
    #[test]
    fn the_poll_is_busy_until_the_seek_completes() {
        let mut d = CdDrive::at(SIDE_BAND_LBA);
        assert!(!d.poll_busy());
        d.seek(clip_lba(0xC).unwrap());
        let n = d.busy;
        assert!(n > LOGICAL_SEEK_VSYNCS);
        let mut held = 0;
        while d.poll_busy() {
            d.tick();
            held += 1;
        }
        assert_eq!(held, n);

        let mut d = CdDrive::at(SIDE_BAND_LBA);
        d.seek(clip_lba(7).unwrap());
        let n = d.busy;
        let d = std::cell::RefCell::new(d);
        let mut vsyncs = 0;
        let r = cd_sync_wait(
            0,
            false,
            || d.borrow().sync_status(),
            || {
                d.borrow_mut().tick();
                vsyncs += 1;
            },
            |_| {},
        );
        assert_eq!((r, vsyncs), (CD_SYNC_COMPLETE, n));
    }

    #[test]
    fn a_seated_seek_time_replaces_the_law() {
        let mut d = CdDrive {
            seek_seat: Some(2),
            ..CdDrive::at(SIDE_BAND_LBA)
        };
        d.seek(clip_lba(0x1A).unwrap());
        assert_eq!(d.busy, 2);
        assert!(d.ready());
        d.seek_when_ready(clip_lba(0xC).unwrap());
        assert_eq!(d.busy, 2);
    }

    #[test]
    fn a_seek_issued_while_one_runs_waits_for_it() {
        let mut d = CdDrive::at(SIDE_BAND_LBA);
        d.seek(clip_lba(0x1A).unwrap());
        let first = d.busy;
        d.seek(clip_lba(0xC).unwrap());
        assert_eq!(
            d.busy,
            first + seek_vsyncs(XA_FILE_LBA[26], XA_FILE_LBA[12])
        );
        for _ in 0..d.busy {
            assert!(!d.idle());
            d.tick();
        }
        assert!(d.idle());
    }

    #[test]
    fn the_arms_setloc_takes_the_drive_at_the_physical_seeks_end() {
        let mut d = CdDrive::at(SIDE_BAND_LBA);
        d.seek(clip_lba(0x1A).unwrap());
        for _ in 0..d.busy - LOGICAL_SEEK_VSYNCS {
            assert!(!d.ready());
            d.tick();
        }
        assert!(d.ready() && !d.idle());
        d.seek_when_ready(clip_lba(0xC).unwrap());
        // The new seek carries none of the old logical tail.
        assert_eq!(d.busy, seek_vsyncs(XA_FILE_LBA[26], XA_FILE_LBA[12]));
    }

    #[test]
    fn the_seek_table_index_is_the_file_number_less_one() {
        assert_eq!(clip_lba(0x1A), Some(130_777));
        assert_eq!(clip_lba(0xC), Some(76_833));
        assert_eq!(clip_lba(7), Some(67_185));
        assert_eq!(clip_lba(34), None);
    }
}

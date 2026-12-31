//! The field's battle pre-stage: the music poller streams the party's battle
//! files while the field runs, and the CD reads it leaves in flight are what a
//! mode switch and a departing door wait out.
//!
//! The swap poller `FUN_800243F0`, with no track change and no side-band load
//! in flight, runs a small machine (`_DAT_8007BA98`, `0x80024B38..0x80024C64`)
//! in field mode (`_DAT_8007B83C == 3`) once its settle counter
//! `_DAT_8007B858` has counted two frames: stage `0` reads the battle effect
//! file (`FUN_8003E360`, PROT 0979, `8` sectors), stage `1` waits for the
//! drive, and stage `2` calls the party battle-file loader `FUN_80052770`
//! every frame until it parks. The loader (state byte `DAT_8007B648`, `0x80`
//! parked) reads each member's `PLAYER<n>` file of the battle party table
//! `DAT_8007BD10`: the `0x8000`-byte head (`16` sectors), then the five
//! equipment sections its case 4 selects, one read a frame after the last
//! one's poll reads it done.
//!
//! Its arms are many: a field entry (`FUN_801D6704`, `0x801D67B4` /
//! `0x801D68E4` / `0x801D68EC`) zeroes the stage, the settle counter and the
//! loader; a track swap or side-band load parks the loader while it runs
//! and re-arms the whole machine as it lands (`0x800247E4`, `0x80024ACC`);
//! the staged mode switch `FUN_801D65D8` parks it at stage `0` and restarts
//! the loader from its first file when it switches back to `0`, as the field
//! VM's settled `4C 54` does (`0x801E1B24`). A voice line's start parks the
//! loader (`0x8003D57C`) and its stop re-arms the machine
//! (`0x8003EE4C..0x8003EE58`).
//!
//! A read runs [`PRESTAGE_READ_FIRST_CYCLES`] plus a double-speed sector
//! time for each sector after the first, from the queue's issue
//! (`FUN_8003F128` storing `gp+0x988 = 1`, `0x8003F158`) to the driver's
//! idle state `6` (`gp+0x980`, stored from the response dispatcher at
//! `0x8003DC7C`), and the next poll (`FUN_8003DE7C(1)` from the loader)
//! finds it done: on the `nivora_cutscene_delilas_intro` film the effect
//! file reads from vsync `840` to `856`, `PLAYER1`'s head from `860` to
//! `880` and its sections `3`, `3` and `7` sectors from `888`, `904` and
//! `920`, each polled done on the frame its time runs out (disc probe of
//! `FUN_8003DE7C`, `FUN_8003E800` and the state words under the film's pad).
//!
//! PORT: FUN_800243F0 (`0x80024B38..0x80024C64`), FUN_80052770

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// Sectors of the loader's head read: `FUN_800559EC(fd, buf, 0x8000)`.
pub const PLAYER_HEAD_SECTORS: u16 = 0x8000 >> 11;

/// The loader's parked state byte.
pub const LOADER_PARKED: u8 = 0x80;

/// What the pre-stage reads, in sectors: the battle effect file and, per
/// roster id (`0` Vahn .. `3` Terra, file `PLAYER<id + 1>`), the five
/// equipment sections the member's equipment selects. The host builds it at
/// a scene entry from the disc.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BattlePrestagePlan {
    pub efect_sectors: u16,
    pub sections: [Option<[u16; 5]>; 4],
    /// Where the music's and the side-band banks' PROT entries lie, as sectors
    /// of the disc, from [`SOUND_ENTRIES`]`.start` on. Read only on a drive
    /// that takes time to seek; empty on a host without a disc, where the
    /// middle of each block stands in.
    pub sound_lbas: Vec<u32>,
}

/// The PROT entries (extraction index) of the `music_01` and `vab_01` blocks,
/// which the field's sound poller streams from.
pub const SOUND_ENTRIES: std::ops::Range<u32> = 988..1191;

/// The pre-stage machine's words and the drive's read in flight.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BattlePrestage {
    /// `_DAT_8007BA98`: `0` read the effect file, `1` wait, `2` the loader.
    pub stage: u8,
    /// `DAT_8007B648`, the loader's state byte.
    pub loader: u8,
    /// `_DAT_8007B858`, the frames counted since a field entry (to `2`).
    pub settle: u8,
    /// `gp+0xA7C`: the battle party table index the loader is on.
    pub member: u8,
    /// `gp+0xA68`: the sections read of the member's five.
    pub section: u8,
    /// Vsyncs the pre-stage's read in flight still runs.
    pub read_left: u16,
    /// Sectors of the pre-stage's last read, `0` with none since the entry.
    pub read_sectors: u16,
    /// Vsyncs since the frame that issued it.
    pub read_age: i32,
    /// Where the field's last read left the drive's head (`0`: the party's
    /// battle files, where the machine ends). Read only on a drive that
    /// takes time to seek ([`World::field_read_vsyncs`]).
    pub head_lba: u32,
    pub plan: BattlePrestagePlan,
}

/// Where the field's reads lie, as sectors of the disc: the battle effect
/// file, the party's battle files and the middle of the music block, whose
/// tracks span `48 047` to `53 167` (under a vsync of travel either way).
pub const EFFECT_FILE_LBA: u32 = 48_016;
pub const PARTY_FILES_LBA: u32 = 28_352;
pub const MUSIC_BLOCK_LBA: u32 = 51_000;
/// The middle of the side-band banks, `53 169` to `57 601`.
pub const SIDE_BAND_BLOCK_LBA: u32 = 55_400;

impl BattlePrestage {
    /// A fresh machine with nothing armed: the loader parked.
    pub fn parked() -> Self {
        Self {
            loader: LOADER_PARKED,
            stage: 2,
            settle: 2,
            ..Self::default()
        }
    }
}

/// CPU cycles a pre-stage read runs before its second sector's time, the
/// drive's wait and the closing pause together, from the queue's
/// issue (`gp+0x988 = 1` at `0x8003F158`) to the driver's idle state `6`
/// (`gp+0x980` at `0x8003DC7C`). A breakpoint film of `uru`'s pre-stage
/// under `uru_field_run` (`autorun_field_walk_film.lua`, `LEGAIA_STORES` on
/// both words with the CPU cycle) reads thirteen reads of `4`, `6`, `8` and
/// `16` sectors at `7_029_100 + (n - 1) * 225_800` cycles within `600`:
/// `7_706_5xx` for the four-sector sections, `13.65` vsyncs, which the loader
/// polls done `14` vsyncs after the issue. The scene-load law
/// ([`legaia_engine_field::scene_transition_actor::chunk_stream_vsyncs`])
/// starts at the read command instead, `9_000` cycles behind the queue's
/// issue, and is otherwise the same drive.
pub const PRESTAGE_READ_FIRST_CYCLES: u64 = 7_029_100;

/// Vsyncs a pre-stage read of `sectors` runs from the frame that issues it
/// to the vsync its poll finds it done ([`PRESTAGE_READ_FIRST_CYCLES`]).
pub fn prestage_read_vsyncs(sectors: u16) -> u16 {
    use legaia_engine_field::scene_transition_actor::{READ_SECTOR_CYCLES, VSYNC_CYCLES};
    if sectors == 0 {
        return 0;
    }
    let cycles = PRESTAGE_READ_FIRST_CYCLES + u64::from(sectors - 1) * READ_SECTOR_CYCLES;
    cycles.div_ceil(VSYNC_CYCLES).min(u64::from(u16::MAX)) as u16
}

impl World {
    /// Vsyncs a field read of `sectors` at `to` runs, the head moved behind
    /// it: `pcsx` on PCSX-Redux, whose drive answers alike whatever the
    /// distance, and [`legaia_engine_battle_vm::battle_cd_drive::seeking_read_cycles`]
    /// on a console's or Mednafen's (`WorldToggles::field_cd_timing`). The
    /// port's skipped load pauses keep the shorter figure.
    ///
    /// Frame-stepped on Mednafen through the opening's `opurud`
    /// (`scripts/mednafen/drive-timeline.py`'s columns), the head goes from
    /// sector `25 967` to the battle effect file's `48 016` and on to the
    /// track at `52 131`, which takes `66` vsyncs from its read's issue to
    /// stage `4`.
    pub(crate) fn field_read_vsyncs(&mut self, to: u32, sectors: u16, pcsx: u16) -> u16 {
        use legaia_engine_battle_vm::battle_cd_drive::seeking_read_vsyncs_milli;
        if sectors == 0 {
            return pcsx;
        }
        let from = self.field_move_head(to + u32::from(sectors));
        if !self.field_drive_seeks() {
            return pcsx;
        }
        seeking_read_vsyncs_milli(from, to, u32::from(sectors)).div_ceil(1000) as u16
    }

    /// Where a sound entry lies on the disc, from the host's plan.
    pub(crate) fn sound_entry_lba(&self, prot_entry: u32) -> Option<u32> {
        let at = prot_entry.checked_sub(SOUND_ENTRIES.start)?;
        let lbas = &self.audio.battle_prestage.plan.sound_lbas;
        lbas.get(at as usize).copied()
    }

    /// Whether the field's drive takes the time its head travels: a console's
    /// or Mednafen's, where the port keeps its load pauses.
    pub(crate) fn field_drive_seeks(&self) -> bool {
        use legaia_engine_battle_loop::frame_clock::CdTiming;
        !self.toggles.skip_load_holds && self.toggles.field_cd_timing != CdTiming::PcsxRedux
    }

    /// Leave the drive's head at sector `to`; answers where it stood.
    pub(crate) fn field_move_head(&mut self, to: u32) -> u32 {
        match std::mem::replace(&mut self.audio.battle_prestage.head_lba, to) {
            0 => PARTY_FILES_LBA,
            from => from,
        }
    }

    /// Whether the pre-stage's reads hold the waits that poll the drive (the
    /// mode switch's stage `1`, a departure's state `1`): the model's toggle,
    /// and the retail-faithful load holds (a CD wait like the rest).
    pub fn battle_prestage_waits(&self) -> bool {
        self.toggles.field_battle_prestage && !self.toggles.skip_load_holds
    }

    /// The pre-stage's read is still in flight: `FUN_8003DE7C(1)` reads the
    /// drive busy.
    pub fn battle_prestage_reading(&self) -> bool {
        self.battle_prestage_waits() && self.audio.battle_prestage.read_left > 0
    }

    /// Vsyncs left of the pre-stage's read in flight, `0` with none (or with
    /// the model's waits off).
    pub fn battle_prestage_read_left(&self) -> u32 {
        if self.battle_prestage_waits() {
            u32::from(self.audio.battle_prestage.read_left)
        } else {
            0
        }
    }

    /// Replace the read plan and nothing else: the machine's words and the
    /// read in flight stand.
    pub fn set_battle_prestage_plan(&mut self, plan: BattlePrestagePlan) {
        self.audio.battle_prestage.plan = plan;
    }

    /// A field entry: `FUN_801D6704` zeroes the stage, the settle counter
    /// and the loader, and the host hands over the scene's read plan.
    pub fn arm_battle_prestage_for_field_entry(&mut self, plan: BattlePrestagePlan) {
        let p = &mut self.audio.battle_prestage;
        p.plan = plan;
        p.stage = 0;
        p.settle = 0;
        p.loader = 0;
        p.member = 0;
        p.section = 0;
        p.read_left = 0;
        p.read_sectors = 0;
        // The init's last read is the scene's own block.
        p.head_lba = legaia_engine_battle_vm::battle_cd_drive::FIELD_HEAD_LBA;
    }

    /// The field init's poll loop made its one pass with nothing to read (the
    /// track kept, the side-band slot parked): the pass ran on into this
    /// machine's block and counted a frame of its settle, so the first read
    /// starts a frame earlier. `opurud`'s battle effect file is on the drive
    /// as its record's first slice asks for a track, and the track's walk
    /// waits it out (`_DAT_8007B858` reads `1` on the init's last vsync,
    /// where a door that read a bank enters the field at `0`).
    ///
    /// REF: FUN_801D6704 (0x801D72D4..0x801D7320), FUN_800243F0 (0x80024B64..0x80024B88)
    pub fn note_idle_init_poll(&mut self) {
        self.audio.battle_prestage.settle = 1;
    }

    /// Park the loader (`DAT_8007B648 = 0x80`): a track swap's or side-band
    /// load's first stage, the mode switch's stage `0`, a departure's state
    /// `0`.
    pub fn park_battle_prestage(&mut self) {
        self.audio.battle_prestage.loader = LOADER_PARKED;
    }

    /// The loader's state byte reads parked (`DAT_8007B648 == 0x80`).
    pub fn battle_prestage_parked(&self) -> bool {
        self.audio.battle_prestage.loader == LOADER_PARKED
    }

    /// Restart the loader from its first file (`DAT_8007B648 = 0`): the mode
    /// switch's return to `0` and the field VM's settled `4C 54`.
    pub fn restart_battle_prestage_loader(&mut self) {
        self.audio.battle_prestage.loader = 0;
    }

    /// Re-arm the whole machine (`_DAT_8007BA98 = 0`, `DAT_8007B648 = 0`)
    /// as a track swap or a side-band load lands or a voice line stops. With
    /// the staged mode switch settled on a target (`_DAT_8007BA3C`, op
    /// `4C 53`) all three park the loader instead: `town0b`'s attack scene
    /// swaps its track under the switch and reads no battle file.
    ///
    /// REF: FUN_800243F0 (`0x800247D0..0x800247FC`, `0x80024AB8..0x80024ADC`), FUN_8003EE00
    pub fn rearm_battle_prestage(&mut self) {
        if self.dialog.mode_switch.target != 0 {
            self.park_battle_prestage();
            return;
        }
        let p = &mut self.audio.battle_prestage;
        p.stage = 0;
        p.loader = 0;
    }

    /// One call of the staged mode switch `FUN_801D65D8(target)` with the
    /// pre-stage beside it: stage `0` parks the loader (`0x801D663C`),
    /// stage `1` polls the drive (`FUN_8003DE7C(1)` at `0x801D6650`) and
    /// holds while the pre-stage's read is in flight, and stage `2` on a
    /// return to `0` restarts the loader (`0x801D66B0`). `true` while the
    /// switch is in flight.
    ///
    /// PORT: FUN_801D65D8
    pub fn step_mode_switch(&mut self, target: u32) -> bool {
        let ms = self.dialog.mode_switch;
        if ms.target != target {
            match ms.stage {
                0 if self.toggles.field_battle_prestage => self.park_battle_prestage(),
                1 if self.battle_prestage_reading() => return true,
                2 if target == 0 && self.toggles.field_battle_prestage => {
                    self.restart_battle_prestage_loader();
                }
                _ => {}
            }
        }
        self.dialog.mode_switch.step(target)
    }

    /// A harness seat: the machine's words and the read in flight on a
    /// retail state (`_DAT_8007BA98`, `DAT_8007B648`, `_DAT_8007B858`,
    /// `gp+0xA7C`, `gp+0xA68`, and the vsyncs the read has left).
    pub fn seat_battle_prestage(
        &mut self,
        stage: u8,
        loader: u8,
        settle: u8,
        member: u8,
        section: u8,
        read_left: u16,
    ) {
        let p = &mut self.audio.battle_prestage;
        p.stage = stage;
        p.loader = loader;
        p.settle = settle;
        p.member = member;
        p.section = section;
        p.read_left = read_left;
        p.read_sectors = 0;
    }

    /// A harness seat beside [`Self::seat_battle_prestage`]: the sectors the
    /// read in flight asked for, whose data the drive is part way through.
    pub fn seat_battle_prestage_sectors(&mut self, sectors: u16) {
        let p = &mut self.audio.battle_prestage;
        if p.read_left > 0 {
            p.read_sectors = sectors;
            p.read_age = i32::from(prestage_read_vsyncs(sectors)) - i32::from(p.read_left);
        }
    }

    /// The pre-stage's last read as the frame in flight met it, for the
    /// frame-cost model: its sectors and its age in vsyncs as the frame
    /// opened. `reprice` asks a vsync on. `None` with no read, once it is
    /// over, or on a drive that seeks, whose interrupts are not measured.
    pub(crate) fn field_prestage_read(&self, reprice: bool) -> Option<(u16, i32)> {
        let p = &self.audio.battle_prestage;
        let age = p.read_age - i32::from(reprice);
        (self.battle_prestage_waits()
            && !self.field_drive_seeks()
            && p.read_sectors > 0
            && age <= i32::from(prestage_read_vsyncs(p.read_sectors)))
        .then_some((p.read_sectors, age))
    }

    /// The battle party table `DAT_8007BD10` as roster ids: the present
    /// members (at most three), then Terra when system flag `0x13` is up.
    fn battle_prestage_party(&self) -> Vec<u8> {
        let mut ids: Vec<u8> = self.party.active_party.iter().copied().take(3).collect();
        if self.system_flag_test(crate::world::field_loop::AI_COMPANION_SYSTEM_FLAG)
            && !ids.contains(&crate::world::field_loop::AI_COMPANION_ROSTER_SLOT)
        {
            ids.push(crate::world::field_loop::AI_COMPANION_ROSTER_SLOT);
        }
        ids
    }

    /// The loader's next head read from table index `from` on: the member's
    /// index and its roster id, or `None` past the last.
    fn battle_prestage_next_member(&self, from: u8) -> Option<u8> {
        // Both loops walk the table's first three bytes (`sltiu .. 3`).
        let party = self.battle_prestage_party();
        (usize::from(from) < party.len().min(3)).then_some(from)
    }

    fn battle_prestage_issue(&mut self, to: u32, sectors: u16) {
        let pcsx = prestage_read_vsyncs(sectors);
        self.audio.battle_prestage.read_left = self.field_read_vsyncs(to, sectors, pcsx);
        self.audio.battle_prestage.read_sectors = sectors;
        self.audio.battle_prestage.read_age = 0;
    }

    fn battle_prestage_section_sectors(&self, member: u8, section: u8) -> u16 {
        let party = self.battle_prestage_party();
        party
            .get(usize::from(member))
            .and_then(|&id| {
                self.audio
                    .battle_prestage
                    .plan
                    .sections
                    .get(usize::from(id))
            })
            .and_then(|s| *s)
            .map_or(0, |s| s[usize::from(section.min(4))])
    }

    /// One call of the loader `FUN_80052770`, its state byte `DAT_8007B648`.
    ///
    /// PORT: FUN_80052770 (the read schedule: cases `0..=10`)
    fn step_battle_prestage_loader(&mut self) {
        let busy = self.audio.battle_prestage.read_left > 0;
        let state = self.audio.battle_prestage.loader;
        match state {
            // Wait for the drive, close the file, go on.
            0 => {
                if !busy {
                    self.audio.battle_prestage.loader = 1;
                }
            }
            // Open the first member's file and read its head.
            1 | 10 => {
                let from = if state == 1 {
                    0
                } else {
                    self.audio.battle_prestage.member
                };
                self.audio.battle_prestage.loader = LOADER_PARKED;
                if state == 1 {
                    self.audio.battle_prestage.member = 0;
                }
                if let Some(m) = self.battle_prestage_next_member(from) {
                    self.audio.battle_prestage.member = m;
                    self.battle_prestage_issue(PARTY_FILES_LBA, PLAYER_HEAD_SECTORS);
                    self.audio.battle_prestage.loader = 2;
                }
            }
            // A read's poll.
            2 | 7 => {
                if !busy {
                    self.audio.battle_prestage.loader += 1;
                }
            }
            // The head's table walk and section select, a frame each.
            3..=5 => self.audio.battle_prestage.loader += 1,
            // The first section's read.
            6 => {
                let m = self.audio.battle_prestage.member;
                let n = self.battle_prestage_section_sectors(m, 0);
                self.battle_prestage_issue(PARTY_FILES_LBA, n);
                self.audio.battle_prestage.section = 1;
                self.audio.battle_prestage.loader = 7;
            }
            // The next section's read.
            8 => {
                let p = &self.audio.battle_prestage;
                let (m, k) = (p.member, p.section);
                let n = self.battle_prestage_section_sectors(m, k);
                self.battle_prestage_issue(PARTY_FILES_LBA, n);
                self.audio.battle_prestage.section = k + 1;
                self.audio.battle_prestage.loader = 9;
            }
            // Its poll: on to the next section, or past the member.
            9 if !busy => {
                let p = &mut self.audio.battle_prestage;
                if p.section >= 5 {
                    p.loader = 10;
                    p.member += 1;
                } else {
                    p.loader = 8;
                }
            }
            _ => {}
        }
    }

    /// The drive's side of the pre-stage: its read in flight spends
    /// `vsyncs`, held frame or not. Runs at the top of the world tick, ahead
    /// of the frame's poller pass ([`Self::tick_battle_prestage`]), so a poll
    /// on the vsync a read's time runs out finds it done.
    pub(crate) fn tick_battle_prestage_drive(&mut self, vsyncs: u16) {
        if !self.toggles.field_battle_prestage {
            return;
        }
        let p = &mut self.audio.battle_prestage;
        p.read_left = p.read_left.saturating_sub(vsyncs);
        p.read_age = p.read_age.saturating_add(i32::from(vsyncs));
    }

    /// The swap poller's pre-stage block on this tick's game frame. The
    /// poller `FUN_800243F0` is called once a game frame from the field's
    /// frame (`0x801DA548`), after the player tick and ahead of the field
    /// VM, so it runs on the vsync that opens the frame: a loader restart a
    /// script stores (`4C 33`'s `DAT_8007B648 = 0`) meets its first pass on
    /// the next frame, and the reads it issues start on a game frame.
    ///
    /// PORT: FUN_800243F0 (`0x80024B38..0x80024C64`)
    pub(crate) fn tick_battle_prestage(&mut self) {
        if !self.toggles.field_battle_prestage {
            return;
        }
        // The credits' one-shot latch returns from the poller at its entry
        // (`0x800243F4..0x8002440C`).
        if self.audio.credits_latch {
            return;
        }
        let game_frame = self.clock.game_tick_fired || !self.clock.game_tick_live;
        // A track swap or side-band load runs its own stage walk instead:
        // the swap's start zeroes the stage (`0x800245A0`, `0x800248D0`) and
        // its stage `0` parks the loader (`0x80024600`, `0x8002499C`); the
        // walk's landing re-arms both ([`Self::rearm_battle_prestage`]).
        if self.audio.bgm_swap.in_flight() || self.audio.side_band_load.in_flight() {
            let p = &mut self.audio.battle_prestage;
            p.stage = 0;
            p.loader = LOADER_PARKED;
            return;
        }
        // The call is one branch of three: the one that runs the BGM slot's
        // stage 6 (`0x80024790`, which re-arms this machine) returns from
        // the poller there, and the pre-stage's stage `0` waits for the next
        // frame's call. `nilboa`'s Delilas intro attaches its track on
        // vsync `838` and the battle effect file's read starts on `840`
        // (watch of `gp+0x988` and `_DAT_8007BA98`).
        if !game_frame
            || self.audio.bgm_swap_held_call
            || !matches!(self.mode, SceneMode::Field | SceneMode::WorldMap)
        {
            return;
        }
        let p = &mut self.audio.battle_prestage;
        if p.settle < 2 {
            p.settle += 1;
            return;
        }
        // A side-band bank over slot 6 (the latch `_DAT_8007BA88`) keeps the
        // loader parked (`0x80024B8C..0x80024BA8`): `vozz`'s Genesis tree
        // scene plays under one and reads no battle file.
        if self.audio.sfx_forced_bank.is_some_and(|b| b.slot == 6) {
            p.loader = LOADER_PARKED;
            return;
        }
        if p.loader == LOADER_PARKED {
            return;
        }
        match p.stage {
            0 => {
                let n = p.plan.efect_sectors;
                self.battle_prestage_issue(EFFECT_FILE_LBA, n);
                self.audio.battle_prestage.stage = 1;
            }
            1 => {
                if p.read_left == 0 {
                    p.stage = 2;
                }
            }
            _ => self.step_battle_prestage_loader(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        let mut w = World {
            mode: SceneMode::Field,
            ..Default::default()
        };
        w.party.active_party = vec![0];
        w.clock.game_tick_live = false;
        w.arm_battle_prestage_for_field_entry(BattlePrestagePlan {
            efect_sectors: 8,
            sections: [Some([3, 3, 7, 7, 7]), None, None, None],
            sound_lbas: Vec::new(),
        });
        w
    }

    /// The track behind the battle effect file reads in `66` vsyncs on a
    /// drive that seeks (Mednafen's `opurud`), in `55` on PCSX-Redux and
    /// where the port skips its load pauses.
    #[test]
    fn a_track_swap_waits_out_the_drives_seek() {
        use legaia_engine_battle_loop::frame_clock::CdTiming;
        let read = |timing, skip| {
            let mut w = world();
            w.toggles.field_cd_timing = timing;
            w.toggles.skip_load_holds = skip;
            w.audio.battle_prestage.head_lba = EFFECT_FILE_LBA + 8;
            w.bgm_swap_read_vsyncs(2064)
        };
        assert_eq!(read(CdTiming::Mednafen, false), 66);
        assert_eq!(read(CdTiming::Console, false), 66);
        assert_eq!(read(CdTiming::Console, true), World::BGM_SWAP_READ_VSYNCS);
        assert_eq!(
            read(CdTiming::PcsxRedux, false),
            World::BGM_SWAP_READ_VSYNCS
        );
    }

    /// The init's one idle poll counts a frame of the settle, so the effect
    /// file is read a frame earlier; the credits' latch reads nothing.
    #[test]
    fn an_idle_init_poll_starts_the_first_read_a_frame_early() {
        let first_read = |w: &mut World| {
            (1..=10).find(|_| {
                w.tick_battle_prestage();
                w.audio.battle_prestage.stage == 1
            })
        };
        assert_eq!(first_read(&mut world()), Some(3));
        let mut w = world();
        w.note_idle_init_poll();
        assert_eq!(first_read(&mut w), Some(2));
        let mut w = world();
        w.audio.credits_latch = true;
        assert_eq!(first_read(&mut w), None);
    }

    /// Two vsyncs a frame, the Nivora film's step: the effect file, the
    /// head and the five sections read back to back, a frame apart.
    #[test]
    fn the_loader_reads_head_and_sections_one_a_frame_after_the_last() {
        let mut w = world();
        let mut issued = Vec::new();
        let mut v = 0u32;
        let mut last_left = 0;
        for frame in 0..400 {
            w.tick_battle_prestage_drive(if frame == 0 { 0 } else { 2 });
            w.tick_battle_prestage();
            v += 2;
            let left = w.audio.battle_prestage.read_left;
            if left > last_left {
                issued.push((v, left));
            }
            last_left = left;
        }
        let gaps: Vec<u32> = issued.windows(2).map(|p| p[1].0 - p[0].0).collect();
        assert_eq!(issued.len(), 7, "effect, head and five sections");
        // effect 16 + a frame; head 19 + frames 3..5 + ...
        assert_eq!(gaps[0], 20, "the head a frame after the effect's poll");
        assert_eq!(gaps[1], 28, "the head's time, then three frames of walk");
        assert_eq!(w.audio.battle_prestage.loader, LOADER_PARKED);
    }

    /// A track swap landing under the settled mode switch parks the loader
    /// where it otherwise restarts it (`0x800247D0..0x800247FC`).
    #[test]
    fn a_landing_swap_parks_the_loader_under_the_mode_switch() {
        let mut w = world();
        w.seat_battle_prestage(2, 9, 2, 0, 3, 0);
        w.rearm_battle_prestage();
        let p = &w.audio.battle_prestage;
        assert_eq!((p.stage, p.loader), (0, 0));
        w.dialog.mode_switch.target = 1;
        w.rearm_battle_prestage();
        assert_eq!(w.audio.battle_prestage.loader, LOADER_PARKED);
    }

    /// A side-band bank over slot `6` keeps the loader parked and its reads
    /// off the drive (`0x80024B8C..0x80024BA8`).
    #[test]
    fn a_side_band_bank_over_slot_6_parks_the_loader() {
        let mut w = world();
        w.seat_battle_prestage(0, 0, 2, 0, 0, 0);
        w.audio.sfx_forced_bank = crate::world::side_band_bank_for_request(3000);
        w.tick_battle_prestage();
        assert_eq!(w.audio.battle_prestage.loader, LOADER_PARKED);
        assert_eq!(w.audio.battle_prestage.read_left, 0);
    }

    /// In the retail-faithful load holds the mode switch's stage `1` waits
    /// out the read in flight, and its stage `0` parks the loader.
    #[test]
    fn the_mode_switch_waits_out_the_read_in_flight() {
        let mut w = world();
        w.toggles.skip_load_holds = false;
        w.seat_battle_prestage(2, 9, 2, 0, 3, 6);
        assert!(w.step_mode_switch(1), "stage 0");
        assert_eq!(w.audio.battle_prestage.loader, LOADER_PARKED);
        let mut held = 0;
        while w.dialog.mode_switch.stage == 1 && held < 20 {
            assert!(w.step_mode_switch(1));
            w.tick_battle_prestage_drive(2);
            w.tick_battle_prestage();
            held += 1;
        }
        assert_eq!(held, 4, "busy for the read's six vsyncs, then on");
        while w.step_mode_switch(1) {}
        assert_eq!(w.dialog.mode_switch.target, 1);
        // Back to `0`: stage 2 restarts the loader from its first file.
        while w.step_mode_switch(0) {}
        assert_eq!(w.audio.battle_prestage.loader, 0);
    }
}

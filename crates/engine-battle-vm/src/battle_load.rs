//! How long the battle load keeps the screen black.
//!
//! The intro's completion frame stores game mode `0x14`; the fight's picture
//! comes up some hundred and sixty vsyncs later, and almost nothing runs in
//! between. Mode `0x14`'s init loads the first monster species and stores mode
//! `0x15`; the frame driver `FUN_80046A20` then runs the entry sweep's opening
//! passes (`2` to `5`, [`crate::battle_cam_script::entry_stage_load_pass`]),
//! and the last of them calls the stage loader `FUN_800513F0`, which seats the
//! party, reads the rest of the fight and returns `90` to `125` vsyncs on. No
//! pass of the pacer runs through either stretch, so no `rand()` draw, camera
//! step or cue does.
//!
//! The reads are the fight's own: one `0x14000`-byte block of the monster
//! archive (PROT 0867) a species, the sound index (PROT 0888) and the region's
//! stage stream. `autorun_battle_entry_timeline.lua` on PCSX-Redux, the two
//! stretches in vsyncs (retail / model):
//!
//! | Fight | Party | Species | Stage | Opening | Loader |
//! |---|---|---|---|---|---|
//! | `map03` (`karisto_sol_pre_encounter`) | 3 | 2 | 40 | `37` / `37` | `125` / `122` |
//! | `town0c`'s Queen Bee | 1 | 2 | 40 | `37` / `37` | `96` / `96` |
//! | `noaru` | 3 | 1 | 47 | `37` / `37` | `95` / `92` |
//! | `kor` | 3 | 2 | 39 | `37` / `37` | `123` / `122` |
//! | `tower` | 3 | 2 | 37 | `37` / `37` | `116` / `121` |
//! | `retona` | 3 | 2 | 28 | `37` / `37` | `118` / `117` |
//!
//! A Muscle Dome leg has no intro, and it spends the two stretches otherwise.
//! `FUN_80055B6C` asks the overlay loader for the battle overlay
//! (`FUN_8003EBE4(3)` at `0x80055DAC`), which returns at once where `gp+0x924`
//! already names it (`beq s1,v0` at `0x8003EC18`). An intro's phase 5 has read
//! it; the arena's own overlay stands there, so the leg's init reads PROT 0898
//! whole. The leg's one species then loads with the stage. From
//! `minigame_muscle_dome_retail_round_card` retail spends `48` vsyncs in mode
//! `0x14` and `94` in the loader's pass (model `49` and `95`), all of it on the
//! black the round card fades to.
//!
//! The retail-faithful mode holds both (`WorldToggles::skip_load_holds` off);
//! with the port's instant loads the fight opens at once.
//!
//! The drive is not done there. Behind the loader's pass the picture runs while
//! `FUN_800520F0` walks its step byte `DAT_8007BD71` through the fight's sound
//! banks and effect files, one read a step ([`BattleLoad::behind`],
//! [`LoaderWalk`]). Only at the walk's end (`0xFF`) does it call the side-band
//! applier (`jal 0x801F17F8` at `0x80052750`), so a turn picked before that
//! waits for its slots.
//!
//! REF: FUN_800513F0, FUN_80046A20, FUN_80055B6C, FUN_800520F0

use crate::battle_cd_drive as cd;

/// Where `PROT.DAT` opens on the disc.
const PROT_LBA: u32 = 242;
/// The monster archive, PROT 0867, and the sectors of one species' block.
const MONSTER_ARCHIVE_LBA: u32 = PROT_LBA + 29_022;
const MONSTER_BLOCK_SECTORS: u32 = 40;
/// The sound index, PROT 0888.
const SOUND_INDEX_LBA: u32 = PROT_LBA + 37_956;
const SOUND_INDEX_SECTORS: u32 = 2;
/// The monster voice archive, PROT 0891 (`monster.snd`).
const MONSTER_SND_LBA: u32 = PROT_LBA + 38_042;
/// The files every fight reads behind its monsters' banks, `(lba, sectors)`:
/// PROT 0869 in two reads of at most `0x19000` bytes, PROT 0870, PROT 0871 and
/// 0872 as one, PROT 0873.
const WALK_FILES: [(u32, u32); 5] = [
    (PROT_LBA + 36_814, 50),
    (PROT_LBA + 36_864, 46),
    (PROT_LBA + 36_910, 49),
    (PROT_LBA + 36_959, 39),
    (PROT_LBA + 36_998, 4),
];
/// Where the intro's phase 5 left the head: the battle overlay, PROT 0898.
const BATTLE_OVERLAY_END_LBA: u32 = BATTLE_OVERLAY_LBA + BATTLE_OVERLAY_SECTORS;
const BATTLE_OVERLAY_LBA: u32 = PROT_LBA + 47_146;
const BATTLE_OVERLAY_SECTORS: u32 = 81;
/// Where the arena's own overlay, PROT 0977, left it.
const ARENA_OVERLAY_END_LBA: u32 = PROT_LBA + 47_765 + 7;

/// Mode `0x14`'s init ahead of its read, in thousandths of a vsync: `8` on
/// every film.
const INIT_MILLI: u32 = 8_000;
/// The loader's party assembly ahead of its reads: `19` vsyncs for Vahn
/// alone, `43` to `48` for a party of three.
const PARTY_BASE_MILLI: u32 = 6_000;
const PARTY_MEMBER_MILLI: u32 = 13_200;
/// The unpacking of a species behind its block's read (`3` to `6`).
const SPECIES_MILLI: u32 = 4_300;
/// The stage's unpacking and the pass's way out (`1` or `2`).
const TAIL_MILLI: u32 = 1_500;
/// The same work on a console's clock, per mille of PCSX-Redux's: the field
/// init's decode reads `0.69` on Mednafen
/// (`legaia_engine_system::mode_entry_init`).
const CONSOLE_WORK_PER_MILLE: u32 = 690;

/// What one fight's load reads.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BattleLoad {
    /// Seated party members.
    pub party: u8,
    /// The formation's monster ids (`1`-based), one entry a species, in the
    /// order they load.
    pub species: Vec<u16>,
    /// The stage stream's place in `PROT.DAT` and its length, in sectors.
    pub stage: (u32, u32),
    /// The monsters' banks in the voice archive, `(first sector, sectors)`,
    /// in the order they load: the smallest id's, and the largest's behind it
    /// where the formation mixes ids.
    pub banks: Vec<(u32, u32)>,
    /// The drive takes time to seek (a console's, Mednafen's).
    pub seeking: bool,
    /// The battle overlay is not resident: a Muscle Dome leg, whose init reads
    /// it in place of a species.
    pub overlay: bool,
}

/// The loader's step walk behind its pass: one read a step, issued on one pass
/// and polled on every pass after it.
///
/// PORT: FUN_800520F0 (the odd steps' `FUN_8003DE7C(1)` poll and the step
/// store, `0x800526C8..0x80052744`)
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoaderWalk {
    /// The reads still to land, in thousandths of a vsync.
    reads: std::collections::VecDeque<u32>,
    /// The tick of the pass that issued the first of them.
    issued: Option<u64>,
    /// Passes run behind the last read.
    behind: u8,
}

/// The loader's passes behind its last poll: step `14`, which stores the
/// running byte `0xFF` (`0x80052684`), and the first through the `0xFF` arm
/// (`jal 0x801F17F8` at `0x80052750`), whose applier only asks for its slot.
const PASSES_BEHIND_READS: u8 = 2;

impl LoaderWalk {
    /// A walk over `reads`.
    pub fn new(reads: Vec<u32>) -> Self {
        Self {
            reads: reads.into(),
            issued: None,
            behind: 0,
        }
    }

    /// The loader's step on the pass that opens on `now`. `false` on the first
    /// pass whose transfer machine (`FUN_80056208`) finds the applier's
    /// request: the applier runs behind it, so the request is a pass old.
    pub fn step(&mut self, now: u64) -> bool {
        let Some(&read) = self.reads.front() else {
            self.behind = self.behind.saturating_add(1);
            return self.behind <= PASSES_BEHIND_READS;
        };
        match self.issued {
            None => self.issued = Some(now),
            Some(at) if now.saturating_sub(at) * 1000 >= u64::from(read) => {
                self.reads.pop_front();
                self.issued = None;
            }
            Some(_) => {}
        }
        true
    }
}

/// The two stretches of a battle's load no pass runs in, in vsyncs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BattleLoadHolds {
    /// From the store of mode `0x14` to the entry sweep's first pass.
    pub opening: u16,
    /// The stage loader's pass, past its own vsync.
    pub loader: u16,
}

impl BattleLoad {
    /// The load's two holds.
    pub fn holds(&self) -> BattleLoadHolds {
        let mut head = if self.overlay {
            ARENA_OVERLAY_END_LBA
        } else {
            BATTLE_OVERLAY_END_LBA
        };
        let mut read = |lba: u32, sectors: u32| {
            let milli = if self.seeking {
                cd::seeking_read_vsyncs_milli(head, lba, sectors)
            } else {
                cd::pcsx_read_vsyncs_milli(sectors)
            };
            head = lba + sectors;
            milli
        };
        let work = |milli: u32| {
            if self.seeking {
                milli * CONSOLE_WORK_PER_MILLE / 1000
            } else {
                milli
            }
        };
        let mut blocks = self.species.iter().map(|&id| {
            MONSTER_ARCHIVE_LBA + u32::from(id.saturating_sub(1)) * MONSTER_BLOCK_SECTORS
        });
        let opening = if self.overlay {
            // The field init's work holds its species' unpacking.
            work(INIT_MILLI - SPECIES_MILLI) + read(BATTLE_OVERLAY_LBA, BATTLE_OVERLAY_SECTORS)
        } else {
            let first = blocks.next().unwrap_or(MONSTER_ARCHIVE_LBA);
            work(INIT_MILLI) + read(first, MONSTER_BLOCK_SECTORS)
        };
        let mut loader = work(PARTY_BASE_MILLI + u32::from(self.party) * PARTY_MEMBER_MILLI);
        for lba in blocks {
            loader += read(lba, MONSTER_BLOCK_SECTORS) + work(SPECIES_MILLI);
        }
        loader += read(SOUND_INDEX_LBA, SOUND_INDEX_SECTORS);
        loader += read(PROT_LBA + self.stage.0, self.stage.1);
        loader += work(TAIL_MILLI);
        let vsyncs = |milli: u32| u16::try_from(milli.div_ceil(1000)).unwrap_or(u16::MAX);
        BattleLoadHolds {
            opening: vsyncs(opening),
            loader: vsyncs(loader).saturating_sub(1),
        }
    }

    /// The reads [`LoaderWalk`] steps through, in thousandths of a vsync: the
    /// monsters' banks, then [`WALK_FILES`].
    ///
    /// PORT: FUN_800520F0 (steps `0` to `13`)
    pub fn behind(&self) -> Vec<u32> {
        let mut head = PROT_LBA + self.stage.0 + self.stage.1;
        self.banks
            .iter()
            .map(|&(at, n)| (MONSTER_SND_LBA + at, n))
            .chain(WALK_FILES)
            .map(|(lba, sectors)| {
                let from = std::mem::replace(&mut head, lba + sectors);
                if self.seeking {
                    cd::seeking_read_vsyncs_milli(from, lba, sectors)
                } else {
                    cd::pcsx_read_vsyncs_milli(sectors)
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Six PCSX-Redux entries, `(party, species, stage sectors, loader)`.
    #[test]
    fn a_fights_load_is_its_reads() {
        for (party, species, stage, measured) in [
            (3, 2u16, 40, 125),
            (1, 2, 40, 96),
            (3, 1, 47, 95),
            (3, 2, 39, 123),
            (3, 2, 37, 116),
            (3, 2, 28, 118),
        ] {
            let h = BattleLoad {
                party,
                species: (1..=species).collect(),
                stage: (14_079, stage),
                ..Default::default()
            }
            .holds();
            assert_eq!(h.opening, 37);
            assert!(
                (h.loader + 1).abs_diff(measured) <= 6,
                "{party}/{species}/{stage}: {} against {measured}",
                h.loader + 1
            );
        }
    }

    /// A Muscle Dome leg on PCSX-Redux: `48` vsyncs in mode `0x14`, `94` in
    /// the loader's pass.
    #[test]
    fn a_dome_leg_reads_the_battle_overlay() {
        let h = BattleLoad {
            party: 1,
            species: vec![61],
            stage: (58_725, 39),
            overlay: true,
            ..Default::default()
        }
        .holds();
        assert!(h.opening.abs_diff(48) <= 1, "{}", h.opening);
        assert!((h.loader + 1).abs_diff(94) <= 1, "{}", h.loader + 1);
    }

    /// `karisto_sol_pre_encounter` on PCSX-Redux: the walk's first read opens
    /// on vsync `341`, its last lands on `537`, the applier asks for its slot
    /// on `545` and the read behind it is issued on `548`, a pass every `3`
    /// vsyncs up to the full opening counter (`433`), `2` up to `500` and `3`
    /// behind it.
    #[test]
    fn the_walk_ends_where_retails_does() {
        let mut walk = LoaderWalk::new(
            BattleLoad {
                banks: vec![(0, 16), (16, 17)],
                ..Default::default()
            }
            .behind(),
        );
        let mut now = 341;
        while walk.step(now) {
            now += if (433..500).contains(&now) { 2 } else { 3 };
        }
        assert!(now.abs_diff(548) <= 3, "{now}");
    }
}

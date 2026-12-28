//! The battle screen's **command / prompt / banner labels** - pinned disc
//! coordinates, read off the user's own image.
//!
//! The battle command UI is not one string pool. It is two, in two different
//! images, and which one a label lives in is a property of *who writes it into
//! the [screen-element record](crate::screen_elements)*:
//!
//! * The labels the placement table points at **on the disc** are static
//!   `SCUS_942.54` rodata - `Attack` / `Item` / `Begin` / `Run` / `Auto` /
//!   `Command` / `Reselect`. Their record's `+0x14` payload pointer already
//!   carries the VA before the battle overlay is even loaded.
//! * The labels the battle overlay **writes at runtime** live in overlay
//!   `0898`'s own pool at `0x801F4B98..0x801F4D2A` - `Spirit`, the per-Ra-Seru
//!   magic-command name, `Escape`, and the formation banner lines. The overlay
//!   stores the pointer into the record's `+0x14` as it raises the element.
//!
//! Nothing here is the text: every entry is a coordinate, and the strings are
//! read from the caller's image - the same rule the translation string pools
//! and the battle-tutorial script follow. Provenance for each address is the
//! `lui`+`addiu` pair that loads it, or the placement record that points at it.
//!
//! ## The magic command's label is the character's Ra-Seru
//!
//! The command ring's right arm is not labelled `Magic`. `0x801D8F30` reads the
//! acting slot's character id out of `DAT_8007BD10 + ctx[+0x13]` and indexes a
//! **10-byte-stride** table at [`RASERU_LABEL_TABLE_VA`], so the word on the
//! chip is `Meta` (Vahn), `Terra` (Noa) or `Ozma` (Gala) - and index `4` is the
//! single `-` a character with no Ra-Seru magic draws instead (the same
//! "unavailable keeps its plate" law the rest of the chips follow). The
//! `ctx[+0x25F + slot]` gate above it picks the dash directly.
//!
//! ## Where each label is consumed
//!
//! | Flow state | Cluster | Chips |
//! |---|---|---|
//! | `ctx[+0x06] == 0x1E` | round prompt | [`SCUS_BEGIN`] / [`SCUS_RUN`] |
//! | `ctx[+0x06] == 0x28` | command ring | [`SCUS_ITEM`] / [`SCUS_ATTACK`] / Ra-Seru / [`OVL_SPIRIT`] |
//! | `ctx[+0x06] == 0x78` | attack mode | [`SCUS_AUTO`] / [`SCUS_COMMAND`] |
//! | `ctx[+0x06] == 0x6E` | commit confirm | runtime `Begin`/`Escape` / [`SCUS_RESELECT`] |
//! | round start, formation slot 0 `== 0xB6` | timed-fight strip | [`OVL_TIMED_FIGHT_STRIP`] |
//!
//! See [`battle.md`](../../../docs/subsystems/battle.md) for the state machine
//! these sit on.

use crate::screen_elements::ExeMap;
use legaia_overlay_images::string_refs::{self, StrRef};

// --------------------------------------------------------------- SCUS labels

/// `Auto` - the attack-mode prompt's left chip (auto-target the swing).
pub const SCUS_AUTO: u32 = 0x8007_B658;
/// `Command` - the attack-mode prompt's right chip (open the arts entry).
pub const SCUS_COMMAND: u32 = 0x8007_B660;
/// `Attack` - the command ring's left arm.
pub const SCUS_ATTACK: u32 = 0x8007_B674;
/// `Item` - the command ring's up arm.
pub const SCUS_ITEM: u32 = 0x8007_B67C;
/// `Run` - the round prompt's right chip.
pub const SCUS_RUN: u32 = 0x8007_B684;
/// `Begin` - the round prompt's left chip.
pub const SCUS_BEGIN: u32 = 0x8007_B688;
/// `Reselect` - the commit-confirm menu's right chip.
pub const SCUS_RESELECT: u32 = 0x8001_52D4;
/// The sparring fight's opening caption - the one line of the Tetsu
/// tutorial that is not in overlay 967. The battle side-band tick
/// `FUN_80056208` points `_DAT_80077494` at it (`lui`+`addiu` at
/// `0x80056314..0x80056318`) and raises HUD element `0x5A` when the flow byte
/// first reads `0x14` in stage 1, with the intro camera aimed at the first
/// monster seat.
pub const SCUS_SPARRING_INTRO: u32 = 0x8007_8CB4;

/// Head of the **steal-attack** caption - the line `FUN_8004AD80` copies
/// into `0x80077A08` (`FUN_8003CA78` at `0x8004B5EC`) before appending the
/// `{0xC2, item}` item-name token and [`SCUS_STEAL_STOLE_TAIL`], then raises
/// HUD element `0x5B` on it. The Evil God Icon wearer's killing swing.
pub const SCUS_STEAL_STOLE: u32 = 0x8007_7A64;
/// Head of the caption for a slain thief whose loot it had taken from
/// **another monster** (`[seat + 5]` of the stolen band non-zero) - copied
/// into `0x800779A8` at `0x8004B2E8`.
pub const SCUS_STEAL_TOOK: u32 = 0x8007_7A38;
/// Head of the caption for a slain thief whose loot it had taken from the
/// **party** - copied into `0x800779DC` at `0x8004B328`.
pub const SCUS_STEAL_RECOVERED: u32 = 0x8007_7A4C;
/// The whole-line caption that replaces a recovery line when element `0x5B`
/// is already the last message raised (`ctx[+0x18] == 0x5B`, the pointer
/// store at `0x8004B378`).
pub const SCUS_STEAL_RECOVERED_ALL: u32 = 0x8007_7A70;
/// Two-byte tail [`SCUS_STEAL_TOOK`] closes with (`0x8004B304`).
pub const SCUS_STEAL_TOOK_TAIL: u32 = 0x8007_B690;
/// Two-byte tail [`SCUS_STEAL_RECOVERED`] closes with (`0x8004B348`).
pub const SCUS_STEAL_RECOVERED_TAIL: u32 = 0x8007_B694;
/// Two-byte tail [`SCUS_STEAL_STOLE`] closes with (`0x8004B618`).
pub const SCUS_STEAL_STOLE_TAIL: u32 = 0x8007_B698;

/// Every SCUS-resident battle label, in address order.
pub const SCUS_LABELS: [(u32, BattleUiLabel); 15] = [
    (SCUS_RESELECT, BattleUiLabel::Reselect),
    (SCUS_STEAL_TOOK, BattleUiLabel::StealTook),
    (SCUS_STEAL_RECOVERED, BattleUiLabel::StealRecovered),
    (SCUS_STEAL_STOLE, BattleUiLabel::StealStole),
    (SCUS_STEAL_RECOVERED_ALL, BattleUiLabel::StealRecoveredAll),
    (SCUS_SPARRING_INTRO, BattleUiLabel::SparringIntro),
    (SCUS_AUTO, BattleUiLabel::Auto),
    (SCUS_COMMAND, BattleUiLabel::Command),
    (SCUS_ATTACK, BattleUiLabel::Attack),
    (SCUS_ITEM, BattleUiLabel::Item),
    (SCUS_RUN, BattleUiLabel::Run),
    (SCUS_BEGIN, BattleUiLabel::Begin),
    (SCUS_STEAL_TOOK_TAIL, BattleUiLabel::StealTookTail),
    (SCUS_STEAL_RECOVERED_TAIL, BattleUiLabel::StealRecoveredTail),
    (SCUS_STEAL_STOLE_TAIL, BattleUiLabel::StealStoleTail),
];

// ------------------------------------------------------------ overlay labels

/// PROT entry the battle overlay is extracted from.
pub const OVERLAY_PROT_INDEX: usize = 898;
/// Load base of the battle overlay (`crates/asset/data/static-overlays.toml`).
pub const OVERLAY_BASE_VA: u32 = 0x801C_E818;

/// `Spirit` - the command ring's down arm. Written by `0x801D8F98`.
pub const OVL_SPIRIT: u32 = 0x801F_4B98;
/// `Defense` - the guard result line.
pub const OVL_DEFENSE: u32 = 0x801F_4BA0;
/// `Ambushed!` - the back-attack banner. Written by `0x801DA260`.
pub const OVL_AMBUSHED: u32 = 0x801F_4D10;
/// `Begin` - stamped into the commit-confirm chip by `0x801D1060`.
pub const OVL_BEGIN: u32 = 0x801F_4D1C;
/// `Escape` - stamped into the same chip by `0x801D10D8` when the player runs.
pub const OVL_ESCAPE: u32 = 0x801F_4D24;
/// `<name>'s team surprised the enemy.` - the multi-member pre-emptive banner.
pub const OVL_TEAM_SURPRISED: u32 = 0x801F_4CD8;
/// `<name> surprised the enemy.` - the solo pre-emptive banner.
pub const OVL_SOLO_SURPRISED: u32 = 0x801F_4CF8;

/// The tail of the "magic level increased" banner, past the four bytes of
/// lead the overlay keeps in front of it. Copied after the spell's name by
/// `FUN_801F452C` (`0x801F4580` / `0x801F4588`).
pub const OVL_MAGIC_LEVEL_TAIL: u32 = 0x801F_6844;

/// PROT entry and load base of the Steal cast module.
pub const STEAL_MODULE_PROT_INDEX: u32 = 941;
const STEAL_MODULE_BASE_VA: u32 = 0x801F_69D8;
/// The lines the Steal cast module puts in the message bar, with one site
/// each: nothing in the bag, the tail after a stolen item's name, a missed
/// roll, and the piece that closes a monster-from-monster steal.
const STEAL_MODULE_LABELS: [(u32, StrRef, BattleUiLabel); 4] = [
    (
        0x801F_83A0,
        StrRef::Pair {
            lui: 0x801F_7920,
            lo: 0x801F_7924,
        },
        BattleUiLabel::CastStealNothing,
    ),
    (
        0x801F_83B4,
        StrRef::Pair {
            lui: 0x801F_7998,
            lo: 0x801F_79A0,
        },
        BattleUiLabel::CastStealTail,
    ),
    (
        0x801F_83C4,
        StrRef::Pair {
            lui: 0x801F_7A3C,
            lo: 0x801F_7A40,
        },
        BattleUiLabel::CastStealFailed,
    ),
    (
        0x801F_83E0,
        StrRef::Pair {
            lui: 0x801F_7ABC,
            lo: 0x801F_7AC4,
        },
        BattleUiLabel::CastStealMonster,
    ),
];

/// The timed fight's strip format string - the first bytes of the overlay,
/// registered as text actor `1` by the round-start arm (`lui`+`addiu` pair
/// `0x801D0F80..0x801D0F84`) whenever the formation's first monster is Koru
/// (`legaia_engine_world_views::timed_fight`).
pub const OVL_TIMED_FIGHT_STRIP: u32 = 0x801C_E818;

/// The arts-entry help line under a closed Triangle list - `Button: View
/// Hyper Arts list`, drawn beside the Triangle sprite by the arts-list
/// driver `FUN_801D3444` (`lui`+`addiu` pair `0x801D3614..0x801D3618`).
pub const OVL_ARTS_LIST_HELP: u32 = 0x801C_E840;
/// The same driver's line under an open list page another page follows -
/// `Button: View Next page` (`0x801D371C..0x801D3720`).
pub const OVL_ARTS_LIST_NEXT_PAGE: u32 = 0x801C_E860;

/// Base of the per-Ra-Seru magic-command label table (`0x801D8F0C`).
pub const RASERU_LABEL_TABLE_VA: u32 = 0x801F_4B9E;
/// Bytes between two Ra-Seru labels (`id*5` then `<< 1`).
pub const RASERU_LABEL_STRIDE: u32 = 10;
/// Highest Ra-Seru index the table carries; `4` is the `-` placeholder a
/// character with no Ra-Seru magic draws.
pub const RASERU_LABEL_MAX: u8 = 4;

/// Every overlay-resident battle label, in address order.
pub const OVERLAY_LABELS: [(u32, BattleUiLabel); 11] = [
    (OVL_TIMED_FIGHT_STRIP, BattleUiLabel::TimedFightStrip),
    (OVL_ARTS_LIST_HELP, BattleUiLabel::ArtsListHelp),
    (OVL_ARTS_LIST_NEXT_PAGE, BattleUiLabel::ArtsListNextPage),
    (OVL_SPIRIT, BattleUiLabel::Spirit),
    (OVL_DEFENSE, BattleUiLabel::Defense),
    (OVL_TEAM_SURPRISED, BattleUiLabel::TeamSurprised),
    (OVL_SOLO_SURPRISED, BattleUiLabel::SoloSurprised),
    (OVL_AMBUSHED, BattleUiLabel::Ambushed),
    (OVL_BEGIN, BattleUiLabel::CommitBegin),
    (OVL_ESCAPE, BattleUiLabel::CommitEscape),
    (OVL_MAGIC_LEVEL_TAIL, BattleUiLabel::MagicLevelTail),
];

/// One site in `SCUS_942.54` that forms each [`SCUS_LABELS`] address, by
/// retail VA: the screen-element placement record's payload word for a chip,
/// the `lui` / `addiu` pair of the routine that copies a caption. A label a
/// language pack moved is read where this site now points
/// ([`legaia_overlay_images::string_refs`]). Coordinates from the
/// translation pipeline's reference scan of the retail executable.
pub const SCUS_REFS: [(u32, StrRef); 15] = [
    (SCUS_RESELECT, StrRef::Word(0x8007_6DEC)),
    (
        SCUS_STEAL_TOOK,
        StrRef::Pair {
            lui: 0x8004_B2DC,
            lo: 0x8004_B2E0,
        },
    ),
    (
        SCUS_STEAL_RECOVERED,
        StrRef::Pair {
            lui: 0x8004_B31C,
            lo: 0x8004_B320,
        },
    ),
    (
        SCUS_STEAL_STOLE,
        StrRef::Pair {
            lui: 0x8004_B5E4,
            lo: 0x8004_B5E8,
        },
    ),
    (
        SCUS_STEAL_RECOVERED_ALL,
        StrRef::Pair {
            lui: 0x8004_B370,
            lo: 0x8004_B374,
        },
    ),
    (
        SCUS_SPARRING_INTRO,
        StrRef::Pair {
            lui: 0x8005_6314,
            lo: 0x8005_6318,
        },
    ),
    (SCUS_AUTO, StrRef::Word(0x8007_741C)),
    (SCUS_COMMAND, StrRef::Word(0x8007_7404)),
    (SCUS_ATTACK, StrRef::Word(0x8007_6CFC)),
    (SCUS_ITEM, StrRef::Word(0x8007_6CE4)),
    (SCUS_RUN, StrRef::Word(0x8007_6C6C)),
    (SCUS_BEGIN, StrRef::Word(0x8007_6C24)),
    (
        SCUS_STEAL_TOOK_TAIL,
        StrRef::Pair {
            lui: 0x8004_B300,
            lo: 0x8004_B304,
        },
    ),
    (
        SCUS_STEAL_RECOVERED_TAIL,
        StrRef::Pair {
            lui: 0x8004_B344,
            lo: 0x8004_B348,
        },
    ),
    (
        SCUS_STEAL_STOLE_TAIL,
        StrRef::Pair {
            lui: 0x8004_B614,
            lo: 0x8004_B618,
        },
    ),
];

/// One site in the battle overlay that forms each [`OVERLAY_LABELS`]
/// address, by retail VA: the `lui` / `addiu` pair of the routine that
/// stores or registers it. `Defense` has no reference (nothing moves it) and
/// the Ra-Seru run is indexed by arithmetic, so neither is listed.
pub const OVERLAY_REFS: [(u32, StrRef); 10] = [
    (
        OVL_TIMED_FIGHT_STRIP,
        StrRef::Pair {
            lui: 0x801D_0F80,
            lo: 0x801D_0F84,
        },
    ),
    (
        OVL_ARTS_LIST_HELP,
        StrRef::Pair {
            lui: 0x801D_3614,
            lo: 0x801D_3618,
        },
    ),
    (
        OVL_ARTS_LIST_NEXT_PAGE,
        StrRef::Pair {
            lui: 0x801D_371C,
            lo: 0x801D_3720,
        },
    ),
    (
        OVL_SPIRIT,
        StrRef::Pair {
            lui: 0x801D_8F9C,
            lo: 0x801D_8FA0,
        },
    ),
    (
        OVL_TEAM_SURPRISED,
        StrRef::Pair {
            lui: 0x801D_A2A0,
            lo: 0x801D_A2A4,
        },
    ),
    (
        OVL_SOLO_SURPRISED,
        StrRef::Pair {
            lui: 0x801D_A294,
            lo: 0x801D_A29C,
        },
    ),
    (
        OVL_AMBUSHED,
        StrRef::Pair {
            lui: 0x801D_A264,
            lo: 0x801D_A268,
        },
    ),
    (
        OVL_BEGIN,
        StrRef::Pair {
            lui: 0x801D_1060,
            lo: 0x801D_1064,
        },
    ),
    (
        OVL_ESCAPE,
        StrRef::Pair {
            lui: 0x801D_10D8,
            lo: 0x801D_10DC,
        },
    ),
    (
        OVL_MAGIC_LEVEL_TAIL,
        StrRef::Pair {
            lui: 0x801F_4580,
            lo: 0x801F_4588,
        },
    ),
];

/// One label the battle screen can put on a chip or a banner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BattleUiLabel {
    /// Round prompt, left chip.
    Begin,
    /// Round prompt, right chip.
    Run,
    /// Command ring, up arm.
    Item,
    /// Command ring, left arm.
    Attack,
    /// Command ring, down arm.
    Spirit,
    /// Attack-mode prompt, left chip.
    Auto,
    /// Attack-mode prompt, right chip.
    Command,
    /// Commit-confirm menu, right chip.
    Reselect,
    /// Commit-confirm chip after the player chose to fight.
    CommitBegin,
    /// Commit-confirm chip after the player chose to flee.
    CommitEscape,
    /// The guard result line.
    Defense,
    /// Back-attack banner.
    Ambushed,
    /// Pre-emptive banner, party of two or more.
    TeamSurprised,
    /// Pre-emptive banner, solo party.
    SoloSurprised,
    /// The sparring fight's opening caption (SCUS, raised by the battle
    /// side-band tick `FUN_80056208` through HUD element `0x5A`).
    SparringIntro,
    /// Steal-attack caption head (HUD element `0x5B`).
    StealStole,
    /// Its closing tail.
    StealStoleTail,
    /// Slain-thief caption head, loot taken from another monster.
    StealTook,
    /// Its closing tail.
    StealTookTail,
    /// Slain-thief caption head, loot taken from the party.
    StealRecovered,
    /// Its closing tail.
    StealRecoveredTail,
    /// The whole-line "every stolen item is back" caption.
    StealRecoveredAll,
    /// Koru's timed-fight strip (`Turns Left` / `HP Left` field labels).
    TimedFightStrip,
    /// The arts entry's closed-list Triangle help line.
    ArtsListHelp,
    /// The arts list's next-page Triangle help line.
    ArtsListNextPage,
    /// The magic-level banner's tail, after the spell's name.
    MagicLevelTail,
    /// The Steal cast's line for an empty bag.
    CastStealNothing,
    /// Its tail after a stolen item's name.
    CastStealTail,
    /// Its line for a missed roll.
    CastStealFailed,
    /// The piece after the name when a monster robs a monster.
    CastStealMonster,
}

/// The battle UI labels read off one image pair.
///
/// Absent entries mean the address was not resolvable in the bytes handed in
/// (a truncated image, a different build) - callers fall back rather than fail,
/// exactly as the tutorial script does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BattleUiStrings {
    labels: std::collections::BTreeMap<BattleUiLabel, String>,
    raseru: Vec<String>,
    whole_side: [Option<WholeSideLabel>; 2],
    timed_strip_pens: Option<[i32; 2]>,
}

/// The instructions of `FUN_801D0748` that seat the timed fight's two numbers
/// (`li a3,0x68` and `li a3,0xD2`).
const TIMED_STRIP_PEN_VAS: [u32; 2] = [0x801D_0FE4, 0x801D_100C];

/// Base of the battle placement records in `SCUS_942.54`, `0x18` bytes each.
const PLACEMENT_RECORDS_VA: u32 = 0x8007_6C10;
/// The records an all-target surface shows: the enemy side's, the party's.
const WHOLE_SIDE_RECORDS: [u32; 2] = [0x3D, 0x3E];

/// The label an all-target surface shows for a whole side, with its placement
/// record's seats and content width. The seats and the width are the disc's:
/// the Spanish record is wider and rests further left than the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WholeSideLabel {
    pub text: String,
    /// Rest seat (seat B, record `+0x0A` / `+0x0C`).
    pub rest: (i16, i16),
    /// The `x` it slides in from (seat A, `+0x02`).
    pub start_x: i16,
    /// Content width (`+0x06`).
    pub width: i16,
}

impl BattleUiStrings {
    /// Read the SCUS-resident half out of a `SCUS_942.54` image.
    pub fn from_scus(scus: &[u8]) -> Self {
        let mut out = Self::default();
        out.merge_scus(scus);
        out
    }

    /// Add the SCUS-resident half in place.
    pub fn merge_scus(&mut self, scus: &[u8]) {
        let Some(map) = ExeMap::parse(scus) else {
            return;
        };
        for (va, label) in SCUS_LABELS {
            let va = string_refs::resolve(&SCUS_REFS, scus, map.base_va(), va);
            if let Some(off) = map.off(va)
                && let Some(s) = cstr_at(scus, off)
            {
                self.labels.insert(label, s);
            }
        }
        self.whole_side = WHOLE_SIDE_RECORDS.map(|n| {
            let at = map.off(PLACEMENT_RECORDS_VA + n * 0x18)?;
            let rec = scus.get(at..at + 0x18)?;
            let half = |o: usize| i16::from_le_bytes([rec[o], rec[o + 1]]);
            let text = u32::from_le_bytes([rec[0x14], rec[0x15], rec[0x16], rec[0x17]]);
            Some(WholeSideLabel {
                text: cstr_at(scus, map.off(text)?)?,
                rest: (half(0x0A), half(0x0C)),
                start_x: half(0x02),
                width: half(0x06),
            })
        });
    }

    /// The whole-side label of the enemies, or of the party. `None` when no
    /// executable was read.
    pub fn whole_side(&self, enemies: bool) -> Option<&WholeSideLabel> {
        self.whole_side[usize::from(!enemies)].as_ref()
    }

    /// Add the Steal cast module's lines (PROT [`STEAL_MODULE_PROT_INDEX`]).
    pub fn merge_steal_module(&mut self, module: &[u8]) {
        for (va, site, label) in STEAL_MODULE_LABELS {
            let at = string_refs::resolve(&[(va, site)], module, STEAL_MODULE_BASE_VA, va);
            if let Some(s) = cstr_at(module, (at - STEAL_MODULE_BASE_VA) as usize) {
                self.labels.insert(label, s);
            }
        }
    }

    /// Add the overlay-resident half in place. `bytes` is PROT entry
    /// [`OVERLAY_PROT_INDEX`] as extracted; `base_va` is normally
    /// [`OVERLAY_BASE_VA`].
    pub fn merge_overlay(&mut self, bytes: &[u8], base_va: u32) {
        for (va, label) in OVERLAY_LABELS {
            let va = string_refs::resolve(&OVERLAY_REFS, bytes, base_va, va);
            if let Some(s) = va
                .checked_sub(base_va)
                .and_then(|o| cstr_at(bytes, o as usize))
            {
                self.labels.insert(label, s);
            }
        }
        let pen = |va| string_refs::addiu_constant(bytes, base_va, va);
        self.timed_strip_pens = pen(TIMED_STRIP_PEN_VAS[0])
            .zip(pen(TIMED_STRIP_PEN_VAS[1]))
            .map(|(a, b)| [a, b]);
        // The Ra-Seru command labels are one 10-byte-stride run, not separate
        // pointers - index 0 is the empty slot, 4 the `-` placeholder.
        self.raseru.clear();
        for n in 0..=u32::from(RASERU_LABEL_MAX) {
            let va = RASERU_LABEL_TABLE_VA + n * RASERU_LABEL_STRIDE;
            match va
                .checked_sub(base_va)
                .and_then(|o| cstr_at(bytes, o as usize))
            {
                Some(s) => self.raseru.push(s),
                None => {
                    // A short read past the pool leaves the run at whatever it
                    // resolved; nothing downstream indexes past its length.
                    self.raseru.push(String::new());
                }
            }
        }
    }

    /// Fold `other`'s labels over this set: every label `other` resolved
    /// replaces the same label here, and its Ra-Seru run replaces this one
    /// when it carries any entry. The two halves are read at different times
    /// by the hosts (the SCUS half at boot, the overlay half when a battle is
    /// requested), so each install merges rather than replaces.
    pub fn merge(&mut self, other: &BattleUiStrings) {
        for (label, text) in &other.labels {
            self.labels.insert(*label, text.clone());
        }
        if other.timed_strip_pens.is_some() {
            self.timed_strip_pens = other.timed_strip_pens;
        }
        if !other.raseru.is_empty() {
            self.raseru = other.raseru.clone();
        }
    }

    /// Read both halves at once.
    pub fn from_images(scus: &[u8], overlay_0898: &[u8], base_va: u32) -> Self {
        let mut out = Self::from_scus(scus);
        out.merge_overlay(overlay_0898, base_va);
        out
    }

    /// The timed fight strip's two number columns, `0x68` and `0xD2` on every
    /// disc but the Spanish one, whose words are longer.
    pub fn timed_strip_pens(&self) -> [i32; 2] {
        self.timed_strip_pens.unwrap_or([0x68, 0xD2])
    }

    /// One label, if this image carried it.
    pub fn get(&self, label: BattleUiLabel) -> Option<&str> {
        self.labels.get(&label).map(String::as_str)
    }

    /// The magic-command chip's word for a character whose Ra-Seru index is
    /// `raseru_id` (`0` = none, `4` = the `-` placeholder).
    pub fn raseru_label(&self, raseru_id: u8) -> Option<&str> {
        self.raseru.get(raseru_id as usize).map(String::as_str)
    }

    /// How many labels were resolved - the non-vacuity handle for callers and
    /// tests, so an empty read can't pass as a successful one.
    pub fn len(&self) -> usize {
        self.labels.len()
    }

    /// `true` when nothing resolved.
    pub fn is_empty(&self) -> bool {
        self.labels.is_empty()
    }
}

/// NUL-terminated ASCII at `off`, or `None` when the offset is past the end or
/// the string is empty. Non-ASCII bytes (the `0xC1` name token the banner lines
/// carry) survive as their Latin-1 characters so a caller can still find them.
/// A sentence the battle code builds by appending `tail` to a name, as the
/// disc words it. The USA tails follow the name; some PAL ones are whole
/// sentences with the name inside, behind a `0xC2` / `0xC3` (item, spell) or
/// `0xC1` (party member) token, or - in the French magic-level line - behind
/// a bracketed placeholder the localisation left unfilled, which retail
/// prints as it is. There the name goes in its place and `lead` is dropped.
pub fn named_line(lead: &str, name: &str, tail: &str, member: &str) -> String {
    if let (Some(a), Some(b)) = (tail.find('['), tail.find(']'))
        && a < b
    {
        return format!("{}{name}{}", &tail[..a], &tail[b + 1..]);
    }
    let mut out = String::new();
    let mut named = false;
    let mut chars = tail.chars();
    while let Some(c) = chars.next() {
        match c {
            '\u{c1}' => {
                chars.next();
                out.push_str(member);
            }
            '\u{c2}' | '\u{c3}' => {
                chars.next();
                out.push_str(name);
                named = true;
            }
            _ => out.push(c),
        }
    }
    if named {
        out
    } else {
        format!("{lead}{name}{out}")
    }
}

fn cstr_at(bytes: &[u8], off: usize) -> Option<String> {
    let tail = bytes.get(off..)?;
    let end = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
    if end == 0 {
        return None;
    }
    Some(tail[..end].iter().map(|&b| b as char).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_named_line_takes_its_name_where_the_disc_puts_it() {
        assert_eq!(named_line("", "Gimard", "'s up.", "Vahn"), "Gimard's up.");
        assert_eq!(named_line("`", "Leaf", "' gone.", ""), "`Leaf' gone.");
        assert_eq!(
            named_line("", "Gimard", "\u{ad}Up \u{c3}\u{1} now!", "Vahn"),
            "\u{ad}Up Gimard now!"
        );
        assert_eq!(
            named_line("", "Gimard", " : up, \u{c1}\u{1}.", "Vahn"),
            "Gimard : up, Vahn."
        );
        assert_eq!(
            named_line("", "Gimard", "Up [name] now.", ""),
            "Up Gimard now."
        );
    }

    /// The overlay reader is offset arithmetic against the load base; a
    /// synthetic entry with the pool at its pinned VAs must round-trip.
    #[test]
    fn overlay_reader_resolves_the_pinned_pool() {
        let base = OVERLAY_BASE_VA;
        let mut bytes = vec![0u8; 0x28800];
        let put = |b: &mut Vec<u8>, va: u32, s: &str| {
            let off = (va - base) as usize;
            b[off..off + s.len()].copy_from_slice(s.as_bytes());
            b[off + s.len()] = 0;
        };
        put(&mut bytes, OVL_SPIRIT, "SPIRIT");
        put(&mut bytes, OVL_AMBUSHED, "AMBUSH");
        put(
            &mut bytes,
            RASERU_LABEL_TABLE_VA + RASERU_LABEL_STRIDE,
            "AAAA",
        );
        put(
            &mut bytes,
            RASERU_LABEL_TABLE_VA + 4 * RASERU_LABEL_STRIDE,
            "-",
        );
        let mut s = BattleUiStrings::default();
        s.merge_overlay(&bytes, base);
        assert_eq!(s.get(BattleUiLabel::Spirit), Some("SPIRIT"));
        assert_eq!(s.get(BattleUiLabel::Ambushed), Some("AMBUSH"));
        assert_eq!(s.raseru_label(1), Some("AAAA"));
        assert_eq!(s.raseru_label(4), Some("-"));
        // Index 0 is the empty slot: no label, not a missing read.
        assert_eq!(s.raseru_label(0), Some(""));
        assert!(!s.is_empty());
    }

    /// The reference tables are lookup tables: sorted, one row per label they
    /// cover.
    #[test]
    fn reference_tables_are_sorted_and_cover_their_labels() {
        assert!(SCUS_REFS.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(OVERLAY_REFS.windows(2).all(|w| w[0].0 < w[1].0));
        for (va, _) in SCUS_LABELS {
            assert!(string_refs::lookup(&SCUS_REFS, va).is_some(), "{va:#x}");
        }
        for (va, _) in SCUS_REFS {
            assert!(SCUS_LABELS.iter().any(|(v, _)| *v == va));
        }
        for (va, _) in OVERLAY_REFS {
            assert!(OVERLAY_LABELS.iter().any(|(v, _)| *v == va));
        }
    }

    /// A moved overlay label is read where its site points.
    #[test]
    fn a_moved_overlay_label_reads_through_its_site() {
        let base = OVERLAY_BASE_VA;
        let mut bytes = vec![0u8; 0x28800];
        let put = |b: &mut Vec<u8>, va: u32, w: &[u8]| {
            let off = (va - base) as usize;
            b[off..off + w.len()].copy_from_slice(w);
        };
        // `lui v0,0x801f ; addiu v0,v0,0x6000`: `Ambushed!` moved to 0x801F6000.
        put(&mut bytes, 0x801D_A264, &0x3C02_801Fu32.to_le_bytes());
        put(&mut bytes, 0x801D_A268, &0x2442_6000u32.to_le_bytes());
        put(&mut bytes, 0x801F_6000, b"Embuscade !\0");
        put(&mut bytes, OVL_AMBUSHED, b"stale\0");
        let mut s = BattleUiStrings::default();
        s.merge_overlay(&bytes, base);
        assert_eq!(s.get(BattleUiLabel::Ambushed), Some("Embuscade !"));
    }

    /// A truncated image degrades to fewer labels instead of panicking.
    #[test]
    fn a_short_image_yields_nothing_rather_than_panicking() {
        let mut s = BattleUiStrings::default();
        s.merge_overlay(&[0u8; 16], OVERLAY_BASE_VA);
        assert!(s.is_empty());
        s.merge_scus(&[0u8; 16]);
        assert!(s.is_empty());
    }

    /// The Ra-Seru run really is a 10-byte stride over five slots - the
    /// arithmetic `0x801D8F0C` performs (`id*5 << 1`).
    #[test]
    fn raseru_table_is_five_slots_at_stride_ten() {
        let last = RASERU_LABEL_TABLE_VA + u32::from(RASERU_LABEL_MAX) * RASERU_LABEL_STRIDE;
        assert_eq!(RASERU_LABEL_TABLE_VA, 0x801F_4B9E);
        assert_eq!(last, 0x801F_4BC6);
        // The run sits between `Spirit` and the pre-emptive banner lines.
        const _: () = assert!(OVL_SPIRIT < RASERU_LABEL_TABLE_VA);
        const _: () = assert!(
            RASERU_LABEL_TABLE_VA + (RASERU_LABEL_MAX as u32) * RASERU_LABEL_STRIDE
                < OVL_TEAM_SURPRISED
        );
        assert_eq!(last, RASERU_LABEL_TABLE_VA + 4 * RASERU_LABEL_STRIDE);
    }
}

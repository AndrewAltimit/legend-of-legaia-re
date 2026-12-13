//! Who owns which spare bytes: one ledger translation and the mods share.
//!
//! Every feature that writes new bytes into a code image needs room that
//! the retail game never reads, and the disc has little of it. The code
//! hooks (`--shiny-seru`, `--show-super-arts`, `--seru-trade`, ...) each
//! write into a fixed, verified-dead region and refuse to write unless that
//! region is still all-zero on the disc being patched; a language pack's
//! relocated `ui_menu` / `system_text` strings need room too.
//!
//! [`REGIONS`] lists every such region once, with its owner:
//!
//! - [`Owner::Mods`] - one or more code hooks write here (the names are the
//!   `randomize` flags). Translation never places a string in these, even
//!   when they are zero on the disc at hand, so a mod applied **after** a
//!   language pack still finds its region untouched.
//! - [`Owner::Translation`] - reserved for relocated strings. No mod
//!   writes here.
//!
//! Most mod regions are zero runs between live tables. The rest are **code
//! bodies**: retail routines (or records) nothing reaches, which a mod
//! overwrites after fingerprinting their stock words. "Nothing reaches" has
//! to hold for every form, a jump-table word included: [`DISPATCH_LIVE`]
//! lists code that no direct reference names but a computed dispatch does,
//! and no region may overlap it. `scripts/ghidra-analysis/audit-code-caves.py`
//! sweeps every region below for words, jumps, branches and `lui` pairs that
//! land inside it.
//!
//! [`translation_spans`] is the allocator's input: the translation-owned
//! spans of one image, trimmed to the bytes that are still zero on this
//! disc - so anything already written there (by an earlier import, or by a
//! feature this ledger does not know) is never overwritten. The two rules
//! together are why a mod and a translation cannot overlap in either order:
//! the mod checks for zeros before it writes, and translation writes only
//! where no mod ever will.
//!
//! Each region's evidence is recorded with it (`why`); the table is the
//! committed half of `docs/tooling/translation/space-and-budgets.md`'s
//! memory map.

/// A code image a region lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
pub enum Image {
    /// `SCUS_942.54`, always resident.
    Scus,
    /// A PROT overlay entry (extraction index).
    Prot(usize),
}

/// Who may write a region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    /// Code hooks; the `randomize` flags that write here.
    Mods(&'static [&'static str]),
    /// Relocated translation strings (`ui_menu` / `system_text`).
    Translation,
}

/// One spare region.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Region {
    /// The image.
    pub image: Image,
    /// First VA (inclusive).
    pub start_va: u32,
    /// One past the last VA.
    pub end_va: u32,
    /// Who writes it.
    pub owner: Owner,
    /// What the region is and why it is dead.
    pub why: &'static str,
}

impl Region {
    /// Size in bytes.
    pub fn len(&self) -> usize {
        (self.end_va - self.start_va) as usize
    }

    /// `true` for an empty region.
    pub fn is_empty(&self) -> bool {
        self.start_va == self.end_va
    }
}

/// Menu overlay (PROT 0899), the pause menu / shop / save screen image.
pub const MENU_OVERLAY: usize = 899;

/// Field overlay (PROT 0897), the town / dungeon / world-map image.
pub const FIELD_OVERLAY: usize = 897;

/// Battle-action overlay (PROT 0898).
pub const BATTLE_OVERLAY: usize = 898;

/// The ledger. Mod regions carry the flags that claim them; see
/// `docs/tooling/randomizer-internals.md` ("The injected-code arena budget") and each
/// module's constants.
pub const REGIONS: &[Region] = &[
    Region {
        image: Image::Scus,
        start_va: 0x8007_7728,
        end_va: 0x8007_7828,
        owner: Owner::Mods(&["--shiny-seru"]),
        why: "SCUS_GAP: verified-dead rodata between live tables",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8007_8A88,
        end_va: 0x8007_8ACC,
        owner: Owner::Mods(&["--shiny-seru", "--show-super-arts"]),
        why: "SLOT6: a dead table slot",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8007_AB38,
        end_va: 0x8007_AF38,
        owner: Owner::Mods(&[
            "--equipment-drops",
            "--enemy-ally",
            "--flee-exp",
            "--seru-trade",
            "--delilas-challenge",
            "--shiny-seru",
            "--show-super-arts",
        ]),
        why: "libspu's 1 KB zero buffer, DMA'd to SPU RAM only by a reverb mode set with the \
              clear flag, which retail never makes (ARENA1 at 0x8007AE00 inside it); no \
              instruction addresses inside it, a read+write watch on retail records no access, \
              and it ends at the libspu runtime word 0x8007AF38",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8007_AFF8,
        end_va: 0x8007_B040,
        owner: Owner::Mods(&["--shiny-seru"]),
        why: "ARENA2: reverb preset 0 (off) and preset 1's first word, read only by a mode-0 or \
              mode-1 reverb set, which retail never makes; a read watch on retail records no access",
    },
    // --- Code bodies in SCUS: zero references of any form in any image
    // (`find-address-word-refs.py --prot`, `audit-code-caves.py`), each
    // opening on the word after its predecessor's `jr ra` epilogue, and each
    // passing a cold boot with its body overwritten.
    Region {
        image: Image::Scus,
        start_va: 0x8002_5054,
        end_va: 0x8002_50D4,
        owner: Owner::Mods(&["--custom-items"]),
        why: "FUN_80025054, an actor-template tick reachable only as the +0x08 word of template \
              0x80070614, which nothing materialises: the Nature's Elixir arm",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8002_5B10,
        end_va: 0x8002_5B30,
        owner: Owner::Mods(&["--conkram-freeze-fix"]),
        why: "FUN_80025B10, a bare thunk with no reference: the quiet malloc entry",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8002_60DC,
        end_va: 0x8002_6100,
        owner: Owner::Mods(&["--delilas-challenge"]),
        why: "FUN_800260DC words 0..8, the per-mode camera preset (no reference): the dome's \
              intermission-score override and its flags cell",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8002_6100,
        end_va: 0x8002_611C,
        owner: Owner::Mods(&["--custom-items"]),
        why: "FUN_800260DC words 9..15: the Ra-Seru Tear's free-cast flag",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8003_5274,
        end_va: 0x8003_52EC,
        owner: Owner::Mods(&["--delilas-challenge"]),
        why: "FUN_80035274 words 0..29, the item passive-name draw (no reference): the dome's \
              AI block",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8003_52EC,
        end_va: 0x8003_5334,
        owner: Owner::Mods(&["--delilas-challenge"]),
        why: "FUN_80035274 words 30..47: the course-3 reward grant (Honey or the custom items)",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8003_5764,
        end_va: 0x8003_57FC,
        owner: Owner::Mods(&["--custom-items"]),
        why: "FUN_80035764, the text-actor buffer release by id (no reference): the Fury Bloom arm",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8003_EDAC,
        end_va: 0x8003_EE00,
        owner: Owner::Mods(&["--custom-items"]),
        why: "FUN_8003EDAC, the CD mode toggle (no reference): the Seru Tear conversion, stage 1",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8003_F210,
        end_va: 0x8003_F290,
        owner: Owner::Mods(&["--custom-items"]),
        why: "FUN_8003F210, the CD re-seek arm (no reference): conversion stage 2 and the names",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8005_0D40,
        end_va: 0x8005_0E00,
        owner: Owner::Mods(&["--delilas-challenge"]),
        why: "FUN_80050D40, a 12-bit angle tween (no reference): Gi's borrowed-cast arm",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8005_126C,
        end_va: 0x8005_133C,
        owner: Owner::Mods(&["--enemy-hp-bar"]),
        why: "FUN_8005126C, the battle sprite on-screen test (no reference): plate fragment S",
    },
    Region {
        image: Image::Scus,
        start_va: 0x8005_5974,
        end_va: 0x8005_59EC,
        owner: Owner::Mods(&["--custom-items"]),
        why: "FUN_80055974, the read-start helper (no reference): the MP-deduct skip and the \
              three item descriptions",
    },
    // --- Code bodies and records in the battle-action overlay.
    Region {
        image: Image::Prot(BATTLE_OVERLAY),
        start_va: 0x801D_BB2C,
        end_va: 0x801D_BB8C,
        owner: Owner::Mods(&["--enemy-hp-bar"]),
        why: "FUN_801DBB2C, the card-slot highlight reset (no reference): plate fragment C",
    },
    Region {
        image: Image::Prot(BATTLE_OVERLAY),
        start_va: 0x801F_2D54,
        end_va: 0x801F_2E10,
        owner: Owner::Mods(&["--enemy-hp-bar"]),
        why: "FUN_801F2D54, the cast colour-wash pulse (no reference): plate fragment A",
    },
    Region {
        image: Image::Prot(BATTLE_OVERLAY),
        start_va: 0x801F_463C,
        end_va: 0x801F_46C8,
        owner: Owner::Mods(&["--enemy-hp-bar"]),
        why: "FUN_801F463C, the learned-art predicate (no reference): plate fragment B",
    },
    Region {
        image: Image::Prot(BATTLE_OVERLAY),
        start_va: 0x801F_5B64,
        end_va: 0x801F_5BBC,
        owner: Owner::Mods(&["--delilas-party"]),
        why: "effect prototype records 37 and 38: reached only through table 0x801F6324, whose \
              six readers index with data-borne bytes, and no carrier on the disc selects 37 or \
              38: the transplanted burst record",
    },
    Region {
        image: Image::Prot(MENU_OVERLAY),
        start_va: 0x801E_A440,
        end_va: 0x801E_B340,
        owner: Owner::Mods(&["--seru-trade", "--show-super-arts"]),
        why: "run-C: save-menu atlas rows 162..191, blank and never sampled; above both card \
              buffers, no instruction in any image forms an address inside it, zero in every \
              library capture with the overlay resident",
    },
    Region {
        image: Image::Prot(MENU_OVERLAY),
        start_va: 0x801E_B400,
        end_va: 0x801E_B94F,
        owner: Owner::Mods(&["--show-super-arts"]),
        why: "the Moves-page descriptions: atlas rows 193..203, the same blank band as run-C",
    },
    Region {
        image: Image::Prot(MENU_OVERLAY),
        start_va: 0x801E_D340,
        end_va: 0x801E_E120,
        owner: Owner::Translation,
        why: "zero fill between the save-menu atlas and the save-slot icon sheet: no instruction in \
              any image forms an address inside it, neither card buffer reaches it, and it reads \
              zero in every library capture with the overlay resident",
    },
    Region {
        image: Image::Prot(FIELD_OVERLAY),
        start_va: 0x801F_2D78,
        end_va: 0x801F_2E88,
        owner: Owner::Translation,
        why: "zero fill past the 17-record panel-window table (0x801F2B98..0x801F2D74), a word \
              clear of record 16 and of the live global at 0x801F2E8C: no instruction or word in \
              any image forms an address inside it, every window index that reaches the table \
              is at most 16 (the descriptor scripts of all seventeen FUN_801E9B3C calls, \
              FUN_801ECA08's three callers, fixed record offsets), and it reads zero in every \
              library capture with the overlay resident",
    },
];

/// Code that no direct reference names but a computed dispatch reaches: a
/// sweep keyed on the dispatch's *data* (descriptors, ids) can call it dead.
/// No [`Region`] may overlap one.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct DispatchLive {
    /// The image.
    pub image: Image,
    /// First VA (inclusive).
    pub start_va: u32,
    /// One past the last VA.
    pub end_va: u32,
    /// How the dispatch reaches it.
    pub how: &'static str,
}

/// Dispatch-reached code.
pub const DISPATCH_LIVE: &[DispatchLive] = &[DispatchLive {
    image: Image::Scus,
    start_va: 0x8004_0470,
    end_va: 0x8004_21A8,
    how: "the arms of FUN_800402F4's selector jump table 0x80014FA0: classes 0..8 and 11..13 \
          by effect descriptor, the Stone / Curse arms 9 and 10 by monster spell, the gauge \
          ramp 0x82, and arm 14 (0x8004209C, the Point Card strike) by item id - battle state \
          0x3E tests actor[+0x1DF] == 0xFE at 0x801E4080 and forces selector 0x0E, though no \
          descriptor names class 14",
}];

/// The first [`DISPATCH_LIVE`] row `[start_va, end_va)` in `image` overlaps.
pub fn overlapping_dispatch(
    image: Image,
    start_va: u32,
    end_va: u32,
) -> Option<&'static DispatchLive> {
    DISPATCH_LIVE
        .iter()
        .find(|d| d.image == image && start_va < d.end_va && d.start_va < end_va)
}

/// A span the running game itself writes, or reads as live data, while the
/// image is resident - so no [`Region`] may overlap it, whatever the file holds
/// there. Zero bytes in the file say nothing about these: a card buffer is
/// all-zero on the disc and full of save data a moment after the player saves.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Buffer {
    /// The image.
    pub image: Image,
    /// First VA (inclusive).
    pub start_va: u32,
    /// One past the last VA.
    pub end_va: u32,
    /// What uses it, and the evidence.
    pub what: &'static str,
}

/// Runtime buffers and live data inside the images the ledger hands out room
/// in. See `docs/subsystems/save-screen.md` ("Which buffer the sum runs over")
/// and `docs/tooling/translation/space-and-budgets.md`.
pub const BUFFERS: &[Buffer] = &[
    Buffer {
        image: Image::Prot(MENU_OVERLAY),
        start_va: 0x801E_5120,
        end_va: 0x801E_7120,
        what: "save screen card-read buffer: FUN_801DD35C installs it (0x2000 bytes) and \
               the card read fills it - at the title's Continue, and from the pause menu's \
               Load row, which returns to the root menu with the overlay resident",
    },
    Buffer {
        image: Image::Prot(MENU_OVERLAY),
        start_va: 0x801E_7120,
        end_va: 0x801E_9120,
        what: "save compose buffer: FUN_801E1934 memsets its 0x2000 bytes and copies the \
               live game state over them on every save; FUN_801DAEF4 then returns a \
               pause-menu Save to the root menu with the overlay still resident",
    },
    Buffer {
        image: Image::Prot(MENU_OVERLAY),
        start_va: 0x801E_5120,
        end_va: 0x801E_A440,
        what: "save-menu atlas TIM header, CLUT and pixel rows 0..161: FUN_801DD35C uploads \
               it to VRAM (960, 0) at card-screen entry and the card screen samples rows up \
               to 160",
    },
    Buffer {
        image: Image::Prot(MENU_OVERLAY),
        start_va: 0x801E_E120,
        end_va: 0x801E_EB40,
        what: "save-slot icon sheet TIM, uploaded to VRAM (960, 224) right after the atlas",
    },
    Buffer {
        image: Image::Prot(MENU_OVERLAY),
        start_va: 0x801E_F070,
        end_va: 0x801F_3818,
        what: "the overlay's uninitialised data (menu state, card handles, staging), \
               written at runtime in every capture with the overlay resident",
    },
    Buffer {
        image: Image::Prot(FIELD_OVERLAY),
        start_va: 0x801F_3488,
        end_va: 0x801F_36A0,
        what: "the field overlay's zero-filled globals ahead of its trailing tables (the tile \
               board's state at 0x801F35C4.. among them): zero in the file but for one word, and the \
               library captures with the overlay resident hold runtime writes across \
               0x801F3488..0x801F35A8",
    },
];

/// The first [`BUFFERS`] row `[start_va, end_va)` in `image` overlaps.
pub fn overlapping_buffer(image: Image, start_va: u32, end_va: u32) -> Option<&'static Buffer> {
    BUFFERS
        .iter()
        .find(|b| b.image == image && start_va < b.end_va && b.start_va < end_va)
}

/// The translation-owned spans of `image`, as `(start_va, end_va)`,
/// trimmed to the bytes `bytes` (the image loaded at `base`) still holds as
/// zero. A span starts four bytes past any non-zero byte, so a string
/// placed there never runs on from someone else's text, and starts and ends
/// 4-aligned.
pub fn translation_spans(image: Image, bytes: &[u8], base: u32) -> Vec<(u32, u32)> {
    let spans: Vec<(u32, u32)> = REGIONS
        .iter()
        .filter(|r| r.image == image && r.owner == Owner::Translation)
        .map(|r| (r.start_va, r.end_va))
        .collect();
    zero_spans(bytes, base, &spans)
}

/// The parts of `spans` (`(start_va, end_va)`) that `bytes` (loaded at
/// `base`) holds as zero, 4-aligned, each starting four bytes past any
/// non-zero byte - the room a string may be placed in without touching
/// anything already written.
pub fn zero_spans(bytes: &[u8], base: u32, spans: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for &(sv, ev) in spans {
        let (Some(s), Some(e)) = (
            sv.checked_sub(base).map(|d| d as usize),
            ev.checked_sub(base).map(|d| d as usize),
        ) else {
            continue;
        };
        let e = e.min(bytes.len());
        let mut i = s;
        while i < e {
            if bytes[i] != 0 {
                i += 1;
                continue;
            }
            let mut j = i;
            while j < e && bytes[j] == 0 {
                j += 1;
            }
            // Leave a zero after a preceding non-zero byte (its terminator
            // may be the one this run starts with).
            let start = if i > 0 && bytes[i - 1] != 0 {
                (i + 4) & !3
            } else {
                (i + 3) & !3
            };
            let end = j & !3;
            if start < end {
                out.push((base + start as u32, base + end as u32));
            }
            i = j;
        }
    }
    out
}

/// Every region of `image`.
pub fn regions_of(image: Image) -> impl Iterator<Item = &'static Region> {
    REGIONS.iter().filter(move |r| r.image == image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_do_not_overlap() {
        for (i, a) in REGIONS.iter().enumerate() {
            for b in &REGIONS[i + 1..] {
                assert!(
                    a.image != b.image || a.end_va <= b.start_va || b.end_va <= a.start_va,
                    "{a:?} overlaps {b:?}"
                );
            }
        }
    }

    #[test]
    fn no_region_overlaps_a_runtime_buffer() {
        for r in REGIONS {
            let hit = overlapping_buffer(r.image, r.start_va, r.end_va);
            assert!(hit.is_none(), "{r:?} overlaps {hit:?}");
        }
    }

    #[test]
    fn no_region_overlaps_dispatch_reached_code() {
        for r in REGIONS {
            let hit = overlapping_dispatch(r.image, r.start_va, r.end_va);
            assert!(hit.is_none(), "{r:?} overlaps {hit:?}");
        }
        // The layout that put Fury Bloom over the Point Card strike.
        assert!(overlapping_dispatch(Image::Scus, 0x8004_209C, 0x8004_21A0).is_some());
    }

    #[test]
    fn overlap_check_sees_the_old_menu_layout() {
        // The two spans `--seru-trade` / `--show-super-arts` once used, inside
        // the card buffers; the translation region is clear of every buffer.
        let menu = Image::Prot(MENU_OVERLAY);
        assert!(overlapping_buffer(menu, 0x801E_74E0, 0x801E_83E0).is_some());
        assert!(overlapping_buffer(menu, 0x801E_65F4, 0x801E_6B43).is_some());
        assert!(overlapping_buffer(menu, 0x801E_D340, 0x801E_E120).is_none());
    }

    #[test]
    fn spans_skip_written_bytes() {
        let base = 0x801C_E818;
        let r = REGIONS
            .iter()
            .find(|r| r.owner == Owner::Translation)
            .unwrap();
        let mut img = vec![0u8; (r.end_va - base) as usize + 16];
        let whole = translation_spans(r.image, &img, base);
        assert_eq!(whole, vec![(r.start_va, r.end_va)]);
        // Something already written 0x10 bytes in: the span resumes past it.
        let at = (r.start_va - base) as usize + 0x10;
        img[at..at + 3].copy_from_slice(b"abc");
        let split = translation_spans(r.image, &img, base);
        assert_eq!(split[0], (r.start_va, r.start_va + 0x10));
        assert_eq!(split[1].0, r.start_va + 0x14);
    }
}

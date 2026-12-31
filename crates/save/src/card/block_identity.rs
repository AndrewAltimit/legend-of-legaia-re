//! What makes an SC block read as a Legaia save in the BIOS card manager:
//! the directory filename, the Shift-JIS title with its slot digits and the
//! per-slot portrait icon.

use super::*;
use anyhow::{Result, bail};

/// Offset of the Shift-JIS save title inside an SC block.
pub const RETAIL_TITLE_OFFSET: usize = 0x04;

/// Offsets **within the title** of the two save-number digits' low bytes.
/// The digits are full-width, so only the low byte of each 2-byte character
/// varies.
///
/// PORT: FUN_801e1934 (`0x801E19E4..0x801E19E8`)
pub const RETAIL_TITLE_DIGIT_OFFSETS: [usize; 2] = [0x23, 0x25];

/// Offsets **within the title** of the play-time digits' low bytes: hours
/// tens / units, then minutes tens / units, of `Time HH:MM` - the title's
/// second half. Retail's titles carry the block's own play clock there
/// (hours `clock / 216000`, minutes `clock / 3600 % 60`), read off real
/// cards; the menu overlay keeps the template live at `0x801E4FC8` and the
/// composer copies `0x40` bytes of it (`FUN_8003D26C` with `a2 = 2`).
pub const RETAIL_TITLE_TIME_DIGIT_OFFSETS: [usize; 4] = [0x35, 0x37, 0x3B, 0x3D];

/// Bytes of the title template the composer copies into the block
/// (`FUN_8003D26C(0x80084144, 0x801E4FC8, 2)`: two 32-byte strides).
pub const RETAIL_TITLE_TEMPLATE_LEN: usize = 0x40;

/// Low byte of the Shift-JIS full-width digit zero. A title digit is
/// `SAVE_TITLE_DIGIT_BASE + digit`, which is what makes the BIOS render it
/// as a full-width numeral.
pub const SAVE_TITLE_DIGIT_BASE: u8 = 0x4F;

/// Offset of the 16-entry icon palette (32 bytes, u16 LE BGR555).
pub const RETAIL_ICON_CLUT_OFFSET: usize = 0x60;

/// Offsets of the three 128-byte icon frame slots.
///
/// Retail writes the **same** tile into all three even though the header
/// declares a single frame - three `StoreImage` calls on one rect.
///
/// PORT: FUN_801e1934 (`0x801E1B30..0x801E1B68`)
pub const RETAIL_ICON_FRAME_OFFSETS: [usize; 3] = [0x80, 0x100, 0x180];

/// Bytes in one icon frame (16x16 @ 4bpp).
pub const RETAIL_ICON_FRAME_BYTES: usize = 128;

/// Bytes in the icon palette.
pub const RETAIL_ICON_CLUT_BYTES: usize = 32;

/// Filename prefix retail gives a Legaia save on a USA disc. The **slot
/// number is the suffix**: save number `n` is written as file
/// `BASCUS-94254PRO-<n-1>`, zero-padded to two digits.
///
/// The separator is a hyphen. Verified two ways: the literal in the menu
/// overlay's data segment, and the directory frames of real cards.
pub const LEGAIA_SAVE_FILENAME_PREFIX: &str = "BASCUS-94254PRO-";

/// The Japanese build's prefix (SCPS-10059). Retail's directory walk
/// accepts it beside [`LEGAIA_SAVE_FILENAME_PREFIX`] (the literal at
/// `0x801EF054`), and the preview marks such a block "Old Filename".
pub const LEGAIA_SAVE_FILENAME_PREFIX_JP: &str = "BISCPS-10059PRO-";

/// Bytes of the region prefix before the two save-number digits.
const FILENAME_PREFIX_LEN: usize = LEGAIA_SAVE_FILENAME_PREFIX.len();

/// The file names one release of the game uses: the prefix it writes, and the
/// one other prefix its save screen reads and marks "Old Filename".
///
/// Each release's menu overlay holds the prefix twice for the composer and
/// the walk, and the second prefix once (USA PROT 0899 file `0x2080C` /
/// `0x20824` / `0x2083C`; the European discs' own copies of the same three
/// literals name `BESCES-0194x`, with the French prefix as the second on all
/// four). So a console lists no save of another continent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveNaming {
    /// The prefix this release writes.
    pub own: &'static str,
    /// The other prefix its directory walk takes, captioned "Old Filename".
    /// On the French disc it is the release's own, so that disc puts the
    /// caption on every save.
    pub old: &'static str,
}

impl SaveNaming {
    /// The USA release (`SCUS-94254`).
    pub const USA: Self = Self {
        own: LEGAIA_SAVE_FILENAME_PREFIX,
        old: LEGAIA_SAVE_FILENAME_PREFIX_JP,
    };

    /// The names the release with product code `serial` (`SCES-01944`) uses.
    /// A release whose menu program has not been read gets the USA names.
    pub fn for_serial(serial: &str) -> Self {
        const FRENCH: &str = "BESCES-01944PRO-";
        let own = match serial {
            "SCES-01944" => FRENCH,
            "SCES-01945" => "BESCES-01945PRO-",
            "SCES-01946" => "BESCES-01946PRO-",
            "SCES-01947" => "BESCES-01947PRO-",
            _ => return Self::USA,
        };
        Self { own, old: FRENCH }
    }

    /// The directory-frame filename for save slot `slot` (0-based).
    pub fn filename(&self, slot: u32) -> String {
        format!("{}{:02}", self.own, slot.min(99))
    }

    /// Whether this release's own save screen lists the file `name`.
    pub fn lists(&self, name: &[u8]) -> bool {
        name.starts_with(self.own.as_bytes()) || name.starts_with(self.old.as_bytes())
    }
}

impl Default for SaveNaming {
    fn default() -> Self {
        Self::USA
    }
}

/// Ticks a second of the play clock in a block filed under `name`: 50 for a
/// European file, else 60.
///
/// The clock counts vsyncs, and each release's save screen divides it by its
/// own rate: hours are `clock / 216000` in the USA program and
/// `clock / 180000` in the European ones, minutes `clock / 3600` against
/// `clock / 3000` (the USA `0x801E0AC0..0x801E0B00` and the Spanish
/// `0x801E1C38..0x801E1C78`).
pub fn save_clock_hz(name: &[u8]) -> u32 {
    if name.starts_with(b"BE") {
        50
    } else {
        RETAIL_PLAY_COUNTER_HZ
    }
}

/// The save number a directory-frame filename names, or `None` when the
/// name is not a Legaia save's.
///
/// Retail's walk (`FUN_801E1208`) matches its release's two prefixes over 16
/// bytes, then reads the two bytes after it as ASCII digits; the second only
/// folds in when it is a digit. This takes **every** release's prefix
/// ([`names_a_legaia_save`]): the block is the same on all of them, and a
/// card may hold saves from a disc of another region.
pub fn legaia_save_number(name: &[u8]) -> Option<usize> {
    let n = FILENAME_PREFIX_LEN;
    if name.len() < n + 2 || !is_save_prefix(&name[..n]) {
        return None;
    }
    let hi = name[n].wrapping_sub(b'0');
    let lo = name[n + 1].wrapping_sub(b'0');
    Some(if lo < 10 {
        hi as usize * 10 + lo as usize
    } else {
        hi as usize
    })
}

/// Product codes the releases of the game file their saves under: USA, the
/// Japanese disc and its reissue, and the English, French, German, Italian
/// and Spanish discs of Europe.
const SAVE_PRODUCT_CODES: [&[u8]; 8] = [
    b"BASCUS-94254",
    b"BISCPS-10059",
    b"BISCPS-91246",
    b"BESCES-01752",
    b"BESCES-01944",
    b"BESCES-01945",
    b"BESCES-01946",
    b"BESCES-01947",
];

/// One of the game's product codes and `PRO-`. The code is compared whole:
/// another game may end its own names in `PRO-NN`, and a block taken for a
/// Legaia save is one the save screen offers to write over.
fn is_save_prefix(prefix: &[u8]) -> bool {
    prefix.get(12..16) == Some(b"PRO-") && SAVE_PRODUCT_CODES.contains(&&prefix[..12])
}

/// Whether a directory-frame filename is some region's Legaia save: the
/// sixteen-byte prefix every build uses, one of the releases' product codes
/// and `PRO-`. Another game's file on the same card is
/// not one, and its block read as a Legaia save is garbage. A raw single save
/// carries no name (`""`) and is taken on its contents alone.
pub fn names_a_legaia_save(name: &str) -> bool {
    name.is_empty() || is_save_prefix(name.as_bytes())
}

/// The USA release's directory-frame filename for save slot `slot` (0-based).
pub fn legaia_save_filename(slot: u32) -> String {
    SaveNaming::USA.filename(slot)
}

/// The two title digits for save slot `slot`.
///
/// The slot is displayed **1-based**, so slot `0` writes `"01"`.
///
/// PORT: FUN_801e1934 (`0x801E1974..0x801E19EC`)
pub fn save_title_digits(slot: u32) -> [u8; 2] {
    let n = slot.wrapping_add(1);
    [
        SAVE_TITLE_DIGIT_BASE.wrapping_add((n / 10) as u8),
        SAVE_TITLE_DIGIT_BASE.wrapping_add((n % 10) as u8),
    ]
}

/// The four play-time digits of a save title for a play clock of `ticks`
/// at `hz` a second ([`save_clock_hz`]): `HH:MM`, clamped at `99:59` as the
/// save screen's own time line clamps.
pub fn save_title_time_digits(ticks: u32, hz: u32) -> [u8; 4] {
    let minutes = ticks / (hz * 60);
    let (h, m) = if minutes / 60 > 99 {
        (99, 59)
    } else {
        (minutes / 60, minutes % 60)
    };
    [h / 10, h % 10, m / 10, m % 10].map(|d| SAVE_TITLE_DIGIT_BASE + d as u8)
}

/// Copy the save-title template into a block whose title region is empty:
/// a free block a save is claiming has no title, and the BIOS card browser
/// then lists the save nameless. The template is the menu overlay's own
/// (PROT 0899, `legaia_ui_formats::save_icon::title_template`); this crate
/// stays disc-free, so the caller supplies it.
/// [`write_retail_block_identity`] then patches its digits. A block that
/// already carries a title keeps it. Restamps the checksum.
pub fn write_retail_block_title(
    sc_block: &mut [u8],
    template: &[u8; RETAIL_TITLE_TEMPLATE_LEN],
) -> Result<()> {
    let end = RETAIL_TITLE_OFFSET + RETAIL_TITLE_TEMPLATE_LEN;
    if sc_block.len() < end {
        bail!("SC block too small for its title");
    }
    if sc_block[RETAIL_TITLE_OFFSET..RETAIL_ICON_CLUT_OFFSET]
        .iter()
        .all(|&b| b == 0)
    {
        sc_block[RETAIL_TITLE_OFFSET..end].copy_from_slice(template);
        restamp_sc_block_checksum(sc_block);
    }
    Ok(())
}

/// The per-slot portrait a save block carries as its memory-card icon.
///
/// Source it from the disc's portrait sheet
/// (`legaia_ui_formats::save_icon::SaveIconSheet::tile_block_pixels` +
/// `tile_clut_bytes` for the same slot); this crate stays disc-free, so the
/// caller supplies the bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetailBlockIcon {
    /// 16-entry palette, little-endian BGR555.
    pub clut: [u8; RETAIL_ICON_CLUT_BYTES],
    /// 16x16 @ 4bpp pixels in contiguous save-block layout.
    pub pixels: [u8; RETAIL_ICON_FRAME_BYTES],
}

/// Stamp the block-identity fields retail's composer writes and a payload
/// writer cannot derive: the four-byte header, the save-number digits in the
/// title, and the slot's icon.
///
/// `icon = None` leaves the icon region as found - correct when re-saving
/// over a block that already carries one, wrong for a previously-free block,
/// which is why the caller should supply it whenever it has the disc.
///
/// The title digits are only patched when the block already carries a title
/// (a non-zero byte in the title region): stamping two digits into an
/// otherwise-empty title would produce a name that is two numerals and
/// nothing else.
///
/// `hz` is the block's play-clock rate ([`save_clock_hz`] of its file name),
/// for the time in the title.
///
/// PORT: FUN_801e1934
pub fn write_retail_block_identity(
    sc_block: &mut [u8],
    slot: u32,
    hz: u32,
    icon: Option<&RetailBlockIcon>,
) -> Result<()> {
    if sc_block.len() < RETAIL_GAME_DATA_OFFSET {
        bail!(
            "SC block too small for its header: {} bytes, need {RETAIL_GAME_DATA_OFFSET}",
            sc_block.len()
        );
    }
    sc_block[..SAVE_BLOCK_HEADER.len()].copy_from_slice(&SAVE_BLOCK_HEADER);

    let clock = sc_block
        .get(RETAIL_PLAY_COUNTER_OFFSET..RETAIL_PLAY_COUNTER_OFFSET + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let title = &mut sc_block[RETAIL_TITLE_OFFSET..RETAIL_ICON_CLUT_OFFSET];
    if title.iter().any(|&b| b != 0) {
        let digits = save_title_digits(slot);
        for (off, d) in RETAIL_TITLE_DIGIT_OFFSETS.iter().zip(digits.iter()) {
            if let Some(slot_byte) = title.get_mut(*off) {
                *slot_byte = *d;
            }
        }
        if let Some(clock) = clock {
            for (off, d) in RETAIL_TITLE_TIME_DIGIT_OFFSETS
                .iter()
                .zip(save_title_time_digits(clock, hz))
            {
                title[*off] = d;
            }
        }
    }
    // The save number in the save summary (`sb v1,0x2a(s6)` at
    // `0x801E19AC`) - the slot the load screen's preview files it under.
    if let Some(b) = sc_block.get_mut(RETAIL_SUMMARY_SLOT_OFFSET) {
        *b = slot.min(u32::from(u8::MAX)) as u8;
    }

    if let Some(icon) = icon {
        sc_block[RETAIL_ICON_CLUT_OFFSET..RETAIL_ICON_CLUT_OFFSET + RETAIL_ICON_CLUT_BYTES]
            .copy_from_slice(&icon.clut);
        for off in RETAIL_ICON_FRAME_OFFSETS {
            sc_block[off..off + RETAIL_ICON_FRAME_BYTES].copy_from_slice(&icon.pixels);
        }
    }
    // The header, the title digits and the portrait all sit inside the
    // summed range (the sum starts at the `SC` magic), and retail's composer
    // sums the staging block only after every one of them is in place
    // (`0x801e1be0`). Restamp here so an identity written after the payload
    // does not leave a block the loader refuses as "Damaged data.".
    restamp_sc_block_checksum(sc_block);
    Ok(())
}

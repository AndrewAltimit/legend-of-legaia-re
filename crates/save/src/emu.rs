//! Emulator save-container normalization.
//!
//! Players export memory-card saves from their emulator or card tool in a
//! handful of containers. This module detects the container **by its
//! content** (magic, header and size, never the file extension), exposes the
//! SC save blocks inside it (read and in-place write), and preserves the
//! container verbatim so a round-trip with no edits is **byte-identical** -
//! the baseline contract for "import your retail save, play, export it back".
//! [`convert`] re-wraps a card or one save in another container.
//!
//! Whole-card containers (fifteen blocks plus the directory):
//!
//! - **Raw 128 KiB card image** - `MC` magic at offset 0. What ePSXe
//!   (`.mcr`), DuckStation and PCSX-Redux (`.mcd`), Mednafen and Beetle
//!   (`.mcr`), RetroArch (`.srm`) and the `.mc` / `.ps` / `.ddf` / `.mem`
//!   tools write. The canonical layout [`crate::card`] walks.
//! - **DexDrive** (`.gme`) - `123-456-STD` header, raw card at `+0xF40`.
//! - **VGS / Bleem!** (`.vgs`, some `.mem`) - `VgsM` header, raw card at
//!   `+0x40`.
//! - **PSP / Vita** (`.vmp`) - `\0PMV` header, raw card at `+0x80`. Signed:
//!   read only ([`Format::is_signed`]).
//!
//! Single-save containers (one save, its block(s) addressed as block 1):
//!
//! - **PSXGameEdit / Memory Juggler** (`.mcs`, `.ps1`) - the save's 128-byte
//!   directory frame, then its blocks.
//! - **Action Replay / GameShark / Xploder / Datel** (`.psx`, `.mcb`,
//!   `.mcx`, `.pda`) - a 54-byte header (20-byte file name, then the title),
//!   then the blocks.
//! - **PS3** (`.psv`) - `\0VSP` header, blocks at `+0x84`. Signed: read only.
//! - **Raw save** - the blocks alone, `SC` magic at offset 0; the container
//!   carries no file name.
//!
//! The signed containers are read and never written: their header holds a
//! keyed hash over the payload that this crate does not produce, so an
//! edited copy would be refused by the console that made it. [`detect`]
//! (what the hosts mount through, which write in place) refuses them;
//! [`detect_any`] accepts them for reading and conversion.
//!
//! A card image carries **two** checksums and an SC-block edit has to keep
//! both: the per-directory-frame XOR (frame byte `0x7F`), which block-byte
//! patches never touch, and the block's own additive word at `+0x1FFC`,
//! which every edit invalidates. The `write_retail_*` writers restamp the
//! latter for you ([`crate::card::restamp_sc_block_checksum`]); a caller
//! that pokes block bytes directly has to. Retail's loader compares it and
//! captions a stale block "Damaged data." - see
//! `docs/subsystems/save-screen.md`.

use anyhow::{Result, bail};

use crate::card::{self, BLOCK_SIZE, CARD_MAGIC, CARD_SIZE, DIR_FRAME_SIZE, SAVE_BLOCK_MAGIC};

pub mod convert;

/// DexDrive `.gme` header size - the raw card image follows it.
pub const DEXDRIVE_HEADER_SIZE: usize = 0xF40;
/// DexDrive `.gme` magic prefix.
pub const DEXDRIVE_MAGIC: &[u8] = b"123-456-STD";
/// VGS `.vgs` / `.mem` header size - the raw card image follows it.
pub const VGS_HEADER_SIZE: usize = 0x40;
/// VGS magic prefix.
pub const VGS_MAGIC: &[u8] = b"VgsM";
/// PSP / Vita `.vmp` header size - the raw card image follows it.
pub const VMP_HEADER_SIZE: usize = 0x80;
/// PSP / Vita `.vmp` magic prefix (signed container).
pub const VMP_MAGIC: &[u8] = b"\0PMV";
/// PS3 `.psv` magic prefix (signed container).
pub const PSV_MAGIC: &[u8] = b"\0VSP";
/// PS3 `.psv` header size - the save's blocks follow it.
pub const PSV_HEADER_SIZE: usize = 0x84;
/// Offset of the save's 20-byte file name inside a `.psv` header.
pub const PSV_NAME_OFFSET: usize = 0x64;
/// Action Replay family header size (`.psx` / `.mcb` / `.mcx` / `.pda`).
pub const ACTION_REPLAY_HEADER_SIZE: usize = 0x36;
/// Bytes of the Action Replay header that hold the save's file name.
pub const ACTION_REPLAY_NAME_LEN: usize = 0x15;

/// Detected save-container format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Raw 128 KiB memory-card image (`.mcr` / `.mcd` / `.srm` / `.mc` / ...).
    RawCard,
    /// DexDrive `.gme` (raw card at [`DEXDRIVE_HEADER_SIZE`]).
    DexDrive,
    /// VGS `.vgs` / `.mem` (raw card at [`VGS_HEADER_SIZE`]).
    Vgs,
    /// PSP / Vita `.vmp` (raw card at [`VMP_HEADER_SIZE`]); signed.
    Vmp,
    /// Single-save `.mcs` / `.ps1` (directory frame + block data at `+0x80`).
    Mcs,
    /// Single-save Action Replay family (`.psx` / `.mcb` / `.mcx` / `.pda`).
    ActionReplay,
    /// Single-save PS3 `.psv`; signed.
    Psv,
    /// A save's blocks with no header at all.
    RawSave,
}

impl Format {
    /// Every format, whole-card containers first.
    pub const ALL: [Format; 8] = [
        Format::RawCard,
        Format::DexDrive,
        Format::Vgs,
        Format::Vmp,
        Format::Mcs,
        Format::ActionReplay,
        Format::Psv,
        Format::RawSave,
    ];

    /// Stable lowercase label for UI/JSON use; also the file extension a
    /// written file takes.
    pub fn label(self) -> &'static str {
        match self {
            Format::RawCard => "mcr",
            Format::DexDrive => "gme",
            Format::Vgs => "vgs",
            Format::Vmp => "vmp",
            Format::Mcs => "mcs",
            Format::ActionReplay => "psx",
            Format::Psv => "psv",
            Format::RawSave => "raw",
        }
    }

    /// The format a [`Self::label`] names.
    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.label() == label)
    }

    /// A human name for the format, with the tools that write it.
    pub fn description(self) -> &'static str {
        match self {
            Format::RawCard => {
                "Raw memory card (.mcr / .mcd / .srm / .mc): ePSXe, DuckStation, PCSX-Redux, Mednafen, RetroArch"
            }
            Format::DexDrive => "DexDrive card (.gme)",
            Format::Vgs => "VGS / Bleem! card (.vgs / .mem)",
            Format::Vmp => "PSP / Vita card (.vmp)",
            Format::Mcs => "Single save (.mcs / .ps1): PSXGameEdit, Memory Juggler, MemcardRex",
            Format::ActionReplay => {
                "Single save (.psx / .mcb / .mcx / .pda): Action Replay, GameShark, Xploder, Datel"
            }
            Format::Psv => "PS3 single save (.psv)",
            Format::RawSave => "Raw single save (blocks only, no header)",
        }
    }

    /// `true` for a whole-card container (fifteen blocks plus directory).
    pub fn is_card(self) -> bool {
        matches!(
            self,
            Format::RawCard | Format::DexDrive | Format::Vgs | Format::Vmp
        )
    }

    /// `true` for a container whose header signs the payload with a keyed
    /// hash this crate does not produce (`.vmp`, `.psv`): readable, never
    /// written.
    pub fn is_signed(self) -> bool {
        matches!(self, Format::Vmp | Format::Psv)
    }

    /// Byte offset of the raw card inside a whole-card container.
    fn card_base(self) -> usize {
        match self {
            Format::DexDrive => DEXDRIVE_HEADER_SIZE,
            Format::Vgs => VGS_HEADER_SIZE,
            Format::Vmp => VMP_HEADER_SIZE,
            _ => 0,
        }
    }

    /// Byte offset of block 1's data inside a single-save container.
    fn save_base(self) -> usize {
        match self {
            Format::Mcs => DIR_FRAME_SIZE,
            Format::ActionReplay => ACTION_REPLAY_HEADER_SIZE,
            Format::Psv => PSV_HEADER_SIZE,
            _ => 0,
        }
    }
}

/// One save visible in the container.
#[derive(Debug, Clone)]
pub struct SaveRef {
    /// Block index the save starts at (1..=15; `1` for a single save).
    pub block: u8,
    /// Product/region code from the directory frame or single-save header
    /// (e.g. `BASCUS-94254...`); empty for a [`Format::RawSave`].
    pub product_code: String,
    /// `true` when the block bytes start with the `SC` save magic.
    pub has_sc_magic: bool,
}

/// A detected container view over caller-owned bytes.
#[derive(Debug, Clone, Copy)]
pub struct CardView {
    /// The detected container format.
    pub format: Format,
    /// Byte offset of the raw card image inside a whole-card container
    /// (`0` for a raw card); unused for a single save.
    card_base: usize,
}

/// Detect the container format of `bytes` for reading **and** in-place
/// writing. Errors on unknown containers and on the signed `.psv` / `.vmp`
/// exports (see the module docs); [`detect_any`] reads those too.
pub fn detect(bytes: &[u8]) -> Result<CardView> {
    let view = detect_any(bytes)?;
    if view.format.is_signed() {
        bail!(
            ".{} saves are cryptographically signed - an edited copy would be rejected by \
             the console that made it. Convert it to a raw .mcr card or a .mcs save first.",
            view.format.label()
        );
    }
    Ok(view)
}

/// `true` when `bytes[at..]` holds whole save blocks opening with the `SC`
/// magic.
fn blocks_at(bytes: &[u8], at: usize) -> bool {
    bytes.len() >= at + BLOCK_SIZE
        && (bytes.len() - at).is_multiple_of(BLOCK_SIZE)
        && bytes[at..at + 2] == SAVE_BLOCK_MAGIC
}

/// Detect the container format of `bytes`, signed containers included. Read
/// a signed container only; write through [`convert`] into another format.
pub fn detect_any(bytes: &[u8]) -> Result<CardView> {
    let card_at =
        |base: usize| bytes.len() >= base + CARD_SIZE && bytes[base..base + 2] == CARD_MAGIC;
    let view = |format: Format| CardView {
        format,
        card_base: format.card_base(),
    };
    if card_at(0) {
        return Ok(view(Format::RawCard));
    }
    if bytes.starts_with(DEXDRIVE_MAGIC) && card_at(DEXDRIVE_HEADER_SIZE) {
        return Ok(view(Format::DexDrive));
    }
    if bytes.starts_with(VGS_MAGIC) && card_at(VGS_HEADER_SIZE) {
        return Ok(view(Format::Vgs));
    }
    if bytes.starts_with(VMP_MAGIC) && card_at(VMP_HEADER_SIZE) {
        return Ok(view(Format::Vmp));
    }
    if bytes.starts_with(PSV_MAGIC) {
        if blocks_at(bytes, PSV_HEADER_SIZE) {
            return Ok(view(Format::Psv));
        }
        bail!("a .psv header with no save blocks after it");
    }
    // Single saves differ in header length, and so in the size modulo a
    // block: 0x80 (.mcs), 0x36 (Action Replay), 0 (raw blocks).
    if blocks_at(bytes, DIR_FRAME_SIZE) {
        return Ok(view(Format::Mcs));
    }
    if blocks_at(bytes, ACTION_REPLAY_HEADER_SIZE) {
        return Ok(view(Format::ActionReplay));
    }
    if blocks_at(bytes, 0) {
        return Ok(view(Format::RawSave));
    }
    bail!(
        "unrecognised save container ({} bytes) - expected a memory card (.mcr / .mcd / .srm / \
         .gme / .vgs / .vmp) or a single save (.mcs / .ps1 / .psx / .mcb / .mcx / .pda / .psv)",
        bytes.len()
    )
}

/// Decode a NUL-terminated ASCII name field, `?` for anything unprintable.
fn ascii_field(field: &[u8]) -> String {
    field
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| {
            if (0x20..=0x7E).contains(&c) {
                c as char
            } else {
                '?'
            }
        })
        .collect()
}

impl SaveRef {
    /// Whether this is a Legaia save, not another game's on the same card.
    pub fn is_legaia(&self) -> bool {
        self.has_sc_magic && card::names_a_legaia_save(&self.product_code)
    }
}

impl CardView {
    /// Enumerate the saves the container holds. For a whole card this walks
    /// the card directory; a single-save container holds exactly one save.
    pub fn saves(&self, bytes: &[u8]) -> Result<Vec<SaveRef>> {
        if self.format.is_card() {
            let card = &bytes[self.card_base..];
            let saves = card::parse_card(card)?;
            return Ok(saves
                .iter()
                .map(|s| SaveRef {
                    block: s.block,
                    product_code: s.product_code.clone(),
                    has_sc_magic: card::read_block(card, s.block)
                        .map(|b| b[..2] == SAVE_BLOCK_MAGIC)
                        .unwrap_or(false),
                })
                .collect());
        }
        let base = self.format.save_base();
        Ok(vec![SaveRef {
            block: 1,
            product_code: self.single_save_name(bytes),
            has_sc_magic: bytes.get(base..base + 2) == Some(&SAVE_BLOCK_MAGIC[..]),
        }])
    }

    /// A single save's file name as its header carries it (empty for a
    /// [`Format::RawSave`] and for a whole card).
    pub fn single_save_name(&self, bytes: &[u8]) -> String {
        let field = match self.format {
            Format::Mcs => bytes.get(10..0x1E),
            Format::ActionReplay => bytes.get(..ACTION_REPLAY_NAME_LEN),
            Format::Psv => bytes.get(PSV_NAME_OFFSET..PSV_NAME_OFFSET + 20),
            _ => None,
        };
        field.map(ascii_field).unwrap_or_default()
    }

    /// Ticks a second of the play clock in the save opening at `block`
    /// ([`card::save_clock_hz`] of its file name, which a single save without
    /// a directory frame carries in its own header).
    pub fn save_clock_hz(&self, bytes: &[u8], block: u8) -> u32 {
        match self.dir_frame(bytes, block).and_then(|f| f.get(0x0A..)) {
            Some(name) => card::save_clock_hz(name),
            None => card::save_clock_hz(self.single_save_name(bytes).as_bytes()),
        }
    }

    /// The save in `block`'s SC block, its play time read at the rate of the
    /// disc that filed it. Every host reads a card save through this.
    pub fn read_save(&self, bytes: &[u8], block: u8) -> Result<crate::SaveFile> {
        let Some(sc) = self.sc_block(bytes, block) else {
            bail!("the container has no block {block}");
        };
        let hz = self.save_clock_hz(bytes, block);
        crate::SaveFile::from_retail_sc_block_at(sc, card::RETAIL_SC_PARTY_RECORDS, hz)
    }

    /// Byte offset of the raw card image inside a whole-card container.
    pub fn card_offset(&self) -> Option<usize> {
        self.format.is_card().then_some(self.card_base)
    }

    /// Byte range of save block `block`'s 8 KiB SC block inside the container.
    fn block_range(&self, len: usize, block: u8) -> Option<(usize, usize)> {
        let start = if self.format.is_card() {
            let i = block as usize;
            if i == 0 || i > card::DIR_FRAMES {
                return None;
            }
            self.card_base + BLOCK_SIZE * i
        } else {
            if block != 1 {
                return None;
            }
            self.format.save_base()
        };
        let end = start + BLOCK_SIZE;
        (end <= len).then_some((start, end))
    }

    /// The container byte offset at which save block `block`'s SC block
    /// starts.
    pub fn sc_block_offset(&self, len: usize, block: u8) -> Option<usize> {
        self.block_range(len, block).map(|(s, _)| s)
    }

    /// Borrow save block `block`'s 8 KiB SC block.
    pub fn sc_block<'a>(&self, bytes: &'a [u8], block: u8) -> Option<&'a [u8]> {
        let (s, e) = self.block_range(bytes.len(), block)?;
        Some(&bytes[s..e])
    }

    /// Mutably borrow save block `block`'s 8 KiB SC block for a targeted
    /// in-place patch. Everything outside the returned slice is preserved
    /// verbatim, so an untouched container round-trips byte-identical.
    pub fn sc_block_mut<'a>(&self, bytes: &'a mut [u8], block: u8) -> Option<&'a mut [u8]> {
        let (s, e) = self.block_range(bytes.len(), block)?;
        Some(&mut bytes[s..e])
    }

    /// Byte range of save block `block`'s 128-byte **directory frame** inside
    /// the container. The frame describes the block; the block holds the save.
    ///
    /// A `.mcs` is a single-save container: one frame at offset 0, always
    /// describing block 1. The other single-save containers carry no frame.
    fn dir_frame_range(&self, len: usize, block: u8) -> Option<(usize, usize)> {
        let start = if self.format.is_card() {
            let i = block as usize;
            if i == 0 || i > card::DIR_FRAMES {
                return None;
            }
            self.card_base + DIR_FRAME_SIZE * i
        } else if self.format == Format::Mcs && block == 1 {
            0
        } else {
            return None;
        };
        let end = start + DIR_FRAME_SIZE;
        (end <= len).then_some((start, end))
    }

    /// Borrow save block `block`'s directory frame.
    pub fn dir_frame<'a>(&self, bytes: &'a [u8], block: u8) -> Option<&'a [u8]> {
        let (s, e) = self.dir_frame_range(bytes.len(), block)?;
        Some(&bytes[s..e])
    }

    /// Mutably borrow save block `block`'s directory frame.
    ///
    /// Prefer [`Self::claim_block`] for the common case of marking a block as
    /// a save; reach for this only to read or patch a frame field directly.
    pub fn dir_frame_mut<'a>(&self, bytes: &'a mut [u8], block: u8) -> Option<&'a mut [u8]> {
        let (s, e) = self.dir_frame_range(bytes.len(), block)?;
        Some(&mut bytes[s..e])
    }

    /// `true` when `block`'s directory frame marks it as the **start** of an
    /// active save. Free blocks and mid-chain continuations of another save
    /// are not save starts.
    pub fn block_is_save_start(&self, bytes: &[u8], block: u8) -> bool {
        if !self.format.is_card() {
            // A single-save container holds exactly one save, at block 1.
            return block == 1;
        }
        self.dir_frame(bytes, block)
            .map(|f| u32::from_le_bytes([f[0], f[1], f[2], f[3]]) == card::state::FIRST_BLOCK)
            .unwrap_or(false)
    }

    /// Claim `block` as a complete single-block save, stamping its directory
    /// frame so a card browser lists it under `product_code`.
    ///
    /// Writes the frame only - the caller owns the block payload (see
    /// [`Self::sc_block_mut`]). This is the targeted counterpart to
    /// [`card::write_block`], which allocates the *lowest* free block rather
    /// than a chosen one, and unlike that path it works on any container
    /// format rather than a bare card image.
    ///
    /// # Errors
    ///
    /// Fails when the container has no frame for `block`.
    pub fn claim_block(&self, bytes: &mut [u8], block: u8, product_code: &str) -> Result<()> {
        let Some(frame) = self.dir_frame_mut(bytes, block) else {
            bail!("container has no directory frame for block {block}");
        };
        card::encode_dir_frame(
            frame,
            card::state::FIRST_BLOCK,
            // One block's worth of bytes - the frame's size field is
            // block-aligned, same as [`card::write_block`] records for a
            // one-block chain. The chain ends here.
            Some(BLOCK_SIZE as u32),
            0xFFFF,
            product_code,
        );
        Ok(())
    }
}

/// A memory-card image **mounted** in a host's card port.
///
/// One type, both hosts. The native window mounts a file into port 2 and the
/// browser page holds imported images in its rack; they used to carry two
/// near-identical structs that drifted - only one cached the detected view,
/// only the other tracked a dirty bit, and each derived the preview grid its
/// own way.
///
/// The container bytes are held **verbatim**, in whatever container they
/// arrived in - a raw `.mcr` / `.mcd`, a DexDrive `.gme`, a single-save
/// `.mcs` or any other unsigned [`Format`] - and every block address goes through the [`CardView`] detected
/// for them, so a wrapper header costs the hosts no code.
#[derive(Debug, Clone)]
pub struct MountedCard {
    /// The container bytes exactly as they arrived, plus any in-place SC-block
    /// writes. Never re-encoded.
    pub bytes: Vec<u8>,
    /// Display label: the image's own file or save name.
    pub label: String,
    /// Detected container view - block and directory-frame addressing.
    pub view: CardView,
    /// `true` once a save has written into this card and the host has not
    /// exported it since.
    pub dirty: bool,
    /// The file this card was mounted from, when it was mounted from one
    /// ([`Self::open`]). [`Self::persist`] writes the card back here; a card
    /// mounted from bytes (an upload, a fixture) has none and its host
    /// exports it instead.
    pub path: Option<std::path::PathBuf>,
    /// The file names of the disc that plays with this card
    /// ([`Self::name_for`]): which saves it lists first, and which it marks
    /// "Old Filename".
    pub naming: card::SaveNaming,
}

impl MountedCard {
    /// Mount bytes a host already holds (an upload, a fetch, a test fixture).
    ///
    /// Errors when the bytes are not a container [`detect`] recognises, and
    /// that failure is the point: an *unmounted* port reads empty, so a wrong
    /// file mounted quietly would present as a card with nothing on it rather
    /// than as the mistake it is.
    pub fn from_bytes(bytes: Vec<u8>, label: impl Into<String>) -> Result<Self> {
        let view = detect(&bytes)?;
        Ok(Self {
            bytes,
            label: label.into(),
            view,
            dirty: false,
            path: None,
            naming: card::SaveNaming::USA,
        })
    }

    /// Read the card the way the release with product code `serial` does.
    pub fn name_for(&mut self, serial: &str) {
        self.naming = card::SaveNaming::for_serial(serial);
    }

    /// Mount the container at `path`, labelled with its file name.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(path: &std::path::Path) -> Result<Self> {
        use anyhow::Context;
        let bytes = std::fs::read(path)
            .with_context(|| format!("read memory-card image {}", path.display()))?;
        let label = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("MEMORY CARD")
            .to_string();
        let mut card = Self::from_bytes(bytes, label)
            .with_context(|| format!("mount memory-card image {}", path.display()))?;
        card.path = Some(path.to_path_buf());
        Ok(card)
    }

    /// Take up what another program (a second game window, the save editor,
    /// an emulator) has written to this card's file since it was mounted.
    /// `true` when the card changed.
    ///
    /// A host calls it before it shows the card and before it writes a save:
    /// [`Self::persist`] writes the whole image, so saving over an older copy
    /// would drop every save made elsewhere. A dirty card (its last write
    /// failed) is kept as it is, and so is the card when its file is gone or
    /// no longer mounts.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn refresh(&mut self) -> bool {
        let Some(path) = self.path.as_ref().filter(|_| !self.dirty) else {
            return false;
        };
        let Ok(bytes) = std::fs::read(path) else {
            return false;
        };
        if bytes == self.bytes {
            return false;
        }
        let Ok(view) = detect(&bytes) else {
            return false;
        };
        self.bytes = bytes;
        self.view = view;
        true
    }

    /// Write a dirty card back to the file it was mounted from, and clear
    /// the dirty bit. A clean card, or one with no [`Self::path`], writes
    /// nothing and returns `Ok(false)`.
    ///
    /// The bytes are the container exactly as mounted plus the in-place block
    /// writes, never re-encoded, so every save the card held before is still
    /// there byte for byte.
    ///
    /// The file's directory is created when missing: a first save on a fresh
    /// install has a card path under a save directory nothing has made yet,
    /// and refusing it there failed every save until the player created the
    /// directory by hand. The image is written beside the file and renamed
    /// over it, so a write cut short leaves the previous card - every other
    /// save on it - intact instead of a truncated image.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn persist(&mut self) -> Result<bool> {
        use anyhow::Context;
        let Some(path) = self.path.as_ref().filter(|_| self.dirty) else {
            return Ok(false);
        };
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("create memory-card directory {}", dir.display()))?;
        }
        let mut staging = path.as_os_str().to_owned();
        staging.push(".tmp");
        let staging = std::path::PathBuf::from(staging);
        std::fs::write(&staging, &self.bytes)
            .and_then(|()| std::fs::rename(&staging, path))
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&staging);
            })
            .with_context(|| format!("write memory-card image {}", path.display()))?;
        self.dirty = false;
        Ok(true)
    }

    /// The save in grid `cell`, or `None` when the block holds none.
    ///
    /// Grid cell `i` is card block `i + 1`: block 0 is the card directory and
    /// is never a save. A block whose frame does not mark it as a chain
    /// *start* holds nothing of its own - a mid-chain continuation belongs to
    /// the save that opened the chain. A block whose first character record
    /// is all zero holds no party and is no save either: the browser host
    /// refused one at load while the native window resumed it into a
    /// party-less world, so the rule lives here, under both.
    pub fn save_at(&self, cell: u8) -> Option<(crate::SaveFile, crate::SaveResume)> {
        let block = cell.checked_add(1)?;
        let sc = self.sc_block(block)?;
        let sf = self.view.read_save(&self.bytes, block).ok()?;
        if sf.party.members.is_empty() {
            return None;
        }
        Some((sf, crate::SaveResume::from_retail_sc_block(sc)))
    }

    /// The save number `block`'s file carries in its filename, when the block
    /// opens a chain filed under a Legaia save name.
    pub fn save_number_of_block(&self, block: u8) -> Option<usize> {
        if !self.block_is_save_start(block) {
            return None;
        }
        card::legaia_save_number(self.file_name(block))
    }

    /// The filename bytes in `block`'s directory frame, empty when the
    /// container has none.
    pub fn file_name(&self, block: u8) -> &[u8] {
        self.dir_frame(block)
            .and_then(|f| f.get(0x0A..))
            .unwrap_or(&[])
    }

    /// Give the file opening at `block` the name `name`, as retail does when
    /// it saves over a file with the old prefix (it erases that one and
    /// creates the new). `false`, and no change, when another file on the
    /// card has the name already or the block opens no save.
    pub fn rename_save(&mut self, block: u8, name: &str) -> bool {
        let taken = (1..=card::DIR_FRAMES as u8)
            .filter(|&b| b != block && self.block_is_save_start(b))
            .any(|b| {
                self.file_name(b)
                    .strip_prefix(name.as_bytes())
                    .is_some_and(|rest| rest.first() == Some(&0))
            });
        if taken || !self.block_is_save_start(block) {
            return false;
        }
        let Some(frame) = self.view.dir_frame_mut(&mut self.bytes, block) else {
            return false;
        };
        card::rename_dir_frame(frame, name);
        self.dirty = true;
        true
    }

    /// The block holding save number `n`, by filename.
    ///
    /// The load grid places a save by the number its **filename** carries,
    /// not by the block the BIOS put the file in: retail's directory walk
    /// (`FUN_801E1208`) stamps the slot the name's two digits name, and the
    /// load opens the file by that name. A card that saved out of order -
    /// any real one - holds `-03` in block 2. When two files name the same
    /// number the later block wins, as the walk's later stamp does - among
    /// the files this disc's own walk takes ([`card::SaveNaming::lists`]); a
    /// file of another region answers only when none of those has the number.
    pub fn block_of_save_number(&self, n: usize) -> Option<u8> {
        let filed = || {
            (1..=card::DIR_FRAMES as u8)
                .rev()
                .filter(|&b| self.save_number_of_block(b) == Some(n))
        };
        filed()
            .find(|&b| self.naming.lists(self.file_name(b)))
            .or_else(|| filed().next())
    }

    /// The save filed under number `n` ([`Self::block_of_save_number`]), read
    /// as [`Self::save_at`] reads a block.
    pub fn save_numbered(&self, n: usize) -> Option<(crate::SaveFile, crate::SaveResume)> {
        self.save_at(self.block_of_save_number(n)?.checked_sub(1)?)
    }

    /// The block a new save would be created in: the lowest block whose
    /// directory frame is free (state `0xA0..=0xAF`, a deleted file
    /// included), as the BIOS allocates a new file. `None` on a full card.
    pub fn first_free_block(&self) -> Option<u8> {
        (1..=card::DIR_FRAMES as u8).find(|&b| {
            self.dir_frame(b)
                .and_then(|f| f.first())
                .is_some_and(|&s| s & 0xF0 == 0xA0)
        })
    }

    /// Erase the single-block save opening at `block`: its directory frame
    /// is marked deleted (`0xA1`, which [`Self::first_free_block`] counts as
    /// free, as the BIOS's own delete leaves it) with its checksum
    /// restamped, and the card is marked dirty. The block's bytes stay, as
    /// the BIOS leaves them; nothing lists the save any more.
    ///
    /// # Errors
    ///
    /// Fails when `block` does not open a save.
    pub fn erase_save_block(&mut self, block: u8) -> Result<()> {
        if !self.block_is_save_start(block) {
            bail!("block {block} does not open a save");
        }
        let Some(frame) = self.view.dir_frame_mut(&mut self.bytes, block) else {
            bail!("no directory frame for block {block}");
        };
        frame[..4].copy_from_slice(&0xA1u32.to_le_bytes());
        frame[0x7F] = frame[..0x7F].iter().fold(0u8, |acc, &b| acc ^ b);
        self.dirty = true;
        Ok(())
    }

    /// This card's SC block `block`, when the block opens a save chain.
    pub fn sc_block(&self, block: u8) -> Option<&[u8]> {
        self.view
            .block_is_save_start(&self.bytes, block)
            .then(|| self.view.sc_block(&self.bytes, block))
            .flatten()
    }

    /// Does `block` open a save chain?
    pub fn block_is_save_start(&self, block: u8) -> bool {
        self.view.block_is_save_start(&self.bytes, block)
    }

    /// This card's directory frame for `block`.
    pub fn dir_frame(&self, block: u8) -> Option<&[u8]> {
        self.view.dir_frame(&self.bytes, block)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_card() -> Vec<u8> {
        let mut buf = vec![0u8; CARD_SIZE];
        buf[..2].copy_from_slice(&CARD_MAGIC);
        // One active save in block 1.
        let f = DIR_FRAME_SIZE;
        buf[f..f + 4].copy_from_slice(&card::state::FIRST_BLOCK.to_le_bytes());
        buf[f + 8..f + 10].copy_from_slice(&0xFFFFu16.to_le_bytes());
        buf[f + 10..f + 22].copy_from_slice(b"BASCUS-94254");
        let b = BLOCK_SIZE;
        buf[b..b + 2].copy_from_slice(&SAVE_BLOCK_MAGIC);
        buf
    }

    /// A save is found by the number its filename carries, not by its block:
    /// a card that saved `-03` first holds it in block 1. Deleted frames
    /// (`0xA1`) count as free for a new file.
    #[test]
    fn saves_are_addressed_by_filename_number() {
        let mut buf = raw_card();
        let f = DIR_FRAME_SIZE;
        buf[f + 10..f + 28].copy_from_slice(b"BASCUS-94254PRO-03");
        for blk in 2..=15usize {
            buf[f * blk] = if blk == 2 { 0xA1 } else { 0xA0 };
        }
        let card = MountedCard::from_bytes(buf, "t").unwrap();
        assert_eq!(card.save_number_of_block(1), Some(3));
        assert_eq!(card.block_of_save_number(3), Some(1));
        assert_eq!(card.block_of_save_number(0), None);
        assert_eq!(card.first_free_block(), Some(2));
        assert_eq!(card::legaia_save_number(b"BISCPS-10059PRO-1x"), Some(1));
        assert_eq!(card::legaia_save_number(b"BASCUS-94221FFTA00"), None);
    }

    /// A European save's play time is read at 50 ticks a second out of every
    /// container, the Action Replay ones too, whose name is in the header.
    #[test]
    fn a_european_save_keeps_its_play_time_in_every_container() {
        let mut sc = vec![0u8; BLOCK_SIZE];
        sc[..2].copy_from_slice(&SAVE_BLOCK_MAGIC);
        let at = card::RETAIL_PLAY_COUNTER_OFFSET;
        sc[at..at + 4].copy_from_slice(&(3600u32 * 50).to_le_bytes());
        let name = b"BESCES-01945PRO-02";
        let mut on_card = raw_card();
        on_card[DIR_FRAME_SIZE + 10..DIR_FRAME_SIZE + 28].copy_from_slice(name);
        on_card[BLOCK_SIZE..2 * BLOCK_SIZE].copy_from_slice(&sc);
        let mut replay = vec![0u8; ACTION_REPLAY_HEADER_SIZE];
        replay[..name.len()].copy_from_slice(name);
        replay.extend_from_slice(&sc);
        for (bytes, format) in [(on_card, Format::RawCard), (replay, Format::ActionReplay)] {
            let view = detect(&bytes).unwrap();
            assert_eq!(view.format, format);
            let sf = view.read_save(&bytes, 1).unwrap();
            assert_eq!(sf.ext_v2.play_time_seconds, 3600, "{format:?}");
        }
        // No name at all: the USA rate.
        assert_eq!(detect(&sc).unwrap().save_clock_hz(&sc, 1), 60);
    }

    /// An erased save leaves the listing and frees its block, dirtying the
    /// card; a free block cannot be erased.
    #[test]
    fn erasing_a_save_frees_its_block() {
        let mut card = MountedCard::from_bytes(raw_card(), "t").unwrap();
        assert!(card.block_is_save_start(1));
        card.erase_save_block(1).unwrap();
        assert!(card.dirty);
        assert!(!card.block_is_save_start(1));
        assert_eq!(card.first_free_block(), Some(1));
        let f = card.dir_frame(1).unwrap();
        assert_eq!(f[0x7F], f[..0x7F].iter().fold(0u8, |a, &b| a ^ b));
        assert!(card.erase_save_block(1).is_err());
    }

    /// `persist` writes a dirty card back to the file it was opened from,
    /// and a clean card (or one mounted from bytes) writes nothing.
    #[test]
    fn persist_writes_a_dirty_card_back_to_its_file() {
        let dir = std::env::temp_dir().join(format!("legaia-card-persist-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("card.mcr");
        std::fs::write(&path, raw_card()).unwrap();
        let mut card = MountedCard::open(&path).unwrap();
        assert_eq!(card.path.as_deref(), Some(path.as_path()));
        assert!(!card.persist().unwrap(), "a clean card writes nothing");
        let b = BLOCK_SIZE;
        card.bytes[b + 0x100] = 0xAB;
        card.dirty = true;
        assert!(card.persist().unwrap());
        assert!(!card.dirty);
        assert_eq!(std::fs::read(&path).unwrap()[b + 0x100], 0xAB);
        let mut loose = MountedCard::from_bytes(raw_card(), "upload").unwrap();
        loose.dirty = true;
        assert!(!loose.persist().unwrap(), "no file to write back to");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two mounts of one file: a save made through one is still there after
    /// the other saves, and a file that went away or broke changes nothing.
    #[test]
    fn refresh_takes_up_what_another_program_wrote() {
        let dir = std::env::temp_dir().join(format!("legaia-card-refresh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("card.mcr");
        std::fs::write(&path, raw_card()).unwrap();
        let mut here = MountedCard::open(&path).unwrap();
        let mut there = MountedCard::open(&path).unwrap();
        there.bytes[BLOCK_SIZE * 3] = 0x33;
        there.dirty = true;
        there.persist().unwrap();
        assert!(here.refresh(), "the other mount's write is taken up");
        assert!(!here.refresh(), "and only once");
        here.bytes[BLOCK_SIZE * 2] = 0x22;
        here.dirty = true;
        assert!(!here.refresh(), "unwritten saves are never replaced");
        here.persist().unwrap();
        let disk = std::fs::read(&path).unwrap();
        assert_eq!(
            (disk[BLOCK_SIZE * 2], disk[BLOCK_SIZE * 3]),
            (0x22, 0x33),
            "both saves are on the card"
        );
        std::fs::write(&path, b"not a card").unwrap();
        assert!(!here.refresh());
        std::fs::remove_file(&path).unwrap();
        assert!(!here.refresh());
        assert_eq!(here.bytes, disk);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A card whose file sits in a directory that does not exist yet - the
    /// native window's `saves/memcard1.mcr` on a fresh install - is written
    /// on its first save, directory and all, and leaves no staging file.
    #[test]
    fn persist_creates_the_missing_save_directory() {
        let root = std::env::temp_dir().join(format!("legaia-card-fresh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let path = root.join("saves").join("memcard1.mcr");
        let mut card = MountedCard::from_bytes(raw_card(), "memcard1.mcr").unwrap();
        card.path = Some(path.clone());
        card.dirty = true;
        assert!(card.persist().expect("first save on a fresh install"));
        assert_eq!(std::fs::read(&path).unwrap(), card.bytes);
        let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("memcard1.mcr")]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A save-start block whose character records are all zero lists as a
    /// chain start but is no loadable save on either host.
    #[test]
    fn a_party_less_block_is_no_save() {
        let card = MountedCard::from_bytes(raw_card(), "upload").unwrap();
        assert!(card.block_is_save_start(1));
        assert!(card.sc_block(1).is_some());
        assert!(card.save_at(0).is_none());
    }

    #[test]
    fn detects_raw_card_and_lists_saves() {
        let card = raw_card();
        let view = detect(&card).unwrap();
        assert_eq!(view.format, Format::RawCard);
        let saves = view.saves(&card).unwrap();
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].block, 1);
        assert!(saves[0].has_sc_magic);
        assert!(saves[0].product_code.starts_with("BASCUS-94254"));
        assert_eq!(view.sc_block(&card, 1).unwrap().len(), BLOCK_SIZE);
    }

    #[test]
    fn detects_dexdrive_wrapper() {
        let mut gme = vec![0u8; DEXDRIVE_HEADER_SIZE];
        gme[..DEXDRIVE_MAGIC.len()].copy_from_slice(DEXDRIVE_MAGIC);
        gme.extend_from_slice(&raw_card());
        let view = detect(&gme).unwrap();
        assert_eq!(view.format, Format::DexDrive);
        let saves = view.saves(&gme).unwrap();
        assert_eq!(saves.len(), 1);
        let block = view.sc_block(&gme, 1).unwrap();
        assert_eq!(&block[..2], &SAVE_BLOCK_MAGIC);
    }

    #[test]
    fn detects_mcs_single_save() {
        let mut mcs = vec![0u8; DIR_FRAME_SIZE + BLOCK_SIZE];
        mcs[..4].copy_from_slice(&card::state::FIRST_BLOCK.to_le_bytes());
        mcs[10..22].copy_from_slice(b"BASCUS-94254");
        mcs[DIR_FRAME_SIZE..DIR_FRAME_SIZE + 2].copy_from_slice(&SAVE_BLOCK_MAGIC);
        let view = detect(&mcs).unwrap();
        assert_eq!(view.format, Format::Mcs);
        let saves = view.saves(&mcs).unwrap();
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].block, 1);
        assert!(saves[0].has_sc_magic);
        assert!(view.sc_block(&mcs, 2).is_none());
    }

    #[test]
    fn dir_frame_addresses_the_frame_not_the_block() {
        let card = raw_card();
        let view = detect(&card).unwrap();
        let frame = view.dir_frame(&card, 1).unwrap();
        assert_eq!(frame.len(), DIR_FRAME_SIZE);
        // Block 1's frame is the SECOND frame: frame 0 is the header.
        assert_eq!(
            u32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]),
            card::state::FIRST_BLOCK
        );
        // Frame 0 is not addressable as a block, and 15 is the last.
        assert!(view.dir_frame(&card, 0).is_none());
        assert!(view.dir_frame(&card, 15).is_some());
        assert!(view.dir_frame(&card, 16).is_none());
    }

    #[test]
    fn dir_frame_honours_the_dexdrive_header_offset() {
        let mut gme = vec![0u8; DEXDRIVE_HEADER_SIZE];
        gme[..DEXDRIVE_MAGIC.len()].copy_from_slice(DEXDRIVE_MAGIC);
        gme.extend_from_slice(&raw_card());
        let view = detect(&gme).unwrap();
        // The frame must be found past the wrapper, not at the file start -
        // this is the offset a caller re-deriving the layout would miss.
        let (start, _) = view.dir_frame_range(gme.len(), 1).unwrap();
        assert_eq!(start, DEXDRIVE_HEADER_SIZE + DIR_FRAME_SIZE);
        assert!(view.block_is_save_start(&gme, 1));
    }

    #[test]
    fn block_is_save_start_only_for_chain_starts() {
        let mut card = raw_card();
        let view = detect(&card).unwrap();
        assert!(view.block_is_save_start(&card, 1));
        // A free block is not a save.
        let f = DIR_FRAME_SIZE * 2;
        card[f..f + 4].copy_from_slice(&card::state::FREE.to_le_bytes());
        assert!(!view.block_is_save_start(&card, 2));
        // Nor is a mid-chain continuation of someone else's save.
        card[f..f + 4].copy_from_slice(&card::state::MID_BLOCK.to_le_bytes());
        assert!(!view.block_is_save_start(&card, 2));
    }

    #[test]
    fn claim_block_marks_a_free_block_as_a_save() {
        let mut card = raw_card();
        let view = detect(&card).unwrap();
        // Block 7 starts free, and parse_card must not see it.
        assert!(!view.block_is_save_start(&card, 7));
        view.claim_block(&mut card, 7, "BASCUS-94254PRO-00")
            .unwrap();
        assert!(view.block_is_save_start(&card, 7));

        let frame = view.dir_frame(&card, 7).unwrap();
        assert_eq!(
            u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]),
            BLOCK_SIZE as u32,
            "a single-block save records one block's worth of bytes"
        );
        assert_eq!(u16::from_le_bytes([frame[8], frame[9]]), 0xFFFF);
        // The frame's XOR checksum; a card browser rejects the frame
        // without it. (The block it points at carries its own, separate
        // additive checksum - see `card::sc_block_checksum`.)
        let want = frame[..0x7F].iter().fold(0u8, |acc, &b| acc ^ b);
        assert_eq!(frame[0x7F], want);

        // And the claim is visible through the real directory walker.
        assert!(
            card::parse_card(&card)
                .unwrap()
                .iter()
                .any(|s| s.block == 7)
        );
    }

    #[test]
    fn claim_block_rejects_a_block_the_container_lacks() {
        let mut card = raw_card();
        let view = detect(&card).unwrap();
        assert!(view.claim_block(&mut card, 0, "X").is_err());
        assert!(view.claim_block(&mut card, 16, "X").is_err());
    }

    #[test]
    fn rejects_psv_and_garbage() {
        let mut psv = vec![0u8; PSV_HEADER_SIZE + BLOCK_SIZE];
        psv[..4].copy_from_slice(PSV_MAGIC);
        psv[PSV_HEADER_SIZE..PSV_HEADER_SIZE + 2].copy_from_slice(&SAVE_BLOCK_MAGIC);
        let err = detect(&psv).unwrap_err().to_string();
        assert!(err.contains("signed"), "{err}");
        assert!(detect(&[0u8; 64]).is_err());
    }

    /// The coin patch touches exactly two fields: the coin slot, and the
    /// block's own additive checksum word, which retail's loader compares
    /// (`FUN_801DD35C` state 5) and which any edit invalidates. Leaving the
    /// second one alone would produce a card the game captions "Damaged
    /// data." - so a narrower assertion here would be asserting the bug.
    #[test]
    fn targeted_coin_patch_touches_the_coin_slot_and_the_checksum_word() {
        let mut card = raw_card();
        // Fill the SC block with a pattern so any stray write shows.
        for (i, b) in card[BLOCK_SIZE..2 * BLOCK_SIZE].iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(31) ^ 0x3C;
        }
        card[BLOCK_SIZE..BLOCK_SIZE + 2].copy_from_slice(&SAVE_BLOCK_MAGIC);
        let before = card.clone();
        let view = detect(&card).unwrap();
        let block = view.sc_block_mut(&mut card, 1).unwrap();
        crate::card::write_retail_coins(block, 12345).unwrap();
        assert_eq!(crate::card::read_retail_coins(block), Some(12345));
        assert!(
            crate::card::sc_block_checksum_valid(block),
            "the patched block validates against the retail sum"
        );
        let coin = BLOCK_SIZE + crate::card::RETAIL_COINS_OFFSET;
        let ck = BLOCK_SIZE + crate::card::RETAIL_BLOCK_CHECKSUM_OFFSET;
        let diff: Vec<usize> = before
            .iter()
            .zip(card.iter())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect();
        assert!(
            diff.iter()
                .all(|&i| (coin..coin + 4).contains(&i) || (ck..ck + 4).contains(&i)),
            "only the coin slot and the checksum word may change: {diff:?}"
        );
        // Non-vacuous: the pattern fill left the word stale beforehand.
        assert!(!crate::card::sc_block_checksum_valid(
            &before[BLOCK_SIZE..2 * BLOCK_SIZE]
        ));
    }
}

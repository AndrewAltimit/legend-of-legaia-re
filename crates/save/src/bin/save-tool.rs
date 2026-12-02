//! `save-tool` - read PSX memory-card images, surface Legaia save
//! blocks, and parse the per-character record region.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use legaia_save::card::{
    CARD_MAGIC, RETAIL_CHAR_RECORD_HEADER_SIZE, RETAIL_CHAR_RECORD_STRIDE, RETAIL_GAME_DATA_OFFSET,
    RETAIL_INVENTORY_OFFSET, RETAIL_INVENTORY_SIZE, RETAIL_STORY_FLAGS_OFFSET,
    RETAIL_STORY_FLAGS_SIZE, SAVE_BLOCK_MAGIC,
};
use legaia_save::{
    BLOCK_SIZE, CHARACTER_RECORD_SIZE, CharacterRecord, Party, parse_card, read_block,
    walk_directory, write_block,
};

#[derive(Parser)]
#[command(
    name = "save-tool",
    version = legaia_release_version::VERSION,
    about = "Legaia memory-card / save inspector"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List every directory entry in a PSX memory-card image (.mcr).
    Dir { path: PathBuf },
    /// Find every active save block and report its product code + block chain.
    Saves { path: PathBuf },
    /// Parse a 0x414-byte character record from a file or memory-card slice
    /// (`--block N --offset 0xNN` to slice a save block). In a retail Legaia
    /// SC save block the character-record array starts at offset 0x5C8 with a
    /// 0x414-byte stride, so `--block N --offset 0x5C8` is the first
    /// character, `--offset 0x9DC` the second, and so on (each record's
    /// display name lands at +0x2A7, i.e. SC offset 0x86F for slot 0).
    Character {
        path: PathBuf,
        /// If set, treat `path` as a memory-card image and read block `N`
        /// (decimal or 0x-hex).
        #[arg(long, value_parser = parse_u8_arg)]
        block: Option<u8>,
        /// Byte offset within the file or block where the character record
        /// begins (decimal or 0x-hex; default 0; retail SC blocks: 0x5C8).
        #[arg(long, default_value = "0", value_parser = parse_usize_arg)]
        offset: usize,
    },
    /// Round-trip parse → write → parse a character record region and
    /// confirm the bytes are identical.
    Roundtrip {
        path: PathBuf,
        /// If set, treat `path` as a memory-card image and read block `N`
        /// (decimal or 0x-hex).
        #[arg(long, value_parser = parse_u8_arg)]
        block: Option<u8>,
        /// Byte offset within the file or block where the character record
        /// begins (decimal or 0x-hex; default 0; retail SC blocks: 0x5C8).
        #[arg(long, default_value = "0", value_parser = parse_usize_arg)]
        offset: usize,
    },
    /// Parse N consecutive character records starting at `--offset` and
    /// emit them as JSON. Retail SC blocks keep the party array at offset
    /// 0x5C8 (stride 0x414).
    Party {
        path: PathBuf,
        /// If set, treat `path` as a memory-card image and read block `N`
        /// (decimal or 0x-hex).
        #[arg(long, value_parser = parse_u8_arg)]
        block: Option<u8>,
        /// Byte offset where the first record begins (decimal or 0x-hex;
        /// default 0; retail SC blocks: 0x5C8).
        #[arg(long, default_value = "0", value_parser = parse_usize_arg)]
        offset: usize,
        /// Number of characters to read (default 5 - Legaia's max party).
        #[arg(long, default_value_t = 5)]
        count: usize,
    },
    /// Rename characters across every Legaia save block on a memory-card
    /// image and write the result to a new card (never edits the input in
    /// place). Repeat `--set OLD=NEW`, e.g. `--set Vahn=Lu --set Noa=Gi
    /// --set Gala=Che`. Both name sites in each SC block are rewritten -
    /// the roster display-name table at +0x254 the save-select panel
    /// reads, and each character record's display name at +0x2A7 - and
    /// the block's additive checksum is restamped.
    Rename {
        path: PathBuf,
        /// `OLD=NEW` name pair; repeatable.
        #[arg(long = "set", required = true, value_parser = parse_rename_pair)]
        set: Vec<(String, String)>,
        /// Output card path.
        #[arg(long)]
        out: PathBuf,
    },
    /// Repair a casino coin bank an earlier Delilas Challenge build broke.
    ///
    /// Reads every Legaia save in a memory card (.mcr / .mcd / .srm, a
    /// DexDrive .gme) or a single-save .mcs and reports each coin bank. A bank
    /// outside 0..=9,999,999 is repaired: the exact amount the broken clear
    /// added (2,149,383,148) comes off when that lands in range, otherwise it
    /// clamps to 9,999,999. Writes a new file (`<name>.repaired.<ext>` beside
    /// the input unless `--out` says otherwise); the input is only rewritten
    /// with `--in-place`. `--dry-run` reports without writing.
    RepairCoins {
        /// The card image or save file.
        path: PathBuf,
        /// Where to write the repaired copy.
        #[arg(long, conflicts_with = "in_place")]
        out: Option<PathBuf>,
        /// Rewrite the input file itself.
        #[arg(long)]
        in_place: bool,
        /// Report only; write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Write a raw payload into a free block chain on a PSX memory-card
    /// image (.mcr). Modifies the card in place and prints the block index
    /// of the first block written.
    Write {
        /// Path to the PSX memory-card image (.mcr) to write into.
        #[arg(long)]
        card: PathBuf,
        /// Raw payload file (e.g. a party `.bin` from `save-tool party`).
        #[arg(long)]
        payload: PathBuf,
        /// Product code to stamp in the directory frame (max 20 chars).
        #[arg(long, default_value = "BASCUS-94254LEGAIA")]
        product: String,
    },
    /// Read a real SC block's item window and run the **retail** accessor
    /// family over it, without writing anything back.
    ///
    /// The engine's own inventory is a typed growable list; this is the fixed
    /// `(id, count)` window `SCUS_942.54` addresses, so what it answers is what
    /// retail's own accessors do to a real save - which slot a consume empties,
    /// whether it leaves a hole, and which of the three windows the selector
    /// installs for this party. See `legaia_save::retail_inventory`.
    Items {
        /// Memory-card image (.mcr) or a raw 8192-byte SC-block file.
        path: PathBuf,
        /// Active-save index inside the card (1-based). Ignored for a raw
        /// SC-block file.
        #[arg(long, default_value_t = 1)]
        save_index: usize,
        /// Party-member count the window selector reads (retail: SC+0x454).
        /// Defaults to the byte at that offset.
        #[arg(long)]
        members: Option<u8>,
        /// Story flag 20, the "full window" gate. Its SC-block bit position is
        /// not pinned here, so it is a switch rather than a read.
        #[arg(long)]
        full_window: bool,
        /// Dry-run a consume-by-id: `--consume ID:QTY` (ids in decimal or
        /// 0x-hex). Prints the window before and after.
        #[arg(long, value_name = "ID:QTY")]
        consume: Option<String>,
        /// Dry-run a consume-by-slot: `--consume-slot INDEX:QTY`. The retail
        /// index-addressed sibling, which never compacts.
        #[arg(long, value_name = "INDEX:QTY")]
        consume_slot: Option<String>,
    },
    /// Diff the SC save block of two memory-card images and surface
    /// every byte that differs. Designed to pin still-unknown SC-block
    /// fields (story flags, inventory) by capturing two saves on either
    /// side of a known state change (e.g. picking up an item, flipping
    /// a story flag) and reading off the resulting diff cluster.
    ///
    /// Diff regions are annotated against the documented retail SC-block
    /// layout (see docs/subsystems/save-screen.md):
    ///   * `0x0000..0x0200`  - icon header (palette + pixels)
    ///   * `0x0200..0x05C8`  - display / global header (location, scenes,
    ///     story flags, inventory)
    ///   * `0x05C8..`        - 0x414-byte character records (display name
    ///     at record +0x2A7)
    ///
    /// The "differing" cluster inside `0x0200..0x05C8` is the field
    /// you're hunting for; its width gives you the type (4 bytes = u32
    /// story flags; 2-byte stride = inventory `(item_id, count)` array).
    ScDiff {
        /// First memory-card image (or raw SC-block file - 8192 bytes).
        a: PathBuf,
        /// Second memory-card image (or raw SC-block file).
        b: PathBuf,
        /// Active-save index inside the card (1-based - i.e. the Nth
        /// active save). Defaults to 1. Ignored when the input is a raw
        /// SC-block file (8192 bytes).
        #[arg(long, default_value_t = 1)]
        save_index: usize,
        /// Restrict the diff to a byte range inside the SC block.
        /// Default = `0x0000..0x05C8` (skip character-record region;
        /// per-character changes are visible via `save-tool character`).
        #[arg(long)]
        range: Option<String>,
        /// Group consecutive differing bytes into one cluster. Default 0
        /// (every byte separately); pass e.g. 16 to coalesce into
        /// runs of contiguous differences.
        #[arg(long, default_value_t = 8)]
        coalesce: usize,
    },
}

/// Parse a decimal or `0x`-hex numeric argument (the help promises `0xNN`).
fn parse_usize_arg(s: &str) -> Result<usize, String> {
    let s = s.trim();
    let parsed = if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        usize::from_str_radix(hex, 16)
    } else {
        s.parse::<usize>()
    };
    parsed.map_err(|e| format!("invalid number {s:?} (decimal or 0x-hex): {e}"))
}

/// Parse a decimal or `0x`-hex u8 argument (block indexes).
fn parse_u8_arg(s: &str) -> Result<u8, String> {
    let v = parse_usize_arg(s)?;
    u8::try_from(v).map_err(|_| format!("value {v} out of range for a block index (0..=255)"))
}

/// Restore the default SIGPIPE disposition so piping into `head` etc.
/// terminates the process quietly instead of panicking on a broken pipe.
fn reset_sigpipe() {
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

fn main() -> Result<()> {
    reset_sigpipe();
    match Cli::parse().cmd {
        Cmd::Dir { path } => dir(&path),
        Cmd::Saves { path } => saves(&path),
        Cmd::Character {
            path,
            block,
            offset,
        } => character(&path, block, offset),
        Cmd::Roundtrip {
            path,
            block,
            offset,
        } => roundtrip(&path, block, offset),
        Cmd::Party {
            path,
            block,
            offset,
            count,
        } => party(&path, block, offset, count),
        Cmd::Rename { path, set, out } => rename(&path, &set, &out),
        Cmd::RepairCoins {
            path,
            out,
            in_place,
            dry_run,
        } => repair_coins(&path, out.as_deref(), in_place, dry_run),
        Cmd::Write {
            card,
            payload,
            product,
        } => write_cmd(&card, &payload, &product),
        Cmd::ScDiff {
            a,
            b,
            save_index,
            range,
            coalesce,
        } => sc_diff(&a, &b, save_index, range.as_deref(), coalesce),
        Cmd::Items {
            path,
            save_index,
            members,
            full_window,
            consume,
            consume_slot,
        } => items(
            &path,
            save_index,
            members,
            full_window,
            consume.as_deref(),
            consume_slot.as_deref(),
        ),
    }
}

/// `ID:QTY` / `INDEX:QTY` operand parser for the retail-inventory dry runs.
fn parse_pair(s: &str) -> Result<(i64, u8)> {
    let (a, b) = s
        .split_once(':')
        .with_context(|| format!("expected `A:B`, got {s:?}"))?;
    let num = |t: &str| -> Result<i64> {
        let t = t.trim();
        let v = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
            i64::from_str_radix(h, 16)
        } else {
            t.parse::<i64>()
        };
        v.with_context(|| format!("invalid number {t:?}"))
    };
    let qty = num(b)?;
    Ok((
        num(a)?,
        u8::try_from(qty).with_context(|| format!("quantity {qty} out of range"))?,
    ))
}

fn print_window(inv: &legaia_save::retail_inventory::RetailInventory) {
    let occupied: Vec<(usize, (u8, u8))> = inv
        .slots()
        .iter()
        .enumerate()
        .filter(|(_, (id, _))| *id != 0)
        .map(|(i, s)| (i, *s))
        .collect();
    println!(
        "  {} of {} slot(s) occupied",
        occupied.len(),
        inv.window_slots()
    );
    for (i, (id, count)) in &occupied {
        println!(
            "    slot {i:3}  id {id:#04x} ({id:3})  count {count:3}  find_count -> {}",
            inv.find_count(*id)
        );
    }
}

/// Run the retail item-window accessors over a real SC block.
fn items(
    path: &Path,
    save_index: usize,
    members: Option<u8>,
    full_window: bool,
    consume: Option<&str>,
    consume_slot: Option<&str>,
) -> Result<()> {
    use legaia_save::retail_inventory::{ITEM_WINDOW_BASE, ItemWindow, RetailInventory};

    let sc = read_sc_block(path, save_index)?;
    // The accessor window (`SC+0x1818..+0x1A18`), not the 72-slot general
    // consumable page: the family this command runs walks up to
    // `ITEM_SLOTS_TOTAL` slots, and rooting it at the page made the printed
    // selector width a claim about bytes that had not been read.
    let raw = legaia_save::card::read_retail_item_window(&sc)
        .context("SC block too small to hold the inventory window")?;

    // The selector's inputs. Only the member count has a pinned SC offset.
    let members = members.unwrap_or_else(|| sc.get(0x454).copied().unwrap_or(0));
    let high_half = sc.get(0x458).copied().unwrap_or(0) != 0;
    let window = ItemWindow::select(members, full_window, high_half);

    println!("sc block: {} ({} bytes)", path.display(), sc.len());
    println!(
        "item window: base {ITEM_WINDOW_BASE:#010x} (SC+{:#x}), {} raw bytes",
        legaia_save::card::RETAIL_INVENTORY_OFFSET,
        raw.len()
    );
    println!(
        "selector inputs: members {members}, full_window {full_window}, high_half {high_half}"
    );
    match window {
        None => println!("selector: members == 0 - retail leaves the previous window installed"),
        Some(w) => {
            let (lo, hi) = w.bounds();
            println!(
                "selector: {w:?} -> slots [{lo}, {hi}) = {} wide, OOB add target {:#010x} ({:?})",
                w.len(),
                legaia_save::retail_inventory::oob_target(ITEM_WINDOW_BASE, w.len()),
                w.oob_reachability(),
            );
        }
    }

    // Walk exactly the selected window - that is what retail's accessors do.
    // With no window installed, fall back to the whole array so the dump is
    // still a dump rather than nothing.
    let walk = window.map(|w| w.len()).unwrap_or(raw.len() / 2);
    let slots: Vec<(u8, u8)> = raw
        .as_chunks::<2>()
        .0
        .iter()
        .take(walk)
        .map(|c| (c[0], c[1]))
        .collect();
    let mut inv = RetailInventory::from_slots(ITEM_WINDOW_BASE, slots);
    print_window(&inv);

    if let Some(spec) = consume {
        let (id, qty) = parse_pair(spec)?;
        let id = u8::try_from(id).context("item id out of range")?;
        let hit = inv.consume(id, qty);
        println!("consume id {id:#04x} x{qty} -> {hit} (no compaction; a spent slot is a hole)");
        print_window(&inv);
    }
    if let Some(spec) = consume_slot {
        let (slot, qty) = parse_pair(spec)?;
        let slot = i16::try_from(slot).context("slot index out of range")?;
        let left = inv.consume_slot(slot, qty, 0xFF);
        println!("consume slot {slot} x{qty} -> {left} remaining (0xFF echoes a no-op)");
        print_window(&inv);
    }
    Ok(())
}

fn read_input(path: &PathBuf, block: Option<u8>, offset: usize) -> Result<Vec<u8>> {
    let raw = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let slice = match block {
        Some(b) => read_block(&raw, b)
            .ok_or_else(|| anyhow::anyhow!("block {b} out of range or card too small"))?
            .to_vec(),
        None => raw,
    };
    if offset >= slice.len() {
        anyhow::bail!(
            "offset 0x{:X} past end of input ({} bytes)",
            offset,
            slice.len()
        );
    }
    Ok(slice[offset..].to_vec())
}

fn dir(path: &PathBuf) -> Result<()> {
    let raw = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    // Same validity gate `saves` applies via parse_card: without it a random
    // file walks as a garbage directory table with exit 0.
    if raw.len() < 2 || raw[..2] != CARD_MAGIC {
        anyhow::bail!(
            "{} is not a PSX memory-card image (missing 'MC' magic at offset 0)",
            path.display()
        );
    }
    let entries = walk_directory(&raw)?;
    println!("block  state    size  next  product");
    println!("-----  -----    ----  ----  -------");
    for e in &entries {
        let state_label = match e.state {
            0x51 => "FIRST",
            0x52 => "MID  ",
            0x53 => "LAST ",
            0xA0 => "FREE ",
            _ => "?    ",
        };
        println!(
            " {:>4}  {} {:>6}  0x{:04X}  {}",
            e.block, state_label, e.file_size, e.next_block, e.product_code
        );
    }
    Ok(())
}

fn saves(path: &PathBuf) -> Result<()> {
    let raw = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let saves = parse_card(&raw)?;
    if saves.is_empty() {
        println!("(no active saves found in {})", path.display());
        return Ok(());
    }
    println!("active saves in {}:", path.display());
    for s in &saves {
        // The block's own additive checksum at +0x1FFC - the word retail's
        // load path compares before it will accept the save. A block edited
        // in place without restamping it reads `checksum=STALE` here and
        // captions "Damaged data." in game.
        let ck = legaia_save::read_block(&raw, s.block)
            .map(|b| {
                if legaia_save::sc_block_checksum_valid(b) {
                    "ok".to_string()
                } else {
                    match legaia_save::sc_block_checksum(b) {
                        Some(sum) => format!("STALE (computed {sum:#010x})"),
                        None => "n/a (short block)".to_string(),
                    }
                }
            })
            .unwrap_or_else(|| "n/a".to_string());
        println!(
            "  block={} chain={:?} size={} bytes  product={}  checksum={}",
            s.block, s.block_chain, s.file_size, s.product_code, ck
        );
    }
    Ok(())
}

fn character(path: &PathBuf, block: Option<u8>, offset: usize) -> Result<()> {
    let bytes = read_input(path, block, offset)?;
    if bytes.len() < CHARACTER_RECORD_SIZE {
        anyhow::bail!(
            "input too short for character record: {} < {}",
            bytes.len(),
            CHARACTER_RECORD_SIZE
        );
    }
    let rec = CharacterRecord::parse(&bytes[..CHARACTER_RECORD_SIZE])?;
    println!("{}", serde_json::to_string_pretty(&rec.snapshot())?);
    Ok(())
}

fn roundtrip(path: &PathBuf, block: Option<u8>, offset: usize) -> Result<()> {
    let bytes = read_input(path, block, offset)?;
    if bytes.len() < CHARACTER_RECORD_SIZE {
        anyhow::bail!(
            "input too short for character record: {} < {}",
            bytes.len(),
            CHARACTER_RECORD_SIZE
        );
    }
    let original = &bytes[..CHARACTER_RECORD_SIZE];
    let rec = CharacterRecord::parse(original)?;
    let written = rec.write();
    if written == original {
        println!(
            "OK: {}-byte character record round-trips exactly (block={:?} offset=0x{:X})",
            CHARACTER_RECORD_SIZE, block, offset
        );
        return Ok(());
    }
    let mismatches: Vec<usize> = (0..CHARACTER_RECORD_SIZE)
        .filter(|&i| original[i] != written[i])
        .take(20)
        .collect();
    anyhow::bail!(
        "round-trip mismatch at {} bytes (showing first 20: {:?})",
        mismatches.len(),
        mismatches
    );
}

fn party(path: &PathBuf, block: Option<u8>, offset: usize, count: usize) -> Result<()> {
    let bytes = read_input(path, block, offset)?;
    let need = count * CHARACTER_RECORD_SIZE;
    if bytes.len() < need {
        anyhow::bail!(
            "input too short for {} character records: {} < {}",
            count,
            bytes.len(),
            need
        );
    }
    let party = Party::parse(&bytes[..need])?;
    let snapshots: Vec<_> = party.members.iter().map(|r| r.snapshot()).collect();
    println!("{}", serde_json::to_string_pretty(&snapshots)?);
    Ok(())
}

fn write_cmd(card_path: &PathBuf, payload_path: &PathBuf, product: &str) -> Result<()> {
    let payload = std::fs::read(payload_path)
        .with_context(|| format!("read payload {}", payload_path.display()))?;
    let mut card =
        std::fs::read(card_path).with_context(|| format!("read card {}", card_path.display()))?;
    let block = write_block(&mut card, &payload, product)?;
    std::fs::write(card_path, &card)
        .with_context(|| format!("write card {}", card_path.display()))?;
    println!(
        "wrote {} bytes to block {} of {}",
        payload.len(),
        block,
        card_path.display()
    );
    Ok(())
}

#[allow(dead_code)]
const _BS: usize = BLOCK_SIZE;

/// Locate the Nth active SC save block in a memory-card image.
///
/// `save_index` is 1-based (1 = first active save). Returns the
/// 8192-byte block starting with `SC`.
fn locate_sc_block(card: &[u8], save_index: usize) -> Result<Vec<u8>> {
    if save_index == 0 {
        anyhow::bail!("--save-index must be >= 1");
    }
    let saves = parse_card(card)?;
    if save_index > saves.len() {
        anyhow::bail!(
            "save-index {save_index} > {} active saves in card",
            saves.len()
        );
    }
    let block = saves[save_index - 1].block;
    let raw = read_block(card, block)
        .ok_or_else(|| anyhow::anyhow!("block {block} out of range"))?
        .to_vec();
    if raw.len() < 2 || raw[..2] != SAVE_BLOCK_MAGIC {
        anyhow::bail!("block {block} does not start with SC magic");
    }
    Ok(raw)
}

/// Read either a memory-card image (and slice to the Nth active save
/// block) or a raw 8192-byte SC-block file.
fn read_sc_block(path: &Path, save_index: usize) -> Result<Vec<u8>> {
    let raw = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    if raw.len() == BLOCK_SIZE && raw[..2] == SAVE_BLOCK_MAGIC {
        return Ok(raw);
    }
    locate_sc_block(&raw, save_index)
        .with_context(|| format!("locate SC block in {}", path.display()))
}

fn parse_range(s: &str, default_end: usize) -> Result<std::ops::Range<usize>> {
    let s = s.trim();
    let parse_num = |x: &str| -> Result<usize> {
        let x = x.trim();
        if let Some(rest) = x.strip_prefix("0x").or_else(|| x.strip_prefix("0X")) {
            Ok(usize::from_str_radix(rest, 16)?)
        } else {
            Ok(x.parse()?)
        }
    };
    if let Some((lo, hi)) = s.split_once("..") {
        let lo = parse_num(lo)?;
        let hi = if hi.is_empty() {
            default_end
        } else {
            parse_num(hi)?
        };
        Ok(lo..hi)
    } else {
        anyhow::bail!("range must be `LO..HI` (got {s:?})");
    }
}

/// Annotate a byte offset inside an SC block with its documented
/// region label (so the diff output is self-explanatory).
fn annotate_sc_offset(off: usize) -> &'static str {
    if off < 2 {
        "SC magic"
    } else if off < 4 {
        "icon flags"
    } else if off < 0x60 {
        "save title"
    } else if off < 0x80 {
        "icon palette"
    } else if off < 0x100 {
        "icon pixels"
    } else if off < RETAIL_GAME_DATA_OFFSET {
        "padding/icon-frame"
    } else if off < RETAIL_GAME_DATA_OFFSET + 0x008 {
        "location name"
    } else if off < RETAIL_GAME_DATA_OFFSET + 0x054 {
        "header (early)"
    } else if off < RETAIL_GAME_DATA_OFFSET + 0x060 {
        "primary char display name"
    } else if off < RETAIL_GAME_DATA_OFFSET + 0x208 {
        "header (mid)"
    } else if off < RETAIL_GAME_DATA_OFFSET + 0x210 {
        "scene CDNAME (current)"
    } else if off < RETAIL_GAME_DATA_OFFSET + 0x218 {
        "header (late-mid)"
    } else if off < RETAIL_GAME_DATA_OFFSET + 0x220 {
        "scene CDNAME (previous)"
    } else if off < RETAIL_GAME_DATA_OFFSET + RETAIL_CHAR_RECORD_HEADER_SIZE {
        // game+0x220..0x3C8: remaining global header fields (party gold is at
        // game+0x25C). The character-record array begins at game+0x3C8.
        "header (late)"
    } else if (RETAIL_STORY_FLAGS_OFFSET..RETAIL_STORY_FLAGS_OFFSET + RETAIL_STORY_FLAGS_SIZE)
        .contains(&off)
    {
        // The story-flag window physically overlaps record [3]'s tail.
        "story flags (record [3] tail)"
    } else if (RETAIL_INVENTORY_OFFSET..RETAIL_INVENTORY_OFFSET + RETAIL_INVENTORY_SIZE)
        .contains(&off)
    {
        // The 72-slot inventory also overlaps record [3]'s tail.
        "inventory (record [3] tail)"
    } else {
        let into_records = off - RETAIL_GAME_DATA_OFFSET - RETAIL_CHAR_RECORD_HEADER_SIZE;
        let rec_idx = into_records / RETAIL_CHAR_RECORD_STRIDE;
        let _rec_off = into_records % RETAIL_CHAR_RECORD_STRIDE;
        match rec_idx {
            0 => "char record [0]",
            1 => "char record [1]",
            2 => "char record [2]",
            3 => "char record [3]",
            4 => "char record [4]",
            _ => "trailing data",
        }
    }
}

#[derive(Debug)]
struct DiffCluster {
    start: usize,
    end: usize,
    a_bytes: Vec<u8>,
    b_bytes: Vec<u8>,
}

fn collect_diff_clusters(
    a: &[u8],
    b: &[u8],
    range: std::ops::Range<usize>,
    coalesce: usize,
) -> Vec<DiffCluster> {
    let mut clusters = Vec::new();
    let mut current: Option<DiffCluster> = None;
    let mut last_diff: Option<usize> = None;
    for off in range.clone() {
        let differs = a.get(off) != b.get(off);
        if differs {
            // Coalesce into the previous cluster only if (a) we're still
            // inside it or (b) the gap from the previous diff byte is
            // <= `coalesce`. With coalesce==0 every differing byte is
            // its own cluster.
            let extend = match (current.as_ref(), last_diff) {
                (Some(c), _) if off == c.end => true,
                (Some(_), Some(prev)) if coalesce > 0 && off - prev <= coalesce => true,
                _ => false,
            };
            if extend {
                if let Some(c) = current.as_mut() {
                    while c.end < off {
                        let i = c.end;
                        c.a_bytes.push(*a.get(i).unwrap_or(&0));
                        c.b_bytes.push(*b.get(i).unwrap_or(&0));
                        c.end += 1;
                    }
                    c.a_bytes.push(*a.get(off).unwrap_or(&0));
                    c.b_bytes.push(*b.get(off).unwrap_or(&0));
                    c.end = off + 1;
                }
            } else {
                if let Some(c) = current.take() {
                    clusters.push(c);
                }
                current = Some(DiffCluster {
                    start: off,
                    end: off + 1,
                    a_bytes: vec![*a.get(off).unwrap_or(&0)],
                    b_bytes: vec![*b.get(off).unwrap_or(&0)],
                });
            }
            last_diff = Some(off);
        }
    }
    if let Some(c) = current.take() {
        clusters.push(c);
    }
    clusters
}

fn sc_diff(
    a_path: &Path,
    b_path: &Path,
    save_index: usize,
    range_str: Option<&str>,
    coalesce: usize,
) -> Result<()> {
    let a = read_sc_block(a_path, save_index)?;
    let b = read_sc_block(b_path, save_index)?;
    if a.len() != b.len() {
        anyhow::bail!(
            "SC blocks have different lengths ({} vs {})",
            a.len(),
            b.len()
        );
    }
    let default_end = RETAIL_GAME_DATA_OFFSET + RETAIL_CHAR_RECORD_HEADER_SIZE;
    let range = match range_str {
        Some(s) => parse_range(s, a.len())?,
        None => 0..default_end,
    };
    if range.end > a.len() {
        anyhow::bail!("range end 0x{:X} > SC block length {}", range.end, a.len());
    }
    println!("a: {} ({} bytes)", a_path.display(), a.len());
    println!("b: {} ({} bytes)", b_path.display(), b.len());
    println!(
        "diff range: 0x{:04X}..0x{:04X}  coalesce={}",
        range.start, range.end, coalesce
    );
    let clusters = collect_diff_clusters(&a, &b, range.clone(), coalesce);
    let total_diff_bytes: usize = clusters.iter().map(|c| c.end - c.start).sum();
    println!(
        "{} differing cluster(s); {} bytes changed across {} bytes scanned",
        clusters.len(),
        total_diff_bytes,
        range.end - range.start
    );
    if clusters.is_empty() {
        return Ok(());
    }
    println!();
    println!(
        "{:>6}  {:>4}  {:<48}  {:<24}  {:<24}",
        "off", "len", "region", "a (hex)", "b (hex)"
    );
    println!("{}", "-".repeat(110));
    for c in &clusters {
        let len = c.end - c.start;
        let region = annotate_sc_offset(c.start);
        let preview = |bs: &[u8]| -> String {
            let mut out = String::new();
            for (i, b) in bs.iter().take(12).enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                out.push_str(&format!("{b:02X}"));
            }
            if bs.len() > 12 {
                out.push_str(" ...");
            }
            out
        };
        println!(
            "0x{:04X}  {:>4}  {:<48}  {:<24}  {:<24}",
            c.start,
            len,
            region,
            preview(&c.a_bytes),
            preview(&c.b_bytes),
        );
    }
    Ok(())
}

/// Parse an `OLD=NEW` rename pair for `--set`.
fn parse_rename_pair(s: &str) -> Result<(String, String), String> {
    let (from, to) = s
        .split_once('=')
        .ok_or_else(|| format!("expected OLD=NEW, got {s:?}"))?;
    if from.is_empty() || to.is_empty() {
        return Err(format!(
            "expected OLD=NEW with both sides non-empty, got {s:?}"
        ));
    }
    Ok((from.to_string(), to.to_string()))
}

fn rename(path: &Path, set: &[(String, String)], out: &Path) -> Result<()> {
    let mut buf = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let saves = parse_card(&buf)?;
    let mut total = 0usize;
    for save in &saves {
        if !save.product_code.contains("SCUS-94254") {
            println!(
                "block {} ({}): not a Legaia save, skipped",
                save.block, save.product_code
            );
            continue;
        }
        let off = save.block as usize * BLOCK_SIZE;
        let sc = &mut buf[off..off + BLOCK_SIZE];
        if sc[..2] != legaia_save::card::SAVE_BLOCK_MAGIC {
            println!("block {}: no SC magic, skipped", save.block);
            continue;
        }
        let mut changed = 0usize;
        for (from, to) in set {
            changed += legaia_save::card::rename_retail_character(sc, from, to)
                .with_context(|| format!("block {}: {from} -> {to}", save.block))?;
        }
        assert!(
            legaia_save::sc_block_checksum_valid(&buf[off..off + BLOCK_SIZE]),
            "block {} checksum invalid after rename",
            save.block
        );
        println!(
            "block {} ({}): {changed} name field(s) rewritten",
            save.block, save.product_code
        );
        total += changed;
    }
    std::fs::write(out, &buf).with_context(|| format!("write {}", out.display()))?;
    println!(
        "{total} field(s) across {} save(s) -> {}",
        saves.len(),
        out.display()
    );
    Ok(())
}

fn repair_coins(path: &Path, out: Option<&Path>, in_place: bool, dry_run: bool) -> Result<()> {
    use legaia_save::coin_repair::{CoinFixKind, repair_container};
    let mut buf = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let report = repair_container(&mut buf, !dry_run)?;
    let mut fixes = 0usize;
    for r in &report {
        let Some(coins) = r.coins else {
            println!("block {} ({}): not a Legaia save", r.block, r.product_code);
            continue;
        };
        match r.fix {
            None => println!("block {}: {coins} coins - fine", r.block),
            Some(f) => {
                fixes += 1;
                let how = match f.kind {
                    CoinFixKind::Subtracted => {
                        "the broken Delilas payout removed; the clear's 5000 kept"
                    }
                    CoinFixKind::Clamped => "clamped to the 9,999,999 cap",
                };
                println!(
                    "block {}: {} stored ({} as the game reads it) -> {} ({how})",
                    r.block, f.before, f.before as i32, f.after
                );
            }
        }
    }
    if fixes == 0 {
        println!("no coin bank needs repair; nothing written");
        return Ok(());
    }
    if dry_run {
        println!("dry run: {fixes} save(s) would change; nothing written");
        return Ok(());
    }
    let target = if in_place {
        path.to_path_buf()
    } else if let Some(o) = out {
        o.to_path_buf()
    } else {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("card");
        let name = match path.extension().and_then(|e| e.to_str()) {
            Some(ext) => format!("{stem}.repaired.{ext}"),
            None => format!("{stem}.repaired"),
        };
        path.with_file_name(name)
    };
    if !in_place && target.exists() {
        anyhow::bail!(
            "{} already exists - pick another --out (or --in-place to rewrite the input)",
            target.display()
        );
    }
    std::fs::write(&target, &buf).with_context(|| format!("write {}", target.display()))?;
    println!("{fixes} save(s) repaired -> {}", target.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cluster_no_gap_bridging_when_coalesce_zero() {
        // Adjacent diffs (off == prev_cluster.end) always coalesce
        // because there's no gap between them. The coalesce knob only
        // controls bridging across non-diff bytes - so with
        // coalesce==0 a 1-byte gap stays as a fresh cluster.
        let a = vec![0u8; 32];
        let mut b = a.clone();
        b[5] = 1;
        b[6] = 2; // adjacent to 5 - same cluster.
        b[8] = 3; // 1-byte gap from 6 - new cluster with coalesce==0.
        b[20] = 4;
        let cs = collect_diff_clusters(&a, &b, 0..32, 0);
        assert_eq!(cs.len(), 3);
        assert_eq!((cs[0].start, cs[0].end), (5, 7));
        assert_eq!((cs[1].start, cs[1].end), (8, 9));
        assert_eq!((cs[2].start, cs[2].end), (20, 21));
    }

    #[test]
    fn cluster_coalesces_adjacent_runs() {
        let a = vec![0u8; 32];
        let mut b = a.clone();
        b[5] = 1;
        b[6] = 2;
        b[20] = 3;
        let cs = collect_diff_clusters(&a, &b, 0..32, 8);
        assert_eq!(cs.len(), 2);
        // First cluster covers offsets 5..7 (back-to-back diffs).
        assert_eq!(cs[0].start, 5);
        assert_eq!(cs[0].end, 7);
        // Second cluster is the isolated diff at 20.
        assert_eq!(cs[1].start, 20);
        assert_eq!(cs[1].end, 21);
    }

    #[test]
    fn cluster_bridges_gap_within_coalesce_window() {
        let a = vec![0u8; 32];
        let mut b = a.clone();
        b[5] = 1;
        b[10] = 2; // gap of 4 between previous diff (5) and this diff (10)
        let cs = collect_diff_clusters(&a, &b, 0..32, 8);
        assert_eq!(cs.len(), 1);
        assert_eq!(cs[0].start, 5);
        assert_eq!(cs[0].end, 11);
    }

    #[test]
    fn annotate_sc_offset_pins_documented_regions() {
        assert_eq!(annotate_sc_offset(0), "SC magic");
        assert_eq!(annotate_sc_offset(0x60), "icon palette");
        assert_eq!(annotate_sc_offset(0x80), "icon pixels");
        assert_eq!(annotate_sc_offset(0x200), "location name");
        assert_eq!(
            annotate_sc_offset(0x208 + RETAIL_GAME_DATA_OFFSET),
            "scene CDNAME (current)"
        );
        // Late display header (before the record array at game+0x3C8).
        let header_late = RETAIL_GAME_DATA_OFFSET + 0x300;
        assert_eq!(annotate_sc_offset(header_late), "header (late)");
        // Inside char record [0] (its base is game+0x3C8).
        let rec0 = RETAIL_GAME_DATA_OFFSET + RETAIL_CHAR_RECORD_HEADER_SIZE + 4;
        assert_eq!(annotate_sc_offset(rec0), "char record [0]");
        // The story-flag bitmap and inventory overlap record [3]'s tail.
        assert_eq!(
            annotate_sc_offset(RETAIL_STORY_FLAGS_OFFSET + 4),
            "story flags (record [3] tail)"
        );
        assert_eq!(
            annotate_sc_offset(RETAIL_INVENTORY_OFFSET + 4),
            "inventory (record [3] tail)"
        );
    }

    #[test]
    fn parse_range_decimal_and_hex() {
        let r = parse_range("0..16", 32).unwrap();
        assert_eq!(r, 0..16);
        let r = parse_range("0x10..0x20", 32).unwrap();
        assert_eq!(r, 0x10..0x20);
        let r = parse_range("0x10..", 32).unwrap();
        assert_eq!(r, 0x10..32);
    }
}

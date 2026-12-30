//! The `asset` command line: the clap definition of every subcommand and
//! the value enums and parsers its arguments use.

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

use crate::field_disasm_cli;
use crate::move_disasm_cli;

/// Grouped index of the subcommand catalogue plus a copy-paste pipeline
/// example - the flat `--help` list is ~50 entries and unreadable without it.
pub(super) const AFTER_HELP: &str = "\
SUBCOMMAND GROUPS:
  Pipeline basics (start here):
    describe, decode, stream, extract, categorize, validate, account
  Game-data dumps (readable tables and exports):
    monster-archive (3D monsters, --glb), character-pack, battle-char-pack,
    item-tables, shop-stock, spell-names, steal-table, accessory-passive,
    sfx-table, new-game, level-up, worldmap-menu, summon-creatures,
    mode-table, move-power, element-affinity, slot-art
  RE scanners and bulk sweeps (reverse-engineering aids):
    scan, scan-stream, tim-scan, tim-catalog, tim-deep-catalog,
    tim-render-distinct, tmd-scan, clut-finder, stage, stage-scan,
    field-pack, field-pack-scan, effect-bundle, effect-bundle-scan,
    battle-data-pack, battle-data-pack-scan, player-anm, player-anm-scan,
    scene-v12, scene-v12-scan, man, man-scan, kingdom-slot, slot4-png,
    befect-cluster, find-overlay, summon-overlay, summon-readef, overlay,
    move-disasm
  Expansion packs (the port's modder content, no disc needed):
    expansion validate | bundle | unbundle | info

TYPICAL PIPELINE (from a disc image to per-entry files):
    disc-extract extract game.bin out/
    prot-extract extract out/PROT.DAT out/PROT --cdname out/CDNAME.TXT
    asset categorize out/PROT
    asset monster-archive out/PROT/0867_battle_data.BIN --id 1 --glb m.glb
  (or run `legaia-extract game.bin --out out` to do the first three steps
   plus sub-asset extraction in one shot)

Project docs: https://andrewaltimit.github.io/legend-of-legaia-re/";

#[derive(Parser)]
#[command(
    name = "asset",
    version = legaia_release_version::VERSION,
    about = "Inspect and extract Legend of Legaia game data from extracted PROT entries",
    after_help = AFTER_HELP
)]
pub(super) struct Cli {
    #[command(subcommand)]
    pub(super) cmd: Cmd,
}

#[derive(Subcommand)]
pub(super) enum Cmd {
    /// Print a container's table of contents (the player.lzs-style
    /// descriptor header: per-section type, size, and offset).
    Describe {
        /// Extracted PROT entry `.BIN` (from `prot-extract extract` /
        /// `legaia-extract`, see `extracted/PROT/`).
        input: PathBuf,
        /// Number of descriptors to read after the 8-byte meta (default 3).
        #[arg(long, default_value_t = 3)]
        count: usize,
    },
    /// Decode one section out of a container (`--type-size 0xTTSSSSSS --offset 0xNN --mode lzs|raw`).
    ///
    /// Take the values from an `asset describe` row of the same file.
    Decode {
        /// Extracted PROT entry `.BIN` (see `asset describe`).
        input: PathBuf,
        /// `(type<<24) | size` packed into a single u32, hex-prefixed (e.g. 0x02001000).
        #[arg(long, value_parser = parse_hex_u32)]
        type_size: u32,
        /// Byte offset within the input buffer.
        #[arg(long, value_parser = parse_hex_u32)]
        offset: u32,
        /// Payload encoding: `lzs` (compressed, the common case) or `raw`.
        #[arg(long, value_enum, default_value_t = ModeArg::Lzs)]
        mode: ModeArg,
        /// Write the decoded bytes here (default: print a summary only).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Scan every PROT entry directory, treating each file as a player.lzs
    /// container and reporting any that fully decode.
    Scan {
        /// Directory of extracted PROT entries (e.g. `extracted/PROT`).
        dir: PathBuf,
        /// Number of descriptors to read after the 8-byte meta (default 3).
        #[arg(long, default_value_t = 3)]
        count: usize,
    },
    /// Print a streaming-format file's chunk list (the DATA_FIELD-style
    /// container most scene bundles use): per-chunk type, size, and magic.
    Stream {
        /// Extracted PROT entry `.BIN` (see `extracted/PROT/`).
        input: PathBuf,
        /// Stop after this many chunks.
        #[arg(long, default_value_t = 4096)]
        max_chunks: usize,
    },
    /// Scan PROT entries for the streaming container format and report the
    /// ones that parse cleanly (terminator + all known types + magics match).
    ScanStream {
        /// Directory of extracted PROT entries (e.g. `extracted/PROT`).
        dir: PathBuf,
        /// Stop after this many chunks per entry.
        #[arg(long, default_value_t = 4096)]
        max_chunks: usize,
        /// Print only entries that fully validate.
        #[arg(long, default_value_t = false)]
        only_hits: bool,
        /// Minimum chunk count to consider an entry "interesting".
        #[arg(long, default_value_t = 2)]
        min_chunks: usize,
    },
    /// Extract sub-assets (textures, models, ...) from a streaming-format
    /// file. Each TIM_LIST and TMD chunk is unpacked and each sub-asset is
    /// written to `<out>/chunk{i}_{TYPE}/{j}.{ext}`.
    Extract {
        /// Extracted PROT entry `.BIN` that `asset scan-stream` reports as a
        /// streaming container.
        input: PathBuf,
        /// Output directory (created if missing).
        #[arg(short, long)]
        out: PathBuf,
        /// Also dump trailing data past the streaming terminator (if any) to
        /// `<out>/_trailer.bin` for later analysis. On by default; pass
        /// `--save-trailer=false` to skip the trailer file.
        #[arg(
            long,
            default_value_t = true,
            action = clap::ArgAction::Set,
            num_args = 0..=1,
            default_missing_value = "true"
        )]
        save_trailer: bool,
    },
    /// Classify every extracted PROT entry by format (TIM pack, scene
    /// bundle, LZS container, overlay code, ...). Runs each known parser and
    /// falls back to entropy/signature features. Emits a JSON report
    /// (default `<dir>/categorize.json`) plus a per-class summary.
    Categorize {
        /// Directory of extracted PROT entries (e.g. `extracted/PROT`).
        dir: PathBuf,
        /// JSON output path. Defaults to `<dir>/categorize.json`.
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// Print top-N first-u32 signatures across the whole directory.
        #[arg(long, default_value_t = 20)]
        top_signatures: usize,
        /// Print up to N example file names per class.
        #[arg(long, default_value_t = 5)]
        examples: usize,
        /// Only list entries matching this class name (e.g. `unknown_other`,
        /// `unknown_high_entropy`). The JSON output is also filtered. Useful
        /// for sweeping Unknown* clusters without wading through the full
        /// report. Names are the `snake_case` strings from `Class::name()`.
        #[arg(long)]
        filter_class: Option<String>,
        /// CDNAME.TXT path. When given, the per-file listing and a slot-
        /// histogram table are cross-referenced with CDNAME scene blocks.
        /// For each matching entry the output shows `<scene>+<slot>` where
        /// `slot` is the zero-based offset within the scene block. Entries
        /// that don't fall inside any named block show `<raw_idx>` instead.
        /// Used to cross-reference unknown clusters against scene names.
        #[arg(long)]
        cdname: Option<PathBuf>,
    },
    /// Hunt for the 0x801C0000-overlay file. For each PROT entry, scan the
    /// raw bytes AND the result of LZS-decoding (at several plausible output
    /// sizes) for MIPS code-likelihood (`jr $ra` density, `addiu sp,sp,-N`
    /// prologue density, byte entropy in the code range). Reports the
    /// top-N candidates ranked by score.
    FindOverlay {
        dir: PathBuf,
        /// Number of top candidates to print.
        #[arg(long, default_value_t = 25)]
        top: usize,
        /// LZS output sizes to try, comma-separated. Default covers the
        /// plausible overlay code range (32 KB .. 256 KB).
        #[arg(long, default_value = "32768,65536,98304,131072,196608,262144")]
        lzs_sizes: String,
    },
    /// Parse a per-summon stager overlay (extraction PROT 0903..=0913 player,
    /// 0914..=0923 evolved-Seru, 0927..=0934 high-summon, or the enemy boss
    /// block 0938/0940/0944/0961/0962/0966) into its move-VM part-record
    /// scene-graph: scan the `FUN_80021B04` + `FUN_80050ED4` spawn calls and
    /// print each part's record offset, mesh selector, flags, and bytecode
    /// span. Input is the raw overlay `.BIN`. Stager extraction files over-read
    /// into the following TOC entries - pass `--trim` with the entry's
    /// unique-content length (`(next_start_lba - start_lba) * 0x800`, accepts
    /// `0x` hex) to drop the neighbour bytes.
    SummonOverlay {
        input: PathBuf,
        /// Overlay link/load base (`*DAT_80010390`); default is the pinned
        /// shared summon-overlay buffer base.
        #[arg(long, value_parser = parse_hex_u32, default_value = "0x801F69D8")]
        base: u32,
        /// Trim the input to this many bytes before parsing (the entry's
        /// TOC-gap unique-content footprint). Value is **hex** - the `0x`
        /// prefix is optional, so `0x1800` and `1800` both mean 6144 bytes
        /// (a bare `6144` would be read as `0x6144`).
        #[arg(long, value_parser = parse_hex_u32)]
        trim: Option<u32>,
    },
    /// Parse a battle side-band streaming file - `summon.dat` (extraction PROT
    /// 0893) or `readef.DAT` (0894) - into its `0x10800`-byte slots and print
    /// each slot's class (texture / actor record / payload), texture layout,
    /// and attack-name string. `--texture-png-dir` additionally decodes every
    /// texture slot's 4bpp page through its first CLUT row to
    /// `slot_NNN.png`; `--action-id` prints which file + slot an action id
    /// streams from (the `FUN_801E295C` case-`0x32` banding).
    SummonReadef {
        /// Raw PROT 0893/0894 entry `.BIN`.
        input: PathBuf,
        /// Export texture slots as PNGs into this directory.
        #[arg(long)]
        texture_png_dir: Option<PathBuf>,
        /// CLUT sub-palette (16-color window) for 4bpp decode, 0..=15.
        #[arg(long, default_value_t = 0)]
        clut_sub: u8,
        /// Resolve an action id to its stream target and exit.
        #[arg(long)]
        action_id: Option<u8>,
    },
    /// Parse the battle-action per-move power table (runtime VA `0x801F4F5C`,
    /// read by `FUN_801dd0ac` for the arts/physical attacker roll) out of the
    /// raw PROT 0898 (battle-action overlay) `.BIN`. Prints each populated
    /// record's move id, decoded power (`+0` field `>> 2`), and raw bytes.
    MovePower {
        /// Raw PROT 0898 (battle-action overlay) entry `.BIN`.
        input: PathBuf,
        /// Emit the table as JSON instead of the text listing.
        #[arg(long)]
        json: bool,
        /// Emit the effect-id -> triggering-move inverse index (one row per
        /// `(space, id)` effect key) instead of the per-record listing.
        #[arg(long)]
        effect_index: bool,
    },
    /// Parse the 28-entry game-mode dispatch table (runtime VA `0x8007078C`)
    /// out of `SCUS_942.54`. Prints each mode's dev name, handler function
    /// pointer, parameter, and whether it routes through the shared per-frame
    /// handler. Recovers the index → retail-handler map from the disc.
    ModeTable {
        /// `SCUS_942.54` executable image.
        input: PathBuf,
        /// Emit the table as JSON instead of the text listing.
        #[arg(long)]
        json: bool,
    },
    /// Parse the battle element-affinity matrix (runtime VA `0x801F53E8`, read
    /// by `FUN_801dd864`) and the per-character element table (`0x801F5480`) out
    /// of the raw PROT 0898 (battle-action overlay) `.BIN`. Prints the 8×8
    /// matrix (`pct = matrix[attacker][defender]`) + each character's element.
    ElementAffinity {
        /// Raw PROT 0898 (battle-action overlay) entry `.BIN`.
        input: PathBuf,
        /// Emit the matrix + tables as JSON instead of the text listing.
        #[arg(long)]
        json: bool,
    },
    /// Print the Seru-magic side-effect table (`0x801F6870`): per summon
    /// element and magic-level band, the percent the damage finisher shaves
    /// off the target's stat on every hit (light row: the cure class) and the
    /// banner-string VA the stager installs. `legaia_game_tables::seru_side_effect`.
    SeruSideEffect {
        /// Raw PROT 0898 (battle-action overlay) entry `.BIN`.
        input: PathBuf,
        /// Emit the table as JSON instead of the text listing.
        #[arg(long)]
        json: bool,
    },
    /// Disc-wide formation census: for every monster id, how many MAN
    /// formation rows name it, split by the row's scripted-fight header byte
    /// and by random-region reachability - which fights (scripted / random)
    /// the enemy is met in, and so which stat-boost profile and Seru
    /// side-effect gates apply. `legaia_disc_audit::formation_census`.
    FormationCensus {
        /// `PROT.DAT`, or a directory of extracted PROT entries.
        input: PathBuf,
        /// Emit the census as JSON instead of the text listing.
        #[arg(long)]
        json: bool,
        /// List every scripted-fight row (non-zero header byte) instead:
        /// entry, MAN, row index, header bytes and monster ids - which row
        /// of a scene is which fight.
        #[arg(long)]
        flagged_rows: bool,
        /// List every row a random region (rate > 0) can roll instead, from
        /// the bundle MAN and every streamed MAN chunk alike: entry, MAN,
        /// row index, header bytes and monster ids.
        #[arg(long, conflicts_with = "flagged_rows")]
        random_rows: bool,
        /// List every row with a monster in it instead: entry, MAN, row
        /// index, header bytes and monster ids. A row neither list above
        /// holds is one a script engages with a zero header byte, or none.
        #[arg(long, conflicts_with_all = ["flagged_rows", "random_rows"])]
        all_rows: bool,
    },
    /// Print the player Seru-magic summon → namesake `battle_data` creature map
    /// (`legaia_actor_formats::summon_creatures`, recovered from the disc by mesh
    /// identity). A static table, so no disc input is required; pass `--scus` to
    /// annotate each row with the summon's spell name.
    SummonCreatures {
        /// Optional `SCUS_942.54` image - adds each summon's spell name.
        #[arg(long)]
        scus: Option<PathBuf>,
        /// Emit the map as JSON instead of the text listing.
        #[arg(long)]
        json: bool,
    },
    /// Scan PROT entries (raw + LZS-decoded) for embedded PSX TIMs.
    /// Reports per-entry hit counts; with `--out` extracts each TIM to
    /// `<out>/<entry>/raw_off<HEX>_<W>x<H>_<BPP>bpp.tim` (or
    /// `lzs<i>_off<HEX>_<W>x<H>_<BPP>bpp.tim`).
    TimScan {
        /// Directory of extracted PROT entries (e.g. `extracted/PROT`).
        dir: PathBuf,
        /// CDNAME.TXT for nicer names. Optional.
        #[arg(long)]
        cdname: Option<PathBuf>,
        /// Print only entries with at least one hit.
        #[arg(long, default_value_t = false)]
        only_hits: bool,
        /// Extract every found TIM into this directory.
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Flat-scan a whole PROT.DAT image for standard PSX TIMs (jPSXdec
    /// parity) and emit a definitive per-TIM catalog keyed by a stable id
    /// (= jPSXdec's `PROT.DAT[<id>]` item index). Each row maps the TIM to
    /// its owning PROT entry + byte offset, with dimensions, CLUT count,
    /// byte length, and an FNV fingerprint. Unlike `tim-scan` (per-entry,
    /// lenient) this catches TIMs in the unindexed system-UI gap and applies
    /// strict validation so the result is the clean, jPSXdec-equivalent set.
    TimCatalog {
        /// Flat PROT.DAT image (e.g. `extracted/PROT.DAT`).
        prot: PathBuf,
        /// Write the catalog as JSON to this path. Default prints a table.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Also print the count + rollup digest (the value the disc-gated
        /// regression pins).
        #[arg(long, default_value_t = false)]
        rollup: bool,
    },
    /// Deep TIM catalog: LZS-decompress every PROT entry and catalog the
    /// standard PSX TIMs found inside the decoded sections - the compressed
    /// character / scene textures the flat `tim-catalog` (raw-bytes only)
    /// can't see. Each row is keyed by `(entry, lzs-section, offset-in-
    /// section)` with dimensions, CLUT count, byte length, and an FNV
    /// fingerprint of the DECODED bytes. A hit is admitted only when the
    /// decoded bytes strict-parse AND decode to RGBA (LZS "decodes without
    /// error" is never a validity signal).
    TimDeepCatalog {
        /// PROT.DAT image (e.g. `extracted/PROT.DAT`).
        prot: PathBuf,
        /// Write the catalog as TSV (`.tsv`) or JSON to this path. Default
        /// prints a table.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Also print the count + rollup digest (the value the disc-gated
        /// regression pins).
        #[arg(long, default_value_t = false)]
        rollup: bool,
    },
    /// Battle-texture catalog: the headerless 4bpp character-art blocks in
    /// the player battle files (PROT entries 863..866). These are NOT TIMs -
    /// no magic, no header, geometry supplied by the loader's static rect
    /// table - so neither `tim-catalog` nor `tim-deep-catalog` can see them.
    /// Each row is keyed by `(entry, record, section, pool offset)` with
    /// dimensions, palette counts, byte length and an FNV fingerprint. A
    /// block is admitted only when its declared extent lands exactly on the
    /// end of its record (or, for the two chained `record[0]` blocks, on the
    /// next block's offset).
    BattleTextureCatalog {
        /// PROT.DAT image (e.g. `extracted/PROT.DAT`).
        prot: PathBuf,
        /// `SCUS_942.54` image, to label each block with the equipment its
        /// art belongs to instead of a bare id.
        #[arg(long)]
        scus: Option<PathBuf>,
        /// Write the catalog as TSV (`.tsv`) or JSON to this path. Default
        /// prints a table.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Also print the count + rollup digest (the value the disc-gated
        /// regression pins).
        #[arg(long, default_value_t = false)]
        rollup: bool,
    },
    /// Decode each DISTINCT cataloged TIM (raw + deep, deduped by content
    /// fingerprint) to a PNG plus a manifest, for local inspection /
    /// categorization. Output is decoded pixel data - keep it local, never
    /// commit it. Used to drive the `tim_labels` visual-categorization pass.
    TimRenderDistinct {
        /// PROT.DAT image (e.g. `extracted/PROT.DAT`).
        prot: PathBuf,
        /// Output directory; receives `<fnv>.png` per distinct texture and a
        /// `manifest.tsv`.
        #[arg(long)]
        out: PathBuf,
        /// Which tier(s) to render.
        #[arg(long, value_enum, default_value_t = RenderTier::Both)]
        tier: RenderTier,
    },
    /// Scan PROT entries (raw + LZS-decoded) for embedded Legaia TMDs.
    /// Reports per-entry hit counts and total verts/prims; with `--out`
    /// extracts each found TMD to `<out>/<entry>/raw_off<H>.tmd` (or
    /// `lzs<i>_off<H>.tmd` for LZS-section hits).
    TmdScan {
        /// Directory of extracted PROT entries (e.g. `extracted/PROT`).
        dir: PathBuf,
        /// CDNAME.TXT for nicer names. Optional.
        #[arg(long)]
        cdname: Option<PathBuf>,
        /// Print only entries with at least one hit.
        #[arg(long, default_value_t = false)]
        only_hits: bool,
        /// Extract every found TMD into this directory.
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Walk `tim_scan/<entry>/*.tim` under `extracted/` and report every
    /// TIM that places its CLUT or image at the requested VRAM cell. Used
    /// to discover which PROT entry provides a missing CLUT row that a
    /// character mesh references - the runtime asset chain spreads CLUT rows
    /// across several PROT entries, and this is the
    /// principled discovery step before adding the TIM dir to the viewer's
    /// `--vram-extra-dir` set.
    ClutFinder {
        /// `extracted/` root (must contain `tim_scan/`).
        #[arg(long, default_value = "extracted")]
        extracted_root: PathBuf,
        /// VRAM X coordinate (in 16-bit framebuffer units, 0..1024).
        x: u16,
        /// VRAM Y coordinate (0..512).
        y: u16,
        /// When set, only report TIMs whose CLUT covers the cell. Default
        /// reports BOTH CLUT and image cell hits, since a character mesh
        /// might reference either.
        #[arg(long, default_value_t = false)]
        clut_only: bool,
    },
    /// Inspect a stage-geometry PROT entry: detect the records table,
    /// pick the vertex pool side, print the first/last few records resolved
    /// to vertex indices, and a sample of the vertex pool.
    Stage {
        input: PathBuf,
        /// Number of records to print from the head of the table.
        #[arg(long, default_value_t = 8)]
        head: usize,
        /// Number of vertices to print from the head of the pool.
        #[arg(long, default_value_t = 8)]
        verts: usize,
        /// Optional output: write a wavefront-style OBJ of the wireframe
        /// quads (each record becomes 4 line segments - `l` directives).
        #[arg(short, long)]
        obj_out: Option<PathBuf>,
    },
    /// Bulk-scan a directory of PROT entries for stage-geometry tables.
    /// Reports per-entry records / pool size / how many records resolve to
    /// in-range vertex indices.
    StageScan {
        dir: PathBuf,
        /// CDNAME.TXT for nicer entry titles. Optional.
        #[arg(long)]
        cdname: Option<PathBuf>,
        /// Print only entries with at least one record table.
        #[arg(long, default_value_t = true)]
        only_hits: bool,
    },
    /// Inspect a single PROT entry for the field-pack container shape
    /// (the scene texture pack at raw-TOC `+4` of a block - an `container-formats::pack`,
    /// optionally behind a DATA_FIELD chunk header). Reports the pack table,
    /// the member summary, and bytes-after-table.
    FieldPack {
        input: PathBuf,
        /// Print all 97 slot offsets/sizes (otherwise only first/last 8).
        #[arg(long, default_value_t = false)]
        all_slots: bool,
        /// Group slots by size and print the buckets in size-descending
        /// order. Slots in the same bucket are the same kind of record -
        /// the schema is byte-identical across every field-pack instance,
        /// so the cluster output is a static index of slot semantics.
        #[arg(long, default_value_t = false)]
        groups: bool,
    },
    /// Bulk-scan a directory of PROT entries for the field-pack format.
    /// Reports per-entry preamble size, table offset, and bytes-after-table.
    FieldPackScan {
        dir: PathBuf,
        /// Print only entries that match.
        #[arg(long, default_value_t = false)]
        only_hits: bool,
    },
    /// Inspect a single PROT entry for the "effect-bundle" shape: a type-0x02
    /// (TMD pack) DATA_FIELD chunk header `0x02018B0C` over a pack of 29 TMDs
    /// (see docs/formats/effect.md). Reports preamble size, the header words,
    /// and the slot summary.
    EffectBundle {
        input: PathBuf,
        /// Print all 28 slot offsets/sizes (otherwise only first/last 8).
        #[arg(long, default_value_t = false)]
        all_slots: bool,
    },
    /// Bulk-scan a directory of PROT entries for the effect-bundle format.
    /// Reports per-entry preamble size, table offset, and bytes-after-table.
    EffectBundleScan {
        dir: PathBuf,
        /// Print only entries that match.
        #[arg(long, default_value_t = false)]
        only_hits: bool,
    },
    /// Inspect a single PROT entry as a battle_data pack: list the record
    /// table, LZS-decode each record, and report which records hold a
    /// Legaia TMD. With `--out`, dumps the decompressed payload of every
    /// record to disk for downstream inspection.
    BattleDataPack {
        input: PathBuf,
        /// Optional output directory; written as `rec<NN>_id<HH>.bin` per
        /// record (decoded bytes; TMD at offset 0x20 when present).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Bulk-scan a directory of PROT entries for the battle_data pack format.
    /// Reports per-entry record count, decoded-payload total, and the number
    /// of records that hold a recognizable Legaia TMD.
    BattleDataPackScan {
        dir: PathBuf,
        /// CDNAME.TXT for nicer entry titles. Optional.
        #[arg(long)]
        cdname: Option<PathBuf>,
        /// Print only entries that match.
        #[arg(long, default_value_t = true)]
        only_hits: bool,
    },
    /// List every monster's name and battle stats, or export one monster's
    /// 3D mesh / texture / animations (`--id N` with `--obj`, `--texture-png`
    /// or `--glb`). Reads the monster archive (PROT entry `0867_battle_data`).
    MonsterArchive {
        /// PROT entry 867 bytes (use the extended-footprint extract, e.g.
        /// `extracted/PROT/0867_battle_data.BIN`).
        input: PathBuf,
        /// Decode only this monster id (1-based).
        #[arg(long)]
        id: Option<u16>,
        /// Export the monster's embedded 3D mesh (the TMD at record +0x04) as
        /// a Wavefront OBJ to this path. Requires `--id`.
        #[arg(long)]
        obj: Option<PathBuf>,
        /// Export the monster's decoded texture page (the pool at record +0x08)
        /// as a PNG to this path. Requires `--id`.
        #[arg(long)]
        texture_png: Option<PathBuf>,
        /// Palette index (`cba & 0x3F`) to bake the texture PNG with. Defaults
        /// to the first textured prim's palette.
        #[arg(long)]
        palette: Option<usize>,
        /// List the monster's decoded action animations (part/frame counts and
        /// the idle action's per-object motion ranges). Requires `--id`.
        #[arg(long)]
        anim: bool,
        /// Export the monster's mesh + texture + all action animations as a
        /// binary glTF (`.glb`) to this path - a universal format that carries
        /// geometry, material, and animation together. Requires `--id`.
        #[arg(long)]
        glb: Option<PathBuf>,
        /// LZS-decode the monster's whole slot and write the raw decoded block
        /// (stat record head + name string + mesh + animations) to this path.
        /// Edit it there, then put it back with `--write-block`. Requires
        /// `--id`.
        #[arg(long)]
        dump_block: Option<PathBuf>,
        /// Re-pack an edited decoded block (from `--dump-block`) into the
        /// monster's `0x14000`-byte slot and rewrite the input archive file in
        /// place. Requires `--id`.
        #[arg(long)]
        write_block: Option<PathBuf>,
    },
    /// Decode the player-character mesh pack at PROT entry `0874_befect_data`
    /// (§0). Prints the 5-slot shape (Vahn / Noa / Gala / + 2 auxiliary slots)
    /// with disc-form `nobj` and TMD body sizes; optionally applies the
    /// FUN_8001EBEC equipment-swap patch and writes the resulting TMD bytes.
    CharacterPack {
        /// PROT entry 874 bytes (extended footprint).
        input: PathBuf,
        /// Slot 0..=4 to inspect / patch (omit to print all).
        #[arg(long)]
        slot: Option<usize>,
        /// Equipment toggle byte (0 → group 11 template, anything else → group
        /// 10 template). Mirrors the per-character byte at record offsets
        /// 0x196 / 0x199 / 0x19B. Requires `--slot` and only applies to the
        /// 3 active-party slots (0..=2).
        #[arg(long)]
        equip: Option<u8>,
        /// Write the patched (or raw, if `--equip` is omitted) TMD body for
        /// `--slot` to this path. Format = disc-form Legaia TMD; parses with
        /// `legaia_tmd::parse`.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Decode the battle-form character mesh pack at PROT entry
    /// `1204_other5`: five `TMD2` (asset type `0x09`) streaming chunks. The
    /// eight 256x256 4bpp character TIM atlases are the **sibling entry**
    /// `1205_other5` - pass it with `--atlas-entry` to decode those too.
    /// This is the party's in-battle mesh set (Vahn / Noa / Gala + 2 extra
    /// fighters); the Baka Fighter fist-fight minigame reuses the same pack.
    /// The field-form pack (`character-pack`, PROT 0874 §0) is field-only.
    BattleCharPack {
        /// PROT entry 1204 bytes (the five TMD2 chunks).
        input: PathBuf,
        /// PROT entry 1205 bytes (the eight TIM chunks). Omit to inspect the
        /// meshes only.
        #[arg(long)]
        atlas_entry: Option<PathBuf>,
        /// Slot 0..=4 to inspect (omit to print all).
        #[arg(long)]
        slot: Option<usize>,
        /// Write the raw TMD body for `--slot` to this path (only with `--slot`).
        #[arg(long)]
        out_tmd: Option<PathBuf>,
        /// Atlas 0..=7 to write to `--out-tim` (needs `--atlas-entry`).
        #[arg(long)]
        atlas: Option<usize>,
        /// Write the raw TIM bytes of `--atlas` to this path.
        #[arg(long)]
        out_tim: Option<PathBuf>,
    },
    /// Decode the field-character texture pack at PROT 0874 **section 2**
    /// (the third LZS descriptor of `player.lzs`). Lists the eight TIM
    /// entries with their VRAM image / CLUT rects. Entries 1/2/3 are the
    /// Vahn/Noa/Gala field atlas pages (texpage `(832,256)`, CLUT row 478).
    /// With `--out-tim <PATH>` + `--entry <N>`, writes that entry's raw TIM.
    FieldCharTex {
        /// PROT entry 874 bytes (`extracted/PROT/0874_befect_data.BIN`).
        input: PathBuf,
        /// Entry 0..=7 to write to `--out-tim` (only with `--out-tim`).
        #[arg(long)]
        entry: Option<usize>,
        /// Write the raw TIM bytes of `--entry` to this path.
        #[arg(long)]
        out_tim: Option<PathBuf>,
    },
    /// Find every player-character animation bundle inside one PROT entry.
    /// Decodes the entry as a `parse_player_lzs`-shaped container, walks each
    /// type-0x05 ("MOVE") section, LZS-decompresses it, and reports
    /// containers that parse as canonical ANM data (records starting with
    /// `marker_1 = 0x080C`). With `--out`, writes each bundle's decoded
    /// bytes to `<out>/<entry>_sect<i>.anm`.
    PlayerAnm {
        /// PROT entry to inspect (e.g. `extracted/PROT/0004_town01.BIN`).
        input: PathBuf,
        /// `parse_player_lzs` descriptor count (typically 3, 5, 6, or 7).
        #[arg(long, default_value_t = 6)]
        desc_count: usize,
        /// Write each cleanly-parsed bundle's LZS-decoded bytes here.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Bulk-scan every PROT entry under `dir` for player-ANM bundles. Reports
    /// per-entry record count + decoded-bytes for each type-0x05 section that
    /// parses cleanly. With `--cdname`, prefixes each line with the CDNAME
    /// scene label.
    PlayerAnmScan {
        dir: PathBuf,
        /// CDNAME.TXT for nicer entry titles. Optional.
        #[arg(long)]
        cdname: Option<PathBuf>,
        /// `parse_player_lzs` descriptor count.
        #[arg(long, default_value_t = 6)]
        desc_count: usize,
    },
    /// Inspect a single PROT entry as a scene v12 table: print the header
    /// fields, the inline records at `+0x14`, and a summary of the sister
    /// prescript (the NEXT PROT entry - `0x800` is this entry's size, not a
    /// field inside it).
    SceneV12 {
        input: PathBuf,
        /// Print every event-script record's bytecode head (first 16 bytes)
        /// instead of just the count and frame-opener rate.
        #[arg(long, default_value_t = false)]
        scripts: bool,
        /// Maximum script records to print when `--scripts` is on.
        #[arg(long, default_value_t = 16)]
        max_scripts: usize,
    },
    /// Bulk-scan a directory of PROT entries for the scene_v12_table format.
    /// Reports per-entry `N` / `param` / inline-records group counts /
    /// script-record count / frame-opener rate. With `--cdname`, prefixes
    /// each line with the CDNAME scene label.
    SceneV12Scan {
        dir: PathBuf,
        /// CDNAME.TXT for nicer entry titles. Optional.
        #[arg(long)]
        cdname: Option<PathBuf>,
        /// Print only entries that match.
        #[arg(long, default_value_t = true)]
        only_hits: bool,
    },
    /// Parse the world-map quick-travel menu out of a `SCUS_942.54`
    /// executable: the 16-entry landmark name table at `DAT_80073B18`
    /// plus the 6-byte placement records at `DAT_80073A98`. Prints either
    /// a human-readable table or the same JSON shape the web viewer
    /// consumes (with `--json`).
    WorldmapMenu {
        /// Path to `SCUS_942.54` (typically `extracted/SCUS_942.54`).
        scus: PathBuf,
        /// Emit machine-readable JSON instead of the formatted table.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// List every item id with its name plus the consumable effect or
    /// equipment stat bonuses, read from the game executable.
    /// Format docs:
    /// https://andrewaltimit.github.io/legend-of-legaia-re/formats/item-effect-table.html
    ItemTables {
        /// Path to `SCUS_942.54` (extracted from the disc, typically
        /// `extracted/SCUS_942.54`).
        scus: PathBuf,
        /// Only print equippable items.
        #[arg(long, default_value_t = false)]
        equipment_only: bool,
        /// Only print usable consumables.
        #[arg(long, default_value_t = false)]
        consumables_only: bool,
    },
    /// Dump every town gold shop's inventory, joining the on-disc stock to
    /// item names and prices.
    ///
    /// The stock is NOT a shop table: it is inline in each scene's MAN
    /// field-VM script (op `0x49` sub-op `0`), alongside that scene's chests
    /// and doors. Names and prices come from the separate static item record
    /// table in `SCUS_942.54` (`DAT_80074368`, `0xC` stride; the price is the
    /// `u16` at `+2`). This command joins the two.
    ///
    /// Two things worth knowing before you try to reproduce it by hand:
    ///
    /// 1. Sites are found by SCANNING the decompressed MAN for the op-`0x49`
    ///    signature, not by walking the script. A shop's `0x49` is often gated
    ///    behind a dialogue confirm-picker whose option-jump table desyncs a
    ///    linear disassembler before it reaches the op (Biron Monastery's
    ///    Corey vendor), so a walk silently misses shops.
    /// 2. A record's `count` over-counts. It includes a trailing run of
    ///    unsellable price-`0` template ids ("Ra-Seru Meta $N" placeholders),
    ///    which the shop UI never shows. Output prints both numbers -
    ///    "decodes 10 ids, sells 7" - and flags the tail rather than hiding it.
    ///
    /// Format docs:
    /// https://andrewaltimit.github.io/legend-of-legaia-re/subsystems/shop.html
    ShopStock {
        /// Path to `PROT.DAT` (e.g. `extracted/PROT.DAT`, as written by
        /// `disc-extract extract <bin> extracted/` or `legaia-extract`).
        /// NOT a raw `.bin` disc image. (`--disc` is a compatible alias.)
        #[arg(long, alias = "disc")]
        prot: PathBuf,
        /// Path to `SCUS_942.54` - the source of item names and prices.
        #[arg(long)]
        scus: PathBuf,
        /// Path to `CDNAME.TXT`, so each shop reports the scene it came from.
        #[arg(long)]
        cdname: Option<PathBuf>,
        /// Only scenes whose CDNAME block name matches (exact, else substring).
        #[arg(long)]
        scene: Option<String>,
        /// Only this PROT **extraction** entry index (the `NNNN` in
        /// `extracted/PROT/NNNN_*.BIN`).
        #[arg(long)]
        entry: Option<u32>,
        /// Emit JSON instead of a formatted listing.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// List every spell/art with its name, MP cost and target, read from the
    /// game executable. Format docs:
    /// https://andrewaltimit.github.io/legend-of-legaia-re/formats/spell-table.html
    SpellNames {
        /// Path to `SCUS_942.54` (extracted from the disc, typically
        /// `extracted/SCUS_942.54`).
        scus: PathBuf,
        /// Emit JSON (an array of `{id, name, mp, target}`) instead of text.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// List what each monster can have stolen from it (the Evil God Icon
    /// steal table), joining each stolen item id to its name. Read from the
    /// game executable. Format docs:
    /// https://andrewaltimit.github.io/legend-of-legaia-re/formats/steal-table.html
    StealTable {
        /// Path to `SCUS_942.54` (extracted from the disc).
        scus: PathBuf,
        /// Print every monster id, including non-stealable rows.
        #[arg(long, default_value_t = false)]
        all: bool,
        /// Emit JSON (an array of `{monster_id, chance_pct, item_id, item_name}`).
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// List the accessory ("Goods") passive effects (64 slots), read from
    /// the game executable. Format docs:
    /// https://andrewaltimit.github.io/legend-of-legaia-re/formats/accessory-passive-table.html
    AccessoryPassive {
        /// Path to `SCUS_942.54` (extracted from the disc).
        scus: PathBuf,
        /// Emit JSON (an array of `{index, name, party_wide, boosts}`).
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// List the 100 sound-effect cue descriptors (voice program, ADSR,
    /// mixer channel), read from the game executable. Format docs:
    /// https://andrewaltimit.github.io/legend-of-legaia-re/formats/sfx-table.html
    SfxTable {
        /// Path to `SCUS_942.54` (extracted from the disc).
        scus: PathBuf,
        /// Emit JSON (an array of `{id, ...descriptor}`) instead of text.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Show the new-game starting party (levels, stats, equipment) and
    /// starting inventory, read from the game executable. Format docs:
    /// https://andrewaltimit.github.io/legend-of-legaia-re/formats/new-game-table.html
    NewGame {
        /// Path to `SCUS_942.54` (extracted from the disc).
        scus: PathBuf,
        /// Emit JSON (`{party: [...], inventory: [...]}`) instead of text.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Show each character's stat-growth parameters and XP-per-level
    /// thresholds, read from the game executable. Project docs:
    /// https://andrewaltimit.github.io/legend-of-legaia-re/
    LevelUp {
        /// Path to `SCUS_942.54` (extracted from the disc).
        scus: PathBuf,
        /// Emit JSON (`{growth: [...], xp_thresholds: [...]}`) instead of text.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Render a kingdom's slot-4 payload (or a raw decoded slot-4 .bin) to a
    /// top-down PNG under the falsified polyline / "wireframe" reading. Slot 4
    /// is the world-map ANM animation bank (`docs/formats/world-map-overlay.md`);
    /// this view is kept as the diagnostic behind that falsification. The output uses the same per-body color palette
    /// as the WebGL world-overview viewer so a PNG screenshot can be
    /// visually diffed against the in-browser render.
    ///
    /// Two input modes:
    ///   - `--input <PROT>.BIN` : a kingdom PROT entry; LZS-decodes slot 4.
    ///   - `--from-raw <slot4>.bin`: a previously-decoded slot-4 payload
    ///     (e.g. dumped from live RAM via the PCSX-Redux autorun).
    ///
    /// Optional `--placements <world-overview.json>` overlays the kingdom's
    /// MAN-asset placements as dots so you can verify landmarks sit inside
    /// the (falsified) coastline-curve reading.
    Slot4Png {
        /// Kingdom PROT entry to decode. Mutually exclusive with `--from-raw`.
        #[arg(long)]
        input: Option<PathBuf>,
        /// Already-decoded slot-4 .bin (e.g. RAM dump). Mutually exclusive
        /// with `--input`.
        #[arg(long)]
        from_raw: Option<PathBuf>,
        /// Output PNG path.
        #[arg(short, long)]
        out: PathBuf,
        /// `site/world-overview.json` (or world-overview-live.json) used
        /// for an optional placement-scatter overlay. The kingdom key is
        /// derived from `--kingdom`.
        #[arg(long)]
        placements: Option<PathBuf>,
        /// Kingdom key for the placement overlay (`drake` / `sebucus` /
        /// `karisto`). Ignored when `--placements` is absent.
        #[arg(long, default_value = "drake")]
        kingdom: String,
        /// PNG width in pixels.
        #[arg(long, default_value_t = 1024)]
        width: u32,
        /// PNG height in pixels.
        #[arg(long, default_value_t = 1024)]
        height: u32,
        /// Pixel margin around the world bbox.
        #[arg(long, default_value_t = 16)]
        margin: u32,
        /// Render only this body index (0..N-1). Useful for isolating
        /// body 12 in Drake from the noisy
        /// inner contours.
        #[arg(long)]
        only_body: Option<usize>,
        /// Frame the camera on a single body's bbox instead of the full
        /// slot-4 extent. When set, body 13's full-extent (kind-4) records are
        /// skipped from the camera fit, so the inner contours fill
        /// the canvas instead of compressing into a corner.
        #[arg(long)]
        frame_body: Option<usize>,
        /// Close each polyline back to its first vertex. Off by default
        /// (slot-4 groups are open polylines, not closed polygons).
        #[arg(long, default_value_t = false)]
        close_polylines: bool,
        /// Polyline-construction mode. `row` connects each group's
        /// records in order (matches the WebGL world-overview viewer).
        /// `col` connects each record-slot's value across groups.
        /// `pairs` emits each consecutive pair of records as one line
        /// segment (so `count_a = 10` becomes 5 segments per group);
        /// useful for the slot-4 contour-pair hypothesis.
        /// `grid` draws the body as a `count_a` x `count_b` heightfield
        /// quad mesh (both row and column edges) - the most likely
        /// topology for slot-4 body 12.
        /// `points` is topology-free - one dot per record, no line
        /// segments at all. Use `points` for raw-data validation.
        #[arg(long, default_value = "row")]
        style: String,
        /// Output 2D axes as a two-character string from `x|y|z`.
        /// Default `xz` (top-down map). Try `xy` or `zy` to see whether
        /// a body has 3D side-view structure that XZ flattens away -
        /// Drake bodies 9 / 11 / 12 reveal coherent silhouettes only in
        /// the non-default projections.
        #[arg(long, default_value = "xz")]
        axes: String,
    },
    /// Decode one slot of a kingdom-bundle PROT entry (map01 / map02 / map03).
    ///
    /// Locates the 7-asset table, LZS-decodes the requested slot, and prints
    /// a structural summary. When `slot=4` (the world-map ANM animation bank,
    /// `docs/formats/world-map-overlay.md`), also dumps the per-body inventory
    /// of the falsified polyline reading. Optional `--out` writes the raw
    /// decoded bytes; optional `--wireframe-obj` writes that polyline reading
    /// as a Wavefront OBJ.
    KingdomSlot {
        /// Path to a kingdom PROT entry buffer (e.g. `extracted/PROT/0085_xxx.BIN`).
        input: PathBuf,
        /// Slot index (0..7). Slot 4 = the world-map ANM animation bank.
        #[arg(long, default_value_t = 4)]
        slot: u8,
        /// Write the raw decoded bytes to this path.
        #[arg(long)]
        out: Option<PathBuf>,
        /// When `slot=4`: write the falsified polyline reading as a Wavefront OBJ (lines only).
        #[arg(long)]
        wireframe_obj: Option<PathBuf>,
    },
    /// Print the boot path's overlay / side-band resolution table: which
    /// `PROT.DAT` entry each loader parameter names, what the slot-B default
    /// picker chooses per (summon-render flag, suppression) pair, and the
    /// sector rounding the scene-bundle loader applies.
    ///
    /// The engine installs no retail overlays - it reimplements their contents
    /// in Rust - so this is the preservation view of a decision the boot path
    /// makes and the port never has to.
    BootOverlay {
        /// Directory of extracted PROT entries (`extracted/PROT`). With it,
        /// every resolved index is reported with the entry file it names.
        #[arg(long)]
        prot_dir: Option<PathBuf>,
    },
    /// Print the casino slot machine's 3D scene from the **fixed-point**
    /// kernels: the reel cylinder's per-face (y, z, shade), and - with
    /// `--art` - the dot-matrix message bank plus what the per-frame composer
    /// puts on the marquee.
    ///
    /// The browser play page redoes the same maths in floating point off this
    /// module's constants; this is the reference that difference can be
    /// measured against instead of assumed away.
    SlotScene {
        /// The slot overlay PROT entry (`extracted/PROT/0975_*.BIN`).
        overlay: PathBuf,
        /// The slot art pack PROT entry (`extracted/PROT/1200_*.BIN`), which
        /// carries the dot-matrix page the message bank is cut out of.
        #[arg(long)]
        art: Option<PathBuf>,
        /// How many of the composer's sample frames to walk.
        #[arg(long, default_value_t = 5)]
        frames: usize,
    },
    /// Export the slot machine's art + data as PNGs and a JSON manifest -
    /// the feed for the VRChat world kit's cabinet builder
    /// (`scripts/vrchat-world/`): reel symbols + bonus numerals (each through
    /// its own CLUT), lamps / medallions / pedestals / marquee billboards,
    /// the 21 dot-matrix messages, the paytable board and the digit strip.
    ///
    /// The output is decoded from your disc's data - keep it out of any repo,
    /// like `extracted/` itself.
    SlotArt {
        /// The slot overlay PROT entry (`extracted/PROT/0975_*.BIN`).
        overlay: PathBuf,
        /// The slot art pack PROT entry (`extracted/PROT/1200_*.BIN`).
        art: PathBuf,
        /// Output directory (created if missing).
        #[arg(long, default_value = "slot-art")]
        out: PathBuf,
    },
    /// Inspect one PROT entry's MAN (asset type 0x03) sub-asset:
    /// LZS-decode the third descriptor of a `scene_asset_table` bundle
    /// and walk the multi-section header at FUN_8003AEB0. Prints the
    /// header fields, every section's offset+length, and (when `--with-encounter`)
    /// decodes section 0 as the encounter section (FUN_8003A110).
    Man {
        /// PROT entry (`extracted/PROT/0086_map01.BIN`).
        input: PathBuf,
        /// Also decode and print the section-0 (encounter) interior.
        #[arg(long, default_value_t = false)]
        with_encounter: bool,
        /// Limit how many formation records to print when `--with-encounter`.
        #[arg(long, default_value_t = 16)]
        max_formations: usize,
        /// Limit how many region records to print when `--with-encounter`.
        #[arg(long, default_value_t = 16)]
        max_regions: usize,
    },
    /// Bulk-scan a directory of PROT entries for the MAN multi-section
    /// shape (asset 0x03 inside `scene_asset_table` bundles). Reports
    /// per-scene the partition counts, encounter-section offset, and
    /// section 1..4 lengths.
    ManScan {
        dir: PathBuf,
        /// CDNAME.TXT for nicer entry titles. Optional.
        #[arg(long)]
        cdname: Option<PathBuf>,
        /// Emit JSON instead of a formatted table.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Disassemble field-VM bytecode (the `FUN_801DE840` opcode set): a raw
    /// script body, a prescript container's records, or a PROT.DAT sweep for
    /// FMV triggers. Inputs come from the extraction pipeline. A scene's
    /// genuine per-scene scripts live LZS-packed in its MAN sub-asset, not in
    /// the prescript containers - read those with
    /// `legaia-engine man-scripts --scene NAME --disc <bin>`.
    FieldDisasm {
        #[command(subcommand)]
        cmd: field_disasm_cli::FieldDisasmCmd,
    },
    /// Walk **move-VM** programs (`FUN_80023070`'s u16 bytecode, `0x2F`
    /// overlay sub-ops included) and print each instruction with its width
    /// and the actor fields it writes: one program or record in a raw
    /// buffer (`file`), every spawn record of a slot-B cast / summon module
    /// (`slot-b`), or a scene prescript stager table (`prescript`).
    MoveDisasm {
        #[command(subcommand)]
        cmd: move_disasm_cli::MoveDisasmCmd,
    },
    /// A field scene's **navigation facts** as JSON, for an offline route
    /// planner (`scripts/pcsx-redux/plan_walk_route.py`): the `.MAP`
    /// collision grid, every trigger record (primary block and fallback
    /// window), the MAN's scene-change sites with their partition-2 slots,
    /// and the partition-1 placements. Output is disc-derived: keep it out
    /// of the repository.
    SceneNav {
        /// `extracted/PROT.DAT`.
        #[arg(long, default_value = "extracted/PROT.DAT")]
        prot: PathBuf,
        /// `extracted/CDNAME.TXT`.
        #[arg(long, default_value = "extracted/CDNAME.TXT")]
        cdname: PathBuf,
        /// CDNAME scene labels (`koin1`, `kor3`, ...).
        #[arg(required = true)]
        scenes: Vec<String>,
    },
    /// Disc-wide field-VM **opcode census**: walk every scene MAN (the
    /// bundle's and every streaming variant's) plus every raw event-script
    /// carrier, decode the bytecode, and count occurrences per opcode - with
    /// `0x4C` / `0x43` / `0x45` / `0x49` / `0x34` broken out by sub-arm.
    /// Answers "does any shipped scene carry op X" for an arbitrary op, which
    /// no byte scan can (every opcode value occurs inside message text).
    FieldOpCensus {
        /// Directory of extracted PROT entries (e.g. `extracted/PROT`).
        dir: PathBuf,
        /// CDNAME.TXT, for the scene-name column.
        #[arg(long)]
        cdname: Option<PathBuf>,
        /// Write the per-carrier x per-op table here as CSV.
        #[arg(long)]
        csv: Option<PathBuf>,
        /// Write every clean instruction here as CSV: its scene, record, offset,
        /// op, jump targets and message text (game text: keep it local).
        #[arg(long)]
        sites: Option<PathBuf>,
        /// Report only this op (`4C CF`, `4CCF`, `39`), listing its carriers.
        #[arg(long)]
        only: Option<String>,
        /// With `--only`: print the decoded neighbourhood of every clean hit.
        #[arg(long, default_value_t = false)]
        context: bool,
    },
    /// Targeted validation: walk PROT entries that correspond to the first
    /// entry of each named CDNAME block. Each is tested with strict layout
    /// and (when applicable) magic checks.
    Validate {
        /// Directory of extracted PROT entries (e.g. `extracted/PROT`).
        dir: PathBuf,
        /// CDNAME.TXT path (block boundaries). If absent, scan ALL entries.
        #[arg(long)]
        cdname: Option<PathBuf>,
        /// Try this many descriptor counts; report the best.
        #[arg(long, default_value = "1,2,3,4,8,16,32")]
        counts: String,
        /// Print only blocks whose first entry validates.
        #[arg(long, default_value_t = false)]
        only_hits: bool,
    },
    /// Cluster-aware extraction of the battle-effect `befect_data` cluster.
    /// Slices each entry at its footprint (the sector gap to the next
    /// entry), expands the LZS-container entry into its sub-files,
    /// classifies every part
    /// (`efect.dat` 2-pack / effect-model TMDs / effect-texture TIMs / packs),
    /// and optionally writes the clean parts to `--out`.
    BefectCluster {
        /// Path to `PROT.DAT`.
        prot: PathBuf,
        /// Path to `CDNAME.TXT` (locates the `befect_data` cluster).
        #[arg(long)]
        cdname: PathBuf,
        /// Write each classified part to this directory.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Emit a JSON manifest instead of a formatted table.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Static overlay-extraction pipeline: extract each clean-copy runtime
    /// overlay from PROT.DAT in its as-loaded form, with identity attached from
    /// the source entry. Complements (does not replace) the dynamic save-state
    /// captures. Project docs:
    /// https://andrewaltimit.github.io/legend-of-legaia-re/tooling/static-overlay-pipeline.html
    Overlay {
        #[command(subcommand)]
        cmd: OverlayCmd,
    },
    /// Expansion packs for the port: validate a pack, pack a directory into
    /// a shareable `.lxpack` bundle and back, summarise one. Needs no disc.
    /// Format: docs/formats/expansion-pack.md.
    Expansion {
        #[command(subcommand)]
        cmd: ExpansionCmd,
    },

    /// Byte-account one PROT entry: which bytes a parser claims, and what
    /// shape the rest has.
    ///
    /// `asset categorize` says what format an entry IS; this says how much of
    /// it any parser in this workspace actually consumes, and classifies the
    /// leftover by shape. See `docs/tooling/byte-accounting.md`.
    Account {
        /// Extracted PROT entry `.BIN`, or a bare extraction index resolved
        /// against `--prot-dir`.
        input: String,
        /// Directory of extracted PROT entries, for the bare-index form.
        #[arg(long, default_value = "extracted/PROT")]
        prot_dir: PathBuf,
        /// Override the extraction index (normally taken from the filename).
        /// Selects the monster-archive and overlay-code walkers.
        #[arg(long)]
        prot_index: Option<u32>,
        /// Ghidra dump directory, for overlay-code entries.
        #[arg(long)]
        funcs: Option<PathBuf>,
        /// Nesting depth for decoded (LZS / chunk) payloads.
        #[arg(long, default_value_t = 1)]
        depth: u8,
        /// Skip the TIM/TMD/VAB/SEQ magic sweep over the residue.
        #[arg(long)]
        no_rescan: bool,
        /// Shortest residue run to list individually.
        #[arg(long, default_value_t = 64)]
        min_residue: usize,
        /// Keep the largest individual claims in the report.
        #[arg(long)]
        claims: bool,
        /// Emit JSON instead of the text report.
        #[arg(long)]
        json: bool,
    },

    /// Write the disc's layout map: every ISO9660 file and directory extent
    /// with its LBA range, and inside PROT.DAT every entry with its CDNAME
    /// block, sector range and `categorize` format class.
    ///
    /// Layout metadata only - names, LBAs, sizes, classes; no asset bytes.
    /// Feeds the static site's disc-map page (`site/disc-map.json`).
    DiscMap {
        /// Raw Mode2/2352 disc image (`.bin`).
        disc: PathBuf,
        /// JSON output path; stdout when omitted.
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
pub(super) enum OverlayCmd {
    /// Print the committed static-overlay map (PROT index -> base -> identity).
    List {
        /// Emit JSON instead of a table.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Extract each eligible overlay's as-loaded bytes to a gitignored .bin in
    /// `--out` (these are Sony code; the dir is expected to be gitignored).
    Extract {
        /// Path to `PROT.DAT`.
        prot_dat: PathBuf,
        /// Output directory for the `.bin` blobs.
        #[arg(long)]
        out: PathBuf,
        /// Only this overlay label (default: every eligible overlay).
        #[arg(long)]
        label: Option<String>,
    },
    /// Re-extract from PROT.DAT and assert each overlay's as-loaded bytes hash
    /// to the committed fingerprint (disc-gated reproducibility check).
    Verify {
        /// Path to `PROT.DAT`.
        prot_dat: PathBuf,
    },
    /// Emit Ghidra import helpers: a per-overlay Jython rename script and a
    /// shell driver that imports each overlay at its base into the compose
    /// service (program named `overlay_<label>`).
    Ghidra {
        /// Output directory for the generated scripts.
        #[arg(long)]
        out: PathBuf,
    },
    /// Sweep a range of PROT entries: recover each base statically, count the
    /// votes, and print the leading dev string (the identity tell). Use this to
    /// enumerate the overlay corpus and triage which entries carry pinned
    /// identity - a reproducible reconnaissance view, not committed anywhere.
    Scan {
        /// Path to `PROT.DAT`.
        prot_dat: PathBuf,
        /// First PROT index to scan (inclusive).
        #[arg(long, default_value_t = 895)]
        from: u32,
        /// Last PROT index to scan (inclusive).
        #[arg(long, default_value_t = 985)]
        to: u32,
        /// Minimum corroborating call targets to report a recovered base.
        #[arg(long, default_value_t = 8)]
        min_votes: u32,
        /// Only print entries whose base recovers to this VA (e.g. the slot-A
        /// base 0x801CE818) - filters the sweep to one overlay slot.
        #[arg(long, value_parser = parse_hex_u32)]
        base: Option<u32>,
        /// Emit JSON instead of a table.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Locate a function-head instruction signature across the corpus and, given
    /// the function's known VA, infer the host overlay's load base
    /// (`base = anchor_va - file_offset`). This is the byte-search that pins an
    /// overlay's PROT entry with no capture - how the menu overlay (0899) was
    /// found from `FUN_801CF650`'s signature.
    FindSig {
        /// Path to `PROT.DAT`.
        prot_dat: PathBuf,
        /// Function-head signature: little-endian machine code of the first few
        /// instructions, as hex (spaces allowed), e.g. "1e80043c a046838c".
        sig_hex: String,
        /// Known VA of the function whose head this is; prints the implied base.
        #[arg(long, value_parser = parse_hex_u32)]
        anchor_va: Option<u32>,
        /// First PROT index to search (inclusive).
        #[arg(long, default_value_t = 0)]
        from: u32,
        /// Last PROT index to search (inclusive).
        #[arg(long, default_value_t = 1234)]
        to: u32,
    },
    /// Regenerate map rows from PROT.DAT: recover each base statically and hash
    /// the as-loaded bytes. Prints TOML to stdout (review, then paste into
    /// `crates/asset/data/static-overlays.toml`).
    Generate {
        /// Path to `PROT.DAT`.
        prot_dat: PathBuf,
        /// PROT index to (re)derive a row for. Repeatable. Default: refresh
        /// every index already in the committed map.
        #[arg(long = "index")]
        indices: Vec<u32>,
        /// Minimum corroborating call targets to accept a recovered base.
        #[arg(long, default_value_t = 8)]
        min_votes: u32,
    },
}

#[derive(Subcommand)]
pub(super) enum ExpansionCmd {
    /// Check a pack (a directory or an `.lxpack` bundle): manifest, layout,
    /// cross-references, and the no-disc-data rule. Exits non-zero on any
    /// error.
    Validate {
        /// Pack directory or `.lxpack` file.
        pack: PathBuf,
        /// Also fail on warnings.
        #[arg(long, default_value_t = false)]
        strict: bool,
    },
    /// Pack a pack directory into one `.lxpack` bundle: the files of the
    /// pack layout, which is all the loader reads. Refuses a pack that fails
    /// validation.
    Bundle {
        /// Pack directory.
        dir: PathBuf,
        /// Output `.lxpack` path.
        #[arg(short, long)]
        out: PathBuf,
    },
    /// Unpack an `.lxpack` bundle into a directory.
    Unbundle {
        /// The `.lxpack` file.
        file: PathBuf,
        /// Output directory (created; must be empty if it exists).
        #[arg(short, long)]
        out: PathBuf,
    },
    /// Summarise a pack, or with no argument describe the format: the
    /// schema and bundle versions this build reads and the pack layout.
    Info {
        /// Pack directory or `.lxpack` file.
        pack: Option<PathBuf>,
        /// Emit JSON instead of text.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Compare two versions of a pack (directories or `.lxpack` files),
    /// file by file and entry by entry, or draft the changelog section for
    /// the newer one.
    Diff {
        /// The older version.
        old: PathBuf,
        /// The newer version.
        new: PathBuf,
        /// Print a Markdown changelog draft instead of the diff.
        #[arg(long, default_value_t = false)]
        changelog: bool,
        /// Emit JSON instead of text.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub(super) enum ModeArg {
    Lzs,
    Raw,
}

/// Which catalog tier(s) `tim-render-distinct` decodes.
#[derive(Copy, Clone, Debug, ValueEnum)]
pub(super) enum RenderTier {
    /// Flat (raw-bytes) catalog only.
    Raw,
    /// LZS-embedded (deep) catalog only.
    Deep,
    /// Both tiers, deduped by fingerprint (raw takes the representative).
    Both,
}

pub(super) fn parse_hex_u32(s: &str) -> std::result::Result<u32, String> {
    let s = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    u32::from_str_radix(s, 16).map_err(|e| e.to_string())
}

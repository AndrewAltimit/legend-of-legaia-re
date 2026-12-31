# Official PAL localizations (structure + alignment)

Three official PAL localizations of *Legend of Legaia* exist alongside the
NTSC/USA reference disc: French, German and Italian. Their `PROT.DAT` archives
line up entry for entry with the USA disc, so `legaia-patcher translate lift-official` can move an official translation onto
the USA disc's coordinates and pass it to the [translation
pipeline](translation/index.md) as an ordinary language pack. This page documents the structure of the PAL discs, how
they align to the USA coordinate space, the encoding of their accented text, and
how well a lifted translation fits. It contains **no game text** (byte values,
offsets, counts and encodings only).

```bash
# Lift the official French script into a pack keyed for the USA disc.
legaia-patcher translate lift-official --from <PAL-FR.bin> --target <USA.bin> -o fr.yaml
```

| Question | Section |
|---|---|
| Which disc is which? | [Region ids](#region-ids) |
| Is the archive layout the same? | [Structural parity with USA](#structural-parity-with-usa) |
| How do names and dialog map across? | [Name-table alignment](#name-table-alignment-sces-data-segment), [Dialog-corpus alignment](#dialog-corpus-alignment) |
| How are accents stored and drawn? | [Accented-text encoding](#accented-text-encoding) |
| How do I produce a pack? | [Lifting an official translation](#lifting-an-official-translation) |
| Will it fit? | [Fit rate against the USA target](#fit-rate-against-the-usa-target) |

The cross-region measurement tool is `legaia-patcher translate diff-disc`
(`legaia_translate::diff`); it is region-agnostic and emits counts and
byte values only. Its two discs are named `--input` (the target the importer
would patch, i.e. USA) and `--other` (the disc aligned against it) - not the
`--from` / `--target` pair its `lift-official` / `fit-report` siblings take:

```bash
legaia-patcher translate diff-disc --input <USA.bin> --other <PAL.bin>
```

## Region ids

| Region | Boot exe (`SYSTEM.CNF`) | exe `t_addr` | Name-table bases |
|---|---|---|---|
| USA (NTSC, reference) | `SCUS_942.54` | `0x80010000` | the reference |
| France (PAL) | `SCES_019.44` | `0x80010000` | measured, pinned |
| Germany (PAL) | `SCES_019.45` | `0x80010000` | measured, pinned |
| Italy (PAL) | `SCES_019.46` | `0x80010000` | measured, pinned |
| Spain (PAL) | `SCES_019.47` | - | unmeasured, located at run time |
| Europe, English (PAL) | `SCES_017.52` | - | unmeasured, located at run time |

All measured builds are `PS-X EXE`; the PAL exes are 2-4 KB larger (extra
code), so `pc0` and the data segment shift up relative to USA. The Spanish and
EU-English discs were not available when this page was measured; the lift
accepts them and finds their tables by search (below), and a fan-patched disc
of any of these builds - the USA disc included - is lifted the same way. The JP
discs (`SCPS_*`) are refused: their text is not the Latin codec.

<a id="mastering-metadata-quirks"></a>

### Mastering metadata

Two oddities in the PAL masters' identification metadata (the site's
disc-identity panel, `site/js/disc-info.js`, reads both fields):

- **The PAL exes carry the NORTH AMERICA region mark.** The `PS-X EXE`
  header string at `+0x4C` reads `Sony Computer Entertainment Inc. for
  North America area` on all three PAL discs. The system-area license text
  (sectors 0..15) is the authority - it correctly says
  `Sony Computer Entertainment Euro pe`, and it is what the console
  validates. Region identification must not trust the exe header string.
- **France's PVD creation date has a zeroed year** (`0000-04-04`); USA's is
  well-formed. Parsers should treat a `0000` year as missing.

## Structural parity with USA

The PAL discs are **1:1 with USA at the container level**:

- identical ISO 9660 file tree (`SYSTEM.CNF`, the boot exe, `PROT.DAT`,
  `DMY.DAT`, `CDNAME.TXT`, `MOV/MV1..6.STR`, `XA/XA1..34.XA`);
- `PROT.DAT` header identical (`file_num=1236`, `header_sectors=3`,
  **1233 usable entries**), identical TOC head, same scene-block boundaries;
- `CDNAME.TXT` byte-identical USA↔Germany; France/Italy differ only in a few
  in-place label bytes (same `#define` block structure, same 1233-index space);
- ~95% of PROT entries are byte-identical in size to USA (51-64 of 1233 differ);
  nearly every difference is exactly **+1 sector** (a scene whose localized MAN
  recompresses slightly larger), with a few larger deltas in the audio /
  `battle_data` / overlay carriers. No entry is added, removed, or reordered.

**Consequence: a USA PROT coordinate names the same logical asset on every PAL
disc** - entry `i` (scene block, MAN, overlay) is the same thing on all four.
The relative-`entry_disc_lba` check aligns only a fraction by index and is *not*
a parity signal: the sector-growth of the ~5% differing entries cumulatively
shifts every later absolute LBA even though the TOC index space is identical.

### Disc size delta

The PAL discs are ~34 MB larger than USA. The growth is almost entirely
**XA streamed audio** (`XA/*.XA`, ~+30 MB - PAL 50 Hz re-timing); `MOV/*.STR`
and `DMY.DAT` are byte-identical, `PROT.DAT` grows ~150 KB, the exe ~4 KB, and
the remainder is ISO sector overhead / padding. The localization did not change the structure
of the assets.

<a id="what-the-executables-do-not-share"></a>

## Differences between the executables

The 1:1 parity above is a statement about the **containers**. The code of the boot executable
differs, and two of the differences change the gameplay:

- **No battle-load stat boost.** `SCUS_942.54`'s `FUN_80054CB0` multiplies
  ATK / UDF / LDF / INT as it installs each enemy (two profiles keyed on the
  boss switch). Every PAL executable copies the record unchanged - see
  [battle.md](../subsystems/battle.md#no-boost-on-the-pal-executables).
- **Larger victory spoils.** The PAL spoils routine has neither the NTSC-U
  second gold halving nor the 3/4 EXP cut: half the record gold and the whole
  record EXP reach the party - see
  [battle-formulas.md](../subsystems/battle-formulas.md#regional-difference---the-pal-executables-pay-more).

Both are code-only: the monster archive (`PROT 0867`) reads the same stats and
rewards on all four discs. The JP original (`SCPS_100.59`) behaves like PAL on
both counts, so both are NTSC-U additions rather than PAL removals. Every tool that identifies
a disc by its executable bytes works only with the USA disc (`scus-pokes`, the static-overlay
map, the port-catalog totals); a PAL image needs its own bases. The engine reads the French, German, Italian and Spanish discs through per-build relocation maps instead - see [`pal-builds.md`](../reference/pal-builds.md#relocation-maps).

## Name-table alignment (SCES data segment)

The five SCUS name tables (`docs/formats/item-table.md`, `spell-table.md`,
`art-data.md`, `accessory-passive-table.md`, `new-game-table.md`) exist in each
SCES exe at **shifted, language-specific VAs**. The pointer-table region shifts
by roughly a constant per language (France `+0x8E0`, Germany `+0xFF4`, Italy
`+0xDC4`) with small local drift, so each table must be *located* (fingerprint
its language-independent stats/meta columns against USA), not shift-computed:

| Table (USA VA) | France | Germany | Italy |
|---|---|---|---|
| item names `0x8007436C` | `0x80074C4C` | `0x80075360` | `0x80075130` |
| spell/magic `0x800754C8` | `0x80075DA8` | `0x800764BC` | `0x8007628C` |
| Tactical Arts `0x80075EC4` | `0x800767A4` | `0x80076EB8` | `0x80076C88` |
| accessory passive `0x8007625C` | `0x80076B3C` | `0x80077250` | `0x80077020` |
| new-game party `0x80078C4C` | `0x80079508` | `0x80079C78` | `0x80079A14` |

Record layout (stride, count, field order) is unchanged from USA, and each
record carries the VA of its own string, so **`id N ↔ localized name for id N`
is a clean id-for-id mapping** once the base is located. The string *pool*
itself repacks per language (localized strings differ in length), so string VAs
are not a constant offset from USA - only the pointer tables are followed.

## Dialog-corpus alignment

The `0x1F`-segment dialog corpus (scene-bundle MANs + raw event-script
carriers, `docs/formats/mes.md`) is walked by PROT entry index - the same index
space on every disc. Segment byte *offsets* never match between USA and PAL (a
localized string has a different length, so the decompressed MAN repacks), but
the line *order* is the script's, not the text's, so **lines pair by position**:
the Nth qualifying segment of entry `i` on USA corresponds to the Nth on the
PAL disc.

Measured with `diff-disc` (PAL-tolerant scan on both discs): the corpus totals
match within ~1% and **~99% of lines are order-pairable per entry**, with ~1.5%
needing reconciliation (scanner-marginal short runs, coincidental hits, the
occasional localizer line split/merge). If the segment count of a whole entry has to match
exactly, the figure is much lower, because one doubtful line fails an entire 300-line scene;
this is only a lower bound.

`diff-disc` measures the corpus this way. The lift does not pair lines by counting: a
script that has one more or one fewer line on the European disc would give every later line
its neighbour's text. It aligns the instructions of the two scripts instead
([step 3](#lifting-an-official-translation)).

## Accented-text encoding

The PAL discs keep the **same markup/control framing** as USA: `0x1F` segment
lead, `0x00` terminator, the same 2-byte opcodes (`0xC1..0xC5` substitution,
`0xCE` spacing, `0xCF` colour). Only the glyph atlas is extended above `0x7E`.

**Accented Latin is a single high byte on a CP437-aligned layout.** The
byte→glyph mapping is IBM CP437 for the lowercase accents and the capitals CP437
carries:

| byte | glyph | | byte | glyph | | byte | glyph |
|---|---|---|---|---|---|---|---|
| `0x80` | Ç | | `0x8A` | è | | `0x94` | ö |
| `0x81` | ü | | `0x8B` | ï | | `0x95` | ò |
| `0x82` | é | | `0x8C` | î | | `0x96` | û |
| `0x83` | â | | `0x8D` | ì | | `0x97` | ù |
| `0x84` | ä | | `0x8E` | Ä | | `0x99` | Ö |
| `0x85` | à | | `0x90` | É | | `0x9A` | Ü |
| `0x87` | ç | | `0x93` | ô | | `0xE1` | ß |

The accented capitals CP437 lacks are written at their **IBM CP850**
positions: the lifted French and Italian text carries `Â` as `0xB6`, `È` as
`0xD4`, `Î` as `0xD7`, `Ì` as `0xDE` and `Ô` as `0xE2`. (These are CP850's bytes, not a
game-specific block around `0xD0..0xD6`; the PAL font page draws some of them
at other cells -
[`dialog-font.md`](../formats/dialog-font.md#the-pal-page).) Two of those
bytes draw a placeholder box on the PAL disc itself: the page has no `Î` at
`0xD7` and no `°` at `0xF8`, and no PAL executable remaps either byte, so retail
French shows a box for every `Î` and retail Italian one for every `°`
([`dialog-font.md`](../formats/dialog-font.md#the-pal-renderer)). The French
executable also folds `oe` / `OE` to its `œ` / `Œ` cells at draw time; the
French script itself spells both letters. None of the accent bytes fall in
the `0xC0..0xCF` two-byte-opcode window, so glyph space and control space stay
disjoint (`ß`=`0xE1` is safely above it). Per-language accent subsets: German
needs 7 cells (ä ö ü ß Ä Ö Ü), French ~14, Italian ~10; the union is ~40 cells.

### Font-patch scope for NTSC

The dialog font is one 4bpp TIM at `PROT.DAT` offset `0x7F40` (member 3 of
the boot system-UI pack, uploaded to VRAM `(896, 0)`) plus the 256-byte width
table at `SCUS` `0x80073F1C`; the PAL discs have theirs at the same offset.
The retail USA page already has some accented glyphs in the high cells, but
with a zero width-table entry, so they overprint the next letter
([`dialog-font.md`](../formats/dialog-font.md#accented-latin-cells)).
To show official PAL text on NTSC, only the glyphs in these cells and a width for each are
needed. The **accent font** adds them when patching, from the user's own disc
([`dialog-font.md`](../formats/dialog-font.md#the-accent-font)); a pack asks
for it with `accents: font`
([`pack-format.md`](translation/pack-format.md#accents)).

The font to patch is the dialog font: the `0x7F40` TIM, with its widths at
`0x80073F1C`. Do not confuse this font with the `0xCE` escape table at `0x80074050` or the
menu atlas at `PROT.DAT` `0x11218`.

## Lifting an official translation

`legaia-patcher translate lift-official --from <PAL.bin> --target <USA.bin>
-o <pack.yaml>` re-keys the official localized text onto the USA coordinate space
the importer patches (`legaia_translate::lift`):

1. Detect the source build from `SYSTEM.CNF`'s `BOOT` line (the table under
   [Region ids](#region-ids)); for a measured build the bases are already known.
2. *Locate* each of the five name-table bases in the source exe. A pinned base
   is accepted when it validates against the **USA-populated id set** (the same
   ids the USA table names also resolve to name-shaped strings on the source
   exe - a count-agnostic, language-independent check), else a `+-0x2000`
   window around it is searched. An unpinned base is searched from the USA VA
   (`-0x1000..=+0x4000`, covering the measured PAL drifts and the JP shift).
   Pointer validity alone does not pick a base: the item table's
   `[ptr, ptr, meta]` records read as the accessory table's `[meta, ptr, ptr]`
   four bytes in, and one record off the true base validates on every populated
   id but the first. A search therefore ranks the validating candidates by how
   many of their **meta bytes** (every record byte outside the pointer words:
   stats, ids, scope) equal the USA table's - the same on every build - and the
   measured PAL discs vouch for it: the search finds every pinned base (`translate_lift_official_real.rs`). The party template is found by
   the same fingerprint (its eight stats per record).
3. Re-key: name tables id-for-id (`usa_string_va -> source_string`), party
   names by fixed field, and dialog by the script **instruction** that prints it.
   Each MAN (a scene bundle's, or the uncompressed one at the start of a streaming
   dungeon scene) is walked record by record with the field-VM disassembler on both
   discs. The two walks of a record are aligned on the instructions between the texts,
   which a translation does not change, and two lines pair when the instructions
   around them agree (`lift/script_align.rs`).

   The European scripts are not identical to the USA script. They add option rows to
   the developer menus, add blank rows between paragraphs, and sometimes split a message
   into one more or one fewer line. Inside a message whose line count differs:

   - rows known to be filler (blank rows, developer option rows) are left out, and the
     rest pair in order if both sides then have the same number;
   - otherwise, if both messages have the same number of pages, each page whose line
     count agrees pairs in order;
   - every other line is left unpaired.

   An unpaired line has no translation in the pack, so the game shows it in English. The
   command prints the key of every such line and the count per domain. The official discs
   leave 20 to 63 of the 30090 lines unpaired.

   Two cases do not use the walk. When both discs are the USA build (a fan translation
   that patches the USA disc), an entry whose lines all start at their USA offsets is read
   by offset. A raw carrier outside the ten streaming dungeon scenes has no script to walk;
   its `0x1F .. 0x00` runs pair in order when both discs have the same number of them and
   the byte ahead of both lines is the same.

   The pages of a narration **crawl** (`CC F8 80 N` and the `N` pages after
   it - the opening's creation myth, the `opstati` / `opurud` crawls) are the
   one place the program itself differs: the page count is part of the
   script, and the PAL builds reflow a block into more pages with blank `" "`
   pages between paragraphs (`opdeene` 14 + 8 pages on USA, 16 + 9 on the
   Spanish disc). A crawl page is keyed `(record, block, page)` apart from the
   record's other lines; a block of equal length pairs page for page, and a
   reflowed one pairs its **text** pages in order when both builds carry the
   same number of them (a blank target page stays as it is). Anything else pairs nothing, because a crawl read from the wrong page is worse than
an English one. Keyed with the
   record's other lines, one reflowed block shifted every later line of the
   record by the pages it gained: the opening's crawl came out a page off,
   with the English lines where a blank page landed.

`--fold-accents` additionally rewrites the accent cells onto plain ASCII, so the
lifted text renders on an unmodified NTSC font (see
[Accent folding](#accent-folding) below). Without it the pack keeps the accent
bytes and is stamped `accents: font`, so its import writes the accent font and
they draw.

It emits a **filled working pack** (source = USA text, translation = official
localized text, USA byte budgets) - Sony text, kept local, never committed.
Across FR/DE/IT all four pooled tables locate at 100% valid fraction with zero
unmapped strings. On the French, German, Italian and Spanish discs the lift pairs
**99.7-99.9%** of the MAN lines and 99.9-100% of the raw lines.
Accents decode to single-byte `{xx}` markup escapes the codec round-trips
exactly; they still need a font patch to render.

### Accent folding

Lifted text keeps the PAL accent bytes verbatim (the markup codec round-trips
them as `{82}`-style escapes), and they encode onto the USA disc without
complaint. On the retail USA font they overprint or draw blank; with the
accent font on the disc (`accents: font`) they draw as the letters they are,
because the accent font uses the same byte layout - `0xD7` and `0xF8` included,
which the PAL disc they came from draws as boxes. A lifted French line keeps
`oe` as two letters: the ligature the French disc shows is made at draw time by
its executable, not stored in the text.
`translate lift-official --fold-accents` (and the in-browser transfer, where it
is the default) instead folds the accent cells onto plain ASCII: `é` -> `e`,
`ß` -> `ss`, `Ü` -> `U`. The fold table is `legaia_font::latin`, the same one
`accents: fold` applies to a pack. The length stays the same except for `ß`, `æ` / `Æ` and `œ`
/ `Œ`, which can make a line too long.

The fold deliberately leaves the **non-accent** high cells alone: a few
symbol cells above `0x7E` occur in the disc's own spell-table entries, and
rewriting them would lose a byte a table may depend on. Both counts are
reported - folded and left-raw - so nothing changes silently.
Implementation: `translation::markup::fold_high_glyphs` /
`translation::lift::fold_pack_accents`; disc-gated oracle
`crates/patcher/tests/translate_lift_official_real.rs`.

<a id="how-the-string-pools-pair"></a>

### Pairing the string pools

The overlay-resident `ui_menu` pools, the `system_text` SCUS strings and the
`place_names` cells are lifted too, by a pairing of their own. A pool is
pinned by a USA-coordinate VA window (`translation::ui`), and the same pool on
the other build sits near the same file offset (an overlay's data segment
opens the same way on every build; a SCUS window is carried by the located
name tables' drift) but not at it - its strings are longer or shorter. Both
windows are cut into NUL-delimited chunks, junk included, and chunks that are
byte-identical and unique on both sides (a stat label, a proper noun, a run of
build-invariant pointer bytes) are **anchors** that partition the two lists;
inside a partition the chunks pair by ordinal when both sides count the same,
and otherwise by an in-order alignment (`align_chunks_dp`): the source side
may carry extra chunks anywhere, a pair must agree in shape (string against
string, pointer bytes against pointer bytes, length within the ratio a
translation stays inside), and an identical pair outranks a pair whose
leading glyph class agrees (the `@` of a menu label), which outranks the
rest, with the length closest to a translation's usual growth breaking ties.
A head or tail alignment is the wrong model for a real pool: the Spanish menu
overlay carries an extra variant of one label in the middle of the shop
strings (`Tienes ` ahead of `@Tienes `), and aligning from the head slid every
later label by one. "String" is its own test here, not the dialog gate: a
UI string may abbreviate with a `/` (`p/ equipar`) or be one punctuated word
behind a control token (`{ce:13}Pernas.`), both of which the dialog gate
refuses, and one refused string on one build failed the whole pool. A chunk
the window's end cuts short is dropped rather than paired, and where a SCUS
pool can sit at either of two offsets the window sharing more
build-invariant chunks with the USA one wins before the pair count is
compared (an in-order alignment pairs *some* text in any window, including
the item descriptions a wrong window lands on). An unpaired label stays
vanilla. The place-name table is found by its first cell, the home town's
name.

Two more rules prevent such shifts at the end of a pool:

- **Fragments are not strings.** A NUL scan cuts a line at a
  name token's `0x00` argument, so `@{c1:00} will equip` scans as a
  two-byte head `@{c1}` and a tail ` will equip`. The builds put the name in
  different places (the French `@Equiper {c1:00}` is one head), and the bare
  head is the same two bytes as the head of an unrelated line elsewhere in
  the window. A fragment never anchors a partition, pairs only with a
  fragment of the same side (head with head, tail with tail), and only when
  it carries prose of its own. Treated as a string, the French `@{c1}` head
  anchored on the Delilas preamble's and slid the shop strings after it onto
  the memory-card messages, one of them a file path.
- **Cost of skipped chunks.** The source window runs on
  past the pool, so skipping source chunks after the last pair costs little,
  while a skip before or between pairs costs more. With every skip priced
  alike, every in-order alignment of comparable lengths scores the same, and
  the Italian menu pool took the one that slid `@Price` / `@Cannot sell` /
  `@Exchange` onto the next label each.
- **A fixed-stride table's full slot is cut at the slot edge.** When the USA
  pool's strings sit at one spacing (three or more), the pool is a table the
  game indexes by stride, and a source string that fills its slot carries no
  NUL before the next one. The NUL scan reads the two as one chunk, so a
  source chunk at least a stride long is cut into stride-sized pieces. The
  German fatal-decision table (PROT 0954, stride `0x28`) is the case: its
  recover line fills its slot and runs into `MP Null`, which left `MP zero`
  pairing with the line before.

The FR / DE / IT menu overlays (PROT 0899) are laid out differently from
USA's: the entry is `0x800` bytes longer and the pool strings sit at other
addresses, and none of the USA reference sites forms them, so the lift pairs
the menu pool by these chunk rules alone. Every label, confirm prompt and
Yes / No the port reads pairs on all three builds; the token-cut ` will
equip` and ` button` tails stay unpaired by design. The two notice templates
in the overlay's data segment (`0x801E46E4` / `0x801E4700`, see
[`ui-strings.md`](translation/ui-strings.md#templates-whose-operands-the-renderer-patches))
pair on none of the three and are filled by hand.

A pool string is also paired through the **code and data that reference it**
(`translation::refpair`), and for a strict pool (see
[`ui-strings.md`](translation/ui-strings.md#strict-pools)) that is the only pairing
besides an identical layout. A localized build lays its string pools out by
length - the compiler puts a string of up to eight bytes in the `$gp`
small-data pool and a longer one in read-only data - so the Spanish
`Automatico` sits in another pool from the USA `Auto` it replaces while the
screen-element placement record pointing at it is the same record. Each
reference is one word: an `addiu`/`ori` completing a `lui` pair or an `addiu`
off `$gp` (code), or a pointer word in a table (data). Its signature is the
window of words around it with every address masked out (instruction
immediates, pointer-shaped words); a USA reference pairs with the source
reference whose signature differs in the fewest words (at most two of
seventeen), a tie broken by the displacement of the nearest unique pair, and a
run of bare pointers (too few informative words) pairs nothing. A USA string
pairs when every paired reference agrees, and only onto the start of a source
string. Where the source build rewrote the code that draws a string (the
Spanish battle overlay centres the Hyper Arts help and reads it through a
pointer table), no reference survives; the few such strings of the Spanish
build are pinned by coordinate (`pinned_pool_pairs`, coordinates only). One
USA line has no counterpart there: `'s magic level increased.` follows a name
the code draws first, while the Spanish build splits its line around the name,
and it stays unpaired rather than taking half a sentence.

Monster names (`monster_names`) pair record for record: the monster ids are
the same program on every build. The Spanish fan translation leaves the
monster archive untouched, so its names are the Spanish build's and the
baseline filter drops them - the section ships empty for a translator to fill.

### Lifting a fan translation

A community translation shipped as a **binary patch** (xdelta, PPF) cannot be
turned into a pack by reading the patch - a patch is bytes, not text. The disc
it produces can: apply the patch to the disc it was built for (the patch's own
header names it - an xdelta's `printhdr` prints the source filename; its
adler32 is over the *target* window, so it verifies the output, not the
source), then

```bash
legaia-patcher translate lift-official --from <patched.bin> --baseline <retail.bin> \
    --target <USA.bin> --language pt-BR --fold-accents -o <pack.yaml>
```

`--language` stamps the pack: a patch's language is not on the disc, so the
lift would otherwise use the build's own code (`es` for a patched Spanish
disc, `en` for a patched USA one). `--baseline` names the retail disc the
patch was built on and blanks every line whose text that disc also carries -
at the same key, or anywhere in the same PROT entry. Without it, lines the patch left untranslated lift as the
underlying build's official text (Spanish under a partial Portuguese patch)
and the pack is not publishable; with it, what survives is the translator's
own text and those lines stay vanilla on import. A line with **no prose of
its own** - only control tokens and punctuation, such as a chest line the
patch reduced to its item token - is kept even when the baseline carries it:
the retail disc has the same bytes because the construction is the same in
both languages, not because the translator skipped the line, and blanking it
put the English line (`the <item>!`) back into the middle of a translated
sentence. On the Brazilian Portuguese patch that is 633 lines. Everything else is the
official-lift path: a patched USA disc keeps the USA bases (drift `0`, found
by the same search), a patched PAL disc keeps its build's. The baseline
comparison runs on the raw bytes and the fold after it, so a line the patch
only re-accented is the translator's work and is kept. A patched font atlas
draws its own cells: the fold covers the CP437 accent block and the CP850
cells a Portuguese patch redraws over CP437's box-drawing rows (the ordinal
indicators, the inverted punctuation, the accented capitals), and any cell
outside both comes through as a raw `{xx}` escape - both counts are reported,
and a line still carrying one after the fold is best dropped than shipped,
since the USA atlas draws nothing there. The lifted text also loses its
trailing pad spaces (a same-size patch pads a shorter line to its slot); they
draw nothing and only cost budget on the target. A translation
that rewrote the game's structure (moved PROT entries, re-laid the ISO) still
lifts as long as the PROT TOC on the patched disc is consistent - the walk is
by entry index, and the entry sizes come from that disc's own TOC.

Some patches replace the font as well and draw their own tiles in the accent cells, for
example one tile with two letters. The disc does not say which letters a tile shows, so the
lift would write wrong text for them. The command counts the high character cells (`0x80`
and above) per 100 letters over the lines whose text differs from the USA disc. The official
discs stay below 5, and a font with two-letter tiles measured 60. At 25 or more, with at
least 1000 letters to judge by, the command stops with an error and writes nothing;
`--allow-custom-font` writes the pack anyway and prints the message as a warning. The
browser refuses such a disc and has no override.

The Spanish disc measured this way: every table locates at 100% pointer
validity with a `+0xDF4` drift (between Italy's and Germany's), the party
template fingerprint matches, and the dialog pairs as completely as on the
measured three.

## Fit rate against the USA target

`legaia-patcher translate fit-report --from <PAL.bin> --target <USA.bin>` measures
fit under two budgets (counts only, no text):

- **per-string** (the old same-size constraint): a line fits iff its encoded
  bytes are `<=` its own USA segment span. ~48-51% of MAN dialog lines fit; name
  tables fit 36-60% (Italian, the wordiest, lowest).
- **per-MAN** (the generalized rewriter): a whole scene MAN fits iff *all* its
  official lines, grown to full length, relocate + validate + recompress within
  the MAN's on-disc compressed footprint at the same LBA (no disc relayout - see
  [man-relocation.md](../formats/man-relocation.md)).

**The decisive constraint is sector alignment, not string length.** The USA
scene-bundle PROT entries are sector-aligned with **zero** compressed slack, and
each compressed MAN already fills its footprint, so growing *any* line overflows
and whole-MAN in-place growth fits only a small fraction (3.5-7.1% of MAN lines,
9-13 of 79 MAN entries). The residual is **not** a few long lines to abbreviate:
it is ~65-70 large scene MANs (holding most of the corpus) that each need a
**sub-sector** amount of extra compressed room - **every residual deficit is
under one 2048-byte sector** (max ~1.4 KB across all three languages). This is
exactly the **+1-sector-per-entry** growth the PAL discs applied at mastering.

<a id="full-iso-relayout-closes-the-residual"></a>

### Full-ISO relayout

`translate import --allow-relayout` grows each residual sector-crossing scene MAN
by whole sectors so its full-length dialog imports **byte-faithfully** instead of
being abbreviated - the same operation the official PAL discs did at mastering.
This is safe because of the disc's reference graph (below), not by luck.

**Why a relayout is safe.** Two structural facts (proven by diffing USA against
all three PAL discs):

- The `PROT.DAT` internal TOC stores **PROT.DAT-relative** LBAs, not absolute disc
  LBAs (entry-0's TOC start is identical on every disc despite `PROT.DAT` sitting
  at a different disc LBA). Growing an interior entry needs only an internal-TOC
  start-LBA shift, not a disc-wide LBA cascade.
- **No file is located by a hardcoded absolute LBA** in the executable: every file
  (`PROT.DAT`, the boot exe, `XA*`, `MV*`, `DMY.DAT`) is found by ISO9660
  name/directory lookup - no post-`PROT.DAT` file's disc LBA appears as a
  little-endian literal in any USA or PAL executable. Shifting files after
  `PROT.DAT` is safe once the directory records / path tables / PVD are fixed.

**The cascade.** When `PROT.DAT` grows by `G` sectors, the complete set of
references reduces to one rule: **every ISO9660 LBA value `> prot_lba` gains `+G`;
`PROT.DAT`'s directory-record size gains `+G*2048`; the PVD volume-space size
gains `+G`.** Concretely: the PROT-relative internal TOC start LBAs of entries
after a grown one; the single PVD's volume space (LE @80 + BE @84); the LE/BE path
tables (the `MOV`/`XA` directory extents live after `PROT.DAT`); the root +
`MOV` + `XA` directory extents' file-record LBAs (+ each moved directory's self
`.` record). Every sector after `PROT.DAT` is relocated - its sync + MSF header
(`BCD(lba+150)`) rewritten - but Form 1 EDC/ECC do **not** cover the header, so a
pure relocation needs no ECC recompute; EDC/ECC are recomputed only for sectors
whose user data changes.

**Layers.** The disc-level relayout is `psx_iso::relayout::grow_prot_dat`
(generic ISO9660 + ECMA-130; embeds no game bytes) driven by
`DiscPatcher::grow_prot_entries` (rebuilds `PROT.DAT` with the PROT-relative TOC
shift). Above it, the importer builds each grown scene-bundle payload: because a
scene MAN (asset type `0x03`) is never the last sub-asset, growing its compressed
footprint inserts `ceil(deficit/2048)` sectors after the MAN, shifts every later
sub-asset, and bumps their `scene_asset_table` descriptor `data_offset`s (+ the
MAN decompressed-size word). The PROT entry **index space is preserved**, so every
same-size index-keyed edit (the randomizer features) still resolves after a
relayout. Disc-gated oracle: `crates/patcher/tests/translate_relayout_import_real.rs`
(all three PAL languages) asserts the patched image re-parses, every relocated
sector is EDC/ECC-valid + MSF-correct, and every applied line is present at full
length. See [disc.md](../formats/disc.md#full-iso-relayout) for the reference
graph.

The rewriter refuses only a few keyed lines whose `0x1F <text> 0x00` framing is a coincidence inside an instruction's
operands (an actor index `0x1F` followed by printable bytes and a zero -
`man_edit::text_site` reports them `Operand`); the exporter emits them like any
segment, the lift leaves them without a translation, and the importer skips them on every path with a diagnostic. Every
genuine line is relocatable: a clean walk of its record reaches it, so the
references that cross it are known. A scene that once read as "structural" was
one of three decoder gaps - a bare text segment ending the walk, a partition-0
record walked from the partition-1 header formula, or a mis-sized op (`34 2x`,
the shop form of `49 00`, `4C 14`, `4C D2`) - and each is closed in
[`man-relocation.md`](../formats/man-relocation.md#generalized-interior-text-growth).

The `raw:` corpus has no such residual. Every raw line on the disc lives in the
record region of the uncompressed MAN that leads one of the ten streaming
dungeon scenes (`data_field_streaming`: `dolk2`, `rikuroa`, `rayman`,
`station`, `balden2`, `ropeway2`, `taiku`, `doman`, `taiku2`, `nilboa2` -
[`data-field.md`](../formats/data-field.md)), so the importer rewrites that
MAN with the same relocator, re-headers the chunk and shifts the chunks behind
it (`translation::stream_man`). Growth lands in the entry's own trailing sector
slack when it fits - a same-size-image write, PPF-safe - and otherwise in the
relayout. The bound is the loader's `0x62C00`-byte asset arena the entry is
block-copied into, whose top the VDF morph applier borrows as scratch; the
importer keeps a 64 KiB headroom under it. Unlike the LZS MANs there is no
mastered precedent: the Spanish disc's text for these ten scenes fits the USA
footprints, so none of them grew at mastering.

### In the browser

The site's [ROM patcher](../../site/_content/tooling/rom-patcher.html) exposes
the same lift as a second language path: the visitor picks *"Official
translation from my own PAL disc"*, supplies their PAL `.bin` alongside their
USA one, and the WASM entry point `lift_official_pack(usa, pal, fold_accents)`
runs the lift **in the tab** - neither disc is uploaded, and the lifted pack
lives in page memory (downloadable, since it is the visitor's own disc text).
The result is handed straight back to `patch_rom`'s `lang_pack` argument, so it
inherits the documented dialog-before-randomizer / names-after ordering and the
same per-section coverage report every other pack gets. Accent folding is on by
default there, and the relayout is the page's *give translated dialog more
room* checkbox (the downloaded image grows).

For that path, roughly a third of the dialog corpus fits in place, and the rest is
reported as over budget or not recompressing.

### Recommended path to a distributable pack

1. `translate lift-official --from <PAL.bin> --target <USA.bin> -o <pack.yaml>`
   -> working pack (scratchpad only).
2. `translate fit-report --from <PAL.bin> --target <USA.bin>` -> the residual
   budget picture.
3. `translate import --input <USA.bin> --pack <pack.yaml> --allow-relayout
   --output <patched.bin>` -> byte-faithful dialog for every scene MAN
   (no `--patch`: a relayout grows the image, so it is not a same-size PPF
   overlay).
4. Font patch (separate deliverable) so accents render instead of folding to
   ASCII.
5. `translate strip --pack <pack.yaml> -o site/lang/<lang>.yaml` -> a source-free
   distributable pack (`site/lang/{de,fr,it}.yaml`).

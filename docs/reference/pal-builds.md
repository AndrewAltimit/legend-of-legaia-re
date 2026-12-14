# PAL builds

The French, German, Italian and Spanish discs of *Legend of Legaia* against the USA disc the project is written for: what is on them, where they differ, and how far each tool and the engine gets with one. Every figure here is measured from the retail images; the European-English disc is listed but unmeasured.

The short version: the four discs carry the USA archive with the text swapped and the USA program re-linked. Extraction and viewing work as they do on the USA disc. The desktop engine starts on them through a relocation map and shows the disc's own language; that path is experimental.

| If you want | Go to |
|---|---|
| Which disc is which, and what works on it | [At a glance](#at-a-glance), [What works](#what-works) |
| How the disc differs from the USA one | [Disc layout](#disc-layout), [Where the archive differs](#where-the-archive-differs) |
| How the program differs | [The executables](#the-executables), [Overlay load addresses](#overlay-load-addresses) |
| What a PAL disc draws differently | [Text and title](#text-and-title) |
| How the engine reads a PAL disc | [Relocation maps](#relocation-maps) |
| What is still missing | [What remains](#what-remains) |

The text encoding, the accent cells and the route that lifts an official translation onto a USA disc are on [`pal-localizations.md`](../tooling/pal-localizations.md); the font page and the PAL text renderer are on [`dialog-font.md`](../formats/dialog-font.md#the-pal-page).

## At a glance

| Build | Executable | Language | `legaia_prot::DiscVersion` | Support |
|---|---|---|---|---|
| USA | `SCUS_942.54` | English | `Usa` | Full |
| France | `SCES_019.44` | French | `France` | Extract and view; engine experimental |
| Germany | `SCES_019.45` | German | `Germany` | Extract and view; engine experimental |
| Italy | `SCES_019.46` | Italian | `Italy` | Extract and view; engine experimental |
| Spain | `SCES_019.47` | Spanish | `Spain` | Extract and view; engine experimental |
| Europe | `SCES_017.52` | English | `EuropeEnglish` | Recognised; no map measured |
| Japan | `SCPS_100.59`, `SCPS_912.46` | Japanese | `Japan` | Recognised; another text codec |

`DiscVersion` is read from the `BOOT=` line of `SYSTEM.CNF` wherever a disc is opened, and `DiscVersion::support` is the one answer every host gives. The executable's own header is no guide: all four PAL programs carry the *North America* region string ([`pal-localizations.md`](../tooling/pal-localizations.md#mastering-metadata-quirks)).

## What works

| Stage | France | Germany | Italy | Spain |
|---|---|---|---|---|
| Recognised by name (`legaia-extract`, launcher, play page, patcher) | yes | yes | yes | yes |
| `legaia-extract`, all eight steps | yes | yes | yes | yes |
| Scene assets load (`legaia-engine info`) | yes | yes | yes | yes |
| Desktop engine: logos, title in the disc's language, New Game, the opening cutscene | yes | yes | yes | yes |
| Dialog rows in the disc's language, in the dialog face, accents drawn | yes | yes | not captured | yes |
| First town, pause menu, item names and descriptions in the disc's language | yes | yes | yes | yes |
| A battle: prompt, command ring, a spell, damage | yes | yes | yes | yes |
| Battle chip words in the disc's language | yes | yes | yes | yes |
| Shops, minigames, the rest of the story | not verified | not verified | not verified | not verified |
| Legaia Explorer, asset viewer | read through the map; not run | same | same | same |
| Browser play page | refused, by name | refused, by name | refused, by name | refused, by name |
| Patcher, randomizer, translation import, disc patches | USA only | USA only | USA only | USA only |
| PAL game rules (spoils, no stat boost) and 50 Hz timing | not modelled | not modelled | not modelled | not modelled |

"Yes" rows are backed by a run or a test: the disc-gated tests (set `LEGAIA_PAL_DISC_BIN` to any of the four images; `crates/engine-scene/tests/pal_disc_real.rs` holds most of them) and `play-window` runs whose screenshots were looked at. The battle is one random encounter in the first cave on each disc: the round prompt, the ring, a Seru spell and its damage. Nothing has been compared against the PAL game running in an emulator, so "yes" means *the engine shows this*, not *the engine matches retail PAL here*.

## Disc layout

All five discs are one Mode 2 / 2352 data track with the same 45 files in the same ISO 9660 tree: `SYSTEM.CNF`, the boot executable, `PROT.DAT`, `DMY.DAT`, `CDNAME.TXT`, `MOV/MV1..6.STR` and `XA/XA1..34.XA`.

| | USA | France | Germany | Italy | Spain |
|---|---|---|---|---|---|
| Image sectors | 198433 | 213206 | 213159 | 213219 | 213219 |
| Executable size | 442368 | 444416 | 446464 | 446464 | 446464 |
| Executable `t_addr` | `0x80010000` | `0x80010000` | `0x80010000` | `0x80010000` | `0x80010000` |
| Executable `pc0` | `0x80026C28` | `0x80027288` | `0x80027608` | `0x80027890` | `0x800278C0` |
| `$gp` | `0x8007B318` | `0x8007BBCC` | `0x8007C340` | `0x8007C0DC` | `0x8007C110` |
| `PROT.DAT` size | 121253888 | 121409536 | 121409536 | 121401344 | 121401344 |
| `PROT.DAT` rows / entries | 1236 / 1233 | 1236 / 1233 | 1236 / 1233 | 1236 / 1233 | 1236 / 1233 |
| `XA/*.XA` total | 162463744 | 192561152 | 192462848 | 192593920 | 192593920 |

- `DMY.DAT` is byte-identical on all five. `CDNAME.TXT` is byte-identical between USA, Germany and Spain and differs in a few label bytes on the other two.
- The six movies carry the same picture and sound: every sector's subheader and data are identical, and the only difference is the error-detection tail of some Form 2 sectors, which the mastering left zero on one side.
- All 34 XA files differ and are about 18.5% longer, with the same subheader coding. They account for nearly all of the 34 MB the PAL images gain.
- `SYSTEM.CNF` sets the same `TCB`, `EVENT` and `STACK` values.

## Where the archive differs

Entry `i` of `PROT.DAT` is the same logical asset on every disc: no entry is added, removed or reordered. Of the 1233 entries, 1018 are byte-identical to USA on the French, German and Spanish discs and 1019 on the Italian one. The 215 (214) that differ:

| Entries | What they are | How they differ |
|---|---|---|
| One or two per scene block (about 105) | The scene's event scripts and dialog | Translated text; about twenty grow by one sector |
| `0863..0865`, `0867`, `0870`, `0893` | Battle and sound data, the monster archive among them | Same sizes; translated names |
| `0874` | Resident effect textures | 51 sectors on USA, 25 on every PAL disc; carries the PAL [dialog face](#two-faces) |
| `0890` | The title art | 73 sectors on USA, 146 on every PAL disc: the USA pair, then [the PAL one](#the-title) |
| `0895..0987` | The boot pack and every code overlay | Re-linked code, translated string pools |
| Nine entries in `1196..1230` | Late data blocks | Translated text and art; four change size by a sector or two |

The two boot-resident regions ahead of entry 0 keep their sector bounds (LBA 3, 55 and 121 on every disc). The first one differs: it holds the dialog font, redrawn for the accented alphabet at the same offset. Eight of the differing entries are identical across the four PAL discs, so they are PAL changes rather than translations.

Of the counts `legaia-extract` reports, one moves: the German disc catalogues one raw TIM fewer than the others (1133 against 1134); the streaming-container, compressed-TIM (3019) and XA clip (316) counts are the same on all four.

## The executables

Each PAL executable is the USA program re-linked, not relocated by a constant. The same routines and tables appear in the same order with code and strings inserted along the way, so the distance from a USA address to its PAL counterpart grows in steps through the image: from nothing at the load address to `+0x67C` by the middle of the text section and `+0x8E0` at the item table on the French build. Aligning the two images word for word finds about fifty runs of constant distance that together cover 95% of the USA executable.

| | France | Germany | Italy | Spain |
|---|---|---|---|---|
| Runs of constant distance | 56 | 52 | 47 | 45 |
| USA bytes with a counterpart | 95.7% | 95.5% | 95.8% | 95.7% |
| Data segment starts (USA `0x8006F180`) | `0x8006F97C` | `0x8006FEDC` | `0x8006FE60` | `0x8006FE90` |
| Item table (USA `0x8007436C`) | `0x80074C4C` | `0x80075360` | `0x80075130` | `0x80075160` |
| Dialog width table (USA `0x80073F1C`) | `0x80074718` | `0x80074C78` | `0x80074BFC` | `0x80074C2C` |

The 5% without a counterpart is what was rewritten: the string pools, the text renderer and its preprocessor, and the two routines whose rules differ ([below](#rules-the-pal-programs-change)). The PAL programs also carry a second width table `0xE0` bytes past the first, holding the USA font's widths; which one a line reads is [below](#two-faces).

### Rules the PAL programs change

The PAL executables install an enemy's stats without the NTSC-U battle-load boost and pay half the record's gold and its whole EXP, where NTSC-U pays a quarter and three quarters. Both are code differences; the monster archive holds the same numbers on all four discs. Details: [`battle.md`](../subsystems/battle.md#no-boost-on-the-pal-executables), [`battle-formulas.md`](../subsystems/battle-formulas.md#regional-difference---the-pal-executables-pay-more).

## Overlay load addresses

The code overlays in `PROT.DAT` entries `0896..0987` load higher on the PAL builds, because the executable ahead of them is longer. Measured from the addresses the overlays themselves form:

| Slot | USA | France | Germany | Italy | Spain |
|---|---|---|---|---|---|
| Resident (field, battle, menu, minigames) | `0x801CE818` | `0x801CF0A8` | `0x801CF800` | `0x801CF5B8` | `0x801CF5E8` |
| Summon and cast modules | `0x801F69D8` | `0x801F7400` | `0x801F7D98` | `0x801F7AE8` | `0x801F7A20` |

Of the 92 overlay entries that differ from USA, about 60 keep the USA layout exactly: the same instructions at the same offsets, differing only in the addresses they name. The other 32 to 36 are re-laid, the field, battle and menu overlays among them. The menu overlay (`0899`) is one sector longer and the most changed, with 81% of its USA bytes finding a counterpart.

## Text and title

Three things a PAL disc draws differently from the USA one, each read off the disc's own code and data.

### Two faces

The PAL line renderer draws from two glyph pages. The French sibling of `FUN_80036888` (`0x80037088`; the other three builds carry the same body) keeps the USA walk and tests the per-call glyph padding word at both ends of it:

| Padding word | Width table | Texture page | Used by |
|---|---|---|---|
| zero | The table at the USA table's place, `widths[c] + 1` | `0x0E`: VRAM `(896, 0)`, the boot-resident page | Menus, battle, the narration crawl |
| non-zero | A second table `0xE0` bytes past it, `wide[c] + pad + 1` | `0x15`: VRAM `(320, 256)` | Field dialog rows, which the pager draws with padding `1` |

The advance is at French `0x8003740C..0x80037454` and the draw mode that names the page at `0x80037464..0x800374B8`. A byte addresses the same cell on both pages. The second page is a wider drawing of the same alphabet; it is the 256x256 4bpp TIM in the third LZS section of PROT `0874` whose image block uploads to `(320, 256)`, and its glyphs are one pixel wider than the second table's entries, the same relation the USA page has to the USA table.

`legaia_font::Font::with_dialog_face` carries the second page and table, and the engine session attaches them on a mapped PAL build, so a dialog row is laid out and drawn from the wide face and everything else from the narrow one.

The accented letters `0x80..=0x9F` are ordinary glyphs inside a line on every build. The pager's `(b & 0x7F) < 0x20` test (`0x801D8AAC` on USA, `0x801D933C` on the French overlay, the same instructions) reads the byte after a line's terminator, not one inside it.

### The title

PROT `0890` on a PAL disc is twice the USA entry: the USA pair of TIMs (the 320x256 backdrop page and the 256x256 title page), then a second pair `0x24448` bytes on. The second backdrop page is the USA one again. The second title page differs from row 197 down:

- its TM line reads "TM of Sony Computer Entertainment Europe Inc.";
- NEW GAME and CONTINUE are in the disc's language, one above the other at rows 224 and 240, where the USA page keeps both on one row.

The PAL menu overlay's title-strip records (`0x801E50A8`, the table the USA overlay has at the same place) address exactly that layout: records 3 and 4 are `(0, 224, w, 14)` and `(0, 240, w, 14)`, `w` being `0x70` on the French disc and `0x50` on the Spanish one, where USA has `(0, 224, 64, 16)` and `(64, 224, 64, 16)`. The other four records are the USA ones. So a PAL disc draws the second page, and the engine decodes the entry's last title page (`title_pak::title_tim_offset`) and takes the strip rects from the overlay at hand (`title_pak::title_strip_records`).

The third publisher logo in PROT `0895` is the SCEE one. It carries a 256-entry CLUT block where the USA logo has 16, which moves the fourth logo `0x1E0` bytes on.

### Battle words

The battle chips (`Begin`, `Run`, `Attack`, `Item`, `Spirit`, `Auto`, `Command`) are labels in the executable and the battle overlay, reached through pointer words and `lui` pairs the engine already follows. They resolve on all four discs through the relocation map, and the chips draw the disc's words.

## Relocation maps

A relocation map is the measured alignment of one PAL build against USA, committed as addresses only: runs of the form "these `len` bytes at USA offset `usa` sit at offset `other` in this build", for the executable and for each overlay entry, plus each overlay's load address on both builds. The maps live in `crates/prot/data/build-map/` and are read by `legaia_prot::build_map`.

The engine's disc layer uses a map to present a PAL disc in USA coordinates, so no table reader needs a second set of addresses:

- **The executable.** A read of `SCUS_942.54` on a mapped disc answers with the disc's own program laid out at the USA offsets, followed by the program as it is. Every pointer in the data segment is moved to point into that trailing copy. A reader that takes the item table at `0x8007436C` reads the French item table, and the name pointers in it reach the French strings however long they are.
- **The overlays.** A mapped entry is laid out at the USA offsets, and the addresses it forms are moved to where the USA build has the same thing: jump targets, pointer words, and `lui` pairs. An address naming bytes only the PAL build has, such as a re-packed string pool, points into a copy of the entry appended behind the USA-shaped half. The pause menu's labels are read where the overlay's own code loads them from, which is how they come out translated.
- **Everything else** is read as it is. Scene scripts, dialog, fonts, textures, models and sound are the disc's own.

The executable's laid-out text gets the same address treatment as an overlay's.

How close a view comes to the USA image is measurable with both discs: inside the mapped runs, a word of the view either equals the USA word or names something the map cannot place.

| Words equal to USA, inside mapped runs | France | Germany | Italy | Spain |
|---|---|---|---|---|
| Executable text | 94.6% | 94.4% | 94.1% | 94.1% |
| Field overlay (`0897`) | 93.6% | 93.3% | 93.0% | 93.0% |
| Battle overlay (`0898`) | 92.0% | 91.8% | 91.8% | 91.8% |
| Menu overlay (`0899`) | 89.3% | 89.3% | 88.9% | 89.3% |

Without the address moves the executable text stands at 87.1% on the French build. The map records each build's `$gp`, and the executable view moves a `$gp`-relative offset to its USA value where the cell it names has a USA counterpart in the image. That is a small share of them (148 words on the French build): most small-data accesses name cells past the end of the image, which no file-to-file alignment places. What still differs is mostly those, the other RAM-cell addresses, and data that was changed in place. An overlay's `$gp` offsets are left alone: an overlay mixes code and data, and measured against USA the move loses more words there than it gains.

Bytes the USA build has and the PAL build lacks read as zero. An address that points at a RAM cell, or from one overlay slot into another outside the battle overlay, is left naming the PAL address.

To measure a map, extract both discs and run:

```bash
prot-extract build-map --usa extracted --other extracted-fr -o crates/prot/data/build-map/SCES_019.44.map
```

`the_committed_map_is_what_the_discs_measure` re-measures the map from the two images, compares it with the committed file, and holds the table above to a floor. `the_usa_view_reads_the_builds_own_tables` checks the view against the item-table base the translation lift pins independently.

## What remains

- **Comparison with retail PAL.** Nothing here has been checked against the PAL game in an emulator. Every screen past the first town and the first cave's battle is unverified on every disc.
- **PAL rules and timing.** The engine applies the NTSC-U stat boost and spoils split on every disc, and runs its simulation at the NTSC rate. A PAL mode would need the two rule switches and a 50 Hz clock.
- **Captions outside the dialog box.** The opening's centred captions draw with wide word gaps on the French and Italian discs and tight on the German one. The PAL field overlays carry three routines with no USA counterpart that save the padding word, clear it, draw, and restore it (French `0x801D18E0`, `0x801E7564`, `0x801F0FDC`); what they draw is not traced, and the French and Italian preprocessors' x-tab escape (`0xC1 n`, `n >= 8`) is not ported either.
- **The SCEE logo** draws with a seam down its middle: its 256-entry CLUT block is read as one palette.
- **Unseen glyphs and tight chips.** The Spanish `ñ`, `¿` and `¡` have cells on both pages and widths in both tables, and the accented vowels draw in dialog, the menu and battle; no captured line happened to use those three. The Spanish `Comenzar` tab runs into the name tab beside it, whose seat is placed for `Begin`. The Italian round prompt's second chip reads `Esegui`, which has not been checked against the disc's script.
- **RAM addresses.** A reader that recognises a routine by the address of a RAM cell, or by an instruction sequence the PAL build changed, does not match on a PAL disc. Mapping the cells needs pairs measured from aligned instructions on both builds, which the map does not carry yet.
- **The browser play page** refuses a PAL disc by name and says the desktop engine plays it. Taking one needs the map path at five places in `crates/web-play`: the executable read, the scene host's index, the dialog face, the title page and strips, and the refusal itself, then a rebuilt bundle.
- **Legaia Explorer and the asset viewer** read a PAL disc's static tables through the map (equipment labels, the battle-backdrop mirror table) and item names at the build's own table; neither was run on a PAL disc for this page.
- **The patcher** writes USA addresses and refuses a PAL disc by name (`--allow-region-mismatch` overrides, and produces a corrupt image). The launcher does not offer disc patches on a PAL disc.
- **Europe-English.** No image was available to measure. It needs one `build-map` run and a row in `BuildMap::for_version`.

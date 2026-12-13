# PAL builds

The French, German and Italian discs of *Legend of Legaia* against the USA disc the project is written for: what is on them, where they differ, and how far each tool and the engine gets with one. Every figure here is measured from the retail images; the Spanish and European-English discs are listed but unmeasured.

The short version: the three discs carry the USA archive with the text swapped and the USA program re-linked. Extraction and viewing work as they do on the USA disc. The desktop engine starts on them through a relocation map and shows the disc's own language; that path is experimental.

| If you want | Go to |
|---|---|
| Which disc is which, and what works on it | [At a glance](#at-a-glance), [What works](#what-works) |
| How the disc differs from the USA one | [Disc layout](#disc-layout), [Where the archive differs](#where-the-archive-differs) |
| How the program differs | [The executables](#the-executables), [Overlay load addresses](#overlay-load-addresses) |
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
| Spain | `SCES_019.47` | Spanish | `Spain` | Recognised; no map measured |
| Europe | `SCES_017.52` | English | `EuropeEnglish` | Recognised; no map measured |
| Japan | `SCPS_100.59`, `SCPS_912.46` | Japanese | `Japan` | Recognised; another text codec |

`DiscVersion` is read from the `BOOT=` line of `SYSTEM.CNF` wherever a disc is opened, and `DiscVersion::support` is the one answer every host gives. The executable's own header is no guide: all three PAL programs carry the *North America* region string ([`pal-localizations.md`](../tooling/pal-localizations.md#mastering-metadata-quirks)).

## What works

| Stage | France | Germany | Italy |
|---|---|---|---|
| Recognised by name (`legaia-extract`, launcher, play page) | yes | yes | yes |
| `legaia-extract`, all eight steps | yes | yes | yes |
| Scene assets load (`legaia-engine info`) | yes | yes | yes |
| Desktop engine: title, New Game, the opening cutscene, the first town | yes | yes | yes |
| A battle: a round of commands, a spell, damage | yes | not run | not run |
| Dialog in the disc's language, accents drawn | yes | yes | yes |
| Item names and descriptions, pause-menu labels in the disc's language | yes | yes | yes |
| Battle command labels in the disc's language | partly | not run | not run |
| Shops, minigames, the rest of the story | not verified | not verified | not verified |
| Browser play page | refused, by name | refused, by name | refused, by name |
| Patcher, randomizer, translation import, disc patches | USA only | USA only | USA only |
| PAL game rules (spoils, no stat boost) and 50 Hz timing | not modelled | not modelled | not modelled |

"Yes" rows are backed by a run or a test: the disc-gated tests (set `LEGAIA_PAL_DISC_BIN` to any of the three images; `crates/engine-scene/tests/pal_disc_real.rs` holds most of them) and `play-window` runs from the title screen into the opening, of the first town with the pause menu open, and of one battle on the French disc. In that battle the spell name and the action banner are French, while the command ring keeps the engine's English labels and leaves one blank. Nothing has been compared against the PAL game running in an emulator, so "yes" means *the engine shows this*, not *the engine matches retail PAL here*.

## Disc layout

All four discs are one Mode 2 / 2352 data track with the same 45 files in the same ISO 9660 tree: `SYSTEM.CNF`, the boot executable, `PROT.DAT`, `DMY.DAT`, `CDNAME.TXT`, `MOV/MV1..6.STR` and `XA/XA1..34.XA`.

| | USA | France | Germany | Italy |
|---|---|---|---|---|
| Image sectors | 198433 | 213206 | 213159 | 213219 |
| Executable size | 442368 | 444416 | 446464 | 446464 |
| Executable `t_addr` | `0x80010000` | `0x80010000` | `0x80010000` | `0x80010000` |
| Executable `pc0` | `0x80026C28` | `0x80027288` | `0x80027608` | `0x80027890` |
| `PROT.DAT` size | 121253888 | 121409536 | 121409536 | 121401344 |
| `PROT.DAT` rows / entries | 1236 / 1233 | 1236 / 1233 | 1236 / 1233 | 1236 / 1233 |
| `XA/*.XA` total | 162463744 | 192561152 | 192462848 | 192593920 |

- `DMY.DAT` is byte-identical on all four. `CDNAME.TXT` is byte-identical between USA and Germany and differs in a few label bytes on the other two.
- The six movies carry the same picture and sound: every sector's subheader and data are identical, and the only difference is the error-detection tail of some Form 2 sectors, which the mastering left zero on one side.
- All 34 XA files differ and are about 18.5% longer, with the same subheader coding. They account for nearly all of the 34 MB the PAL images gain.
- `SYSTEM.CNF` sets the same `TCB`, `EVENT` and `STACK` values.

## Where the archive differs

Entry `i` of `PROT.DAT` is the same logical asset on every disc: no entry is added, removed or reordered. Of the 1233 entries, 1018 are byte-identical to USA on the French and German discs and 1019 on the Italian one. The 215 (214) that differ:

| Entries | What they are | How they differ |
|---|---|---|
| One or two per scene block (about 105) | The scene's event scripts and dialog | Translated text; about twenty grow by one sector |
| `0863..0865`, `0867`, `0870`, `0893` | Battle and sound data, the monster archive among them | Same sizes; translated names |
| `0874` | An effect file | 51 sectors on USA, 25 on every PAL disc |
| `0890` | A sound bank | 73 sectors on USA, 146 on every PAL disc |
| `0895..0987` | The boot pack and every code overlay | Re-linked code, translated string pools |
| Nine entries in `1196..1230` | Late data blocks | Translated text and art; four change size by a sector or two |

The two boot-resident regions ahead of entry 0 keep their sector bounds (LBA 3, 55 and 121 on every disc). The first one differs: it holds the dialog font, redrawn for the accented alphabet at the same offset. Eight of the differing entries are identical across the three PAL discs, so they are PAL changes rather than translations.

Of the counts `legaia-extract` reports, one moves: the German disc catalogues one raw TIM fewer than the others (1133 against 1134); the streaming-container, compressed-TIM (3019) and XA clip (316) counts are the same on all four.

## The executables

Each PAL executable is the USA program re-linked, not relocated by a constant. The same routines and tables appear in the same order with code and strings inserted along the way, so the distance from a USA address to its PAL counterpart grows in steps through the image: from nothing at the load address to `+0x67C` by the middle of the text section and `+0x8E0` at the item table on the French build. Aligning the two images word for word finds about fifty runs of constant distance that together cover 95% of the USA executable.

| | France | Germany | Italy |
|---|---|---|---|
| Runs of constant distance | 56 | 52 | 47 |
| USA bytes with a counterpart | 95.7% | 95.5% | 95.8% |
| Data segment starts (USA `0x8006F180`) | `0x8006F97C` | `0x8006FEDC` | `0x8006FE60` |
| Item table (USA `0x8007436C`) | `0x80074C4C` | `0x80075360` | `0x80075130` |
| Dialog width table (USA `0x80073F1C`) | `0x80074718` | `0x80074C78` | `0x80074BFC` |

The 5% without a counterpart is what was rewritten: the string pools, the text renderer and its preprocessor, and the two routines whose rules differ ([below](#rules-the-pal-programs-change)). The PAL programs also carry a second 224-byte width table directly after the dialog one, holding the USA font's widths; the dialog renderer reads the first.

### Rules the PAL programs change

The PAL executables install an enemy's stats without the NTSC-U battle-load boost and pay half the record's gold and its whole EXP, where NTSC-U pays a quarter and three quarters. Both are code differences; the monster archive holds the same numbers on all four discs. Details: [`battle.md`](../subsystems/battle.md#no-boost-on-the-pal-executables), [`battle-formulas.md`](../subsystems/battle-formulas.md#regional-difference---the-pal-executables-pay-more).

## Overlay load addresses

The code overlays in `PROT.DAT` entries `0896..0987` load higher on the PAL builds, because the executable ahead of them is longer. Measured from the addresses the overlays themselves form:

| Slot | USA | France | Germany | Italy |
|---|---|---|---|---|
| Resident (field, battle, menu, minigames) | `0x801CE818` | `0x801CF0A8` | `0x801CF800` | `0x801CF5B8` |
| Summon and cast modules | `0x801F69D8` | `0x801F7400` | `0x801F7D98` | `0x801F7AE8` |

Of the 92 overlay entries that differ from USA, about 60 keep the USA layout exactly: the same instructions at the same offsets, differing only in the addresses they name. The other 32 or 33 are re-laid, the field, battle and menu overlays among them. The menu overlay (`0899`) is one sector longer and the most changed, with 81% of its USA bytes finding a counterpart.

## Relocation maps

A relocation map is the measured alignment of one PAL build against USA, committed as addresses only: runs of the form "these `len` bytes at USA offset `usa` sit at offset `other` in this build", for the executable and for each overlay entry, plus each overlay's load address on both builds. The maps live in `crates/prot/data/build-map/` and are read by `legaia_prot::build_map`.

The engine's disc layer uses a map to present a PAL disc in USA coordinates, so no table reader needs a second set of addresses:

- **The executable.** A read of `SCUS_942.54` on a mapped disc answers with the disc's own program laid out at the USA offsets, followed by the program as it is. Every pointer in the data segment is moved to point into that trailing copy. A reader that takes the item table at `0x8007436C` reads the French item table, and the name pointers in it reach the French strings however long they are.
- **The overlays.** A mapped entry is laid out at the USA offsets, and the addresses it forms are moved to where the USA build has the same thing: jump targets, pointer words, and `lui` pairs. An address naming bytes only the PAL build has, such as a re-packed string pool, points into a copy of the entry appended behind the USA-shaped half. The pause menu's labels are read where the overlay's own code loads them from, which is how they come out translated.
- **Everything else** is read as it is. Scene scripts, dialog, fonts, textures, models and sound are the disc's own.

The executable's laid-out text gets the same address treatment as an overlay's.

How close a view comes to the USA image is measurable with both discs: inside the mapped runs, a word of the view either equals the USA word or names something the map cannot place.

| Words equal to USA, inside mapped runs | France | Germany | Italy |
|---|---|---|---|
| Executable text | 94.5% | 94.3% | 94.0% |
| Field overlay (`0897`) | 93.6% | 93.3% | 93.0% |
| Battle overlay (`0898`) | 92.0% | 91.8% | 91.8% |
| Menu overlay (`0899`) | 89.3% | 89.3% | 88.9% |

Without the address moves the executable text stands at 87.1% on the French build. What still differs is mostly of three kinds: `$gp`-relative accesses (the small-data offsets differ per build), addresses of RAM cells past the end of the image, and data that was changed in place.

Bytes the USA build has and the PAL build lacks read as zero. An address that points at a RAM cell, or from one overlay slot into another outside the battle overlay, is left naming the PAL address.

To measure a map, extract both discs and run:

```bash
prot-extract build-map --usa extracted --other extracted-fr -o crates/prot/data/build-map/SCES_019.44.map
```

`the_committed_map_is_what_the_discs_measure` re-measures the map from the two images, compares it with the committed file, and holds the table above to a floor. `the_usa_view_reads_the_builds_own_tables` checks the view against the item-table base the translation lift pins independently.

## What remains

- **Comparison with retail PAL.** Nothing here has been checked against the PAL game in an emulator: glyph spacing (French and Italian lines draw with wide word gaps where German ones do not), the title's legal lines, the HUD badges and every screen past the first town are unverified.
- **PAL rules and timing.** The engine applies the NTSC-U stat boost and spoils split on every disc, and runs its simulation at the NTSC rate. A PAL mode would need the two rule switches and a 50 Hz clock.
- **Battle labels.** The command ring's labels are read from fixed addresses in the battle overlay's string pool, which the PAL builds re-pack. They fall back to English, and one reads empty. They need the reference sites the menu labels already have ([`menu_string_refs`](../../crates/game-tables/src/menu_string_refs.rs)).
- **Code-shaped readers.** A reader that recognises a routine by a `$gp`-relative offset, by the address of a RAM cell, or by an instruction sequence the PAL build changed, does not match. Moving the `$gp`-relative offsets needs each build's `$gp` and is the next step for the map. The cast decoders that read overlay code have been run for one spell on one disc.
- **RAM addresses.** Globals in the BSS sit at other addresses on PAL. The engine keeps its own state, so this matters only to tools that read a running PAL game.
- **The browser play page** refuses a PAL disc by name; its bundle does not carry the map path.
- **The patcher** writes USA addresses and refuses a PAL disc by name (`--allow-region-mismatch` overrides, and produces a corrupt image). The launcher does not offer disc patches on a PAL disc.
- **Spain and Europe-English.** No image was available to measure. Each needs one `build-map` run and a row in `BuildMap::for_version`.

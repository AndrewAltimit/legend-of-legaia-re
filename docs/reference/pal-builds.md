# PAL builds

The French, German, Italian and Spanish discs of *Legend of Legaia* against the USA disc the project is written for: what is on them, where they differ, and how far each tool and the engine gets with one. Every figure here is measured from the retail images; the European-English disc is listed but unmeasured.

In short, the four discs have the USA archive with translated text and the USA program re-linked. Extraction and viewing work as they do on the USA disc. The engine plays them through a relocation map, in the disc's own language, from New Game to the credits. The port's own menus are in English, and the patcher, the randomizer and translations need the USA disc.

| If you want | Go to |
|---|---|
| Which disc is which, and what works on it | [At a glance](#at-a-glance), [What works](#supported-features) |
| How the disc differs from the USA one | [Disc layout](#disc-layout), [Where the archive differs](#where-the-archive-differs) |
| How the program differs | [The executables](#the-executables), [Overlay load addresses](#overlay-load-addresses) |
| What a PAL disc draws differently | [Text and title](#text-and-title) |
| How the engine reads a PAL disc | [Relocation maps](#relocation-maps) |
| What is still missing | [What remains](#open-work) |

The text encoding, the accent cells and the way to transfer an official translation to a USA disc are on [`pal-localizations.md`](../tooling/pal-localizations.md); the font page and the PAL text renderer are on [`dialog-font.md`](../formats/dialog-font.md#the-pal-page).

## At a glance

| Build | Executable | Language | `legaia_prot::DiscVersion` | Support |
|---|---|---|---|---|
| USA | `SCUS_942.54` | English | `Usa` | Full |
| France | `SCES_019.44` | French | `France` | Extract, view and play |
| Germany | `SCES_019.45` | German | `Germany` | Extract, view and play |
| Italy | `SCES_019.46` | Italian | `Italy` | Extract, view and play |
| Spain | `SCES_019.47` | Spanish | `Spain` | Extract, view and play |
| Europe | `SCES_017.52` | English | `EuropeEnglish` | Recognised; no map measured |
| Japan | `SCPS_100.59`, `SCPS_912.46` | Japanese | `Japan` | Recognised; another text codec |

`DiscVersion` is read from the `BOOT=` line of `SYSTEM.CNF` wherever a disc is opened, and every program in the project uses `DiscVersion::support`. The executable's header does not identify the region: all four PAL programs contain the *North America* region string ([`pal-localizations.md`](../tooling/pal-localizations.md#mastering-metadata-quirks)).

<a id="what-works"></a>

## Supported features

| Stage | France | Germany | Italy | Spain |
|---|---|---|---|---|
| Recognised by name (`legaia-extract`, launcher, play page, patcher) | yes | yes | yes | yes |
| `legaia-extract`, all eight steps | yes | yes | yes | yes |
| Scene assets load (`legaia-engine info`) | yes | yes | yes | yes |
| Desktop engine: logos, title in the disc's language, New Game | yes | yes | yes | yes, against a retail recording |
| Opening narration, in the dialog face with its accents | yes, against a retail recording | by the same code | yes, against a retail recording | yes, against a retail recording |
| Dialog rows in the disc's language, accents drawn | yes | yes | yes | yes, against a retail recording |
| First town, pause menu, item list | yes | yes | yes | yes, against a retail recording |
| A battle: prompt, command ring, a spell, damage | yes | yes | yes | yes, against a retail recording |
| PAL spoils and unboosted monsters | by the disc's build | same | same | same |
| Name entry: the disc's letter grid and labels | by the same code | yes, against a retail recording | by the same code | yes, against a retail recording |
| Shop: every shop found, its window in the disc's words | yes | yes | yes | yes |
| Save from the pause menu, continue from the title; a USA card on this disc and this disc's card on USA | yes | yes | yes | yes |
| Level-up and victory windows | yes | yes | yes | yes |
| Status, magic, equipment, options and load pages | yes | yes | yes | yes |
| Fishing, slot machine, Baka Fighter, Muscle Dome, dance: menus, rules, HUD | yes | yes | yes | yes |
| An inn stay, the staff roll | yes | yes | yes | yes |
| The story from New Game to the credits, on the pad | yes | yes | yes | yes |
| Chests, gifts, counters and inns: the USA disc's items and prices, in the disc's words | yes | yes | yes | yes |
| Legaia Explorer | read through the map | same | same | launched and looked at |
| Browser asset pages: viewer, characters, NPCs, bestiary, magic, arts, shops, media, minigames | yes | yes | yes | yes |
| Browser play page: pause menu, magic page, shop, a battle's menus, the five minigames | yes | yes, and the overworld | yes | yes, and the title and opening narration |
| Patcher, randomizer, translation import and workbench, disc patches | USA only | USA only | USA only | USA only |
| 50 Hz timing (*PAL speed* row, `--pal-50hz`; off by default) | yes | yes | yes | yes, ticks and music timed |

"Yes" rows are backed by a run or a test: the disc-gated tests (set `LEGAIA_PAL_DISC_BIN` to any of the four images; `crates/engine-scene/tests/pal_disc_real.rs` holds most of them) and `play-window` runs whose screenshots were looked at. The battle is one random encounter in the first cave on each disc: the round prompt, the ring, a Seru spell and its damage.

Two tests cover the game as a whole:

- **The story.** The [full-game ladder](../tooling/full-game-ladder/running.md#selecting-what-runs) plays a disc's extracted tree when `LEGAIA_FGL_EXTRACTED_DIR` names it. On each of the four discs its continuous run goes from New Game to the credits on pad input, through all 35 milestones, without reloading a save.
- **Chests and talks.** `crates/parity/tests/pal_walk_disc.rs` enters every scene on the USA disc and on the PAL one, touches every character and object that speaks, and compares what each touch gives, sells and charges. It also checks that the text is translated and that the disc's font has a drawing for every letter. All chests and all counters are reached. A few gifts are not, because the story has to lead up to them; the test prints their list. What a placed object or a story beat gives without a talk, such as the Point Card, is covered only as far as the story run takes it.

The letters without a drawing are the discs' own. The French text writes `Î` as `0xD7` in seven talks and the Italian text writes `°` as `0xF8` in one; both fonts have the unused-cell box there, and [the console draws the box too](../formats/dialog-font.md#the-pal-page). The French talks also write `@` where the USA ones put the `G` after a price. That cell is empty and has no width on every disc, so a French price in a talk shows the number alone.

"Against a retail recording" means the engine's screen was compared by eye with the same screen of that disc running in PCSX-Redux; on the Spanish disc that is the publisher logos, the title, the opening narration and its title card, the name entry, the first dialog in Rim Elm, the field status plaque, the pause menu and its item list. [What the recording settled](#retail-recording) lists the differences it found.

The German disc was recorded over the same stretch and compared with the engine at the opening narration, the name entry, the first dialog and the pause menu; the French and Italian discs through the opening narration only. One battle was recorded on the Spanish disc, a Green Slime forced from free roam in Rim Elm ([below](#the-retail-battle)); for the other battle rows only the engine's own screen was checked.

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
- The six movies have the same picture and sound: every sector's subheader and data are identical, and the only difference is the error-detection tail of some Form 2 sectors, which the mastering left zero on one side.
- All 34 XA files differ and are about 18.5% longer, with the same subheader coding. They account for nearly all of the 34 MB the PAL images gain.
- `SYSTEM.CNF` sets the same `TCB`, `EVENT` and `STACK` values.

## Where the archive differs

Entry `i` of `PROT.DAT` is the same logical asset on every disc: no entry is added, removed or reordered. Of the 1233 entries, 1018 are byte-identical to USA on the French, German and Spanish discs and 1019 on the Italian one. The 215 (214) that differ:

| Entries | What they are | How they differ |
|---|---|---|
| One or two per scene block (about 105) | The scene's event scripts and dialog | Translated text; about twenty grow by one sector |
| `0863..0865`, `0867`, `0870`, `0893` | Battle and sound data, the monster archive among them | Same sizes; translated names |
| `0874` | Resident effect textures | 51 sectors on USA, 25 on every PAL disc; contains the PAL [dialog face](#two-glyph-pages) |
| `0890` | The title art | 73 sectors on USA, 146 on every PAL disc: the USA pair, then [the PAL one](#the-title) |
| `0895..0987` | The boot pack and every code overlay | Re-linked code, translated string pools |
| Nine entries in `1196..1230` | Late data blocks | Translated text and art; four change size by a sector or two |

The two boot-resident regions ahead of entry 0 keep their sector bounds (LBA 3, 55 and 121 on every disc). The first one differs: it holds the dialog font, redrawn for the accented alphabet at the same offset. Eight of the differing entries are identical across the four PAL discs, so they are PAL changes rather than translations.

Of the counts `legaia-extract` reports, one differs: the German disc catalogues one raw TIM fewer than the others (1133 against 1134); the streaming-container, compressed-TIM (3019) and XA clip (316) counts are the same on all four.

## The executables

Each PAL executable is the USA program re-linked, not relocated by a constant. The same routines and tables appear in the same order with code and strings inserted along the way, so the distance from a USA address to its PAL counterpart grows in steps through the image: from nothing at the load address to `+0x67C` by the middle of the text section and `+0x8E0` at the item table on the French build. Aligning the two images word for word finds about fifty runs of constant distance that together cover 95% of the USA executable.

| | France | Germany | Italy | Spain |
|---|---|---|---|---|
| Runs of constant distance | 56 | 52 | 47 | 45 |
| USA bytes with a counterpart | 95.7% | 95.5% | 95.8% | 95.7% |
| Data segment starts (USA `0x8006F180`) | `0x8006F97C` | `0x8006FEDC` | `0x8006FE60` | `0x8006FE90` |
| Item table (USA `0x8007436C`) | `0x80074C4C` | `0x80075360` | `0x80075130` | `0x80075160` |
| Dialog width table (USA `0x80073F1C`) | `0x80074718` | `0x80074C78` | `0x80074BFC` | `0x80074C2C` |

The 5% without a counterpart is what was rewritten: the string pools, the text renderer and its preprocessor, and the two routines whose rules differ ([below](#rules-the-pal-programs-change)). The PAL programs also have a second width table `0xE0` bytes past the first, with the USA font's widths; which one a line reads is [below](#two-glyph-pages).

### Rules the PAL programs change

The PAL executables install an enemy's stats without the NTSC-U battle-load boost and pay half the record's gold and its whole EXP, where NTSC-U pays a quarter and three quarters. Both are code differences; the monster archive holds the same numbers on all four discs. Details: [`battle.md`](../subsystems/battle.md#no-boost-on-the-pal-executables), [`battle-formulas.md`](../subsystems/battle-formulas.md#regional-difference---the-pal-executables-pay-more).

All four PAL executables have both differences. The Spanish spoils routine adds the full accumulator to the party's gold (`0x8004FF24..0x8004FF34`, where NTSC-U halves it at `0x8004F0DC`) and passes the EXP sum directly to its rounding-up divide (`0x8004FFC8..0x8004FFE4`, with no `sum - (sum >> 2)` ahead of it). Its battle loader copies each of the record's six stat halfwords into the actor pair and goes on to the spell list (`0x80055F74..0x80056038`); no PAL executable reads the fight-class byte `ctx[+0x287]` anywhere, against eight reads in the NTSC-U one.

The engine chooses the rules by the disc's build: `RegionRules::for_disc` (`crates/engine-core`) gives a session on a PAL disc the PAL spoils and the unboosted install, and every other session the NTSC-U rules. The new-game bag differs too: the PAL routine starts with fewer of the first item, and stores that count from a saved register, which the session reads in the executable's own layout.

<a id="what-a-50-hz-clock-changes"></a>

### Effects of the 50 Hz clock

Every PAL program switches the console to PAL video at boot and leaves the game's per-vsync steps as the NTSC-U program has them, so a PAL console plays every frame-counted step at five sixths of the NTSC-U pace while the music keeps its tempo. The Spanish executable differs from the NTSC-U one as follows:

- **Video.** The boot routine calls libetc's `SetVideoMode(1)` (`jal` at `0x80016B34`, Spanish `0x800615D8`) ahead of `ResetGraph`; the NTSC-U boot (`0x80015E90`) makes no such call. `PutDispEnv` reads the mode through `GetVideoMode` and sets the PAL bit of GP1 `0x08`. The vertical blank, which every frame-counted wait counts, comes fifty times a second.
- **Pacing.** The executables keep the NTSC-U per-vsync constants. The aligned runs differ in a handful of immediates outside the text and spoils code, and the timing ones are the adaptive frame step's hblank thresholds (`0x80017124..0x80017148`: `0xF1` / `0x1FF` / `0x2D1` become `0x119` / `0x245` / `0x317`, for a field of 313 lines). The field overlay rescales two wall-clock limits of the escape-timer actor (its expired hold `0x79` becomes `0x65`, the ink threshold `0x708` becomes `0x5DC`, at NA `0x801D3098` / `0x801D30D8`); walk speeds, animation steps and the rest stay per vsync.
- **Music.** The sound start calls `SsSetTickMode(4)` where the NTSC-U one calls `SsSetTickMode(1)` (`0x80026688`), and libsnd's case for mode `4` sets a tick divisor of `50` where mode `1` sets `60` ([`sequencer.md`](../subsystems/audio/sequencer.md#where-wall-clock-tempo-becomes-an-integer-tick-step)). The tempo budget is spent fifty times a second, so a score keeps its tempo in seconds within the budget's rounding; per-vsync volume slides run at the slower tick.
- **Streamed audio and video.** The XA voice banks are about 18.5% longer on a PAL disc, the same coding at more sectors, and the movies are payload-identical. The engine plays a bank at the length the disc gives it.

The engine runs a PAL disc at the NTSC-U pace by default: the port's clock ticks sixty times a second on every disc, which removes the PAL slowdown. The *PAL speed (50 Hz)* option (`OptionsState::pal_clock`) runs the PAL clock instead: the sim on a 50 Hz `SimStepper` (`frame_step::VsyncRate::Pal`) and every sequencer on 882-sample flush periods with the divisor `50`. The launcher, the game's `F12` page and the browser play page list the row only while a PAL disc is in use; `play-window --pal-50hz` turns it on for a session.

It can be switched during play: the stepper changes its rate at once and a playing score takes the new rate at its next flush period, keeping its tempo.
Measured on the Spanish disc in Rim Elm (`play-window` under Xvfb, ticks counted from the window's pacing log over about 30 s): 49.9 ticks a second with the row on, 59.7 with it off, and 60.0 on the USA disc with it on. A score of quarter notes at 120 BPM keys every 0.500 s at 60 Hz, at 50 Hz, and on either side of a switch made mid-score. The escape-timer actor takes the PAL overlay's two limits on the 50 Hz clock (`EscapeTimerLimits::for_clock`, from `World::toggles.pal_50hz`, which the options sync sets on a PAL disc with the row on): `0x65` vsyncs of expired readout and safe ink from `0x5DC`, the same two seconds and thirty seconds of wall clock the NTSC-U values give at 60 Hz, which the default clock keeps.

## Overlay load addresses

The code overlays in `PROT.DAT` entries `0896..0987` load higher on the PAL builds, because the executable ahead of them is longer. Measured from the addresses the overlays themselves form:

| Slot | USA | France | Germany | Italy | Spain |
|---|---|---|---|---|---|
| Resident (field, battle, menu, minigames) | `0x801CE818` | `0x801CF0A8` | `0x801CF800` | `0x801CF5B8` | `0x801CF5E8` |
| Summon and cast modules | `0x801F69D8` | `0x801F7400` | `0x801F7D98` | `0x801F7AE8` | `0x801F7A20` |

Of the 92 overlay entries that differ from USA, about 60 keep the USA layout exactly: the same instructions at the same offsets, differing only in the addresses they name. The other 32 to 36 have a different layout, the field, battle and menu overlays among them. The menu overlay (`0899`) is one sector longer and the most changed, with 81% of its USA bytes finding a counterpart.

## Text and title

A PAL disc draws three things differently from the USA one. Each is read from the disc's code and data.

<a id="two-faces"></a>

### Two glyph pages

The PAL line renderer draws from two glyph pages. The French version of `FUN_80036888` (`0x80037088`; the other three builds have the same code) goes through a line like the USA one and tests the per-call glyph padding word at both ends of it:

| Padding word | Width table | Texture page | Used by |
|---|---|---|---|
| zero | The build's first table, `widths[c] + 1` | `0x0E`: VRAM `(896, 0)`, the boot-resident page | Menus, names, lists, battle |
| non-zero | A second table `0xE0` bytes past it, `wide[c] + pad + 1` | `0x15`: VRAM `(320, 256)` | Field dialog rows, which the pager draws with padding `1`, and the narration crawl |

The second table has the USA table's bytes, so the map sends the USA table's address to the first table and a reader of the USA address in the USA-coordinate view finds the second. The engine session takes the first table for its menu face and the second for its dialog face (`attach_pal_dialog_face`); a font built from the view alone advances menu text by the dialog face's wider steps.

The crawl is in the dialog face because of the PAL roller: the NTSC-U roller `FUN_80037174` measures and draws a line without changing the padding word (`0`), while the PAL one saves the word, stores `1`, calls the measure and the draw, and restores it (Spanish `0x80038364..0x80038394`). The measure includes the line's leading `0x1F`, so that byte adds the second table's width for `0x1F` plus two.

Three routines of the PAL field overlay (PROT `0897`) do the opposite around a character's name: they save the word, clear it, draw or measure the name, and restore it (French `0x801D18E0..0x801D1924` beside a party member's name, `0x801E7564..0x801E773C` across the name-entry grid, `0x801F0FDC..0x801F1010` around the typed name's width test). A name is therefore in the menu face even while a dialog box is up.

The advance is at French `0x8003740C..0x80037454` and the draw mode that names the page at `0x80037464..0x800374B8`. A byte addresses the same cell on both pages. The second page is a wider drawing of the same alphabet; it is the 256x256 4bpp TIM in the third LZS section of PROT `0874` whose image block uploads to `(320, 256)`, and its glyphs are one pixel wider than the second table's entries, the same relation the USA page has to the USA table.

`legaia_font::Font::with_dialog_face` holds the second page and table, and the engine session attaches them on a mapped PAL build, so a dialog row is laid out and drawn from the wide face and everything else from the narrow one.

The accented letters `0x80..=0x9F` are ordinary glyphs inside a line on every build. The pager's `(b & 0x7F) < 0x20` test (`0x801D8AAC` on USA, `0x801D933C` on the French overlay, the same instructions) reads the byte after a line's terminator, not one inside it.

### The title

PROT `0890` on a PAL disc is twice the USA entry: the USA pair of TIMs (the 320x256 backdrop page and the 256x256 title page), then a second pair `0x24448` bytes on. The second backdrop page is the USA one again. The second title page differs from row 197 down:

- its TM line reads "TM of Sony Computer Entertainment Europe Inc.";
- NEW GAME and CONTINUE are in the disc's language, one above the other at rows 224 and 240, where the USA page keeps both on one row.

The PAL menu overlay's title-strip records (`0x801E50A8`, the table the USA overlay has at the same place) match that layout: records 3 and 4 are `(0, 224, w, 14)` and `(0, 240, w, 14)`, `w` being `0x70` on the French disc and `0x50` on the Spanish one, where USA has `(0, 224, 64, 16)` and `(64, 224, 64, 16)`. The other four records are the USA ones. So a PAL disc draws the second page, and the engine decodes the entry's last title page (`title_pak::title_tim_offset`) and takes the strip rects from the overlay at hand (`title_pak::title_strip_records`).

The third publisher logo in PROT `0895` is the SCEE one. It has a 256-entry CLUT block where the USA logo has 16, so the fourth logo starts `0x1E0` bytes later. It is also narrower: the two descriptor records that draw it (the third and fourth of the six behind the last TIM) are `0xF2` and `0xF0` texels wide where the SCEA ones are `0xFD` and `0xFC`. The pair drawer centres each half from its own record's width, so the engine takes the pair's quads from the disc's records (`publisher_logos::publisher_pair_quads`); drawn at the SCEA widths the two halves run past their text and leave a seam.

### Battle words

The battle chips (`Begin`, `Run`, `Attack`, `Item`, `Spirit`, `Auto`, `Command`) are labels in the executable and the battle overlay, reached through pointer words and `lui` pairs the engine already follows. They resolve on all four discs through the relocation map, and the chips draw the disc's words.

## Relocation maps

A relocation map is the measured alignment of one PAL build against USA, committed as addresses only: runs of the form "these `len` bytes at USA offset `usa` are at offset `other` in this build", for the executable and for each overlay entry, plus each overlay's load address on both builds. The maps are in `crates/prot/data/build-map/` and are read by `legaia_prot::build_map`.

The engine's disc layer uses a map to present a PAL disc in USA coordinates, so no table reader needs a second set of addresses:

- **The executable.** A read of `SCUS_942.54` on a mapped disc returns the disc's own program laid out at the USA offsets, followed by the program as it is. Every pointer in the data segment is moved to point into that trailing copy. A reader that takes the item table at `0x8007436C` reads the French item table, and the name pointers in it point to the French strings, which can be of any length.
- **The overlays.** A mapped entry is laid out at the USA offsets, and the addresses it forms are moved to where the USA build has the same thing: jump targets, pointer words, and `lui` pairs. An address naming bytes only the PAL build has, such as a re-packed string pool, points into a copy of the entry appended behind the USA-shaped half. The pause menu's labels are read from the place where the overlay's code loads them, so they are translated.
- **Everything else** is read as it is. Scene scripts, dialog, fonts, textures, models and sound are the disc's own.

The executable's laid-out text gets the same address treatment as an overlay's.

Some strings the USA code names with a `lui` pair are reached through a pointer table on a PAL build, such as the memory-card notices. No run covers those, so a map ends with hand-placed lines, `alias usa len other`, applied after the runs: the table's word is laid over the USA `lui`, and the string reader (`string_refs::resolve` in `overlay-images`) takes a word that lies inside the image as the address itself. `build-map` keeps an overlay's lines when it writes over an existing map. An alias also places a moved instruction, for a constant that is read off the code, and it is looked at before the runs when an address is translated.

A run can end inside a string, because two builds' strings may open with the same bytes. An address of such a string is sent to the copy behind the USA-shaped half, so the string is read whole.

With both discs the view can be compared with the USA image: inside the mapped runs, a word of the view either equals the USA word or names something the map cannot place.

| Words equal to USA, inside mapped runs | France | Germany | Italy | Spain |
|---|---|---|---|---|
| Executable text | 94.6% | 94.4% | 94.1% | 94.1% |
| Field overlay (`0897`) | 93.6% | 93.3% | 93.0% | 93.0% |
| Battle overlay (`0898`) | 92.0% | 91.8% | 91.8% | 91.8% |
| Menu overlay (`0899`) | 89.3% | 89.3% | 88.9% | 89.3% |

Without the address moves the executable text is at 87.1% on the French build. The map records each build's `$gp`, and the executable view moves a `$gp`-relative offset to its USA value where the cell it names has a USA counterpart in the image. That is a small share of them (148 words on the French build): most small-data accesses name cells past the end of the image, which no file-to-file alignment places. What still differs is mostly those, the other RAM-cell addresses, and data that was changed in place. An overlay's `$gp` offsets are left alone: an overlay mixes code and data, and measured against USA the move loses more words there than it gains.

Bytes the USA build has and the PAL build lacks read as zero. An address that points at a RAM cell, or from one overlay slot into another outside the battle overlay, keeps the PAL address.

To measure a map, extract both discs and run:

```bash
prot-extract build-map --usa extracted --other extracted-fr -o crates/prot/data/build-map/SCES_019.44.map
```

`the_committed_map_is_what_the_discs_measure` re-measures the map from the two images, compares it with the committed file, and checks the table above against minimum values. `the_usa_view_reads_the_builds_own_tables` checks the view against the item-table base that the translation transfer finds independently.

## Name entry

The name-entry screen's letter grid is the field overlay's own table on every build ([`name_entry_grid`](../../crates/ui-formats/src/name_entry_grid.rs)), found by the run of sentinels in its control row:

| Build | Columns | Separators | Control row (backspace, default, end) |
|---|---|---|---|
| USA | 17 | columns 5 and 11 | 6, 6, 5 |
| Germany | 17 | columns 5 and 11 | 6, 6, 5 |
| France | 19 | none | 6, 7, 6 |
| Italy | 19 | columns 6 and 13 | 7, 7, 5 |
| Spain | 19 | columns 6 and 13 | 7, 7, 5 |

The Spanish code is the NTSC-U code with other constants: `0x13` columns, `0x72` glyph cells, `0x85` cells in all, the opening cell `0x82` (`0x74` on NTSC-U), nine glyphs at most, and a name kept only while it measures under `0x2D` pixels in the menu face (`0x39` on NTSC-U). Its renderer steps a column by 13 pixels where the NTSC-U one steps 15, from the same origin. The three control labels and their offsets are stored after the grid; the engine reads the labels, the offsets, the column pitch and the width cap from the disc.

A typed name holds each glyph as one byte. The engine keeps it that way through the record's name field, the dialog's name escape and the menu, so a name with `ñ` or an accent draws and survives a save.

<a id="what-the-retail-recording-settled"></a>

## Retail recording

A cold boot of the Spanish disc in PCSX-Redux, driven by a pad script through New Game into Rim Elm, beside the engine on the same disc. The comparison is by eye, screen against screen; it is not a pixel score:

| Screen | Retail | The engine, set beside retail by eye |
|---|---|---|
| SCEE logo | One clean line | The same |
| Title | "Europe Inc." TM line, stacked rows in Spanish | The same |
| Opening narration | Dialog face, every block shown | The same: a line's ink spans the same columns |
| Title card | Three lines sharing a left edge at `x = 56`, 15 lines apart | The same, on the NTSC-U disc too |
| Pause menu, item list | Menu face, tight | The same |
| New-game bag | Three of the first item | The disc's count |
| First dialog | Dialog face, `¡` and accents | The same |
| Name entry | A 19-column grid with the language's letters | The same grid; a name typed with `ñ` draws in the menu and saves |
| AP gauge | A shorter bar | The same |

A narration page can spell a word with accented cells, so the page reader keeps the glyph cells `0x80..=0xBF` and `0xD0..=0xFF` (the German first crawl spells `ß` as `0xE1`). The title card is placed by the dialog pager: its lines are padded, left-aligned and a box row apart, on both builds - a recording of the NTSC-U disc shows the same three rows at the same left edge. Every pager row on a PAL disc draws its cells one row above the pen (`Font::pager_row_lift`), so a PAL box's text, and a card's, is on the same rows as on NTSC-U. Cold-boot recordings of the French, German and Italian discs show the same three card rows, and the engine's card there has the same ink rows and columns.

`ñ`, `¿` and `¡` draw in retail's name grid and first dialog, and the engine draws `¡` in the same dialog line.

Every PAL text preprocessor copies an escape `0xC1 n` with `n >= 8` (other than the leader's `0x63`) through unchanged (French `0x80036DD0..0x80036DF8`, Italian `0x80037374..0x800373A0`, the same branch in the German and Spanish programs), and the line renderer takes it as a pen position: the pen goes to the line's left edge plus `n` (French `0x80037138..0x8003714C`). The NTSC-U preprocessor and `FUN_80036888` have no such branch. A scan of every dialog line on the five discs finds it only on the Italian disc, in the casino's prize list (`koin1`, PROT 543: an item name, a colon, then `0xC1 0x86`..`0xC1 0xA1` before the price), where it lines the prices up; the other discs' `0xC1` arguments are the party slots `0..2` and the leader.
A PAL session keeps the pair in the page (`RegionRules::text_pen_escape`) and the dialogue row moves its pen (`legaia_engine_ui::dialog_reading_box`).

The French, German and Italian openings were recorded the same way; every full narration line the engine draws has the retail line's ink span on all three. The Italian narration's spacer lines read `üº` in retail - the two bytes its script puts on those pages are glyphs - and the engine draws them too. Neither recording shows a line the x-tab escape would move.

## The retail battle

A Spanish battle was recorded in PCSX-Redux from the free-roam state of the Spanish recording: a Green Slime (`Cieno verde`) forced by writing the formation word and the game mode, at the Spanish cells of NA `0x8007BD0C` and `0x8007B83C`, then played to the victory report and, in a second run, run away from. The engine played the same formation from `--scene town01 --battle cell:7`.

| Screen | Retail | The engine, set beside retail by eye |
|---|---|---|
| Breadcrumb tabs, ring labels, plaques | Menu face; `Comenzar` inside the NA 36-pixel tab, the name plaque at `x = 60` | The same: the disc's own font wins on a PAL disc |
| Hit cluster | `ACIERTOS` and `TOTAL` | The same words: the PAL overlays' rects and seats |
| AP plate | The shorter trough, cap `25` pixels right | The same |
| Run line | `Vahn se ha escapado con éxito.` | The disc's line |

The hit cluster's words are the battle overlay's immediates: the count word is 72 texels wide and starts `0x27` further left, the count's cells move with it, `TOTAL` sits at `u = 0x48`, and the damage word is 40 texels drawn over the NA `DAMAGE` quad's 56 pixels (`legaia_engine_battle_vm::battle_value_readout::ComboLabelSet`). The Spanish battle overlay re-lays the result lines' solo arm (`0x801D9464..0x801D95E0`): its victory and failed-run lines open with a one-byte `¡` string ahead of the name, its escaped line does not, and the run lines are read where the roster arm's sites point.

<a id="what-remains"></a>

## Menu text

A string from the disc is held as one character per font byte, so an accent cell is never read as UTF-8 and never dropped. The launcher and other screens in a system font convert it with `legaia_font::latin::plain_text`. These places depend on the build's own text:

- **Shop names** may be longer than a USA one and carry accents; the shop finder accepts both ([`shop_stock`](../../crates/scene-formats/src/shop_stock.rs)). `every_shop_has_the_usa_stock` checks that each disc has the USA disc's shops with the same goods.
- **Place names** keep their accents on the save screen, in the saved block and on the map labels. `every_place_name_reads` checks every scene that has a name on the USA disc.
- **Memory-card notices** of two rows (a `|` in the string) get a box `14 * rows - 1` tall, and a box is `13 * (width / 12)` wide where the USA one counts letters (French `0x801DF24C..0x801DF298`).
- **The block badge** (`No. 1`) sits half the line's width and `0x1A` left of the panel's centre, on the write panel and the confirm prompt (German `0x801E3D20..0x801E3D74`). The USA overlay has it at a fixed place, which the German and Italian write messages would run into.
- **Columns** a translated word would run into sit at the build's own offsets: the Options values, the status pager's right triangle, the shop's detail rows, the minigames' HUDs and menus. The engine reads each off the `li` or `addiu` that sets it in the disc's code (`string_refs::addiu_constant` in `overlay-images`) and keeps the NTSC-U value where the instruction is not found.
- **The Italian status page** stands its six stats in one column and its seven equipment rows in another beside them, from `0x62` right of the window's pen (Italian `0x801D47E4..0x801D4DEC`), where the other builds have a two-column grid for each. `MenuPoolLabels::status_stacked` tells the two apart by that offset.

## Memory-card saves

A European save differs from a USA one in two places: the file name (`BESCES-0194x`) and the play clock, which counts fifty a second. The title text, the icon and every other field are the same ([file names by release](../subsystems/save-screen.md#file-names-by-release)). The engine writes a save as the disc in use would. It lists the saves of every release on every disc, where a console lists only its own and one other.

`crates/engine-shell/tests/pal_saves_disc.rs` saves through the pause menu, continues from the title in a new session and compares the scene, the party's records and names, gold, items and story flags. It does so on the disc itself, from a USA card on the PAL disc, and from the PAL disc's card on USA, and saves over the file at the end of each. Set `LEGAIA_PAL_DISC_BIN` to one of the four images.

`crates/engine-shell/tests/pal_retail_card_disc.rs` compares the port with cards the four games wrote. Each was made in PCSX-Redux on pad input alone: the disc's own Continue loaded a USA save refiled under the disc's file name, and the save point the party stood at wrote a new save. The port repeats the steps and writes the same directory frame and the same block, byte for byte, with two exceptions:

- The play clock's two words, because the two runs lasted a different number of frames.
- The bytes after the terminator of the place's name. The game copies `0x24` bytes from the scene file, including whatever follows the name; the port writes zeros there. Nothing reads them.

A card written by the port, and a game's card edited in the [save editor](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/save-editor.html), both load on the European disc and are saved again by it. The cards are not in the repository: the test looks for `cards/european/SCES-0194x.mcr` in the save library and skips without them.

## Open work

- **Comparison with retail PAL** covers the Spanish and German discs from boot to the first pause menu, the French and Italian openings, and one Spanish battle. No shop or later scene was recorded on any disc.
- **The AP gauge's fill** on a PAL disc scales to the shorter trough by the NTSC-U insets, on the status screen and the battle plate alike; the PAL fill routine is not traced.
- **The x-tab's typing pace.** The pen escape (above) types as two units of the typewriter; the PAL glyph count's rule for it is not traced. Its drawn place is not compared with a retail recording.
- **Battle chrome.** Only the Spanish battle was set beside a retail one. The Italian round prompt's second chip reads `Esegui` because the disc does: the Italian executable's chip pool holds `Auto`, `Comando`, `Tutti`, `PM`, `Attacca`, `Oggetto`, `Esegui`, `Inizia` in the slots where the NTSC-U one holds `Auto`, `Command`, `All`, `MP`, `Attack`, `Item`, `Run`, `Begin`, and its options screen renders the Field Move `Run` as `Esegui` too; the escape the confirm names is the battle overlay's `Fuggi`, as the Spanish one's is `Escapar`.
- **RAM addresses.** A reader that recognises a routine by the address of a RAM cell, or by an instruction sequence the PAL build changed, does not match on a PAL disc. Mapping the cells needs pairs measured from aligned instructions on both builds, which the map does not carry yet.
- **The patcher** writes USA addresses and refuses a PAL disc by name (`--allow-region-mismatch` overrides, and produces a corrupt image). The launcher does not offer disc patches on a PAL disc, and the play page's pack and patch tools are untested on one. The ROM patcher and the translation workbench pages name the release of a PAL disc and say that only the USA one can be changed.
- **Europe-English.** No image was available to measure. It needs one `build-map` run and a row in `BuildMap::for_version`.

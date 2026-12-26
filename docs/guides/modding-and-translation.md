# Modding and translation

How to randomize the game, edit a monster, replace a texture or translate the
text on a copy of your USA disc, and share the result as a small patch file.
You can use the [ROM patcher
page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/rom-patcher.html)
in your browser, or `legaia-patcher` in a terminal.

## Overview

| You want to | Command | Section |
|---|---|---|
| Randomize the game | `legaia-patcher randomize` | [Randomizing](#randomizing) |
| Use a patch someone shared | `legaia-patcher verify` | [Sharing and applying patches](#sharing-and-applying-patches) |
| Change one monster | `legaia-patcher monster-block` | [Editing a monster](#editing-a-monster) |
| Replace a texture | `legaia-patcher tim-list / tim-export / tim-replace` | [Replacing a texture](#replacing-a-texture) |
| Translate the game | `legaia-patcher translate ...` | [Translating](#translating) |
| Add new content to the port | `asset expansion` | [Expansion packs](#expansion-packs) |
| Read a memory-card save | `save-tool` | [Inspecting saves](#inspecting-saves) |
| Look up an item or an art | `gamedata-tool` | [Looking up game data](#looking-up-game-data) |
| Read GameShark codes | `cheat-tool` | [Cheat codes](#cheat-codes) |

To play a mod instead of making one, see [installing
mods](installing-mods.md). Commands on this page are written as `./tool`, run
in the release's `command-line-tools` folder; in a source build they are in
`target/release/`.

### The browser patcher

The [ROM patcher
page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/rom-patcher.html)
has the randomizer, the language packs and texture replacement. It runs the
same code as `legaia-patcher`, and your disc stays on your computer.

![The browser ROM patcher with a disc loaded, its option groups in two columns: Items and rewards (monster drops, treasure chests, town shops, casino prizes, steal items, each Off, Shuffle or Randomize), Exploration (doors and exits, connectivity, house doors) and New game start (starting items and level) on the left; Gameplay switches such as random encounters, experience on the run, enemy ally, enemy HP bars and Shiny Seru on the right](../../site/img/guides/rom-patcher.jpg)

The ROM patcher with a disc loaded. Each part of the game can be *Off*,
*Shuffle* or *Randomize*, and the **?** beside an option explains it.

### Patched discs and the port

Patched discs are meant for emulators and the original PlayStation. The port
also plays a patched USA disc, and changes to the disc's data take effect
there: encounters, drops, steals, chests, doors, shops, starting items and
text. Options that change the game's code, such as the Delilas Challenge,
custom items and enemy HP bars, have no effect in the port.

The port has its own settings for many of the same changes, for example EXP
rate, gold rate and enemy strength under *Battle tuning*, and its own
[mods](installing-mods.md).

### What you can share

The patcher never writes to your original image (`--input`). It writes a patch
file and, if you ask, a separate patched copy. The patch file (PPF) lists only
the bytes that change, so you can share it and the manifest. Do not share the
patched `.bin`, because it contains the game.

<a id="1-randomize-onto-a-scratch-copy"></a>

## Randomizing

The easiest way is *Randomize* in Legaia Explorer (also *Make a randomized
game...* on the launcher's [Mods page](installing-mods.md#the-mods-page)): pick
a preset, press *Make the game*, then *Play it*. It has the presets of the
browser patcher and writes the same kind of `.ppf`. Its group *On an emulator
or a PlayStation only* holds the code changes the port does not run.

On the command line:

```bash
./legaia-patcher randomize --input "/path/to/Legend of Legaia (USA).bin" --seed 12345 --drops shuffle \
    --patch legaia-12345.ppf --output legaia-12345.bin --manifest legaia-12345.toml
```

Nothing is randomized unless you ask for it. `--drops shuffle`, for example,
shuffles what monsters drop. Other options cover encounters, chests, steals,
arts combos, doors, shops, monster stats, spell costs and equipment. Some add
code to the game, such as `--equipment-drops`, `--flee-exp`, `--enemy-ally`
and `--shiny-seru`.

- The same seed and options on the same disc always give the same patch. The
  run prints the seed, the disc it found (`disc: <label>`) and a summary
  without spoilers.
- `--output` also writes a `.cue` beside the `.bin` for emulators.
- `--dry-run` shows what would happen without writing anything.
- `--exp-scale` and `--gold-scale` (`0.1` to `5`) multiply every monster's EXP
  and gold, and `--enemy-stat-scale` its stats. These do not use the seed. In
  the port, use *EXP rate*, *Gold rate* and *Enemy strength*.
- The subcommands `drops`, `chests`, `steals`, `arts`, `doors`, `shops`,
  `monster-stats`, `spell-costs` and others list the data on your disc without
  changing it.

<a id="3-share-and-verify-a-patch"></a>

## Sharing and applying patches

Share the `.ppf` file, and the manifest if you want others to see the options.
To apply a patch to your own disc image:

```bash
./legaia-patcher verify --input "/path/to/Legend of Legaia (USA).bin" --patch legaia-12345.ppf --output legaia-12345.bin
```

`verify` applies the patch to a copy, checks that every change was applied,
and reads the result again. You can also drop the `.ppf` on the port's
launcher or play page ([disc patches](installing-mods.md#disc-patches)).

<a id="2-the-region-guard"></a>

### Other releases of the disc

Patches are made for the USA release (`SCUS-94254`). On any other disc,
including the PAL `SCES` releases, `randomize` and `verify` stop with a region
error, because the patch would be written and the result would not work. Use
`--allow-region-mismatch` only if you know that the patch was made for that
disc.

For a randomized game in French, German, Italian or Spanish, use a USA disc
with a [translation](#translating). Those discs themselves play in the port
unpatched, as an experiment ([PAL
builds](../reference/pal-builds.md#supported-features)), and [PAL
localizations](../tooling/pal-localizations.md) documents their text.

<a id="4-hand-edit-one-monster-stats--element--name"></a>

## Editing a monster

`monster-block` writes one monster's data to a file, which you change in a hex
editor and write back:

1. Find the monster's id with `monster-stats`. Ids start at 1.
2. Write its data to a file:

   ```bash
   ./legaia-patcher monster-block --input "/path/to/disc.bin" --id 10 --dump m10.bin
   ```
3. Change the values at the start of `m10.bin`, using the table below.
4. Write it to a copy of the disc, and make a patch:

   ```bash
   ./legaia-patcher monster-block --input "/path/to/disc.bin" --id 10 --write m10.bin --output edited.bin --patch m10.ppf
   ```

Values of more than one byte are little-endian. The first value is the
position of the monster's name in the same file, which ends with a zero byte.

| Offset | Field | Type |
|---|---|---|
| `+0x00` | name offset | u32 |
| `+0x04` | effect + resource pointers | 2 × u32 |
| `+0x0C` | HP | u16 |
| `+0x0E` | AGL | u16 |
| `+0x10` | MP | u16 |
| `+0x12` | ATK | u16 |
| `+0x14` | UDF (upper defence) | u16 |
| `+0x16` | LDF (lower defence) | u16 |
| `+0x18` | INT | u16 |
| `+0x1A` | SPD | u16 |
| `+0x1D` | element | u8 |
| `+0x3E` | Seru id | u8 |
| `+0x3F` | catch % | u8 |
| `+0x44` | gold | u16 |
| `+0x46` | EXP | u16 |
| `+0x48` | drop item | u8 |
| `+0x49` | drop % | u8 |

The monsters are in the `battle_data` archive (PROT entry 867), each
compressed with LZS in a slot of `0x14000` bytes. The tool compresses your
version, puts it in the slot and updates the disc's error-correction data.
With `--output`, it also reads the result again to check it. `asset
monster-archive --dump-block` and `--write-block` do the same on extracted
files ([extracting assets](extracting-assets.md#monsters)).

<a id="4b-replace-a-texture"></a>

## Replacing a texture

1. List the textures with their positions, sizes and labels:

   ```bash
   ./legaia-patcher tim-list --input "/path/to/disc.bin"
   ```
2. Export one as a PNG:

   ```bash
   ./legaia-patcher tim-export --input "/path/to/disc.bin" --entry 890 --offset 0x14228 -o title.png
   ```
3. Edit the PNG without changing its size, then put it back:

   ```bash
   ./legaia-patcher tim-replace --input "/path/to/disc.bin" --entry 890 --offset 0x14228 --png title.png --output edited.bin --patch title.ppf
   ```

The image may use only the colours of the original palette. Otherwise the tool
names the pixels that do not match, or with `--quantize` uses the nearest
colour. Transparent pixels in the PNG become transparent in the game. A
compressed texture (`lzs` in the list) can be replaced only if your version
compresses to the size of the original. The [ROM patcher
page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/rom-patcher.html)
does the same with thumbnails and a preview.

<a id="5-translate-the-game"></a>

## Translating

The `translate` commands export the game's text to a YAML file, called a
language pack, and import your translated pack onto a copy of the disc.
[Translating the game](translating.md) is the step-by-step guide, for the
browser and the command line.

You can combine a language pack with any randomizer options in one run of the
[ROM
patcher](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/rom-patcher.html).
If you own an official European disc or a fan-translated one, `translate
lift-official` can copy its text to the USA disc ([translations from another
disc](../tooling/translation/pack-format.md#packs-from-other-builds)).

<a id="9-make-an-expansion-pack"></a>

## Expansion packs

An expansion pack adds new content to the port: monsters and bosses, quests,
dialogue, trading cards, game modes and maps. It does not change the disc. The
[expansion workbench](../tooling/expansion-workbench.md) makes one in the
browser:

1. Choose your `.bin`. The workbench reads the monsters, items, scenes and
   music that you can choose from. It uploads nothing and writes no names from
   the disc into the pack.
2. Open the **sample pack**, your own `.lxpack` or pack folder, or start a new
   one.
3. Edit each section. The checks panel shows errors after every edit; click
   one to go to its field.
4. Design maps under **Build**. It opens in **Place objects**, with objects
   from your disc. **Map settings** opens the tile painter, where you paint
   tiles and place spawns, exits, trigger and encounter zones and props.
   **Heights** shows where the floor slopes.
5. Use **Save .lxpack** to share the pack, or save the TOML files one at a
   time on the Files tab. **Play pack** opens the play page with it.

On the command line, `asset expansion validate` and `asset expansion bundle`
check and bundle a pack, and `legaia-engine play-window --expansion <dir>`
plays it. See [making an expansion pack](making-expansion-packs.md) and the
[pack format](../formats/expansion-pack.md).

<a id="6-inspect-saves"></a>

## Inspecting saves

`save-tool` reads PlayStation memory-card files such as `.mcr`. To change a
save, use the [save
editor](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/save-editor.html).

```bash
./save-tool dir card.mcr                                        # every directory entry
./save-tool saves card.mcr                                      # saves and their product codes
./save-tool character card.mcr --block 1 --offset 0x5C8
./save-tool party card.mcr --block 1 --offset 0x5C8 --count 3
```

In a save of the game, the character records start at offset `0x5C8` of the
block and are `0x414` bytes long, so the second character is at `0x9DC`. The
name is at `+0x2A7` in each record. `--offset` and `--block` take decimal or
`0x` hexadecimal numbers. `sc-diff` compares the save blocks of two cards, to
find what a change in the game wrote.

<a id="7-look-things-up-without-a-disc"></a>

## Looking up game data

`gamedata-tool` contains tables of arts, magic, items, weapons, armor,
accessories, enemies, shops, the casino and fishing. It needs no disc:

```bash
./gamedata-tool find "Healing Leaf"
./gamedata-tool list arts --character Vahn
./gamedata-tool arts-by-command Vahn "Arms,Ra-Seru,Arms"
./gamedata-tool shop "Rim Elm"
./gamedata-tool dump-json enemies
```

<a id="8-cheat-databases"></a>

## Cheat codes

`cheat-tool` reads GameShark and Pro Action Replay codes and sorts them by the
part of memory they change. It includes the community's code lists for the USA
release:

```bash
./cheat-tool list                   # every code in the built-in lists
./cheat-tool classify               # totals per category
./cheat-tool extract-offsets        # codes that change a character record
./cheat-tool parse my-cheats.cht    # your own file
```

If your file contains no codes it can read, the tool prints a warning on
stderr and an empty list (`[]`).

## Related docs

- [installing-mods.md](installing-mods.md) - playing a pack or a patch on the desktop and in the browser.
- [contributing-mods.md](contributing-mods.md) - what to share for each kind of mod.
- [randomizer.md](../tooling/randomizer.md) - every randomizer feature + how the code hooks work.
- [translating.md](translating.md) - the translator's guide.
- [translation/](../tooling/translation/index.md) - pack schema, markup, budgets, what may be committed.
- [pal-localizations.md](../tooling/pal-localizations.md) - the official PAL text and how it lifts.
- [making-expansion-packs.md](making-expansion-packs.md) - a first pack, step by step.
- [expansion-workbench.md](../tooling/expansion-workbench.md) - the in-browser expansion-pack editor.
- [save-record.md](../formats/save-record.md) - the character-record byte layout.
- [getting-started.md](getting-started.md) - back to the tool index.

# Extracting assets

How to export the game's textures, models, music, voices, movies and data
tables from your own disc to formats that current programs open: PNG, OBJ,
glTF and WAV. You can use Legaia Explorer, or the command-line tools described
from the second section on.

<a id="without-a-terminal-legaia-explorer"></a>

## Legaia Explorer

Legaia Explorer is a desktop program that covers the common cases without a
terminal. It is `Legaia Explorer` in the release archive (`Legaia
Explorer.exe` on Windows, `Legaia Explorer.app` on macOS) and
`legaia-explorer` in a source build.

1. Open your disc image. The USA, French, German, Italian and Spanish discs
   all work.
2. Search for a place, character or monster, and select an entry to preview
   its textures, models, sounds, text or scripts.
3. Press the export button, or `Ctrl+E`. Explorer writes PNG, OBJ, textured
   `.glb`, WAV or text.
4. To extract everything, use the *Extract* tab. Keep *Every texture as PNG*
   selected to write all the textures to `tim_scan/`. The result is the same
   as `legaia-extract --all-textures`.

![The Browse view filtered by the search rim elm: the archive tree lists the Rim Elm scene blocks with their entries, categories and sizes, and the selected entry's Overview is on the right, with links to the people and music that also match](../../site/img/desktop/explorer-browse.jpg)

*Browse*: search by place name, then preview and export.

![The Extract tab after a finished run: output folder, the folded Options row, a full progress bar, the step-by-step log and an Open output folder button](../../site/img/desktop/explorer-extract.jpg)

*Extract*: write the whole disc to a folder.

[Legaia
Explorer](https://andrewaltimit.github.io/legend-of-legaia-re/guides/legaia-explorer.html)
describes every view, and the keyboard and controller controls. Explorer
writes only to folders you choose and uploads nothing.

## On the command line

First extract the disc ([getting
started](getting-started.md#extract-the-assets)):

```bash
./legaia-extract "/path/to/Legend of Legaia (USA).bin" --out extracted
```

The commands on this page are written as `./tool`, run in the release's
`command-line-tools` folder. In a source build the tools are in
`target/release/`. Paths such as `extracted/...` start from the current
directory, so run every command from the same place.

| Asset | Tool | Section |
|---|---|---|
| Anything, without a terminal | `Legaia Explorer` | [Legaia Explorer](#legaia-explorer) |
| Textures as PNG | `asset tim-scan` + `tim convert-dir` | [Textures](#textures) |
| Field / battle meshes as OBJ | `asset tmd-scan` + `tmd dump-obj` | [3D models](#3d-models) |
| A monster with its animations, in Blender | `asset monster-archive --glb` | [Monsters](#monsters) |
| A whole town in Unity / VRChat / Blender | `legaia-engine export-glb` | [Whole scenes](#whole-scenes) |
| Voice lines and ambience as WAV | `xa demux-disc-all` | [Streamed audio](#voices-and-ambience) |
| Instrument samples and sound effects | `vab extract --wav` | [Sound banks](#instruments-and-sound-effects) |
| The music sequences | `seq find` / `seq info` | [Background music](#background-music) |
| Movie frames | `mdec decode-str` | [Movies](#movies) |
| Item / spell / steal / new-game tables as text | `asset item-tables` and siblings | [Game-data tables](#data-tables) |
| What every shop sells, with prices | `asset shop-stock` | [Shop inventories](#shop-inventories) |
| The dialog font | `font-extract` | [Dialog font](#dialog-font) |
| One entry or one step at a time | `lzs-decode`, `asset decode/stream/extract` | [Single steps](#running-single-steps) |

<a id="textures--png"></a>

## Textures

The game's textures are TIM images, the PlayStation's texture format, and most
are inside compressed containers. Find them all, then convert them to PNG:

```bash
./asset tim-scan extracted/PROT --out extracted/tim_scan
./tim convert-dir extracted/tim_scan
```

`legaia-extract --all-textures` does both in one step. To convert a single
texture:

```bash
./tim convert extracted/tim_scan/<entry>/<tim-file> -o out.png
./tim convert <file>.tim --all-cluts      # one PNG per palette
```

Many textures have several palettes (CLUTs). If an image looks like static, it
was probably decoded with the wrong one, so try `--all-cluts`.

### Texture file names

`tim_scan/` has one folder for each PROT entry. The files are named
`<source>_off<OFFSET>_<W>x<H>_<BPP>bpp.tim`. `<source>` is `raw` for a texture
in the entry itself, or `lzs<i>` for one inside LZS section `i`. `<OFFSET>` is
its position there, as six upper-case hexadecimal digits.

For example, the catalog label `PROT 46 · LZS sec 0 +0x13368 · 128×128 4bpp ·
foliage` means PROT entry 46 (`0046_vell`), LZS section 0, offset `0x13368`.
The file is `extracted/tim_scan/0046_vell/lzs0_off013368_128x128_4bpp.tim`.

The extraction also writes two lists of every texture with its entry and
offset: `prot_tim_catalog.tsv` and `prot_tim_deep_catalog.tsv`.

<a id="3d-models--obj"></a>

## 3D models

The game's models use its own variant of Sony's TMD format, which ordinary TMD
tools do not read correctly. Find them, then export one to OBJ:

```bash
./asset tmd-scan extracted/PROT --out extracted/tmd_scan
./tmd dump-obj extracted/tmd_scan/<entry>/raw_off<HEX>.tmd --out mesh.obj
```

`dump-obj` writes one file with the name you give, so include the `.obj`
extension. Each object in the TMD becomes a group named `o object_NNN_...`,
with its vertices and faces.

`tmd info` prints `psx-walk: n/a` for every valid model of the game. This is
not an error; it means that the standard format does not apply. `tmd probe`
shows the details.

<a id="monsters--gltf-opens-in-blender"></a>

## Monsters

PROT entry `0867_battle_data` contains every enemy's model, textures, stats
and battle animations. The first command lists the 186 monsters with their
stats, and the second exports one to `.glb`, which opens in Blender with its
materials and animations:

```bash
./asset monster-archive extracted/PROT/0867_battle_data.BIN
./asset monster-archive extracted/PROT/0867_battle_data.BIN --id 1 --glb monster1.glb
```

`--obj` and `--texture-png` export the model and the texture separately, and
`--anim` lists the animations.

To edit a monster, `--dump-block` writes its whole record (stats, name, model
and animations) to a file, and `--write-block` puts your edited copy back into
the archive. To change a disc image directly and get a PPF you can share, use
`legaia-patcher monster-block` ([modding and
translation](modding-and-translation.md)).

Enemy stats are only in entry `0867`, and not in the player files `0865` and
`0866`. Read them with `asset monster-archive`, which finds the start of each
monster's LZS data. `lzs-decode` on the whole file expands only the first one.
If your `0865` or `0866` file ends in enemy names such as `Evil Fly`, an old
tool wrote it with data from `0867` at the end ([entry sizes](#entry-sizes)).

<a id="whole-scenes--gltf-unity--vrchat--blender"></a>

## Whole scenes

`export-glb` writes glTF files for Blender, Unity or VRChat:

```bash
./legaia-engine export-glb --scene town01 --out glb-export      # one town or field
./legaia-engine export-glb --all-scenes --out glb-export
./legaia-engine export-glb --items --out glb-export             # every equipment item
./legaia-engine export-glb --party --out glb-export             # Vahn, Noa and Gala in their field forms
```

- A scene export contains the world (ground, terrain and buildings, with their
  textures, where the game places them), an animated `.glb` for each NPC, the
  animated props such as Rim Elm's windmills and doors, and a `manifest.json`
  with every position.
- `--items` writes the weapons, Ra-Seru, armour, headgear and footwear of all
  four characters. Each has two files, as on the [characters
  page](https://andrewaltimit.github.io/legend-of-legaia-re/characters.html):
  the item alone with a repaired grip, and the original cut with the arm or
  leg it is attached to.
- `--party` writes the field models, textures and walking animations to
  `party/`, with a manifest like a scene's. It does not need `--scene`.

The [VRChat world
guide](https://andrewaltimit.github.io/legend-of-legaia-re/guides/vrchat-world.html)
explains how to make a private VRChat world from a scene. The output contains
data from your disc, so do not publish it.

<a id="streamed-audio-voice--ambience--wav"></a>

## Voices and ambience

Battle shouts, cutscene voices and ambient sounds are streamed from the disc
as CD-XA audio. The extraction already writes them to `extracted/XA_WAV/`. To
run only that step, which reads the disc image:

```bash
./xa demux-disc-all "/path/to/Legend of Legaia (USA).bin" --out extracted/XA_WAV
```

This takes about three seconds and turns the disc's 34 `.XA` files into 316
WAV files, one per channel, with the sample rate and the stereo or mono mode
stored on the disc. Use it instead of `xa convert`, which works on Form-1
dumps and has to guess the rate.

<a id="sound-banks-instruments--sfx--wav"></a>

## Instruments and sound effects

VAB sound banks contain the instrument samples for the music, and the sound
effects:

```bash
./vab list extracted/PROT/<entry>.BIN
./vab extract extracted/PROT/<entry>.BIN --out vab_out --wav
```

`list` says whether an entry contains a bank and how many samples are in it. Nearly every
entry of the `music_01` block (`0990_music_01.BIN` and the ones after it) contains the
bank for its song.

<a id="background-music-seq---the-wrapped-bgm-story"></a>

## Background music

The music is stored as SEQ sequences, which play the instruments of a sound
bank. To inspect one:

```bash
./seq info extracted/PROT/0990_music_01.BIN
./seq events <file> --offset 0x<N>
./seq json <file> --offset 0x<N>
```

Each music entry contains a sound bank and then the sequence (`[chunk
header][VAB][chunk header][SEQ]`), so the sequence does not start at offset 0.
Without `--offset`, the commands find the first valid one themselves. To list
every candidate and choose one:

```bash
./seq find extracted/PROT/0990_music_01.BIN
./seq info extracted/PROT/0990_music_01.BIN --offset 0x<from-find>
```

`find` looks for the `pQES` marker and says for each one whether the whole
sequence can be read. To save a song as WAV, use *Music & movies* in [Legaia
Explorer](https://andrewaltimit.github.io/legend-of-legaia-re/guides/legaia-explorer.html#explorer-media).

<a id="movies--png-frames"></a>

## Movies

The extraction copies the movies to `extracted/MOV/`. To write their frames as
images:

```bash
./mdec scan-str extracted/MOV/MV1.STR
./mdec decode-str extracted/MOV/MV1.STR -o frames/
```

`scan-str` lists the frames and their sizes. `decode-str` writes
`frame_0001.png` and so on, or raw images with `--format ppm`, and
`--max-frames N` stops early. To watch a movie with its sound, use
`legaia-engine play-str` ([playing the
movies](playing-from-a-terminal.md#playing-the-movies)).

<a id="game-data-tables-from-the-executable"></a>

## Data tables

The game's executable, `extracted/SCUS_942.54`, contains tables of items,
spells, what you can steal from each monster, and the starting party. `asset`
prints them as text:

```bash
./asset item-tables extracted/SCUS_942.54      # item names, effects and stat bonuses
./asset spell-names extracted/SCUS_942.54      # spells and arts, MP cost, target
./asset steal-table extracted/SCUS_942.54      # what you can steal from each monster
./asset new-game extracted/SCUS_942.54         # starting party and items
```

Other tables are `accessory-passive`, `sfx-table`, `level-up` and
`worldmap-menu`.

<a id="shop-inventories---a-table-joined-from-two-files"></a>

## Shop inventories

`shop-stock` lists what every shop sells, with prices. `--scene` shows one
scene, `--entry N` one PROT entry, and `--json` writes JSON:

```bash
./asset shop-stock --prot extracted/PROT.DAT --scus extracted/SCUS_942.54 --cdname extracted/CDNAME.TXT
./asset shop-stock --prot extracted/PROT.DAT --scus extracted/SCUS_942.54 --cdname extracted/CDNAME.TXT --scene bylon
```

```
== bylon (entry 0053, MAN +0x406a) - "Morlang"  decodes 10 ids, sells 7
    0. 0x22  Survival Knife            180
    ...
    6. 0x60  Electric Shoes            560
    7. 0x01  Ra-Seru Meta $1             0   <- unsellable tail (record padding, not stock)
```

The site's [shop
tables](https://andrewaltimit.github.io/legend-of-legaia-re/shops.html) show
the same stock in a readable form.

### Where the data comes from

The stock is in the script of each scene (operation `0x49`, sub-operation `0`,
in the scene's MAN file), beside its chests and doors. The names and prices
are in the item table in `SCUS_942.54` (`DAT_80074368`, `0xC` bytes per item,
file offset `0x64B68`; the price is the `u16` at `+2`). The tool joins the
two.

### Reading the output

- "Decodes 10 ids, sells 7" means that the record lists ten items and the shop
  shows seven. The rest have a price of `0` and are usually the "Ra-Seru Meta
  $N" placeholders `0x01/0x02/0x03`. The shop screen stops before them, and
  the list marks them.
- The tool searches the script for shops instead of reading it from start to
  end. Many shops come after a choice in the dialogue. The choice has a jump
  table, which makes a
  linear reader lose its place and miss the shop without an error. The
  vendor at Biron Monastery is an example.
- The entry number is an extraction index, and the scene name comes from
  `CDNAME.TXT`, where `#define <name> N` refers to extraction entry `N - 2`.
  Near the edge of a block, the scene name can therefore differ from the
  extracted file's name.

<a id="the-dialog-font"></a>

## Dialog font

The extraction writes the dialog font to `extracted/font/` as an atlas PNG, a
tile-page sheet, a CSV file of widths and metadata. The engine and
`asset-viewer` use these files. To make them again:

```bash
./font-extract --disc "/path/to/Legend of Legaia (USA).bin" --out extracted/font
```

`--disc` also takes an extracted `PROT.DAT`. Instead of `--disc`, `--save`
reads the characters from the video memory of a mednafen save state. In both
cases the widths come from the executable, so `--scus`
(`extracted/SCUS_942.54` by default) must exist.

<a id="the-manual-chain-when-you-want-one-stage-at-a-time"></a>
<a id="which-command-for-which-entry"></a>

## Running single steps

You can run each step of `legaia-extract` separately. These three build the
`extracted/` folder:

```bash
./disc-extract extract "/path/to/disc.bin" extracted/
./prot-extract extract extracted/PROT.DAT extracted/PROT --cdname extracted/CDNAME.TXT
./asset categorize extracted/PROT
```

`asset categorize` prints the format of each entry. Use it to choose the
command for an entry:

- LZS container: `lzs-decode container` writes every section to a folder, and
  `lzs-decode probe` checks whether the file is a container. `asset decode`
  writes a single section. Take its `--type-size` and `--offset` from an
  `asset describe` row of the same file, and use `--mode lzs` for a compressed
  section or `--mode raw` for the small uncompressed ones.
- Streaming or pack bundle: `asset stream` lists its chunks, and `asset
  extract` unpacks the textures and models. If these print `magic MISMATCH` on
  every chunk, the file is not a streaming bundle.
- Textures in any container: use `asset tim-scan`, which decompresses LZS
  sections itself ([textures](#textures)).

```bash
./lzs-decode probe extracted/PROT/<entry>.BIN
./lzs-decode container extracted/PROT/<entry>.BIN out_dir/
./asset decode extracted/PROT/<entry>.BIN --type-size 0x.. --offset 0x.. --mode lzs
./asset stream extracted/PROT/<entry>.BIN
./asset extract extracted/PROT/<entry>.BIN --out out_dir/
```

The LZS decoder produces output for almost any input, so a run without errors
does not mean that the file was LZS. Check that the *decoded* data starts with
the marker you expect ([LZS](../formats/lzs.md)). `lzs-decode probe` reports
`no plausible sections` when a file is not a container.

<a id="which-entry-do-i-pass"></a>

### Entry numbers and names

Files in `extracted/PROT/` are named `NNNN_<name>.BIN`, where `NNNN` is the
PROT index with leading zeros. `PROT 46` is `0046_vell.BIN`, not `0446`. If a
label and a file name have different names, use the number, because the names
in `CDNAME.TXT` are shifted by 2 from its `#define` numbers
([CDNAME](../formats/cdname.md#numbering-space)).

<a id="the-over-read-trap-and-which-file-owns-a-byte-offset"></a>

### Entry sizes

An entry ends where the next one starts. Some entries declare a much larger
size in the archive's index, and reading that size returns data from the
following entries. For example, the battle files `0865` and `0866` declare
about 16 MB each, but contain `0x6F000` and `0x17800` bytes. The rest belongs
to other entries, including the monster archive `0867`.

`prot-extract extract` writes only the data that belongs to each entry. A file
from an older tool, or a note of the form "entry N, offset K" that was made
with one, can name the wrong entry. `prot-extract list` prints the real `size`
beside the declared `decl_span`, and marks the rows that differ with `OVR`. To
find the entry that an offset belongs to, use `locate`:

```bash
./prot-extract locate extracted/PROT.DAT 0x17855 --in-entry 866 --cdname extracted/CDNAME.TXT
```

This prints the real entry, here `0867`, and says when the offset is past the
end of the entry you named. Without `--in-entry`, the offset is from the start
of `PROT.DAT`. The old option `--clamp-footprint` of `prot-extract extract` is
still accepted but does nothing.

## Related docs

- [docs/tooling/extraction.md](../tooling/extraction.md) - the full per-stage reference.
- [docs/formats/overview.md](../formats/overview.md) - every format spec, with confidence levels.
- [playing-and-viewing.md](playing-and-viewing.md) - browse what you extracted, interactively.

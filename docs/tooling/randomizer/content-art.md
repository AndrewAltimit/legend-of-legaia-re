# Randomizer: content and art

Part of [the randomizer / disc patcher](../randomizer.md): unused content, texture replacement and custom monster models.

## Unused content

The disc holds finished content that does not appear in normal play. Two toggles add it to a run,
and the randomizer never places it without them. The disc-gated `unused_content_real` test covers
both.

### Unused enemies

`--unused-enemies` adds two cut enemies that no formation uses to each scene's encounter pool
([`unused::UNUSED_ENEMY_IDS`]):

| Enemy | Ids | Record |
|---|---|---|
| "Comm" | 78 | a complete record of its own: HP 2520, casts magic, exp 945 |
| Evil Bat | 176/177/178 | byte-identical copies of each other and of the Evil Bat in use at id 140 |

The battle loader streams a monster's `0x14000` archive slot on demand by id, with no preload list
per scene, so writing one of these ids into a formation is enough to make it appear. The toggle
only works with `--encounters random`, because `shuffle` cannot introduce a new monster.

Monster ids 183..=186 (`0xB7..=0xBA`) are also unused, but the toggle leaves them out
([`unused::UNSAFE_UNUSED_ENEMY_IDS`]) because they can crash the game. They are byte-identical
copies of Cort's first form, id 180 (`0xB4`), whose record has no physical swing candidate. On its
physical branch the monster action picker `FUN_801E9FD4` takes `rand()` modulo the swing count
(`div` at `0x801EA30C`), so an empty list reaches the divide-by-zero `break` at `0x801EA318`. Only
id `0xB4` is forced onto the magic branch (`0x801EA18C..0x801EA198`), so a copy would trap on
about half its turns.

### Unused items

`--unused-items` adds two items to the pool that the `random` drop, chest and steal modes draw
from:

- "Something Good" (`0x6B`), an item that sells for 50,000 G and that the game never hands out. It
  has a name, so the valid pool already accepts it; the toggle lists it explicitly.
- The accessory `0xFD`, whose name is empty, so the valid pool excludes it. The toggle also names
  it "Seru Bell", since a blank name would show as an empty line in chests and menus. Its
  documented effect is that only Seru-class enemies appear in random encounters. The shipped game
  never uses it, so treat it as experimental.

The name is written into a reserved region of `SCUS_942.54`, and only `0xFD`'s name pointer is
changed to it; the other ids that share the empty string (`0x12`/`0x1A`/`0x52`/`0xB9`) stay blank.
The string is at `item_name::SERU_BELL_STRING_VA` (`0x8007AB40`), in a 1024-byte zero gap at
`0x8007AB38`. A region that is zero in the file is not safe by itself:

- The data segment's trailing zero-fill is `.sbss`/`.bss`-class memory that the game overwrites
  with variables, so a string there would change every frame.
- Other zero regions are cleared at boot, which would leave the name empty.

This gap is read-only padding, because the rodata constants on both sides of it are the same in
the file and in several different runtime states. The write first checks that the target bytes are
zero, so an image with a different layout is skipped.

## Texture replacement

Any texture (TIM) on the disc can be replaced with an edited PNG. The commands are in the
`crates/patcher` `texture` module and use the `psx_tim::encode` encoder; the format rules are in
[`formats/tim.md`](../../formats/tim.md#encoding-png---tim-texture-replacement):

```bash
legaia-patcher tim-list    --input DISC.bin [--entry N] [--tier raw|lzs|battle|all]
legaia-patcher tim-export  --input DISC.bin --entry N --offset 0xHEX [--lzs-section S] \
    [--clut K | --in-game] [--format image|composite|strip|indexed] -o out.png
legaia-patcher tim-palette-map --input DISC.bin --entry N --offset 0xHEX [--lzs-section S]
legaia-patcher tim-replace --input DISC.bin --entry N --offset 0xHEX [--lzs-section S] \
    --png edited.png [--quantize] [--dry-run] [--output patched.bin] [--patch out.ppf]
```

The steps are export, edit, replace. `tim-list` prints the textures with the coordinates that the
other commands take, and labels from `tim_labels`, so `tim-list --input DISC.bin | grep title`
finds the main-title sheet. There are four families of texture:

| Family | What it holds | Address |
|---|---|---|
| raw | the flat-scan `tim_catalog`: standalone entries, `timpack` members and the system-UI gap before entry 0 | `(entry, offset)`; for the gap, omit `--entry` and pass the flat `PROT.DAT` offset |
| lzs | `tim_deep_catalog`: TIMs inside LZS-compressed sections | `(entry, section, offset in the decoded section)` |
| battle | the party's character art in battle | `--tier battle --battle-slot` ([below](#party-battle-art)) |
| monster | enemy and boss pages | the browser grid ([below](#monster-pages)) |

The replacement must have the original's pixel dimensions. Its colors must fit the texture's
palette; otherwise the command stops and lists the offending pixels, or with `--quantize` changes
the rarest extra colors to their nearest palette color. The encoder keeps the original's pixel
mode, CLUT layout and VRAM placement, so the write is same-size in place through
`DiscPatcher::patch_prot_entry` (or `patch_named_file` for textures in the gap), with the EDC/ECC
of each touched sector re-encoded ([patch chain](../randomizer-internals.md#the-patch-chain)).
Alpha maps to the PSX STP bit ([the rule](../../formats/tim.md#alpha---stp-mapping)).

After a replacement the command re-reads the patched texture and checks that it decodes
pixel-exactly to the input (skipped when `--quantize` changed pixels). The site's [ROM-patcher
page](../randomizer.md#in-the-browser) runs the same code in the browser: it scans the disc for
every texture with thumbnails, previews the original and the replacement as the game will show
them, and queues the swaps beside the randomizer options.

### Textures with several palettes

A 4bpp TIM with several palettes holds several colourings of one set of indices, and the game
picks a palette per sprite. A replacement rewrites only the palettes it changes.
`tim-export --format composite|strip|indexed` writes files that hold every palette (`--clut K` /
`--in-game` select the view), and `tim-replace` recognises each shape. `tim-palette-map` prints
which palette the game draws each region of the menu and battle UI sheet with, from the SCUS
widget table. Workflow and rules:
[`textures-and-fonts.md`](../translation/textures-and-fonts.md#multi-palette-textures).

### Compressed textures

A compressed texture is replaced by putting the encoded TIM into the decoded section and
recompressing the whole section with `psx_lzs::compress_optimal`. The write happens only when the
new stream fits the retail stream's bytes; otherwise the command fails with the byte counts and
writes nothing. The optimal re-packer beats the retail compressor on every section measured, so
there is usually room, but an image with little repetition can still exceed it.

### Party battle art

The party's character art in battle is in the player battle files (PROT 863..866) as headerless
4bpp blocks. It has no magic word and the loader supplies its geometry, so neither TIM catalog
finds it. The three commands reach it with `--tier battle` /
`--battle-slot <record | header0 | header1>`. Two rules differ: the recompressed record must fit
its slot allocation, because the descriptor chain fixes the position of every later record; and a
block has several 16-colour palettes, of which a replacement rewrites only the one it was exported
through. Details:
[`formats/battle-data-pack.md`](../../formats/battle-data-pack.md#the-upload-block-is-not-a-tim).

```bash
legaia-patcher tim-list    --input DISC.bin --entry 864 --tier battle
legaia-patcher tim-export  --input DISC.bin --entry 864 --battle-slot 14 -o armband.png
legaia-patcher tim-replace --input DISC.bin --entry 864 --battle-slot 14 --png armband.png --patch out.ppf
```

The browser grid lists this family as `battle-equip`, with the slot in its
`(entry, section, offset)` coordinate: a descriptor index in `section`, and `record[0]` block `n`
as `-1 - n`. Rows are labelled from the disc's item-name table, so typing `terra` in the search
box finds Noa's Ra-Seru armband.

### Monster pages

Every enemy and boss has one 4bpp page inside its own LZS-compressed slot of the monster archive
(PROT 867), as a bare `[15 x 16 BGR555][w*h/2 bytes]` pool. It has no magic word, and the page
rect comes from the loader's `StoreImage` call. (The few rows that the TIM catalogs report in that
entry are in unused tail slots past the last monster.) There are 186 pages, 149 of 128x256 and 37
of 256x256. The browser grid lists them as the family `monster`, addressed `(entry 867, section =
1-based monster id, offset = pool offset)` and labelled `"<name> #<id>"`, because retail reuses
names: three monsters are called Songi and six Cort.

The format has two rules of its own:

- **A page uses several palettes.** Each polygon picks a palette with its CBA column, so the grid
  decodes through a map of which polygon uses each texel, built from the embedded TMD. A texel
  belongs to the polygon whose UV outline contains it; the lowest palette id takes a shared texel,
  one texel of dilation covers nearest-texel sampling at the edges, and a texel that no polygon
  uses decodes as transparent.
- **The palettes are not rewritten.** A monster's CLUT region uploads to VRAM unchanged, and the
  `0x8000` bit of an entry is semi-transparency state that an RGBA image cannot express. (In the
  retail archive, 996 of 27,097 non-zero entries have bit 15, 151 of them exactly `0x8000`, opaque
  black.) A replacement therefore maps each texel to the colours its own region already holds,
  exactly, or with `--quantize` to the nearest one.

The recompressed page must fit the fixed `0x14000` archive slot; if it does not, the command
reports the byte count and writes nothing. Port `legaia_texture_replace::monster_texture`; page
decode `legaia_actor_formats::monster_archive::MonsterPage`.

As an example of the first rule, 44% of Songi #179's page uses indices 14 and 15, and decoding the
whole page through palette 0 paints that part pure red and pure green. It is retail's own filler
seen through a palette that nothing draws it with. (Songi #76's filler is neutral and does not
show this.) A cover built from UV bounding boxes also includes the filler beside diagonal faces:
it left about 6.8% of #179's page in those colours, against about 2.8% for the polygon outlines.

## Custom monster models

A monster's whole 3D model (mesh, texture page and baked vertex shading) can be replaced with an
edited one. This is available in the CLI only (`monster_model` codec in `crates/asset`,
`monster-model` subcommand in `crates/patcher`):

```bash
legaia-patcher monster-model --input DISC.bin --id 164 --export lu    # -> lu.obj / lu.mtl / lu.png
# ... edit in Blender / repaint the PNG ...
legaia-patcher monster-model --input DISC.bin --id 164 \
    --obj custom.obj --texture custom.png [--dry-run] [--allow-grow] \
    [--output patched.bin] [--patch out.ppf]
```

### The exported files

The export is a Wavefront OBJ plus the 4bpp texture page rendered to RGBA through each texel's
owning palette. The OBJ has one `o part_NN` group per TMD object, raw GTE units with y down,
per-vertex baked colours as extended `v x y z r g b` lines, and UVs in the 256-texel tpage space.
Material names carry the render state, so a round trip reproduces the retail palettes and a modder
can put faces on chosen palettes:

| Material | Meaning |
|---|---|
| `skin_pNN` | opaque, reading CLUT `NN` |
| `skin_semi_abrN_pNN` | semi-transparent with GPU blend rate `N` |
| `flat` | untextured |
| `boss_pNN` / `boss_semi_abrN_pNN` | reads the shared boss effect page, palette `NN` of 16 |

Faces without a `_pNN` suffix get palettes automatically (greedy, seam-aware, at most 15
sixteen-colour CLUTs).

The `boss_` materials appear on the ids `0xB3..=0xBA` (Songi's third form, the Cort forms, Koru),
some of whose faces sample the shared [boss effect
page](../../subsystems/battle.md#the-boss-effect-page) instead of their own pool. They re-import
onto that page's CLUT row and texture-page column with their UVs unchanged and use no texel of the
editable page. The export writes `<stem>_boss.png`, a render of the shared page for the editor to
display. It is reference only: other ids and the Mystic Shield use the page too, so `--obj` never
writes it back.

### Parts and animation

Battle animations pose TMD objects rigidly by index. There is no skeleton hierarchy; each part
gets an absolute translation and rotation per frame
([`formats/monster-animation.md`](../../formats/monster-animation.md)). A replacement with the
retail number of parts therefore performs every retail move without any animation work, and the
importer rejects a different count. Each part should also keep roughly the retail extents from its
origin, which the exported geometry shows; otherwise joints open gaps during a pose.

### Size limits

The rebuilt block (mesh, entries and pool, with every offset corrected by
`monster_archive::replace_mesh_and_pool`) may not exceed the retail decoded size without
`--allow-grow`. The battle heap is sized for retail data and its allocation is unchecked, so a
larger block can freeze the game ([`subsystems/battle.md`](../../subsystems/battle.md)). The
recompressed stream must also fit the fixed `0x14000` archive slot. The write is the in-place
`patch_monster_slot` edit that `monster-block` uses, and the command checks that the patched image
decodes again (part count and every animation) before it reports success.

### Examples

- The Twintail Duelist (`data/models/twintail_duelist/`, generator
  `scripts/models/generate_twintail_duelist.py`) is an original character rigged to Lu Delilas's
  15-part skeleton. The `monster_model_real` disc oracle uses it.
- `scripts/models/lu_twintails_mod.py` adds twintails to the retail Lu's exported OBJ, with UVs
  taken from her own hair faces, so the texture page and palettes do not change. Its output is
  derived from the disc and stays local.

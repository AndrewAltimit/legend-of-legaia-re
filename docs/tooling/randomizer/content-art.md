# Randomizer: content and art

Part of [the randomizer / disc patcher](../randomizer.md): unused content, texture replacement and custom monster models.

## Unused content

The game ships fully-formed content it never surfaces in normal play; two opt-in
toggles bring it back. They are *additive* - a normal run never places them, so
the disc stays vanilla unless you ask. Both are pinned by the disc-gated
`unused_content_real` test.

**`--unused-enemies`** re-introduces two cut enemies that no scene's encounter
formation references: **"Comm"** (id 78, a complete standalone record - HP 2520,
casts magic, exp 945) and the **Evil Bat** (monster ids 176/177/178, byte-identical
clones of each other and of the in-use Evil Bat at id 140). The battle loader
streams a monster's
`0x14000` archive slot on demand keyed by its id - there is **no per-scene
monster preload list** - so injecting one of these ids into a formation byte is
sufficient to make it spawn and render; nothing else needs patching. The toggle
adds the curated ids ([`unused::UNUSED_ENEMY_IDS`]) to each scene's encounter
candidate pool. It only takes effect with `--encounters random`: a
multiset-preserving `shuffle` can't introduce a new monster, by construction.

Monster ids 183..=186 (`0xB7..=0xBA`) are unused as well - byte-identical copies
of Cort's first form, id 180 (`0xB4`), that no formation seats - and the toggle
leaves them out on purpose ([`unused::UNSAFE_UNUSED_ENEMY_IDS`]). Cort's record
carries no physical swing candidate, and the monster action picker `FUN_801E9FD4`
takes `rand()` modulo the swing count on its physical arm (`div` at
`0x801EA30C`), so an empty list reaches the divide-by-zero `break` at
`0x801EA318`. Only id `0xB4` forces the magic arm (`0x801EA18C..0x801EA198`), so a
copy would trap on about half its turns.

**`--unused-items`** adds two items to the random-fill pool used by the `random`
drop / chest / steal modes:

- **"Something Good" (`0x6B`)** - a 50,000 G sell item the shipped game never
  hands out. It is *named* in the item table, so the valid pool already accepts
  it; the toggle includes it explicitly for clarity.
- **the unnamed accessory (`0xFD`)** - an accessory-class slot whose name string
  is *empty*, so the valid pool excludes it. The toggle is what makes it
  obtainable. Because a blank name would read as an empty line in chests / menus,
  the toggle also **names it "Seru Bell"**: it writes the string into a reserved,
  runtime-**constant** region of `SCUS_942.54` and repoints *only* `0xFD`'s name
  pointer at it (a same-size patch, like the starting-item seed; the other ids
  that share the empty-string slot - `0x12`/`0x1A`/`0x52`/`0xB9` - are left
  blank). Picking the target is the subtle part: the data segment's *trailing*
  zero-fill is **not** usable - it is zero in the file but is `.sbss`/`.bss`-class
  scratch the game overwrites with variables at runtime (a string there renders
  as a glyph that changes every frame). Worse, a region that is zero in the file
  *and* zero at runtime is still not automatically safe - it can be boot-cleared
  scratch, which wipes the written string to zero (the name then renders empty).
  The reliable test is the *flanking* bytes: the string goes to
  `item_name::SERU_BELL_STRING_VA` (`0x8007AB40`), inside a 1028-byte zero gap at
  `0x8007AB38` whose adjacent rodata constants are preserved byte-for-byte across
  the file + diverse runtime states - proving it is read-only padding the loader
  keeps, not scratch. The injection guards on the target bytes being zero, so a
  differently-laid-out image is skipped rather than corrupted.

  The accessory's documented effect is to make only Seru-class enemies appear in
  random encounters. Because it is unobtainable in retail that effect is never
  exercised by the shipped game, so treat it as experimental.

## Texture replacement

Swap any texture (TIM) on the disc for a user-authored image. Three
subcommands (`crates/patcher` `texture` module + the `psx_tim::encode`
encoder; format rules in [`formats/tim.md`](../../formats/tim.md#encoding-png---tim-texture-replacement)):

```bash
legaia-patcher tim-list    --input DISC.bin [--entry N] [--tier raw|lzs|battle|all]
legaia-patcher tim-export  --input DISC.bin --entry N --offset 0xHEX [--lzs-section S] \
    [--clut K | --in-game] [--format image|composite|strip|indexed] -o out.png
legaia-patcher tim-palette-map --input DISC.bin --entry N --offset 0xHEX [--lzs-section S]
legaia-patcher tim-replace --input DISC.bin --entry N --offset 0xHEX [--lzs-section S] \
    --png edited.png [--quantize] [--dry-run] [--output patched.bin] [--patch out.ppf]
```

`tim-list` prints both TIM catalogs with the coordinates the other two take:
the **raw** tier (the flat-scan `tim_catalog` population - standalone
entries, `timpack` members, and the unindexed system-UI gap before entry 0,
addressed by omitting `--entry` and passing the flat `PROT.DAT` offset) and
the **lzs** tier (`tim_deep_catalog` - TIMs inside LZS-compressed sections,
addressed as `(entry, section, offset in the decoded section)`). Curated
labels from `tim_labels` ride along, so `tim-list --input DISC.bin | grep
title` finds the main-title sheet.

The loop is export -> edit -> replace. The replacement must keep the
original's exact pixel dimensions, and its colors must fit the texture's
palette (a hard error listing the offending pixel coordinates, or `--quantize`
to fold the least-frequent extras to their nearest palette color). The
encoder copies the original's pixel mode, CLUT layout, and every VRAM
placement field, so the write is same-size in place through
`DiscPatcher::patch_prot_entry` (or `patch_named_file` for gap TIMs) with
each touched sector's EDC/ECC re-encoded - the standard
[patch chain](../randomizer-internals.md#the-patch-chain). Alpha maps to the PSX STP bit
([the exact rule](../../formats/tim.md#alpha---stp-mapping)).

**Multi-palette textures.** A 4bpp TIM with several palettes is several
colourings of one set of indices - the game picks a palette per sprite. A
replacement rewrites only the palettes it changes. `tim-export --format
composite|strip|indexed` (and `--clut K` / `--in-game` for the view) adds
downloads that carry every palette; `tim-replace` recognises each shape, and
`tim-palette-map` prints which palette the game draws each region of the
menu / battle UI sheet through (from the SCUS widget table). Workflow and the
map's rules: [`textures-and-fonts.md`](../translation/textures-and-fonts.md#multi-palette-textures).

**LZS-tier fits.** A compressed texture is replaced by splicing the encoded
TIM into the decoded section and recompressing the whole section with
`psx_lzs::compress_optimal`. The write happens only when the new stream
fits the retail stream's byte footprint; otherwise the command fails with the
exact byte counts and writes nothing. In practice there is headroom - the
optimal re-packer beats the retail compressor on every section measured - but
a low-redundancy replacement image can still exceed it.

**The battle tier is not TIMs.** The party's in-battle character art lives
in the player battle files (PROT 863..866) as headerless 4bpp blocks - no
magic word, geometry supplied by the loader - so no offset addresses it and
neither TIM catalog finds it. It shares the three subcommands under
`--tier battle` / `--battle-slot <record | header0 | header1>`, with two
rules of its own: the recompression budget is the record's **slot
allocation** (the descriptor chain pins every later record, so nothing may
grow), and a block carries several 16-colour palettes, of which a
replacement rewrites only the one it was exported through. Details:
[`formats/battle-data-pack.md`](../../formats/battle-data-pack.md#the-upload-block-is-not-a-tim).

```bash
legaia-patcher tim-list    --input DISC.bin --entry 864 --tier battle
legaia-patcher tim-export  --input DISC.bin --entry 864 --battle-slot 14 -o armband.png
legaia-patcher tim-replace --input DISC.bin --entry 864 --battle-slot 14 --png armband.png --patch out.ppf
```

After a non-dry-run replacement the command re-reads the patched texture and
verifies it decodes pixel-exactly to the input (skipped when `--quantize`
folded pixels). The same pipeline runs client-side on the site's
[ROM-patcher page](../randomizer.md#in-the-browser): scan the disc for every texture (with
thumbnails), preview original vs replacement as the game will display it, and
queue swaps alongside the randomizer options - nothing is uploaded.

The browser grid lists this tier under the family id `battle-equip`, with the
same slot addressing folded into its `(entry, section, offset)` coordinate: a
descriptor index in `section`, and `record[0]` block `n` as `-1 - n`. Its rows
are labelled from the disc's own item-name table, so the search box reaches
them by the equipment's name rather than by coordinate - typing `terra` finds
Noa's Ra-Seru armband.

**The monster tier is not TIMs either.** Every enemy and boss wears one 4bpp
page inside its own LZS-compressed slot of the monster archive (PROT 867), as a
bare `[15 x 16 BGR555][w*h/2 bytes]` pool - no magic word, and the page rect
comes from the loader's `StoreImage` call. The TIM catalogs report a handful of
rows in that entry and every one of them sits in the unused tail slots past the
last monster, so before this family the whole bestiary was unreachable from any
texture tool. 186 pages enumerate: 149 are 128x256 and 37 are 256x256. The
browser grid lists them under the family id `monster`, addressed
`(entry 867, section = 1-based monster id, offset = pool offset)`, and labels
each row `"<name> #<id>"` - the id belongs in the label because retail reuses
names freely (three monsters are called Songi, six are called Cort), so
`songi` reaches all three fights and `songi #179` reaches the transformed form.

Two rules of its own, both consequences of the format:

- **No page has one colouring.** A primitive picks a palette with its CBA
  column, so a texel's colour is a property of the polygon that samples it.
  The grid decodes through a per-texel ownership map built by walking the
  embedded TMD: a texel goes to the polygon whose UV *polygon* contains it
  (lowest palette id wins a contested texel, one texel of dilation covers
  nearest-texel sampling at an island's edge), and a texel no polygon claims
  decodes transparent. Containment rather than the UV bounding box, because a
  page is art islands with filler between them and a box around a diagonal
  face swallows the filler beside it. Decoding a whole page through palette 0
  instead - the obvious convention - paints the 44% of Songi #179's page that
  lives on indices 14 and 15 pure red and pure green: that green/red
  checkerboard is retail's own filler seen through a palette nothing reads it
  with, not a decode fault and not a marker the exporter adds. (Songi #76's
  filler is neutral, which is why it never showed one.) The composite leaves
  ~2.8% of #179's page reading lurid where a box-based cover left ~6.8%.
- **The palettes are never rewritten.** A monster's CLUT region uploads to
  VRAM verbatim, so the `0x8000` bit in an entry is live semi-transparency
  state the GPU samples - and an RGBA image cannot express it. (Measured
  across the retail archive: 996 of 27,097 non-zero entries carry bit 15, 151
  of them exactly `0x8000`, opaque black.) A replacement therefore re-indexes
  each texel within the colours its own region already holds, exactly or -
  with `--quantize` - through the nearest one. The fit budget is the fixed
  `0x14000` archive slot; an overage is reported with its byte count and
  nothing is written. Port `legaia_texture_replace::monster_texture`; page decode
  `legaia_actor_formats::monster_archive::MonsterPage`.

## Custom monster models

Replace a monster's whole 3D model - mesh, texture page, and baked
vertex shading - with a user-authored one (`monster_model` codec in
`crates/asset`, `monster-model` subcommand in `crates/patcher`):

```bash
legaia-patcher monster-model --input DISC.bin --id 164 --export lu    # -> lu.obj / lu.mtl / lu.png
# ... edit in Blender / repaint the PNG ...
legaia-patcher monster-model --input DISC.bin --id 164 \
    --obj custom.obj --texture custom.png [--dry-run] [--allow-grow] \
    [--output patched.bin] [--patch out.ppf]
```

The export is a Wavefront OBJ (one `o part_NN` group per TMD object, raw
GTE units y-down, per-vertex baked colours as OBJ extended `v x y z r g b`,
UVs in the 256-texel tpage space) plus the 4bpp texture page rendered to
RGBA through each texel's owning palette. Material names carry the render
state - `skin_pNN` (opaque, reading CLUT `NN`), `skin_semi_abrN_pNN`
(semi-transparent with GPU blend rate `N`), `flat` (untextured) - so a
round trip reproduces the retail palette partition exactly, and a modder
can steer faces onto specific palettes; faces without a `_pNN` hint are
palletized automatically (greedy, seam-aware, at most 15 sixteen-colour
CLUTs).

The ids `0xB3..=0xBA` (Songi's third form, the Cort forms, Koru) also have
faces that sample the shared boss effect page rather than their own pool
([`battle.md`](../../subsystems/battle.md#the-boss-effect-page)). Those export
as `boss_pNN` / `boss_semi_abrN_pNN` (`NN` = one of the boss page's 16
palettes) and re-import onto the boss page's CLUT row and texture-page
column with their UVs verbatim; they claim no texel of the editable page.
The export writes `<stem>_boss.png`, a render of that page for the editor
to display. It is reference only: other ids and the Mystic Shield share the
page, so `--obj` never writes it back.

**The part-count law.** Battle animations pose TMD objects rigidly **by
index** - there is no skeleton hierarchy, each part gets an absolute
translation + rotation per frame ([`formats/monster-animation.md`](../../formats/monster-animation.md)).
A replacement that keeps the retail object count therefore performs every
retail move - idle, flinches, knockdown, victory, and the streamed
special-move choreography - with zero animation work, which is what makes
model replacement a data-only edit. The importer rejects a wrong part
count; each part should also keep roughly the retail origin-to-extremity
extents (exported geometry shows them) or joints visibly gap mid-pose.

**Size guards.** The rebuilt block (mesh + entries + pool, every offset
fixed up by `monster_archive::replace_mesh_and_pool`) may not grow past
the retail decoded size without `--allow-grow` - the battle heap budget is
tuned to retail data and the loader's allocation is unchecked (the OOM
freeze in [`subsystems/battle.md`](../../subsystems/battle.md)). The re-packed
LZS stream must fit the fixed `0x14000` archive slot either way; the write
is the same in-place `patch_monster_slot` edit `monster-block` uses, and
the command verifies the patched image re-decodes (part count + every
animation) before reporting success.

Two worked examples ship in the repo. The **Twintail Duelist**
(`data/models/twintail_duelist/`, generator
`scripts/models/generate_twintail_duelist.py`) is an original character
rigged to Lu Delilas's 15-part skeleton, used by the
`monster_model_real` disc oracle. `scripts/models/lu_twintails_mod.py`
is the surgical variant: it appends twintails to the *retail* Lu's
exported OBJ, harvesting UVs from her own hair faces so the texture page
and palettes stay untouched (the output is disc-derived and stays
local). CLI-only for now (the browser ROM-patcher page does not expose
model replacement).

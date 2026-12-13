# World map: loading the kingdom geometry

Part of [the world map subsystem](../world-map.md): loading the kingdom geometry, the walk `.MAP` entry and the placed-actor mesh resolver.

The walk view is built from four layers over one `.MAP` object grid. Each
grid cell is a 16-bit word: `cell & 0x1FF` indexes a `0x20`-byte object
record, bit `0x1000` is the walk / ground bit, bit `0x2000` the draw bit.

| Layer | Retail | Selects | Mesh / texture source |
|---|---|---|---|
| Ground | `FUN_801F89B8` (PROT 0901) | every cell of the visible window | one textured quad per cell; record `+0x14..+0x18`; heights from the `+0x4000` nibble grid |
| Decorations | `FUN_801F69D8` cell sweep | cells with `0x2000`, record not placed | pack mesh `record[+0x10]` via `FUN_80043390` |
| Placed landmarks | `FUN_8003A55C` actors, record flag `0x4` | records with a MAN bind for their cell | pack mesh `record[+0x10] + prefix`, drawn as actors |
| Scene actors | MAN `P1` placements, script spawns | - | actor models, effect nodes |

The **map display** (game mode `0x0D`) is a different view of a different
`.MAP` and pool: per-cell meshes from the larger overview pack, documented
with the viewer in [`world-overview-viewer.md`](../world-overview-viewer.md).

## Loading the kingdom geometry (engine port)

**Retail load.** The global TMD pointer table `DAT_8007C018` is filled by one
descriptor walk. The per-scene field initializer `FUN_801D6704` runs
`FUN_80020118` (party meshes -> `[0..4]` via `FUN_8001E890`), then
`FUN_80020224`, which walks the scene's main field file (streamed into
`_DAT_8007B85C`) and dispatches every descriptor through `FUN_8001F05C`.
**Only dispatcher cases `0x02` (TMD pack) and `0x09` (bare TMD) install** into
`DAT_8007C018`, via `FUN_80026B4C`. The type-`0x05` slot-4 "MOVE" case only
allocates a buffer and publishes it at `_DAT_8007B888` (the scene's animation
bank), so slot 4 is not a mesh source.

**The walk-view pool.** A `map01` walk capture settles `DAT_8007C018` to
exactly **45 entries**: `[0..4]` = 5 party meshes (heap addresses about
`0x8014xxxx`), `[5..44]` = the 40-mesh kingdom-bundle slot-1 pack
(`prefix = DAT_8007B6F8 = 5`). The 40 meshes are small object-local tile /
prop meshes (dx/dz up to about 768, centred near origin, Y <= 0): trees,
mountains, the castle. They are the landmark and decoration layers, not the
ground.

PROT 0086's and 0093's slot-0 atlases target the same VRAM pages, so the walk
and overview pools are mutually exclusive sets.

**Port.** When `SceneHost::enter_field_scene` loads a `map\d\d` scene it
selects `SceneLoadKind::WorldMap`, and
`SceneResources::build_targeted_with_options` decodes the scene's
kingdom-bundle slot 1 (Drake 40, Sebucus 36, Karisto 56 TMDs; via
`legaia_scene_formats::kingdom_bundle` + `legaia_container_formats::pack`) into the TMD pool and
slot 0 into the VRAM upload set, instead of the generic raw/LZS `tmd_scan`
sweep, which cannot follow the LZS-compressed descriptor table. Only the
scene's primary kingdom entry contributes; sibling sub-area entries are
skipped so they neither add stray meshes nor inflate `scene_aabb`.

**Both prim families of a pack mesh draw.** The pack meshes mix textured prims
with untextured `F*` / `G*` vertex-colour prims. Rim Elm (Drake slot 29) is
textured walls plus four hut roofs of 24 gouraud triangles; Karisto slot 8 -
the Uru Mais temple, placed record 441 at cell `(36, 75)` - is colour prims
only; 14 Drake, 8 Sebucus and 12 Karisto slots carry some. The per-prim
dispatch `FUN_80043390` selects the renderer by the group header's
`flags >> 1` (`0x80043614`), and the untextured slots 12..=15 (F3 / F4 / G3 /
G4, descriptor rows 2/3 of `DAT_8007326C`) are populated in the SCUS row
`0x8007657C` and the overlay row `0x801F8968` alike. The port's shared pack
kernel `legaia_engine_scene::scene_assembly::build_hybrid_pack_mesh` builds
both.

### Which PROT entry is the walk `.MAP`

The field-file loader `FUN_8001F7C0` (`ghidra/scripts/find/trace_field_loader.py`)
is dual-mode:

```c
if (_DAT_8007b868 == 0 && _DAT_8007b8c2 != 0)   // RETAIL
    FUN_8003e8a8(param_3, 1);   // param_3 = PROT entry index
else                                            // DEV-HOST
    FUN_8003e6bc("DATA\FIELD\<scene>.MAP", ...) // break 0x103 fopen on the dev PC
```

On retail (`_DAT_8007B8C2 != 0`, `_DAT_8007B868 == 0`, both confirmed live)
the `.MAP` is resolved by **TOC index**: the field-init caller (`FUN_801D6704`
at `0x801D6AE8`) reads `param_3` from the global at `0x80084540` (the word
before the scene-name string at `0x80084548`), and `FUN_8003E8A8` indexes the
in-RAM PROT TOC at `0x801C70F0` (`toc[index + 2]` = start LBA).

A live Drake walk capture reads `0x80084540 = 0x55 = 85`, the raw CDNAME
number of `map01`. That resolves to `toc[87] = 3243`, PROT.DAT offset
`0x655800`: the `.MAP` records and grid, stored **raw** (99.7% byte-identical
to the live buffer; records and walkability 100%). In extraction numbering
(raw - 2, [`cdname.md`](../../formats/cdname.md#numbering-space)) that is entry
**0083**; entry 0084 is the `.PCH` staged behind it, and entry 0085 is a
`[u16 count = 46][46 x u16 offsets]` field-object / script pack at `0x668000`.
The overview scene is a separate block: `opmap01 = 768` (`0768..0772`).

The `break 0x103` path (`FUN_800608F0`) is a PsyQ host-link `fopen` of
`DATA\FIELD\<scene>.MAP` (+ `<scene>.PCH` at `+0x12000`, + `\efect.dat`;
extensions from `DAT_8007B3BC` / `DAT_8007B3C4`) on the developer's PC. It is
never taken when `_DAT_8007B8C2 != 0`, and the retail disc has no
`DATA\FIELD\` tree.

## Placed actors and the mesh resolver

The walk-placer `FUN_8003A55C` spawns the records carrying the placed flag
`0x4` (Drake 51, Sebucus 20, Karisto 24; distance-culled to about 14 live
actors in a capture, where most live actors are script-spawned). It allocates
via `FUN_80024C88` -> `FUN_80020DE0` (free-list `FUN_80020454`, pool
`_DAT_8007C354`), with `actor[+0x60]` = the `.MAP` record index and
`actor[+0x90]` = the object's MAN interaction script.

**The mesh resolver is `FUN_80020F88`, and it runs inside the allocator.**
`FUN_80020DE0` seeds the actor from its spawn descriptor -
`actor+0x60 = desc[+0x04]` (`0x80020E7C`), `actor+0x64 = desc[+0x04]`
(`0x80020E70`), `actor+0x10 = desc[+0x0C] | 2` (`0x80020EDC`) - zeroes the
mesh chain at `0x80020F04` (`sw zero,0x44(s0)`) and `jal`s `FUN_80020F88` at
`0x80020F18`:

1. When `actor[+0x10] & 0x8000`, it reads the `.MAP` object record
   `rec = *_DAT_1F8003EC + actor[+0x60]*0x20` and sets
   **`actor+0x64 = rec[+0x10] + DAT_8007B6F8`** (`0x80020FDC..0x80020FF0`),
   plus `actor+0x58 = rec[+0x1E]` and `actor+0x52 = rec[+0x12] & 0x3E8`. It
   bounds-checks `actor+0x64` against `DAT_8007BB38 + 1` and calls the dev
   error printer at `0x80021034` on overflow - `+0x64` is a `DAT_8007C018`
   index.
2. When `actor[+0x10] & 0x00100000`, it re-derives the same and takes the
   render mode from `rec[+0x12] & 3` (`0 -> 0`, `1 -> 6`, `2 -> 7`, `3 -> 8`)
   into `actor+0x56`, with `actor+0x52 = rec[+0x12] & 0x380`.
3. For `actor[+0x56]` in `{1,2,3,4,5,7,8}` it allocates the `0x9C`-byte chain
   block (`FUN_80017888(0, 0x9C)` at `0x80021184`) into `actor+0x44`; on OOM
   it sets `+0x56 = 0` and `_DAT_8007B828 |= 0x4000`.
4. Unless `actor[+0x10] & 0x00040000`, it calls **`FUN_80024D78`** (31
   instructions), which fills the chain from the pool TMD:
   `tmd = DAT_8007C018[(i16)actor+0x64]` (`lui 0x8008; addiu -0x3FE8`),
   `chain[0] = tmd[+8]` (`nobj`), `chain[1+i] = tmd + 0xC + i*0x1C`, then
   `actor[+0x10] |= 0x08000000`.

`FUN_80024E08(actor, model)` is the script-driven entry: it writes
`actor+0x64 = model`, clears `actor[+0x10] & 0x00108000` unless
`DAT_8007B83C == 15`, and tail-calls `FUN_80020F88` at `0x80024E60`. These are
the resolver's only two callers (`find-address-word-refs.py 80020f88`).

So the rule is:

```text
actor+0x64 = *(s16*)(_DAT_1f8003ec + (actor+0x60)*0x20 + 0x10) + DAT_8007b6f8
           = .MAP_record[obj_idx].+0x10 (model) + prefix          (prefix = 5)
```

The port's `legaia_scene_formats::field_objects::pack_mesh_index` plus
`FIELD_ACTOR_PACK_BIAS` is that rule. A live `map01` render-list walk (head
`*(0x8007C354) = 0x80083BCC`, live `.MAP` buffer `_DAT_1F8003EC =
0x80139530`) matches 14 of 14 actors: records `414 / 430 / 349 / 411 / 474`
carry `+0x10 = 31 / 29 / 6 / 14 / 16` and `+0x64 = 36 / 34 / 11 / 19 / 21`
(also `409 -> 7`). The chain writer was located with
`ghidra/scripts/find/find_mesh_chain_writer.py`.

**Each placed spawn is gated on a MAN interaction record** for the cell. The
placer calls the overlay lookup `FUN_801D5630(1, col + rec[+6], row +
rec[+7])` and skips the spawn when it returns null. The lookup searches a
partitioned cell-keyed table at **walk-`.MAP` + `0x10000`** (header =
per-partition `(u16 rec_off, u16 count)` pairs at `+4p+2` / `+4p+4`; records
`[u8 col][u8 row][u8 script_id][u8 aux]`, stride from the per-partition byte
table at `0x8007B318`; searcher `FUN_801D5AE0`), falling back to the same
shape at `+0x12000` - the `.PCH` staged behind the map (Drake: extraction
0084). The matched `script_id` indexes the live MAN's global record-offset
table (`_DAT_8007B898 + 0x2B`, 3-byte entries, count = the
`+0x22/+0x24/+0x26` partition totals). The actor stores the resolved script at
`+0x90` and the placer **immediately steps its leading ops** (first opcode
`0x24` / `0x25` enters the field VM until a yield), so a placed object's
resting position and visibility are script-managed. Record flags seed actor
status bits: flag `0x800` -> actor `+0x74 |= 0x10000000`, nonzero `rec[+0x1E]`
-> `|= 0x40000000`, and flag `0x2` selects render type 5 (the mesh-chain draw)
vs 0.

Example: Drake has two golden-bridge (mesh 6) stamps. Record 441 is a plain
decoration at the road crossing `(12224, 6336)` and draws there. Record 349
(placed, flags `0x0017`, grid cell over the river at `(10688, 5312)`) is
spawn-scripted and does not rest at its cell. Retail shows one bridge, at the
record-441 site.

**A landmark whose prologue parks it draws nothing.** Record 349's bind record
and record 414's (pack mesh 31, cell `(96, 20)` in the sea south of Rim Elm's
gate) both open with `23 7F 7F`, the move to the off-map hide box; a retail
capture at the gate holds both actors at `(0x3FC0, 0x3FC0)` with meshes
resolved. The port pre-runs the prologues at scene entry
(`World::hidden_object_records`; `map01` hides partition-0 records 9 and 11)
and all three hosts drop each placed record whose bind is hidden
(`legaia_engine_scene::field_env::retain_visible_landmark_placements`). The
decoration sweep runs no script and is never filtered. `map02` and `map03`
park no landmark on a cold entry.

**A landmark is an actor, so a script moves and re-skins it.** The actor
stands at the object's own position (`tile * 128 + 0x40` plus the descriptor's
fine offsets), not on the key tile its record lookup uses - `map01`'s Rim Elm
(record 8) is keyed two tiles north of where it stands - so the port seats
each object-bind context on that position
(`man_field_scripts::object_script_bind_objects`; the portal and walk-touch
layers keep the contact centre). A record that seats the actor (`A3 <id> ..`)
or swaps its model (`CC <id> 50 ..`, `FUN_80024E08`) changes what the
overworld draws: the credits walk (`map01` `P2[40]`) runs `A3 08 60 17` and
`CC 08 50 20 00`, and the state `ending_vignette_rimelm_walkaway` holds the
landmark on model `32` (`+0x64 = 37` over a bank base of `5`). The swap lands
on `World::object_live_models` (the table op `0x0E` writes) and the seat on
`World::object_draw_displacements`; the native landmark pass and the browser
page's overworld placements both draw a landmark's first stamp from the two.

**A landmark whose bind names a clip is posed by it.** The init sweep copies
the bind header's anim byte into `+0x5C` on the overworld as in a town, so a
multi-object landmark draws through `FUN_8001B964` (draw kind `1`) at its
clip frame ([`field-locomotion/object-records.md`](../field-locomotion/object-records.md#the-object-bind-which-sweep-owns-the-object-and-its-rest-pose)).
The kingdom maps carry four: `map01` record 409 (clip 5), `map02` records
476 / 477 (clip 4, three stamps) and `map03` record 458, Conkram's shell lid
(pack mesh 16 at cell `(66, 104)`, clip 4: ANM record 3, one bone, 15
frames). The town under it is the decoration cell `459` (mesh 17) and the
window sweep's record 457 (mesh 15, draw kind `5`, unposed). The lid's frame
0 lifts it `160` units, moves it `264` units north and pitches it back
(`r_x = 0xEA0`); its bind prologue picks frame 0 or the last frame on flag
`0x4C8`. A retail capture beside the town holds the lid actor at `+0x56 = 1`,
`+0x5C = 4`, `+0x62 = 0x1F`, cursor `0`. Both hosts draw these landmarks
posed: the native window through the posed-prop pass the field's doors use
(`resolve_world_map_draws` leaves them out of the static stamps), the page by
carrying the bind's clip id on the landmark (`build_field_render`); the
world-overview page poses them through the same bank under a chosen flag set
([`world-overview-viewer.md`](../world-overview-viewer.md#posed-landmarks-and-the-story-toggle)). Drawn
unposed, Conkram's lid lay flat in front of the town; posed off both prologue
arms at once, it lay over the town. The other two pick their arm on a flag
the same way: `map02`'s three stamps test `0x1D5` (`71 D5 05 00`), set
holding frame 0 (`4C 35`) and clear looping the clip, and `map01` record 409
snaps to frame 0 and then, with `0x27B` set (`72 7B 05 00`), to its last
frame (`4C 36`). Every retail `map02` state in the library has `0x1D5` up and
holds the stamps at `+0x62 = 0x1F`, cursor `0`; a `map01` state with `0x27B`
up holds record 409 at `+0x62 = 0x9F`, cursor `304` (frame 19 of 20). The
engine's bank reads the same words in the image child. Disc-gated:
`crates/engine-scene-host/tests/map03_conkram_shell_disc.rs`,
`crates/web-play/tests/map03_conkram_shell_page.rs`.

**An overworld MAN actor's height is the actor driver's, as in a field.**
`FUN_8003BC08` runs its height arm (`0x8003BC3C..0x8003BCF4`) on every
mode-3 actor with no world-map gate: a culled actor (`+0x10 & 2`) keeps its
Y, one carrying `0x20000000` takes `+0x16 = -(+0x8E)`, and the rest snap or
glide to the floor sample `FUN_80019278`. Zora's Floating Castle is `map03`
`P1[1]`: its prologue picks one of four seats on the story word
`0x56D..0x570`, raises the bit (`31 1D`) and sets `+0x8E = 900`
(`4C 42 84 03`), and its motion stream drifts it across the kingdom; a retail
`map03` capture holds the actor (pool model 49) at `(8256, -900, 6304)`. The
Karisto cart (`map02` `P1[3..5]`, `map03` `P1[3]` / `P1[4]`) holds `228` the
same way. The port runs `World::tick_field_npc_heights` on the world-map tick
as the field tick does; disc-gated
`crates/engine-scene-host/tests/map03_floating_castle_disc.rs`.

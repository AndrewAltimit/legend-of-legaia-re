# Settled threads: Field - Scene loading, assets and destinations

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [field area's pages](../field.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page covers how the game finds and loads a scene's map, MAN file, asset bundle and textures,
how door destinations are decoded, which scenes of chapter 1 can be reached, and which textures
stay in VRAM. A *stager record* is a small move-VM program that creates an effect or animation. A
*walk-on exit* is a door that works when the player steps on its tile. *Boot-resident* data is
loaded once at start-up and stays. *Extraction* numbers count PROT entries as the extractor names
them.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Chapter-1 scene frontier](#chapter-1-scene-frontier)
- [The Uru Mais chain and jouine exits](#the-uru-mais-chain-and-jouine-exits)
- [The upper-case destination fold](#the-upper-case-destination-fold)
- [The count-5 asset tables](#the-count-5-asset-tables)
- [The ledge-hop lock leak](#the-ledge-hop-lock-leak)
- [Field `.MAP` PROT resolution](#field-map-prot-resolution)
- [game_mode 0x03 = field/town gameplay](#game_mode-0x03--fieldtown-gameplay)
- [Engine VRAM byte-exactness for town01](#engine-vram-byte-exactness-for-town01)
- [World-map CLUT cycling](#world-map-clut-cycling)
- [`init_data` UI-tile pages and the `map03` texture column](#init_data-ui-tile-pages-and-the-map03-texture-column)
- [Contents of CLUT row 510](#contents-of-clut-row-510)
- [Scene-transition (`0x3F` door) destination indexing](#scene-transition-0x3f-door-destination-indexing)
- [Face-frame pixels of PROT 0874 section 2 (`player.lzs`)](#face-frame-pixels-of-prot-0874-section-2-playerlzs)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| What starts the vertex animation in `town0e`? | resolved (the script of partition-1 placement 29) | `disassembly` | It is the ordinary op `0x34` sub-3 with argument 0 (stager record 1). It is the second instruction of the record of **partition-1 placement 29**, an actor on the map who also has dialogue, before the `SysFlag.Test 0x1A` that decides where the actor stands. A search that expects a special kind of script misses it. The loop that runs each record once at entry (`0x8003B8BC..0x8003B8EC`) covers every placement `1..count-1`, provided that the load included a MAN (`0x801D6D98` tests the `ori s4,s4,4` of the MAN case), and town0e's bundle has one. [details](../../../subsystems/field-ambient-fx.md#town0es-installer-is-a-placed-actor-not-an-effect-actor) |
| What is in the type-7 slot of a scene bundle (VDF)? | resolved | `disassembly` | It is the scene's pack of vertex offsets for morphing models (61 bundles have one; jou has 17 sub-entries). Case 7 of the dispatcher stores it at `DAT_8007B7DC` (`0x8001F440`), and `FUN_8001FBCC` appends each sub-entry to the pointer table `0x80083E58` (loop `0x8001F484..A8`), which the morph routine `FUN_8001C604` indexes (`0x8001C6DC..F0`). Parser `legaia_scene_formats::scene_vdf`; format in [`field-ambient-fx.md`](../../../subsystems/field-ambient-fx.md#mechanism-3---strip-cycling-and-vertex-morphs). |
| What draws the morphed vertices, and what starts a morph? | resolved | `disassembly` | If a part has bit `0x1000` from op `0x0A`, `FUN_8001ADA4` (`0x8001B424..`) calls `FUN_8001C604` for each group it draws. That routine copies the vertices, adds the weighted offsets and points the group at the copy; the pointer is restored after drawing. A morph is started by op-`0x0A` **mesh** parts of the ambient programs (`pack slot = model_sel - 5`; rikuroa 69/70 behind flags `0x281`/`0x282`, town0e 10/11, jagaroom 20/21). `FUN_80020740` moves the weights, controlled by op-`0x32` flags. jou starts none at entry (only op `0x1F` in a cutscene). All three renderers have this; see [`field-ambient-fx.md`](../../../subsystems/field-ambient-fx.md#the-vdf-vertex-morph-chain). |
| What does game mode 0x03 stand for? | resolved (playing in a field or town) | `capture` | [details ↓](#game_mode-0x03--fieldtown-gameplay) |
| Is a scene's prescript run by the field VM or by the move VM? | resolved (only by the move VM) | `capture` | Every op-`0x34` sub-3 operand in every scene MAN was listed, and every prescript record is a **move-VM stager**. Partition-1 records for effects start the ambience on entry (record 0 is the main ambient record in 62 scenes), and partition-2 cutscene records start the ids for each shot. The id is the record's index (the `[u16 count][u16 offsets]` table that `_DAT_8007b8d0` points to, checked live against the file). Retail never runs a prescript record in the field VM. See [scene-bundles](../../../formats/scene-bundles.md) § consumer census. |
| Does the engine's VRAM equal retail's byte for byte in town01? | resolved (for the main source; a small part remains) | `capture` | [details ↓](#engine-vram-byte-exactness-for-town01) |
| What fills CLUT row 510, which the environment meshes use as CBA `(64,510)`? | resolved (the system-UI textures loaded at boot); still open is which boot routine loads them | `capture` | [details ↓](#clut-row-510-population-boot-resident-system-ui-strip-band) |
| How does a `0x3F` door name its destination scene? | resolved | `capture` | [details ↓](#scene-transition-0x3f-door-destination-indexing) |
| How can one overworld entrance lead to `dolk` or `dolk2` depending on the story? | resolved (mechanism + engine port) | `capture` | Besides the C1/C2 condition of the whole record, an entrance record can choose its `0x3F` target with an op-`0x70` `SysFlag.Test` inside it. `map01`'s dungeon entrance (`P2[1]`/`P2[2]`) tests flag `0x142`: clear leads to `dolk` (before the boss), set to `dolk2` (after it), with the same trigger and arrival tile. `dolk2` is therefore not reached from inside a dungeon. `overworld_portal_sites` decodes the pair (`ConditionalDest`), and the engine decides with `World::system_flag_test` (`chapter1_boss_spine_oracle` Part D). `0x142` is set by script records of rikuroa's streaming entry. See [world-map.md](../../../subsystems/world-map.md). |
| Which PROT entry contains a scene's `.MAP`? | resolved (the first entry of the scene's block; checked for every scene) | `capture` | [details ↓](#field-map-prot-resolution---define--2-universal) |
| Which CLUT animations run on the world map besides the first ocean colours? | closed (the table, the code that copies and the timing are known) | `capture` | [details ↓](#world-map-clut-cycling-beyond-the-ocean-head---closed-operand-table--emitter--cadence-all-pinned) |
| Which `init_data` UI pages stay in VRAM, and is `map03`'s terrain texture uploaded? | resolved (both assumptions behind the question were wrong) | `capture` | [details ↓](#init_data-ui-tile-pages---journey-dependent-residency-resolved-map03-texture-column-resolved---not-uploaded-premise-falsified) |
| Where do the changed face pixels of PROT 0874 section 2 (`player.lzs`) come from? | resolved (the opening cutscene) | `capture` + `disassembly` | [details ↓](#extraction-0874-2-playerlzs-f-variant-pixels---a-one-shot-opening-face-frame-stamp-not-a-menu-writer) |
| Which chapter-1 scenes the engine can load, script, walk and leave | resolved, with a verdict per scene; four of the five late rooms that seemed to have no exit can be left in the engine | `capture` | [details ↓](#chapter-1-scene-frontier) |
| How a player leaves the Uru Mais chain (`uru`, `urudre1..3`) and `jouine` | resolved (all five have walk-on exits, listed in the scene's `.PCH` file) | `disassembly` + `capture` | [details ↓](#the-uru-mais-chain-and-jouine-exits) |
| Why did the port drop roughly half the disc's `0x3F` destinations? | resolved (it accepted only lower-case names; retail never compares the name with a table) | `disassembly` | [details ↓](#the-upper-case-destination-fold) |
| Why was no MAN found for `bubu1` and `edbubu`? | resolved (both have an asset table with `count = 5`; the detector accepted only 6 or 7) | `disassembly` + `capture` | [details ↓](#the-count-5-asset-tables) |
| Why could the player suddenly not move in 28 scenes of the reachable set? | resolved (a scene change during a ledge hop left the hop's movement lock set; an engine error, fixed) | `disassembly` + `capture` | [details ↓](#the-ledge-hop-lock-leak) |
| What is the word at `+0x04` of the `scene_asset_table` header? | resolved (the sum of the decompressed sizes; never read) | `disassembly` | It equals `Σ descriptor.size` in all 105 tables of this kind on the disc and is larger than the entry itself in every one. `FUN_80020224` reads `+0x00` (`lw s3,0x0(s4)` at `0x80020288`) and the descriptors from `+0x08`. A search for loads from `*(0x8007B85C)` finds only offset `0`. |
| How does a scene bundle get to `_DAT_8007B85C`? | resolved (copied in whole sectors) | `disassembly` | `FUN_8003D26C(*(0x8007B85C), *(0x8007B8C4), sectors << 6)` at `0x801D6918` copies 32 B per iteration, which makes `sectors * 0x800`, into the `0x62C00` buffer that `FUN_8001E1B4` allocates at `0x8001E28C`. |
| What uses the "field-pack" entries? | resolved (they are the scene's texture pack, at `+4` of the block) | `disassembly` | `FUN_800255B8` builds the path by mode (`tim.dat` `0x0A`, `move.mdt` `0x0F`, `<scene>.pac` `0x14`) and loads the file into `*(0x8007B85C)`. `FUN_8002541C` then passes a bare pack to `FUN_800198E0` (mode `0x0A`) or a chain of chunks to `FUN_8001F05C` (mode `0x14`). It is not a format of its own; see [`field-pack.md`](../../../formats/field-pack.md). |
| What do the asset-table `Flag(0x0A / 0x0F / 0x14)` descriptors do? | resolved (they give the mode to the routine that loads a streamed file) | `disassembly` | For these types `FUN_8001F05C` returns `(case << 8)` (`0x8001F574` / `0x8001F60C` / `0x8001F658`). `FUN_80020224` ORs the results together, and `0x801D6BF8` shifts right by 8 before `jal FUN_8002541C`. On the disc, 28 blocks with `Flag(0x14)` have a DATA_FIELD stream at `+4`, 4 with `Flag(0x0A)` a bare pack, and 64 without a flag have pochi filler. |
| From which copy of the prescript does `FUN_800252EC` read, the next entry or the `.PCH` copy at `+0x800`? | resolved (the next PROT entry, through the `efect.dat` buffer) | `disassembly` | `FUN_800252EC` reads its `[count][offsets]` table from `_DAT_8007B8D0` (`0x800252F4`). The field asset loader sets that to `*(0x1F8003EC) + 0x12800` at `0x8001F864`, one sector past the `.PCH`, so the `.PCH` at `+0x12000` is never the source. `gp+0x5B8` is written at `0x8001F864`, `0x8001FAC8` (the `bse.dat` battle buffer), `0x801CF018` (0975) and `0x801CEEFC` (0977). |
| Does the loader read the scene name in RAM? | resolved (no, the loader writes it) | `capture` | If `0x8007050C` is overwritten, it keeps the new text for the rest of the run, and the game still loads the original scene. A capture that reads the scene name from RAM learns what was loaded and not what will be loaded. |
| Which camera record does `edbylon` use when no record covers the player's tile? | resolved (none; the values from an earlier tile **stay**) | `disassembly` + `capture` | In the state from the ending the player is on tile `(94, 43)`, outside the attribute box `[77, 34, 104, 50]`. All three section-3 records are kind `0` with anchors outside it, so none covers the tile (12,655 of 16,384 tiles select record `#0`). Only the scene's one `[4C 38]` (`0x801E1048`, `jal 0x801DE3E0` at `0x801E1068`) looks up a record, so the parameters stay as they were at the last tile where it ran. A lookup on this tile would find nothing and install the fixed set for that case (`0x801DE408..0x801DE464`). |
| Does retail use one record size when it goes through a morph block? | resolved (no, **three**, which agree only for a block of one record) | `disassembly` | The sum of the sizes steps `0xC` (`0x801D78D0..0x801D7900`), the copy of the rest pose `n_vert * 8` (`0x801D792C..0x801D799C`), and `FUN_8002174C`, which applies the morph, `n_vert * 0x60` (`0x800217B4`, `0x80021860`). Every block on the disc has one record, for TMD object `0`, so the difference has no visible effect. The sizes are nevertheless not equal. [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#three-record-pitches-over-one-morph-block) |
| Which disc entries have a `MOVE2` clip bank? | resolved (PROT 1206..=1219, the opponents in Baka Fighter) | `disassembly` + disc census | No scene bundle has a type-`0x0B` descriptor. Each fighter's entry consists of a TIM, a TMD2 and a MOVE2 chunk ([`mdt.md`](../../../formats/mdt.md)). |

### Chapter-1 scene frontier

*Status:* resolved, with a verdict per scene (evidence `capture`: a test over all scenes made from
disc data, plus the saved states). The five scenes that seemed to have no exit do have one; see
[the Uru Mais and jouine exits](#the-uru-mais-chain-and-jouine-exits)

The scenes of chapter 1 are those that can be reached from `town01` by following each scene's own
decoded `0x3F` destinations. There are 27, and only one door leads out of the kingdom
(`jiji -> map02`). The set contains all of the Drake kingdom past the Ravine: the bosses, the four
levels of Drake Castle and the Uru Mais rooms. In the engine all 27 load their assets, parse their
MAN, enter in `Field` / `WorldMap`, finish their entry script, have a door, and can be left with
the pad alone.

- Only `0x3F` doors are followed. Scenes that are reached by a `0x3E` warp, which selects a scene
  type and not a name, are not in the set.
- `urudre2` can be left only when op `0x45` CAMERA APPLY is decoded correctly ([falsified
  reading](../../re-do-not-re-walk/field-scripts.md#field-vm-op-0x45-sub-0xc0-returns-the-operand-s16-as-the-next-pc)).

Three decoders look for doors in the same MAN: a strict walk through each partition, a pass over
the table of destinations that can recover from errors, and a join from the `.MAP` gate-1 trigger
to the partition-2 record to the `0x3F`.

| Kind of door | Scenes | Which decoders find it |
|---|---|---|
| op, table and walk-on trigger | 22 of 27 | all three decoders |
| op after pages of text, trigger in the `.PCH` file | `uru`, `urudre1`, `urudre2`, `urudre3` | all three, with the trigger from the `.PCH`; the strict walk gets past the kilobytes of `0x1F` text before the `0x3F` because it takes a text segment as one step |
| video, trigger in the `.PCH` file | `jouine` | none has a `0x3F`; the exit is `4C E2 08` (FMV 8 -> `town0e`), in the table of videos |

The test itself has limits that made the last two kinds look like scenes without an exit:

- It tries at most 48 different gate-1 tiles. `uru` has 118, with the exit at positions 63..66,
  and `urudre2` has 186.
- It waits 24 ticks after each step. That is too short for a record with more than 300 frames of
  waits or, in `jouine`, a boss cutscene of 6.8 KB.
- The join over `.MAP` gate-1 triggers covers only half of them. These exits are in the scene's
  `.PCH` file, which `FUN_801D5630` reads when the `.MAP` has no entry.

On a **first visit**, a record in `izumi` with a C1 condition moves the player about thirty tiles
while no button is pressed. A driven test there therefore cannot be told apart from a run without
input. On a second visit the player walks normally. The movement code is not at fault.

Test: `crates/parity/tests/chapter1_frontier_ladder.rs`. Nine of the scenes were also compared
with main RAM from saved states, and all nine can be entered in the engine.

### The Uru Mais chain and jouine exits

*Status:* resolved, evidence `disassembly` + `capture` (the `uru` exit was used in a live run).

All five scenes have a walk-on exit. The trigger tiles are in the scene's `.PCH` file
([`scene-v12-table.md`](../../../formats/scene-v12-table.md)) and not in its `.MAP`; only
`urudre2` has them in both.

| Scene | Exit record | Gate-1 tiles | Last op (MAN offset) | Destination |
|---|---|---|---|---|
| `uru` | `P2[42]` | `(36..39, 5)`, `.PCH` rows 23..26 | `0x3F` at `0x0D4B7` | `MAP03` `(0x24, 0x46)` |
| `uru` | `P2[37]` (`C2 = [0x36F]`) | `(37..39, 44)` | `4C E2 07` at `0x0CB11` | `uru2` via FMV 7 |
| `urudre1` | `P2[2]` | `(35..37, 22..24)` | `0x3F` at `0x01804` | `uru` `(0x40, 0x40)` |
| `urudre2` | `P2[9]` | `(26, 14)` + `(24, 13)` | `0x3F` at `0x01D78` | `map01` `(0x26, 0x51)` |
| `urudre3` | `P2[0]` | `(51, 90)` | `0x3F` at `0x02461` | `uru` `(0x40, 0x40)` |
| `jouine` | `P2[16]` | `(17, 17..19)`, `.PCH` rows 3..5 | `4C E2 08` at `0x03E90` | `town0e` via FMV 8 |

- `uru` also has three entrances to dreams (`P2[29]` -> `urudre1`, `P2[33]` -> `urudre2`, `P2[31]`
  -> `urudre3`), all only in the `.PCH` and without a condition.
- The four `0x3F` records end in the same bytes: `B1 F8 13` (set flag 19), `34 05 FF FF FF 41 00`
  (fade to white), the `0x3F`, and then `26 FF FF` / `21` / `26 FE FF`, which waits forever.
- `jouine`'s exit is a video from [`str-fmv-table.md`](../../../formats/str-fmv-table.md)
  (`0689_jouine` -> `fmv_id 8` -> `MV6.STR` -> `town0e`, door `0x2E5`), which the engine handles
  in `fmv_post_play_handoff`. It cannot be tested with the pad from the saved state, which is
  already inside `P2[16]` in the fight against the evolved Cort.
- **Live check.** From `uru_field_run` (tile `(38, 6)`), walking toward `(38, 5)` calls
  `FUN_8003BDE0(36, 5, 42, 1)` and then `FUN_8001FD44("MAP03")` with `ra = 0x801DEB1C` (the field
  VM's `0x3F`); probe `scripts/pcsx-redux/autorun_uru_exit_probe.lua`. The row `(36, 5, 42, 1)` is
  only in the `.PCH`; `uru`'s `.MAP` gate-1 records are `[1, 3, 43]`.
- **Ruled out** in all five: a `0x3E` door warp with `op0 >= 100`, a `0x4C` menu warp, and a
  kind-0 teleport row in the `.PCH`. The motion VM has no op that changes the scene.
- Not explained: `urudre2` returns to `map01` (Drake), while `uru` leads to `MAP03` (Karisto).

This is described in full in
[`world-map.md`](../../../subsystems/world-map/hub-sweep.md#uru-mais-and-jouine-exits-carried-by-the-pch-sidecar).

### The upper-case destination fold

*Status:* resolved, evidence `disassembly`

Upper and lower case make no difference in a `0x3F` destination name, because the name is used to
open a file in an ISO 9660 file system, whose names are upper case.

- `FUN_8001FD44` copies the operand to `0x80084548` with `strcpy`. The field asset loader
  `FUN_8001F7C0` (`0x8001F7E8..0x8001F88C`) appends it with `strcat` to make
  `DATA\FIELD\<name>.MAP` for `FUN_8003E6BC` -> `FUN_800608F0`, which opens the file.
- More than 40 different upper-case names occur in the 99 scene MANs (`MAP01/02/03`, `KOR*`,
  `DREAM`, `RETOCK*`, `ROPEWAY`, `NILBOA`, the `ED*` ending scenes), and each is a CDNAME label.
  The disc has **no** `0x3F` name in mixed case.
- `legaia_scene_formats::field_disasm::clean_scene_name` accepts a name of 3..=12 letters and
  digits that is all in one case, and converts it to lower case. With this, 68 scenes can be
  reached from `town01`, with 20 doors between kingdoms.

### The count-5 asset tables

*Status:* resolved, evidence `disassembly` + `capture`

Retail does not limit the number of descriptors. `FUN_80020224` reads `+0x00` (`lw s3,0x0(s4)` at
`0x80020288`) and loops that many times. The only exit is `slt v0,s1,s3` / `bne` at
`0x800202C0..0x800202C4`, and each iteration reads the pair at `+0x08` / `+0x0C` with a stride of
8 bytes. The table can be recognized by descriptor 0, whose data starts at `8 + count * 8` (`0x30`
for count 5).

- The five are `(TimList, Man, Move, Anm, Flag(0x14))`, the usual seven without `Tmd` and `Vdf`.
- Of all PROT entries that can be read as this table, 1 / 2 / 10 / 4 / 8 / 80 have counts 1 / 3 /
  4 / 5 / 6 / 7. Among those below 6, only two have a MAN.
- The detector accepts `count >= 4` if there is a type-3 descriptor. This changes exactly
  those two entries.

This is described in full in [`scene-bundles.md`](../../../formats/scene-bundles.md).

### The ledge-hop lock leak

*Status:* resolved (an engine error, fixed), evidence `disassembly` + `capture`

`start_field_ledge_hop` sets `0x0008_0000` in the player's `move_state.flags` (in retail
`0x801D25A8..0x801D25B8`, on the player context's `+0x10`), and only the end of the hop clears it.
When the scene changed during a hop, the hop was removed without reaching its end, and movement
was refused in every later scene. Retail cannot get into this state, because its hop always ends
before the scene changes.

- To reproduce it, visit the reachable scenes in one run. `tower` starts a hop and ends at tile
  `(0, 0)`, and in all 28 scenes after it the flag is set and the player does not move, although
  each works on a fresh start.
- The fix is in `SceneHost::enter_field_scene`, which removes the hop and the lock together.

<a id="field-map-prot-resolution---define--2-universal"></a>

### Field `.MAP` PROT resolution

*Status:* resolved (confirmed for every scene; the engine's lookup was corrected)

The `.MAP` of **every** field scene is the **first entry** of its block on the disc, extraction
index `define - 2`, because CDNAME numbers are raw TOC indices and are 2 higher than the
extraction index ([cdname.md](../../../formats/cdname.md#numbering-space)). `Scene::load` converts
its range to retail's numbering, so `Scene::field_map_index` is the first entry of the block, and
`walk_field_map_index` is another name for it.

- **Check** (`crates/engine-shell/examples/field_grid_census.rs`): the live field buffer of each
  save (scratchpad `_DAT_1f8003ec` -> `+0x4000` grid) was compared with the possible entries.
  `keikoku` states equal PROT 0109 (`define 111 - 2`) with no difference, while 0118 differs in
  3855 bytes. `koin3` equals 0559 exactly (0568 differs in 531). `town01` states equal 0010, which
  is the same as 0001.
- **A wrong candidate.** Without the shift by two, the first `0x12000` entry in the range is the
  *next* scene's map; this is true for every block on the disc. The extractor's file names have
  the same shift and attribute a map to the end of the previous block.
- **Object grid** (`+0x8000`, used by `Scene::field_object_placements` / `field_terrain_tiles`):
  the states of `town01` / `town0c` / `keikoku` / `koin3` differ from the chosen entry in 0..96
  bytes (opened chests and objects switched by scripts) and in thousands from every other
  candidate. Test: `parity/tests/field_map_object_grid_live.rs`, which needs the disc and the
  saves.
- `town0c`'s `.MAP` is PROT 0019, byte-identical to `town01`'s (0001 / 0010). PROT 0028 is
  `izumi`'s (`define 30 - 2`) and not `town0c`'s.
- **The size can support the lookup, but not replace it.** 111 entries are exactly `0x12000` bytes
  long, and only 101 are maps. Five of the other ten are inside named scene blocks (`dolk+5`,
  `dolk2+5`, `taiku+9`, `taiku+10`, `rugi+7`) and are `scene_tmd_stream` entries (`[u32 size]`,
  then the `0x80000002` TMD magic), so a search by size within a block can return a mesh stream.

This is described in full in
[`field-map.md`](../../../formats/field-map.md#the-footprint-is-necessary-not-sufficient).

### game_mode 0x03 = field/town gameplay

*Status:* resolved

`_DAT_8007B83C = 0x03` is the mode in which the player walks in a town or field. The pause menu
opened there runs in mode `0x17` (23, one of the two CARD modes).

- **Captures.** `v0_1_pre_battle_tetsu` (Vahn walking in Rim Elm / `town01`) and the movement code
  observed on `map03` both have `0x03`. All six states with the menu open (equipment / status /
  options, field `map01` and town `town01`) have `0x17`.
- **Table of modes.**
  [`legaia_game_tables::mode_table`](../../../../crates/game-tables/src/mode_table.rs) reads the
  handler, parameter and name per index from the disc (`asset mode-table`; test with a disc
  `mode_table_real`). Field and town are modes 2 / 3, MAIN. `MAPDSIP` (12 / 13) is the **world
  map** and not the field. 12 of the 14 modes that run every frame share the handler `0x80025EEC`;
  only mode 13 (world map) and mode 23 (memory card) have their own.
- **Next mode.** Retail's `+0x0A` field is `ModeEntry::next_mode`: `-1` means that the mode
  manages itself, `0` that it falls back to mode 0. The word `0xFFFF0000` is `-1` above a zero low
  half and has no special meaning.
- **Port.** `legaia_engine_mode::mode::GameMode::scene_mode()` maps
  `MainMode (3) -> SceneMode::Field`. `legaia_engine_mode::mode` uses `SceneMode::Field` for both
  2 and 3 (an INIT mode has its successor's scene mode, as in the Mapdisp / Battle / Str pairs)
  and `SceneMode::Menu` for the CARD pair. `BootSession` runs the field menu without a window
  (`open_field_menu`, or Start in `tick`), and the window host draws its screens over the same
  session.
- **Tests.** `mode_trace_e3` and `v0_1_playthrough` bring the engine into the field
  (`enter_field_live`) and reach the `0x03` of retail's snapshot. `mode_trace_e3` opens the menu
  with a scripted Start and checks the scene mode, the active scene and the engine's
  `game_mode = 0x17`. `mode_table_reconcile` compares the name, parameter and next mode with the
  disc.

This is described in full in
[`boot.md`](../../../subsystems/boot.md#full-handler-map-recovered-from-the-disc).

### Engine VRAM byte-exactness for town01

*Status:* resolved (main source); a small part remains

VRAM cannot be equal byte for byte in a single snapshot. About 40% of the texture area changes at
run time or is left over from earlier scenes, and two captures of `town01` differ in about 40%.
The test `vram_oracle_e1` therefore compares only the **static words**, those that are the same in
all captures of a scene, without the CLUTs of NPCs and characters. With every TIM uploaded at
scene load (`BuildOptions.upload_all_tims`), `town01` is byte-exact on every static pixel that the
engine uploads.

- **TIMs of extraction 0874 §2** (retail `player_data` / `player.lzs` §2, the textures of the
  field characters; `etim.dat` is extraction 0870, another file): 4bpp pages at `fb(320/384,256)`
  and others, present in the field and byte-exact over 256 rows. The engine uploads them on field
  entry (`scene::upload_effect_textures_into_vram`), and only the images, since retail uploads
  their CLUTs at the start of a battle.
- **The atlas of menu glyphs (`PROT.DAT[0x11218]`) is loaded at boot.** Its image page and CLUT
  strip equal the disc in every state, including the title. The `(960,400)` 60x24 rectangle
  belongs to the **next TIM of the bundle** (`PROT.DAT[0x19438]`), which retail uploads later and
  which covers that part of the atlas. Uploading the whole system-UI bundle in disc order gives
  retail's result; see [CLUT row 510
  population](#clut-row-510-population-boot-resident-system-ui-strip-band).
- **What remains,** `x=896..1024, y=256` (about 12k words): (a) the system-UI area from boot (the
  `(960,256)` atlas page and the TIMs over it; static disc bytes), and (b) the textures of
  characters and party that battle code uploads, which the field deliberately leaves out, plus
  about 2.5k words of UI.

In two cases words are the same in all captures of a scene and still not static:

- The textures of extraction 0874 §2 **depend on what happened earlier in the game**. Row 271 has
  three changed words in some saves (`(853,271)`: `0xFFFF` words) and the disc bytes (`0x3333`) in
  others, and the first battle effect restores the disc bytes; see [the F-variant
  stamp](#extraction-0874-2-playerlzs-f-variant-pixels---a-one-shot-opening-face-frame-stamp-not-a-menu-writer).
  Inside `scene::effect_texture_image_rects` the test therefore requires a word to be the same in
  all scenes.
- The world map **cycles the palette** in some columns of terrain CLUT rows 506 / 508 / 509, in place. `vram_oracle::WORLD_MAP_CLUT_CYCLE_CELLS` leaves out exactly those columns for world-map
  scenes; row 507 and the other columns are checked.

<a id="world-map-clut-cycling-beyond-the-ocean-head---closed-operand-table--emitter--cadence-all-pinned"></a>

### World-map CLUT cycling

*Status:* closed. A table on the disc describes the animation: **slot 5 of the kingdom bundle**
(type byte `0x06`), 516 bytes with 8 entries, byte-identical in all three kingdoms. The SCUS
routine that draws the actors does the copying, not the script-driven CLUT ops, and the timing
comes from the table's own frame lengths.

Each step was checked byte by byte against live RAM and the disc:

| Step | Routine | What it does |
|---|---|---|
| Loading | `FUN_8001F05C` case 6 | Sets `DAT_8007B7C8` to the decoded slot-5 table. |
| Creation | field-init `FUN_801D6704` | One actor with render mode `0xB` per entry, through `FUN_80024CFC`; the entry's pointer is at `actor+0x4C`, and the counter `actor+0x68` starts at `100`, so the first copy happens at scene entry. |
| Copying | `FUN_8001ADA4` case `0xB` | `acc += DAT_1F800393`; when `acc >= frame.hold`, it copies 16x1 words with `MoveImage` from the frame's source cell to the entry's destination, sets `acc = 0` and goes to the next frame. |

- **Timing** (PCSX-Redux breakpoints on `MoveImage` in all three kingdoms): the intervals are
  always `ceil(hold/dt)*dt` vsyncs. At the overworld's `dt = 3`, hold 8 gives 9, hold 10 gives 12
  and hold 20 gives 21. The counter is therefore set to zero and does not keep a remainder.
- All eight entries copy their first frame on the same vsync at world-map entry and then run
  independently, without drift.
- The cycle of the first ocean colours has 18 steps, `A,B,f0..f7,(f6,f7)x2,f8..f11`. Two more wave
  frames are stored before the `OCEAN_ANIM_FRAME0_HEAD` signature in kingdom slot 0; ocean frame
  12 is never shown.
- Addresses checked in the listing: the loop that creates the actors `0x801D6C8C..0x801D6CD4`, the
  start values in `FUN_80024CFC` (`0x80024D58..0x80024D64`) and the copy `0x8001B664..0x8001B700`.
- The script-driven CLUT ops of the field overlay (`FUN_801E4C58` / `FUN_801E4794`) do not do
  this. They make only the **single copies and fades in row 498** (`map01`'s eight `4C 61` ops;
  `scene_clut_cell_fx`, test with a disc `map01_clut_fx_disc`). While the overworld is idle, row
  498 is the *source* for the `(32,508)` / `(48,500)` entries. The "mirror" in row 508, only in
  `map01`, is slot-5 entry 6, which copies the cells that the script has put in row 498.
- Row 506, columns 32..47, is written completely by slot-5 entries 3 / 4 from the strips in rows
  503 / 502. These are bytes from the disc, and no colours are computed at run time.
- The destination cells are literal u16s in the table, not `park row + 8`.
- **Port.** The engine reads the table directly (`ClutWalkAnim` on both play hosts;
  `vram_oracle::WORLD_MAP_CLUT_CYCLE_CELLS` is its set of destination cells). The source strips
  are raw CLUT-block records and not TIMs, so the normal texture upload of the scene does not
  include them. The `map02` / `map03` bundles have only rows `{501, 503, 505}`, and retail relies
  on the strips that `map01` left in VRAM. The engine does the same by uploading the identical
  ones from Drake.

This is described in full in [`world-map.md`](../../../subsystems/world-map.md) "Ocean animation";
the parser is `legaia_scene_formats::clut_walk`.

<a id="init_data-ui-tile-pages---journey-dependent-residency-resolved-map03-texture-column-resolved---not-uploaded-premise-falsified"></a>

### `init_data` UI-tile pages and the `map03` texture column

*Status:* resolved. The pages are never uploaded, and in `keikoku` the difference came from content
that other scenes leave in VRAM.
For `map03`, the claim "engine fails to upload PROT 0392" is **falsified**: the engine does write
the real terrain.

Extraction entry 0 (the name `init_data` resolves to it) has two UI-tile TIMs of 64 words x 256 at
`(704, 0)` / `(704, 256)`. Retail never uploads them: the boot reads the entry into a buffer
nothing reads back ([the loader](../../../subsystems/boot.md#the-loader-fun_801cecd0)). No save state
of the library holds one distinctive row of either page, where the same comparison finds the boot
system UI's font and menu atlas in every state it was run on. What is in those rectangles **depends on the scenes
visited before**.

- After the overworld, parts of the rectangle contain textures of the kingdom bundle. Every state
  from the Drake part of the game (`keikoku`, the field-menu states) has the same kingdom bytes at
  `(704, 256)`.
- In towns this is not visible, because their own TIM overwrites the area. `keikoku` has no such
  TIM.

The `map03` terrain rectangle is `map03`'s own, and the engine writes it.

- `asset tim-scan`: PROT 0392 uploads 8 real 4bpp TIMs to `x=576..640, y=320..448`. The 96x96 4bpp
  TIM at `fbx=576 fby=320` (PROT 0392, `lzs0_off 0x03BDEC`) equals retail's VRAM at `(576,320)` in
  2304 / 2304 halfwords.
- Measured directly, `map03` uploads 58 TIMs, and the region `576..640 x 320..448` has 7945 real
  terrain texels, with 37 single `0x3332` cells among them and no hole.
- PROT 0392 slot 0 is byte-identical to 0391 slot 0, which the engine uploads (it skips identical
  kingdom bundles in `crates/engine-scene/src/scene_resources.rs`), so uploading 0392 too would
  write the same bytes to the same cells.
- Limit of the evidence: this measures what the engine uploads. It is not a comparison of the
  whole VRAM, because no saved state has `map03` loaded as the world map.

<a id="clut-row-510-population-boot-resident-system-ui-strip-band"></a>

### Contents of CLUT row 510

*Status:* resolved (source, the way of uploading and its presence in retail are confirmed; the
engine uploads the bundle through `legaia_ui_formats::system_ui_bundle`). Only the exact place in
the boot code that loads it is still open.

CLUT rows 510 / 511 contain **CLUT strips of the system-UI TIM bundle, which is loaded at boot**,
so the primitives that use them have valid textures in retail. These are slots 21 / 26 / 74 of
`town01`'s environment pack and slots 50 / 51 / 63 of `rikuroa`'s, with CBA `(64, 510)` and
texpage `(960, 256)` 4bpp. No TIM of a scene uploads row 510.

- **Source.** The `prot::timpack` at **raw PROT TOC entry 0** (LBA words `toc[0]=3` / `toc[1]=55`,
  before `init_data`'s 121). It is indexed, but lies just below the entries that the extractor
  numbers; CDNAME's `#define init_data 0` names this block. A second pack with a single TIM is at
  raw entry 1.
- **How it is uploaded.** `FUN_800198E0` uploads the CLUT block of every TIM as a strip `w*h x 1`
  at its declared origin (`ghidra/scripts/funcs/800198e0.txt`). The atlas at `PROT.DAT[0x11218]`
  (CLUT `(0,510,16,16)`, image `(960,256)` 64x256) becomes the 256-entry strip on row 510
  `x=0..255`. The UI TIM at `0x19438` adds `x=256..319`, and three more TIMs of the bundle fill
  row 511 `x=0..319`.
- **When it is present.** In mednafen states from every part of the game (`title_screen_new_game`,
  `new_game_cutscene_intro_a`, `v0_1_pre_battle_tetsu`, `keikoku_chest_pre`, `mei_house_inside`,
  `sebucus_overworld_resident`, `v0_1_battle_start_tetsu`) the strips in rows 510 / 511 equal the
  CLUT data on the disc (256/256 + 64/64 + 256/256 + 48/48 + 16/16 halfwords per strip). The
  `(960,256)` image page equals the disc TIM on every row that no later TIM of the bundle covers.
- **Single rows.** Uploading the bundle in disc order (images at their rectangles, CLUTs as
  strips) gives all of retail's `(960, 256..511)`. The six rows of 64 words at `y=456..458` /
  `460..462` are separate members of the pack that replace one row each: members 10..15 of raw
  entry 0, at `PROT.DAT 0x1A018..0x1AA7C`, with a `[u32, u32]` start and a block like a TIM's,
  `[u32 bnum][u16 x,y,w,h]`, for `(960, y, 256, 1)`. They equal live captures byte for byte
  (`RowPatch` in `legaia_ui_formats::system_ui_bundle`).
- **What the primitives show.** CBA `(64,510)` is entries 64..79 of the atlas strip. The UVs (u
  `0..2`, v `240..242`) are on a patch of one mid-grey, so the result is a flat colour drawn as a
  texture.
- **Ruled out:** loading with the scene or a separate upload at run time (it is present before the
  title screen), and a wrong reading of the CBA: `x=(cba&0x3F)*16, y=(cba>>6)&0x1FF` is correct.
- **Still open:** which boot routine reads raw TOC entries 0 / 1 (a `byindex`-style read) and passes the pack to
  `FUN_800198E0`. A write watch on the row-510 upload from a cold boot
  (`scripts/pcsx-redux/autorun_town01_vram_upload_census.lua`) would show it.

This is described in full in
[`npc-palette.md`](../../../formats/npc-palette.md#boot-resident-strip-band-rows-510511).

### Scene-transition (`0x3F` door) destination indexing

*Status:* resolved

A field scene leads to another through the field-VM op **`0x3F`, which contains the name of the
destination scene**. The op is found through the partition-2 table of its record and never through
an absolute address.

- **Trace** (`autorun_door_dispatch_trace.lua` on `drake_castle_to_worldmap`): the `0x3F` ops are
  in partition-2 MAN records, which the game finds through the partition's table of offsets. It
  sets the start of the bytecode to `man_base + data_region + partition2[slot]` and runs the
  record from there (`a0 - man_base == data_region + partition2[0]` exactly).
- The op's `index` field is only the scene id that is passed to the warp (`FUN_8001FD44`).
- **Count** (clean walk over the partitions): 445 destination ops in 86 scenes, 414 of them in
  partition 2, and no op with an absolute address at or after any of them.
- **What this allows.** A destination name can safely be replaced by a longer or shorter one. The
  partition table, the section offsets, the jumps inside the record and the descriptor's size have
  to be corrected. `legaia_scene_formats::man_edit` does this, and the door randomizer uses it
  ([`man-relocation.md`](../../../formats/man-relocation.md)).
- **The `0x3E` door warp** (7-id `map_id`) is entirely in SCUS: `FUN_80025980` (entry of mode 24,
  OTHER INIT) and `FUN_80026018` (exit). It has no destination name; the sub-id selects a minigame
  overlay (extraction PROT 972..977, 980 through `param + 0x37F`). It saves and later restores the
  name of the *current* scene (`0x80084548` <-> `0x8007BAE8`, plus `_DAT_80084540` <->
  `0x8007BAC4`), so that the exit returns to mode 2 in the original scene. Addresses: the copy of
  eight bytes `0x800259B4`, the scene number `0x800259BC` / `0x800259FC`, the loader call
  `0x80025A1C..0x80025A30`.

This is described in full in
[`script-vm.md § 0x3E warp`](../../../subsystems/script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp).

<a id="extraction-0874-2-playerlzs-f-variant-pixels---a-one-shot-opening-face-frame-stamp-not-a-menu-writer"></a>

### Face-frame pixels of PROT 0874 section 2 (`player.lzs`)

*Status:* resolved; the event that writes them is known

Three halfwords in the textures of the field characters differ from the disc in many saves. The
opening cutscene in Rim Elm writes them, once per game, with a field-VM `MoveImage` op.

- **The words.** `(853,271)` `3333 -> ffff`, `(856,271)` `3333 -> fff3`, `(857,271)`
  `1e33 -> 1e3f`: row 271, columns 1 / 4 / 5 of Noa's strip (TIM 2 at `(852,256)` 20x128; rows 271
  / 273 are its rows 15 / 17).
- **Where the op is.** `town01` MAN `P2[3]` (`★ＯＰ`, the record of the Rim Elm opening, with flag
  `0x225` as its C1 condition), body `+0x392` / `+0x3A0`. After the white flash and a wait of 60
  frames it writes the cell with Noa's face: `MoveImage (852,336,6,16) -> (852,268)` and
  `(852,368,4,8) -> (853,284)`.
- **The op.** `4C 60`, a MoveImage with literal operands `[4C 60 src_x src_y w h dst_x dst_y]`,
  six unaligned u16s read through `FUN_8003CE9C`. Its code is `0x801E1B28..0x801E1B90`, with
  `jal FUN_80058490` at `0x801E1B84`.
- **On the disc.** MAN offsets `0x735A` / `0x7368` (PROT 0004 §1, LZS at container `0x25BEB`). A
  scan for aligned values does not find the operands.
- **Live check.** At `ra = 0x801E1B8C` the copy gives the area of the later save byte for byte
  (`autorun_s2s3_atlas_stamp.lua`). The other face frame differs from the one loaded at boot in
  exactly these three halfwords.
- **How long it lasts.** The `0x225` condition is true once per game, so every save after the
  opening has the changed words. The first battle effect uploads the texture again and restores
  the disc bytes. A freshly booted game does not have them: at the title screen the area is zero,
  and entering the field in mode 2 uploads the disc bytes.
- **Not the pause menu** (evidence `capture`, exhaustive). Every DMA2 transfer was searched for
  `A0/80/E3/E4/E5` packets, and direct GP0 writes were watched. A complete visit to the pause menu
  transfers no image, and the area is the same before and after. In 49 saved states, plain field
  saves have the changed words although no menu was ever opened, while `s1` / `s2` have the disc
  bytes; the change happens inside the `town01` opening (s2 -> s3).
- **Not a texture stopped in the middle of scrolling.** The three words equal the disc words at
  `(x,273)` only by chance: Noa's strip is not the same when shifted, so a rotation by two rows
  would move dozens of rows. The code that starts scrolling (move-VM op `0x1E`, body `0x80023694`;
  the similar op `0x45`) and dispatch 4 of `FUN_80021DF4` never run in a complete replay s2 -> s3,
  and the change still happens (`autorun_s2s3_scroll_installer.lua`).

This is described in full in
[character-mesh.md](../../../formats/character-mesh.md#runtime-scroll-cell-residue-why-a-live-vram-dump-can-differ-from-the-tim).

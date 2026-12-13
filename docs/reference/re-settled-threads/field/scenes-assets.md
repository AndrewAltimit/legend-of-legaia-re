# Settled threads: Field - Scene loading, assets and destinations

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [field area's pages](../field.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

How a scene's map, MAN, bundle and textures are found and loaded, door destinations, the chapter-1 frontier and VRAM residency.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Chapter-1 scene frontier](#chapter-1-scene-frontier)
- [The Uru Mais chain and jouine exits](#the-uru-mais-chain-and-jouine-exits)
- [The upper-case destination fold](#the-upper-case-destination-fold)
- [The count-5 asset tables](#the-count-5-asset-tables)
- [The ledge-hop lock leak](#the-ledge-hop-lock-leak)
- [Field `.MAP` PROT resolution - `define − 2`, universal](#field-map-prot-resolution---define--2-universal)
- [game_mode 0x03 = field/town gameplay](#game_mode-0x03--fieldtown-gameplay)
- [Engine VRAM byte-exactness for town01](#engine-vram-byte-exactness-for-town01)
- [World-map CLUT cycling beyond the ocean head - CLOSED (operand table + emitter + cadence all pinned)](#world-map-clut-cycling-beyond-the-ocean-head---closed-operand-table--emitter--cadence-all-pinned)
- [`init_data` UI-tile pages - journey-dependent residency (resolved); map03 texture column (resolved - "not uploaded" premise falsified)](#init_data-ui-tile-pages---journey-dependent-residency-resolved-map03-texture-column-resolved---not-uploaded-premise-falsified)
- [CLUT row 510 population (boot-resident system-UI strip band)](#clut-row-510-population-boot-resident-system-ui-strip-band)
- [Scene-transition (`0x3F` door) destination indexing](#scene-transition-0x3f-door-destination-indexing)
- [Extraction-0874 §2 (`player.lzs`) F-variant pixels - a one-shot opening face-frame stamp, not a menu writer](#extraction-0874-2-playerlzs-f-variant-pixels---a-one-shot-opening-face-frame-stamp-not-a-menu-writer)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| town0e's morph-record installer | resolved (partition-1 placement 29) | `disassembly` | The install is the ordinary `0x34` sub-3 arg 0 (stager record 1), carried by **partition-1 placement 29** - a full placed actor with dialogue - as that record's second instruction, ahead of its `SysFlag.Test 0x1A` park/seat branch. A census keyed on script *shape* misses it; the entry-slice rule in the next row finds it. The pre-run loop (`0x8003B8BC..0x8003B8EC`) covers every placement `1..count-1` unfiltered, gated on a MAN having been dispatched in the load (`0x801D6D98` tests the MAN arm's `ori s4,s4,4`), which town0e's bundle carries. [details](../../../subsystems/field-ambient-fx.md#town0es-installer-is-a-placed-actor-not-an-effect-actor) |
| Scene bundle type-7 slot content (VDF) | resolved | `disassembly` | The scene's vertex-morph delta pack (61 bundles populated; jou = 17 sub-entries), installed at `DAT_8007B7DC` by dispatcher case 7 (`0x8001F440`), each sub-entry appended to the pointer table `0x80083E58` by `FUN_8001FBCC` (loop `0x8001F484..A8`), which the morph stager `FUN_8001C604` indexes (`0x8001C6DC..F0`). Parser `legaia_scene_formats::scene_vdf`; format in [`field-ambient-fx.md`](../../../subsystems/field-ambient-fx.md#mechanism-3---strip-cycling-and-vertex-morphs). |
| VDF morph render substitution - what draws the staged vertices, and what arms the lanes | resolved | `disassembly` | Per drawn group of a part whose flags carry op-`0x0A`'s bit `0x1000`, `FUN_8001ADA4` (`0x8001B424..`) calls `FUN_8001C604` (scratch copy + weighted-delta blend + group vertex-pointer retarget) and restores the pointer after the draw. Arming = op-`0x0A` **mesh** stager parts in the ambient tree (`pack slot = model_sel - 5`; rikuroa 69/70 behind flags `0x281`/`0x282`, town0e 10/11, jagaroom 20/21); weights ramp via `FUN_80020740` steered by op-`0x32` envelope flags. jou arms nothing at entry (cutscene op `0x1F` only). Ported to all three render surfaces; details in [`field-ambient-fx.md`](../../../subsystems/field-ambient-fx.md#the-vdf-vertex-morph-chain). |
| game_mode 0x03 = field/town gameplay | resolved | `capture` | [details ↓](#game_mode-0x03--fieldtown-gameplay) |
| Scene prescript: field-VM event scripts vs move-VM stagers (dual consumer) | resolved | `capture` | **Single consumer.** The op-`0x34` sub-3 operand census across every scene MAN shows every prescript record is a **move-VM stager**: partition-1 effect-actor records stage the ambience on entry (record 0 = the master ambient record in 62 scenes), partition-2 cutscene timelines install the per-shot ids. Id space = record index (the RAM `[u16 count][u16 offsets]` relocation at `_DAT_8007b8d0`, live-pinned vs the file bundle). No retail path runs a prescript record through the field VM. See [scene-bundles](../../../formats/scene-bundles.md) § consumer census. |
| Engine VRAM byte-exactness for town01 | resolved (major source); minor residue | `capture` | [details ↓](#engine-vram-byte-exactness-for-town01) |
| CLUT row 510 population (env meshes' `(64,510)` CBA) | resolved (boot-resident system-UI strip band); residue = the exact boot walker call site | `capture` | [details ↓](#clut-row-510-population-boot-resident-system-ui-strip-band) |
| Scene-transition (`0x3F` door) destination indexing | resolved | `capture` | [details ↓](#scene-transition-0x3f-door-destination-indexing) |
| Overworld story-conditional destination (`dolk`→`dolk2`) | resolved (mechanism + engine port) | `capture` | Beyond the record-level C1/C2 gate, an entrance record can switch its `0x3F` target by an in-record op-`0x70` `SysFlag.Test`. `map01`'s dungeon entrance (`P2[1]`/`P2[2]`) branches on flag `0x142`: clear → `dolk` (pre-boss), set → `dolk2` (post-boss), same trigger + arrival tile - so `dolk2` is not reached from a dungeon interior. `overworld_portal_sites` decodes the conditional `0x3F` pair (`ConditionalDest`); the seeder resolves via `World::system_flag_test` (`chapter1_boss_spine_oracle` Part D). The `0x142` setter is rikuroa's streaming-carrier script records. See [world-map.md](../../../subsystems/world-map.md). |
| Field `.MAP` PROT resolution - which entry holds a scene's map | resolved (census-pinned) | `capture` | [details ↓](#field-map-prot-resolution---define--2-universal) |
| World-map CLUT cycling beyond the ocean head | closed (operand table + emitter + cadence pinned) | `capture` | [details ↓](#world-map-clut-cycling-beyond-the-ocean-head---closed-operand-table--emitter--cadence-all-pinned) |
| `init_data` UI-tile page residency; the map03 terrain column | resolved (both premises falsified) | `capture` | [details ↓](#init_data-ui-tile-pages---journey-dependent-residency-resolved-map03-texture-column-resolved---not-uploaded-premise-falsified) |
| Extraction-0874 §2 (`player.lzs`) F-variant pixels | resolved - installing event named | `capture` + `disassembly` | [details ↓](#extraction-0874-2-playerlzs-f-variant-pixels---a-one-shot-opening-face-frame-stamp-not-a-menu-writer) |
| Which chapter-1 scenes the engine can load, script, walk and leave | resolved as a per-scene verdict; four of the five late "one-way" rooms leave in-engine | `capture` | [details ↓](#chapter-1-scene-frontier) |
| How a player leaves the Uru Mais chain (`uru`, `urudre1..3`) and `jouine` | resolved (all five have walk-on exits carried by the scene's `.PCH` trigger sidecar) | `disassembly` + `capture` | [details ↓](#the-uru-mais-chain-and-jouine-exits) |
| Why did the port drop roughly half the disc's `0x3F` destinations? | resolved (the clean-label gate was lower-case-only; retail never compares the operand against a name table) | `disassembly` | [details ↓](#the-upper-case-destination-fold) |
| Why do `bubu1` and `edbubu` resolve no MAN? | resolved (both ship a `count = 5` asset table; the detector bounded `count` to 6 or 7) | `disassembly` + `capture` | [details ↓](#the-count-5-asset-tables) |
| Why did 28 scenes of the frontier closure become unwalkable at once? | resolved (a scene change mid-ledge-hop leaked the hop's one-way steering lock - an engine bug, fixed) | `disassembly` + `capture` | [details ↓](#the-ledge-hop-lock-leak) |
| What is the `scene_asset_table` header's `+0x04` word? | resolved (sum of the descriptors' decompressed sizes; never read) | `disassembly` | Equals `Σ descriptor.size` in all 105 containers of the family on the disc and exceeds the carrying entry in every one; `FUN_80020224` reads `+0x00` (`lw s3,0x0(s4)` at `0x80020288`) and steps descriptors from `+0x08`, and a corpus sweep for loads off `*(0x8007B85C)` finds offset `0` only. |
| How does a scene bundle reach `_DAT_8007B85C`? | resolved (whole-sector block copy) | `disassembly` | `FUN_8003D26C(*(0x8007B85C), *(0x8007B8C4), sectors << 6)` at `0x801D6918` (32 B per iteration = `sectors * 0x800`), into the `0x62C00` arena `FUN_8001E1B4` allocates at `0x8001E28C`. |
| What consumes the "field-pack" entries? | resolved (the scene texture pack at block `+4`) | `disassembly` | `FUN_800255B8` builds the path by mode (`tim.dat` `0x0A`, `move.mdt` `0x0F`, `<scene>.pac` `0x14`) and loads into `*(0x8007B85C)`; `FUN_8002541C` walks a bare pack into `FUN_800198E0` (mode `0x0A`) or the chunk chain into `FUN_8001F05C` (mode `0x14`). Not a format of its own - see [`field-pack.md`](../../../formats/field-pack.md). |
| What do the asset-table `Flag(0x0A / 0x0F / 0x14)` descriptors do? | resolved (they are the streamed-file loader's mode argument) | `disassembly` | `FUN_8001F05C` returns `(case << 8)` for those types (`0x8001F574` / `0x8001F60C` / `0x8001F658`), `FUN_80020224` ORs the returns, and `0x801D6BF8` shifts right by 8 before `jal FUN_8002541C`. Corpus: 28 blocks `Flag(0x14)` carry a DATA_FIELD stream at `+4`, 4 `Flag(0x0A)` a bare pack, 64 without a flag a pochi filler. |
| Which prescript copy does `FUN_800252EC` install from - the sister entry or the `.PCH` `+0x800` copy? | resolved (the next PROT entry, through the `efect.dat` window; there is no split) | `disassembly` | `FUN_800252EC` reads its `[count][offsets]` table from `_DAT_8007B8D0` (`0x800252F4`), which the field asset loader sets to `*(0x1F8003EC) + 0x12800` at `0x8001F864` - one sector past the `.PCH`, so the `.PCH` window at `+0x12000` is never the source. Writers of `gp+0x5B8`: `0x8001F864`, `0x8001FAC8` (the `bse.dat` battle buffer), `0x801CF018` (0975), `0x801CEEFC` (0977). |
| Is the resident scene-name string an input to the loader? | resolved (no - it is the loader's output) | `capture` | Overwriting `0x8007050C` leaves it reading the replacement for the rest of the run while the game loads the original scene anyway; a capture that reads a scene name out of RAM is reading what the loader said, not what it will do. |
| What does `edbylon` select when the tile query misses? | resolved (nothing selects - the block is **held** from an earlier tile) | `disassembly` + `capture` | The ending-vignette state stands on tile `(94, 43)`, outside the attribute box `[77, 34, 104, 50]`, and all three of the scene's section-3 records are kind `0` with anchors outside it, so no record covers the tile (12,655 of 16,384 tiles select record `#0`). The scene's one `[4C 38]` site (arm `0x801E1048`, `jal 0x801DE3E0` at `0x801E1068`) is the only query, so the block survives from wherever the player last crossed a queried tile; a query run there would miss and install the fixed zone-miss set (`0x801DE408..0x801DE464`). |
| Does retail walk the morph block with one record pitch? | resolved (**three**, and they agree only on a one-record block) | `disassembly` | The spawner's size sum steps `0xC` (`0x801D78D0..0x801D7900`), its rest-pose copy `n_vert * 8` (`0x801D792C..0x801D799C`), and the apply pass `FUN_8002174C` `n_vert * 0x60` (`0x800217B4`, `0x80021860`). Every block the disc ships is one record naming TMD object `0`, so the disagreement is unobservable - a different claim from the pitches being equal. [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#three-record-pitches-over-one-morph-block) |

### Chapter-1 scene frontier

*Status:* resolved as a per-scene verdict (evidence `capture`: a disc-derived ladder plus the capture library); the five scenes that read as sealed are not - see [the Uru Mais and jouine exits](#the-uru-mais-chain-and-jouine-exits)

The chapter-1 reachable set is the BFS closure of `town01` over each scene's own decoded `0x3F`
destinations. It is 27 scenes, it ends at exactly one kingdom boundary (`jiji -> map02`), and it holds
the whole Drake kingdom past the Ravine: the boss chain, the four-deep Drake Castle interior, the Uru
Mais rooms. All 27 load their assets, parse their MAN, enter in `Field` / `WorldMap`, settle their
entry script, carry a door, and can be walked out by pad alone.

- The closure is a reachability partition over `0x3F` only. Scenes reached by the sibling `0x3E` door
  warp (a scene-type selector, not a name) are outside it.
- `urudre2` walks out once op `0x45` CAMERA APPLY is decoded correctly
  ([falsified reading](../../re-do-not-re-walk/field-scripts.md#field-vm-op-0x45-sub-0xc0-returns-the-operand-s16-as-the-next-pc)).

Door shapes, from three decoders over the same MAN (the clean per-partition fall-through walk, the
recovering destination-table pass, and the `.MAP` gate-1 trigger -> partition-2 record -> `0x3F` join):

| Shape | Scenes | What has a door |
|---|---|---|
| op, table and walk-on trigger | 22 of 27 | all three decoders |
| op behind text pages, trigger in the `.PCH` sidecar | `uru`, `urudre1`, `urudre2`, `urudre3` | all three decoders, plus the sidecar for the trigger; the clean walk crosses the inline `0x1F` text kilobytes ahead of the `0x3F` because a text segment is one decoded stride |
| FMV hand-off, trigger in the `.PCH` sidecar | `jouine` | no `0x3F` at all - the exit is `4C E2 08` (FMV 8 -> `town0e`), on the FMV dispatch table |

Probe limits that read as "sealed" on the bottom two rows:

- The walk-on sweep stops at 48 deduped gate-1 tiles; `uru` carries 118 with its exit band at
  positions 63..66, `urudre2` carries 186.
- The 24-tick post-step budget cannot run a record that spends 300+ frames in explicit waits or, for
  `jouine`, a 6.8 KB boss cutscene.
- The `.MAP` gate-1 join is half the join: these exits are carried by the scene's `.PCH` trigger
  sidecar, which the fallback read of `FUN_801D5630` reaches.

On a **first visit** `izumi`'s C1-gated spring record relocates the player about thirty tiles with the
pad released, so a driven probe there cannot beat its own released-pad control; a revisit probe walks
normally. That is a script, not a locomotion defect.

Measured by `crates/parity/tests/chapter1_frontier_ladder.rs`; nine of the closure's scenes are
cross-checked against the capture library's main RAM and all nine enter in-engine.

### The Uru Mais chain and jouine exits

*Status:* resolved - grade `disassembly` + `capture` (the `uru` exit fired live).

All five scenes carry a walk-on exit, and every exit band lives in the scene's `.PCH` sidecar
([`scene-v12-table.md`](../../../formats/scene-v12-table.md)), not its `.MAP`; only `urudre2`'s is doubled
into the `.MAP`.

| Scene | Exit record | Gate-1 band | Tail op (MAN offset) | Destination |
|---|---|---|---|---|
| `uru` | `P2[42]` | `(36..39, 5)`, `.PCH` rows 23..26 | `0x3F` at `0x0D4B7` | `MAP03` `(0x24, 0x46)` |
| `uru` | `P2[37]` (`C2 = [0x36F]`) | `(37..39, 44)` | `4C E2 07` at `0x0CB11` | `uru2` via FMV 7 |
| `urudre1` | `P2[2]` | `(35..37, 22..24)` | `0x3F` at `0x01804` | `uru` `(0x40, 0x40)` |
| `urudre2` | `P2[9]` | `(26, 14)` + `(24, 13)` | `0x3F` at `0x01D78` | `map01` `(0x26, 0x51)` |
| `urudre3` | `P2[0]` | `(51, 90)` | `0x3F` at `0x02461` | `uru` `(0x40, 0x40)` |
| `jouine` | `P2[16]` | `(17, 17..19)`, `.PCH` rows 3..5 | `4C E2 08` at `0x03E90` | `town0e` via FMV 8 |

- `uru` also carries the three dream entrances (`P2[29]` -> `urudre1`, `P2[33]` -> `urudre2`,
  `P2[31]` -> `urudre3`), all `.PCH`-only and ungated.
- The four `0x3F` records share one byte-exact tail: `B1 F8 13` (set flag 19),
  `34 05 FF FF FF 41 00` (white fade), the `0x3F`, then the `26 FF FF` / `21` / `26 FE FF` park pair.
- `jouine`'s exit is the FMV hand-off of [`str-fmv-table.md`](../../../formats/str-fmv-table.md)
  (`0689_jouine` -> `fmv_id 8` -> `MV6.STR` -> `town0e`, door `0x2E5`), mapped by the engine's
  `fmv_post_play_handoff`. It cannot be pad-probed from the catalogued state, which is already inside
  `P2[16]` running the evolved-Cort fight.
- **Live pin.** From `uru_field_run` (tile `(38, 6)`), holding the pad toward `(38, 5)` fires
  `FUN_8003BDE0(36, 5, 42, 1)` and then `FUN_8001FD44("MAP03")` with `ra = 0x801DEB1C` (the field VM's
  `0x3F` arm); probe `scripts/pcsx-redux/autorun_uru_exit_probe.lua`. The row `(36, 5, 42, 1)` exists
  only in the `.PCH`; `uru`'s `.MAP` gate-1 records are `[1, 3, 43]`.
- **Ruled out** in all five: a `0x3E` door warp with `op0 >= 100`, a `0x4C` staged-menu-warp arm, a
  kind-0 teleport row in the `.PCH`. The scripted-motion VM has no scene-change opcode.
- Unexplained: `urudre2` returns to `map01` (Drake) while `uru` exits to `MAP03` (Karisto).

Owning page: [`world-map.md`](../../../subsystems/world-map/hub-sweep.md#uru-mais-and-jouine-exits-carried-by-the-pch-sidecar).

### The upper-case destination fold

*Status:* resolved - grade `disassembly`

A `0x3F` destination name is case-insensitive in effect, because it ends in an ISO 9660 file open and
ISO identifiers are upper case.

- `FUN_8001FD44` `strcpy`s the operand into `0x80084548`; the field asset loader `FUN_8001F7C0`
  (`0x8001F7E8..0x8001F88C`) `strcat`s it into `DATA\FIELD\<name>.MAP` for `FUN_8003E6BC` ->
  `FUN_800608F0`, the ISO file open.
- 40+ distinct upper-case destination names appear across the 99 scene MANs (`MAP01/02/03`, `KOR*`,
  `DREAM`, `RETOCK*`, `ROPEWAY`, `NILBOA`, the `ED*` ending chain), every one a CDNAME label. The disc
  carries **no** mixed-case `0x3F` name run.
- `legaia_scene_formats::field_disasm::clean_scene_name` accepts a uniformly-cased 3..=12-byte alphanumeric
  label and folds it. With the fold the `town01` closure is 68 scenes with 20 kingdom-boundary edges.

### The count-5 asset tables

*Status:* resolved - grade `disassembly` + `capture`

Retail bounds the descriptor count nowhere: `FUN_80020224` reads `+0x00` (`lw s3,0x0(s4)` at
`0x80020288`) and loops that many descriptors - the only exit is `slt v0,s1,s3` / `bne` at
`0x800202C0..0x800202C4`, each pass reading the descriptor pair at `+0x08` / `+0x0C` of an
8-byte stride. The reliable signal is descriptor 0's anchor at `8 + count * 8` (`0x30` for count 5).

- The count-5 tuple is `(TimList, Man, Move, Anm, Flag(0x14))` - the canonical seven minus `Tmd` and
  `Vdf`.
- Census of every PROT entry parsing as this table: 1 / 2 / 10 / 4 / 8 / 80 entries at counts
  1 / 3 / 4 / 5 / 6 / 7. Of the sub-6 set only two carry a MAN.
- The detector admits `count >= 4` gated on a type-3 descriptor, which reclassifies exactly those two
  entries.

Owning page: [`scene-bundles.md`](../../../formats/scene-bundles.md).

### The ledge-hop lock leak

*Status:* resolved (engine bug, fixed) - grade `disassembly` + `capture`

`start_field_ledge_hop` ORs `0x0008_0000` into the player's `move_state.flags` (retail
`0x801D25A8..0x801D25B8` on the player context's `+0x10`) and only the hop phase machine's end arm
clears it. A scene transition landing mid-hop tears the machine down without that arm, and the
locomotion step returns early on the bit in every later scene. Retail cannot reach the state: its hop
always finishes before a transition.

- Reproduction: walking the closure in one host, `tower` hops and ends at tile `(0, 0)`, and all 28
  scenes after it report the flag with zero driven tiles while each walks normally on a fresh host.
- Fix: `SceneHost::enter_field_scene` drops the hop and the lock together.

### Field `.MAP` PROT resolution - `define − 2`, universal

*Status:* resolved (census-pinned; engine resolver corrected)

A scene's field `.MAP` is its retail block's **first entry** - extraction index `define - 2`, because
CDNAME defines are raw-TOC indices shifted `+2` from the extraction frame
([cdname.md](../../../formats/cdname.md#numbering-space)) - for **every** field scene. `Scene::load`
converts windows to the retail frame, so `Scene::field_map_index` is the block's first entry and
`walk_field_map_index` is an alias.

- **Census** (`crates/engine-shell/examples/field_grid_census.rs`): each save's live field buffer
  (scratchpad `_DAT_1f8003ec` -> `+0x4000` grid) classified against candidate on-disc bases. `keikoku`
  sessions match PROT 0109 (`define 111 - 2`) with zero diffs while 0118 differs by 3855 bytes; `koin3`
  matches 0559 exactly (0568 differs by 531); `town01` sessions match 0010, which equals 0001.
- **The in-block decoy.** In an unshifted window the first `0x12000` entry is the *next* scene's map;
  corpus-wide, every block's in-block `0x12000` hit is exactly the next block's `define - 2` entry.
  The per-entry extractor's shifted filename labels attribute a map to the previous block's tail.
- **Object-index grid** (`+0x8000`, the `Scene::field_object_placements` / `field_terrain_tiles`
  source): residuals of 0..96 bytes against the resolved entry across `town01` / `town0c` / `keikoku` /
  `koin3` sessions (story-conditional cell mutations - opened chests, prescript object toggles),
  thousands against every other candidate. Guarded by the disc + save-library gated
  `parity/tests/field_map_object_grid_live.rs`.
- `town0c`'s `.MAP` is PROT 0019, byte-identical to `town01`'s (0001 / 0010). PROT 0028 is `izumi`'s
  (`define 30 - 2`), not `town0c`'s.
- **The footprint is corroboration, never the resolver.** 111 entries are exactly `0x12000` bytes and
  only 101 are maps. Five of the ten others sit inside named scene blocks (`dolk+5`, `dolk2+5`,
  `taiku+9`, `taiku+10`, `rugi+7`) and are `scene_tmd_stream` entries (`[u32 size]` then the
  `0x80000002` TMD magic), so a footprint scan within a block can land on a mesh stream.

Owning page:
[`field-map.md`](../../../formats/field-map.md#the-footprint-is-necessary-not-sufficient).

### game_mode 0x03 = field/town gameplay

*Status:* resolved

`_DAT_8007B83C = 0x03` is the in-town / on-field gameplay mode, and the in-field pause menu runs
under mode `0x17` (23, the CARD pair).

- **Captures.** `v0_1_pre_battle_tetsu` (Vahn walking in Rim Elm / `town01`) and the runtime-pinned
  free-movement controller on `map03` both hold `0x03`. All six menu-open library captures
  (equipment / status / options, field `map01` + town `town01`) hold `0x17`.
- **Handler map.** The index -> handler / param / name map is read off the disc by
  [`legaia_game_tables::mode_table`](../../../../crates/game-tables/src/mode_table.rs) (`asset mode-table`;
  disc-gated `mode_table_real`). Field / town is modes 2 / 3 MAIN; `MAPDSIP` (12 / 13) is the
  **world-map display** mode, not the field. 12 of the 14 per-frame modes share the generic per-frame
  handler `0x80025EEC`; only mode 13 (world map) and mode 23 (memory card) carry their own.
- **Next-mode field.** The retail `+0x0A` field is `ModeEntry::next_mode`: `-1` = self-managed, `0` =
  fall back to mode 0. The word `0xFFFF0000` is `-1` over a zero low half, not a sentinel.
- **Port.** `legaia_engine_mode::mode::GameMode::scene_mode()` maps `MainMode (3) -> SceneMode::Field`;
  `legaia_engine_mode::mode` holds `SceneMode::Field` for both modes 2 / 3 (an init mode holds its
  successor's scene mode, as the Mapdisp / Battle / Str pairs do) and maps the CARD pair to
  `SceneMode::Menu`. `BootSession` hosts the field-menu session headlessly (`open_field_menu` / the
  Start-edge path in `tick`), and the windowed host layers its sub-session UI on the same session.
- **Oracles.** `mode_trace_e3` + `v0_1_playthrough` drive the engine into the field
  (`enter_field_live`) and converge on the retail `0x03` snapshot; `mode_trace_e3` drives menu
  scenarios with a scripted Start press and asserts scene mode, active scene and the engine-emitted
  `game_mode = 0x17`. The table's name / param / next fields are cross-checked against the disc map by
  the disc-gated `mode_table_reconcile`.

Owning page: [`boot.md`](../../../subsystems/boot.md#full-handler-map-recovered-from-the-disc).

### Engine VRAM byte-exactness for town01

*Status:* resolved (major source); minor residue

Single-snapshot byte-exact VRAM is not achievable: about 40% of the texpage band is dynamic or
residual (two `town01` captures disagree on about 40%). The oracle `vram_oracle_e1` compares the
**static mask** - words stable across same-scene captures, excluding the runtime NPC / character CLUT
band - and with the field pre-pass doing DMA-every-TIM (`BuildOptions.upload_all_tims`) `town01`
passes byte-exact on every static pixel it uploads.

- **Extraction-0874 §2 TIMs** (retail `player_data` / `player.lzs` §2, the field-character texture
  band; `etim.dat` is extraction 0870, a different file): 4bpp pages at `fb(320/384,256)` etc.,
  field-resident, pixel-matched 256 rows byte-exact. The engine uploads them at field entry
  (`scene::upload_effect_textures_into_vram`) - image pages only, since retail uploads their CLUTs at
  battle entry.
- **The menu-glyph atlas (`PROT.DAT[0x11218]`) is boot-resident**: its image page and flat-strip CLUT
  match the disc bytes in every captured phase, title included. The `(960,400)` 60x24 rect belongs to
  the **next bundle TIM** (`PROT.DAT[0x19438]`), which retail uploads after the atlas and which
  overlays that part of the atlas image. Uploading the whole system-UI bundle in on-disc order
  reproduces the retail band; see
  [CLUT row 510 population](#clut-row-510-population-boot-resident-system-ui-strip-band).
- **Residue,** `x=896..1024, y=256` (about 12k words): (a) the boot-resident system-UI band (the
  `(960,256)` atlas page + its overlay TIMs; static disc bytes), and (b) the character / party-texture
  region uploaded by the battle / character targeted-CLUT pass, which the field pre-pass excludes by
  design, plus about 2.5k words of UI residue.

"Stable across same-scene captures" is not the same as static in two capture-pinned cases:

- The extraction-0874 §2 texture band is **global, history-dependent** state. Row 271 holds a 3-word
  F-variant in some lineages (`(853,271)`: `0xFFFF` words) and the disc bytes (`0x3333`) in others, and
  the first battle effect use restores the disc bytes - see
  [the F-variant stamp](#extraction-0874-2-playerlzs-f-variant-pixels---a-one-shot-opening-face-frame-stamp-not-a-menu-writer).
  The oracle demands cross-scene staticity inside `scene::effect_texture_image_rects`.
- The world-map walk view **palette-cycles** specific columns of the kingdom terrain CLUT rows
  506 / 508 / 509 in place. `vram_oracle::WORLD_MAP_CLUT_CYCLE_CELLS` excludes exactly those columns for
  world-map scenes; row 507 and the static columns of 506 / 508 / 509 are asserted.

### World-map CLUT cycling beyond the ocean head - CLOSED (operand table + emitter + cadence all pinned)

*Status:* closed. The head-walk operands are a literal disc table - **kingdom-bundle slot 5** (type byte `0x06`), a 516-byte 8-entry CLUT-walk animation table byte-identical across all three kingdoms; the emitter is the SCUS actor walker, not the script-driven CLUT-cell family; the cadence is the table's own per-frame hold bytes.

The chain, each link byte-verified against live RAM and the disc:

| Step | Routine | What it does |
|---|---|---|
| Load | `FUN_8001F05C` case 6 | Sets `DAT_8007B7C8` to the decoded slot-5 table. |
| Spawn | field-init `FUN_801D6704` | One render-mode-`0xB` actor per entry via `FUN_80024CFC`; entry pointer at `actor+0x4C`, accumulator `actor+0x68` seeded `100` so the first copy fires at scene entry. |
| Emit | `FUN_8001ADA4` case `0xB` | `acc += DAT_1F800393`; on `acc >= frame.hold` issues a 16x1 `MoveImage` from the frame's source cell to the entry's destination cell, resets `acc = 0`, advances the frame index. |

- **Cadence** (PCSX-Redux `MoveImage` exec-BP traces on all three kingdoms): intervals are constant at
  `ceil(hold/dt)*dt` vsyncs - hold 8 -> 9, hold 10 -> 12, hold 20 -> 21 at overworld `dt = 3`. The
  non-multiples rule out subtract-remainder semantics.
- All eight entries fire their first frame on the same vsync at world-map entry, then free-run
  independent phases with zero drift.
- The 18-step head cycle is `A,B,f0..f7,(f6,f7)x2,f8..f11`: two extra wave frames parked before the
  `OCEAN_ANIM_FRAME0_HEAD` signature in kingdom slot 0; ocean frame 12 is never shown.
- Checked against the listing: the spawn loop `0x801D6C8C..0x801D6CD4`, the seeds in `FUN_80024CFC`
  (`0x80024D58..0x80024D64`) and the emit arm `0x8001B664..0x8001B700`.
- The field overlay's script-driven CLUT-cell family (`FUN_801E4C58` / `FUN_801E4794`) is not the
  emitter. It carries only the **row-498 park one-shots / fades** (`map01`'s eight `4C 61` ops;
  `scene_clut_cell_fx`, disc-gated `map01_clut_fx_disc`). At overworld idle row 498 is a *source*
  strip for the `(32,508)` / `(48,500)` walkers; the `map01`-only row-508 "mirror" is slot-5 entry 6
  copying from the script-parked row-498 cells.
- Row-506 cols 32..47 are written wholesale by slot-5 entries 3 / 4 from the row-503 / 502 strips -
  parked disc bytes walked in place, not runtime colour math.
- Destination cells are literal u16s in the table, not `park row + 8`.
- **Port.** The engine consumes the table directly (`WaterAnim::Walk` in `play-window`;
  `vram_oracle::WORLD_MAP_CLUT_CYCLE_CELLS` = the slot-5 destination fold). The park strips are raw
  CLUT-block records, not TIMs, so the scene pre-pass does not upload them; the `map02` / `map03`
  bundles ship only rows `{501, 503, 505}` and retail relies on VRAM residency from the `map01`
  upload, which the engine mirrors by parking the byte-identical Drake complement.

Owning page: [`world-map.md`](../../../subsystems/world-map.md) "Ocean animation"; parser
`legaia_scene_formats::clut_walk`.

### `init_data` UI-tile pages - journey-dependent residency (resolved); map03 texture column (resolved - "not uploaded" premise falsified)

*Status:* the keikoku oracle drift is resolved (residency class pinned); the map03 texture divergence is resolved - the "engine fails to upload PROT 0392" premise is **falsified**, the current pre-pass does write the real terrain

`init_data` (PROT 0) carries two 64-word x 256 UI-tile TIMs at fb `(704, 0)` / `(704, 256)`, and
those rects are **journey-dependent residency**, not stable shared texture.

- Overworld transit leaves kingdom-bundle content over parts of the rect: every Drake-stage capture
  (`keikoku`, the field-menu states) holds the same kingdom bytes at `(704, 256)` where the boot-fresh
  `town01` states hold the disc tiles.
- Town scenes mask this because their own scene TIM overwrites the slot; `keikoku` carries none.
- The parity oracle pools captures across all scenes against
  `scene::block_image_rects(index, "init_data")`, the same cross-scene treatment as the befect band.

The `map03` terrain rect is `map03`'s own content, and the engine pre-pass writes it.

- `asset tim-scan`: PROT 0392 uploads 8 real 4bpp TIMs into fb `x=576..640, y=320..448`. The
  `fbx=576 fby=320` 96x96 4bpp TIM (PROT 0392, `lzs0_off 0x03BDEC`) byte-matches the retail resident
  VRAM at `(576,320)`, 2304 / 2304 halfwords.
- Direct pre-pass measurement: `map03` uploads 58 TIMs, and the `576..640 x 320..448` region holds 7945
  real terrain texels with 37 stray `0x3332` cells scattered in-tile - no hole.
- PROT 0392 slot 0 is byte-identical to 0391 slot 0, which the engine uploads (the kingdom
  sibling-skip in `crates/engine-scene/src/scene_resources.rs`), so uploading 0392 as well would write
  identical bytes to identical cells.
- Limit of the evidence: the comparison is a pre-pass measurement, not a full VRAM oracle, because the
  capture corpus has no `map03`-WorldMap-resident save.

### CLUT row 510 population (boot-resident system-UI strip band)

*Status:* resolved (source + upload semantics + retail residency pinned; engine pre-pass uploads the bundle - `legaia_ui_formats::system_ui_bundle`); residue = the exact boot-time walker call site only

CLUT rows 510 / 511 are the **flat-strip CLUT band of the boot-resident system-UI TIM bundle**, so the
prims that sample them are validly textured in retail. The prims in question: `town01` env-pack slots
21 / 26 / 74 and `rikuroa` slots 50 / 51 / 63, CBA `(64, 510)`, texpage `(960, 256)` 4bpp; no scene
TIM uploads row 510.

- **Source.** The `prot::timpack` at **raw PROT TOC entry 0** (LBA words `toc[0]=3` / `toc[1]=55`
  precede `init_data`'s 121 - indexed, just below the extraction space; CDNAME's
  `#define init_data 0` names this block). A second single-TIM pack sits at raw entry 1.
- **Upload semantics.** The per-TIM uploader `FUN_800198E0` uploads every TIM CLUT block as a
  `w*h x 1` strip at the declared origin (`ghidra/scripts/funcs/800198e0.txt`). The atlas at
  `PROT.DAT[0x11218]` (declared CLUT `(0,510,16,16)`, image `(960,256)` 64x256) lands as the 256-entry
  strip on row 510 `x=0..255`; the `0x19438` UI-strip TIM adds `x=256..319`; three more bundle TIMs
  tile row 511 `x=0..319`.
- **Residency census.** Across mednafen library states in every phase - `title_screen_new_game`,
  `new_game_cutscene_intro_a`, `v0_1_pre_battle_tetsu`, `keikoku_chest_pre`, `mei_house_inside`,
  `sebucus_overworld_resident`, `v0_1_battle_start_tetsu` - the row-510 / 511 strips are byte-identical
  to the on-disc CLUT data (256/256 + 64/64 + 256/256 + 48/48 + 16/16 halfwords per strip), and the
  `(960,256)` image page matches the disc TIM on every row not covered by a later bundle member.
- **Row patches.** Compositing the bundle in on-disc order (images at declared rects, CLUTs as
  strips) reproduces the whole retail `(960, 256..511)` band. The six 64-word rows at
  `y=456..458` / `460..462` are bare row-patch members of the same pack: raw-entry-0 members 10..15 at
  `PROT.DAT 0x1A018..0x1AA7C`, a `[u32, u32]` preamble + TIM-style `[u32 bnum][u16 x,y,w,h]` block
  declaring `(960, y, 256, 1)`, byte-exact against live captures (`RowPatch` in
  `legaia_ui_formats::system_ui_bundle`).
- **What the prims sample.** CBA `(64,510)` = atlas strip entries 64..79; UVs (u `0..2`, v `240..242`)
  hit a constant mid-grey texel patch - a flat material through the textured pipeline.
- **Not** scene-loaded or a runtime targeted upload (it is resident before the title screen), and not
  a CBA misread: `x=(cba&0x3F)*16, y=(cba>>6)&0x1FF` is correct.
- **Unpinned:** which boot routine issues the `byindex`-style read of raw TOC entries 0 / 1 and walks
  the pack into `FUN_800198E0`. A cold-boot write-watch on the row-510 upload
  (`scripts/pcsx-redux/autorun_town01_vram_upload_census.lua`) would name it.

Owning page:
[`npc-palette.md`](../../../formats/npc-palette.md#boot-resident-strip-band-rows-510511).

### Scene-transition (`0x3F` door) destination indexing

*Status:* resolved

A field scene reaches another through the field-VM **`0x3F` named-scene-change** op, which carries the
destination scene name inline and is selected by partition-2 slot, never by absolute reference.

- **Dispatch trace** (`autorun_door_dispatch_trace.lua` on `drake_castle_to_worldmap`): the `0x3F` ops
  are partition-2 MAN records reached through the partition-2 record-offset table. The controller sets
  the VM bytecode base to `man_base + data_region + partition2[slot]` and runs the record by
  fall-through (`a0 - man_base == data_region + partition2[0]` exactly).
- The op's `index` field is only the destination-scene id passed to the warp packet (`FUN_8001FD44`).
- **Census** (clean partition walk): 160 destination ops in 48 scenes, 153 in partition 2, zero
  absolute-reference ops at or after any destination op.
- **Consequence.** Variable-length door editing is safe: resizing a destination name is a
  partition-table + section-offset + intra-record-jump-delta + descriptor-size fixup, implemented in
  `legaia_scene_formats::man_edit` and shipped as the door randomizer
  ([`man-relocation.md`](../../../formats/man-relocation.md)).
- **The `0x3E` door warp** (7-id `map_id`) is SCUS-resident end to end: `FUN_80025980` (mode-24 OTHER
  INIT entry), `FUN_80026018` (exit). It carries no destination name; the sub-id selects a minigame
  overlay (extraction PROT 972..977, 980 via the loader math `param + 0x37F`). Its name handling is a
  backup / restore (an eight-byte copy at `0x800259B4`, the define at `0x800259BC` / `0x800259FC`; the
  loader call is `0x80025A1C..0x80025A30`) of the *current* scene name (`0x80084548` <-> `0x8007BAE8`, plus `_DAT_80084540` <->
  `0x8007BAC4`) so the exit re-enters mode 2 on the original scene.

Owning page:
[`script-vm.md § 0x3E warp`](../../../subsystems/script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp).

### Extraction-0874 §2 (`player.lzs`) F-variant pixels - a one-shot opening face-frame stamp, not a menu writer

*Status:* resolved - the installing event is named

The three F-variant halfwords in the field-character texture band are stamped once per game by the
Rim Elm opening cutscene, through a field-VM `MoveImage` op.

- **The words.** `(853,271)` `3333 -> ffff`, `(856,271)` `3333 -> fff3`, `(857,271)` `1e33 -> 1e3f` -
  row 271 cols 1 / 4 / 5 of the Noa strip (TIM 2 at `(852,256)` 20x128; rows 271 / 273 = its rows
  15 / 17).
- **Installer.** `town01` MAN `P2[3]` (`★ＯＰ`, the Rim Elm opening timeline record, C1-gated on the
  opening latch `0x225`), body `+0x392` / `+0x3A0`. After the opening's white flash + 60-frame wait it
  stamps the Noa face cell: `MoveImage (852,336,6,16) -> (852,268)` and `(852,368,4,8) -> (853,284)`.
- **Op.** `4C 60`, a literal-operand MoveImage `[4C 60 src_x src_y w h dst_x dst_y]` with six
  misaligned u16s read via `FUN_8003CE9C`; handler arm `0x801E1B28..0x801E1B90`,
  `jal FUN_80058490` at `0x801E1B84`.
- **Disc location.** MAN offsets `0x735A` / `0x7368` (PROT 0004 §1, LZS at container `0x25BEB`). The
  operands are misaligned u16s, so an aligned scan does not find them.
- **Live catch.** At `ra = 0x801E1B8C` the stamp reproduces the s3 anchor band byte-exact
  (`autorun_s2s3_atlas_stamp.lua`). The parked alternate frame differs from the boot cell at exactly
  the three halfwords.
- **Lifetime.** The `0x225` C1 gate fires once per game, so every post-opening save carries the
  variant; the first battle effect-texture re-upload restores the disc bytes. A freshly booted game
  does not hold it: the title screen is all-zero and the mode-2 field-entry load uploads the disc
  bytes.
- **Not the pause menu** (grade `capture`, exhaustive): with every DMA2 kick chain-walked for
  `A0/80/E3/E4/E5` packets and GP0 PIO stores hooked, the whole pause walk issues zero image transfers
  and the band is byte-identical before and after. A 49-state library census shows plain field saves
  carrying the variant with no menu in their lineage while `s1` / `s2` hold disc bytes; the flip
  brackets inside the `town01` opening (s2 -> s3).
- **Not a parked wrap-scroll phase.** The three words equal the disc words at `(x,273)` by
  frame-content coincidence: the Noa strip is not shift-invariant, so a parked +2-row rotation would
  move dozens of rows. The wrap-scroll installers (move-VM op `0x1E`, body `0x80023694`; the op `0x45`
  sibling) and the `FUN_80021DF4` dispatch-4 arm never fire across a full s2 -> s3 replay while the
  flip reproduces (`autorun_s2s3_scroll_installer.lua`).

Owning page:
[character-mesh.md](../../../formats/character-mesh.md#runtime-scroll-cell-residue-why-a-live-vram-dump-can-differ-from-the-tim).

# Field locomotion: spawn position on scene entry

Part of [field locomotion](../field-locomotion.md): who writes the spawn word, what the initializer does with it and the port's cold seat.

The player's spawn position is set by the per-scene initializer `FUN_801D6704` (MAIN_INIT), not by the locomotion controller. Its arms are selected by the field-entry mode word `_DAT_8007b8b8`, a **one-shot argument the departing mode leaves behind**: the initializer's own epilogue clears it (`sw zero,-0x4748(v0)` at `0x801d750c`, two instructions before `jr ra`). Every field entry reads what the previous mode wrote and hands the next entry a `0`.

| Word | Meaning | Reached by |
|---|---|---|
| `0` | **cold**: a fresh player actor is allocated; the player lands on the destination entry coordinates | every ordinary scene change (door, `0x3F`), New Game, FMV exits that name a scene |
| `2` | **warp**: the existing player actor is reused; the player lands where the party left | return from battle, a minigame, or the FMV resume arm |
| `1` | transient, renormalised to `2` before the initializer runs | `FUN_80016230` on the way out of the field |

<a id="who-writes-the-word"></a>

<a id="who-writes-the-word"></a>

## Writers of the entry word

Census over `SCUS_942.54` + the 83 mapped overlay images. Every reference is a `lui 0x8008` + `-0x4748` pair or the one `0x5a0(gp)` store (the five-form absolute scan reports nothing at `0x8007b8b8`). **Ten writers, twenty-five readers.**

| Site | Routine | Value |
|---|---|---|
| `0x80016414` | `FUN_80016230`, the mode-transition pass | **1** |
| `0x80026094` | `FUN_80026018`, the minigame return warp | **2** |
| `0x80046e28` | `FUN_80046A20`, the battle exit - **only when the word is already non-zero** | **2** |
| `0x801cef18` | PROT 0970's FMV-exit "resume" arm (no scene-name write) | **2** |
| `0x8001d530` | `FUN_8001D424`, the global reset | `0` |
| `0x80025d10` | `FUN_80025CB4`, the shared core-state reset | `0` |
| `0x801cef68` / `0x801cf020` | PROT 0970's two FMV-exit arms that name a new scene (by name / by id) | `0` |
| `0x801ce9c4` | PROT 0971's debug-menu init | `0` |
| `0x801d750c` | `FUN_801D6704`'s own epilogue | `0` |

`FUN_80016230` writes `1` when the next game mode is `8`, `0x14`, `0x18` or `0x1A` (battle intro, battle, minigame warp, STR cutscene) **and** `_DAT_8007b7ac == 3`, and in the same block snapshots the player's X / Z into `_DAT_80084568` / `_DAT_8008456C` (`0x800163e0..0x80016418`). Each of those modes' return handlers renormalises `1` to `2`.

<a id="what-the-initializer-does-with-it"></a>

## Use by the initializer

Three tests, not one predicate:

- `0x801d6d00`, `== 2` - **warp**: the seven `FUN_801D7518` retire sweeps run, one per actor-list head, and the existing player actor is reused. Otherwise `FUN_80020DE0` allocates a fresh player actor from the resident template into the scene control block's `+0x1C`.
- `0x801d6e14`, `== 2` - **warp**: the saved transition coords `_DAT_80084568` / `_DAT_8008456C` overwrite the stack anchor pair `sp+0x20` / `sp+0x22`, and the sub-tile remainders (`saved % 0x80 - 0x40` per axis) are computed into `$s7` / `$fp` (`0x801d6e1c..0x801d6e78`).
- `0x801d6fb0`, `!= 0` - skip the ambient-emitter spawn.

**The player's seat** is written on both arms from the stack anchor, at `0x801d6f64` (`+0x14`) and `0x801d6f7c` (`+0x18`), with `+0x16` zeroed between them. `FUN_8003AEB0` fills that anchor from `_DAT_80073EF4` / `_DAT_80073EF8` (`0x8003b7b0..0x8003b7d4`) - the **destination entry coordinates** the field VM's `0x3F` scene change writes ([`script-vm.md`](../script-vm.md)), which the new-game data init seeds for `town01` at `0x80034ad4`. Each of the op's two entry bytes stores `(b & 0x7F) << 7` plus `0x40`, plus another `0x40` when bit 7 asks for the tile's far half (`0x801DEB20..0x801DEB7C`, `dispatch_leaves::warp_entry_coord`); 25 shipped scene changes set that bit.

A cold entry lands on the door's operand; a warp lands where the party left. The New Game seat is `_DAT_80073EF4/EF8 = 0xE40 / 0x2DC0`, taken by the prologue scene `opdeene` ([`new-game-table.md`](../../formats/new-game-table.md)).

<a id="0xa40-0-0xa40-is-the-ambient-emitter-not-the-player"></a>

### The actor at `(0xA40, 0, 0xA40)`

The cold-only `func_0x80024c88` call at `0x801d6fd8` spawns template `0x801F271C`, whose handler word is `0x801D6058` - the ambient particle emitter ([`cutscene.md`](../cutscene.md)), started with `actor+0x1a = 1` at `0x801d6fe0`. `$s7` and `$fp` are still `0` on that arm (`move $fp,$zero` at `0x801d6994`, `move $s7,$fp` at `0x801d69f8`), so its seat is the view-window centre.

Spawning it only on a cold entry keeps a return from battle from stacking a second emitter. The sub-tile remainders are consequently dead code: they are computed only on the warp arm, and the only reads of those registers (`0x801d6fc8` / `0x801d6fd0`) sit in the cold-only emitter spawn, where both are zero.

### The view window

Whichever arm ran, the initializer installs the camera view window and writes the player position, choosing on `_DAT_8007bacc`:

- `== 0`: the window is installed on the anchor's own tile (`FUN_80017DD4(anchor >> 7, ..., 0x0E, 0x10)` - `0x0E` by `0x10` tiles, from the scratchpad pair `0x1F8003F8` / `0x1F8003FA`) and the player keeps the anchor's exact coords.
- `!= 0`: the window is re-centred on the map origin (`_DAT_8007b76c + 0x0E/2 - 1`, `_DAT_8007b770 + 0x10/2`) and the player is seated at that tile's centre, `tile * 0x80 + 0x40`.

The second form is unreachable in retail. `0x8007bacc` has two references on the disc, both in this function: the read at `0x801d6e88` and a `sw zero` at `0x801d6f50`, in the delay slot of the `jal 0x800567a8` at `0x801d6f4c`. Nothing stores a non-zero value. `_DAT_8007b76c`, which only that arm reads (`0x801d6ee0`), has no writer at all.

Provenance: `ghidra/scripts/funcs/overlay_dialog_mc4_801d6704.txt` (the base-`0x801C0000` live-RAM capture; 901 instructions, epilogue at `0x801d7510`) and `ghidra/scripts/funcs/80024c88.txt`. Do not cite `overlay_0897_801d6704.txt`: it is base-correct but incomplete (its stream jumps `0x801d71b4 -> 0x801d72d4`, dropping the two-part-BGM arm, and carries no `jr ra`); see [`dump-corpus-integrity.md`](../../tooling/dump-corpus-integrity.md).

<a id="the-ports-cold-seat"></a>

## Starting position in the port

`legaia_engine_system::mode_entry_init::field_spawn` ports the initializer's seat logic, applied in `SceneHost::enter_field_scene`. Its `FIELD_COLD_SPAWN` (= `world::FIELD_COLD_SPAWN_XZ`, `0xA40`) is retail's **ambient emitter** seat. The engine also keeps it as a *player* fallback, because its scene picker can enter a scene with no door operand, which retail never does. `0xA40` is `tile 20 * 128 + 0x40`.

A picker entry first tries the scene's door arrivals - where other scenes' `0x3F` ops land the party ([`engine.md`](../engine/picker-arrivals.md#picker-door-arrivals)) - and comes here only when none qualifies. `World::resolve_cold_field_spawn` synthesises a seat for that case. It keeps `0xA40` when that coordinate is standable, inside the scene's **main region**, not on a kind-0 teleport pad, and a seat the player can walk off; otherwise it falls back to a kind-0 door-arrival anchor and then to the main region's centroid. A scene whose grids record no floor keeps the constant.

- **The main region** is the largest connected open-floor component that does not reach three or more of the map's outer edges. On `map01` / `map02` / `map03` the collision grid leaves the sea open - the coastline is a closed wall ring and retail only arrives by door warp onto land - and the sea is each map's largest open region by roughly 4:1 (25435 sub-cells against the continent's 7201, 29624 against 6733, 27183 against 6859; each sea is 2-3% raised floor against its continent's 83-99%). The edge rule excludes exactly those three scenes' seas; no other `.MAP` scene's chosen region reaches three edges.
- **"Standable" is two tests.** Retail decides from the wall bits alone. The port adds an "inside the authored area" filter over the object grid, because the wall grid leaves large tracts of unauthored space open. Most scenes set cell bit `0x1000` on every tile the party may stand on; eighteen author `0x2000` and no `0x1000` cell at all: `dream`, `edkorout`, `edlast`, `jagaroom`, `jouinb`, `jouinc`, `jouind`, `jouine`, `juui2`, `kor`, `kor3`, `kor4`, `kor5`, `korb2`, `korb3`, `korout`, `noaru`, `tunnela`.

  `World::terrain.floor_cell_bit` therefore picks the bit each scene authored, set once per scene by `World::load_field_object_cells`. (In `kor5` the bare constant is a tile with all four leading-edge probes blocked.)
- **`World::seat_player_at_tile_rescued` is region-aware.** A standable tile is taken exactly as given; an op-`0x3F` door arrival takes no rescue at all (`World::seat_player_on_arrival_tile`) and lands byte-exactly on its operand. Only a tile the walkability grid does not cover is nudged to the nearest open sub-cell within four tiles (`World::nearest_standable_seat`); past that bound the coordinate is returned unchanged. This protects callers whose tile is derived, not authored - the `LEGAIA_START_TILE` debug seat, an encounter region's AABB centre (`map03`'s first encounter region centres on a wall).

Disc-gated: `crates/engine-scene-host/tests/cold_seat_walkable_disc.rs` (every CDNAME scene's cold seat is on the authored floor or is the retail constant, and none is walled in on all four sides); `field_spawn_ashore_disc.rs` (each overworld spawns on raised ground in the smaller region, holding any direction for 1500 frames never reaches the larger one, `town01`'s New Game seat stays byte-identical, and the scenes seated outside their largest region are exactly the three overworlds).

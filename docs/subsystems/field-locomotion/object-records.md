# Field locomotion: object records, the bind and the door swing

Part of [field locomotion](../field-locomotion.md): the object-record format, which sweep owns an object and how a bind script drives a door's clip.

## Object-record format (`+0x0000`, 0x20-byte stride)

`FUN_8003a55c` reads each record at `field_buffer + idx*0x20`:

| Offset | Type | Meaning |
|---|---|---|
| `+0x00` | `i16` | X offset; `world_x = col*128 + this + 0x40` |
| `+0x02` | `i16` | Y offset added to the tile floor height (`heightLUT[grid_byte & 0xf]`) |
| `+0x04` | `i16` | Z offset; `world_z = row*128 - (this - 0x40)` |
| `+0x06` | `i8`  | footprint column delta to the anchor tile |
| `+0x07` | `i8`  | footprint row delta to the anchor tile |
| `+0x08` | `u16` | rotation about world X, PSX angle units (`4096` = full rev); zero on every retail walk `.MAP`, rare prop tilts in towns (`koin2`) |
| `+0x0a` | `u16` | **rotation about world Y (yaw)** - the authored mesh orientation (the Sebucus island bridges' quarter-turns `0x400` / `0xC00`, the walk decoration layer's per-tree variety) |
| `+0x0c` | `u16` | rotation about world Z; zero on every retail walk `.MAP` |
| `+0x0e` / `+0x0f` | `i8` | fine collision-footprint deltas, 16 units each |
| `+0x10` | `u16` | **mesh index** into the scene pack - for every object id (`FUN_80020f88`: `actor+0x64 = record[+0x10] + DAT_8007b6f8`) |
| `+0x12` | `u16` | flags: `0x1` / `0x2` mirror into the cell draw gates (`0x2` clear = draw kind `0`, never drawn), `0x4` = placed / active, `0x8` = footprint correction arm, `0x800` ORs actor `+0x74` bit `0x10000000`, `0x1000` = cull when off screen |
| `+0x16` | `u16` | countdown `FUN_80017bec` decays flags bit 0 on |
| `+0x1e` | `u8`  | cull radius in `0x40` units, copied to `actor+0x58` and read by the screen-space bounding-box cull `FUN_8001b73c`; non-zero ORs actor `+0x74` bit `0x40000000` |

**This table is the static environment placement** - the visible terrain segments, buildings and props. Each placed tile allocates a static-object actor (shared tick `0x8003BC08`) that draws its mesh from the [`scene_asset_table`](../../formats/scene-bundles.md) TMD pack through its `+0x44` mesh chain. Validated against a live `town01` save: object id `137` = Vahn's house, anchor tile `(col 38, row 25)` -> `world (4864, _, 3208)`.

<a id="a-placed-record-without-the-mesh-bit-0x2-is-an-actor-that-never-draws"></a>

### Records without the mesh bit `0x2`

Both sweeps put draw kind `5` or `0` in the spawn template's `+0x14` on that bit (`FUN_8003A55C` at `0x8003A66C..0x8003A698`), `FUN_80020DE0` copies it to the actor's `+0x56`, and the render dispatcher `FUN_8001ADA4` sends kind `0` to its no-draw exit. The actor still runs its bind record: `jiji`'s five counter records (descriptor `0x101`, flags `0x15`) are such actors. The placed draw layer drops them (`EnvDrawDrop::NotDrawn`) and the bind carries the kind onto the context (`ObjectScriptBind::draw_kind`); the `object_spawn` differential holds the kind against the template. Grade `disassembly`.

The anchor actor is created by `FUN_80024c88(pos, ...)` (writes `actor+0x14/16/18`); `FUN_8003a55c` then writes `actor+0x60 = object_index` and copies record `+0x08` / `+0x0a` / `+0x0c` into `actor+0x24` / `+0x26` / `+0x28`, the rotation triple. The render dispatcher `FUN_8001ADA4` hands `actor+0x24` to the angle-triple -> GTE-matrix builder `FUN_80026988` (`addiu a0,s0,0x24` at `0x8001AF04`, `jal` at `0x8001AF08`, delay slot `move a1,s8`).

That builder reads three angles at `a0+0x00` / `+0x02` / `+0x04` (`lhu` at `0x80026998`, `0x800269A4`, `0x800269F8`, each `& 0xFFF`, `<< 1`, indexed into the cos / sin LUTs at `DAT_8007b7f8` / `_DAT_8007b81c`) and writes exactly `Rx(a0+0x00) * Ry(a0+0x02) * Rz(a0+0x04)` - `m[0][2] = LUT_B[a0+0x02]` alone at `0x80026AC0`, which only the Y slot of that product can be. So `+0x26` is the yaw by construction. For a pure-Y angle the matrix is the row-major `[c 0 s; 0 1 0; -s 0 c]`, mapping local `+Z` to `(sin, 0, cos)` - the forward vector the locomotion walks along.

<a id="the-mesh-is-the-records-0x10-for-every-object-id"></a>

### Mesh index

The id selects the record, never the mesh - records `1` / `2` / `3` included (no id test in `FUN_80020f88` or `FUN_8003a55c`; `conc2`'s archway double door is record `1`, drawn from its `+0x10 = 61`) - and the bind's anim id poses geometry without picking it. Not a positional band rule (`pack_index = obj_idx - 5` for ids `93..=118`): Rim Elm cell `(30, 17)` carries object id `99` whose record `+0x10 = 2`, and the retail GPU prim pool draws that cell from env-pack mesh 2 (`cba = 0x7D00` / `tsb = 0x000C` and the UV set match byte-for-byte).

NPCs and event triggers ride a sibling path (`FUN_8003a1e4`, partition-1 records, the `0x7F,0x7F` parked-sentinel decode). The actor pool they draw from holds **143 slots** of `0xD8` stride (`FUN_800203EC` seeds the free stack `0x8E` down to `0` inclusive; list heads `0x8007C34C..0x36C`) - see [`field-ambient-fx.md`](../field-ambient-fx.md).

Parser: [`legaia_scene_formats::field_objects`](../../../crates/scene-formats/src/field_objects.rs) (`parse_placements` + `pack_mesh_index`); the engine reads it via `Scene::field_object_placements`.

<a id="the-object-bind-which-sweep-owns-the-object-and-its-rest-pose"></a>

## The object bind

A placed record becomes an actor through **one of two sweeps**, never both.

| | Init sweep `FUN_8003a55c` (SCUS) | Window sweep `FUN_801d7b50` (field overlay) |
|---|---|---|
| Runs | once at scene init, over the whole grid | on every camera re-centre, over the region box |
| Gate | the anchor tile must resolve a kind-1 bind (`func_0x801d5630(1, anchor_col, anchor_row)`); a miss skips the tile | the anchor tile must **not** carry cell bit `0x400` (`801d7ccc: andi v0,v0,0x400` -> `bne` skips) |
| Script | the bind's **flat** record (see below): base into `actor+0x90`, post-header offset into `+0x9E`, trailing header byte into `+0x5C` | none; `+0x5C == 0` |
| List | the actor list `FUN_801cf754` builds collision candidates from | the scene control block's `+0x24` list, which no collision routine reads |

A bound record's header is `[u8 n][n*2 name bytes][u8 anim_id]`.

<a id="the-record-byte-is-a-flat-index"></a>

### Record index

The sweep sums the three partition counts (`0x8003A800..0x8003A848`) and indexes one table of 24-bit record offsets with the trigger's byte (`0x8003A854..0x8003A878`), so a trigger past partition 0 binds a partition-1 or -2 record. Most scenes bind only partition 0, but `urudre3`'s partition 0 holds `28` records and the trigger on tile `(86, 106)` names record `28`, the first of partition 1: the wardrobe in Songi's room, which the `urudre3_songi_room` capture holds as an actor with `+0x50 = 28`, `+0x9E = 8` and draw kind `5`. `edbalden`'s triggers name partition-1 records too. Port: `legaia_engine_scene::field_env::object_binds`; pinned by `engine-scene/tests/field_object_flat_record_binds_disc.rs`.

The window sweep differs in four more ways, all mirrored by the port `legaia_engine_field::field_regions::window_rebuild_spawns_resident`:

- **It is bounded.** Both loops run over the scratchpad region box `0x1F800384..0x1F800387` (`[x0, z0, x1, z1]`, latched by `FUN_800180EC`), half-open (`while t < limit`), so an empty or inverted box spawns nothing.
- **It frees first.** It walks the whole `+0x24` list and releases each entry, including the mesh buffer of any actor whose `+0x10` carries bit `0x800`.
- Y comes from the walk grid. It reads the collision byte at `.MAP +0x4000 + tile_x + tile_z * 0x80`, takes its low nibble through the LUT at `0x1F80035C`, then adds the descriptor's `+0x2`.
- **Two enable gates.** `_DAT_8007b868 & 2` and `_DAT_8007b8b8 != 0` each skip the whole sweep, and it resets the spawn counter `_DAT_8007b924` either way. Both are unreachable in retail: `_DAT_8007b8b8` is cleared by the initializer's epilogue before any mid-scene re-centre, and `_DAT_8007b868` is the dev menu's `CLOSED` word, held at `0` ([`world-map.md`](../world-map.md)).

<a id="when-the-window-sweep-runs"></a>

### Window sweep

It has two callers, the camera re-centre routines `FUN_80017DD4` (`jal` at `0x80017E14`) and `FUN_80017EC8` (`0x80017F08`). Both store the scroll-origin pair `0x1F8003F8` / `FA`, call `FUN_800180EC(tile_x, tile_z)` to re-latch the region box, run the sweep, then poll the empty stub `FUN_8002B96C` once per cell of a `32 x 32` window. `FUN_80017DD4` is the field initializer's window install (`0x801D6ECC`, on the seat tile).

`FUN_80017EC8` is every mid-scene re-centre: the `0x23` `MOVE_TO` and `4C 51` player arms (`0x801DEC9C` / `0x801E1A58`), the kind-0 warp landing (`0x801D1FE0`), the leader swap (`0x801D2BC0`), and three sites the engine does not model - the player arms of `FUN_801D03A4` (`0x801D0484`) and `FUN_801D4908` (`0x801D4990`), and a dev-menu row handler (`0x801EA7A4`). So the list follows the camera's re-centres, not the player's tile: walking across a region boundary keeps the old list, and a door warp into an interior brings the interior's placements in.

A house door is usually not a warp but a door object whose record teleports the player with a cross-context `0x23` (or `4C 51`), and the re-centre comes from that op's player arm: `0x801DEC74..0x801DECA0` compares the target actor against the player context `*(0x8007C348 + 0x1C)` and only then calls `FUN_80017EC8(op[0] & 0x7F, op[1] & 0x7F)`. The engine runs that record on contact, so its `A3 F8` re-centres through the same player arm of the field host.

Without that re-centre, leaving a house keeps the interior's box and every window-owned placement outside it stays hidden under retail windowing - Jeremi's street slabs outside the inn, Rim Elm's riverside cliff piece and cavern shell - until something else re-centres (a kind-0 warp such as Rim Elm's cave, or a scene change). Pinned by `crates/engine-scene-host/tests/field_door_recentre_disc.rs`.

<a id="the-two-sets-partition-every-placed-record"></a>

### Coverage of the two sweeps

Across `town01` / `town0c` / `koin3` / `map01`, every placement whose anchor tile carries a bind trigger also carries `0x400` (37 / 58 / 6 of them), and every placement without one has the bit clear (9 / 5 / 0). Rim Elm's cavern shell (record `168` at cell `(32, 93)`, env mesh `72`, a ~3100 x 4000-unit chamber) is the window sweep's; reading the bind as a spawn gate deletes the cave interior. The init sweep's half is live-verified against a Rim Elm capture: its 37 static-object actors are exactly `town01`'s 37 bound placements, each with `+0x5C` equal to the anim id its bind resolves.

The anim id decides how the mesh is drawn.

- `+0x5C == 0`: draw kind `5`, the single-transform arm `0x8001B1A8` of `FUN_8001ada4` - every TMD object of the mesh with the actor's one transform. Right for a single-object prop.
- `+0x5C != 0`: the anim tick `FUN_800204f8` binds scene-ANM record `anim_id - 1` (bundle base `DAT_8007b75c`) into `actor+0x4C` and flips the actor to draw kind `1`, whose walker `FUN_8001b964` applies the clip's per-bone rigid transform to each TMD object and refuses to draw unless bone count equals object count.
- Draw kind `0` (descriptor flags without bit `0x2`) exists and never draws: the dispatcher indexes an 11-entry table by `kind - 1` (`0x8001AE68..0x8001AE70`), and `FUN_800204F8` returns at its `blez` (`0x8002052C`) before the store that would flip it to kind `1`.

So a **multi-object placed prop is posed, not stamped**: its TMD objects are the clip's bones, and the clip's frame 0 is the rest state. Rim Elm's searchable cupboard (object id `230`, env mesh `15`) is three objects driven by a 3-bone, 30-frame clip whose frame 0 closes the doors flush. Drawn unposed, the doors hang at the cabinet's mid-depth and sink through the floor.

<a id="the-other-descriptor-bits-do-not-change-on-screen-pixels"></a>

### Other descriptor bits

Flags `0x1000` is read after the on-screen probe `FUN_8001B73C`: a miss with the bit set skips the draw. The two `+0x74` bits make the colour word's high byte non-zero, which the prim dispatcher `FUN_80043390` reads as a blend argument (`0x800433C0..0x800433CC`): far colour from the low 24 bits, `IR0` cleared (`0x800434D4`), the depth-cue handler bank, ABR `0`, no semi-transparency - a depth cue at `IR0 = 0`, the identity. Across the disc's window placements two have kind `0` (`ropeway` descriptor `122`, `suimon` descriptor `233`); none carries flags `0x1000`.

### Port

`legaia_engine_scene::field_env::object_binds` (bind lookup + header decode; anchor tile `Placement::anchor_col` / `anchor_row`) and `resolve_placed_env_draws` (`EnvDraw::anim_id`); disc-gated `crates/engine-scene/tests/field_object_binds_disc.rs`.

`World::recentre_field_window` (`world/static_window.rs`) is the re-centre pair: it re-latches the box through `refresh_region_attributes` and re-plans the list against the `.MAP` descriptor region held on `FieldTerrain::static_window`. It runs from the field entry, the warp landing, the `0x23` / `4C 51` player arms, the leader swap, and a host debug seat (`LEGAIA_SEAT`, `play_debug_seat`). Both play hosts ask one kernel per placed draw, `field_env::placed_draw_live`: a bound draw is always live; a window-owned one is live only while the list holds a drawn actor for it, under the `retail_static_window` option.

That option **defaults on** in both hosts, because window-owned props are other sub-areas' scenery: `retona`'s cloud bowl (env pack 37, a `5550 x 2971 x 5754` shell) otherwise covers the cave the `retona_field_card_boot` player stands in. At `town01`'s seat it hides 7 of 46 placed draws, at `vell`'s 62 of 105. The cost is retail's own pop-in on a region change without a re-centre; off draws the whole map. Disc-gated: `crates/engine-scene-host/tests/field_static_window_disc.rs`, which also checks that the two sweeps partition every drawn placement.

The per-cell ground and decoration passes read a second window, the camera's visible tile window at `0x1F8003E8..EB` ([`encounter.md`](../../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb)), which the port tracks (`Camera::zone.view_window`) and crops by at retail framing (`engine-scene::field_view_window`, `World::toggles.view_window_crop`); see [engine.md](../engine/fidelity.md#the-visible-tile-crop-follows-the-framing).

<a id="the-door-swing-how-a-bind-script-drives-the-clip"></a>

## The door swing

The bind record **is** the prop's field-VM script, and running it is what opens a door. Its passes are delimited by the `0x21` park opcode, and it drives the clip through the anim control word `actor+0x62` plus the rate `actor+0x6A`.

The per-frame advancer is `FUN_800204f8` (called from the actor tick `FUN_80021df4`). It rebinds `actor+0x4C` whenever the requested id `+0x5C` differs from the bound id `+0x5E`, then walks the **frame cursor** `actor+0x68`, which is in **1/16-frame units** (`FUN_8001b964` poses from `(i16)(actor+0x68) >> 4`). The step is `actor+0x6A`, scaled by the clip's own `clip[1] & 1` / `clip[6]` divisor when set, times `DAT_1F800393`. It latches the end once the cursor reaches `frames * 16 - 1` (`0x800206E4..0x8002072C`).

| `+0x62` bit | name | effect in `FUN_800204f8` |
|---|---|---|
| `0x0002` | hold | skip the cursor advance - the clip freezes |
| `0x0008` | clamp | stop at the clip's end; clear = wrap (loop) |
| `0x0080` | reverse | count the cursor down instead of up |
| `0x0100` | end | latched by the tick when the cursor reaches an end |
| `0x0200` | restart | consumed by the next tick: snap to frame 0 (or the last frame, reversed) |

| Field-VM op | Effect |
|---|---|
| `0x2B <bit>` / `0x2C <bit>` / `0x2D <bit>` | set / clear / test-and-spin a bit of `actor+0x62` (the per-actor flag word `+0x10` is `0x31` / `0x32` / `0x33`) |
| `0x4C` nibble-4 sub-1 (`4C 41`) | rate: `+0x6A = max(1, operand >> 1)` |
| `0x4C` nibble-3 sub-5 (`4C 35`) | `+0x62 = (+0x62 & !reverse) \| 0x20A` - restart at frame 0, one-shot, **hold** |
| `0x4C` nibble-3 sub-6 (`4C 36`) | `+0x62 \|= 0x28A` - restart at the last frame, reversed, one-shot, hold |
| `0x22 <id>` | SET_ANIM: `+0x5C`, forces a rebind via `+0x5E = 0xFFFE`, picks draw kind `1` / `5` by whether the id is non-zero |

An actor is born with the placed-object template `DAT_80073E70`'s `+0x62 = 0x0015` (no hold, no clamp: **looping**) and `+0x6A = 0x10`, which `FUN_8003a55c` halves to `8`. The passes:

- **Spawn.** `FUN_8003a55c` runs the record's prologue itself, one op at a time through the dispatcher `FUN_801DE840` (`0x8003A914..0x8003A95C`), stopping after an executed `0x21`, on a cursor that did not move, or before a text byte. A door's is `4C 41 <rate>` then `4C 35`: rate `16` (one frame per tick), then reset-and-hold. The door is shut and frozen. A prop with no `4C 35` keeps the looping template flags and turns forever - Rim Elm's windmill.

  Because the pass is a VM run, a story-flag test in it picks the arm and its flag writes land: `korb3`'s stones (P0[3..9], P0[23], P0[24]) clear their flag, test `0x403` and either hold shut and park on the `0x21` the touch resumes from, or raise the flag and park in an idle loop.

  A fight does not undo a stone. The back-from-battle arm of `FUN_8003AEB0` jumps from `0x8003B650` to `0x8003B9A8`, past both spawn loops (`0x8003B8D4`, `0x8003B908`), so the flag-clearing pass does not run again. The system script does (`FUN_8003AB2C` at `0x8003BAD8`): `korb3`'s `P1[0]` walls all seven gates up and reopens each one whose flag stands.
  The maze has no dead end either: from every order of stones, bands and fights the party can still get out and on (`engine-session/tests/korb3_gate_maze_disc.rs`).

  Each gate draws an electric arc (P0[10..16]). A stone's touch body puts its arc out (`CC <arc> 81`, full black) and ends `21` · `4C 8C C6 FF` · `26 FA FF`, so pressed again it does nothing until its clip stands on frame 0 again; the band behind the gate winds the stone back (`AB <id> 07`, `AC <id> 01`, `AB <id> 03`) and fades the arc in over eight frames. The arc's tint is one pair on the arc's actor, whichever record writes it ([`4C 81`](../script-vm-menuctrl.md#4c-81-the-actor-tint)).

  The port (`field_env::run_spawn_prologue`) takes the parked cursor, the flag writes and the clip words from that run, so a two-state prop poses from the arm its flag picks: Conkram's shell on `map03` (P0[0]) tests `0x4C8` over a `4C 35` arm (frame 0, the lid standing open behind the town) and a `4C 36` arm (its last frame), and a retail capture with the flag clear holds the actor at cursor `0`. The class bits come from the same run, so a door whose "already opened" arm sets `31 00` spawns solid while its flag says shut, and its touch body opens it; only a bank built without a world walks the prologue linearly.

  The class bits land in run order: a `32 <bit>` the pass executes after a `31 <bit>` drops the bit again. `bylon`'s airtight-chamber door (P0[0]) runs `31 00`, tests `0x2A1` and `0x17F`, and with both clear runs `4C 35` / `32 00`, so it spawns solid; counting only the sets left it walk-through, and the party passed the door without the button's dialogue or the lever (P0[5]), so `0x293` was never raised.

  `rikuroa`'s barricade (P0[1]) is the case that showed it: only its `0x142` arm carries the `31 00`, so read off both arms it spawned exempt yet posed shut, the player walked through the closed gate before Caruban, and its touch body (the fade, the swing, the `31 00`) never ran. Disc-gated `engine-session/tests/rikuroa_barricade_disc.rs` pins it.

  Every bound object whose `31 00` hangs on a flag arm, from each prologue's disassembly (the test jumps when its flag is set). *Walk* objects open on body contact; *press* objects carry `31 1E` (the interact-gated class) and open only on the facing probe:

  | Objects | Touch | Walk-through (`31 00`) when |
  |---|---|---|
  | `bylon` P0[3, 4, 22, 24..27], `edbylon` P0[3, 22, 24..27] | walk | `0x2A1` set and `0x2AC` clear |
  | `bylon` P0[0] (the airtight-chamber door) | press | `0x2A1` or `0x17F` set (the lever P0[5] raises `0x17F` and opens it) |
  | `bylon` P0[15], P0[17] (the wing rooms' north doors) | press | `0x2A1` set, or `0x180` (P0[15]) / `0x181` (P0[17]) set |
  | `bylon` P0[16], P0[18] (the wing rooms' south doors) | walk | `0x180` (P0[16]) / `0x181` (P0[18]) clear, or `0x2A1` set |
  | `bylon` P0[19], P0[20] (the hall doors to the wings) | walk | `0x2A1` set; P0[19]'s touch opens it once `0x2A0` is up, P0[20]'s never does |
  | `cave01` P0[0] | walk | `0x15E` set |
  | `dolk` P0[15..18] (Sunrise and sister gates) | press | `0x270..0x273` set (the touch inserts the key) |
  | `jiji` P0[1] | walk | `0x206` set |
  | `map01` P0[6] | walk | `0x2C5` or `0x19A` set |
  | `retock` P0[15..17] | press | `0x357` clear |
  | `rikuroa` P0[1] | walk | `0x142` set |
  | `taiku` P0[1], `taiku2` P0[1] | press / walk | `0x508` set |
  | `taiku` P0[5] | walk | `0x519` set (and it parks off-map) |
  | `tower` P0[0] | press | `0x1C6` set |
  | `vell` P0[1] | press | `0x2AE` set |

  `bylon`'s west wing is an airlock. Walking in through the hall door P0[19] raises `0x180`, opens P0[19] and the north door P0[15] and shuts the south door P0[16]; the wing switch P0[12] then shuts P0[19] and P0[15], clears `0x180` and opens P0[16], the way out to West Voz. Pressed with `0x180` clear it does the reverse.

  Another script can open an object too: a switch's body runs `B1 <object> 00`, the `31 00` aimed at that object's channel. `bylon`'s wing switches P0[12] / P0[13] open P0[16] / P0[18], the north entrance (`map01` P2[11]) having raised `0x180` / `0x181` and shut them; `jiji` P0[3] opens P0[1]; `cave01` P2[13] opens the rock P0[0]; `taiku` P2[12] opens P0[5]. The write lands on the object's channel word, and the port carries it to that placement's prop (`prop_interact::poke_object_prop_cflags`), from a field-VM run and from a cutscene timeline alike, so the opened object stops blocking at once.

- **Touch.** Resumed when the player's body hits the prop (`FUN_801cfc40` links the pair, `FUN_801d5b5c` posts the engagement, the dialog SM `FUN_80039b7c` runs the parked script). A house door's pass is a creak (`0x36` sub-`0x8000` -> the SFX cue player `FUN_80035b50`), then `2C 07` / `2C 01` / `2B 03` (clear reverse, **clear hold**, set clamp), then **`31 00`** (the door leaves the collision candidate list as the swing starts), then `2C 08` / `2D 08`, which spins until the tick latches the end. The clip plays forward and clamps open; the opened door neither blocks nor re-fires.
- **Search body.** Rim Elm's cupboard continues past that spin: a `70 xx` searched-flag guard, `50 xx` flag SET + `39 xx` GIVE_ITEM, the `0x1F` message segments (found / empty, with the `C2` item-name escape), and only then the closing segment (`2B 07` / `2C 01` / `2B 03`, set reverse and play again). Because the script resumes only when the pager returns, the doors swing shut **after the message is dismissed**.
- **Locked doors** (`town01` P0[1]) are the same shape with story-flag arms: while locked, the touch pass shows "The house is locked..." and never reaches the open ops or the `31 00`, so a locked door stays solid.

Live PCSX-Redux Rim Elm captures read those words back off the actor list: a resting door is `+0x62 = 0x001F` / cursor `0`; the door the player stands at is `0x011D` / cursor `479` (`= 30 * 16 - 1`); one that has played back shut is `0x019D` / cursor `0`. The scene's NPCs sit at the untouched template `0x0015`.

### Port

`legaia_engine_scene::field_env`: `PropAnim::tick` (the `FUN_800204f8` arithmetic), `decode_prop_program` (the record's spawn / touch command shape + the `0x31` class bits), and `PropAnimBank`, one cursor **per placement** plus each prop's record, parked cursor and `+0x10` word. The touch / interact dispatch runs the record through the field VM ([engine model](collision-engine-model.md)). Hosts keep the baked frame-0 mesh for a prop at rest and re-pose only running clips.

The bank also holds the **unposed** interact-gated binds. `FUN_8003A55C` copies the header's anim byte into `+0x5C` (`0x8003A8DC`) without branching on it, so a bind whose anim byte is `0` is still examined for its record. `rikuroa` P0[2], the Genesis Tree, has no clip: its body polls `0x28A` / `0x142`, and examining it after Caruban spawns P2[53], the revival that carries the party down to `map01`.

An unposed entry gets a one-frame stand-in clip that never draws. An unposed touch-class object (a door marker) is banked the same way, so its contact resumes its record. Disc-gated: `crates/engine-scene-host/tests/field_prop_anim_disc.rs`. Raw record evidence: `cargo run -p legaia-engine-core --example dump_prop_scripts -- town01`.

<a id="npc-clips-use-the-same-cursor"></a>

### NPC clips

Each bound NPC clip has a cursor in `World::npcs.clip_cursors` (a `PropAnim`), stepped by `World::tick_npc_clips` once per field frame under the actor's own `+0x62` word (the spawned channel's `ctx.local_flags`), with the end latch written back; the world's `FieldClipPlayer` for the slot (`World::npc_clip_players`, which both hosts draw from) is posed from it (`World::sync_npc_clip`) and rotate the model to the live heading `World::npcs.headings`.

The **treasure chest** is the common case: a partition-1 actor (`宝箱N`, player-bank model `0xF4`) whose spawn script binds the lid clip (`22 17`), then branches on its opened flag to `4C 35` (held shut) or `4C 36` (held open); its touch body unholds and clamps the clip and spins on `2D 08` before the item box opens. The talk ends on the `0x21` behind the grant (`39 <item>`, `50 <flag>`, `21`), and the next touch resumes there, on the jump to the "The treasure chest is empty!" loop ([the interaction cursor](../script-vm/dialogue.md#the-interaction-cursor-one-record-two-consecutive-scripts)). Pinned by `engine-scene-host/tests/field_chest_lid_disc.rs` and `field_pickup_once_disc.rs`.

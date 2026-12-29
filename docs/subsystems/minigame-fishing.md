# Fishing minigame

Fishing is one mode of the minigame-hub overlay family: the player casts with a power meter from the shore of a pond, reels in a rhythm to attract a bite, and then brings in the hooked fish while watching a tension gauge. A landed fish pays fishing points, which the venue's prize counter trades for items. The points, the best catch, the equipped lure and rod and a lifetime cast counter are kept in the save block.

The retail code is PROT entry 0972 (`data\OTHER1`), loaded at the slot-A overlay base `0x801CE818`. The fishing-specific code occupies roughly `0x801CF000..0x801D8000`; the band above it uses the shared field / actor / move VMs ([`script-vm.md`](script-vm.md), [`actor-vm.md`](actor-vm.md), [`move-vm.md`](move-vm.md)).

The port runs the whole game as one session type, `PondSession`, on all three hosts: the native `play-window`, the browser play page and the site's standalone minigames page.

Sections of this page:
[At a glance](#at-a-glance),
[Entry from the field](#entry-from-the-field),
[State machine](#state-machine),
[Reel input](#reel-input),
[Species selection and the band-4 gate](#species-selection-and-the-band-4-gate),
[Tension and the fight](#tension-and-the-fight),
[Per-species parameter table](#per-species-parameter-table),
[Catch scoring and the result plate](#catch-scoring-and-the-result-plate),
[No-lure screen](#no-lure-screen),
[Point exchange (prize shop)](#point-exchange-prize-shop),
[Fishing actors and scene render](#fishing-actors-and-scene-render),
[HUD](#hud),
[Scene geometry helpers](#scene-geometry-helpers),
[VA aliasing in this band](#va-aliasing-in-this-band),
[RAM state](#ram-state),
[Engine port](#engine-port),
[Cast and line](#cast-and-line),
[Open questions](#open-questions),
[Case notes](#case-notes).

## At a glance

| What | Where |
|---|---|
| Overlay | PROT 0972, base `0x801CE818`; venue scene bundle `other1` (raw CDNAME `#define other1 1195`, extraction entries 1193..1197) |
| Entry | Field-VM op `0x3E` with `op0 = 100` -> game mode `0x18` (24), `sub_id 0`; init `FUN_801CF070` |
| Mode driver | `FUN_801cf3bc` - state word `DAT_801d926c`, jump table `0x801CEBE0` |
| Lure / bite tick | `FUN_801d26cc` - band roll, strike roll, species pick, line packet, line-break and reel-in exits |
| Fish AI + tension | `FUN_801d4004` - gauge `DAT_801d9168`, `0..0x1000` |
| Cadence recogniser | `FUN_801d3db4` over the templates at `DAT_801d87d4` |
| Scoring + result plate | `FUN_801d5298` |
| Species table | `0x801D81A4`, 10 records, stride `0x28` |
| Spawn tables | `0x801D8334` (Buma) / `0x801D8434` (Vidna), `8 x 8` u32 |
| Prize tables | `0x801D8088` (Buma) / `0x801D80D0` (Vidna), 6 rows, stride 12 |
| Persistent state | `_DAT_8008444C..0x8008446C` in the save block ([RAM state](#ram-state)) |
| Parsers | `legaia_minigame_formats::fishing_species`, `fishing_exchange`, `fishing_sprites`, `fishing_captions` |
| Rules port | crate [`engine-fishing`](../../crates/engine-fishing/README.md) (`legaia_engine_fishing::fishing*`) |
| World / scene port | `engine-minigame-scenes`: `fishing_venue`, `fishing_scene`, `fishing_rod`, `MinigameState`; `engine-core`: `fishing_venue::tick_fishing_venue_on_host`, `fishing_hub`, `fishing_exchange_input`, `World::tick_fishing` |
| Draw port | `engine-ui`: `fishing`, `fishing::sprite`, `fishing::exchange`, `fishing::line`, `fishing::rod` |

Dump files are `ghidra/scripts/funcs/overlay_fishing_<addr>.txt` for every `FUN_801cxxxx` / `FUN_801dxxxx` named on this page.

## Entry from the field

The pond is reached by the **mode-24 minigame door-warp**: field-VM op `0x3E` with `op0 = 100` (`sub_id 0`), which sets game mode `0x18` (`OTHER INIT`) and loads PROT 0972. The mechanism, its `sub_id` -> overlay table and the return warp are in [`script-vm.md` § 0x3E WARP](script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp). The port's id decoder is `legaia_engine_mode::minigame_entry::MinigameSubId`; the mode pair is `GameMode::OtherInit` / `OtherMode` (`crates/engine-mode/src/mode.rs`).

This op is the only entrance. There is no menu entry and no dedicated opcode, and the venue bundle `other1` has almost no field-VM script of its own. A disc-wide walk of every scene MAN finds the fishing door at two sites, both signboard placements on the overworld: `map02` P1[7] and `map03` P1[19]. Census test: `crates/engine-scene/tests/minigame_entry_census_disc.rs`.

The `0x3E` is the last op of the signboard's **interaction record**, not something the board does on contact. The action button runs that record through the field's interaction probe and dialog SM (`FUN_801CF9F4`, `FUN_80039B7C`), which the overworld shares with every town. Before the warp it refuses if the lake is frozen (`map03` only, system flag `0x378` clear), if the party has no rod (`0xA0..0xA2`) or no lure (`0x9D..0x9F`). Each is tested with `4C DC` over the bag and the party's equipment. It then shows a yes / no question, and on yes runs a white fade and a 48-frame wait. The record table and the port's path are in [`world-map.md` § Talk-to](world-map/entity-tick.md#talk-to-the-action-button).

The entry is the ordinary scene-backup -> overlay-load -> return-to-field sequence of any mode-24 minigame, so the game returns to the exact field state it suspended.

The driver `FUN_801cf3bc` has no `jal` caller. It is the `+0x08` tick word of the static 24-byte actor template at `0x801D8FF4`. The sub-id-0 init `FUN_801CF070` spawns an actor from that template (`jal FUN_80020DE0` at `0x801CF22C`); the per-frame pool walk reaches it through `jalr actor[+0x0C]` in `FUN_8002519C`.

**BGM.** The init `FUN_801CF070` releases the field source (`FUN_800266E0(0x8007052C)` at `0x801CF26C..0x801CF274`) and loads two tracks of its own into the asset buffer `_DAT_8007B85C` through the streaming loader `FUN_8001FC00`: raw TOC `0x3EF` (extraction 1005, track `2017`) at the buffer's head (`0x801CF2CC..0x801CF2E0`) and raw TOC `0x3F9` (extraction 1015, track `2027`) `0x32000` bytes in (`0x801CF2F8..0x801CF30C`). Both play on the battle sound source `0x8007056C`.

At the strike the second track starts: the lure tick stops the source, installs category 5 from `+0x32000` through the chunk installer `FUN_8001E54C` and restarts it, raising the latch `0x801D92A4` (`0x801D360C..0x801D3664`). When the catch showcase opens (state `0x20`, `0x801CFD84..0x801CFDD4`) or the shore returns (state `0xA`, `0x801CF7E0..0x801CF82C`), the session starts the venue's track again from the buffer's head and clears the latch. The latch starts at `-1` (`0x801CF358`), so the shore's first arrival also starts the venue's track.

The venue therefore plays `2017` regardless of the previous scene's track. In every library state at the shore, the hub, the tackle and the exchange, source 5 is on `2017`, and the track word still has the departure's value (`2000` from the `map02` signboard, `2016` in `minigame_fishing`). In `minigame_fishing_retail_catch_lift`, which is after a strike, it is on `2027`. A capture across a hook (`autorun_fishing_hook_audio`, from `minigame_fishing_retail_lure_cast`) shows the latch rising on the strike's frame. It identified the bytes at `+0x32000` as extraction 878 and those at the head as 1005, but the init's own load gives 1015 for the first.

The hook theme fades out during the lift. The line actor `FUN_801D4948` switches on its sub-state word `DAT_801D91C8` (`0x801D4A24..0x801D4A58`). Sub-state `4`, the landed fish's celebration, tests its `+0x22` timer first (`0x801D4AF4`): on the arm's first frame, where it is still zero, it passes the battle source's sequence (`lh 0x576` = `0x8007056C + 0xA`) to the decrescendo shim `FUN_80062004` with `0xFF` over `0xC8` vsyncs (`0x801D4B04..0x801D4B18`) and clears the stage word in the delay slot. The shim clamps the amount to the level, so the hook theme fades to silence during the lift. In `minigame_fishing_retail_catch_lift`, `2027` is at sequence volume `1`.

Port: on `PondEvent::Landed` (the same frame `LineActorSim::land` enters sub-state `4`) `World::fishing_hook_music` raises the engine's `BGM_SUB_OP_ENGINE_DECRESCENDO` with `0xC8`, which the host router passes to the director's `decrescendo` (`Sequencer::set_decrescendo`, the shim's port).

Port: the door warp releases the field track (`World::silence_for_minigame_bgm`, which remembers the departure's track for the return). `World::fishing_hook_music` starts `FISHING_HOOK_BGM_ID` (`2027`) on `PondEvent::Hooked`, and starts `FISHING_VENUE_BGM_ID` (`2017`) again the tick after the venue camera driver reaches the showcase (`VenueCameraDriver::showcase_opened`, on retail's gate `catch_showcase_due`) or on `PondEvent::Recast`. Driven through a catch (`fishing_catch_body_disc::the_hook_theme_gives_way_as_the_showcase_opens`) it restores `273` vsyncs after the landing.
The first arrival's start is `World::fishing_shore_replay`: on the session's first shore tick (the latch's `-1`; state `0xA`'s `beqz` falls through once, `0x801CF7E0..0x801CF830`) it raises the engine's restart word `BGM_SUB_OP_ENGINE_RESTART` with the venue's track, which the host router (`SceneHost::route_bgm_events`, both play hosts) turns into a stop and a start. The rod / type select ahead of the first `0xA` is not modelled, so the replay lands on the session's first tick; the minigames page, which runs a `PondSession` with no world, plays the venue's track from the start (`MinigameSubId::standalone_bgm_id`).

**Vibration.** The session head zeroes both motor words `_DAT_8007B92C` / `_DAT_8007B930` every frame, then, with the options screen's Events vibration row On (`_DAT_800845A8 == 0`), copies the venue's rumble pair `DAT_801D90E0` / `DAT_801D90E4` into them (`0x801CF3F4..0x801CF41C`). The driver tail refills the pair from the hooked fish's surge `DAT_801D90F4` as `surge / 8` and `surge / 4`, rounded toward zero (`0x801D0344..0x801D0380`), so both motors follow the fish's pull.

Port: `World::fishing_motor_copy` on the shared rumble state, compared with the routine in `retail-exec/tests/fishing_cadence.rs` (`the_session_drives_the_motors_off_the_surge`).

### Venue select

The mode-24 entry `FUN_80025980` backs the departure scene's id word `_DAT_80084540` up into `0x8007BAC4`. State `1` of the driver compares that backup against two immediates (`0x801cf5a4..0x801cf5d0`):

| `_DAT_8007BAC4` | Scene | `DAT_801d90d0` | Venue | Anchor tile | Pond area in `other1` |
|---|---|---|---|---|---|
| `0x187` | `map03` (Karisto) | `0` | Buma | `(0x25, 0x54)` | fenced wooden deck on a grassy pond, mountain backdrop (high-Z half) |
| `0xF4` | `map02` (Sebucus) | `1` | Vidna | `(0x2E, 0x23)` | rocky-shore blue pool with two rock islets (low-Z half) |

The same state latches the region box at the anchor tile (`jal 0x800180EC` at `0x801CF65C`), and the floor pass `FUN_801d6bbc` spawns a placed record only inside it (`0x1F800384..87`, the loops at `0x801D6C74..0x801D6ED8`), so a venue does not draw the other's half: Vidna's box is `[11, 28, 93, 66]` in `minigame_fishing_retail_shore`, which leaves out Buma's mountains and bank at rows `102..110`. Those three records are `other1`'s only placed ones, so Vidna's floor list (`*0x8007C36C`) is empty and its spawn count `0x801D90A4` stays `0` in the retail Vidna states.

Port: `legaia_engine_minigame_scenes::venue_floor::floor_pass_cells`, the selection the fishing surface's env bake keeps; the standalone minigames page bakes each venue through it too and swaps the bake on a venue change (`fishing_scene_select_venue`).

Any other value leaves the variant unchanged. The immediates are the raw CDNAME `#define`s of the two scenes whose scripts carry a fishing door. The variant then selects the [prize page](#point-exchange-prize-shop) (`PTR_DAT_801d90b8`) and the [spawn page](#venue-spawn-tables) (`PTR_DAT_801d9114`). Both pond areas are in the bundle's one map; the area column follows from the anchor tile's Z.

Port: `fishing::venue_for_departure_scene`, applied by `SceneHost::enter_fishing_from_overlay` to the still-loaded departure scene.

### Entry rod and lure

The init checks which rods the party owns before anything reads the rod. It keeps the persistent index `_DAT_80084454` if the party has that rod, otherwise steps forward with wrap, and ends at `0` if the party has none (`0x801cf35c..0x801cf39c`). The lure gate `FUN_801d712c` does the same for the lure cell `_DAT_80084450` over inventory ids `0x9d..0x9f` (`func_0x80042f4c`). It also sets the persistent lure index to an owned lure, so the HUD's lure label can change without any menu input.

Port: `fishing::entry_rod_index` and `select_owned_rod`. `World::resolve_fishing_entry_rod` writes the corrected index back and passes it as the session's `rod_stat`, so the [tension divisors](#tension-and-the-fight) and the HUD's rod row read one value. Every entry runs it through `World::enter_fishing_session`.

## State machine

`FUN_801cf3bc` switches on the mode-state word `DAT_801d926c` through the jump table at `0x801CEBE0`, then runs a [shared tail](#shared-tail). State values are sparse; many states `+1` to advance. The lure tick `FUN_801d26cc` runs from the actor side of the loop and writes the state word too.

```mermaid
stateDiagram-v2
    state "0x00 grant tackle" as s00
    state "0x01 scene setup" as s01
    state "0x32 restart" as s32
    state "0x0A run-loop init" as s0a
    state "0x0B fade in" as s0b
    state "0x0C idle shore" as s0c
    state "0x0D wind-up" as s0d
    state "0x14 power meter" as s14
    state "0x15 lure in flight" as s15
    state "0x19 lure in water" as s19
    state "0x1E rod recover" as s1e
    state "0x20..0x22 landing and result" as s20
    state "0x28 line-break banner" as s28
    state "0x64..0x7A hub menu" as s64
    state "0x96 no lure" as s96
    state "0xC8 exit fade" as sc8

    [*] --> s00
    s00 --> s01: confirm
    s01 --> s32: falls through
    s32 --> s0a
    s0a --> s0b
    s0b --> s0c: fade done
    s0b --> s96: no lure owned
    s0c --> s0d: Cross or Square edge
    s0c --> s64: Triangle or Select edge
    s0d --> s14: about 12 frames
    s14 --> s15: power locked
    s15 --> s19: lure lands
    s19 --> s32: reeled in, no fish
    s19 --> s1e: reeled in, fish on
    s19 --> s28: line breaks
    s1e --> s20: rod swing done
    s20 --> s0a: result accepted
    s28 --> s0a: banner done
    s64 --> s0a: row 0 or cancel
    s64 --> sc8: row 4
    s96 --> sc8: button edge
    sc8 --> [*]
```

| State | Role |
|---|---|
| `0` | Debug rod / type select. An entry from the field skips to state `1` ([below](#the-tackle-select-is-a-debug-path)). Otherwise it queues a small menu, reads a select edge, and on confirm grants the inventory rod + lure items (`func_0x800421d4` ids `0x9d..0xa2`: Light / Normal / Heavy Lure, Old / Deluxe / Legendary Rod) and advances to `1`. |
| `1` | Scene / actor setup: spawns the [shore party](#the-shore-party-and-the-venue-camera) (`func_0x80020de0`), picks the venue `DAT_801d90d0` ([Venue select](#venue-select)), initialises camera-tint bytes, falls through to `0x32`. |
| `0x32` | Sets state `10`. |
| `10` (`0xa`) | Run-loop init: zeroes the per-cast working set - tension `DAT_801d9168`, depth `DAT_801d9298`, cast power `DAT_801d9274` (seeded `0x40`) and its direction `DAT_801d9278`, the spawn latch `DAT_801d9294`. It also stores the fade level `DAT_801d905c = 0xFF` (`0x801CF874`). |
| `0xb` | Fade-in: takes `step << 4` off the fade level `DAT_801d905c` a frame and, on the frame it goes negative, zeroes it and advances - or jumps to `0x96` when `FUN_801d712c` reports no lure owned (`0x801CF948..0x801CF98C`). Reads no pad. |
| `0xc` | Idle shore. The packed pad edge `_DAT_8007B874 & 0xC0` (Cross / Square, `0x801CF99C`) starts the cast and stores the confirm cue `0x20` into ring slot 0 (`0x801CF9DC..0x801CF9E0`). `& 0x110` (Triangle / Select, `0x801CF9EC`) raises SFX `0x21`, zeroes the menu cursor `0x801D912C` and opens the [hub menu](#the-hub-menu) at `0x64`. |
| `0xd` | Cast wind-up: dollies the camera in over the water ([The fishing camera](#the-fishing-camera)) and adds the frame step to `DAT_801d9054`; once it passes `0xC` (thirteen frames at step `1`) it stores `0x14` and zeroes the power (`0x801CFA60`). The case has no `break`: every wind-up frame falls through into `0x14`'s body, so the meter runs from state `10`'s `0x40` seed and a lock edge during the wind-up throws the cast. |
| `0x14` | Power meter: bounces `DAT_801d9274` between `0x20` and `0x1000`, `0x20` per frame-step. On the `& 0xC0` edge (`0x801CFBA4`) it locks the power, stores the swish cue `0x202` into ring slot 0 (`0x801CFBD8..0x801CFBDC`), clears the line-break latch `DAT_801d91a4`, spawns the rod, lure and line actors, computes the lure spawn point from the locked power and advances to `0x15`. |
| `0x15` | No case of its own: the lure is in flight. The lure tick moves the state to `0x19` when the flown lure's power countdown reaches zero, raising cue `0x204` and bumping the cast counter. |
| `0x19` | Lure in water (sets the allow-leave flag only). The lure tick ends it - see [Fight exits](#fight-exits). |
| `0x1e` | The catch. Clears `DAT_801d90bc`, the surge `DAT_801d90f4` and the catch-HUD word `DAT_801d9058` (`0x801CFD44`), waits for the rod swing word `DAT_801d91ac` to reach `0x14` and the line actor's close-up flag `DAT_801d91b0` to clear (raised as the close-up starts, cleared as its timer passes `0xD2`), then jumps to `0x20`. The engine's camera driver holds the restored camera on the same gate (`catch_showcase_due`). |
| `0x20..0x22` | The catch showcase: `0x20` cuts the camera to a fixed shot of the party, `0x21` tilts it up, `0x22` holds; `0x21` / `0x22` read the result-accept word `DAT_801d90bc`. |
| `0x28` | Waits for the converging banner (`DAT_801d9164`, `FUN_801d7528`, which draws while the timer is under `0xC8`), then returns to `10`. The timer always gains the frame step, and the leave edge is ignored. |
| `0x2d` | Miss / retry bookkeeping: runs the `DAT_801d9268` timer through `FUN_801d6f10`, then back to `0x32`. No store on the disc sets this state ([Open](#open)). |
| `0x64..0x66`, `0x6e`, `0x78..0x7a` | The [hub menu](#the-hub-menu) and its sub-screens. |
| `0x96` | "You have lost the lure" / no-rod end screen; a button edge advances to `200`. |
| `200` (`0xc8`) | Exit: re-runs the lure gate (the no-lure line stays drawn when it fails), ramps a subtractive grey wash `FUN_80024EE4(0, 2, grey)` to black (`DAT_801d90c0` gains the frame step, level `x8` held at `0xFF` from `0x100`) and, once full with the XA drive word `0x8007BC20` idle, plays the leaving cue and tears the mode down. The engine runs the same fade (`PondSession::exit_fade_level`, `World::fishing_exit_fade_push_args`); its venue plays no XA, so the word is idle. |

<a id="the-tackle-select-is-a-debug-path"></a>

**State 0 is a debug path.** It tests the entry word `_DAT_8007B8B8` first and goes straight to
state `1` when the word is non-zero (`0x801CF494..0x801CF4B4`). A mode change from the field to a
minigame stores `1` there (`0x800163E0..0x80016414` in `FUN_80016230`, next mode `0x18` with the
current mode `3`). The word is zero when the overlay is opened from the developer menu, whose init
clears it (`0x801CE9C4` in PROT 0971), and then the select grants a rod and lures. Grade
`disassembly`.

### Game tick

<a id="the-venues-game-tick"></a>

The fishing init stores `2` to the frame-step floor `_DAT_8007B9D8` (`li v0,2` / `sw v0,-0x4628(v1)` at `0x801CF33C..0x801CF344`), so the master frame driver's resolver never writes a step under `2` to `DAT_1F800393` while the venue runs: the driver, the lure tick and the fish tick run once every two vsyncs or slower, each on that step. The dance hall's init does the same with `3` (`0x801CF068..0x801CF070` in PROT 0980).

Above that minimum the step comes from the resolver (`FUN_80016B6C`): each frame's hblanks go into the sixteen-entry ring `0x80084098`, and the next frame's step is the ring's longest entry against `0xF1` / `0x1FF` / `0x2D1` (`1` / `2` / `3`, else `4`). A frame waits `VSync(step)` with the step that the previous frame stored, so it takes that many vsyncs, or more if its own work takes longer ([retail frame cost](../tooling/retail-frame-cost.md)).

The cost of the venue's frames is close to the `0x1FF` limit, so the step changes with the phase. PCSX-Redux films of `minigame_fishing_retail_shore` with the ring beside the pond's words (the [minigame film](../tooling/minigame-film.md)'s driver with the ring's sixteen halfwords and the cursor `gp+0x440` added) read each frame's entry *(captures)*:

| Phase | Vidna entry (hblanks) | Vidna step | Buma entry | Buma step |
|---|---:|---:|---:|---:|
| Shore `0xC`, fade `0xB`, recast `0x32` / `0xA` | `566..636` | `3` | `532..543` | `3` |
| Hub menu `0x64..0x66` | `589..650` | `3` | `541..564` | `3` |
| Wind-up `0xD` | `569..592` | `3` | `528..546` | `3` |
| Power meter `0x14` | `488..504` | `3` for sixteen frames, then `2` | `454..465` | `3`, then `2` |
| Flight `0x15` | `495..510` | `2` | `460..463` | `2` |
| Lure in the water `0x19`, line idle | `487..496` | `2` | `457..460` | `2` |
| `0x19`, a reel pull or the landing's splash live | `505..567` | `3` | `468..531` | `2`, or `3` past about six live rings |
| `0x19`, fish on | `529..714` | `3` | `483..682` | `2`, then `3` as the rings gather |
| Close-up `0x1E` (line-actor sub-state `4`) | `0x2BC` (clamped) | `4`, spans of `5..6` vsyncs | `0x2BC` (clamped) | `4`, spans of `4..6` vsyncs |
| Showcase `0x20` / `0x21` | `494..717` | `4` falling to `2` | `447`..`0x2BC` | `4` falling to `2` |
| Plate `0x22` | `501..516` | `2` | `449..461` | `2` |

While the line is waiting, the step changes because of the lure's rings. Record `0x801D892C` is spawned at the landing and on every frame of a live reel pull or a hooked fish (`0x801D39A4`, [Open](#open)), and each live part adds `8..13` hblanks to the frame (more on a short cast, whose rings are nearer the eye) for the `60..66` vsyncs that it exists. A tap of the reel spawns two or three, enough for step `3` over twenty frames. A fight spawns one a frame and costs about `690`. The driver moves its frame counter `_DAT_8007B798` (`gp + 0x480`, `FUN_80016B6C`'s head) a vsync before it stores the frame's step, and the frame runs on that step.

The step also affects the cast. The spawn is `polar(facing, 200)` scaled by the step (`FUN_801D7BB8`, [The cast and the line](#the-cast-and-the-line)): in `minigame_fishing_retail_lure_cast` the lead is at `4480` facing `0x800` and the spawn is at `z = 4880`, `400` away, because the power was locked at the meter's settled step `2`. In a film that locks after eight meter frames, while the ring still has the wind-up's entries, the spawn is at `5080`, `600` away, at step `3` *(captures)*.

The rolls made once per game tick do not scale with the step: the strike draw, the band re-roll, the line-break roll at the ceiling and the fish tick's draws. At step `3` there are only two thirds as many of them per second as at step `2`.

Port: `PondSession::vsync` runs a game frame when the last one has taken its number of vsyncs, with the step that `PondPacer` gives. `frame_work` estimates the frame's cost from its venue, its phase, the hub, the close-up, the plate's opening frames and the live lure rings (`LURE_RING_WORK`, `LURE_RING_LIFE`, `LANDING_SPLASH_RINGS`), and `PondPacer::end_frame` applies `FUN_80016B6C`'s rule with the minimum `POND_STEP_FLOOR`. Every host runs the pond through it.
Every return to the shore fades in. The break's banner, a reeled-in empty line and an accepted catch all go back through state `10`, so each time the screen goes black and fades in over state `0xB`'s frames: the driver's tail draws the level as a subtractive wash while it is non-zero (`FUN_80024EE4(1, 2, level * 0x010101)`, `0x801D02B8..0x801D02E4`), six frames at the shore's step of `3`. A press during these frames starts neither a cast nor the hub. A [film of a line break](../tooling/minigame-film.md#the-fishing-replay) reads state `10` for four vsyncs and `0xB` for eighteen before the shore's `0xC` *(capture)*. The HUD goes into the ordering table after the wash and draws under it: the film's frames show the labels dark and fading in with the shore *(capture)*.

Port: `PondSession::shore_fade_level`, drawn by both play hosts through `World::fishing_shore_fade_push_args`; the minigames page reads the level through `fishing_shore_fade_level` and subtracts it from its pond and HUD canvases (`drawShoreFade` in `site/js/minigame-fishing.js`).

A press between two game frames is held for the next. The venue's actors (`tick_venue_actors`: the swell, the lead's wander, the camera, the line actor) and the pond's cue clock step on `PondSession::vsync_step`; the overlay's effect parts tick every vsync.
`WorldToggles::fishing_frame_cost` (on by default; `LEGAIA_FISHING_FRAME_COST=0` in the native session) is the switch: when it is off, every frame uses the minimum step, a game frame every second vsync. Pinned by `fishing::pacing::tests`, `fishing::tests::the_shore_runs_at_step_three_and_holds_a_press_for_it`, `the_floor_pace_ticks_every_second_vsync` and `the_cast_spawns_the_lure_where_the_retail_cast_did`.

A minigame film of the shore state with one pad schedule on both sides (a cast tapped at vsync `30`, the meter locked at `140`, the reel held `600..640`, `900` vsyncs) reads `389` game frames on retail and `389` on the port, the last paired frame a vsync apart. With the minimum step the port runs `437` and is `75` vsyncs ahead by the end. Per phase the port matches the film's frame counts (shore `11`, wind-up `5`, flight `17`) and its water frames' steps (`70` of `327` at `3` against retail's `69` of `326`). Fitted over three films, the ring model calls the next water frame's step right on `95%` of frames.

The two ponds draw different ground, so `pacing::venue_work` has a cost table for each (`BUMA_WORK`, `VIDNA_WORK`) and one cost per ring. Over films of a Buma catch and a Buma reeled wait, the ring model predicts the next step correctly on `.959` of the lure-in-water frames with Buma's table, and on `.641` with Vidna's *(captures)*.

The result also depends on the emulator core used for the recording. The interpreter, which breakpoint films need, costs about `8` hblanks more per frame than the recompiler. This raises Vidna's flight from `504` to `512`, past the `0x1FF` limit, so the flight runs at step `3` in such a film. The tables use the recompiler's values.

On a console the frames cost less. Mednafen's ring over a Buma shore, cast and reeled line (`minigame_fishing`) holds `390` hblanks on the shore, `312..318` on the meter, `321..331` in flight and `342..357` on the line with rings live, `690` to `750` thousandths of the recompiler's, and every frame runs at step `2` *(capture)*. A session on a console's timing (`WorldToggles::field_cd_timing`, what both play hosts use) takes `CONSOLE_WORK_PER_MILLE` of the table. Vidna, a hooked fish, the plate and the close-up have no Mednafen film, so their share is an inference from the measured phases.

### Shared tail

The tail at `LAB_801d01a4` runs every frame after the switch:

- services three one-shot timers `DAT_801d9160` / `DAT_801d915c` / `DAT_801d90f0` through `FUN_801d78ec` / `FUN_801d75dc` / `FUN_801d71d4` ([banners](#banners)). Each is idle at `0`, seeded to `1` by its event, passed to its animator as the frame count, advanced by the frame step `DAT_1f800393` while the animator reports active, and zeroed when it expires. While the `FUN_801d75dc` timer runs, the tail forces the `FUN_801d78ec` timer to zero;
- applies the screen fade and draws the persistent HUD (`FUN_801d13f0`) and, while `DAT_801d9058` is set ([Catch HUD](#catch-hud)), the catch HUD (`FUN_801d1580`);
- handles giving up the cast: Circle or L2 (`_DAT_8007B874 & 0x21` at `0x801D0318`), gated on the allow-leave flag (`s7`), drops the session back to state `10`. The switch sets `s7` in the wind-up and power meter (`li s7,1` at `0x801CFB68`, cleared again by the lock arm) and while the lure is in the water, state `0x19` (`0x801CFD2C`), fish on or not; states `0x21` / `0x22` load the result plate's accept word `DAT_801d90bc` into it (`0x801CFED8`). The shore, the flight and the line-break wait do not allow it, and neither does any state while the catch banner `DAT_801d915c` is running (`clear s7` at `0x801D01F8`).

### Hub menu

<a id="the-hub-menu"></a>

The pond is entered directly at the idle shore; the menu opens from there on Triangle or Select.

| State | Screen | Hands back to |
|---|---|---|
| `0x64` | Five-row picker `FUN_801d0474(1)`: rows at `(0x6C, 0x58 + 0x10*row)`, cursor icon `0x4E` at `x = 0x5B`, frame `FUN_801d74b0(0xA0, 0x50, 0x68, 0x50)` | row 0 or cancel -> `0x0A`; row 1 -> `0x65`; row 2 -> `0x6E`; row 3 -> `0x78`; row 4 -> `0xC8` |
| `0x65` | Help page 0, `FUN_801d72a0(0x14, 0x10, 0)` | any `& 0xF0` edge -> `0x66`, SFX `0x21` |
| `0x66` | Help page 1, `FUN_801d72a0(0x14, 0x10, 1)` | any `& 0xF0` edge -> `0x64`, SFX `0x37` |
| `0x6E` | Rod / lure select `FUN_801d0f5c(1)` | cancel -> `0x64` (`0x801D1088`) |
| `0x78` | Prize list `FUN_801d0c3c(1)` | cancel -> `0x64` (`0x801D0DB0`) |
| `0x79` | Quantity picker `FUN_801d092c` | Left / Right step the quantity, `& 0x44` -> `0x7A`, `& 0x21` -> `0x78` |
| `0x7a` | Confirm `FUN_801d06c8` | Up / Down toggle Yes / No, Yes buys -> `0x78`, No or cancel -> `0x79` |

The sub-screens draw over the menu, which is still drawn but takes no input. The row strings are fixed overlay addresses the picker forms with `lui`/`addiu` pairs (`0x801CEF04 .. 0x801CEF44`).

**Panels and draw order.** Each screen has a panel `FUN_801D74B0(cx, y, w, h)`: the menu's `(0xA0, 0x50, 0x68, 0x50)`, which is drawn even when the menu takes no input; the tackle list's `(0xD0, 0x48, 0x8F, 0x60)` (`s1 + 0x20` with `s1 = 0xB0`, `0x801D1388`); the prize list's and its dialogs' ([Point exchange](#point-exchange-prize-shop)). The panel stages widget style `0x44` (`FUN_80034B6C`, a store to `gp+0x14C`).
It emits the box `FUN_8002C69C(cx - w/2 - 2, y + 6, w, h)`; widget record `0x44` is byte-identical to record `3`, the class-0 frame (blue marble in the gold border, [battle-hud](battle-hud.md)), whose emit grows the rect by 8 on every side.
A screen's routine adds its text before its panel and the session calls the live screen first (`0x801D0028..0x801D0080`), so in the ordering table each screen's text draws over its own panel and the next screen's panel draws over both. The cursor icon `FUN_8002C488(x, y, 0x4E)` is widget record `0x4E`, the 16x16 pointing hand (sheet `(0x98, 0x40)`, CLUT row 7) with no pen offset.

Port: `FishingHub::layers` / `PondSession::hub_layers` return each screen's lines together with its panel; `legaia_engine_screens::fishing_venue_screen` stacks the hub and the exchange in that order for both play hosts, draws the panels (`engine-ui::fishing::exchange::venue_panel_draws_for`, the class-0 frame) and the hand cursors in the chrome pass, and crops each screen's text under the panels drawn over it (`occlude_text_draws`), since a host's text pass draws over all of its chrome. In retail the covered text is behind two half-transparent fills and has only a quarter of its strength, which is not visible over the marble.
The help pages' frame `FUN_8002C69C(x, y, 0x119, 0xC3)` sets no style, so it uses the current value of `gp+0x14C`. The fishing overlay's one store to that word is the panels' `0x44` (`0x801D74E0`), and a help page is reached only through the menu's row 1, whose routine draws its panel every frame before its edge test. The frame is therefore the same class-0 frame (*capture*: `gp+0x14C = 0x44` on both help pages; on the idle shore before the menu it is the field's `0x61`). The port draws it as the help layer's `HubLayer::frame`.
The persistent HUD runs in the driver's tail, after the state's screens, so the ordering table draws it under every panel: the help frame covers the whole HUD. `fishing_hud_items` drops an item a venue panel covers (`venue_panel_footprints`).

**The pad under the menu.** Every screen reads one cursor word, `DAT_801D90D8 = _DAT_8007B874 | _DAT_8007B93C` (`0x801CF430..0x801CF444`): the edge joined with the pad pump's repeat pulse, so a held direction moves through a list, first after 32 vsyncs and then every 8. A frame steps the cursor, draws, and only then tests its buttons, so the hand moves on the press's own frame and the screen a button opens shows from the next one.
The screens run on the [game tick](#game-tick), one frame in three vsyncs at the shore. The d-pad turns the lead only in state `0xC` (`0x801D2404..0x801D2414`), so the view behind the menu does not move.

Port: `World::tick_fishing_hub` steps the screens on the pond's game frames in the retail-faithful pad mode and every vsync in the default one, with the pad latched between frames (`FishingScreens` holds the layers the frame drew before its buttons). `fishing_venue::tick_venue_actors` keeps the lead's aim fixed under the menu and during the shore's fades.

Rows 2 and 3 copy the persistent lure index `_DAT_80084450` into `0x801D90DC` before switching (`0x801D0680..0x801D0690`). That word is the tackle screen's cursor, so the screen opens on the equipped lure.

**Help pages.** `FUN_801d72a0(x, y, page)` (PROT 0972 file offset `0x8A88`) draws 14 text lines from the string-pointer table at `0x801D8130` for page 0 and 15 lines from `0x801D8168` for page 1 (the second table starts exactly 14 words after the first). Both use a 13 px line pitch through the glyph renderer `FUN_80036888`, draw a per-page footer string (`0x801CF048` / `0x801CF050`) at `(0xE0, 0xCA)`, emit the widget frame `FUN_8002C69C(x, y, 0x119, 0xC3)`, and store the field-subsystem mode byte `DAT_80073F20 = 0x10` on entry.

**Rod / lure select.** `FUN_801d0f5c` handles both input and drawing. It counts owned rods (ids `0xa0..0xa2`), moves the cursor `DAT_801d90dc` on the D-pad edge (`0x1000` / `0x4000`), and wraps it against `owned + 2`. The accept edge (`0x44`) equips the highlighted entry: a lure (cursor `< 3`, item `0x9d` + cursor) writes `_DAT_80084450`; a rod (cursor `>= 3`, item `0xa0`+) writes `_DAT_80084454`. Cancel (`0x21`) sets the leave SFX and stores `100` into `DAT_801d926c`.

Rows are named by the `0xC2 id` item-name escape over lure ids `0x9D..0x9F` and rod ids `0xA0..0xA2`, at `x = 0x89` from `y = 0x50` on a 16 px pitch, lure counts at `x = 0xF1`, the equipped lure (when held) and the equipped rod in ink `7` and every other row in ink `0` (grey; `0x801D1120..0x801D1334`), the counts as four-place fields through `FUN_80034B78` in the row's ink, rods only when owned, cursor at `x = 0x78`.

Port: `fishing_hub` - `FishingHubText` reads the text off the user's disc; `FishingHub` runs the screens over the ported picker (`FishingMenu`), help layout (`help_panel_layout`) and tackle kernel (`RodLureSelect`); `PondSession::hub_step` opens it from the idle phase. The native window and the browser play page reach it through `World::tick_fishing_hub` / `World::fishing_hub_lines` and draw it with `engine-screens::fishing::fishing_venue_screen`; the minigames page steps the same kernel and draws its `fishing_hub_json` lines.
The overlay's strings end at the first `0` that is not an escape operand: `FUN_80036888` steps over the byte after `0xCE` / `0xCF`, so the help pages' `0xCE 0x00` (the Cross button) is a glyph mid-line, not the line's end, and `FishingHubText` reads it that way. The play hosts draw the button glyphs; `hub_text_lossy` drops them for a host without the dialog font.

## Reel input

The pad-mask packer `FUN_8001822C` builds the held mask `_DAT_8007b850` (and the edge mask `_DAT_8007B874`) from pad 1's low 16 bits; its digital and analog paths agree on the map:

| Bit | Button | Bit | Button |
|---|---|---|---|
| `0x0001` | L2 | `0x0100` | Select |
| `0x0002` | R2 | `0x0200` | L3 |
| `0x0004` | L1 | `0x0400` | R3 |
| `0x0008` | R1 | `0x0800` | Start |
| `0x0010` | Triangle | `0x1000` | Up |
| `0x0020` | Circle | `0x2000` | Right |
| `0x0040` | Cross | `0x4000` | Down |
| `0x0080` | Square | `0x8000` | Left |

| Input | Retail meaning |
|---|---|
| Cross `0x40` | reel A; also casts and locks the power meter |
| Square `0x80` | reel B; also casts and locks the power meter |
| R2 `0x2` | reel-direction mirror toggle, read alongside the reel buttons |
| Circle `0x20`, L2 `0x1` | the tail's abandon edge - not a cast; no cast state tests `0x20` |
| Triangle `0x10`, Select `0x100` | open the hub menu from the idle shore |

**Decoder.** `FUN_801d7450` reduces the held mask to a reel state: `if (m & 0x40) return 1; else return (m >> 6) & 2;` - Cross wins and returns reel A (`1`), Square alone returns reel B (`2`), neither returns idle (`0`). Holding both gives reel A.

**Cadence recogniser.** `FUN_801d3db4` decodes the reel button each frame and compares it to the previous decode `DAT_801d9064`. While unchanged it adds the frame step `DAT_1f800393` to the current slot of a 16-entry `{button, held-frames}` ring buffer `DAT_801d91e4` (write index `DAT_801d91dc`, mod 16); on a change it advances the index and opens a fresh slot at zero, adding no step that frame. It then walks the history newest first against each of the [cadence templates](#cadence-templates) in turn, last step first:

- A slot matches a step when the button is equal and the held time is within 9 frame-steps of the duration (strict `slt` against `dur +- 10`, `0x801D3F28` / `0x801D3F34`).
- One slot that does not match is skipped, and the same step tries the next older slot. Two misses in a row fail the template (`0x801D3F78..0x801D3F90`), so a stray tap between steps does not spoil a gesture.
- The template's `history_window` is the time available: every visited slot's held time is subtracted from it, and the walk stops at zero or below. If steps are left over, the template fails.

On a full match it resets the ring through `FUN_801d746c` and returns the template id, which the caller stores as the cast band. The latch `DAT_801d9064` is written only on a frame with no match (the matched exit jumps past the store at `0x801D3FC8`).

`FUN_801d746c` zeroes `DAT_801d91dc` and both words of all sixteen 8-byte records of `DAT_801d91e4`. Retail unrolls the loop two words at a time, so the table is `16 * 8` bytes.

Port: `ReelInput::from_pad_mask`, `ReelCadence`. The templates are decoded from the user's disc by `legaia_minigame_formats::fishing_species::parse_cadence_templates`.

Port: `PondInput::from_engine_pad` takes the cast edge off a new Cross / Square press and the leave edge off a new Circle / L2 press, as retail does; `PondSession::tick` allows leaving where `s7` is set. All three hosts use this function: the play hosts through `World::tick_fishing`, the minigames page through `fishing_pond_tick`'s packed newly-pressed word (its on-screen cast button is one more source of the cast edge). Pinned by `fishing::tests::the_wind_up_runs_the_meter_and_takes_the_lock` and `the_leave_edge_gives_up_a_cast_only_where_retail_opens_the_gate`.

**The reel's sound.** A press that starts an idle reel (pull `0`) keys sound `0x13` on through the explicit voice key-on `FUN_80065034(0x13, 2, 0, 0, 0x3C, 0x40, 0x28, 0x28)` unless the voice word `0x801D90C8` shows that it is already playing, and sets the word (`0x801D2E84..0x801D2EC4`). Every frame the pull is spent (below `0x600`) with neither reel button held keys it off (`FUN_800653C8(0x13)`) and clears the word (`0x801D2F1C..0x801D2F3C`). The line-break arm (`0x801D3C0C`) and the reel-in landing (`0x801D3C98`) key it off too, leaving the word. Port: `LureActor::pull_step`'s `ReelVoice`, counted by `PondSession::take_reel_voice`;
`fishing_lure_tick` compares both calls with it. The hosts play it through the same voice-attribute call as the slot machine's reel motor: a frame's events reduce to a release and a key (`reel_voice_ops`), which `World::tick_fishing` queues as `sfx_voice_stops` / `sfx_voice_keys` and the minigames page passes to its own audio frame, and VAB `2` resolves to the fishing bank the overlay loads into SFX slot `2` (`sfx_residency`).

## Species selection and the band-4 gate

Which species strikes is decided in the pre-hook half of `FUN_801d26cc`. At the strike:

```text
species = spawn_table[lure * 8 + band]        DAT_801d91cc
lure    = _DAT_80084450                       equipped lure, 0..2
band    = DAT_801d90e8                        cast band, 0..4
```

### Band roll

While no fish is hooked (`DAT_801d91b4 == 0`) and the line record `DAT_801d927c` exceeds `500`, the check body runs on a frame whose step takes the countdown `DAT_801d90ec` below zero, and zeroes it. A held band therefore skips the body, and the recogniser is called only from inside it: its ring does not change during the hold or with a short line, where the countdown keeps falling unclamped. Each entry first consults the cadence recogniser. The strike draw `rand() % interval` is taken every frame, whether or not a band is held (`0x801D3300`). With a fish on, the hooked word sends the segment past the band roll (`0x801D31B8`) onto that draw, which nothing then reads: a fight frame spends one `rand()` there, ahead of the fish tick.
The countdown still decays on a fight frame, since its store sits in that branch's delay slot (`0x801D31BC`), and no arm resets it or the band word: the landing stores neither (`0x801D2940..0x801D29E4`), so if a reel-in cuts a hold short, its band and its raised credit are still active in the next cast.

- **Match:** the template id is stored as the band, the countdown is armed to `0x40` (the body is skipped for the next 64 frame-steps, so the band holds), and the strike-splash timer `DAT_801d90f0` is seeded. The splash fires for any matched template, including the ones that select common bands.
- **No match:** the band is re-rolled from `r = rand & 0xfff`, so an unmatched band lasts only for that frame.

| Roll `r` | Band | Share of rolls |
|---|---|---|
| `r <= 0xc00` | 3 | 3073/4096 (~75.0%) |
| `0xc00 < r <= 0xe70` | 2 | 624/4096 (~15.2%) |
| `0xe70 < r <= 0xf38` | 1 | 200/4096 (~4.9%) |
| `0xf38 < r` | 0 | 199/4096 (~4.9%) |

No roll outcome and no template maps to band 4.

### Cadence templates

The rodata at `DAT_801d87d4` holds four `0x40`-byte records: `u32 step_count`, `u32 history_window` (frame-steps), then `step_count` pairs of `{u32 duration, u32 button}`. Button values are the decoder's: `0` idle, `1` Cross, `2` Square. In chronological order:

| Template = band | Cadence (durations in frame-steps) |
|---|---|
| `0` | idle 40, Cross 25, idle 40, Square 15 |
| `1` | Square 15, Cross 25, release (a zero-duration final step) |
| `2` | Square 15, idle 40, Square 15 |
| `3` | Cross 25, idle 40, Cross 25 |

Template 3 is what a player does without instruction when pressing Cross repeatedly. It selects the most common band but still shows the splash. Template 0 is the only way to pin band 0 by choice.

### Strike roll

```text
strike  <=>  reel held  and  rand % denom < credit
```

| Input | Value | Site |
|---|---|---|
| reel held | `_DAT_8007b850 & 0xc0` - a strike only lands on a frame with a reel button held | |
| `credit` base | `DAT_801d90ec + 2`, sampled before the countdown decays; `0x40` on the cadence-match frame | |
| water bonus | `+0x1E` / `+0x14` / `+0x14` by water class (below) | `addu s1,s1,s2` at `0x801D3434` |
| pad nudges | `+1` per mask hitting the edge word `_DAT_8007B874`: D-pad left `0x8000`, D-pad right `0x2000`, and the reel bits `0xC0` as one mask | `0x801D343C..0x801D3468`, one `addiu s1,s1,1` each from `0x801D3450` |
| zeroing | `credit = 0` while the length readout `DAT_801d9280` is under `100` | |
| `denom` | `1000` for a readout of `201` or more, `0x200` at exactly `200`, `2000` below | ladder at `0x801D3284` |
| far-band override | below `200` the arm also writes `s1 = -0x64`, replacing the credit base | same ladder |

The ladder is six `slti` / `bne` pairs writing one register in ascending threshold order, so each later arm overwrites an earlier one that is also true. Four arms are unreachable: `200` at `>= 401`, `350` at `>= 351`, `400` at `>= 301`, `500` at `>= 251`.

Consequences:

- A readout under `200` can never strike: the bonuses added after the `-0x64` top out around `0x21`. So no fish can bite on a short cast. Retail has no separate length test.
- A cadence match also raises the chance of a bite: the credit jumps from about 2 to `0x42` and decays with the countdown, so a strike is roughly twenty times as likely just after a match.
- Completing template 0 and holding the final Square press is the best sequence in retail, because the same button selects band 0, raises the credit and meets the reel-held condition.

**Water class.** The handler reads a `u16` at `*(_DAT_1F8003EC) + 0x8000 + (z >> 7) * 0x100 + (x >> 7) * 2`. A cell whose word carries bit `0x4000` maps through the region routine `func_0x800180ec` (called at `0x801D3384`) to `_DAT_8007b8f4` flags:

| Flag | Credit bonus (`$s2`) | Fish weight (`$s4`) | Weight store |
|---|---|---|---|
| none | `0` | `0xA` | `li $s4,0xA` at `0x801D3304` |
| `4` | `0x1E` | `0x64` (100) | `0x801D33B4` |
| `8` | `0x14` | `0x12C` (300) | `0x801D33EC` |
| `0x10` | `0x14` | `0x1F4` (500) | `0x801D3424` |

The position in the pond and the pad presses change how often a strike succeeds, but
not which species results.

Port: `BandCheck::tick` (the countdown, band store, credit and roll), `fishing_actors::bite_interval` / `bite_credit_override` (the ladder; the unreachable arms are recorded as `BITE_LADDER_DEAD_ARMS`), `band_roll`, and `fishing_actors::bite_pad_nudge` / `water_tile_class` for the two addends.

### Band-4 gate

Inside the hook-success branch (reel held, strike roll passed, `DAT_801d91b4 == 0`), immediately before the species lookup:

| Venue | Conditions (all required) | Roll | Result |
|---|---|---|---|
| Buma (`DAT_801d90d0 == 0`) | `_DAT_80084460 > 0x32` (over 50 lifetime casts), `(_DAT_80084460 & 1) == 0`, `_DAT_80084450 == 1` (Normal Lure), `_DAT_80084454 == 2` (third rod), `DAT_801d90e8 == 0` | `rand & 0xf == 0` (1/16) | band 4 -> species id 9, the rarest catch |
| Vidna (`DAT_801d90d0 != 0`) | same shape with no cast-count threshold and `_DAT_80084450 == 2` (Heavy Lure) | `rand & 3 == 0` (1/4) | band 4 -> species id 8 |

`_DAT_80084460` is the persistent cast counter. Its writer is in the same lure tick, reached through the save-block base rather than the `0x4460` displacement the reads use (`t0 = 0x80084140`, `lw` / `addiu` / `sw 0x320($t0)` at `0x801D2954..0x801D296C`) on the arm that raises cue `0x204` (`0x801D2950`) and moves the state to `0x19`. So it advances once per landed cast.

Each venue's gate requires a fixed lure, so band 4 is only read on the row with that venue's rare species; the band-4 cells of the other rows are never used. The one exception is a debug shortcut in the same branch: with the debug print flag `_DAT_8007b9b0` set, holding R1 (`_DAT_8007b850 & 8`) at the strike stores band 4 unconditionally.

Port: `band4_gate`, `spawn_species`.

### Fish weight

The water class's second half, `$s4`, is callee-saved and keeps its value from the class walk to its single use: `div $s0,$s4` at `0x801D3728`, remainder at `mfhi $a3` (`0x801D3750`). The class is the modulus of a random draw. The tick calls the RNG (`FUN_80056798`) three times at `0x801D3708..0x801D3718` and sums four terms into `$a0`:

| Term | Where | Meaning |
|---|---|---|
| `rand1 % weight` | `0x801D3728` / `0x801D3750` | the water class's contribution |
| `(*0x801D927C >> 5) + 10` | `0x801D3790` / `0x801D3794` | the line record, scaled, plus a floor |
| `rand2 % 600` | `0x801D3780..0x801D37DC` (magic-multiply reciprocal) | a class-independent spread |
| `100 * (rand3 % (rod + 1)) + 50 * (rod + 1)` | `0x801D376C..0x801D380C`, `rod` from `$s6+0x314` with `$s6 = 0x80084140` (`0x801D35D4`), i.e. `0x80084454` | the **rod** term: a better rod (index `0..2`) raises both the floor and the spread |

The sum is stored to `DAT_801D91B8` (`sw $a0,-0x6E48($v0)`, `0x801D3814`) - the fight strength the [score](#catch-scoring-and-the-result-plate) reads. `sum + 0x400` goes to `+0x72` of the object the hook just spawned (`addiu $a0,$a0,0x400`, `sh $a0,0x72($s1)` at `0x801D3818` / `0x801D381C`; `$s1` is the return of `jal 0x80024C88` at `0x801D36A8`, also parked at `DAT_801D91D0`) and, masked to a halfword, to `DAT_801D9108` (`0x801D3820` / `0x801D3828`). Actor `+0x72` is the render scale, so a better water cell can produce a visibly larger fish. The weight affects neither the species roll nor the credit.

`0x801D3814` is the only store to `DAT_801D91B8` in the overlay; the fight does not change it. Its readers, and those of the `DAT_801D9108` copy *(disassembly)*:

| Reader | Word | Use |
|---|---|---|
| `FUN_801D5298` (`0x801D5478`, `0x801D5510`) | `DAT_801D91B8` | the catch score and the rank-plate ladder |
| `FUN_801D4948` (`0x801D4F34..0x801D5074`) | `DAT_801D91B8` | the landed fish's lift: the same `0xC9` / `0x259` / `0x321` / `0x4B1` thresholds each spawn two `FUN_801D7A5C` effects and store a word into `0x800836D8..0x800836DC` |
| `FUN_801D4004` (`0x801D40C0`) | `DAT_801D9108` | the per-frame pull's bias: `((rand & 0xFF) + DAT_801D9108) * factor / 150` |
| `FUN_801D2050` (`0x801D2178`) | `DAT_801D9108` | the `+0x72` of the second fish object it spawns |

Port: `hook_strength` sums the four terms off three `BiosRand` draws in retail's order, at the strike, after `spawn_species`; `PondSession::strength` / `fish_scale` are the sum and `sum + 0x400`. The fish is hidden during the fight. All three hosts draw it at this scale once it is landed ([The landed fish](#the-landed-fish)). `FishAi::tick` takes `fish_scale` as the pull's bias ([Tension and the fight](#tension-and-the-fight)).

### Venue spawn tables

State `1` pages the venue's spawn table into `PTR_DAT_801d9114`, from the rodata directly after the species table:

| Venue | Table VA | Shape |
|---|---|---|
| Buma | `0x801D8334` | `8 x 8` u32 species ids |
| Vidna | `0x801D8434` | `8 x 8` u32 species ids |

| Axis | Index | Live range |
|---|---|---|
| Row | equipped lure `_DAT_80084450` | `0..2` (Light / Normal / Heavy); rows 3..7 are zero padding |
| Column | cast band `DAT_801d90e8` | `0..4`; column 4 is live only on the gate's row - Normal at Buma (id 9), Heavy at Vidna (id 8) |

The species ids themselves decode from the user's disc (`fishing_species::parse_spawn_tables`); they are not reproduced here. `FUN_801d7c84(row)` is a species-name list drawer over the same table: it reads up to four ids at `row*8 + i` (`i = 0..3`) and draws each non-`-1` id's name (`&DAT_801d81a4 + id*0x28`) through `FUN_80036888` at `x = 0`, rows 16 px apart from `y = 0x10`, palette `0xa0`.

### Lure position read by the bite tick

<a id="the-lure-the-bite-tick-probes"></a>

Both of `FUN_801D26CC`'s per-frame map reads take the same point - the tick's own actor at `+0x14` / `+0x18`, which is the lure the cast arm spawned:

- the `+0x8000` cell word's bit `0x4000` is the water gate above, and feeds the credit;
- `FUN_801D7030`'s `+0x4000` high-nibble probe (`jal` at `0x801D2E10`, see [Scene geometry helpers](#scene-geometry-helpers)) **drifts the lure**: on a hit the handler adds or subtracts `frame_delta << 11` on the 24.8 `x` accumulator `0x801D9174` (`0x801D2E34..0x801D2E58`). The sign is the low bit of the cast counter `_DAT_80084460` (`0x801D2E28`): odd adds (`0x801D2E34`), even subtracts (`0x801D2E48`). Since the counter advances once per cast, the drift direction alternates between casts. The probe comes before the state-2 arm's hooked test, so it also runs with a fish on; port `LureActor::drift`, called from both the waiting and the hooked frame.

Capture evidence (`scripts/pcsx-redux/autorun_fishing_lure_drift.lua`): an exec tap on each arm splits cleanly by counter parity, and the accumulator moves by exactly `frame_delta << 11` per hit. Across two full casts the walk-grid probe returned zero on every call, so the drift does not occur in the pond itself.

Port: `fishing_actors::LureActor` - `cast` is the spawn arm, `probe` runs both reads in retail's order. The class walk is `field_regions::refresh_region_attributes` (`FUN_800180EC`), so the port computes `_DAT_8007B8F4` with the same routine as retail. The play window also reads the session's lure as the origin of its celebration bursts.

## Tension and the fight

The hooked fight is a tug-of-war on the tension gauge `DAT_801d9168` (`0..0x1000`). `FUN_801d4004` runs it, once a frame while the fish is engaged: the lure tick `FUN_801d26cc` calls it under `DAT_801d91b4 != 0` (`jal` at `0x801D396C`), and the function returns at once while `DAT_801d91b0` is set. Every step below is read off its disassembly *(disassembly)*.

**The pull and the load.** One `rand` gives the pull, stored to `DAT_801D90FC` (`0x801D40B0..0x801D40F8`); the line depth, the behaviour arm and the reel scale it into the **load** the gauge takes (`0x801D4494..0x801D44B4`):

```text
depth += 0x14                                            ; every frame, unscaled
pull   = ((rand & 0xff) + DAT_801D9108) * f08 / 150       ; bias = fish weight + 0x400
load   = (k * (pull / 16) * depth + 0x200) >> 12          ; k from the behaviour arm
```

The bias is the [fish weight](#fish-weight) plus `0x400`, so the raw pull runs in the thousands; the `/ 16`, the arm's `k` and the depth (held at `0x1000` or under) bring it back to the gauge's scale. A deep line raises the tension; a line that has been reeled up does not.

**The reel arms** (`0x801D44D4..0x801D462C`). The held pad word is `_DAT_8007b850`; each reel bit runs its own arm, so with both held both add:

```text
0x40 held (Cross):   tension += (load / 3) / (rod * 9 + 0x23) * step ;  depth += s5
0x80 held (Square):  tension += (load / 3) / (rod * 6 + 0x19) * step ;  depth += s5
neither held:        tension -= (rod * 0x40 + 0x4a) * step
tension = clamp(tension, 0, 0x1000)
depth   = clamp(depth, 0, ceiling / 2)
```

`/ 3` is the reciprocal `0x55555556` (toward zero), the rod division a `divu`. `rod` is the persistent rod index `_DAT_80084454` (`0..2`), so a better rod softens both directions; `step` is the frame step `DAT_1f800393`. The depth ceiling `DAT_801D929C` and the depth itself are seeded at the hook (`0x2000` and `0x1000`, `0x801D37A0..0x801D37B0`).

**Behaviour arms.** The sub-state `DAT_801d910c` picks one of four arms through the jump table at `0x801CF028`. Each draws one more `rand` for the swim angle and calls `FUN_801D7BB8(facing + K - (rand & 0x7f), radius, &DAT_801D9100, &DAT_801D9104, step * 3)`, the fish's swim offset for the frame:

| State | Arm | `k` | Reel nudge `s5` | Radius | `K` | Its own step |
|---|---|---|---|---|---|---|
| `0` sink | `0x801D4154` | `4` | `0` | `pull / 32` | `0x840` | `depth += pull * f10 / 150` |
| `1` run | `0x801D41FC` | `52` | `-0x4A` | `pull / 4` | `0x840` | `ceiling -= 2 * step`; back to `0` when `depth < 0x258` |
| `2` dart | `0x801D42BC` | `32` | `-0x32` | `(pull / 4 + 0x20) * f0c / 100` | `0xC40` | `ceiling -= step` |
| `3` dart | `0x801D4300` | `32` | `-0x32` | as state `2` | `0x440` | `ceiling -= step` |

The table's fifth target (`0x801D43C8`) is unreachable: no store to `DAT_801d910c` in the image writes `4`. The run is the strongest pull (`13x` the sink's load), and it tires the fish: every frame of it lowers the ceiling, and the line depth is held at half the ceiling. Reeling pulls the line up (`s5`), which both weakens the load and ends a run once the depth is under `0x258`.

**Surge.** A phase `DAT_801D9068` advances `step << 4` a frame (`step << 5` on the run); `DAT_801D90F4 = (sin(phase) + 0x1000) * s4 * f08 / 0xC8000`, capped at `0x3C0`, with `s4 = 0xF0 / 0x1E0 / 0x17C` by arm (`0x801D43EC..0x801D4460`). The lure tick caps the hooked reel speed at `0x1800 - 2 * DAT_801D90F4` (`0x801D2B98..0x801D2BB0`). `DAT_801D9290` takes `load >> 1` (`0x801D44D0`) and nothing in the image reads it.

That cap applies to the rod's bend, but the test uses the bound without the surge: a bend past `0x1800` (`0x1000` with no fish) is stored back as the bound less twice the surge, so a bend between the two values is kept (`0x801D2B84..0x801D2BB0`, `0x801D2C08..0x801D2C30`).

The fish tick runs on its strike frame: the hook arm sets `DAT_801d91b4` (`0x801D3680`) before the tick tests that word (`0x801D395C`), and the tail's far-record strain and ceiling roll follow on the same frame.

**Re-roll** (`0x801D4684..0x801D4920`). After the clamps the countdown `DAT_801d9110` drops by `step`:

1. A fish near the rod (`record < f24 + 300`) on a deep line (`depth > 0x400`) runs on `rand & 0xfff < f20`: the countdown is forced to `-1` and the pick below is overridden with state `1`.
2. On a countdown under `0`: `state = rand % 4`; then, if `depth <= f14`, `rand & 0xfff < f18` picks `0` and skips step 3.
3. `rand & 0xfff < f1c` picks `1`; otherwise `rand & 0x1ff < 0x190` with `record >= 0x579` picks `2 + (rand & 1)`.
4. `record >= 0x709` always picks `2 + (rand & 1)`.
5. The countdown reloads: `rand % 20 + 20` (state `0`), `rand % 100 + 120` (state `1`), `rand % 60 + 100` (states `2` / `3`).

A debug word `_DAT_8007b9b0` with pad bit `0x2` forces `k * (pull / 16)` to `1` (`0x801D4468..0x801D448C`); the same word gates the species-name print at the function's head.

### Fight exits

The lure tick `FUN_801d26cc` ends the in-water state from its tail (`0x801D3AFC..0x801D3CD4`):

| Condition | Effect |
|---|---|
| the line packet's `+0x10` screen `x` below `-0x20` or at / above `0x161` (`0x801D3AFC..0x801D3B2C`) | line-break latch `DAT_801d91a4 = 3`. At that point `+0x10` holds the cast's spawn point `(0x801D918C, 0, 0x801D9190)` through `RotTransPers` (`jal 0x8003D368` at `0x801D3AD4`); the rod tip replaces it only on the draw path (`0x801D3CF4`) |
| hooked (`DAT_801d91b4 != 0`), `DAT_801d91b0 == 0`, record `DAT_801d927c >= 0x899` (`0x801D3B34..0x801D3B8C`) | `tension += step * 300` - a fish run far out strains the line |
| tension `>= 0x1000` (`0x801D3B9C..0x801D3BE4`) | clamped to `0x1000`, then `rand % 10 == 0` sets the latch to `2` - a one-in-ten roll per frame at the ceiling |
| lure in water (actor `+0x22 == 2`) and latch non-zero (`0x801D3C04..0x801D3C64`) | **line breaks**: voice-stop `FUN_800653C8(0x13)`, one lure consumed (`FUN_80042310(_DAT_80084450 + 0x9D, 1)`), `DAT_801d9160 = 0`, `DAT_801d90f4 = 0x3C0`, rod recover (`DAT_801d91ac = 10`, `0x801D3C44`), converging banner seeded (`DAT_801d9164 = 1`), state `0x28` |
| record `< 0x136`, no fish | state `0x32` |
| record `< 0x136`, fish on | `FUN_800653C8(0x13)`, `DAT_801d91c8 = 4`, rod recover, from-right banner seeded (`DAT_801d915c = 1`), state `0x1e` - the catch |

### Port fight model

`FishAi::tick` ports all of `FUN_801d4004`, with the same order of `rand` calls: the depth rise, the pull off the hook's `fish_scale` (`DAT_801D9108`), the four arms with their sink, ceiling, run exit, swim offset and surge, the load, both reel nudges, the clamps and the re-roll. `TensionGauge::apply_load` is the reel arms' tension half over that load; it draws no `rand` and feeds no re-roll, so the order of random draws stays that of retail. `PondSession` seeds the depth `0x1000` at the hook. Tests: `fishing::tests::the_reel_load_scales_by_state_and_by_depth`, `each_held_reel_bit_runs_its_arm`, `the_run_tires_and_ends_when_reeled_shallow`, `the_reroll_reloads_per_state`.

The swim offset moves the lure (`LureActor::water_step`): the lure tick adds half of it, faded close in by `(record - 300) * 16` from `0x1000` (`0x801D2D08..0x801D2DC8`), and measures the line record off the new position each frame (`FUN_801D765C` at `0x801D3A20`). The swim from a frame's fish tick moves the lure on the next, since the tick runs after the move (`jal 0x801D4004` at `0x801D3968`).

A fish whose line record is at or past `0x899` strains the gauge by `step * 300` a frame after the reel arms (`TensionGauge::far_record_strain`, from `PondSession::tick` ahead of the ceiling test), so without reeling the gauge falls near the rod but rises far out. Retail's additional condition, `DAT_801d91b0 == 0`, is true for the whole fight: its one non-zero store is the line actor's landed-lift arm (`FUN_801d4948` state `4`, `0x801D4AEC`), which runs after the reel-in ends it. Pinned by `fishing::tests::a_fish_run_far_out_strains_the_line`.

The line breaks as in retail: a hooked frame at the ceiling draws one `rand() % 10` from the session's BIOS-rand stream (only such frames draw), and a zero breaks the line before the reel-in test. The break consumes one of the equipped lure: `PondSession::take_spent_lures` gives the host `lure + 0x9D` per break, which the play hosts consume from the bag (`World::tick_fishing`, the window-bounded consume-by-id) and the minigames page from its own stock per row. The two reel buttons carry different risks: reel A (Cross) recovers line faster and divides the pull by more.
Measured over the ten disc species, three rods and twenty seeds per pair (hooked at record `0x500`, `fishing::tests` harness, a frame step of `1`), holding reel A from the hook breaks 395 of 600 fights and reel B 538. Reeling only while the gauge is under `0x800` breaks none and lands all 600, in 706 frames on average. At the venue's own step the fights run at the speed described in [Game tick](#the-venues-game-tick). The player therefore has to release the button during a run, whose load is thirteen times the sink's. Pinned by `fishing::tests::the_line_breaks_on_a_roll_at_the_ceiling_and_spends_the_lure`; ladder `crates/web-play/tests/fishing_banner_ladder.rs`.

## Per-species parameter table

The species table is static `.rodata` in the fishing overlay: head `0x801D81A4` (file offset `0x998C`), record `N` at `0x801D81A4 + N*0x28`. The decompiler resolves the head as `(&PTR_s_Spikefish_801d81a4)[DAT_801d91cc * 10]`. It runs for **10 records** (`Spikefish` = id 0 .. the rarest catch = id 9); record 10's `+0x00` is no longer an in-overlay pointer, which bounds the table.

Each record is 10 words. Every field has a reader in `FUN_801d4004` (fish AI) or `FUN_801d5298` (scoring):

| Off | Field | Consuming formula |
|---|---|---|
| `+0x00` | name pointer (string in this overlay) | `FUN_801d4004` hooked-fish banner; the result plate |
| `+0x04` | score base value (`&DAT_801d81a8 + id*0x28`) | `FUN_801d5298`: `points = value * (strength + 0x9c0) / 0x32000` |
| `+0x08` | pull factor | per-frame pull `((rand & 0xff) + bias) * f / 150` (also a `/0xc8000` term) |
| `+0x0c` | dart push factor | dart-state swim radius `((pull / 4) + 0x20) * f / 100` |
| `+0x10` | depth-sink factor | sink-state line sink `(pull * f) / 150` |
| `+0x14` | depth gate | the re-roll's sink pick runs only when `depth <= f` |
| `+0x18` | behaviour-roll cutoff A | `rand & 0xfff < f` picks the sink |
| `+0x1c` | behaviour-roll cutoff B | `rand & 0xfff < f` picks the run |
| `+0x20` | behaviour-roll cutoff C | `rand & 0xfff < f` forces the run near the rod |
| `+0x24` | strike / record gate | the forced run's gate `record < f + 300` |

The `+0x04` score value and `+0x08` pull factor both increase with rarity, so a fish
with a higher value is also harder to land.

Parser: [`legaia_minigame_formats::fishing_species`](../../crates/minigame-formats/src/fishing_species.rs) - `parse` decodes the 10 records, `FishingSpecies::score_for` reproduces the award, `name` resolves the `+0x00` pointer. Values and names decode from the user's disc (disc-gated `fishing_species_real`).

## Catch scoring and the result plate

A landed catch is resolved in `FUN_801d5298`:

```text
points = fish_base_value * (strength + 0x9c0) / 0x32000
```

| Input | Source |
|---|---|
| `fish_base_value` | species record `+0x04` |
| `strength` | `DAT_801d91b8`, the [fish weight](#fish-weight) sum |

The points are added to the persistent counter `_DAT_8008444c`, clamped to `999999`, and the best catch is compared later, in two stages of a per-catch latch at actor `+0x2a` *(disassembly; capture)*:

| `+0x2a` | When | Writes |
|---|---|---|
| `0` | the result actor's first tick (`0x801D5590..0x801D55CC`) | the award added to `_DAT_8008444c`; latch `1` |
| `1` | the tick the plate's `lift` reaches `0x100`, i.e. `+0x1A >= 0x280` (`0x801D55D4..0x801D561C`) | if the award beats the best (`_DAT_80084458`, unsigned compare), the best value and its fish id (`_DAT_8008445c`); the accept word `DAT_801d90bc = 1`; latch `2` |

The point total therefore changes when the plate opens, after the lift: the `minigame_fishing_retail_shore` replay film keeps `_DAT_8008444c` at its old value through the whole close-up (state `0x1E`) and changes it on the first frame of state `0x20`.

Port: `PondSession::credit_result` runs the two stages off the plate counter (`FishingRecord::credit_points`, `weigh_best`); the landing only determines the award.

`FUN_801d5298` is the tick of the **result actor**. The landed fish's lift `FUN_801d4948` spawns it by raising `DAT_801d9294` (`0x801D5208`), and it is retired when the driver clears that word. Each frame adds `frame_step * 4` to the actor's `+0x1A` counter (held at `0x1000`), and `lift = clamp(+0x1A - 0x180, 0, 0x100)` drives the whole draw, every sprite at brightness `lift / 2`:

| Element | Position | Detail |
|---|---|---|
| rank plate | `(0xA0, 0x78)` | ids `\| 0x400` then `\| 0x800`, picked by the strength ladder below |
| points | `(0x20, 0x88)` | large digit style, `FUN_801d76e0(1, ..)` (`0x801D5640`) - the overlay's only call of that style |
| label glyph `0x17` | `(0xC0, 0x98)` | drawn as `0x417` then `0x817` |
| species name | `FUN_801d73b8(name, 0xA0, 0x1A0 - lift)` | centred by `13 * (len - 1) / 4`, drawn at `y + 7`, skipped while `y >= 0xF1` - the name rises into view as the plate fades up |

Rank ladder (`0x801D5448..0x801D54B4`):

| Fight strength | Plate id |
|---|---|
| below `0xC9` | `0x15` |
| from `0xC9` | `0x13` |
| from `0x259` | `0x12` |
| from `0x321` | `0x11` |
| from `0x4B1` | `0x14` |

When `lift` reaches `0x100` the best-catch update runs and `DAT_801d90bc` is raised; the driver reads that word as its next-state accept.

Port: `FishingRecord` (award credit, cap, best catch). The plate is drawn on all three hosts through one builder, `legaia_engine_ui::catch_result_draws`, fed by `PondSession::catch_result`. The result actor is spawned by the lead's tick (record `0x801D9024`, tick `FUN_801D5298`) once the lift raises `DAT_801D9294`. The lift is the line actor's sub-state `4`: it tests its `+0x22` timer against `0xD3` as the frame starts and adds the frame step last (`slti v0,v0,0xd3` at `0x801D5144`, `addu` at `0x801D526C`), so at step `1` the spawn is on frame `0xD4` of the lift, counting the landing frame as the first. `PondSession` carries that timer (`lift_timer`, `LIFT_SEAT_FRAMES`): `catch_result` is `None` through the lift, and the plate's counter runs from the frame after the seat.
The accept word allows leaving: Circle closes the catch once the counter reaches `0x280` (`RESULT_ACCEPT_RAMP`) and the catch banner has stopped (`fishing::tests::the_catch_plate_waits_for_its_accept_word_and_the_banner`); after the lift, the counter is the later of the two.

## No-lure screen

<a id="the-no-lure-screen"></a>

State `0xb`'s fade ends with the lure gate `FUN_801d712c` (`jal` at `0x801CF978`), on every return to the shore: the equipped lure index `_DAT_80084450` changes to a lure that is still in the bag, and if there is none the driver stores `0x96` (`0x801CF980..0x801CF98C`). Only a line break uses up a lure, so this screen appears after a break has used the last one.

State `0x96` (`0x801D0088..0x801D00EC`) re-runs the gate each frame; while it still fails it draws the overlay's line at `0x801CEBBC` through `FUN_801D73B8(text, 0xA0, 0x68)` on the panel `FUN_801D74B0(0xA0, 0x68, n * 13, 13)`, `n` the caption routine's return `(len - 1) / 2`. A face-button edge (`_DAT_8007B874 & 0xF0`) stores `200`, the exit fade.

Port: `PondSession::shore_lure_gate`, which `World::tick_fishing` and the minigames page call on a frame that raised `PondEvent::Recast`, after that frame's spent lures left the bag. A failed check enters `PondPhase::NoLure`; its face edge (`PondInput::face_edge`) raises `take_exit_request`, and the world leaves the venue as the hub's Leave row does. The line is a hub line (`FishingHubText::no_lure`), so the two play hosts and the minigames page draw it through their hub text; the play hosts draw its panel with the hub's (`PondSession::hub_layers`).

### XA wait on exit

<a id="the-exit-fades-xa-wait"></a>

State `200` leaves only once the XA drive word `_DAT_8007BC20` reads `0` (`0x801D0160..0x801D017C`, the overlay's `wait xa` log line); until then the fade holds at `0xFF`. In the venue this wait never has an effect:

- PROT 0972 starts no XA. Its whole image has no `jal` to the clip player `FUN_8003D53C` or the seeks `FUN_80019794` / `FUN_8003EAE4`, the only writers that raise the word (`0x8003D5D8`, `0x8003D65C`, `0x8003EB78`); its three references to it are the leave's read, the driver tail's read (`0x801D0284`, into the latch `0x801D90CC`, which nothing else reads) and a store of `0`.
- The hub's row 4 zeroes the word itself on the way into state `200` (`sw zero` at `0x801D069C`), so that exit cannot wait.
- The no-lure edge does not zero it, but the venue's entry loads its blocks through the CD loader `FUN_8003E800`, which stops a stream still playing and zeroes the word through `FUN_8003ED04` (`0x8003ED28`). A word left raised by a seek with no stream behind it is the only case in which the word could still be set after the entry; the two fishing signboards' records run no XA op *(inference)*, and every retail fishing state in the library reads `0`.

The port's leave does not read the word (`PondSession::exit_fade_step`). A host launcher can enter with no lure, which the signboard does not allow. The lure gate is then disabled, so the session does not stop on this screen (`PondSession::disarm_lure_gate`).

## Point exchange (prize shop)

The shop branch (states `0x78..0x7a`) spends the fishing-point pool `_DAT_8008444C` on items.

| Screen | Function | Behaviour |
|---|---|---|
| Prize list (`0x78`) | `FUN_801d0c3c` | 6 rows. Each prints its item name through the MES `0xC2` item-name token plus the per-unit price; the point total renders capped at `999999`. |
| Quantity picker (`0x79`) | `FUN_801d092c` | "Trade how many?" Max = `min(points / price, limit - owned)`, `owned` being the live inventory count (`func_0x80042f4c`); a not-yet-purchased one-time row treats `owned` as 0. |
| Confirm (`0x7a`) | `FUN_801d06c8` | "Are you sure?" Yes grants `func_0x800421d4(item_id, qty)`, deducts `price * qty`, raises cue `0x206` (`0x801D089C`), and for a `limit == 1` row latches bit `row + venue*8` of `_DAT_8008446C`. |

Row 0 is hidden until the total is greater than its price: the cursor floor is `(price0 < points) ^ 1`, so each venue's top prize only appears once the pool exceeds its price. The cursor **wraps** at both ends: up past the floor lands on row 5, down past row 5 on the floor (`0x801D0CF8..0x801D0D24`). If a purchase takes the pool below row 0's price while the cursor is on row 0, the cursor moves to row 5 before the press is read (`0x801D0C88..0x801D0C9C`), so Up from it lands on row 4. A row is available (white, not grey; `FUN_801d6f90`) when it is affordable, the inventory count is not `99`, and - for a one-time row - its purchased bit is not latched.

**Record** (12-byte stride, 6 rows per venue, read through `PTR_DAT_801d90b8`):

| Off | Field | Meaning |
|---|---|---|
| `+0x00` | `limit` | Max obtainable count: `1` = one-time prize (latched in `_DAT_8008446C`), `99` = repeatable |
| `+0x04` | `price` | Fishing points per unit |
| `+0x08` | `item_id` | Granted item id (SCUS item-name-table space) |

**Venue pages:**

| Venue | Selector `_DAT_8007BAC4` | Table VA | One-time bits in `_DAT_8008446C` |
|---|---|---|---|
| Buma | `0x187` | `0x801D8088` | `0..5` |
| Vidna | `0xF4` | `0x801D80D0` | `8..13` |

Both venues use the same globals for points and purchases. The rows match the curated walkthrough prize lists ([`gamedata.md`](../reference/gamedata.md)) row for row, plus one entry that the walkthroughs do not list. Vidna's row 0 is a 50,000-point one-time War God Icon, hidden until the pool exceeds its price. Row contents decode from the user's disc.

Parser: [`legaia_minigame_formats::fishing_exchange`](../../crates/minigame-formats/src/fishing_exchange.rs); disc-gated `fishing_exchange_real` pins the structural invariants. Engine: `fishing::PrizeExchange` (list floor, availability, quantity cap, confirm), with the grant committed by `World::fishing_exchange_buy` against `World::minigames.fishing_points` and `fishing_prizes_purchased`; disc-free oracle `fishing_exchange_runtime`.

**The list's layout** (`0x801D0DB4..0x801D0F28`): each row from the floor to row `5`, its item name at `(0x52, 0x48 + 16 * row)` through the `0xC2` escape and its price as a six-place field at `x = 0xD4`, both in ink `7` when the row is available and ink `0` (grey) when not; the overlay's points label (`0x801CEF9C`) at `(0x52, 0xB8)` and the pool, held at `999999`, at `(0xD4, 0xB8)`; the cursor hand at `(0x42, 0x48 + 16 * cursor)` only while the list takes the pad; and the panel `(0xA6, 0x40 + 16 * floor, 0xD0, 16 * (8 - floor))`, so a hidden row 0 shortens it from the top. The quantity picker's panel is `(0xA6, 0x50, 0x11E, 0x20)` and the confirm's `(0xA6, 0x80, 0x75, 0x30)`. The list draws no venue name and no owned count.

**The page and the cursor.** The venue select points the list's table pointer `PTR_DAT_801D90B8` at the pond's own page (`0x801CF5F8..0x801CF63C`), so each pond's counter shows its own prizes. The cursor `DAT_801D90A8` is written only by the list routine and zeroed by the overlay's load, so it keeps its value when the list is opened again during a visit. The first opening shows the row that the entry clamp gives: `0` is below the row-0 floor and becomes row `5` *(capture: `minigame_fishing_retail_exchange_list`)*.

Both play hosts route the pad through `World::fishing_exchange_pad`, which runs the list, the quantity picker and the confirm as retail does (`PrizeExchange::pad_step`), and draw them through `legaia_engine_screens::fishing_venue_screen` at retail's pens (`PrizeExchange::list_draw`, `dialog_layers`), with their panels and hands ([the hub menu](#the-hub-menu)).
The retail kernel differential compares the step, every list and dialog pen, the list's inks and every panel with the three routines. The list opens on the session's venue and on `MinigameState::fishing_exchange_cursor`.
The hosts' own exchange keys (`engine-core::fishing_exchange_input`) are the pad's keys on these screens, so a buy is the confirm's Yes on every host. Retail states sit on all three screens, and retail-compare seeds them by the pad path from the idle shore ([retail-compare](../tooling/retail-compare.md#minigame-states)).

The patcher edits prices in place (`--fishing-price`, [`randomizer.md`](../tooling/randomizer.md)).

In the port the exchange opens from the hub's row 3 (or the native window's `Ctrl+P`) and receives all input while open: on the list Up / Down move, Cross or L1 opens the quantity picker, Circle or L2 closes back to the hub, and Left / Right switch the venue page (an addition of the port); the picker and the confirm take the same input as in retail. The native window uses the same screens with these keys: the arrows, Enter to confirm and Backspace to back out; the play page's panel offers a row's Trade, then the picker's `-` / `+` / Trade / Back and the confirm's Yes / No.

## Fishing actors and scene render

The run loop drives a small pool of actor handlers through the actor table, plus the scene render pass:

| Function | Role |
|---|---|
| `FUN_801d1c5c` | **Rod actor**: the first-person rod model, posed in view space, bent by a VDF morph; the source of the line's rod end. See [The fishing line](#the-fishing-line). |
| `FUN_801d26cc` | **Lure tick**: bite logic, the line packet, the fight exits. |
| `FUN_801d2050` | **Lead angler's tick + fish-sprite spawn** (spawn record `0x801D8FAC`). An init-once latch installs the per-frame callback `FUN_801d7c30` into `_DAT_8007ba2c` and records the actor pointer in `DAT_801d928c`. When `DAT_801d9294` steps it spawns the result actor (record `0x801D9024`) with the landed species' model, clip and render scale (special-casing id `8`); see [The landed fish](#the-landed-fish). Motion goes to `FUN_801d2278` and `FUN_801d6028`. |
| `FUN_801d2278` | **Lead's aim, camera and ambient ripple** - see [The shore party](#the-shore-party-and-the-venue-camera). |
| `FUN_801d70ec` | **Flanking members' tick** (spawn record `0x801D8FC4`): calls the height solver `FUN_801d6028`, stores the result into `+0x16`, clears the dispatcher's `+0x10` bit `2` and re-enters `FUN_800204F8`. The solver's change to bit `0x800000` is kept in the stored flag word. |
| `FUN_801d4948` | **Hooked-fish actor** (record `0x801D900C`, spawned at the hook with the species' model and clip, `0x801D3668..0x801D36C4`; its `+0x48` is the lure actor): a sub-state machine on `DAT_801d91c8` (`0` arm, `1` attach to the hooked-fish actor `+0x48`, `2` track) that positions the line end from `DAT_801d9174` / `DAT_801d9178` / `DAT_801d917c`, applies an orbit offset via `FUN_801d7bb8`, and raises the hook SFX cue `_DAT_8007b6da = 0x3a`. Sub-state `4` is the landed fish's lift, the only state in which its body draws. |
| `FUN_801d67bc` | **The result actor's body draw**, called only from its tick (`jal` at `0x801D5468`): the base matrix turned by the actor's Euler angles (`+0x26`, `+0x24`, `+0x28` - Y, X, Z), the camera-lock arm of `FUN_8001CF50` (`+0x52 & 0x400`), the render scale `+0x72`, then each object's animated pose and the mesh leaf `FUN_80043390`; for object 0 it projects the line's tie vertex into `DAT_801D9154`. See [The landed fish](#the-landed-fish). |
| `FUN_801d24ec` | **Sky backdrop** - see [The sky backdrop](#the-sky-backdrop). |
| `FUN_801d6bbc` | **Scene floor pass**, called once from the setup state (`jal` at `0x801CF664`): walks the live actor list (transform + submit + free), then spawns one tile actor per drawn cell of the floor grid at `_DAT_1f8003ec`. Not the field-VM tile board of [`tile-board.md`](tile-board.md), which is a byte cell array installed by script op `0x49`; see [The scene floor buffer](#the-scene-floor-buffer). |
| `FUN_801d78c0` | **Venue camera reset**: zeroes the rotation trio `_DAT_8007b790` / `_DAT_8007b792` / `_DAT_8007b794` and `TR.x` (`_DAT_800840b8`), parks `TR.z` (`_DAT_800840c0`) at `0x974`. It never touches `TR.y`. |
| `FUN_801d79e0` | **Step-layer lookup** for the ground solver - see [The scene floor buffer](#the-scene-floor-buffer). |

### Fishing line

<a id="the-fishing-line"></a>

Retail draws the line as **one** GPU packet a frame, built at the tail of the lure tick (`0x801D3A28..0x801D3D34`): a `LINE_G2` (`0x50`, Gouraud, opaque) whose `+0x08` end is the fish (colour `0x303030`) and whose `+0x10` end is the rod tip (`0x808080`). Both ends are clipped by the overlay's 2-D clipper `FUN_801D56E4` (its one `jal`, at `0x801D3D00`) against the draw-window halfwords `0x1F800388..0x1F80038E`, which the `minigame_fishing` save state holds as `(0, 4, 320, 228)` - retail's 320x224 drawing area. The packet links at the rod tip's depth `>> (0x1F8003A4 + 2)`, the scratchpad byte being `3`.

**The fish end** is the lure actor's `+0x14 / +0x18` with its height zeroed (`sh zero,0x3a(sp)` at `0x801D3A90`), projected by `RTPS` (`FUN_8003D368`) through the scene camera. The polar helper call just before it (`0x801D3AA0`, radius `0x100`) writes two stack words that nothing reads, so it does not offset the point. The unclipped projection is kept at `0x801D9198`.

The lure's tick runs after the lead's, and the last view built before it is the sky strip's. In PSX mode the port projects the fish end through those camera globals with the GTE's rounding, not through the drawn frame's camera.

The rod end of the line is a vertex of the rod model. `0x801D9194` is written by the rod actor (`0x801D1FB4`), which projects `+0x128` into the staged vertex array of its model's object 0: vertex 37. The cast lock spawns the rod actor from the template at `0x801D8FDC` with its model word set to `_DAT_8007B6F8 + _DAT_80084454 + 0x19` (`0x801CFC34..0x801CFC4C`) - scene models `0x19..0x1B` of the venue bundle, one per rod. All three are the same 42-vertex shaft; vertex 37 is the centre of its last ring, on the axis at the far end.

The rod actor is posed in **view space**:

- **Matrix:** the per-mode base `0x8007BF10` (`0x6000 * I` in the fishing mode) with its diagonal forced to `0x6000`. The translation is the actor's `(0, 0x46, 0x64)` pushed through it: `(0, 420, 600)`.
- **Rotation:** `RotMatrixX(pitch)`, `RotMatrixY(0)`, `RotMatrixZ(2 * roll)`, `RotMatrixY(-yaw)`, each post-multiplied (`FUN_800461A4` / `FUN_8004629C` / `FUN_8004638C`).
- **Angles:** `pitch = swing + (lift + bend / 2) / 16`, both divisions truncating (`DAT_801d9134`, `DAT_801d914C`, `DAT_801d9150`); `roll` is `DAT_801d9140`; `yaw` is `DAT_801d911C = 3 * (tip.x - fish.x)` off the previous frame's pair (`0x801D2A90`), which turns the rod toward the fish.
- **Bend:** the morph stager `FUN_8001C604` runs over group 0 at the actor's one morph slot: VDF sub-entry `0`, weight = the bend's low halfword. The venue's sub-entry 0 moves vertices `8..41` of group 0.
- **Projection:** `RTPS` runs under `H = 0xDC` (`FUN_8003D254`); the scene `H` is restored after the draw.

**Swing.** The rod's swing SM is on `DAT_801d91ac`: state `1` dips the pitch term `DAT_801d9134` at `-0x40 * step` down to `-700`, state `10` raises it at `+0x40 * step` up to `0x400`, then latches `0x14` and retires the actor. A landed catch or a line break starts the recover swing (state `10`).

**Rod inputs.** In water (lure state `2`) the lure tick changes the rod as follows:

| Input | Effect per frame delta |
|---|---|
| D-pad down | lift `+0x60`, capped `0x1000` |
| reel held, or fish on | bend `+0x100`, `+0x80` more on Square; capped `0x1000`, or `0x1800` with a fish on |
| D-pad sides | roll target `+/-0x100`, bleeding back at `4`; the roll follows at `0x10` |
| rod actor's own bleed | lift `-0x20`, bend `-0x60` |

When a rod with a fish on is bent past its cap and the countdown `_DAT_801D90C4` has run out, the creak cue `0x201` is stored in ring slot 1 (`0x801D2BD0`) and the countdown restarts at `rand() % 200 + 60` vsyncs.

**The reel's whirr** is a looping sound on SPU voice `0x13`. The press that starts an idle reel keys it on (`0x801D2EB8`), and four sites key it off:

- the lure tick, on each frame the pull is spent with neither reel button held (`0x801D2F30`)
- the line-break arm (`0x801D3C0C`)
- the landed-fish arm (`0x801D3C98`)
- shore state `0xA` (`0x801CF830`), which every return to the shore passes through. An empty line wound in stores state `0x32`, and `0x32` sets `0xA`.

Port: `LureActor::pull_step`, `PondSession::break_line`, the landing arm and `PondSession::shore_fade_step`, on `REEL_WHIRR_VOICE`.

Port: `fishing_actors` - `RodMesh` (the three rods and the bend, lifted off the venue scene's bank), `RodActor` (`tick` = `FUN_801D1C5C`, `drive` = the lure tick's rod writes), `rod_tip_screen` (the integer matrix chain and `RTPS` with the UNR divide, `legaia_render_kernels::gte::divide`) and `fishing_line` (the clip and the packet).

`PondSession` spawns the rod at the cast lock and exposes `line_frame`, which every host calls once a frame with its own projection of the fish end. The native window and the browser play page project through the venue camera (`fishing_venue::fishing_line_frame`) and wrap the packet with `engine-ui::fishing::line`; the minigames page projects the session's own lure (`fishing_pond_state_json`'s `lure_pos`, the tracked point `LureActor::tracked`) with its height zeroed, as for the packet's fish end, and draws a line between the endpoints that `fishing_line_json` returns.
The flight reaches the lure tick's tail too (`0x801D2920` branches there on every frame the power lasts, and the tail builds the packet unconditionally), so the line follows the lure out from the lock as well as while waiting and hooked.

### Rod model

<a id="the-rod-model"></a>

The rod actor draws its model in the same tick that projects the tip. After the morph stager has bent object 0, it passes the object to the per-primitive dispatcher `FUN_80043390` (`jal` at `0x801D1FF4`) with the GTE still holding the rod's matrix and `H = 0xDC`. Its two arguments are the actor's `+0x74` and `+0x78`, which the allocator `FUN_80020DE0` sets to `0x00808080` and `0` (`0x80020F3C..0x80020F40`), so the dispatcher runs **bank 0**: opaque, no depth cue, and the single-sided cull mask `0xFFFFFFFF` (bit 27 of the argument is clear).

All three rods are untextured: rods 0 and 1 are 8 flat triangles, 18 flat quads and 18 Gouraud quads; rod 2 is 7 flat quads, 8 Gouraud triangles and 29 Gouraud quads - dispatcher kinds 12..15.

| Kinds | Bank-0 handlers | Cull | Depth |
|---|---|---|---|
| 12, 14 (triangles) | `0x80043658`, `0x80043B58` | culled when `NCLIP(v0, v1, v2) < 0` (`bltz` at `0x80043700`) | `AVSZ3` |
| 13, 15 (quads) | `0x80043768`, `0x80043C6C` | kept when `NCLIP(v0, v1, v2) > 0`; otherwise kept only when the second `NCLIP`, over `(v1, v2, v3)` after the fourth `RTPS`, is negative (`blez` at `0x80043818`, `bgez` at `0x8004384C`) | `AVSZ4` |

The dispatcher loads `ZSF3 = 0x555 >> s` and `ZSF4 = 0x400 >> s` with `s` the scratch byte `0x1F8003A4` (`0x80043568..0x8004357C`), `3` in the `minigame_fishing` state. A primitive whose `OTZ` is below the scratch halfword `0x1F80037E` (`0x10` in the same state) is dropped; the packet links at `OTZ >> 2` (the word index `OTZ & 0xFFFC` addresses). With `s = 3` that bucket is the mean depth `/ 32`, the scale the line's `IR3 >> 5` links at, so the rod's far end and the line share buckets. The rod actor runs ahead of the lure tick, so in a shared bucket its packets draw after the line, and the rod tip covers the end of the line.

Port: `fishing_actors::rod_faces` (per-vertex projection, both culls, the two averages, the cutoff and the bucket) over `RodMesh::prims`, with the pose that the rod actor records each tick (`RodActor::pose`), reached through `PondSession::rod_faces`. The native window and the browser play page wrap each face with `engine-ui::fishing::rod::fishing_rod_prim` and submit them ahead of the line in the same screen-prim pass. The minigames page fills the faces `fishing_rod_json` returns in the same draw order, each face in its corners' mean colour (its canvas has no per-vertex colour, so Gouraud quads lose their gradient there).

### Pond records in PSX mode

Each placed record of the pond's map loads its own `RT` and `TR` before its mesh is drawn, and the translation is rounded down to whole units once per record. Baking the map in world space folds that rounding into each corner separately and moves some corners a pixel. In PSX mode the port therefore places every record through its own registers; the clean frame keeps the world-space bake.

### Shore party and venue camera

<a id="the-shore-party-and-the-venue-camera"></a>

The driver's setup state (`0x801CF59C..0x801CF7D8`) picks the venue's [anchor tile](#venue-select) `(tx, tz)` and spawns three actors on it through `FUN_80020DE0`, the spawn record's `+0x04` half (the model word) set to `0`, `1`, `2` before each call:

| Spawn | Record (tick) | Model | `+0x14` | `+0x18` | `+0x26` | Clip `+0x5C` | `+0x6A` | Flag `0x01000000` |
|---|---|---|---|---|---|---|---|---|
| lead | `0x801D8FAC` (`FUN_801d2050`) | `0` | `tx << 7` | `tz << 7` | `0x800` | `2` | - | set |
| second | `0x801D8FC4` (`FUN_801d70ec`) | `1` | `(tx << 7) + 0x60` | `tz << 7` | `0x680` | `0xB` | `8` | cleared |
| third | `0x801D8FC4` | `2` | `(tx << 7) - 0x60` | `(tz << 7) - 0x40` | `0x600` | `0xC` | `8` | cleared |

The models are the global pool's party slots, so the three are the party in order: Vahn in the middle, the second member to his right, the third to his left and a step nearer the camera. The lead's clip resolves against the resident party clip bank (his standing idle); the other two play records `0xA` / `0xB` of the venue scene's own ANM bank, whose rigs match their field bodies bone for bone. The `minigame_fishing` library state has exactly these three actors at `(4736, -128, 10752)`, `(4832, -128, 10752)` and `(4640, -128, 10688)`; the `-128` is the ground solver's step layer.

Each body is posed at its clip cursor `+0x68`: the three clips carry the blend bit (header byte `+1` bit `0`), so `FUN_8001BE80` blends the cursor's frame toward the next by its low four bits. Port: `fishing_scene::sample_keys`.

**The lead's tick** (`FUN_801d2278`) writes `TR.y = 0x400 - 6 * (+0x16)`, decrements the timer `DAT_801d9060` by the frame step, and once it has gone negative (`bgez` at `0x801D22EC`, so a dwell of `n` holds for `n + 1` single-step frames) rolls a dwell of `rand() % 200 + 0x78` and a point out in the water (BIOS `rand`): an offset of an on-stack copy of the actor's `+0x14..+0x18` trio, `x` plus a jitter and `z + 0x400` plus a jitter, `y` kept (`0x801D22A4..0x801D23C8`). It spawns a ripple there (`FUN_80021B04(sp+0x10, sp+0x18, record, 0x1000)`, `0x801D23FC`), with record `0x801D8ED8` on `rand() & 1` and `0x801D8F44` otherwise, rotated by `(0, rand() & 0xFFF, 0)`, the roll's first draw.
Both records are move-buffer parts (`[i16 model_sel = 0][u16 0][bytecode]`) whose bytecode makes the part a render-mode-4 default-arm node (op `0x13`): what draws is the procedural ring `FUN_80028158` builds ([`effect_default_arm`](../../crates/engine-effects/src/effect_default_arm.rs)), and the program ends the part. Nothing writes the position back, so the lead does not move. In the idle state (`DAT_801d926c == 0xc`) the D-pad (`0x8000` / `0x2000`) turns his facing `+0x26` in `0x40` steps clamped `0x700..0x900`, and the camera yaw and focus follow him. In every other state (the fades, the hub, the point exchange) he and the camera do not move, but the ripples continue; the port gates the pad on `PondSession::aims_the_lead`.

**The rings' clock.** A ring part ticks once a game frame on that frame's step, as every part does (`FUN_80021DF4`), not once a vsync. The lure's ring is seated after the parts have ticked, so on the frame it appears it has only the run of its own seat behind it. *(disassembly)*

**The camera** the same state reads: angles `(0, 0, 0)`, `TR.x = 0` and `TR.z = 0x974` from `FUN_801d78c0`; `TR.y = 0x400 - 6 * y = 0x700`, yaw `-((facing + 0x800) & 0xFFF)` and the focus `(-x, 0, -z)` from `FUN_801d2278`; and `H = 0x140`, which the setup stores at `0x801CF764` in place of the field's `0x200`. Under the field's 6x world scale this gives a level camera behind the party, with the lead's head just below the centre of the frame and all three members visible from the waist up.

Port: `fishing_venue::party_placements` (the table), `venue_camera_view` (the camera), `lead_spawn`, and `fishing_actors::FishWander` / `fish_camera` (the lead's facing step, ripple roll and camera publish).

**The party's idle clips** step in the actor tick `FUN_800204F8` once a game frame, by the rate `+0x6A` through the clip header's gate times the frame step `DAT_1F800393`. Both banks' idle records are gated with divisor `4`, so the lead (rate `0x10`) moves `8` sixteenths a vsync and the other two (rate `8`) move `4`: over a fifteen-frame clip the lead loops every `30` vsyncs and the others every `60`. They keep stepping under the hub menu and the exchange.
A PCSX-Redux poll of `minigame_fishing_retail_shore` with Triangle at vsync `30` shows the lead's cursor advancing by `24` and the others' by `12` on every step-`3` pass, at the shore and in the hub *(capture)*. Port: `FishingSurface` steps its cursors once per venue game frame on that frame's step (`FishingVenue::frames`, `clip_cursor_tick`), however often the host redraws. The minigames page steps its own copies the same way: `fishing_party_json` carries each member's gated `step`, and `fishing_venue_frame_count` / `fishing_venue_frame_step` name the venue frames it has not stepped yet.

Both play hosts draw the frame through one engine surface, `engine-minigame-scenes::fishing_scene::FishingSurface`: the `other1` venue (its environment pack instanced by the `.MAP` placements and terrain layers, plus the walk ground), the three party bodies on their clips, and the [fishing camera](#the-fishing-camera), which at the shore is the venue camera over the lead, so the D-pad aim turns him and the view together. The native window uploads it into its minigame 3D slot (`refresh_fishing_gpu`); the browser play page draws it as its `fishing` screen (`play_mg_fishing_scene_*`). The minigames page seats the same three bodies and frames them through the same camera (`fishing_party_json` / `fishing_venue_vp`).

Retail replaces the field with the fishing scene, and the return warp restores the backed-up field. The port keeps the departure field loaded while the pond is shown and runs the [return's teardown](#leaving-the-pond) on it when leaving. The cast lure starts from the lead's position at his rest facing `0x800`, as retail's lure spawn reads the lead actor's `+0x14` / `+0x18` / `+0x26` (`0x801CFC78..0x801CFC98`), and on his footing `+0x16`, the float solver's height over the venue `.MAP` at the seat (`-128` on the first shore, `-64` on the second; `fishing_venue::lead_anchor`), which the lure's height takes less `0x80`.

### Leaving the pond

The shore signs fade the field out with a screen tween that stays black (`34 01 FF FF FF 28` in `map02` `P1[7]`, then the `3E 64` warp). No script op removes it; the return does. The exit stores the field-entry word `2` (`FUN_80026018`), and on that word the field init runs `FUN_801D7518` over its seven actor lists (`0x801D6D00..0x801D6D58`), which retires every actor whose handler is the colour tween `0x801DDC20`; the MAN loader then clears the tween latch `_DAT_8007B62C` (`0x8003B45C`). *(disassembly)* A scene with a standing grade gets it back from its entry script, which runs again on the same return.

The port does the same in `World::seat_warp_field_return`, for a minigame's return and a fight's alike: the overworld comes up on the entry fade with the party at the sign *(capture, and the native window from the sign to the pond and back)*.

### Fishing camera

<a id="the-fishing-camera"></a>

The player does not control the camera. Its nine globals - pitch / yaw / roll `_DAT_8007B790..94`, `TR` `_DAT_800840B8..C0`, the focus `_DAT_80089118..20` - are written only by the overlay. The driver's state decides which write runs:

| When | Writer | Writes |
|---|---|---|
| State `10` | `FUN_801d78c0` | rotation and `TR.x` zeroed, `TR.z = 0x974`; the lead's `+0x10` bit `0x80000` cleared |
| Idle (`0xc`) | `FUN_801d2278`, the lead's tick | yaw, `TR.y` and focus off his seat and aim ([above](#the-shore-party-and-the-venue-camera)) |
| Cast press | state `0xc` | sets the lead's `0x80000` bit; `FUN_801D2050` skips `FUN_801d2278` while it is set (`0x801D20DC..0x801D20F0`), so his publish, aim and ripple roll stop until the next state `10` |
| Wind-up (`0xd`, `0x801CFA18..0x801CFB2C`) | the driver | `TR.z -= step << 7` (floor `0x514`), `TR.y -= step << 6` (floor `0x5DC`), pitch `+= step << 3` (cap `0x50`), focus `+=` the [polar offset](#the-shared-polar-offset-helper-fun_801d7bb8) of the facing at radius `0x14` |
| Lure in the water (`+0x22 == 2`) | `FUN_801d26cc` | yaw `= d / 4 - aim` (`0x801D29E8..0x801D2A80`); pitch toward `0x50 + (0x7D0 - record) * 0x17E / 2000` by `step << 3` while the record is under `0x7D0` (`0x801D3084..0x801D3158`) |
| Catch close-up (line actor sub-state `4`) | `FUN_801d4948` | first frame: save every global, focus on the fish, `TR = (0, 0, 0x1000)`, pitch `0`; each frame `TR.y = 0x200 - 4 y`, `TR.z -= step << 4`, pitch `-= step << 2`, yaw `-= 14 step`; restore once `+0x22 > 0xD2` |
| Showcase (`0x20`, `0x21`) | the driver | focus `(-0x1280, 0, -0x2A00)` (venue `0`) or `(-0x1700, 0, -0x1200)` (venue `1`), pitch `-0x208`, `TR = (0, 0x706, -0x654)`; `0x21` raises the pitch `5 step` a frame to `-0x28` |

In the yaw, `aim = (facing + 0x800) & 0xFFF` and `d` is `aim` less the bearing from the cast origin to the lure (`FUN_80019B28`), wrapped into `-0x800..0x800`: the lead's yaw turned a quarter of the way toward the lure. The wind-up moves the eye toward a point over the water and tilts it down, so the shore party ends up behind the eye. The in-water pitch then tilts the view further down as a fish is reeled in. After a line break or a missed strike nothing more is written, and the pose stays until state `10`.

Two retail states confirm the arithmetic. `minigame_fishing_retail_ready` shows the reset plus the lead's publish on venue `1`: angles `0`, `TR = (0, 0x580, 0x974)`, focus `(-0x1700, 0, -0x1180)`. `minigame_fishing_retail_lure_cast` shows the cast pose: `TR = (0, 0x5DC, 0x514)`, pitch `0x18B` - the in-water target for its line record `349` - yaw `0` with the lure straight out, focus `0x12C` out from the lead. Its live lure (`0x801D9184`) is `349` units from the cast origin (`0x801D918C`): the line record is that distance.

The rod and the party are never visible together. The rod actor exists from the cast lock to the recover swing, the same period as the wind-up camera. During it the eye is past the party, and the frame shows the rod over the water (the `lure_cast` state's framebuffer). The draw order of rod and party therefore does not matter in retail. Its packets link at ordering-table words near the front ([The rod model](#the-rod-model)), so they draw over the water and the line.

Port: `engine-fishing::fishing_actors::VenueCamera` holds the globals with one method per write site; `VenueCameraDriver` maps the session's phases onto them (the frame the session enters `WindUp` is the cast press, retail's thirteenth wind-up frame is the first `Power` frame), stepped once a frame by the venue frame (`fishing_venue::tick_venue_actors`) on `FishingVenue::camera`.

Every host builds its view from those globals (`fishing_venue::venue_camera_globals_view`): the native window and the browser play page through `FishingSurface` and the line projection (`fishing_venue::venue_view`), the minigames page through `fishing_venue_vp`, and the native window also folds them into its engine camera's globals. The minigames page has no free camera.

One input differs in the port: the bearing takes the lure at the record's distance along the facing plus the port lure's sideways drift.

The close-up's lift starts at the lure's height: sub-state `4` never reseeds the 24.8 accumulator `0x801D9178` (its first frame writes only `+0x3E` and the actor's `+0x16`, `0x801D4BC0` / `0x801D4BDC`), so the arc rises from where the reel left the lure. On the landing frame that height is the sink step's cap against the **previous** frame's record, since the cap (`0x801D2F44..0x801D2F7C`) runs before the tail that measures the record again and lands the fish. The retail film agrees: a record-`314` cap of `64` lifted at step `3`, then `4`, gives the fish's `-49`, `-196`, `-339`, `-477` (`CatchLift::from_height`, `the_catch_lift_starts_from_the_lure_height_as_the_film_reads`).
The session's lure actor has the same capped height (`LureActor::y_fixed`), which `VenueCameraFrame::lure_height` passes to the lift.

### Landed fish

<a id="the-landed-fish"></a>

A landed catch is drawn by two actors, one after the other, with the same body: scene model `_DAT_8007B6F8 + 0x1C + species` (the venue's models `0x1C..=0x25`, after the rods) on clip `species + 1`, the venue ANM bank's record `species`, at the hook's render scale `+0x72` (`DAT_801D9108`).

**The close-up.** The hooked-fish actor (`FUN_801d4948`, record `0x801D900C`) exists from the hook on, but every sub-state of its tick sets its `+0x10` bit `0x2`, one of the render dispatcher's skip bits (`& 0xA`), so it never draws during the fight. Sub-state `4`, the lift, clears it (`0x801D4AE8..0x801D4B00`), and the frame on which the lift spawns the result sets it again (`0x801D520C`). During the lift the body draws as an ordinary node at its world point: `+0x14..+0x18` from the lure's 24.8 accumulators `0x801D9174..0x801D917C`, its height raised by the lift's ballistic arc ([The fishing camera](#the-fishing-camera)), no rotation of its own. In the retail film of a catch the arc's peak is at height `-2809`, after `150` frame-steps.

**The plate.** The result actor (`FUN_801d5298`, record `0x801D9024`, spawned by the lead's tick with `+0x52 = 0x420`) draws the body itself through `FUN_801d67bc` and then sets its own skip bit. Two `.rodata` tables indexed by species set it up: `0x801D8534 + species * 8` holds the Euler angles (into `+0x24` / `+0x26` / `+0x28`) and a hang offset, and `0x801D7E30 + species * 4` the object-0 vertex the line ties to. Each tick:

1. the first tick seats the height `+0x16 = 0x7D0 - hang`; each tick adds `4 * step` to the plate counter `+0x1A` and takes `18 * step` off the height, held at `-hang` (`0x801D52CC..0x801D5388`), so the fish rises into the frame from below and settles;
2. it links one Gouraud line (`0x50` packet, `0x801D538C..0x801D53E8`) from `(x, 0)` in colour `0x30` down to `(x, y)` in colour `0x80`, `(x, y)` being the tie vertex's projection `DAT_801D9154` from the previous frame's draw;
3. `FUN_801d67bc` draws the body. Bit `0x400` of `+0x52` sends the node through `FUN_8001CF50`'s camera-lock arm ([renderer](renderer/view-matrix.md#camera-relative-nodes-fun_8001cf50)): the position `(0, y, 0x3E8)` is taken in eye space, times the base scale. The matrix is the base `6 * I` turned by the angles, multiplied by the base once more through `MVMVA` with the 16-bit `IR` saturating, so an axis-aligned pose (which every pose on the disc is) draws at eight times, not six or thirty-six, then the render scale.

**The morph.** Only species `8` has a movement in addition to its clip. Both spawns give its body one morph lane (`0x801D21A4..0x801D21D0`, `0x801D36CC..0x801D3704`): VDF sub-entry `1` of the venue's buffer, starting at weight `0`, rising and falling at `0x88` a vsync. The actor's `+0x62` bit `0x1000` restarts the ramp each time it returns to rest, so the lane swings between `0` and `0x1000` every `61` vsyncs as long as the body exists.

The plate's clip step `FUN_800204F8` runs the ramp and `FUN_801d67bc` stages the vertices (`jal 0x8001C604` at `0x801D6ABC`) before it projects the tie. Port: `engine-minigame-scenes::fishing_catch::morph_weight`. The port starts the first body's clip and lane at the lift, where it first draws; retail spawns that actor at the hook, so the two can be at different points of the swing.

In the retail film the tie is at `(159, 92)` once the fish settles; the port's kernel gives `(160, 93)`.

**White fade.** The close-up ends with a white screen. On the first frame whose starting `+0x22` passes `0x87` (`slti v0,v0,0x88` at `0x801D50D0`, behind the gate word `0x801D92A8` the first stage raised), the lift calls `FUN_801d7964` twice (`0x801D5110`, `0x801D5134`), each a fade template spawned through `FUN_80024E80(t, 1)`:

| Fade | Kind | Ramp | Start delay | Hold |
|---|---|---|---|---|
| first | `1` (`B + F`) | black to white over `0x3C` frames | none | `0x50` frames |
| second | `1` | white to black over `0x1E` frames | `0x8B` frames | none |

The spawn wrapper stamps id `1` into the template (`sh s2,0x18` at `0x80024EBC`), the quad's ordering-table bucket, so the white covers the HUD sprites and leaves the font text over it. The screen is white through the end of the close-up and the showcase's cut, and the second ramp reveals the picture again as the showcase tilts. The retail film shows the brightening sky, the white frames with only the lure label and count over them, and the release.

Port: `LineActorFrame::flash` at the second stage, `CATCH_FLASH_FADES`, and `FishingVenue::catch_flash`, stepped every venue frame. The native window and the browser play page append `FishingVenue::catch_flash_prims` to the HUD sprite primitives; the minigames page adds `fishing_catch_flash_json`'s quads over the pond and its sprites, under its text.

**Effect parts.** The close-up's rings, sparks, halo and rainbow are the overlay's own move-VM part records. The line actor spawns them through `FUN_80021B04` in three places:

| When | Records | Where |
|---|---|---|
| first frame (`0x801D4BF4..0x801D4D40`) | eight sprite-arm parts (op `0x23`): `0x801D7E68`, `7EAC`, `7EF0`, `7F34`, `7F78`, `8044`, `8000`, `7FBC` | `(-0x3E8, -0x1388, -0x4B0)` off the fish, each later one climbing by its own step (`0x7D0`, `0x5DC`, `0x4B0`, `0x578`, `0x640`, `0x708`, `0x7D0`): the halo, the flare and its dotted rings |
| every frame (`0x801D4E38..0x801D4F0C`) | `0x801D8D30`, `8D9C`, `8E0C`, default-arm rings | `0x64` above the fish: the first on a `rand()` heading (`+0x26`), its `+0xBC` / `+0xBE` `0x800` or `0x400` by bit `0` of `_DAT_80083838`; the second thrown up to `0xFF` aside on `x` and `z` by two more draws; the third where the second landed |
| first stage, per tier the strength clears | `0x801D8CDC` through `FUN_801D7A5C` with `0x1028` and `0x1037` | the eye-space points `(0x190, 0x190, 0x3E8)`, `(-0x190, 0x190, 0x320)`, `(0, -0x190, 0x320)`, `(0, 0, 0x3E8)`: the record is camera-locked (`+0x52` `0x400`), and each burst's three rings take the colour words `0x00F00000` / `0x8000` / `0xF0` and fan out by the spread - the rainbow |

The tiers read the fight strength `DAT_801D91B8` (`0x801D4F34`), not the points the catch scored.

Port: `FishingVenue::seat_catch_sprites`, `seat_catch_trail` and `seat_catch_rings` add them to the venue's part scene (`ripple_fx`) beside the ambient ripples. They use `RippleRecords`, which reads every record that the venue spawns from the overlay. `ripple_draws` lists the sprite-arm and default-arm draws; `ripple_world_mesh` places a camera-relative part through `camera_relative_model_prefix` under the venue camera.
The native window draws them in its effect pass, the browser play page through `ripple_world_mesh`, and the minigames page adds `fishing_ripples_rgba`, the same mesh rasterised out of the pond VRAM (`FishingVenue::ripple_rgba`), over its frame. `_DAT_80083838` is taken as a frame counter's parity (inference: its only static writer clears it). Test: `fishing_catch_body_disc`.

Port: `engine-fishing::fishing_actors::catch_fish` decides which body draws where (`CatchFishPlace::World` through the close-up, `CameraLocked` on the plate, from `VenueCameraDriver::lift_point` and `PondSession::catch_result`), `camera_locked_linear` builds the saturated matrix, `plate_fish_y` the height ladder; the tables decode through `legaia_minigame_formats::fishing_species::parse_catch_poses`.

`engine-minigame-scenes::fishing_catch::CatchBodies` holds the ten bodies and poses them into raw world vertices, a camera-locked body placed through the inverse of the frame's view. The native window and the browser play page draw them as part of `FishingSurface`'s mesh and the plate line through `fishing_line_screen_prims` (`FishingScene::catch_line`); the minigames page appends the same span to its pond buffer (`fishing_catch_positions`) and strokes `fishing_catch_line_json`. Tests: `fishing_catch_body_disc` (engine-scene-host), `the_landed_fish_is_posed_and_hung_on_the_plate` (web-minigames).

### Sky backdrop

<a id="the-sky-backdrop"></a>

`FUN_801d24ec` draws the sky as a screen-space strip every frame, at ordering-table word `0x400` behind the whole venue:

1. It stores `(0x17, 0x50, 0xA0)` into the `r0 / g0 / b0` clear-colour bytes of both draw environments (`0x801D24F8..0x801D2544`) - the blue above the strip.
2. It saves the yaw global `_DAT_8007B792`, zeroes it, rebuilds the view (`FUN_800172C0`), loads the eye trio as `TR` (`FUN_8003D1EC`) and projects the view-space point `(0, 0, 0x1000)` (`FUN_8003D368`): straight ahead at the camera's pitch, so its `(sx, sy)` is the horizon.
3. The strip spans `sy - 0x74 .. sy + 0x8C` (256 rows) and starts at column `((sx + focus_x / 64 + yaw) & 0xFF) - 0xFF`, with `focus_x` the stored (negated) focus `_DAT_80089118`, rounded toward zero, and `yaw` the saved global. So it scrolls as the lead aims and differs between the two ponds.
4. Six 128 x 256 `POLY_FT4`s follow, two per 256-pixel step, alternating the 8bpp pages `0x88` / `0x89` (VRAM `(512, 0)` / `(576, 0)`), `u 0..0x80`, `v 0..0xFF`, CLUT `0x7D40` (row 501), colour `0x80`. Then the yaw is put back and the view rebuilt.

The `minigame_fishing` library state's ordering table holds exactly these six packets, from `x = -169`, `y 19..275`. The texture is part of the pond bundle's own TIM upload.

The strip uses the camera of the previous frame when an actor writes the camera. The lead's tick `FUN_801d2050` calls the strip last, after its own camera publish (`FUN_801d2278`), and the driver's switch runs before the actor list, so the shore view, the wind-up and the showcase affect the strip on the same frame. The lure tick's in-water pose and the line actor's catch close-up run after the lead's tick and affect it on the next frame. The `minigame_fishing_retail_catch_lift` run confirms this: its two ordering tables have the strip from `(-132, 164)` and `(-76, 150)`, the projections of the step-`4` close-up globals at `+0x22 = 51` and `47`, while the RAM has the globals of `55`.
On the landing frame the strip still uses the in-water pose, whose horizon is above the frame (`(-187, -189)` in `minigame_fishing_retail_lure_cast`).

**The in-water pose is one frame behind the line.** The lure tick writes the camera before it moves the lure: the yaw at `0x801D29E8..0x801D2A80`, the pitch off the line record at `0x801D3084`, and the new record from its tail at `0x801D3A40`. The yaw's bearing runs from the cast's spawn (`0x801D918C`) to the lure's own point (`0x801D9184`). It is not a point straight ahead at the record's length, because the record is the direct distance and includes the sideways part of a drifted lure. The landing frame jumps from its arm to that tail (`0x801D29E0`) and writes no pose. Port: `PondSession::in_water_from`.

Port: `VenueCameraDriver::sky_camera` keeps the globals the lead's tick saw, and `fishing_venue::venue_sky_positions` builds the strip from them (`sky_quads_stored`, with the camera's stored focus word, which the wind-up moves out over the water and the close-up sets on the fish) and places it under the frame's own camera.

Port: `fishing_scene::sky_quads` (the strip), and `sky_mesh` / `sky_positions`, which unproject each screen corner through the venue camera to a far eye-space depth, so the strip and the clear-colour plate are drawn as world-space geometry that covers the retail screen rects on every host. The surface moves them every frame with the lead's aim; the minigames page places them per venue (`fishing_sky_*`).

### Scene floor buffer

<a id="the-scene-floor-buffer"></a>

`FUN_801d6028` is the **ground-height solver**: given an actor it returns the world height under it and maintains the actor's off-floor flag. It is shared library code in the overlay band above `0x801D0018` - the fishing, slot-machine and debug-menu dumps of it are byte-identical - and the dance overlay's floor pass `FUN_801d3a2c` indexes the same tables. Port: [`minigame_floor`](../../crates/engine-field/src/minigame_floor.rs).

Three regions of the buffer at `_DAT_1f8003ec` matter:

| Region | Offset | Layout |
|---|---|---|
| Tile records | `+0x0000` | `0x20` bytes each, indexed by tile id |
| Terrain bytes | `+0x4000` | row pitch `0x80`. Low nibble = index into a 16-entry height ramp; high nibble = the four sub-cell wall bits the field collision probe `FUN_801cfe4c` reads (`>> 4 & quadrant`) |
| Cell grid | `+0x8000` | `u16`, row pitch `0x100`. Tile id in bits `0..8` plus flag bits (`0x800` step layer, `0x1000` clears the off-floor flag, `0x4000` water) |
| Step layers | `+0x10000`, `+0x12000` | sub-tables searched by `FUN_801d79e0` |

The height solver never reads the wall bits, and the collision probe never reads the height nibble.

### Pond swell

<a id="the-pond-swell"></a>

The water moves because the heights of its floor tiers change. `FUN_801d03b0`, called from the driver's shared tail (`jal 0x801D03B0` at `0x801D037C`, reached by every running state), rewrites the head of the 16-rung floor-height ladder at `0x1F80035C` (base register `0x1F800314`, offsets `+0x48..+0x4E`) each frame:

```text
ladder[0] = 0                                    sh zero,0x48(a1)
ladder[1] = (sin[angle         & 0xFFF] >> 8) - 10   +0x4A
ladder[2] = (sin[angle + 0x400 & 0xFFF] >> 8) - 10   +0x4C
ladder[3] = (sin[angle + 0x800 & 0xFFF] >> 8) - 10   +0x4E
angle += DAT_1F800393 << 4                       0x801D9118, unmasked
```

`sin` is the shared 4096-step table at `*_DAT_8007B81C`, the SCUS sine at `0x80070A2C` (its entries truncate toward zero, so a rounded sine is one off on a fraction of them), and each shift rounds toward zero (`bgez` / `addiu 0xFF` / `sra 8`). The three rungs are one sine at three phases, each swinging `-26..+6` world units.

The `other1` walk ground references floor tiers `0..=3` only: tier `0` is the shore, which stays flat because its rung is `0`, and tiers `1..=3` are the water cells. The field ground pass resolves each cell corner's tier through the ladder on every frame it draws ([renderer](renderer.md#the-field-ground-pass-two-emitters-one-gate)), so neighbouring corners on different tiers rise and fall out of phase, and the water surface moves up and down. The textures do not change: a `minigame_fishing_retail_ready` run under PCSX-Redux logs no `MoveImage` / `LoadImage` / `StoreImage` call across 120 vsyncs and no VRAM word outside the framebuffers changes, while the semi-transparent water `POLY_FT4`s (tpage `0x3C`, CLUT `0x7BC5`) keep their UVs while their corners move.

The ladder's other rungs are `-(i * 0x20)` in that capture (`-128 .. -480`). The tile actors that the floor pass `FUN_801d6bbc` spawns are placed once (it is called from the setup state only, at `0x801CF664`), so placed props keep the height they were spawned at; only the ground pass and the floor solver read the ladder every frame.

Port: `fishing_chrome::water_swell` (pinned to the capture's ladder reads, and run against the routine by the retail kernel differential) over `fishing_venue::swell_sine_table` (the SCUS table, through `sin_4096`), run every venue frame by `fishing_venue::tick_venue_actors` into `FishingVenue::floor_ladder`, which the floor solves and `fishing_scene::swell_ground_positions` read. The angle steps `DAT_1F800393 << 4` once per game frame, as in retail; a vsync between two game frames does not move it (`PondSession::vsync_step`).

**The map's objects also use the ladder.** The floor pass places an object at its own tile's rung plus the record's `y` (`0x801D6D64..0x801D6D84`). The decoration sweep takes the mean of the four tiles of a cell's corner block each frame (`0x801F6FC8..0x801F7040`), so an object on the swell's tiers moves with the water: Buma's reed at cell `(40, 97)` is on tiers `3 0 1 0` (`minigame_fishing`). Port: `fishing_scene::AfloatCell` over `fishing_venue::setup_floor_lut`.

**The cells' raised cue.** A cell whose record has a cull radius draws with the dispatcher's lowest cue weight, toward the word at `0x8007BB48`. The venue does not write that word, so it keeps the departure's value. From the overworld, where both signboards are, this is `0xF0F0F0`, and no baked channel of the pond is higher. After a field scene it is `0x808080`, and every channel above `0x80` draws one unit lower (`minigame_fishing`, entered from a town). Port: `FishingVenue::cell_cue_far`.

The solver reduces the actor's `+0x14` / `+0x18` world pair to a **half-cell** index (`>> 6`) and halves that toward zero for the grid index, so a floor cell is 128 world units and the half-cell's low bit is the quadrant. The sub-cell fraction is the raw coordinate's low seven bits.

| Cell bit `0x800` | Height |
|---|---|
| clear | If all four corner nibbles agree, that ramp entry exactly (early return). Otherwise the four corners are bilinearly blended over the fraction in `0x80` units per axis, with the `>> 14` biased `+0x3fff` when negative. |
| set | The four corners are averaged by a plain `>> 2` (no rounding bias, unlike the blend), and a step-layer patch found by `FUN_801d79e0` in the `+0x10000` layer (falling back to `+0x12000`) subtracts a whole step scaled `0x20` plus a 2-bit quadrant bias scaled `0x10`. |

The flag maintenance runs before either path and is never skipped. A negative flag word only ORs `0x800000` in; a non-negative one clears the bit and re-raises it when the cell lacks bit `0x1000`.

**Step-layer lookup.** `FUN_801d79e0` reads sub-table kind `a0 = 2` of a floor layer: `i16` body offset at `kind * 4 + 2`, `i16` count at `+4`, record stride the resident byte `0x8007B318 + kind` = `4`. It scans linearly for the record whose first two bytes are the grid `(x, z)` and returns the record pointer or null. Port: `minigame_floor::step_patch_in_layer` / `step_patch_lookup`.

## HUD

### Persistent HUD

`FUN_801d13f0` is drawn every frame by the driver tail, all rows at brightness `0x80`:

- the best-catch row (`_DAT_80084458`, glyph `0x1a`);
- the point-total row (`_DAT_8008444c`, capped at `999999`, glyph `0x1c`);
- the selected lure label, one of three overlay strings picked by `_DAT_80084450` = 0/1/2 (any other index draws no label);
- a lures-remaining line: a caption, the live inventory count of item `_DAT_80084450 + 0x9d` (`func_0x80042f4c`) as a 4-digit number, and a trailing caption.

### Catch HUD

`FUN_801d1580` renders the live cast state: the line length `DAT_801d927c`, the lure height `DAT_801d9178` (the `DEPTH` row and the second term of `LINE`), the cast-power word `DAT_801d9274` as a percent and a bar (`FUN_801d1a90`), and - gated on `DAT_801d91b4` - the fight's depth `DAT_801d9298` and tension `DAT_801d9168` bars (`FUN_801d1870`).

**Visibility.** The driver's tail draws it while `DAT_801d9058` is set, and the state's own arm writes that word before the tail reads it. The wind-up `0xd` sets it (`0x801CFA34`). State `10` (`0x801CF8BC`), the shore `0xc` (`0x801CF9A4`), the catch `0x1E` (`0x801CFD44`) and the showcase's cut (`0x801CFE54`) clear it.

A frame therefore draws the HUD by the state it opened in. The shore clears the word before it tests the press, so the frame on which the wind-up is pressed does not draw it. The landing frame still draws it, because the lure tick lands the fish after the tail, and so does a frame that returns to the shore. Port: `PondSession::catch_hud_drawn` (`the_catch_hud_follows_the_state_a_frame_opened_in`).

**When the line breaks.** The break arm (`0x801D3C0C..0x801D3C64`) leaves the hooked word `DAT_801d91b4` set, and state `10` clears it on the way back to the shore, so both gauges stay up under the `LINE BREAK!` banner. The break happens at the end of the lure tick, after that tick has posed the camera, so the camera still follows the lure on the break's own frame and holds from the next. Port: `PondSession::catch_hud`, `VenueCameraDriver::frame`.

**The values are one frame behind the lure.** The tail's call (`jal 0x801D1580` at `0x801D0304`) comes before the lure tick, so `LINE`, `DEPTH`, the falling `POWER` of a flight and both gauges show the values from the start of the frame. The meter before the lock is the driver's own word and is current. The banner timers are updated in the same tail (`0x801D01A4..0x801D0270`), so a banner first draws the frame after its event. The splash timer `DAT_801D90F0` is seeded only by a matched cadence with no fish on (`0x801D3224`); the hook seeds `DAT_801D9160` alone (`0x801D3688`), and a splash that is already shown continues. Port: `PondSession::catch_hud`, `fishing_banner_frame`.

**Power and depth.** The power word is the meter until the lock and then counts down during the flight, so `POWER` falls to `0 %` by the landing (`0x801D28D0`, `0x801D2924`). The height is set by the flight and then by the in-water arm of the lure tick (`0x801D2F44..0x801D3080`): under record `0x190` it is capped at `(record - 0xFA) << 8`; past it a Light lure (`0`) rises `pull * 0x600 >> 13` a frame-step and snaps from below `0x1400` to `0x1900`, a Normal lure (`1`) rises `pull * 0x500 >> 13` and snaps from below `0x5000` to `0x5A00`, a Heavy lure keeps its height, and the result is never negative.

`minigame_fishing_retail_lure_cast` has `0x5A00` and shows `DEPTH 4.5 m`, `LINE 5.4 m` from record `349`. Port: `PondSession::catch_hud` (`line_extent` from `LureActor::y_fixed`, `cast_power` from the lure's fuel once cast), `LureActor::sink_step`.

```text
length  = max(record - 300, 0) * 100 >> 9  +  max(DAT_801d9178 >> 9, 0)
          drawn as  length / 10  .  length % 10
power % = power * 100 >> 12
```

`record - 300` uses the same `300` base as the hook check, and is written back to `DAT_801d9280` each frame. The power percent is of the `0x1000` meter ceiling. A debug length print sits behind the global print flag `_DAT_8007b9b0`.

**LINE readout layout.** Digit style `0` draws an eight-slot right-aligned field at `x + 8 * slot`, so the whole part at `x = 0xDA` puts its units digit at `0x112` and the tenths at `0xE8` land at `0x120`. The plate (record `0xB`, `104 x 16` at `0xD4`) has its own `.` (about `0x11B`) and `m` (about `0x129`) in its texels.

The routine then emits record `0x10` at `(0x114, 0x30)` (`0x801D16B0..0x801D16C8`, no branch around it) - a `16 x 16` cell at page `u = 128` with a second `m`. It falls on the whole part's units digit. Nothing patches record `0x10`, and the runtime table in the `minigame_fishing` state matches the disc. It does not show, because the ordering table draws it before the plate and the plate's opaque band covers it ([HUD palette](#engine-port)).

### Banners

Five one-shot animators take their timer value as a frame count and return whether they are still active. Four share one ramp: slide in at 8 px/frame, hold at `x = 0xa0` from frame `0x14`, slide off from frame `0x8c` (`x = frame*8 - 0x3c0`, joining the hold continuously), active while `frame < 0xc8`.

| Function | Timer | Glyph | Motion | Seeded by |
|---|---|---|---|---|
| `FUN_801d78ec` | `DAT_801d9160` | `7`, `y = 0x78` | ramp from the left | the hook (`FUN_801d26cc`, with `DAT_801d91b4 = 1`) |
| `FUN_801d75dc` | `DAT_801d915c` | `0xd` | mirrored, `x = 0x140 -` ramp | reel-in complete with a fish on (record below `0x136`) |
| `FUN_801d6f10` | `DAT_801d9268` | `0x19` | mirrored | the miss / retry state `0x2d` |
| `FUN_801d7528` | `DAT_801d9164` | `0xc`, drawn twice | ramp and its mirror, converging on `0xa0` and parting again | the line break; state `0x28` waits on it |
| `FUN_801d71d4` | `DAT_801d90f0` | `0x416` / `0x816` pair | strike splash, below | a cadence match before the hook (`DAT_801d91b4 == 0`) |

The strike splash sits at `x = 0xa0`, rising one pixel every 32 frames from `y = 0x50`. Its brightness ramps `frame*8` up to a `0x80` hold at frame `0x10`, holds until frame `0x88`, then fades `0x80 - (frame-0x88)*8` to expire at frame `0x98`.

### Bar and digit primitives

`FUN_801d1870` and `FUN_801d1a90` are the same gauge bar on the two axes. Each emits a three-glyph frame - a start cap, a body stretched by `segments << 12` along the bar's axis, an end cap - at brightness `0x80`, then overlays the fill quad. The fill is `segments * value * 8 / 0x1000` pixels long and its brightness ramps `value * 0xff / 0x1000`.

| Function | Axis | Glyphs | Fill direction |
|---|---|---|---|
| `FUN_801d1870` | horizontal | `3` / `4` / `5` | left to right |
| `FUN_801d1a90` | vertical | `0` / `1` / `2` | upward from the bottom cap |

`FUN_801d1870`'s first argument selects the fill colour ramp only (`g` = `value * 0xff >> 12`):

| `param_1` | Fill RGB | Used by |
|---|---|---|
| `0` | `(0xbc, g, 0)` - constant red against the ramp | depth gauge |
| `1` | `(g, ~g, 0)` - the ramp against its complement | tension gauge |
| other | colour stores skipped; the buffer keeps its previous contents | no call site |

`FUN_801d1a90` takes no style argument: it is a four-argument function that stores `0xbc` into red unconditionally.

**Digit field.** `FUN_801d76e0` lays a number out in a fixed **eight-slot** field: slot `i` holds `value / 10^(7-i)` and is emitted only once that quotient is non-zero, so leading zeros are blank and the number is right-aligned. The last slot is pre-seeded with `0`, so zero draws a single `0`. The first argument picks the slot pitch: `0` = 8 px, anything else = 16 px. A negative value draws nothing: the fill leaves seven slots at `-1` and puts the negative quotient in the units slot, which the draw loop's `bltz` skips.

The two styles use two emitters: `FUN_801D7DD8` patches sprite record `6` to `u = digit * 8 + 0x28`; `FUN_801D7D44` patches record `0x18` to `u = digit << 4` and draws it twice, as ids `0x418` / `0x818`.

The fill loop is shared with `FUN_801D1308`, the Muscle Dome door/init overlay's decimal readout (same `-1` init, pre-seeded units slot, `!= 0` store gate, eight `/10` steps by the `0x66666667` magic multiply). The emit halves differ: `FUN_801D1308` has one emitter, one pen and one widget id (`9`), and passes the digit by patching that widget descriptor's texture column (`digit * 8 - 0x80`) and CLUT in place, restoring the CLUT on return. The port shares the fill - `number_digit_cells` takes its slots from `engine-ui::muscle_dome_hud::decimal_slots` - and keeps the emit halves apart.

### Sprite emitter

`FUN_801D63B0` draws one record of the 29-entry, 20-byte sprite table at `0x801D8590` as a `POLY_GT4`. A record holds a 20.12 cell scale, texpage, CLUT, the `u v w h` cell, top and bottom RGB, a semi-transparency bit and an ABR rate.

- An id's upper bits (`id >> 10`) override the record's blend with that rate and, at `2`, swap in the white palette `0x7DCF`.
- A non-zero first argument anchors the quad's top-left corner on `(x, y)`; zero centres it.
- Each channel is `colour * brightness >> 8`.
- Every quad links at ordering-table bucket `3` (`_DAT_801D9158`).

Every record cuts the 4bpp page at `(832, 0)` with a palette of the `(0, 503)` strip. That is the first TIM of the `other1` bundle's texture list, byte-identical to a retail fishing state's VRAM, so the pond VRAM each host already uploads holds the art.

### Draw helpers and chrome leaves

Each is pinned to PROT 0972 by content and reached from a fishing-overlay caller ([VA aliasing](#va-aliasing-in-this-band)).

| Function | Signature | What it does |
|---|---|---|
| `FUN_801d74b0` | `(cx, y, w, val)` | Centred bar-widget draw. Skips when `y > 0xF0`; otherwise stages widget kind `0x44` via `FUN_80034b6c` and emits through the bar-widget dispatcher `FUN_8002c69c` at `(cx - w/2 - 2, y + 6)` with width `w` and fill `val`. Called by the driver and the shop / help helpers. |
| `FUN_801d7964` | `(x, rgb0, rgb1, y, arg4, arg5)` | Coloured screen-fade spawn. Unpacks two packed 24-bit colours and the coordinates into an on-stack fade template, then spawns the fade actor via `FUN_80024e80(template, 1)`. |
| `FUN_801d03b0` | - | The pond swell: rewrites the head of the floor-height ladder every frame, which moves the water. See [The pond swell](#the-pond-swell). |
| `FUN_801d7c30` | `(actor, mode)` | Ripple spawn hook. Non-zero mode does nothing; mode zero spawns the `0x801D899C` part at `(actor+0x14, 0, actor+0x18)` - world XZ, not a screen point. Installed, never called: see below. |
| `FUN_801d7a5c` | `(.., packed)` | Ring burst: spawns the part record that its caller passes (`0x801D8CDC` from the landed fish) three times and fans them apart (below). |

**Splash burst forms.** `FUN_801d7a5c`'s fourth argument packs a spread in the low 12 bits and a form bit at `0x1000`:

| Form bit | Where the nudge lands | Parts moved |
|---|---|---|
| set | the part's `+0x80` sub-block (`+0x34/+0x36`) | first by twice the spread, second by once |
| clear | the part's own `+0x14/+0x16` | first `-spread` on both axes, third `+spread` on x and `-spread` on y |

Each form leaves one of the three parts where it is, and the two forms use different rotation-word triples.

Port: `fishing_chrome` (`water_swell`, `venue_camera_reset`, `float_actor_tick`, `splash_burst`, `centred_panel`, and the cadence ring reset shared with `ReelCadence`).

`FUN_801d7c30` is installed but never called. Its one reference is the lead's tick `FUN_801d2050`, which stores it in the slot-B hook `_DAT_8007BA2C` (`0x801D20B0..0x801D20B4`), and only the move VM's op `0x20` calls that slot ([`move-vm.md`](move-vm.md#0x20---slot-b-module-hook)). No part program the overlay seats issues op `0x20`: every part record the image addresses (the spawn records of all eighteen `FUN_80021B04` sites, the splash spawner's records, both ambient-ripple records and `0x801D899C` itself) runs to its op-`0x08` halt without one. The hook is therefore unused in retail, and the port has no body for it; the row is in the ignore list's `unreferenced` section.

## Scene geometry helpers

The fishing overlay has its own copies of four small geometry routines. It is a slot-A occupant, so the field overlay (PROT 0897) is not resident while it runs and none of its code in the `0x801CE818+` window is available. All four are confirmed at their printed VA by disassembling PROT 0972 at base `0x801CE818`; the field overlay holds unrelated code at each address.

| Function | Shape | What it computes | Caller |
|---|---|---|---|
| `FUN_801d7030` | `(x, z) -> bool` | Walk-grid wall probe, **high** nibble | lure tick, `0x801D2E10` |
| `FUN_801d765c` | `() -> cells` | Separation of two overlay globals, in sub-cells | hooked-fish handler |
| `FUN_801d56e4` | `(&p, &q)` | 2-D segment clip against the draw window | lure tick, `0x801D3D00` (the line) |
| `FUN_801d5c2c` | `(&p, &q, &o0, &o1)` | 3-D segment transform + depth clip | none |

**`FUN_801d7030(x, z)`** queries the terrain-byte grid at `*(_DAT_1F8003EC) + 0x4000`, the same grid the field's per-axis collision uses ([field-locomotion.md](field-locomotion.md)). The two coordinate conversions differ:

- `z` truncates toward zero (`z < 0` is biased `+0x3F` first), then is biased **`+2` sub-cells**;
- `x` rounds up unconditionally (`(x + 0x3F) >> 6`), then is biased **`-1`**.

The byte it addresses is `((z_cell / 2) & 0x7F) * 0x80 + ((x_cell / 2) & 0x7F)` - `z` picks the row, `x` the column. The sub-cell bit is `1 << ((x_cell & 1) + 2 * (z_cell & 1))`, tested against the byte's high nibble (`>> 4`). A leaf: no frame, result in `v0`. Port: `fishing_actors::walk_grid_overhead`, driven from [`LureActor::probe`](#the-lure-the-bite-tick-probes).

**`FUN_801d765c()`** reads two `(i16 x, i16 y)` pairs from `0x801D9184` and `0x801D918C` (`+0` = x, `+4` = y - the pair the hooked-fish handler feeds to the bearing helper `FUN_80019B28`), squares and sums the absolute component differences, normalises through the SCUS `isqrt`-style helper `FUN_8005AF0C`, arithmetic-shifts right by 6, and clamps a negative result to zero. The `>> 6` is the 64-unit sub-cell step, not the 128-unit tile. Port: `fishing_actors::tracked_point_separation`.

**`FUN_801d56e4(&p, &q)`** clips a 2-D segment in place. `p` and `q` are `(i16 x, i16 y)` pairs; the bounds are the four halfwords of the scratchpad draw context at `0x1F800314`: `+0x74` x-min, `+0x76` y-min, `+0x78` x-max, `+0x7A` y-max. The body is eight arms, each bound applied to each endpoint in turn, `p` before `q`. An arm fires only when the endpoint it moves is outside the bound **and the other endpoint is strictly inside it**, so a segment wholly outside one bound is left alone. Every arm has the same fixed-point form; for x-min on `p`:

```text
t   = ((q.x - bound) << 12) / (q.x - p.x)
p.y = q.y + (((p.y - q.y) * t) >> 12)     +0xFFF bias rounds a negative product toward zero
p.x = bound
```

Port: `fishing_actors::clip_segment_2d`.

**`FUN_801d5c2c(&p, &q, &o0, &o1)`** is the 3-D sibling. It pushes both endpoints through the GTE wrapper `FUN_8003D344` (one `MVMVA`, rotation x V + TR) into on-stack view-space triples. If both transformed Z values fall inside the near cutoff `_DAT_1F80037E` it zeroes the two output pairs and returns. Otherwise it writes the transformed coordinates back through `p` / `q` and clips against the depth bound at `0x1F800314 + 0x6A` with the same `<< 12` / `>> 12` lerp.

It has no caller. A five-form reference sweep (literal word at every alignment, `lui`+`addiu` / `ori`, `jal`, `j`, PC-relative branch) over `SCUS_942.54`, every base-mapped overlay image and every raw PROT entry finds zero references to `0x801D5C2C`, and the overlay holds exactly one literal pointer in the surrounding `0x801D5000..0x801D63FF` band, so it is not reached as `table_base + index` either. It is dead code that the linker kept, so the port has nothing to connect it to.

Confidence: **Confirmed** for the arithmetic of all four (disassembly of the extracted 0972 image).

### Shared polar-offset helper (`FUN_801d7bb8`)

<a id="the-shared-polar-offset-helper-fun_801d7bb8"></a>

`FUN_801d7bb8` is byte-identical across the fishing, slot-machine and debug-menu overlay images, so it is shared library code the hub overlays link, like the [ground-height solver](#the-scene-floor-buffer). The dump at this VA under the field overlay (PROT 0897) reports `0 instructions`; that is the empty-dump artifact, not another copy.

```text
FUN_801D7BB8(angle, radius, &out_a, &out_b, scale)
    i      = angle & 0xFFF                     a full turn is 4096 steps
    *out_a = sin_table[i] * radius * scale >> 12
    *out_b = cos_table[i] * radius * scale >> 12
```

- **Tables.** The pointers live at `_DAT_8007B81C` (sine) and `_DAT_8007B7F8` (cosine). `FUN_80026BE0` installs the pair at boot from the SCUS statics `0x80070A2C` and `0x8007122C` (4096 entries, amplitude `0x1000`; [`functions/runtime-libs.md`](../reference/functions/runtime-libs.md)). They are `0x800` bytes apart - a quarter turn of an `i16` table - so the pair is one 5120-entry run read at two phases.
- **Entries** are `trunc(0x1000 * sin)`, truncating toward zero. A computed table that rounds instead differs on about half the entries by one LSB, and `radius` multiplies that error. Oracle: `engine-scene/tests/minigame_polar_trig_tables_disc.rs`.
- **Shift.** Both products are formed at full 32-bit width and folded by a plain arithmetic `sra`, which rounds toward minus infinity - unlike the `bgez`-biased shifts the HUD emitters use. A 12.12 `scale` gives a 12.12 result.

Port: `minigame_floor::polar_offset`. **Confirmed** arithmetic.

Every `jal` to `0x801D7BB8` in the fishing image passes an actor's `+0x26` facing word as the angle and the frame delta (`0x1F800393`) as the scale, so the result is a facing-relative world offset for one frame:

| Caller | What it offsets |
|---|---|
| `FUN_801CF3BC` case `0xD` | camera translation `_DAT_80089118` / `_DAT_80089120`, radius `0x14` |
| `FUN_801CF3BC` case `0x14` | the cast lure spawn, `actor.xz - polar(facing, 200)` |
| `FUN_801D26CC` | the lure's per-frame run along the rod facing |
| `FUN_801D4004` / `FUN_801D4948` | the hooked-fish run and the line / celebration actors |

The slot machine's reel cylinders do not use it: `FUN_801D0FA8` reads the same two table pointers inline.

Case `0x14` writes the lure point the walk-grid probe reads: `DAT_801D918C` (x) / `DAT_801D9190` (z) and their `<< 8` fixed-point copies `DAT_801D9174` / `DAT_801D917C`. The halfword between them, `DAT_801D918E` (`0x801D918E`), is the lure's **height**: the arm stores `actor + 0x16` less `0x80` there (`sh $a0, 2($a2)` at `0x801CFCEC`), with its `<< 8` copy in `DAT_801D9178`. So the tracked triple is `(x, y, z)` in the same `+0x14 / +0x16 / +0x18` order the field player record uses. **Confirmed.**

## VA aliasing in this band

The dumps covering `0x801d1xxx` and `0x801d6f00..0x801d78ff` are runtime captures whose overlay labels are unreliable: a save-state slice can keep bytes from a previously resident overlay, so a file labelled for one minigame can contain another's code at some VAs. Attribute by content, not by filename. The functions on this page are identified by what they read (the lure item ids `0x9d..0x9f`, the `DAT_801d9xxx` globals, the shared emitter `FUN_801d63b0`), and the arbiter byte-matches all five minigame-overlay captures at each helper VA back to `fishing(972)`.

Two specific cases:

- `FUN_801d3db4`: the `undoc` tool attributes this VA to `overlay_0971`. The fishing occupant is the cadence recogniser, pinned by its reads of `DAT_801d9064` / `DAT_801d91dc` / `DAT_801d91e4` and its calls to `FUN_801d7450` / `FUN_801d746c`.
- `FUN_801d72a0`: settled by the clean static extract (file offset `0x8A88`) as the two-page [help-panel renderer](#the-hub-menu). Confirm gating lives in the buy / sell helpers, not in this body.

## RAM state

Overlay-resident unless noted; `_DAT_8008xxxx` are in the persistent save block.

**Session and cast**

| Address | Type | Meaning |
|---|---|---|
| `0x801d926c` | `u32` | Mode-state word for `FUN_801cf3bc`. |
| `0x801d90d0` | `u32` | Venue (`0` Buma, `1` Vidna). |
| `0x801d905c` | `s32` | Screen-fade level (down-ramped on fade-in, up-ramped on exit). |
| `0x801d9274` | `s32` | Cast-power meter; oscillates `0x20..0x1000` in state `0x14`, locked on cast. |
| `0x801d9278` | `s32` | Cast-power oscillation direction (`+1` / `-1`). |
| `0x801d927c` | `s32` | Line length / record value shown on the HUD. |
| `0x801d9280` | `s32` | HUD length term `max(record - 300, 0)`, written back by `FUN_801d1580` each frame. |
| `0x801d9178` | `s32` | Lure height, 24.8; also the second length-readout term (`>> 9`), drawn alone as the lower readout. |
| `0x801d9298` | `s32` | Line depth / sink value during the fight, clamped to `0` .. half the ceiling `0x801d929c`. |
| `0x801d90dc` | `u32` | Rod / lure select cursor (`0..2` = lures, `3`+ = rods). |
| `0x801d90bc` | `u32` | Result-accept word, raised by the result plate. |

**Bite and species**

| Address | Type | Meaning |
|---|---|---|
| `0x801d90e8` | `u32` | Cast band (0..4): spawn-table column. |
| `0x801d90ec` | `s32` | Band-check countdown: falls by the frame step every state-`0x19` frame, hooked or not, and is zeroed by the check body; armed `0x40` by a cadence match, during which the band holds and the strike credit stays boosted. |
| `0x801d9064` | `s32` | Last decoded reel button (`0` / `1` / `2`). |
| `0x801d91dc` | `u32` | Cadence ring write index (mod 16). |
| `0x801d91e4` | `u64[16]` | Cadence ring - sixteen `{button, held-frames}` entries. |
| `0x801d91cc` | `u32` | Hooked-fish species id; indexes the species table. |
| `0x801d91b8` | `s32` | Fight strength (the fish-weight sum, stored once at the hook); feeds the score, the rank plate and the lift. |

**Fight**

| Address | Type | Meaning |
|---|---|---|
| `0x801d9168` | `s32` | Tension gauge, `0..0x1000`. |
| `0x801d91b4` | `u32` | Set at the hook; gates the catch HUD's depth + tension block and the strike-splash seed. |
| `0x801d9058` | `u32` | Catch-HUD flag: set by the wind-up, cleared by the shore and by the catch. |
| `0x801d910c` | `u32` | Fish behaviour sub-state: `0` sink, `1` run, `2` / `3` dart. |
| `0x801d9110` | `s32` | Countdown to the next fish-behaviour re-roll. |
| `0x801d91a4` | `u32` | Line-break latch (`2` tension roll, `3` line end off screen). |

**Timers and actors**

| Address | Type | Meaning |
|---|---|---|
| `0x801d9160` | `u32` | From-left banner timer (`FUN_801d78ec`); seeded at the hook. |
| `0x801d915c` | `u32` | From-right banner timer (`FUN_801d75dc`); cancels `0x801d9160` while running. |
| `0x801d90f0` | `u32` | Strike-splash timer (`FUN_801d71d4`). |
| `0x801d9060` | `s32` | The lead's ambient-ripple dwell timer. |
| `0x801d9294` | `u32` | Fish-sprite spawn step latch; seats the result actor. |
| `0x801d928c` | `u32` | The lead angler's actor pointer, saved by `FUN_801d2050`, read by `FUN_801d4948`. |
| `0x801d91c8` | `u32` | Line / landed-fish actor sub-state (`0` / `1` / `2`, and `4` for the landed fish). |
| `0x801d91ac` | `u32` | Rod swing state: `1` cast, `2` hold, `10` recover, `0x14` done. |
| `0x801d9134` | `s16` | Rod swing pitch term, `-700 .. 0x400`. |
| `0x801d9150` | `s32` | Rod bend: a pitch term and the morph weight. |
| `0x801d914c` | `s32` | Rod lift (D-pad down). |
| `0x801d9140` / `0x801d9144` | `s32` | Rod roll and its target (D-pad sides). |
| `0x801d911c` | `s32` | Rod yaw toward the fish, `3 * (tip.x - fish.x)`. |
| `0x801d9194` / `0x801d9198` | `i16[2]` | Projected rod tip / fish point - the line's two ends before the clip. |

**Save block**

| Address | Type | Meaning |
|---|---|---|
| `0x8008444c` | `s32` | Fishing-point score, capped at `999999`. |
| `0x80084450` | `u32` | Selected **lure** index (`0..2` = Light / Normal / Heavy, items `0x9d..0x9f`): spawn-table row, HUD label, SFX base. |
| `0x80084454` | `s32` | Rod index (`0..2`, items `0xa0..0xa2`): scales the tension change; a band-4 gate condition. |
| `0x80084458` | `s32` | Best-catch point value. |
| `0x8008445c` | `u32` | Best-catch fish id. |
| `0x80084460` | `s32` | Cast counter: +1 per cast at lure landing. Magnitude and parity gate band 4; parity flips the lure's wall-contact drift. |
| `0x8008446c` | `u32` | Prize purchased bitmask. |

The pad globals `_DAT_8007b850` (held) and `_DAT_8007b874` (edge) and the frame step `DAT_1f800393` are the shared field globals; see [`field-locomotion.md`](field-locomotion.md) / [`script-vm.md`](script-vm.md).

## Engine port

The rules engine is the crate [`engine-fishing`](../../crates/engine-fishing/README.md), modules `legaia_engine_fishing::fishing*`. Entry point: [`fishing.rs`](../../crates/engine-fishing/src/fishing.rs).

| Retail | Port |
|---|---|
| `FUN_801cf3bc` state `0x14` | `CastPower` (bounds `0x20..=0x1000`, seed `0x40`) |
| `FUN_801d4004` | `TensionGauge`, `FishAi` |
| `FUN_801d5298` | `FishingRecord`, `FishingSpecies::score_for`, `PondSession::catch_result` |
| `FUN_801d7450` / `FUN_801d3db4` / `FUN_801d746c` | `ReelInput::from_pad_mask`, `ReelCadence` |
| `FUN_801d26cc` | `band_roll`, `BandCheck`, `band4_gate`, `spawn_species`, `LureActor`, `fishing_line` |
| `FUN_801d1c5c` | `RodActor`, `RodMesh`, `rod_tip_screen`, `rod_faces` |
| `FUN_801d2278` / `FUN_801d4948` | `FishWander`, `LineActorSim` |
| `FUN_801d4948` sub-state `4`, `FUN_801d5298` / `FUN_801d67bc` (the landed fish's body) | `fishing_actors::catch_fish`, `camera_locked_linear`, `plate_fish_y`; `engine-minigame-scenes::fishing_catch` |
| `FUN_801d712c`, entry scan | `select_owned_rod`, `entry_rod_index` |
| `FUN_801d0474` / `FUN_801d72a0` / `FUN_801d0f5c` | `FishingMenu`, `help_panel_layout`, `RodLureSelect`, `FishingHub` |
| `FUN_801d0c3c` / `FUN_801d092c` / `FUN_801d06c8` | `PrizeExchange` |
| `FUN_801d6028` / `FUN_801d79e0` / `FUN_801d7bb8` | `minigame_floor::ground_height`, `step_patch_lookup`, `polar_offset` |
| `FUN_801d13f0` / `FUN_801d1580` | `engine-ui::fishing::hud::persistent_hud_draws`, `catch_hud_draws` (+ `length_display` / `extent_display` / `cast_power_percent`) |
| `FUN_801d78ec` / `FUN_801d75dc` / `FUN_801d71d4` / `FUN_801d6f10` / `FUN_801d7528` | `banner_from_left_draw` / `banner_from_right_draw` / `strike_splash_draws` / `banner_miss_draw` / `banner_converge_draws`, `BannerTimer` |
| `FUN_801d1870` / `FUN_801d1a90` / `FUN_801d76e0` | `bar_frame` / `power_bar_frame` / `number_digit_cells` |
| `FUN_801D63B0` | `engine-ui::fishing::sprite` over `legaia_minigame_formats::fishing_sprites` |

**Session.** `PondSession` combines the kernels into the cast -> wait -> strike -> fight -> score loop. It is the only fishing session: the minigames page drives it directly (`crates/web-minigames/src/fishing_web.rs`), and the native window and the browser play page run it through `World::tick_fishing`. No Sony bytes are baked in; the species, spawn, cadence, sprite, prize and caption tables decode from the user's disc.

**Runtime wiring.** Fishing installs as a suspending scene mode (`SceneMode::Fishing`; `World::enter_fishing_session` / `tick_fishing` / `exit_fishing`). The door warp and both play hosts' launchers (`Ctrl+L` in `play-window`, the Fish button on the browser play page) all reach it through `SceneHost::enter_fishing_from_overlay`.

The session seeds from the persistent words the world keeps between sessions (`World::minigames.fishing_points` / `fishing_best_points` / `fishing_best_fish` / `fishing_lure` / `fishing_rod` / `fishing_casts` / `fishing_prizes_purchased` - retail `_DAT_8008444C..0x8008446C`), and `exit_fishing` writes every one back. The lure lands in the `other1` venue map (`SceneHost::fishing_venue_map`), the same bytes the minigames page reads.

**Events and cues.** Each frame's session events (`World::minigames.fishing_events`) seed both hosts' banner one-shots and drive the pond's cue clock (`PondCueClock`): the hook cue on the strike frame, and the celebration's stage and tier cues on the frames the line actor raises them (its timer past `1` and past `0x72`), off the fight strength `DAT_801D91B8` rather than the award - not on the landing frame.

The overlay's cues are direct ring stores, resolved through the venue scene's bundle (the fishing init loads no `efect.dat`): `0x204` into slot 2 at the lure landing, `0x206` into slot 0 on a purchase, the rod creak `0x201` into slot 1, and the cast's two presses into slot 0: the static confirm `0x20` as the wind-up starts and the swish `0x202` as the meter locks (`fishing::cast_cue`, read off the phase a game frame left and entered).

All three hosts raise all of these cues, the minigames page through `fishing_pond_tick`
and `fishing_exchange_buy`.

The hook cue `0x3A` and the catch cue `0x2B` are category 6, and the venue's region holds the overlay's own bank (PROT 1197) in slot 2, so both are silent on every host: the [residency rule](../formats/sfx-table.md) stages one bank under its own slot and does not reproduce slot 6's stale header over foreign samples.

**Actor-side frame.** Both play hosts run the overlay's actor frame through one kernel, `engine-scene-host::fishing_venue::tick_fishing_venue_on_host` (actors on `World::minigames.fishing_venue`); each host's `tick_fishing_actors` is that call plus applying the returned venue-camera writes to its own engine camera. It covers:

- the lead angler (`FishWander`, spawned by `fishing_venue::lead_spawn`), aimed by the held D-pad while the cast is idle (only in the `Idle` phase - retail stops his tick's publish, aim and roll at the cast press), spawning the rolled ripple: the overlay's own record (`fishing_venue::RippleRecords`, cut at the warp) seated as a move-VM part (`engine-effects::summon::SummonScene`) and ticked every frame until its program ends.
  The native window draws the rings through its effect-mesh pass (`World::active_effect_kind4_draws`).
  The rings sample the boot-resident atlas (page `(960, 256)`, CLUT row `(64, 510)`), which no venue TIM uploads, so the venue VRAM stages it the way the field scene pre-pass does (`FishingSceneAssets::load`, `BuildOptions::system_ui`); without it every ring texel uses a blank palette and the ring is invisible. The native effect pass draws them under the pond's surface camera (`FishingScene::vp_raw`), not the field follow camera, which is a different projection.

  The browser play page draws the venue through its single-mesh path, which has no effect pass, so it draws the rings in the pond's own pass and camera: `FishingVenue::ripple_world_mesh` places every ring in raw world space (`play_mg_fishing_ripple_*`) and the page uploads pond and rings as one mesh while any ring is live. The minigames page, which runs the same step (`fishing_venue::tick_venue_actors`) over its own session, draws them as stage triangles (`FishingVenue::ripple_screen_tris`, `fishing_ripples_json`) with each triangle's mean packet colour.
  The catch close-up's parts are the overlay's own records too, seated in the same part scene ([The landed fish](#the-landed-fish));
- the venue's `rand()` draws, off the session's stream (`PondSession::draw_rand`): retail has one `rand()`, so the lead's re-target roll (`FUN_801D2278`, five draws) and the landed fish's trail (`FUN_801D4948` sub-state `4`, three draws a lift frame, `0x801D4E9C` / `0x801D4EC4` / `0x801D4EDC`, the frame that ends the close-up included) advance the stream that the next cast's band, strike and species rolls read. In the replay film the port's `rand()` word equals retail's during a catch's whole close-up and plate *(capture)*. Pinned by `fishing_venue::tests::the_wander_rolls_on_the_ponds_rand_stream`;
- the venue floor solve: the pond `.MAP`'s extended footprint is read at entry (the `_DAT_1F8003EC` buffer) and the actor settles onto it each frame through `fishing_chrome::float_actor_tick` -> `minigame_floor::ground_height`, over the venue's live ladder `FishingVenue::floor_ladder`;
- the pond swell (`fishing_chrome::water_swell`), every venue frame, into that ladder; `fishing_scene::swell_ground_positions` changes the heights of the drawn ground from it, so the water moves on the native window, the browser play page (both through `FishingSurface`) and the minigames page (`fishing_scene_ground_positions`);
- the camera: the [fishing camera](#the-fishing-camera)'s driver, stepped every frame, its globals folded into the engine camera's retail global trios (`Camera::globals`: the `_DAT_8007B790..` / `_DAT_800840B8..` / `_DAT_80089118..` axes);
- the reeling-line actor (`LineActorSim`): armed on the hook (the `HOOK_CUE` arm phase), tracked through the fight, and run through the staged catch celebration on a landed fish - the stage word `DAT_801D92A8` firing `CELEBRATE_CUE` on the arm's second frame, every unlocked `celebration_bursts` tier's rings and cue once the timer passes `0x72`, the flash pair past `0x87`, each once at any frame step, and the hand-back to the tracking sub-state past `0xD2`;
- the strike splash (`fishing_chrome::splash_burst`) on the cadence-match event, the point-exchange panel framed by `centred_panel` (it does not move: `FUN_801d74b0` reads no offset), and the overlay's developer readout (`debug_tile` / `debug_readout_visible`) when the dev-menu session is up and the pad modifier is held.

**HUD consumer.** `fishing_hud_draws_for` (in [`engine-ui::fishing::hud`](../../crates/engine-ui/src/fishing/hud.rs)) renders the `HudDraw` list - the fishing sibling of `battle_hud_draws_for`. It draws `Number` and `Count` items through the ported digit field as font-atlas text, resolves `Caption` items against host-supplied strings (read from the disc by `legaia_minigame_formats::fishing_captions`), resolves `Glyph` ids and gauge fills through a host-supplied atlas lookup, and routes `Bar` / `PowerBar` through `bar_frame` / `power_bar_frame`. An id for which the host has no sprite is dropped.

The sprite half - the HI SCORE / POINT plates, gauge labels and caps, banners, score digits - goes through `engine-ui::fishing::sprite`. The native window and the browser play page draw the quads in their screen-primitive pass; the minigames page rasterises them over its pond VRAM (`screen_prim_raster::rasterize_rgba_overlay`) onto its HUD canvas.

With the table decoded, `FishingHudAtlas::sprites_drawn` leaves the text consumer only the captions and the lure count.
The gauge fills are sprite-pass primitives too, at the rect the bar helpers write (`BarFrame::fill_rect`: `x + 8`, `y + 5..y + 11` horizontally; `x + 5..x + 11` up from the bottom cap vertically). Both helpers `AddPrim` the fill ahead of the frame glyphs into the same bucket, so the fill draws over the frame.
Retail textures it from a resident system patch (`tpage 0x1F`, CLUT `0x7F84`, one grey texel of `14` in five bits) that is not in the pond VRAM. The port fills it with the flat colour that this texel gives, `(14 * c) >> 7` per channel (`BarFrame::fill_drawn_rgb`). The text consumer's `solid_src` fill and the play page's `bars` payload remain only for a host without the table.

**HUD palette.** Every HUD record except the last three (`0x1A..0x1C`, whose semi-transparency byte is `0`) is a semi-transparent (`ABR 1`) `POLY_GT4`, but the `(16, 503)` and `(0, 503)` palettes have no STP bit, so on the GPU every texel draws opaque.
The catch HUD depends on it: `FUN_801d1580` also draws the lone `m` glyph (record `0x10`) at `(0x114, 0x30)`, straddling the units digit and the LINE plate's baked-in point. Retail's ordering walk draws it first and the plate's opaque band over it, so it never shows.
A renderer that blends every texel of a semi-transparent prim shows a stray `m` over the readout (`22m4 m` for `22.4 m`). The screen-prim passes therefore split a semi-transparent prim per texel ([renderer-port](renderer-port.md)).

## Cast and line

<a id="the-cast-and-the-line"></a>

The cast starts when the power meter is locked (`FUN_801CF3BC` state `0x14`): the lure spawns `200` units per frame step behind the angler's facing, and the spawn point stays as `0x801D918C` / `0x801D9190`. The line record is the distance of the lure from that point, taken every frame in the lure tick's tail (`FUN_801D765C`, through the SCUS root `FUN_8005AF0C`), so it starts near `400` at the power meter's settled step of `2` and grows with the flight.

**Flight** (`FUN_801D26CC`, `0x801D279C..0x801D2944`). Each frame the lure's 24.8 accumulators take `26 * polar(facing, -(power * 640 / 4096), step)` on X and Z, and the height takes `fall / 10 * step << 8`, with `fall` starting at `0x40` and rising `3 * step`. Once the tracked height is above zero the power falls an extra `120 * step`, and a height past `0xC8` sets it to zero; it always falls `50 * step`. The lure lands on the frame where it goes below zero: the cue `0x204` and the cast counter. A short cast lands within the `500` units that the band check requires, so no fish can bite on it.

**In the water** (`0x801D2C3C..0x801D2DC8`). The lure moves by `polar(heading, -0x900, step) * pull / 4096`, where `heading` is the bearing from the spawn point to the lure, plus the rod's sway across the facing while a pull runs. The pull comes from presses: a press on an idle reel sets `0xA00` (Cross) or `0xC00` (Square), it falls `0x80` a frame-step and drops to nothing under `0x600` (`0x801D2E60..0x801D2F40`). The press word carries the auto-repeat pulse, so a held button pulses every 8 vsyncs after 32. An empty line under `0x136` ends the cast (`0x801D3C68`); a hooked one lands the fish. The flight's landing arm jumps to the same tail (`j 0x801D39C4` at `0x801D29E0`) with `+0x22` already `2`, so a cast that comes down inside `0x136` ends as an empty line on its landing frame.

## Open questions

<a id="open"></a>

The retail tables, kernels and screens above are confirmed. The points below describe the code in `PondSession` that connects them:

- **Line break.** The ceiling roll and the loss of the lure are ported ([Port fight model](#port-fight-model)); the break starts the same banner as retail's break arm, the converging `LINE BREAK!` pair, and cancels the hook banner (`FishingBanners::on_snapped`). The session waits for the pair to finish as state `0x28` does and returns to the shore on the frame it ends (`fishing::tests::a_broken_line_returns_to_the_shore_when_its_banner_ends`). The far-record strain is ported as well.
- **The lure's rings.** Record `0x801D892C` is spawned at the landing (`FUN_80021B04` at `0x801D29B4`) and, in the water, on every frame of a live reel pull or a hooked fish (`0x801D39A4`, `sh zero,0x16` so at `y = 0`): the trail of rings behind a reeled float (`PondEvent::LureRing`, `FishingVenue::seat_ring`). The ring grows through the mode-2 radius channels at scale `0x400`. Both spawns OR `0x800000` into the part's `+0x10` (`0x801D29D0`, `0x801D39B4`), so the ring links ten buckets nearer than its depth and clears the water in front of it; the lead's ripple is spawned without the bit. The ring is additive (TSB `0xC83F`, ABR `1`, packet colour `103`) and a PCSX-Redux film of `minigame_fishing_retail_lure_cast` shows it bright over the water *(capture)*.
  The native window draws it in its effect-mesh pass under the pond's surface camera; the browser play page merges `ripple_world_mesh` into the pond's own mesh. In PSX mode both hosts upload the pond with its ground cells' refs (`FishingSurface::ground_refs`), so a cell links at `(max SZ >> 5) + 2`, behind the coplanar ring, and the ring paints over it ([host drift](../tooling/host-drift/open-differences.md#the-fishing-pond-rings)).
- **Off-screen latch.** The latch's value `3` is ported too: `PondSession::line_frame_retail` projects the spawn point through the venue camera on each line frame, latches outside `-0x20..0x161`, and on an in-water frame breaks the line in place of the packet. The latch is cleared only by the cast lock (`0x801CFBEC`), so a latch raised in flight breaks the line on landing. Only a host that projects through the venue's own camera runs it (`fishing_venue::fishing_line_frame` with `venue_camera`); the minigames page's fitted framing calls `line_frame` and takes no off-screen breaks, and a point behind the port's eye latches nothing.
  On an ordinary cast the spawn point sits at the frame's centre column (`x` `157..160` over a full cast and fight on the play page), so the latch is set only when a fish turns the camera far to one side. Pinned by `fishing_line_frame::a_spawn_point_driven_off_screen_breaks_the_line` and `a_latch_raised_in_flight_breaks_the_line_on_landing`.
- **State `0x2d`** has no writer on the disc. The driver's state word `0x801D926C` is referenced only from the fishing overlay, and every one of its stores resolves: literal `0`, `1`, `0xA`, `0x14`, `0x19`, `0x1E`, `0x20`, `0x28`, `0x32`, `0x64`, `0x66`, `0x78..0x7A`, `0x96`, `0xC8`, and `state + 1` in cases `0xA`, `0xB`, `0xC`, `0x14`, `0x21`, `0x22`. None yields `0x2D`. Its timer `0x801D9268` is stored only inside case `0x2D` itself (the advance at `0x801CFF70` and the zero at `0x801CFF78`), so the miss / retry banner `FUN_801d6f10` is unreachable in retail. The same is true in the port: nothing starts `FishingBanners::miss`.
- **Mode states `0`, `0xb`, `200`.** These are not values of `PondPhase`. State `0`'s tackle grant is not ported, because no entry from the field reaches it ([above](#the-tackle-select-is-a-debug-path)). The two fades are counters on the session (`PondSession::shore_fade_level` and `exit_fade_level`). State `0xb`'s lure gate runs on the frame the session returns to the shore ([The no-lure screen](#the-no-lure-screen)), and state `200`'s runs on every frame of the exit fade.

## Case notes

### Return of the venue music

A capture across five catches (the catch film's pad from `minigame_fishing_retail_lure_cast`, the latch, the driver state and the battle source logged every vsync) clears the latch `272..290` vsyncs after the catch state `0x1E` starts, always three vsyncs (one frame) after the driver steps to `0x20`. The music therefore returns only after the close-up's lift and the rod's recover swing. The source's word `+0x04` is zero for that frame, because the source is stopped and restarted. On the later arrivals at the shore in that film the latch is already clear and nothing is restarted.

### Frame cost by state

The frame runner agrees for the states it can run: `minigame_fishing_retail_shore` gives `581..584`, `..._lure_cast` `544` falling to `487` as its splash ends, `..._catch_plate` `502..506` (step `2` once the ring has been refilled), and `..._catch_lift` `1241..1319` hblanks for the close-up's driver.

### Replay of a recorded catch

When the harness gives it retail's own steps and pad words frame by frame, and copies the `rand()` stream and the pad pump's auto-repeat clock `_DAT_8007B940` from the capture, the port's pond agrees with retail on every game frame of the cast, the wait, the strike, the fight and the landing: power, line record, lure accumulators, reel pull, rod sway, the band and strike rolls, the species, the fight strength, the tension and the award, and on through the close-up and the plate: the `rand()` word and the point total.

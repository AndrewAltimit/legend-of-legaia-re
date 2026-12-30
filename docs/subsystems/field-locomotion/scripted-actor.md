# Field locomotion: placement opcodes and the scripted-scene actor

Part of [field locomotion](../field-locomotion.md): the field-VM placement and motion ops, `FUN_801d4a60`'s programs and the travel arts.

## Field-VM actor-placement + motion opcodes

The field / event VM (`FUN_801DE840`, [`script-vm.md`](../script-vm.md)) reaches a family of small field-overlay handlers that write the actor motion state the locomotion paths read. Each is a leaf of the VM dispatch: it consumes inline operand bytes off the script cursor (`s6`) against the current actor (`s5`) and exits through the VM return idiom `j 0x801e3624` / `0x801e3628` (advancing `s8`). Dumps: `ghidra/scripts/funcs/overlay_0897[_xxx_dat]_<addr>.txt`.

| Handler | Role |
|---|---|
| `FUN_801d03a4` | Place actor at operand tile: `+0x14` / `+0x18` from the two 7-bit tile bytes (`bit 0x80` = half-tile `+0x40`), height `+0x16` from the floor sample `func_0x80019278`. For the player (`_DAT_8007c364`) it re-centres the follow camera (`func_0x80017ec8`); otherwise it stores the tile into `+0x8c` / `+0x8d`. |
| `FUN_801d3f24` | Spawn / init actor at tile: Z from the operand, motion-script cursor `+0x9e`, speed `+0x72 = 0x1000`, walk counter `+0x5c`, clip control `+0x62 = 0x15`, residual motion fields cleared, anchor tile `+0x8c` / `+0x8d` derived from the world position. |
| `FUN_801d30b8` (interior label `801d3170`) | Step actor along a facing: nudges Z `+0x40`, sets heading `+0x26` from the 8-direction LUT at SCUS `0x80073F04` (index `(op[3] & 0xf) * 2`), sets the height `+0x16` from the floor. |
| `FUN_801d2968` | Set the per-actor speed multiplier `+0x72` from the operand (single store). |
| `FUN_801d2774` | Set the clip control word `+0x62` (clears `bit 0x80`, ORs `0x20a`). |
| `FUN_801d207c` | Set clip control `+0x62` (mask `0xd3ff`, OR `0x1000`) and the direction byte `+0x6c`; clears `+0x7c`; VM advance `+3`. |
| `FUN_801d4908` | Copy transform (`+0x14` / `+0x16` / `+0x18` / `+0x26`) from another actor and mirror facing into `+0x8e`; the player case re-centres the follow camera. |
| `FUN_801d1314` | Actor-in-tile-rectangle test: compares the actor's tile pair against the operand rect (`op[0..3]`); inside advances the script `+7`, outside arms actor action `0x2c` (state `+0x54 = 0`). |
| `FUN_801d701c` | Spawn a positioned sub-actor (template `0x801f2978`): inits `+0x54 = 0`, `+0x50`, `+0x14`, `+0x16`, `+0x9c` from operands. |
| `FUN_801d567c` | Advance a per-actor motion keyframe: when the frame timer expires it reads the next motion bytes from `actor[+0x94] + actor[+0x9e]` through `func_0x8003ce9c`; otherwise, when `+0x9c == 0`, it latches the current transform (`+0x3c` -> `+0x40`, `+0x16` -> `+0x6a`, packing `+0x74` / `+0x88` into `+0x80..+0x85`) and runs `FUN_801e4404`. |

Addresses in this neighbourhood that are **not** handlers:

- **`0x801CFF3C`** is interior to `FUN_801cfe4c` (`0x801CFE4C..0x801D01AC`). A dump that printed file offsets as VAs gave `FUN_801DE754` - the `43 0C` shutter-blackout spawner from template `0x801f2858` ([`script-vm/opcodes-actor-ctrl.md`](../script-vm/opcodes-actor-ctrl.md#0x43-sub-23-6789cdef---actor--sound--face--position-cluster)), at file offset `0xFF3C` - that heading.
- **`0x801dfb10`** and **`0x801E8B10`** are phantom prints of `FUN_801EE328` (the `+0xE818` re-key; file offset `+0x1FB10`). See [`phantom-print-index.md`](../../tooling/phantom-print-index.md).
- **`FUN_801d0094`** (jump table `0x801CECC0` indexed by `op - 0x21`) is the field-VM opcode dispatcher, on [`script-vm.md`](../script-vm.md). The `DAT_801f35xx` number-display / wager handlers that share the overlay are a betting-minigame subsystem, not the [tile board](../tile-board.md).

Read any of them with `scripts/ghidra-analysis/disasm-overlay-fn.py --base 0x801CE818`.

**`FUN_801EE328`, the Rula travel-art handler,** is the actor that locks player input and scrolls the player's `+0x16` (also the dev-menu "ON RULA," MAP CHANGE warp applier; [`world-map.md`](../world-map/panel-subpanels.md#field-overlay-actor-state-machines-sparkle--travel-magic--dev), [`functions/world-map.md`](../../reference/functions/world-map.md)). A 5-state actor SM on `+0x54`, 171 instructions:

| `+0x54` | What it does |
|---|---|
| `0` | Sets story flag `0xB` (`func_0x8003ce08`), calls `FUN_801d5a24(0)`, clears `+0x9E`. |
| `1` | Waits while flag `0xB` still tests set; then accumulates `+0x9E += *(u8*)0x1F800393` per frame until `(i16)+0x9E >= 0x28`, then clears `+0x9E`. |
| `2` | Locks the player (`player[+0x10] \|= 1`, `*(0x1F800394) \|= 0x1000000`), accumulates `+0x9E` the same way and **subtracts** it from `player[+0x16]` each frame (`0x801EE400..0x801EE4C4`); once `(i16)player[+0x16] < -0x618` it spawns a fade (`FUN_80024E80`) and clears `_DAT_8007B6B4`. |
| `3` | Walks the map table from `func_0x80019788()` (stride `0x10`) for map number `_DAT_80084628`; on a hit loads it via `func_0x8001fd44` and seats the player (`_DAT_80073EF4` / `EF8` = `_DAT_80084624` / `_DAT_8008462C * 0x80 + 0x40`); on a miss jumps to state `0x63`. |
| `4` / `0x63` | Done / print the `"UNFIND MAP NUMBER %d"` report. |

## The scripted-scene actor - `FUN_801d4a60`

A 38-state jump-table dispatcher on the actor's `+0x54`: bound `sltiu v1,0x26`, table at `0x801CE960` (`0x801D0000 - 0x16A0`), one word per state, `jr v0`, out-of-range falls to the epilogue. It is not a locomotion handler: it is **four voice-over cutscene programs** that play the two world-map travel arts. Port: [`field_actor_program` in `engine-field`](../../../crates/engine-field/src/field_actor_program.rs).

<a id="0x50-is-a-program-selector"></a>

### Program selector `+0x50`

The entry state computes its own successor (`sll v1,a0,2; addu v1,v1,a0; sll v1,v1,1`):

```text
actor[+0x54] = (actor[+0x54] + 1) + actor[+0x50] * 10
```

So the state space is **four programs on a stride of ten**, entered at `1` / `11` / `21` / `31`. The fifteen table slots that point at the epilogue (`6..=10`, `16..=20`, `27..=30`) are the unused tails of each ten-wide block. The spawner is **`FUN_801D5A24(program)`** (17 instructions): allocate from spawn descriptor `0x801F26D8`, whose `+8` handler word is `FUN_801D4A60` itself, then `+0x54 = 0`, `+0x50 = program`.

### Openers and closers

Programs 0 and 1 are **openers**, 2 and 3 their **closers**, and a flag in the shared bank `DAT_80085758` is the handshake that survives the scene boundary between them.

The openers belong to the two travel arts: the only `jal 0x801D5A24` sites on the disc besides the loader are phase 0 of the Riremito handler `FUN_801EE094` (`0x801EE110`, program 1) and of the Rula handler `FUN_801EE328` (`0x801EE3A4`, program 0) - see [`travel_art_actor`](../../../crates/engine-field/src/travel_art_actor.rs). The opener plays in the scene being left. The closer is spawned by the scene MAN loader `FUN_8003AEB0` in the scene arrived at, gated on the flag the opener set (bits are MSB-first, so `0x8008575A & 0x01` is flag `0x17` and `0x80085759 & 0x08` is flag `0x0C`):

| loader site | gate | spawns |
|---|---|---|
| `0x8003BB10` | flag `0x17` set | program `2` |
| `0x8003BB38` | flag `0x0C` set | program `3` |

| program | states | what it does |
|---|---|---|
| 0 (Rula opener) | `1..=5` | Set flag `0x17`, clear `0x18`; request side-band sound bank `0x7F3` and wait for the acknowledge; SFX `0x200`; stage the `0x801F2658` ambient record until `+0x9E >= 0x28`, then the `0x801F2498` / `0x801F250C` pair and clear flag `0x0B`; then idle, staging the ambient record forever. |
| 1 (Riremito opener) | `11..=15` | Set flag `0x0C`, clear `0x18`, SFX `0x1B`; two staged part-pair beats at `0x14` and `0x32`; a third at `0x14` that clears flag `0x0B`, zeroes the player's `+0x72` and raises `player[+0x10] \|= 0x200000`; retire at `0x64`. |
| 2 (Rula closer) | `21..=26` | Engage the player, park its speed on the actor's `+0x72`; wait for the bank acknowledge then seek **XA17** (`FUN_80019794(0x10)`); at `0x28` set scratchpad story bit `0x01000000`, seed the lift, stage the `0x801F2580` / `0x801F25EC` pair and fire the voice cue `FUN_8003D53C(0x10, 7, 0x135)`; wind the lift down; wait out the clip; clear flag `0x17` and the story bit, release, retire. |
| 3 (Riremito closer) | `31..=37` | Engage as program 2 does; SFX `0x1B` at `0x28`; the same two part-pair beats as program 1; restore the parked speed and drop `0x200000`; a `0x40` beat; clear flag `0x0C`, release, retire. |

<a id="three-shapes-that-make-the-23-live-arms-short"></a>

### Common shapes of the 23 live arms

- **snapshot** (prologue, and again inside state `0x18`): copy the player's `+0x14..+0x1B` and `+0x24..+0x2B` into two stack vectors through unaligned `lwl` / `lwr` pairs, then bias the position's Y by `-0x40`. Those are the `(pos, rot)` arguments of every `FUN_80021B04(pos, rot, record, 0x1000)` part stage.
- **stage-per-vsync**: `for _ in 0..DAT_1F800393 { stage }`, so the emission rate is cadence-invariant.
- **accumulate**: `+0x9E += DAT_1F800393`, compare `(i16)+0x9E` against a per-state threshold; at or above it the arm does its one-shot work and advances through the shared tail `0x801D5594` (`+0x9E = 0`, `+0x54 += 1`).

Several arms **fall through** into the next state inside the same call - `1->2->3->4`, `11->12`, `21->22`, `23->24`, `31->32->33` - because they bump `+0x54` without a jump and the arms are laid out in state order. A one-arm-per-frame reading delays each program's first part stage by three frames and its voice cue by two.

The lift leg (state `0x18`) winds `player[+0x8E]` down by `((lift + actor[+0x16] + 0x1F) >> 5)` per vsync, clamped at `0x10` (`slti v0,v1,0x11`), mirrors `-lift` into `player[+0x16]`, and ends when that footing returns to the value latched at `+0x16`. It is the same `+0x8E` / `+0x16` idiom as `FUN_801EE328`'s rise-up arm.

Both closers end at `0x801D55E0`: test flag `0x18` (`func_0x8003ce64`), clear `player[+0x10] & 0x80000` only if the flag is **clear**, then set the actor's own retire bit `+0x10 |= 8`. The guard gates the release, not the retire.

<a id="provenance-and-why-the-old-reading-was-wrong"></a>

### Provenance and the audio pair

The routine is **756** instructions: five live-RAM field captures agree, and so does capstone over `extracted/overlays/overlay_field_0897.bin` at base `0x801CE818` (file `0x006248`), ending on the `jr ra` at `0x801D5628`. The static `overlay_0897_801d4a60.txt` dump stops at 690, dropping states `0x22..0x25` and the shared tail (most of program 3); do not read the function from it.

The request word is `_DAT_8007BABC` against the acknowledge `_DAT_8007BAA0` - the **side-band sound-bank** pair `FUN_800243F0` settles into VAB slot 3, the same pair field-VM op `0x36` subs `1` / `2` drive, not a BGM track. State `0x02`'s guard is inlined at `0x801D4B58..0x801D4B90` ([`audio/loading.md`](../audio/loading.md#vab-slots---one-installer-twelve-records) slot `3`). The XA call at `0x801D4FCC` (program 2's state `0x16`, listed in [`audio/voice-clips.md`](../audio/voice-clips.md#streamed-cue-census-fun_8003eae4--fun_80019794) as clip `0x10`) is a seek-ahead (`CdlSeekL`, no read); the voice itself is state `0x17`'s `FUN_8003D53C(0x10, 7, 0x135)` one-shot.

### The travel arts in the engine

`World::tick_scene_programs` steps every live program once per actor tick, feeding the bank pair from `World::audio.sound_stream` and applying the flag, SFX, request and player effects. The voice one-shot lands on the field XA queue both hosts drain (`World::push_field_xa_cue`), and the drive stays busy for its span, which the voice state's wait reads; the seek-ahead has nothing to do in an engine with no drive.
The part stages are seated: their move-VM records live in the field overlay's data segment (`0x801F22F8..0x801F26D8`), which the scene host reads once off the disc's PROT 0897 image (`World::install_program_part_window`), and each stage seats its record in the ambient pool where the scene's own parts tick and draw (`World::stage_program_part`, `WorldToggles::program_parts`, on; `LEGAIA_PROGRAM_PARTS=0` counts them and drops them).
They are the sparkles and rings that gather round the party on a travel art: the per-vsync record `0x801F2658` builds a four-packet shape-`2` fan (`+0x9E = 0x10`) on a camera-relative node, the pairs `24`-column rings, all under the pool guard `2F 37 0078` ([the part pool](../field-ambient-fx.md#the-part-pool-and-the-halted-part-free)).

**Where the program stands on list `0`.** `FUN_801D5A24` links a program at the list's tail, so what matters is when it is called. An opener is queued during play and runs behind the ambient emitter `FUN_801D6058`. A closer is resumed by the MAN loader (`0x8003BB10`, `0x8003BB38`), which the field init calls at `0x801D6DA8` before it links the emitter, so it runs ahead of it. The order decides which `rand()` words the sparkles get: on the `map03` arrival of a Door of Light the first nine draws of a pass place its three sparkles, and the emitter's `116` follow. Grade: disassembly, and capture (the list and the positions in states of the `door_light` film). The port keeps both orders (`CutsceneState::program_ahead_of_emitter`).

#### What the Door of Wind's lift draws

A Door of Wind on `map03` draws no primitive beyond the sparkles and the two rings. The ordering tables of the film's states at vsyncs `150`, `300` and `350` (`retail-exec ot-dump`, `captures/film-retail/_w84-s2c/menu_doorwind`) hold the tower's opaque polygons, the fog pool's additive half-sheets and, during the art, the parts' additive `GT4`s, and nothing else semi-transparent.

- **The pale tower.** The fog's half-sheets link in buckets `256..338` and the tower's polygons in `318..525`, so the sheets that cross the tower draw over it, before the art and during it. The tower reads washed whenever the pool has sheets in front of it. Seated on those states, the engine's frame draws the same wash (`.998` at vsync `350`), so the wash belongs to the fog pool's placement, not to the art.
- **The filled ring.** The inner ring runs from black at radius `32` to `0xA0F0CC` at `80`, texel index `2` of the fixed patch (`14` of `31`) through CLUT `0x7F84`. Added over the fog-lit tower, its inner half saturates to white, and over a dark tower it reads as a hollow ring.
- **The sparkles.** They stand at about `17..19` (the film's states read `17`, `19` and `16` live, with `9..12` halted ones still holding slots), because the guard counts the whole pool, about `120` live while the art runs. The record spreads them `-160 + rand() % 320` in X and `-96 + rand() % 192` in Y and Z, which the engine reproduces.

Grade `capture` for the tables and the counts, `disassembly` for the record.

The openers are seated by the travel arts. Phase 0 of each handler raises flag `0x0B` and calls `FUN_801D5A24(n)`; the world applies that (`World::apply_travel_art_frame`, through `World::spawn_scene_program`), and the phase-1 dwell waits on flag `0x0B`, which the opener clears in its state 4 (program 0) or its third beat (program 1). The world applies Rula's phase-2 writes to the player actor. Riremito clears the same pad hold at its own fade spawn (`0x801EE168`), and its resolve restores the render scale its opener zeroed (`+0x72 = 0x1000`) and drops `+0x10 & 0x200000` (`0x801EE268..0x801EE294`).

The "flash" both arts spawn is one stack template handed to `FUN_80024E80(template, 1)`: kind `2`, a `0x20`-frame ramp from black to white, hold `-1` - under the kind-`2` `B - F` blend, a fade to black that holds until the destination loads. The warp seats the player at the stored tile with arrival facing `0` (`*0x80073EFC = 0`) and then runs the MAN loader's resume (`World::man_load_resume_programs`); the engine's warp stays on the loaded map, so that stands in for the scene load `FUN_8001FD44` stages.

<a id="how-a-door-item-reaches-them"></a>

#### Door items

Both arts are what the **Door of Light** (`0x88`) and **Door of Wind** (`0x89`) items run:

1. The menu button in the pad controller (`0x801D0250..0x801D0328`, SFX `0x20`) spawns the op-`0x49` subsystem actor `FUN_801F159C`, which dispatches by `jalr` on `table[+0x50]` at `0x801F1634` over the handler-id table at `0x801F33B4`. `FUN_801F1278` stores the default handler id `7` at `0x801F140C`.
2. Handler `7` (`FUN_801F1F4C`) moves on to id `0x30`, the pause-menu session `FUN_801ED308` - unless a debug build holds the packed pad's `0x100` bit with no op-`0x49` park.
3. The menu overlay's item use consumes `0x88` and returns exit code `4` (`FUN_80042310(0x88, 1)` at `0x801D8B24`, store `0x801D8B6C`), or consumes `0x89`, stages the destination from the quick-travel records `0x80073A98` into `0x80084624..0x8008462C` and returns `5` (`0x801D8CD0`, `0x801D8D3C`). The menu's close adds `3` (`0x801DC9E0`).
4. `FUN_801ED308`'s case 4 stores `code - 1` as its next state, and states `6` / `7` (`0x801ED530` / `0x801ED554`) store handler id `0x29` (Riremito, table slot `0x801F3458`) / `0x2B` (Rula, `0x801F3460`). No word on the disc points at either slot; the ids are reached by value.

**The resolve's scan table is the resident CDNAME define table**, not a record of visited maps: `FUN_80019788` returns `0x80088758`, the count is the halfword at `0x8007B806`, and each `0x10`-byte record is a scene name followed at `+0xC` by its `#define` number, read as an `s16` by `FUN_8003CE9C` (a retail `retock` RAM image holds 125 records: `init_data` = 0, `gameover_dat` = 1, `town01` = 3). The scan turns the raw TOC index at `0x80084628` into a scene name, and `FUN_8001FD44` copies it into the scene-name buffer `0x80084548`.

#### Port

Both play hosts run the chain through the world tick. A host that closes its pause menu on a Door use stages the destination (`World::menu.pending_warp` / `pending_escape`); `World::drain_staged_menu_warp` hands it to the session (`World::begin_pause_session_exit`); `World::tick_pause_session` runs `FUN_801ED308`'s ramp-down (`fade_flash_tick`) to its phase-6 or phase-7 arm, installs the art that arm's handler id names (`TravelArt::for_handler_id`), runs it, spawns its fade, and on the resolve frame issues the scene transition the scene host drains.

The handler-`7` hop is `legaia_engine_field::field_state_pick::state_pick` behind `World::field_menu_button_state`; `World::field_menu_open_allowed` opens only when it picks `0x30` (the debug word is the overworld controller's `debug_enabled`). Two differences: the menu itself is the hosts' `MenuRuntime`, so the session starts at its park phase, not phase 0; and a destination that does not resolve drops the use before the art is installed, where retail would run the art and park in `UNFIND MAP NUMBER` with the opener still holding the player. The world-map debug sub-list's hand-off still installs Riremito on the overworld panel host.

<a id="a-door-use-captured"></a>

### Capture of a Door item

`scripts/pcsx-redux/autorun_door_item_use.lua` pokes a Door into the bag, walks the pause menu and logs, per field tick, the subsystem actor's handler id `+0x50`, phase `+0x54` and dwell `+0x9E` at the dispatcher's `jalr` (`0x801F1634`), with `_DAT_8007B43C`, `_DAT_8007B440` and every `FUN_80024E80` fade spawn. A Door of Light in cave01 (`cave01_attached_light`, frame step 2), from the first field tick after the menu overlay swaps out:

| Ticks | Handler | Phase | What |
|---|---|---|---|
| 1 | `0x30` | 2 -> 4 | the counter the close left (`4 + 3`) is past the park; level `0xF2` |
| 12 | `0x30` | 4 | level `222 .. 2`, `-10` per frame step |
| 1 | `0x30` | 4 -> 6 | level `0`, counter cleared |
| 1 | `0x30` -> `0x29` | 6 -> 0 | Riremito installed |
| 1 | `0x29` | 0 -> 1 | opener effect queued |
| 47 | `0x29` | 1 | gated on the effect (`FUN_8003CE64(0x0B)`) |
| 40 | `0x29` | 1 -> 2 | dwell to `0x50`; fade spawn (kind 2, `0x20` frames, hold `-1`), dwell zeroed |
| 20 | `0x29` | 2 -> 3 | dwell to `0x28`, **not** zeroed (`0x801EE1D4` only bumps the phase) |
| 1 | `0x29` | 3 -> 4 | `FUN_8001FD44(record, 0x55)`; seat `0x80073EF4` / `F8` |

The scene load (game mode `2`) follows 36 ticks later. A Door of Wind on map03 (`karisto_sol_pre_encounter`, frame step 3) runs the same session with the counter at `5 + 3`, phase 7 and handler `0x2B`; Rula's phase 1 waits on its own opener and dwells to `0x28`, phase 2 lifts, and the fade spawns on the lift's exit ([against the settle](#the-lift-fights-the-settle)). The session's park phase reads 2: phase 2's saturating path (counter already `>= 6`) jumps into phase 3's body, so the two seeds are indistinguishable after one tick.

<a id="the-lift-fights-the-settle"></a>

#### Lift and height controller

The player's own tick leads the frame, and its [settle](settle-hop.md#fun_801d1ba0---settle-then-trigger) glides `+0x16` back toward the ground by `12` a vsync before Rula subtracts its velocity. Until the velocity passes that glide the player is back on the ground every pass and hangs only the velocity above it. A film of a Door of Wind on `map03` (`menu_door_wind_map03_retail`) reads `-51, -54, -58, ..., -87` over the first eleven passes off a ground of `-48`, and `136` vsyncs to the fade.

The port's overworld walk snaps to its footing and has no settle, so the art settles the height itself there (`World::overworld_lift_footing`), with the load pauses kept; with them skipped the player rises at once and the art is about half a second shorter. In the film the port's lift then stands on retail's height pass for pass until retail's first step-`4` frame.

What carries retail's lift frames past the `0x2D0` rung is the art's own effect. A retail state at vsync `300` (`retail-exec frame-cost` on `captures/film-retail/_w84-s2c/menu_doorwind`) spends `159` hblanks in the actor render pass against `80` before the art: about `23` sparkles at `7340` cycles each and two rings at `19673`, which the port draws and prices once it seats the opener's part stages ([above](#the-travel-arts-in-the-engine)) through PROT 0901's leaf bank ([a kingdom overworld's frame](../engine/frame-cost-terms.md#a-kingdom-overworlds-frame)).
The player stays engaged from the pause press to the warp (`+0x10 = 0x090A0880` on every state of the film), so the party HUD's rearm arm (`0x801D0DC0`) holds its readout down for the whole art; the port's menu close dropped the bit, and the readout came up six frames into the art and cost `17` hblanks a frame that retail never spends (`BootSession::close_field_menu` keeps it on a staged warp or escape, on both hosts).
Between `200` and `362` the port's frames step `4` on `12` of retail's `16`, and the warp lands about `5` vsyncs ahead of retail's (`362`); priced without the art's parts every frame stood at `3` and the load started `9` early.
The load that follows waits for the battle pre-stage: the departure's streaming actor holds while one of its reads is in flight. Closing the menu restarts the pre-stage loader from its first file (`FUN_80024190` state `10` stores `DAT_8007B648 = 0` at `0x800243D0`, grade: disassembly), so what is on the drive at the warp depends only on the time since the close. On the Door of Light out of `kor` it is the third member's head (grade: capture). The port restarts it in `BootSession::close_field_menu`. In the `door_light` film no pass runs for `288` vsyncs on both sides, and in `door_wind` for `287` on retail and `290` on the port.

<a id="the-door-of-lights-destination-is-not-where-the-party-last-stood-on-the-world-map"></a>

#### Destination of the Door of Light

The resolve reads `0x80084628` / `24` / `2C`, and in cave01 those hold `0x55 @ (37, 109)` - what cave01's long-layout region record stored (`region[+9..+0xB]`, [`script-vm.md`](../script-vm.md)) - although the party entered the cave from `(37, 110)`. The menu's installer refreshes that record before the menu opens: `FUN_801F1278` presets the player's `+0x8E` / `+0x8F` to `0xFF` and calls `FUN_801D9E1C(player, 0)` at `0x801F12F8`. The seat lands at `(37 << 7) + 0x40, (109 << 7) + 0x40` on map01.

The engine follows both: `World::drain_staged_menu_warp` refreshes the region setup, reads the target off `RegionBattleSetup::world_map_return`, and falls back to the world-map panel host's last map only when no region has stored a triple; `TravelArtActor::tick` keeps Riremito's dwell across the phase-2 exit. `tests/door_item_retail_timeline.rs` pins the session and Riremito shape tick for tick.

### The menu after a Door of Light arrival

The menu button does nothing for a while after a Door of Light lands on `map01`, and the cause is the arrival tile. `(37, 109)` is the cave mouth and carries a gate-1 walk-on trigger: the first field frame after the load spawns `map01` `P2[9]`. The record waits 40 frames, walks the player out of the cave, applies a camera, and parks on the player's clip-end flag for most of its run, reaching its closing `21` 294 vsyncs after the arrival.

For that whole span the per-actor script runner `FUN_80039B7C` holds the player's engaged bit. It raises the bit on every frame it steps an engaged context (`0x80039DB8..0x80039DD4`, counting the context into `_DAT_801C6EA4+0xA`) and clears it only when that count drains on a `0x21` yield (`0x80039EE8..0x80039F14`).

`FUN_801D1344` tests the bit before it calls the pad controller (`0x801D1694`), so `FUN_801D01B0` is not entered: no deny buzz, no accept. `scripts/pcsx-redux/autorun_door_menu_refusal.lua` reads zero controller entries on every press inside the span; the first press after it reaches the accept at `0x801D02E8` and the installer `FUN_801F1278`. The refusal lasts exactly as long as the record, wherever a spawned record parks mid-script.

**The four gates in front of the controller**, each silent (the controller is never entered):

| Gate | Site |
|---|---|
| engaged bit `player +0x10 & 0x80000` | `0x801D1694` |
| scratchpad system lock `_DAT_1F800394 & 0x400` | `0x801D16A8..0x801D16B8` |
| kind-0 warp timer `_DAT_8007B6B0 > 0` | `0x801D16C8..0x801D16E4` |
| post-warp pad hold `_DAT_8007B6B4 != 0` | same |

The **menu lock** `_DAT_1F800394 & 0x8000000` is the one refusal inside the accept (`0x801D02C0..0x801D02E4`): the press is taken and answered with the deny buzz `0x23` through `FUN_80035BD0`. `town0e` and `urudre1` raise it with `2E 1B`; `urudre1`, `edteien` and `edbalden` drop it with `2F 1B`. No shipped script issues `2E 0A`, so the system lock has no field-VM writer.

`World::field_menu_open_allowed` carries all of them and treats an active cutscene timeline as the engaged state; `World::field_menu_press_denied` is the buzz both hosts call on a refused press. It also refuses while the New Game opening chain plays (the engine seats each leg's entry record one tick after the leg's scene loads). Tests: `tests/door_arrival_menu_refusal_disc.rs` (the refusal, its release and its length on the real `map01` record), `tests/opening_chain_menu_refusal_disc.rs`.

<a id="where-the-294-vsyncs-go"></a>

<a id="where-the-294-vsyncs-go"></a>

#### Breakdown of the 294 vsyncs

The record parks three times:

| Park | Op | Length | Mechanism |
|---|---|---|---|
| Frame wait | `4A 28 00` | 40 vsyncs | `WaitFrames 40`. |
| Walk-out | `B7 F8 00 81` | 16 vsyncs | Op `0x37` against the player: the walk kernel `FUN_8003774C` translates it in place (arm `0x8003789C..0x800379F8`). |
| Clip end | `AD F8 08` | 240 vsyncs | The spin on the end latch of scene-bank clip 13, 120 frames at two vsyncs a frame. |

The walk-out's operand decodes as direction `b0 & 7 = 0` (`-Z` in the axis table at `0x80073F14`), divisor `4 << ((b0 >> 5 & 4) | (b1 >> 6)) = 16`, and a budget of `(b1 & 0x3F) * 16 = 16` speed units. The kernel spends `DAT_1F800393` units a game tick and moves `0x80 * spent / 16`, so the leg is one vsync per unit and one tile in all. The `A2 F8 01` before it only selects the locomotion walk clip (the party-bank bit is up, `B1 F8 18`).

The long wait is the gesture. `B2 F8 18` drops the party-bank bit, so `A2 F8 0D` binds scene-bank record 12 of map01's ANM bundle, a 120-frame clip; `AC F8 08` clears the end latch and `AD F8 08` spins until `FUN_800204F8` sets it. Record 12 carries no blend gate, so it steps the plain rate `8` - two vsyncs a clip frame (`actor_tick::clip_end_ticks`).

The three sum to 296 against the capture's 294 (the capture reads the span off the spawn write and the engaged-bit clear, and retail steps the record once per two-vsync game tick). The engine's timeline parks on the walk leg (`CutsceneTimeline::player_glide`) and on the latch spin while the poked clip's length runs (`player_clip_ticks`, from the per-record end-latch lengths `SceneHost::load_scene` stores in `FieldLocomotion::scene_clip_ticks`; see [`anm.md`](../../formats/anm.md#the-frame-blender-two-entries-one-gate)). A party-bank clip gets no timed latch - the locomotion loops latch every cycle - so a spin after one steps past.

<a id="retail-has-one-pad-rule-for-every-spawned-context"></a>

#### Pad lock for spawned contexts

A record `FUN_8003BDE0` spawns gets `+0x10 |= 0x100` and its script pointer (`0x8003C088..0x8003C0AC`), so the per-actor tick `FUN_8003BC08` steps it through `FUN_80039B7C` every frame (`jal` at `0x8003BD34`; the only other caller is the world-map entity SM at `0x801DA7BC`).

A concurrent helper record therefore refuses the pad - walking, the action button and the menu button - from its first slice to its closing `0x21`, exactly as a modal cutscene does; "modal" decides only the camera and the opening chain's beat sequencing. The engine's predicate is `World::script_context_engages_player` (the modal timeline or any live helper), which gates locomotion, the menu open and a prop touch. `korout`'s first-visit record (`P2[3]`, `C1 F8 04 90`: eight tiles along `+Z` over 256 vsyncs) is the helper case.

<a id="a-record-a-script-spawns-holds-the-player-from-its-spawn"></a>

#### Start of the pad lock

The runner adds one to the modal depth `*(_DAT_801C6EA4)+0xA` and to the context's own share `+0x2A` on every slice (`0x80039D98..0x80039DB4`), raises the player's `0x80000` (`0x80039DB8..0x80039DD4`), and on the context's closing `0x21` takes back its share and clears the bit only if the depth is then zero (`0x80039ECC..0x80039F14`). `FUN_8003BDE0` bumps the depth too and seeds the new context's share at `1` (`0x8003C080..0x8003C0CC`).

So when a running script spawns a record (op `0x44`) and ends in the same frame, the depth stays non-zero and the bit its slices raised stays up: the player passes straight from the spawner to the record, and a tile crossing in that frame is spent under the lock (`FUN_801D1EC4`, `0x801D214C`). A walk-on spawn from free roam has no slice behind it, so its record holds the player from its first slice as above.

`bylon`'s hall door back from West Voz is the case that shows it. `P0[31]` seats the player on `(23, 115)` (`A3 F8 17 73`), spawns `P2[6]` (`44 61`, Gala running ahead to the Mist) and ends; the seat tile carries a fallback kind-1 record for the same `P2[6]`. The engine marks an op-`0x44` helper as holding the player from its install (`CutsceneTimeline::held_from_install`); counted from its first slice instead, the door's last frame held nobody, the crossing spawned the record a second time and both copies ran. Disc-gated: `engine-scene-host/tests/bylon_hall_door_record_once_disc.rs`.

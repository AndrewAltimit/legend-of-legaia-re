# Field locomotion: per-frame flow

Part of [field locomotion](../field-locomotion.md): base-step selection, motion-derived animation, party members in story beats, the wall slide and the authored pad octant.

1. **Disabled gate.** If `player.flags & 0x80000` is set the function branches out (`0x801D01F0`: `lw v0,0x10(v0)` / `lui v1,0x8` / `and` / `bne 0x801D0334`). This is the first test, so it skips the movement legs **and** the pre-movement header: the action-button accept and the menu-open accept at `0x801D0250..0x801D02DC`. While the bit is up the pad opens no pause menu at all, not even the `0x23` deny buzz (that belongs to a different refusal, `_DAT_1F800394 & 0x8000000`).
   The bit is raised by a queued encounter (the roll's own store in `FUN_801D9E1C`; the intro overlay PROT 0979 then pages out the frame pump until the battle), a cutscene, or a live talk engagement. The engine's counterparts are `World::dialogue_owns_input`, an active cutscene timeline and `World::field_scripts_held_for_battle` (the engine raises no bit on an encounter roll, and battle entry releases the engaged bit of any prop run it drops); both hosts' menu-open paths consult them through `World::field_menu_open_allowed` ([the menu after a Door of Light arrival](scripted-actor.md#the-menu-after-a-door-of-light-arrival)).
2. **Action button.** An edge-pad action bit (`_DAT_8007b874 & 4`, gated by `DAT_8007b6a8`) plays the confirm SFX `func_0x80035b50(0x20)` and raises `player.flags |= 0x1000000`, short-circuiting movement that frame. The menu-open accept is the sibling arm: SFX `0x20` on accept, the deny buzz `0x23` when refused under `_DAT_1f800394 & 0x8000000`.
3. **Base step.** One of four values, chosen at `0x801D0334..0x801D03E0` - see [Base-step selection](#base-step-selection-walk--run).
4. **Direction.** `func_0x800467e8(&_DAT_8007b850)` rewrites the held pad in place into a *camera-relative* mask. `FUN_80046494(player)` (`jal` at `0x801D03EC`, result kept in `s0` at `0x801D0404`) reads that mask (`gp+0x538`) and returns the movement direction in bits `& 0xf000`, resolving diagonals (`0x9000 / 0xc000 / 0x3000 / 0x6000`) and [sliding along walls](#wall-slide-resolution-fun_80046494). The heading `+0x26` is set to one of eight angle constants from the held mask. The tile board uses the same bit convention because it calls the same remap.

   | mask bit (post-remap) | axis delta | collision `dir` code |
   |---|---|---|
   | `0x1000` | Z + | `2` |
   | `0x4000` | Z - | `0` |
   | `0x2000` | X + | `3` |
   | `0x8000` | X - | `1` |

5. **Speed.** `speed = ((base_step * player[+0x72]) >> 12) * DAT_1f800393`, with two modifiers:
   - **Terrain slow.** If the object-grid word of the player's tile (`+0x8000 + tile_z*0x100 + tile_x*2`) has `0x4000` set and the scene control byte `_DAT_801c6ea4[+0x61] == 1` (op `4C DF`, cleared by the scene reset), `speed >>= 1`. Port: `World::step_field_locomotion` over `locomotion.scene_ctrl_61`.
   - **Diagonal normalise.** With both axes in the resolved mask and the camera block's mode nibble (`0x8007B607 >> 4`) at `4`, `speed -= speed >> 2` (x0.75); under any other mode a diagonal walks at full speed on each axis. The follow camera publishes the byte to the walk (`CameraWorld::set_camera_mode_byte`); a run with no camera takes the mode-4 arm.
6. **Step loop.** The loop advances **2 units per iteration** until `speed` units are consumed. Each iteration tests the candidate axis with `FUN_801cfe4c` and commits only if clear (or the debug no-clip `_DAT_8007b98c` / `_DAT_8007b850 & 2` is on):

   ```text
   if (dir & 0x1000) and collide(player, scene, 2) == clear:  player.Z += 2;  dZ = +8
   else if (dir & 0x4000) and collide(player, scene, 0) == clear:  player.Z -= 2;  dZ = -8
   if (dir & 0x2000) and collide(player, scene, 3) == clear:  player.X += 2;  dX = +8
   else if (dir & 0x8000) and collide(player, scene, 1) == clear:  player.X -= 2;  dX = -8
   ```

   The last committed direction is stored at `_DAT_8007bde0` (X) / `_DAT_8007bde4` (Z) for the [settle](settle-hop.md#the-step-delta-globals), the transform commit and the camera follow. The step loop plays **no SFX** - walking and wall contact are silent; the controller's `0x20` / `0x23` cues belong to the header in step 2.
7. **Touch and interact.** Each sub-step also runs the [touch / interact dispatch](collision.md#touch-and-interact-dispatch), which posts a touched prop's event or, on a just-pressed interact button, probes for an actor ahead.

## Base-step selection (Walk / Run)

`$s4` holds the frame's base step across `0x801D0334..0x801D03E0`. Four values, tested in this order:

| base step | selected when | address |
|---|---|---|
| `5` | `_DAT_8007B6A8 != 0` - forced slow | `0x801D0354` |
| `0xc` | run (see the XOR below) | `0x801D03A0` |
| `0x18` | `_DAT_8007B98C != 0` **and** `_DAT_8007B868 != 0` **and** held pad `_DAT_8007B850 & 0x80` - a debug turbo | `0x801D03DC` |
| `8` | nothing above fired - plain walk | `0x801D0334` |

The forced-slow arm is exclusive of run: `0x801D0350` `j`s to `0x801D03A4`, past the run test. It lands before the turbo test (`0x801D03A8`), which is last and overwrites whatever arm chose.

<a id="forced-slow-is-the-overworlds-step"></a>

### Forced slow

`_DAT_8007B6A8` is the per-scene MAN flag `FUN_8003AEB0` copies from `MAN[1] & 1` - the byte the pause menu's save gate also reads - and it is set on exactly the three kingdom world maps. There the player always takes base step `5` and never runs.

With the `0xC00` speed multiplier each kingdom's entry script gives the player (`CC F8 40 00 0C 00 00`), that is `(5 * 0xC00) >> 12 = 3` units per vsync; the overworld runs at cadence `3`, and the 2-unit stepper rounds the `9` up to the `10` units per tile-step the state-poll captures record. The port, ticking per vsync, pays that `10` out over three ticks; see [`world-map.md`](../world-map/walking.md#overworld-walk-speed-and-clip).

<a id="run-is-an-exclusive-or-not-a-button"></a>

### Run selection

The inputs are the held run button (`_DAT_8007B850 &` the mask word `0x800846DC`) and the Field Move option word `0x800846CC` (= `0x80084140 + 0x58c`, the pause menu's Walk / Run row - see [`field-menu.md`](../field-menu.md#options-screen)). The paired branches encode XOR: from the button-held side (`bnez` at `0x801D0370` -> `0x801D0390`) a set option jumps *past* the `$s4 = 0xc` store, and from the button-clear side it falls *into* it. The option sets the default and the button inverts it: hold to run when Walk is selected, hold to **walk** when Run is.

The mask word is **`0x48` = Cross | R1**. It is the last of four button-mask words the new-game data init `FUN_80034A6C` seeds into the live game-state window at `0x80084140` (`0x80034A9C..0x80034AB8`):

| word | value | packed bits | seeded at | one read site |
|---|---|---|---|---|
| `+0x590` = `0x800846D0` | `0x44` | Cross \| L1 | `0x80034AA0` | the heading-directed field interact test `0x801D0818` |
| `+0x594` = `0x800846D4` | `0x21` | Circle \| L2 | `0x80034AA8` | menus test `0x590 \| 0x594` together - `0x801D8590` (menu overlay), `0x80032328` (SCUS) |
| `+0x598` = `0x800846D8` | `0x10` | Triangle | `0x80034AB0` | the controller's menu press test at `0x801D0250`, widened to `\| 0x100` (Select) on the fall-through; the port opens on Triangle or Start |
| `+0x59C` = `0x800846DC` | `0x48` | Cross \| R1 | `0x80034AB8` | the run test, `0x801D0364` |

The bit names are the packed pad layout `FUN_8001822C` builds (`0x40` Cross, `0x20` Circle, `0x10` Triangle, `0x08` R1, `0x04` L1, `0x01` L2 - see [`minigame-fishing.md`](../minigame-fishing.md)). The run word is ANDed against the *held* mask `_DAT_8007B850`; the other three against the *edge* mask `_DAT_8007B874`, which makes them press tests. The confirm / cancel reading of the first pair is an inference from those sites; the values and the wiring are disassembly.

<a id="the-run-button-is-not-configurable-in-retail"></a>

### Run button

`FUN_80034A6C` is the only writer of any of the four words in `SCUS_942.54` or in any of the 31 based overlay images, and none is an option row. The word sits inside the `0x1A18`-byte block a save is composed from ([`save-screen.md`](../save-screen.md)), so a load restores `0x48`.

A reference scan needs the base-plus-displacement walk to see it: `0x800846DC` is reached as `lui`+`addiu` to `0x80084140` then `lw v1,0x59c(a0)`, so neither the address nor its low half appears in any instruction and the five-form [address-reference scan](../../tooling/address-reference-scan.md) is blind to it. [`find-gp-relative-refs.py`](../../../scripts/ghidra-analysis/find-gp-relative-refs.py) finds the one writer and the one reader.

### Engine port

`World::field_base_step` (the selector) over `World::field_run_active` (the XOR), with the four base-step constants in `engine-core::world::config`. The option arrives as `World::locomotion.run_default` (hosts mirror `OptionsState::field_move`); the button as `World::locomotion.run_button_held`, latched inside `World::set_pad`. The latch mask `World::locomotion.run_button_mask` defaults to `FIELD_RUN_BUTTON_MASK_DEFAULT` = the retail pair (`FIELD_RUN_BUTTON_MASK_RETAIL`, `Cross | R1`) plus Square; Square is retail's debug-turbo bit `0x80`, kept as a convenience run key.

A host wanting the retail set exactly assigns `FIELD_RUN_BUTTON_MASK_RETAIL`; `the_default_run_button_is_the_retail_pair` in `engine-core`'s locomotion tests pins the default. `_DAT_8007B6A8` is `World::party.scene_save_allowed`; `World::locomotion.forced_slow` forces the slow arm for tests and debug drivers.

The turbo arm is `World::field_debug_turbo_held`, which reads the engine's mirror of each global: the debug-mode word `_DAT_8007B98C` is the overworld controller's `debug_enabled` (the same mirror the menu button's state pick reads; zero outside a kingdom map), the dev word `_DAT_8007B868` is `World::audio.dual_mode_gate`, and the pad bit is the packed held word. Retail boots `_DAT_8007B868` to zero and only ever clears it ([`world-map.md`](../world-map.md)), so the turbo is unreachable on a retail disc even with the debug-mode byte poked, and no shipped host sets both mirrors; `debug_turbo_moves_the_player_on_the_frame_tick` pins the arm when they are set.

Which key is "R1" is a host binding (`legaia-engine config set --binding W=R1`).

## Motion-derived locomotion animation

In the port, which clip plays is a function of whether an actor **moved**, not of what moved it. `World::detect_field_actor_motion` runs once per field tick, after every mover in the frame (cutscene timeline, channels, field VM, NPC motion legs, locomotion) and before the animation tick, diffing each tracked actor's position against last frame's into `World::locomotion.actor_moving`; the player's bit folds into `FieldPlayerAnim::moved_this_frame`.

The pad and nav-walk paths also raise that flag directly, because a wall-blocked pad step walks in place as retail does and a position diff cannot see it. An actor first appearing in the tracked set seeds the snapshot without reporting motion, and the snapshot clears on scene entry so a warp does not read as one enormous step.

A script walk of the player gets the motion-derived walk for a party-bank pick while `World::locomotion.script_walk` is set ([the script walk](clip-base-settle.md)); with it clear the player slides in the standing pose, as in retail. A scene-bank pick binds whoever moved the player, as retail's selector does.

<a id="the-npc-half-is-signal-only"></a>

### NPC animation

`actor_moving` carries a bit for every tracked placement slot, but no host reads the NPC bits: an NPC's clip changes only on an explicit `Animate` cue, so a script-walked NPC keeps the clip its script gave it. Retail does the same. The walk kernel `FUN_8003774C` stores nothing to the clip word `+0x5C`, and the scripted-motion VM `FUN_80038158` stores it only from its own operands or the placement's table row (`0x800383F4`, `0x80038424`, `0x800385C8`, `0x80038ACC`). There is no idle-to-walk pairing for NPCs to look up.

## Party members in story beats

Vahn, Noa and Gala appear in field events as MAN placements with a party model (`>= 0xF0`), and the bank rule applies to them as actors in their own right. The placement seater `FUN_8003A1E4` seats every partition-1 actor with the class bit `0x20000` and, for a party model, the party-bank bit `0x01000000` too (`sltiu v0,v0,0xf0` at `0x8003A2DC` selects `lui s3,0x100`, ORed into `+0x10` at `0x8003A3A4..0x8003A3B4`).

Story scripts bracket each gesture with the bit: `B2 <id> 18` drops it so `A2 <id> <clip>` binds scene-bundle record `clip - 1`, and `B1 <id> 18` raises it again for the walk and idle clips. Across the disc's scene MANs, party placements receive about 5,600 such bit writes against about 5,600 ExecMoves.

The port seeds both bits in `field_channels::spawn_channels`. `World::drain_field_anim_cues` picks each placement's bank from the channel's **live** bit (`World::npc_party_bank`); the spawn-model answer stands in only for a slot no channel carries.

A placement with a scene model binds any clip, and is not drawn while the clip's bone count differs from the model's object count ([`anm.md`](../../formats/anm.md#which-clip-an-npc-plays)). For a party model, whose object table is longer than its clips' ten bones, a re-target with another bone count than the first clip's is refused (`FieldNpcState::clip_bones`): both hosts cut that mesh to the first count, and a two-bone save-crystal record would pull a ten-bone hero apart. A placement that spawns clip-less and takes its first clip from a cue (`rikuroa`'s party Noa, `A2 10 18`) is cut when the clip binds: the native window at pose time, the play page by re-uploading the mesh when `play_npc_mesh_cut` moves.

Because a party placement carries the bit, the port does not infer "this is the player" from it. Retail's `0x23` and `4C 51` player arms compare the context **pointer** against `_DAT_8007C364` (`bne s5,v0` at `0x801E1954`); the port's test is `FieldHostImpl::ctx_is_player`. Disc-gated: `crates/engine-scene-host/tests/field_party_gesture_bank_disc.rs` spawns every story record that drops a party member's bit and asserts every party re-target is a ten-bone hero pose.

A talk is the case with no channel stepping: the inline dialogue runner steps a cross-context op on the talker's own context, and a talker that carries the bit (`31 18` in its prologue) reads as the player there. So a seat the talk aims at another actor (`A3 <id> x z`, `<id>` not `0xF8`) runs on a copy of the context without the bit and lands on the placement the id names, or on nobody. `vozz` P1[1] parks its two companion actors with `A3 06 7F 7F` / `A3 07 7F 7F` at the end of the talk that hands over item `0xAA`; taken on the player arm, those seats would put the player on the hide tile.

The talker's own seat (`23 x z`, no target byte) lands on the talker. The talk and the placement are one retail context, and a context that is not the player takes the `0x801DECAC` arm, which seats that actor; the runner writes the tile through to the talker's placement and channel. `cave01` `P1[2]` ends Terra's stage-`0x15C` hand-off with `23 47 43`, which stands her on `(71, 67)` - the spot her stage-`0x15D` entry branch (`+0x1521`) seats her on too.

<a id="wall-slide-resolution"></a>

## Wall-slide resolution (`FUN_80046494`)

The "direction decode" is a **wall-slide resolver**. When the held direction is blocked it probes along the wall and ORs in a *perpendicular* direction, so the player slides along the wall instead of sticking. The returned mask can name an axis the pad never asked for.

Two paths return the raw mask untouched: the remapped pad has bit `1` set (`mask & 2`, the no-clip bit), or the direction is one of the four pure diagonals. **Diagonals are never slide-resolved** - the per-axis step already resolves their two axes independently.

Otherwise it walks a 4-entry direction table at `DAT_800766BC` (8-byte stride: `u32 mask`, `s16 dx`, `s16 dy`; the four cardinals, each `(dx, dy)` = +-62 units along its travel axis). For each entry whose bit is held:

1. **Three-point block test.** The walkability probe `FUN_801D56C4` is called at the candidate point `(x+dx, z+dy)` three times: offset `+0x21` along the axis perpendicular to travel, `-0x21`, and dead centre. Results collect as bits `1` / `2` / `4`; non-zero means blocked. The `0x21` lateral offsets give the player a body width, so a corner clips before the centre does.
2. **Slide-direction search.** If blocked, it sweeps the signed seven-entry offset table at `DAT_800766EC`, probing sideways along the free axis (the `dx == 0` and `dy == 0` arms take the X and Z sweeps) and summing the offsets that come back walkable.
3. **Sign picks the slide.** A negative total ORs in `(&DAT_800766DC)[i*2]`, a positive total `(&DAT_800766DE)[i*2]`. A total of exactly zero adds nothing, so a symmetric dead end leaves the player stopped.

The original direction bit is ORed in regardless, and the resolved mask is cached to `gp+0x9c4`. Under the debug flag (`gp+0x3b8 & 1`) each stage prints (`HIT`, `chk %d`, `pad %x not %x`, `pl_angle %d`). Everything after the call reads the resolved mask (`s3 = s0 & 0xF000` at `0x801D04B4`): the clip base, the heading, the diagonal speed cut and the step loop. A player skidding along a wall turns into the skid and takes the diagonal's quarter off. The [retail kernel differential](../../tooling/retail-kernel-differential.md) holds it.

Provenance: `ghidra/scripts/funcs/80046494.txt`; the three tables are static `SCUS_942.54` data. Port: [`World::resolve_field_slide`](../../../crates/engine-core/src/world/field_movement/direction_probes.rs), a pure resolver over `World::field_tile_is_wall`, called from `World::step_field_locomotion` and fed to `World::advance_with_collision`. All hosts share that kernel. Free-angle movement resolves its vector through the same kernel ([movement compass and precise movement](engine-port.md#movement-compass-and-precise-movement)).

<a id="the-skid-measured-on-retail"></a>

<a id="the-skid-measured-on-retail"></a>

### Retail measurements of the slide

`scripts/pcsx-redux/autorun_w3b_field_slide.lua` taps the resolver's return landing `0x801D03F4` and records `(player +0x14, +0x18, remapped held mask, returned mask)` per call, driving the pad with `probe.pad_force`. On `s3_rimelm_freeroam` the resolver answers the held mask on 261 of 276 calls and widens it on 15 - all on one held-`LEFT` run down the town01 exterior wall, `0x8000` becoming `0xC000`, `(3248, 3520)` to `(3102, 3296)`.

Six of those rows plus two unwidened controls are the retail pin in `parity/tests/field_collision_discriminator.rs` (`wall_slide_matches_retail_resolver_rows`). The two wall-press rest positions pinned in the same file are slide-neutral (the resolver returns the held cardinal there), so the rests and the slide are pinned independently.

<a id="gp0x2d8-is-authored-not-computed"></a>

## The pad rotation index `gp+0x2D8`

The pad remap `func_0x800467e8` rotates the held direction by an eighth-turn index at `gp+0x2D8` over the 8-direction ring `DAT_800766fc`. That index is **not** derived from the camera anywhere in retail. Its writers disc-wide are two, and both are content:

| Writer | Form |
|---|---|
| Field VM op `0x4C` outer nibble `2`, arm `0x801E0EB8` in PROT 0897 | `gp+0x2D8 = sub_op & 7` (`andi a1,s3,7`; `sw a1,-0x4a10(v1)` at `0x801E0ED0`) |
| The tile-board walker (`0x801EF8B8` / `0x801EF8CC`, same image) | `(cell - 3) * 2` off the board cell's terrain type, in two bands - [tile-board.md](../tile-board.md#the-walkers-octant-store) |

Plus one clear at `0x801E5664`, the walker's delay-slot clear at `0x801EF8B0` (every walkable cell), and the walker's restore at `0x801EFE7C` (the second half of the save / restore pair opened at `0x801EF320`). The readers are the two `lw 0x2d8(gp)` in `func_0x800467e8` and two more in the same overlay. A scene author picks the octant to match the fixed camera the same script installs; a bare tile crossing never changes it.

The `0x4C 2x` arm turns the player with it. When `0x8007B6B0` reads `-1000` the arm also rewrites the facing by the delta it applied - `actor[+0x26] += (new - old) * 0x200` (`0x801E0EE4..0x801E0EFC`) - so the character keeps facing the same way on screen across a camera change.

### Port

`World::remap_pad_direction` is the faithful 45-degree ring; `World::decode_field_direction` builds retail's raw direction nibble from the held keys and rings it, and `4C 2x` stores the word (`FieldPartyInventoryHost::set_camera_octant`). `World::field_pad_ring_rotation` reads it under the retail follow view with nothing turning the camera (`FieldLocomotion::pad_octant_live`, raised by `frame_step::camera_before_world_tick`).

A camera the player or a host has turned has no authored index that fits it, so there the live azimuth rounds to the nearest of the eight steps. The two part wherever a follow camera sweeps past a step: `town01_field_card_boot` holds yaw `-260` on octant `0`, `kor3_field_route_walk` yaw `511` on octant `6`, and a [walk film](../../tooling/walk-film.md) of `kor3` shows retail turning `UP` to heading `1024`, as the port does. See [movement compass](engine-port.md#movement-compass-and-precise-movement).

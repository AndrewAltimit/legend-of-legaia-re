# Settled threads: Field - Movement, collision, doors and warps

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [field area's pages](../field.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page covers how the player walks and collides, animation clips and ledge hops, tiles that act
when stepped on, warps and doors, the way NPCs face, and when the pad is locked. A *placement* is
a character that the scene's MAN file puts on the map; a *placed object* is a door, chest or other
prop from the `.MAP` file. A *poke* is an op that writes a value into another actor. *Settle* is
the end of the player's tick, which chooses the animation clip. A record's *bind* names the actor
that it belongs to.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Interact presses and the object behind an NPC](#interact-presses-and-the-object-behind-an-npc)
- [Clip-end latch for cross-context clip pokes](#clip-end-latch-for-cross-context-clip-pokes)
- [Rim Elm's south gate](#rim-elms-south-gate)
- [Town/field free-movement locomotion](#townfield-free-movement-locomotion)
- [Field collision-map source](#field-collision-map-source)
- [Intra-town (house / interior) door mechanism](#intra-town-house--interior-door-mechanism)
- [Field/town environment-geometry placement](#fieldtown-environment-geometry-placement)
- [NPC facing](#npc-facing)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| At which point of a frame does retail start a scene load's disc read, and when does it check for the end? | resolved (at the same point, so the position in the frame does not matter) | `disassembly` + `capture` | The scene-change actor `FUN_80021934` starts the read in state 2 (`FUN_8001EEF0`) and checks it in state 3 (return at `0x80021A04`), both about a tenth of a vsync into their frame. From `opurud` to `map01` the read of `129` sectors takes `63.7` vsyncs and is finished before the check `64` after its start. PCSX-Redux delivers the first sector before its `12`-vsync wait and not after it ([case notes](../../../subsystems/cutscene/case-notes.md#departure-chunk-reads)). |
| Can the party get stuck in `korb3`'s maze of gates? | resolved (no) | `disassembly` + `capture` | The tiles close gates behind the party and turn the stones back, and a fight does not undo a stone: the code for a return from battle jumps past both loops that create actors (`0x8003B650` to `0x8003B9A8`), and `P1[0]` opens each gate whose flag is set. A search over the party's cell, nine stones and seven gates finds a way back and a way on from every state (`korb3_gate_maze_disc.rs`, [field](../../../subsystems/field-locomotion.md)). |
| If the player talks to someone who stands inside an object's contact box, does the object receive the press? | resolved (yes; the press goes to the last actor whose box is hit) | `disassembly` + `capture` | `FUN_801CF9F4` writes every actor whose box it hits into the player's `+0x98`, and its caller posts to that link (`0x801D085C..0x801D086C`). In a capture with only pad input from `retock_field_card_boot`, the player faces X- at `retock`'s shop counter at `(15086, 1708)`. The probe hits the shopkeeper `P1[26]` and then the counter, an object of the touch class later in the list. `FUN_801D5B5C` posts to the counter, whose record sets the shopkeeper's touch bit through op `0x31`, and he speaks ([the press](#the-press-and-the-object-behind-it)). |
| Does Mei's door close behind her in the Genesis Tree scene? | resolved (yes, depending on the door's animation) | `disassembly` | `P2[4]`'s `CC 01 A0 00 05 00` skips the `JmpRel` over the closing part while bit 0 of the door's `+0x10` is set. `CC 01 8C 18 00` closes the door only when its `+0x68`, the position in its clip (`FUN_800204F8`), is not zero. Page: [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#0x4c-nibble-a---skip-on-a-flag-bit). |
| Can the player use the pad in retail's ending scenes while their entry record runs? | resolved (no) | `capture` + `disassembly` | All 5 states from the end credits have the player's "engaged" bit (`+0x10 & 0x80000`) set, with a count of running scripts of 24 to 476. In the state taken between two scenes both are clear. `FUN_801D1344` skips movement while the bit is set (`0x801D1694..0x801D16A0`); `FUN_80039B7C` sets it on every slice and clears it when the count reaches zero. edlast's `P2[1]` then waits for Circle or Cross to be held at `+0x2608`, and the port waits there too ([`cutscene.md`](../../../subsystems/cutscene.md)). |
| Do all running script contexts lock the pad, or only the cutscene's main script? | resolved (every record that runs locks it) | `disassembly` | `FUN_8003BDE0` sets `+0x100` on a record it starts (`0x8003C088..0x8003C0AC`), and `FUN_8003BC08` steps such a record through `FUN_80039B7C` (`jal` at `0x8003BD34`; the only other caller is PROT 0897 `0x801DA7BC`). `FUN_80039B7C` sets the player's `0x80000` on every frame it runs (`0x80039DB8..0x80039DD4`) and clears it only when the count of running scripts reaches zero at a raw `0x21` (`0x80039EE8..0x80039F14`). `FUN_801D1344` skips the pad controller while it is set (`0x801D1694`). Whether a record is modal matters only for the camera. Engine: `World::script_context_engages_player`. |
| What sets the bit `+0x10 & 0x20000` that marks a field NPC as a moving actor? | resolved (the code that creates placements, and op `31 11`; nothing clears it) | `disassembly` + `capture` | `FUN_8003A1E4` sets `0x20000` in `+0x10` of every partition-1 placement (`0x8003A3A4..0x8003A3B4`; 52 of 52 with a write watch at `town01`'s entry). Op `0x31` operand `0x11` (`0x801DED9C..0x801DEDB0`, PROT 0897) sets it at 26 places in the opening ops of partition-0 records (`town01` `P0[8]` captured). The disc has no op `32 11`, and the capture saw no clear in 17161 writes ([motion-vm.md](../../../subsystems/motion-vm.md#the-motion-pause-kick)). |
| When does the system script's write of the base clip affect the player's animation? | resolved (on every tick on which the player's movement is not locked) | `capture` + `disassembly` | `FUN_801DA51C` runs the system script only while the player's `+0x10 & 0x80000` is clear or its own `+0x100` is set (`0x801DA78C..0x801DA7AC`), and `FUN_80039B7C`'s store at `0x80039D94` is in the code that starts an interaction. A talk that begins while the player runs keeps the base from its first tick (`2`), and a ledge hop sees no store ([field-locomotion.md](../../../subsystems/field-locomotion/clip-base-settle.md#when-the-system-channels-store-reaches-the-settle)). |
| What happens, tick by tick, when a Door of Light or Door of Wind is used? | resolved (the pause menu starts one of the two travel spells) | `capture` + `disassembly` | The menu's code `FUN_801ED308` goes from phase 2 to 4 (level `0xF2`), fades for twelve ticks, runs phase 6 / 7 and then starts `0x29` Riremito / `0x2B` Rula. Riremito waits 47 ticks for its effect, continues to `0x50`, starts the fade, continues to `0x28` and then travels. A Door of Light goes to the return point `0x80084624..2C`, which is updated when the menu button is pressed. Probe `autorun_door_item_use.lua`; engine test `door_item_retail_timeline` ([field-locomotion.md](../../../subsystems/field-locomotion/scripted-actor.md#a-door-use-captured)). |
| Which clip does the player show during a kind-0 warp? | resolved (idle) | `capture` + `disassembly` | The system script `0x8007E694` is ticked by `FUN_801DA51C` after the player. `FUN_80039B7C` runs it and stores base clip `2` (`sw v0,-0x4228(v1)` at `0x80039D94`) on every tick on which the player's movement is not locked. The end of the player's tick reads the base earlier (`0x801D1D8C`, `0x801D1E08`), so the store has no visible effect while the pad code runs. When the pad code is skipped, `2` is read: a write watch sees clip id `+0x5C` at `2` for the whole warp with Down held ([`field-locomotion/clip-base-settle.md`](../../../subsystems/field-locomotion/clip-base-settle.md#retail-capture-of-the-base-writers)). |
| How long does the warp timer keep the special value `-1000`? | resolved (until the end of the tick in which the player arrives) | `capture` + `disassembly` | `FUN_801D1EC4` sets `_DAT_8007B6B0` to `-1000` on arrival. In the same tick the end of `FUN_801DA51C` compares it with `-1000` and stores `0` (`0x801DA7D8`), so in a scene whose system script runs it, nothing reads the value in the next tick ([`field-locomotion/timed-warp.md`](../../../subsystems/field-locomotion/timed-warp.md#retail-capture-of-the-warp)). |
| What writes the base clip `_DAT_8007BDD8`, and which clip is running? | resolved (the pad code; the run is slot 2 of the clip bank) | `disassembly` | `FUN_801D01B0` stores it every frame (`0x801D0424..0x801D04A4`): idle `2`, walk `1`, any faster step `3`, and `99` while `_DAT_8007B6A8` is set. The ledge hop writes `6` / `7` / `1`, and `FUN_801D1EC4` writes `2` in one case. Cross or R1 makes the player run (mask `0x48`) ([`field-locomotion/clip-base-settle.md`](../../../subsystems/field-locomotion/clip-base-settle.md)). |
| What does a kind-0 tile do when the player steps on it? | resolved (it warps the player after a delay, not at once) | `disassembly` + `capture` | `FUN_801D1EC4` sets `_DAT_8007B6B0 = 0x26`, starts two fades and counts down. On the last frame it sets the pad lock `_DAT_8007B6B4 = 0x28`, rolls a used-up encounter counter again, places the player and runs the new tile's kind-1 record. `FUN_801D1344` skips the pad while either word is non-zero. In `s3_rimelm_freeroam` the player arrives `38` vsyncs after stepping on the tile and has the pad `40` later ([capture](../../../subsystems/field-locomotion/timed-warp.md#retail-capture-of-the-warp)). Addresses: start `0x801D2214`, countdown `0x801D1F2C..3C`, lock `0x801D1F4C..54`, roll `0x801D1F64..74`; tick `0x801D161C..30`, `0x801D16C8..E4`. |
| What does op `0x43` do if its target is already in the middle of a jump? | resolved (it waits and tries again) | `disassembly` | The op (`0x801DF384..0x801DF40C`) fails when halt bit `0x400` is set and the scene word `*(_DAT_801C6EA4) + 8` is zero. After a failure the PC stays on the op (`beqz` to `0x801DEE4C`, `move s8,s4`). The word is non-zero only while a record's opening ops run at scene entry (SCUS `0x8003B73C` / `0x8003B928`, `0x801E2820` / `0x801E2BBC`) ([`script-vm.md`](../../../subsystems/script-vm.md)). |
| In how many places is the encounter step counter rolled again? | resolved (five, all for the same word) | `disassembly` | `find-address-word-refs.py --prot` finds four `jal 0x801DDF48` and no other reference: SCUS `0x8003AC90` (`FUN_8003AB2C` adds half a roll while the counter is below 487), `0x801D1F6C` in `FUN_801D1EC4` (a full roll when the counter is `<= 0`), op `0x3E` at `0x801E076C` and `4C EC` at `0x801E34F8`. `FUN_801D9E1C` has its own copy (`0x801DA2D4..0x801DA35C`). All store `_DAT_8007B5FC`, one counter that continues through doors. `FUN_801DDF48` draws twice, `r1 % 487 - r2 % 487 + 0x3CE`. The port calls `region_encounter::encounter_counter_reroll` at all five (after a warp through `World::tick_field_warp`). |
| What is the second actor of an op-`0x43` jump, and what does op `0x34` sub-1 create? | resolved (an actor that waits for the landing; a picture attached to an actor) | `disassembly` | `FUN_801D25EC` creates the jump actor from template `0x801F227C` (`0x801D2634`) and a second one from `0x801F22AC` (`0x801D2760`). The second one's handler `FUN_801D5D60` clears halt bit `0x400` when the jump ends; it emits nothing. Op `0x34` sub-1 calls `FUN_801E5668` at `0x801DFFE0`, which creates an actor from template `0x801F28B8` (handler `FUN_801E4470`) and copies the parent link, the position and the rectangle. |
| Why did a walk-on tile never act when a test put the player on it while movement was locked? | resolved (stepping on a tile while locked uses the step up) | `disassembly` + `capture` | `FUN_801D1EC4` stores the new tile as the last tile (`0x8007BDC8` / `0x8007BDCC`) even when it does not act on it: when the cell test `cell & 0x600` at `0x801D2144` fails, and when the lock `+0x10 & 0x80000` is set (`0x801D214C..0x801D2158`). The tile therefore does not act later. The port's `dispatch_walk_on_trigger` also stores the tile and returns while a script holds the player. |
| Where is a field actor's heading stored? | resolved (in the **middle** of three rotation values at `+0x24`) | `disassembly` | `FUN_8001ADA4` passes the whole vector to the routine that sets the rotation (`addiu a0,s0,0x24` / `jal 0x80026988` at `0x8001AF04`, and again at `0x8001B2A4` / `0x8001B2C8` / `0x8001B320`). The actor thus has pitch at `+0x24`, yaw at `+0x26` and roll at `+0x28`. Code that reads only the yaw gets the heading and loses the tilt. |
| Is actor `+0x16` a heading, a facing or a height? | resolved (**Y** of the position) | `disassembly` | `(+0x14, +0x16, +0x18)` is the actor's position. No code treats `+0x16` as an angle: 0 of 77 accesses in overlay 0897 mask it like one, and the four masked accesses in SCUS are `actor[+0x96]`. The second part of `FUN_8003BC08` therefore **follows the ground**. It does nothing on `& 0x2`, and nothing when `& 0x20200` is clear and `_DAT_8007B6A8 == 0`. It uses the fixed `-actor[+0x8E]` on `& 0x20000000` and the sampled floor at once when `& 0x2000` is clear. Otherwise it moves by at most `+-6 * DAT_1F800393` per frame. See [`functions/game-modes.md`](../../functions/game-modes.md#8003bc08-ground-follow). Addresses: `0x8003BC44..BCF4`. |
| Why can a player who is placed on Rim Elm's south exit leave, while one who walks there cannot? | resolved | `disassembly` | The exit record has no condition, and the second row of trigger tiles is five bytes without effect. The wall is a row of collision cells that the gate object's own script writes. The op that opens it is nibble-7 sub 0 (`andi v0,v0,0xf` / `sb v0,0x4000(v1)` at `0x801E1CFC..0x801E1D00`). [details ↓](#rim-elms-south-gate) |
| How does the player move freely in towns and fields? | resolved | `capture` | [details ↓](#townfield-free-movement-locomotion) |
| Where does the field's collision map come from? | resolved (from the `.MAP`, with changes by scripts) | `disassembly` | [details ↓](#field-collision-map-source) |
| How do house and interior doors inside a town work? | resolved | `disassembly` | [details ↓](#intra-town-house--interior-door-mechanism) |
| How are the buildings, terrain and props of a field scene placed? | resolved (renders) | `capture` | [details ↓](#fieldtown-environment-geometry-placement) |
| Which buttons make the player run (`0x800846DC`)? | resolved (`0x48` = Cross \| R1, set once when a new game starts; not configurable) | `disassembly` | It is the last of four button masks at `0x80084140 + 0x590..0x59C` (`0x44`, `0x21`, `0x10`, `0x48`). `FUN_80034A6C` stores them (`0x80034AA0..0x80034AB8`), and the movement code compares the mask at `0x801D0364` with the held buttons `_DAT_8007B850`. Nothing else in SCUS or an overlay writes it, and it is part of the saved block. The engine's default adds Square (`FIELD_RUN_BUTTON_MASK_DEFAULT`); `FIELD_RUN_BUTTON_MASK_RETAIL` is the exact set ([`field-locomotion.md`](../../../subsystems/field-locomotion.md)). |
| What sets the "clip has ended" bit when a conversation plays a clip on another actor? | resolved (that actor's own animation tick; one difference in the port is described) | `disassembly` + `capture` | The animation tick of the **actor whose clip was changed** sets it in that actor's `+0x62`. `FUN_8003C83C` returns the live player object from `_DAT_8007C364` for target `0xF8` before it searches the actor list (`0x8003C83C..0x8003C854`). An NPC record's `A2 F8 <clip>` / `AC F8 08` / `AD F8 08` therefore reads and writes the *player's* clip words. [details ↓](#clip-end-latch-for-cross-context-clip-pokes) |
| Does bit 0 of actor `+0x8A` start or stop the actor's scripted motion? | resolved (it **stops** the motion VM) | `disassembly` | `beq` at `0x80038194`: with a zero byte the bytecode runs. The bit controls the early exits at `0x8003819C..F4` (the player is in a conversation, the actor is busy, or it is off the map), so setting it stops an actor. Op `0x12` waits for the bit to *change*, starting from `1`/`2` at `0x800396B4`, and always uses its tick. |
| Is the facing of a retail actor the engine's heading plus half a turn? | resolved (`player+0x26 == render_26 + 0x800`) | `capture` | In a sweep of eight camera rotations by eight held d-pad directions, 61 of the 64 combinations agree exactly. The three misses are the three turns of 1536 units, each 512 short on the last vsync on which the button is held, because the actor turns gradually. |
| Does the player slide along walls in ordinary play in retail? | resolved (yes) | `capture` | In `s3_rimelm_freeroam`, `FUN_80046494` returns the held direction unchanged on 261 of 276 calls and adds a second one on 15, all while `LEFT` is held along an outer wall in `town01` (`0x8000` -> `0xC000`). At both recorded positions where the player presses against a wall, it returns the held direction, so there is no slide. Port `World::resolve_field_slide`, called by the code that moves the player. [`field-locomotion/per-frame-flow.md`](../../../subsystems/field-locomotion/per-frame-flow.md#the-skid-measured-on-retail) |
| Which position does the test `CD F8` in a system script use? | resolved (the player's current position, each time) | `disassembly` + `capture` | Retail finds the player object for target `0xF8` anew each time (`FUN_8003C83C`, `0x8003C83C..0x8003C854`). The port copies the player's position into its ctx-`0xFB` system context before each frame's slice (`World::sync_field_ctx_player_anchor`). Without this, only the first run at load of `opdeene` / `opstati` / `opurud` sets the position, the start of the script resets it to the origin, and every later test starts from tile `(-1, -1)` and says "outside". Of the 668 clean `0x4D` sites on the disc, 661 have the `CD F8` form, in 92 scene files. |
| Toward whom does an actor turn at the start of a talk? | resolved (toward the actor that the op names) | `disassembly` + disc census | The code finds the actor at op `+3` like any other target id (`0x80037E00..0x80037EA8`): `0xF8` is the player, `0xFB` the world-map entity, and otherwise the `_DAT_8007C354` node with that `+0x50`. Of the `CC F8 85\|8E\|8F` ops on the disc, 40 of the 146 in placement records name another actor. The 24 in object records and 861 in cutscene records have no actor of their own ([`script-vm/dialogue.md`](../../../subsystems/script-vm/dialogue.md#the-interaction-cursor-one-record-two-consecutive-scripts)). |
| What put actor 72 (counted over all partitions) in the wrong place in `town0b_field_door_hop`? | resolved (an error in the port, now fixed) | `disassembly` + `capture` | It was `install_boss_stagers_from_man`. `P1[36]`'s `3E FF 03` makes the record a boss placement, and the port then used the first `4C 51` in its bytes, `(15, 21)` for flag `0x141`, instead of the position that the scene-entry run had chosen by the flags. The state has `0x147` set and `0x141` clear, so in retail the actor is off the map. A record that ran at entry now keeps its position, and it has no contact while the actor is off the map: `rikuroa` `P1[3]` stays away until `0x286` selects `(69, 75)`. |
| Which actor does the timed warp remove (handler `0x801DA7F0`)? | resolved (the `4C E1` text balloon) | `disassembly` | While its timer runs, the warp (`0x801D1EF4..0x801D1F20`) marks for removal the first live actor whose handler is `0x801DA7F0`, which is the balloon that op `4C E1` creates ([`field-locomotion/timed-warp.md`](../../../subsystems/field-locomotion/timed-warp.md)). |
| Does an item still block its tile after the player has picked it up? | resolved (yes, until the player leaves the scene) | `disassembly` + `capture` | A placement leaves `FUN_801CF754`'s list only on `+0x10 & 3`. The pickup in `jouinc` P1[17] (`50 5D`, `39 EA`, then a `21` loop) sets no such bit, so the item's ±40 box stays. `autorun_item_gap_probe.lua`, on the `jouinc` state with the corridor's region box fixed, stops a walk east into the item's gap in the wall (82, 39) at x 10552 before the pickup and at 10522 after it. The record then draws the item at scale `0` (`4C 40`), which hides it and changes nothing that the collision reads. [full-game-ladder.md](../../../tooling/full-game-ladder.md#solid-npcs) |
| How does an NPC's facing change **after** it is created, and which writer wins? | resolved (walking turns at once, rotate ops turn gradually; the last writer wins) | `disassembly` | [details ↓](#npc-dynamic-facing---two-laws-and-an-execution-order) |

<a id="the-press-and-the-object-behind-it"></a>

### Interact presses and the object behind an NPC

The probe `FUN_801CF9F4` stores every actor whose box contains its point in the player's `+0x98`,
for every class of actor (`0x801CFB40`). It returns bit `1` when one of them is of the touch
class (`+0x10 & 0x40020000`), and its caller then posts to the link (`0x801D085C..0x801D086C`).
The list (`_DAT_8007C354`) has the placements first and the placed objects after them, so when an
object and a person are both hit, the object receives the post.

A capture with only pad input confirms this. From `retock_field_card_boot`
(`autorun_walk_route.lua` with `LEGAIA_PRESS_LOG=1`), the player walks west into the shop counter
until its box stops him at `(15086, 1708)`, facing X-, and presses the button. The probe point
`(15022, 1708)` is inside two boxes:

- the shopkeeper `P1[26]`'s, `(14976, 1728)` with `0x48` on either side;
- the counter's, a placed object of the touch class (`0x48008880`), with its box at
  `(14944, 1680)` and `0x50` on either side (the record's offset from `(14944, 1824)`).

Write watches on `+0x10` / `+0x2A` of both actors (emulator's interpreter) show the post at
`FUN_801D5B5C` (`0x801D5BBC` / `0x801D5BCC`, `ra 0x801D0874`) going to the counter. On the same
frame the counter's record sets the shopkeeper's `0x100` through op `0x31` (`0x801DEDB0`,
`ra 0x801DE8B0`), and on the next frame the shopkeeper's own tick counts the touch (`+0x2A`
`0 -> 1` at `0x80039DB4`). A single snapshot shows only this last step, so it looks as if the
person had received the press.

The port's `World::field_interact_target` goes through the list in the same way. The test for the
`retock` press is `engine-scene-host`'s `retock_counter_press_disc`.

Some overlaps on the disc cannot be tested on foot. A door that opens on contact (`balden` `P0` at
`(6336, 4928)` in front of `P1[19]`) is already triggered when the player walks up to it and is
then exempt (`+0x10 & 1`), so the press skips it. `taiku` `P1[10]` and the `koin3` dancers stand
behind walls where the player cannot reach them.

### Clip-end latch for cross-context clip pokes

*Status:* resolved from the disassembly of both parts, and ported. What remains is a difference in
the port, not an open question.

`ctx[+0x62]` is the word that controls a clip, and its bit `8` (`0x0100`) says that the clip has
ended
([`script-vm/opcodes-effects-music.md`](../../../subsystems/script-vm/opcodes-effects-music.md#0x2b-0x33-flag-manipulation-triplets)).
When a flag op has a target with the `0x80` prefix, it works on a **different actor's record**,
and that actor's own animation tick `FUN_800204F8` sets the bit. Props use the same routine.

`FUN_8003C83C` finds the target:

- `0xF8` returns `_DAT_8007C364`, the live player object, without searching a list (`li v0,0xf8` /
  `bne a0,v0,0x8003c858` / `lw v0,-0x3c9c(v0)` / `jr ra`).
- `0xFB` searches a second list for the entry whose `+0xC` handler is `0x801DA51C`.
- Every other id is looked up in `_DAT_8007C354` by `*(u16*)(ctx+0x50)`.

The animation tick `FUN_800204F8` (`ghidra/scripts/funcs/800204f8.txt`) has two parts:

| Part | What it does |
|---|---|
| Start of a clip (`0x80020570..0x800205A8`) | Only when `+0x5C != +0x5E`: remember the id, `sh zero,0x68` (go to frame 0), point `+0x4C` at the clip. `+0x62` is **not** changed. The script sets hold, clamp and reverse itself, and clears the end bit with `AC <t> 08`. |
| Step (`0x800205AC..`) | Use up `+0x62` bit `0x200` (restart), clear bit `0x100`, step `+0x68` by `+0x6A` unless bit `0x2` (hold) is set, then wrap or clamp at either end and set bit `0x100` there. |

- The step is multiplied by the frame step `_DAT_1F800393` (`mult a0,v0` at `0x80020660` /
  `0x80020680`). `PropAnim::tick` advances one step per call, which is the same whenever that byte
  is `1`.
- An example is the Yes answer to the innkeeper in retock: `AC F8 01` (end hold), `A2 F8 04`
  (start the clip), `AC F8 08` / `AD F8 08` (clear the end bit, wait for it), `AC F8 03` (end
  clamp), `4A 03 00`, `AB F8 03` (clamp again), `AC F8 08` / `AD F8 08` again, then `A2 F8 02`,
  which returns the player to the normal walking clips. Every bit is an `ANIM_*` bit, and none is
  a flag local to the record.

**Port.** `engine-scene::field_env::PropAnimBank` has one clip position per target byte
(`actor_clips`, with the same ids as retail's search). `World::step_inline_dialogue` copies the
target actor's `+0x62` into the running context around each `2B` / `2C` / `2D`, copies it back,
and waits where the script waits. `World::step_prop_interaction` does the same for a prop's whole
record. Only `PropAnim::tick` sets the end bit in the port. The position advances once per frame,
whichever caller comes first: the field frame's `tick_prop_interactions`, or the dialogue runner
in a host that runs only a conversation. `crates/engine-core/tests/inline_clip_latch.rs` checks
that the bit appears on the target actor and never in the record's own flags, and that the script
keeps waiting while the clip does not move.

**Difference from retail.** In the port, the clip that is drawn and the position that sets the end
bit are two objects, where retail has one struct. The host's `FieldPlayerAnim` plays the player's
gesture from `World::locomotion.player_move_cues`, the host's clip player plays an NPC's, and the
bank times the end bit. Both take their step from `actor_tick::clip_step` with the record's gate
and divisor, and their length from the scene's ANM bundle if it has the clip; otherwise a
substitute length is used. No capture rules out another writer of bit `8`. A script could set it
with a `2B <t> 08` of its own, but none of the records read so far does.

### Rim Elm's south gate

*Status:* resolved

The collision grid keeps the game's first scene exit shut, not a condition on the trigger. The
exit record has no condition. Row 47 of the grid is a wall at `z in [5888, 5951]` across the
doorway until a script opens it, depending on story flags.

There are two rows of `.MAP` kind-1 gate-1 triggers at the gate:

| Record | Tiles | Script |
|---|---|---|
| `P2[10]` | `(24..26, 45)`, `(25, 44)` | `21 21 26 FE FF`, which is `Nop; Nop; JmpRel`-to-self. Five bytes without a scene change or any other effect. |
| `P2[0]` | `(24..26, 46)` | `CFlag.Set`, an `Effect` fade, `0x3F` naming `map01` at entry `(0x60, 0x19)`. `C1=[] C2=[]` (no condition). |

`town01` `P0[20]`, the gate object's own record, opens the wall. The gate-0 kind-1 trigger at tile
`(23, 43)` binds it, and `FUN_8003A55C` runs it when the scene is set up. It clears the way to the
gate with three `4C 70` ops and then decides by system flags `327` / `321`:

| `327` | `321` | Cells written | Gate |
|---|---|---|---|
| clear | - | none; the wall in row 47 stays | shut |
| set | clear | blocks rows 44..46 again and puts the gate at `(24, 44)` | shut |
| set | set | `4C 70 18 2D 19 2E`: columns `24..25`, rows `46..47` | **open** |

- After a cold boot the player cannot leave Rim Elm, in retail or in the port. On the port's
  loaded grid the three flag states give exactly the three results above, with column 26 blocked
  again in the open one.
- A test that puts the player on `(25, 46)` uses the exit, and a player who walks there is stopped
  by the wall. The code for walk-on tiles is therefore not at fault.
- `town0c` has the sequence twice (entry script `P1[0]` and `P0[20]`), and `town01` only in
  `P0[20]`. If only the entry scripts are applied, `town01`'s gate stays shut in every state of
  the story.
- Tests: `crates/engine-scene-host/tests/south_gate_disc.rs`; walking out with the pad is a step
  of `crates/engine-shell/tests/critical_path_replay.rs`.

This is described in full in
[`script-vm/flag-writers.md`](../../../subsystems/script-vm/flag-writers.md#rim-elms-gate-paints-are-carried-by-an-object-record-not-an-entry-script).

### Town/field free-movement locomotion

*Status:* resolved

`FUN_801d01b0` (field overlay 0897) moves the player. It was found with a write watch on
`*(0x8007c364) + 0x14/0x18` at run time (`autorun_player_pos_watch.lua`). It turns the held
direction to match the camera, computes a speed for the frame, and moves the player 2 units at a
time with a collision test on each axis. The routines at `801db81c..801dbf9c` are the field
*camera* and not movement.

- **Direction and speed.** `func_0x800467e8` and `FUN_80046494` turn the pad into direction bits
  `& 0xf000`. The speed is `base_step * player[+0x72] >> 12 * DAT_1f800393`, changed by slow
  terrain and on diagonals. The facing is `player[+0x26]`.
- **Walls, `FUN_801cfe4c`** (overlay `0897` @ `0x801CE818`, bias table `DAT_801f2214`): three
  points ahead of the player are tested, 48 units ahead in the positive directions, 47 in the
  negative, and ±16 to the side. The sub-cell is `zc = (z>>6)+2`, `xc = ((x+0x3f)>>6)-1`
  (`0x801CFF04..0x801CFF40`). The wall bits in the data already include the `+2` for Z; the floor
  sampler `FUN_80019278` reads the same bytes without it. The captures `rimelm_wall_press_down`
  (the player stops exactly 47 units away) and `rimelm_wall_press_left` confirm this.
- **Actors, `FUN_801cfc40`** (bits `1` / `4`): it goes through the table of active actors
  `DAT_801c93c8` and tests three points from `DAT_801f21b4` (64 / 63 ahead, ±32 to the side). A
  static actor's box is at its MAN object record (`tile*128 + sub*16`, half size `0x40+0x10`, with
  the footprint offset and the `+0x52 & 8` correction from record flag bit `0x8`; checked with the
  static actors in four captures). A moving actor's box is at its live position, with the size the
  caller gives (±40). Each step of 2 units needs both the actor bits and the wall bit to be clear.
- **People in towns are moving actors** (bit `1`, ±40 box). In `rimelm_npc_press_tetsu` the
  `+0x98` collision links point at each other, and the NPC's `flags+0x10 = 0x08020884` has the
  `0x20000` bit.
- **Touching and talking, `FUN_801d5b5c`** (decoded from an overlay image taken from RAM; the
  static copy of 0897 is garbled at that address): it sets the player's engaged flag `0x80000` and
  the actor's touched mark `0x100`, increases the counters, saves the facing to `+0x5A` and calls
  `FUN_8003c9ac`, which pauses the NPC's motion. For static props (bit `4`) it runs on every step
  of contact. For NPCs it runs when the button is pressed, using the points in `DAT_801f2254`
  (overlay file `0x23A3C`: one point at radius 64 per 45-degree sector, extents `0x20`, so a ±72
  NPC box), and the player turns to face the NPC (`func_0x80019b28`).
- **End of a talk.** `FUN_80039b7c`, when it finishes, restores the actor's facing from `+0x5A`,
  counts down the touch counters `+0x2A` / `+0xA`, and clears the player's `0x80000` flag and
  `ctrl+0x60` when no talk remains.

**Port.**

- **Walls:** `World::field_tile_is_wall` uses retail's formula (`sample_field_floor_height` keeps
  the floor's own), and `World::field_dir_blocked` tests the three points.
  `World::locomotion.leading_edge_wall_probes` switches this on; it is on by default in
  `play-window`, and `--no-edge-collision` clears it. `World` itself still defaults to testing the
  centre, for the parity tests and navigation drivers. The engine reproduces both of retail's
  positions at a wall exactly, also after a real `enter_field_live` scene entry.
- **Actors:** `World::field_actor_dir_blocked` over `World::npcs.positions`, switched by
  `World::npcs.solid` (`--no-solid-npcs` clears it). Props use the collider centres of
  `Scene::field_object_placements` (`field_prop_colliders_live.rs`). The talk probe is
  `World::field_interact_probe_slot`.
- **NPC motion:** `man_field_scripts::placement_motion_route` decodes the `0x4C 0x51` move-to-tile
  ops before each placement's first text, and `World::tick_field_npc_motions` runs them through
  the ported motion VM (`FUN_8003774C`) and writes the positions back. `World::npcs.animate`
  switches walking on their own (`--no-live-npcs` clears it). A `0x4C 0x51` at the start of a talk
  moves that NPC in any case.
- **Walks in cutscenes:** a partition-2 record's `0x47` with a target (`C7 <id> <tx> <tz> <mode>`)
  makes the record wait in `CutsceneTimeline::walk_wait` and moves the target (an NPC, or the
  player with `0xF8`) to the tile at the op's own speed. The `A2 <id> <move_id>` ExecMove that
  goes with it selects the walk or idle clip (Mei walking in, in `town01`; see
  [script-vm.md](../../../subsystems/script-vm.md) § yield family).
- **Actions on contact:** `placement_walk_touch_event` recognizes `0x3E` door warps and `0x23`
  teleports of the player. `World::check_field_walk_touch` posts once per contact with a ±80 box
  through `trigger_field_interact`. Contact with a `.MAP` object continues the object's record in
  the prop runner. Only contact with a partition-1 placement applies the decoded effect.
- **Not modelled exactly:** the full state after `FUN_801d5b5c` (engaged flag, saving and
  restoring the facing, touch counters), a field-VM channel per actor for patrol scripts that wait
  (the engine repeats the decoded waypoints), the exact speed of retail NPCs, and prop scripts
  beyond the two kinds of contact action.

Tests: `parity/tests/field_collision_discriminator.rs` (the points and the engine's positions,
including `npc_press_pins_moving_actor_arm`); `field_npc_motion_disc.rs` /
`field_walk_touch_disc.rs`; the unit test
`world.rs::tests::field_tile_is_wall_matches_retail_subcell_derivation`; the distance to a wall in
`leading_edge_wall_probes_rest_at_retail_standoff`. Both wall captures are in `town0c`, whose
`.MAP` (PROT 0019) is byte-identical to `town01`'s.

This is described in full in [`field-locomotion.md`](../../../subsystems/field-locomotion.md).

### Field collision-map source

*Status:* resolved

The collision grid at `*(_DAT_1f8003ec) + 0x4000` (1 byte per 128-unit tile) comes complete from
the scene's `.MAP`: the live grid equals PROT 0109 byte for byte. The field VM then writes
**changes** into it that depend on the story.

- **The op:** `0x4C` with outer nibble 7 (`op0` in `0x70..0x7F`), operands
  `[4C, 0x7s, col0, row0, col1, row1, mask]`. The sub-ops are clear (walkable), block all, clear
  by mask and set by mask. It has 6 bytes for subs 0 / 1 and 7 for subs 2 / 3.
- **Its code** at `0x801e1c64` is entry `[7]` of the jump table at `0x801CEE60`, a label inside a
  function and not a function. The loops run over columns `col0 ..= col1` and rows
  `row0 + 1 ..= row1 + 1` (`addiu a3,v0,0x1` / `addiu t2,v1,0x2` at `0x801E1C6C` / `70`,
  `addiu a2,v0,0x1` at `0x801E1CBC`), so the row operands are one less than the rows written. Sub
  `0` masks with `& 0x0F` (`0x801E1CFC`), sub `1` ORs `0xF0` (`0x801E1D70`), and both advance six
  (`0x801E1D24`).
- **High nibble:** 4 wall bits, one per sub-cell. **Low nibble:** the floor height, a 4-bit index
  into 16 `short` heights at scratchpad `0x1f80035c`. `FUN_8003aeb0` fills this table at scene
  entry from the MAN header (`_DAT_8007b898+2`, 16 negated values), and `FUN_8003a55c` uses it for
  the Y of each placed object.
- **`+0x8000`** is a `u16` per tile for objects and attributes, not terrain flags. The low 9 bits
  index the object records in the `+0x0000` table; bit `0x400` is a footprint flag that
  `FUN_8003aeb0` sets.
- No code clears the grid at the start, so there is no `+0x4000` initialisation to find.
- `town01` runs in game mode `0x03`, like the field scene `map03`, where this was confirmed at run
  time.

This is described in full in
[`field-locomotion.md`](../../../subsystems/field-locomotion.md#where-the-collision-grid-comes-from).

### Intra-town (house / interior) door mechanism

*Status:* resolved

Entering a house does not change the scene. The player is **moved inside the same scene**: the
scene-name buffers `0x8007050C` / `0x80084548` stay as they are, and only the player's position
jumps to the part of the loaded scene that shows the interior.

- **What writes the position.** `case 0x23` of the field VM `FUN_801de840`
  (`0x801debc4 sh v0,0x14(s5)`), which converts the tile to world units as `tile*128 + 0x40`. The
  Lua primitive `probe.step.find_writer`, a write watch over the whole position block with the
  right widths, confirms it. A 2-byte watch at `+0x14` alone catches only a store of the same
  value in the ledge hop `FUN_801d1878`.
- **Captures.** `door_warp_rim_elm_to_mei_house` / `mei_house_inside` (mednafen),
  `mei_house_door_pcsx` / `mei_house_inside_pcsx` (PCSX).
- **The op.** House doors use the cross-context form `0xA3 0xF8 xb zb`, that is opcode
  `0x23 | 0x80` for the player's system channel `0xF8`. Plain `0x23` moves the actor that runs the
  script (an NPC or prop).
- **The records.** They are partition-0 records with their own header
  (`[u8 n][n x 2 SJIS name][u8 attr]`, different from partition 1), and their names pair entries
  with exits: fullwidth `ＩＮ` / `ＯＵＴ`, `入口` / `出口` gates, `Ａ` / `Ｂ` for the two ends of an
  elevator, sometimes with a digit. The warp into Mei's house is `0xA3 0xF8 0x61 0x36` in `town01`
  partition-0 record 34, an `ＩＮ` record.
- **Three ways to move the player.** `A3 F8 <xb> <zb>` (op `0x23`, at once),
  `CC F8 51 <xb> <zb> <depth> <mv>` (op `0x4C` nibble-5 sub-1, teleport with an animation), and
  `C7 F8 <xb> <zb> <mode>` (op `0x47`, a walk). A door record is a script that branches on story
  flags, so a door can also use `0x44` SPAWN_RECORD to start a partition-2 scene that places the
  player itself.
- **Where contact happens.** At the contact box of the `.MAP` **object** and not at the trigger
  tile. The tile is only used for the lookup and is usually a wall.
- **Kind-0 tile doors.** The kind-0 table in the `.MAP` trigger block is a second and larger group
  of doors: `[tile_x][tile_z][dest_x][dest_z]`, without object or script. Stepping on the tile
  puts the player at `(dest_x*64 + 64, (dest_z + 1)*64)`. `FUN_801D1EC4` remembers the record at
  `0x801d21c0` and moves the player at the end of its countdown (`0x801D1F88..0x801D1FB0`). There
  are 2330 records in 73 scenes; 2319 in 72 scenes are inside the `.MAP`'s own `0x12000` bytes,
  and the randomizer rewrites those. Most house *exits* are of this kind. Vahn's house has an `ＩＮ`
  record and no `ＯＵＴ`, because its exit is the kind-0 tile `(97,9)` inside the room, which no
  story flag controls.
- **Randomizer.** `legaia_patcher::house_door` shuffles only the recognized door warps, `ＩＮ` among
  `ＩＮ` and `ＯＵＴ` among `ＯＵＴ`, so every exit still leads outside
  ([`randomizer.md`](../../../tooling/randomizer.md)).

This is described in full in
[`field-locomotion.md`](../../../subsystems/field-locomotion.md#intra-scene-doorways---the-walk-touch-teleport-family).

### Field/town environment-geometry placement

*Status:* resolved (renders)

The meshes of a town (terrain, buildings, props) are Legaia TMDs in object-local coordinates, in
the LZS streams of the scene's `scene_asset_table` PROT entry (`town01` = entry 4). `FUN_8003a55c`
places them from the field `.MAP`.

- **Placement.** The object grid at `+0x8000` (`cell & 0x1FF` = object id) selects a `0x20`-byte
  record in the `+0x0000` table. A tile whose record has `+0x12` bit `0x4` is placed. The height
  is `world_y = -floorHeightLUT[nibble] + y_off`, with 16 `s16` heights at the MAN header `+0x02`.
- **Which mesh.** The record's `+0x10`, for **every** object id (retail `FUN_80020f88`,
  `actor+0x64 = record[+0x10] + prefix`); `anim_id` only animates. Records `1` / `2` / `3` are no
  exception. Neither `FUN_80020f88` (`0x80020FDC..0x80020FF0`) nor `FUN_8003A55C` tests the id,
  and a live actor list in `conc2` has record `1` (the double door in the archway, `+0x10 = 61`)
  at `+0x64 = 0x42`. When these records were read as "protagonist / NPC meshes from the shared
  pool", that door and the record-`2` props of `rikuroa` and `retona` were not drawn.
- **Checks.** A live `town01` save (Vahn's house, id `137` -> mesh 36), and retail's GPU
  primitives: `town0c` cell `(30, 17)` (id `99`, record `+0x10 = 2`) draws its surface from
  environment mesh **2**. The `cba` / `tsb` / UVs of the quad equal that mesh's primitive byte for
  byte, and not mesh `94`'s.
- **A rule that is wrong:** choosing the mesh by position in a "field-actor band" (`obj_idx - 5`,
  ids `93..=118`). It swaps ten meshes per Rim Elm map, drops the terrain south-east of the start
  and leaves a hole in the ground.
- **Port.** Parser `legaia_scene_formats::field_objects`; `Scene::field_object_placements`;
  `play-window` draws the town through `resolve_field_placement_draws`.

All 46 `town01` placements are drawn, in two ways (test with a disc:
`field_object_placement_disc::town01_dropped_placements_split_untextured_vs_missing_clut`):

- **45 with textures from VRAM.** They include pack `74` / obj `347` (6 placements, 4 textured
  primitives), whose colours (CBA row 510 / texpage `(960,256)`) come from the system-UI bundle
  that is loaded at boot and lies under the field's VRAM (`BuildOptions::system_ui`). No placement
  is missing because of a CLUT. Object `114` leads through `+0x10` to the textured pack `84`.
- **1 with vertex colours:** pack `31` / obj `315`, with 30 untextured primitives (RGB per
  vertex). `tmd_to_vram_mesh_filtered` builds only textured primitives. `legaia_tmd::legaia_prims`
  therefore decodes the colour blocks into `Prim::colors`, `legaia_tmd::mesh::tmd_to_color_mesh`
  builds a `ColorMesh`, and `engine-render` draws it with its own pipeline (`upload_color_mesh` /
  `Scene::color_draws`). Pack `109` (12 untextured primitives) is built in the same way.
- **Meshes with both kinds** draw both parts. The colour mesh is always built and shares nothing
  with the VRAM mesh (`tmd_to_color_mesh` skips textured groups).
- A textured primitive whose CLUT is not in VRAM is dropped. Drawing it with `CLUT[0]` or with
  vertex colours would be wrong.
- The untextured colour block (layouts F4 / G3 / G4 per mode, the `00 01 03 02` order of quad
  corners, no normal per primitive) is in [`tmd.md` § Per-prim color / texture
  block](../../../formats/tmd.md#per-prim-color--texture-block).

This is described in full in
[`field-locomotion/object-records.md`](../../../subsystems/field-locomotion/object-records.md#object-record-format-0x0000-0x20-byte-stride).

<a id="npc-dynamic-facing---two-laws-and-an-execution-order"></a>

### NPC facing

*Status:* resolved. Evidence: `disassembly`.

This section covers how a facing changes after an NPC is created. The heading at creation is
described
[below](story-flags.md#0x4c-0x51-byte-3-reconcile---facing-wins-no-motion-bytecode-synthesis).

- **Walking turns the actor at once.** Every walking routine (the end of `0x47` in `FUN_8003774C`,
  and the directional and wandering steps in `FUN_80038158`) rounds the step to one of the eight
  directions in the table at `0x80073F04` and writes `+0x26` directly, without turning gradually.
  The table has eight entries, not sixteen of `0x100`: `entry[i] = i * 0x200`, `0` = -Z.
- **Rotate ops turn gradually.** The four rotate ops (`0x38` / `0x4C`, `0x04` / `0x0D`) add
  `arc * speed / frames_remaining` to the live heading over the number of frames in the op, and
  set the exact value on the last frame.
- **The last writer wins.** There is no priority field. `FUN_8003BC08` runs the dialog, then
  `FUN_8003774C`, then `FUN_80038158`, then the animation. An actor that has both a scripted walk
  and ambient motion ends the frame facing as the ambient motion set it.
- **Where the code is.** Op `0x38` is at `0x800379FC`, and only `0x4C` is at `0x80037DE0`. The
  jump table at `0x80010EE0` shows all 22 slots.
- **`0x4C` sub-modes** `0x85` / `0x8E` / `0x8F` use the same code; only `0x8F` forces the
  direction.
- **`+0x16`** is the actor's height (Y), which follows the floor that `FUN_80019278` samples from
  the scene grid. It is not a facing. The yaw is always `+0x26`.
- **Live check.** In a sample of `town01` from the static recompilation after a cold boot, every
  field actor's `+0x26` is a multiple of `0x200`, and all eight directions occur. The exceptions
  are actors kept off the map on tile `(0x7F, 0x7F)`.

This is described in full in
[field-locomotion.md](../../../subsystems/field-locomotion.md#npc-dynamic-facing) and
[motion-vm.md](../../../subsystems/motion-vm.md#how-an-actors-facing-changes).

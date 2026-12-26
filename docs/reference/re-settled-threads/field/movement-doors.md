# Settled threads: Field - Movement, collision, doors and warps

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [field area's pages](../field.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

The player's walk and its collision, clips and hops, walk-on tiles, warps and doors, NPC facing and the pad locks around them.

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
| Where in a frame does retail issue and poll a scene load's disc read? | resolved (the same place, so it does not matter) | `disassembly` + `capture` | The scene-change actor `FUN_80021934` issues the read in state 2 (`FUN_8001EEF0`) and polls it in state 3 (return at `0x80021A04`), both about a tenth of a vsync into their frames. On `opurud` to `map01` the read of `129` sectors is done `63.7` vsyncs after the issue, ahead of the poll `64` after it: PCSX-Redux serves the first sector before its `12`-vsync wait, not after it ([case notes](../../../subsystems/cutscene/case-notes.md#departure-chunk-reads)). |
| Can `korb3`'s gate maze trap the party? | resolved (no) | `disassembly` + `capture` | Its bands shut gates behind the party and wind the stones back, and a fight does not undo a stone: the back-from-battle arm jumps past both spawn loops (`0x8003B650` to `0x8003B9A8`) and `P1[0]` reopens each gate whose flag stands. A search over the party's cell, nine stones and seven gates finds a way back and on from every state it reaches (`korb3_gate_maze_disc.rs`, [field](../../../subsystems/field-locomotion.md)). |
| Does a placed object take a press from the person its box covers? | resolved (yes - the post lands on the last actor boxed) | `disassembly` + `capture` | The button probe `FUN_801CF9F4` overwrites the player's `+0x98` with every actor it boxes and its caller posts to that link (`0x801D085C..0x801D086C`). A walked press (pad only, from `retock_field_card_boot`) against `retock`'s shop counter at `(15086, 1708)` facing X- boxes the shopkeeper `P1[26]` and the counter, a touch-class object later in the list: `FUN_801D5B5C` posts on the counter, whose record raises the shopkeeper's touch bit through op `0x31`, so he speaks through it ([the press](#the-press-and-the-object-behind-it)). |
| Does Mei's door close behind her in the Genesis Tree beat? | resolved (yes, on her clip cursor) | `disassembly` | `P2[4]`'s `CC 01 A0 00 05 00` skips the `JmpRel` over the close while the door's `+0x10` bit 0 is up, and `CC 01 8C 18 00` closes only once the door's `+0x68` (its clip cursor, `FUN_800204F8`) is off zero. Page: [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#0x4c-nibble-a---skip-on-a-flag-bit). |
| Do retail's ending vignettes accept the pad while their entry record runs? | resolved (no) | `capture` + `disassembly` | All 5 end-credits field-run states hold the player's engaged bit (`+0x10 & 0x80000`) with a running count of 24 to 476; the scene-init gap state has both clear. `FUN_801D1344` skips locomotion on the bit (`0x801D1694..0x801D16A0`); `FUN_80039B7C` raises it on every stepped slice and clears it when the count drains. edlast's `P2[1]` then waits on a held Circle / Cross poll at `+0x2608`, which the port keeps as a wait ([`cutscene.md`](../../../subsystems/cutscene.md)). |
| Do concurrent script contexts lock the pad, or only the cutscene timeline? | resolved (every stepped record locks it) | `disassembly` | `FUN_8003BDE0` sets `+0x100` on a spawned record (`0x8003C088..0x8003C0AC`), and the per-actor tick `FUN_8003BC08` steps such a record through `FUN_80039B7C` (`jal` at `0x8003BD34`; the only other caller is PROT 0897 `0x801DA7BC`). `FUN_80039B7C` raises the player's `0x80000` on every stepped frame (`0x80039DB8..0x80039DD4`) and clears it only when the running count drains at a raw `0x21` (`0x80039EE8..0x80039F14`), and `FUN_801D1344` skips the pad controller while it is up (`0x801D1694`). Being modal decides only the camera. Engine: `World::script_context_engages_player`. |
| Who sets a field NPC's moving-class bit `+0x10 & 0x20000`? | resolved (the placement seater, and op `31 11`; nothing clears it) | `disassembly` + `capture` | `FUN_8003A1E4` ORs `0x20000` into every partition-1 placement's `+0x10` (`0x8003A3A4..0x8003A3B4`; 52 of 52 in a `town01` entry write-watch), and op `0x31` operand `0x11` (`0x801DED9C..0x801DEDB0`, PROT 0897) sets it at 26 partition-0 spawn-prologue sites (`town01` `P0[8]` captured). No op `32 11` exists on the disc, and the capture saw no clear in 17161 writes ([motion-vm.md](../../../subsystems/motion-vm.md#the-motion-pause-kick)). |
| When does the system channel's clip-base store reach the settle? | resolved (on every tick the player is not movement-locked) | `capture` + `disassembly` | `FUN_801DA51C` runs the channel only with the player's `+0x10 & 0x80000` clear or its own `+0x100` up (`0x801DA78C..0x801DA7AC`), and `FUN_80039B7C`'s store at `0x80039D94` sits in the interaction-start arm. A talk opened running keeps the base its opening tick left (`2`), and a ledge hop sees no store ([field-locomotion.md](../../../subsystems/field-locomotion/clip-base-settle.md#when-the-system-channels-store-reaches-the-settle)). |
| Where does a Door of Light / Door of Wind use go, tick by tick? | resolved (the pause-menu session hands off to a travel art) | `capture` + `disassembly` | The session `FUN_801ED308` runs phase 2 → 4 (level `0xF2`), twelve ramp ticks, phase 6 / 7, then installs `0x29` Riremito / `0x2B` Rula. Riremito gates 47 ticks on its effect, dwells to `0x50`, spawns the fade, dwells to `0x28` and resolves; a Door of Light goes to the region record's triple `0x80084624..2C`, refreshed when the menu button is pressed. Probe `autorun_door_item_use.lua`; engine test `door_item_retail_timeline` ([field-locomotion.md](../../../subsystems/field-locomotion/scripted-actor.md#a-door-use-captured)). |
| Which clip does the player hold through a kind-0 warp? | resolved (idle) | `capture` + `disassembly` | The system channel `0x8007E694`, ticked by `FUN_801DA51C` after the player, runs `FUN_80039B7C`, whose `sw v0,-0x4228(v1)` at `0x80039D94` stores clip base `2` on every field tick the player is not movement-locked. The settle reads the base before it (`0x801D1D8C`, `0x801D1E08`), so while the pad step runs the reset is invisible; with the step skipped the settle reads `2`, and a write watch sees clip id `+0x5C` read `2` for the whole warp with Down held ([`field-locomotion/clip-base-settle.md`](../../../subsystems/field-locomotion/clip-base-settle.md#retail-capture-of-the-base-writers)). |
| How long does the warp timer's `-1000` sentinel live? | resolved (the rest of the landing tick) | `capture` + `disassembly` | `FUN_801D1EC4` parks `_DAT_8007B6B0` at `-1000` on the landing, and the same tick `FUN_801DA51C`'s tail compares it with `-1000` and stores `0` (`0x801DA7D8`), so no next-tick reader sees the sentinel in a scene whose system channel runs it ([`field-locomotion/timed-warp.md`](../../../subsystems/field-locomotion/timed-warp.md#retail-capture-of-the-warp)). |
| Who writes the field clip base `_DAT_8007BDD8`, and which clip is run? | resolved (the pad step; run is bank slot 2) | `disassembly` | `FUN_801D01B0` stores it every frame (`0x801D0424..0x801D04A4`): idle `2`, walk `1`, any faster step `3`, `99` under `_DAT_8007B6A8`. The hop machine writes `6` / `7` / `1`; `FUN_801D1EC4` writes `2` on one arm. Run is reached by Cross or R1 (run mask `0x48`) ([`field-locomotion/clip-base-settle.md`](../../../subsystems/field-locomotion/clip-base-settle.md)). |
| What does a kind-0 walk-on tile do? | resolved (a timed warp, not an instant one) | `disassembly` + `capture` | `FUN_801D1EC4` arms `_DAT_8007B6B0 = 0x26` and two fades, counts it down without moving anything, and on the landing frame stores the pad hold `_DAT_8007B6B4 = 0x28`, re-rolls a spent encounter counter, seats the player and runs the landing tile's kind-1 record. The player tick `FUN_801D1344` drains the hold and skips the pad step while either word is live. `s3_rimelm_freeroam`: landing `38` vsyncs after the crossing, pad `40` later ([capture](../../../subsystems/field-locomotion/timed-warp.md#retail-capture-of-the-warp)). Settled: arm `0x801D2214`, drain `0x801D1F2C..3C`, hold `0x801D1F4C..54`, re-roll `0x801D1F64..74`; tick `0x801D161C..30`, `0x801D16C8..E4`. |
| What does op `0x43`'s acquire do when the target is mid-arc? | resolved (waits and retries) | `disassembly` | The acquire (`0x801DF384..0x801DF40C`) fails on halt bit `0x400` while the scene word `*(_DAT_801C6EA4) + 8` is zero, and the failure leaves the PC on the op (`beqz` to `0x801DEE4C`, `move s8,s4`). That word is non-zero only while a spawn section is being pre-run (SCUS `0x8003B73C` / `0x8003B928`, `0x801E2820` / `0x801E2BBC`) ([`script-vm.md`](../../../subsystems/script-vm.md)). |
| How many sites re-roll the encounter step counter? | resolved (five, into one word) | `disassembly` | `find-address-word-refs.py --prot` finds four `jal 0x801DDF48` and no other reference: SCUS `0x8003AC90` (`FUN_8003AB2C` adds half a roll while the counter is below 487), `0x801D1F6C` in `FUN_801D1EC4` (a full roll when the counter is `<= 0`), the op-`0x3E` arm `0x801E076C` and `4C EC` at `0x801E34F8`; `FUN_801D9E1C` carries an inlined copy (`0x801DA2D4..0x801DA35C`). All five store `_DAT_8007B5FC`, one counter across doors. `FUN_801DDF48` is two BIOS draws, `r1 % 487 - r2 % 487 + 0x3CE`. Port `region_encounter::encounter_counter_reroll`, seated at all five sites (the warp landing through `World::tick_field_warp`). |
| Where does the op-`0x43` arc's chained record point, and what does op `0x34` sub-1 spawn? | resolved (a release watcher; an attached billboard) | `disassembly` | `FUN_801D25EC` allocates the arc actor from template `0x801F227C` (`0x801D2634`) and a second actor from `0x801F22AC` (`0x801D2760`), whose handler word is `FUN_801D5D60` - a watcher that clears the arm's halt bit `0x400` when the arc lands, not an emitter. Op `0x34` sub-1 calls `FUN_801E5668` at `0x801DFFE0`, which allocates from template `0x801F28B8` (handler `FUN_801E4470`) and copies the parent link, position and rect. |
| Why did a walk-on tile poke under the movement lock never fire? | resolved (a crossing made while locked is consumed) | `disassembly` + `capture` | `FUN_801D1EC4` stores the new tile into its last-tile mirror `0x8007BDC8` / `0x8007BDCC` on both failure branches - the cell test `cell & 0x600` at `0x801D2144` and the `+0x10 & 0x80000` lock at `0x801D214C..0x801D2158` - so a crossing made during the lock never fires later. The port's `dispatch_walk_on_trigger` consumes it the same way: it stores the tile and returns while a script holds the player. |
| Where does a field actor's heading live? | resolved (it is the **middle** of a rotation triple at `+0x24`) | `disassembly` | `FUN_8001ADA4` hands the whole vector to the rotation setter - `addiu a0,s0,0x24` / `jal 0x80026988` at `0x8001AF04`, and again at `0x8001B2A4` / `0x8001B2C8` / `0x8001B320` - so the actor carries pitch at `+0x24`, yaw at `+0x26` and roll at `+0x28`. A reader taking the yaw halfword alone sees a heading and loses the tilt. |
| Actor `+0x16` - heading, facing, or footing? | resolved (**Y** of the position triple) | `disassembly` | `+0x16` is the Y of the actor's `(+0x14, +0x16, +0x18)` position triple. No access masks it as an angle: 0 of 77 in the field overlay 0897 are angle-masked, and the four masked accesses in SCUS are `actor[+0x96]`. `FUN_8003BC08`'s second arm is therefore a **ground-follow**: skip on `& 0x2`, authored `-actor[+0x8E]` on `& 0x20000000`, a global off-switch when `& 0x20200` is clear and `_DAT_8007B6A8 == 0`, an outright snap to the sampler when `& 0x2000` is clear, and otherwise a ramp clamped to `+-6 * DAT_1F800393` per frame. Detail on [`functions/game-modes.md`](../../functions/game-modes.md#8003bc08-ground-follow). Settled: `0x8003BC44..BCF4`. |
| Rim Elm's south gate - why a seated player exits and a walking one does not | resolved | `disassembly` | The exit record is ungated, the second walk-on band is five inert bytes, and the wall is a collision row the gate object's own script paints; the open paint is nibble-7 sub 0 (`andi v0,v0,0xf` / `sb v0,0x4000(v1)` at `0x801E1CFC..0x801E1D00`). [details ↓](#rim-elms-south-gate) |
| Town/field free-movement locomotion | resolved | `capture` | [details ↓](#townfield-free-movement-locomotion) |
| Field collision-map source | resolved (the `.MAP` supplies the base grid) | `disassembly` | [details ↓](#field-collision-map-source) |
| Intra-town (house / interior) door mechanism | resolved | `disassembly` | [details ↓](#intra-town-house--interior-door-mechanism) |
| Field/town environment-geometry placement | resolved (renders) | `capture` | [details ↓](#fieldtown-environment-geometry-placement) |
| What is the field run-button mask `0x800846DC`? | resolved (`0x48` = Cross \| R1, seeded once by the new-game data init; not configurable) | `disassembly` | The last of four button-mask words at `0x80084140 + 0x590..0x59C` (`0x44`, `0x21`, `0x10`, `0x48`), stored by `FUN_80034A6C` (`0x80034AA0..0x80034AB8`) and read by the field mover at `0x801D0364` against the held mask `_DAT_8007B850`. No other writer in SCUS or any overlay; it sits inside the saved block. The engine's default mask is the retail pair plus Square (`FIELD_RUN_BUTTON_MASK_DEFAULT`); `FIELD_RUN_BUTTON_MASK_RETAIL` is the exact set ([`field-locomotion.md`](../../../subsystems/field-locomotion.md)). |
| Who latches the clip-end bit for a conversation's cross-context clip pokes | resolved (port residual named) | `disassembly` + `capture` | The **poked actor's own anim tick**, on the poked actor's own `+0x62`. `FUN_8003C83C` short-circuits target `0xF8` to the live player object out of `_DAT_8007C364` before its actor-list walk (`0x8003C83C..0x8003C854`), so an NPC record's `A2 F8 <clip>` / `AC F8 08` / `AD F8 08` reads and writes the *player's* clip words. [details ↓](#clip-end-latch-for-cross-context-clip-pokes) |
| Which way round is actor `+0x8A` bit 0? | resolved (it **suppresses** the scripted motion VM) | `disassembly` | `beq` at `0x80038194`: a zero byte runs the bytecode. The bit gates the player-engaged / actor-busy / off-map early returns at `0x8003819C..F4`, so setting it stops an actor rather than starting one. Op `0x12` waits for the bit to *change*, seeded `1`/`2` at `0x800396B4`, and consumes its tick unconditionally. |
| Is retail's actor facing the engine's heading plus a half turn? | resolved (`player+0x26 == render_26 + 0x800`) | `capture` | 61 of the same 64 cells agree exactly; the three misses are the sweep's three 1536-unit turns, each 512 short at the cell's last held vsync because the actor eases toward the new facing. |
| Does retail's wall slide fire in ordinary play? | resolved (yes) | `capture` | On `s3_rimelm_freeroam` the resolver `FUN_80046494` answers the held mask on 261 of 276 calls and widens it on 15, all on one held-`LEFT` run down the `town01` exterior wall (`0x8000` -> `0xC000`). At both pinned wall-press rest positions the resolver hands back the held cardinal, so those legs are slide-neutral. Port `World::resolve_field_slide`, called by the field stepper. [`field-locomotion/per-frame-flow.md`](../../../subsystems/field-locomotion/per-frame-flow.md#the-skid-measured-on-retail) |
| What position does a system script's `CD F8` box test read? | resolved (the live player's, on every evaluation) | `disassembly` + `capture` | Retail resolves cross-context target `0xF8` to the player object each time (`FUN_8003C83C`, `0x8003C83C..0x8003C854`). The port re-seats its ctx-`0xFB` system context's anchor before each field frame slice (`World::sync_field_ctx_player_anchor`); without that, only the load-frame pre-run of `opdeene` / `opstati` / `opurud` seeds the anchor, the script install resets it to the origin, and every per-frame box test runs from tile `(-1, -1)` and answers "outside". 661 of the 668 clean `0x4D` sites disc-wide are the `CD F8` form, over 92 carriers. |
| Whom does a talk acquire's FaceTarget turn toward? | resolved (the actor its bind names) | `disassembly` + disc census | The kernel resolves the bind at op `+3` like any cross-context id (`0x80037E00..0x80037EA8`): `0xF8` the player, `0xFB` the world-map entity, else the `_DAT_8007C354` node whose `+0x50` matches. Of the disc's `CC F8 85\|8E\|8F` acquires, 40 of the 146 in placement records bind another actor, and the 24 in object records and 861 in cutscene records have no own actor ([`script-vm/dialogue.md`](../../../subsystems/script-vm/dialogue.md#the-interaction-cursor-one-record-two-consecutive-scripts)). |
| What wrote flat 72's seat in `town0b_field_door_hop`? | resolved (a port defect, fixed) | `disassembly` + `capture` | `install_boss_stagers_from_man`: `P1[36]`'s `3E FF 03` makes it a stager, and the install wrote the first non-park `4C 51` in its bytes, the `0x141` arm's `(15, 21)`, over the seat the entry pre-run took off the flags. The state holds `0x147` up and `0x141` clear, so retail's actor is parked. A record the pre-run ran keeps the pre-run's seat, and its contact is dead while the actor stands parked: `rikuroa` `P1[3]` stays off the map until `0x286` selects its `(69, 75)` arm. |
| What tag does the timed warp put on `0x801DA7F0`? | resolved (the `4C E1` text balloon) | `disassembly` | The timer-running arm (`0x801D1EF4..0x801D1F20`) tags for tear-down the first live actor whose handler is `0x801DA7F0`, the balloon op `4C E1` spawns ([`field-locomotion/timed-warp.md`](../../../subsystems/field-locomotion/timed-warp.md)). |
| Does a field item a player has picked up still block the tile it stands on? | resolved (yes, for the rest of the visit) | `disassembly` + `capture` | A placement leaves `FUN_801CF754`'s candidate table only on `+0x10 & 3`, and `jouinc` P1[17]'s pickup (`50 5D`, `39 EA`, then a `21` loop) writes no flag bit, so the item's ±40 box stays. `autorun_item_gap_probe.lua` on the `jouinc` library state, the corridor's region box latched, stops a walk east into the item's wall gap (82, 39) at x 10552 before the pickup and at 10522 after it. The item's spawn arm draws it at scale `0` (`4C 40`), which hides it and changes nothing the collision reads. [full-game-ladder.md](../../../tooling/full-game-ladder.md#solid-npcs) |
| How an NPC's facing changes **after** spawn - snap vs ramp, and which writer wins | resolved (two rules; order-of-execution priority) | `disassembly` | [details ↓](#npc-dynamic-facing---two-laws-and-an-execution-order) |

<a id="the-press-and-the-object-behind-it"></a>

### Interact presses and the object behind an NPC

The probe `FUN_801CF9F4` stores every actor its point boxes in the player's `+0x98`, whatever the
actor's class (`0x801CFB40`), and returns bit `1` when any boxed actor is of the touch class
(`+0x10 & 0x40020000`); its caller posts on bit `1` to the link (`0x801D085C..0x801D086C`). The list
(`_DAT_8007C354`) holds the placements first and the placed objects after them, so an object boxed
with a person takes the post.

A capture of a walked press confirms this. From `retock_field_card_boot`, pad only (`autorun_walk_route.lua` with
`LEGAIA_PRESS_LOG=1`), the player walks west into the shop counter until its box stops the walk at
`(15086, 1708)`, facing X-, and presses. The probe point `(15022, 1708)` is inside the shopkeeper
`P1[26]`'s box (`(14976, 1728)`, `0x48` either side) and the counter's (a placed object of the
touch class, `0x48008880`, its box `(14944, 1680)` `0x50` either side, the record's offset on
`(14944, 1824)`). Write watches on both actors' `+0x10` / `+0x2A` (interpreter run) read the post
at `FUN_801D5B5C` (`0x801D5BBC` / `0x801D5BCC`, `ra 0x801D0874`) landing on the counter; on the
same frame the counter's record raises the shopkeeper's `0x100` through op `0x31`
(`0x801DEDB0`, `ra 0x801DE8B0`), and the shopkeeper's own tick counts the touch on the next
(`+0x2A` `0 -> 1` at `0x80039DB4`). A plain run's state read alone shows only the last step, so
a single snapshot of the shopkeeper's touch count looks as if the person had answered.

The port's `World::field_interact_target` walks the one list the same way; the `retock` press is
held by `engine-scene-host`'s `retock_counter_press_disc`.

Not every reading of the rule is reachable on foot. Where the object is a door that opens on
contact (`balden` `P0` at `(6336, 4928)` in front of `P1[19]`), walking up to it posts it by
contact and leaves it exempt (`+0x10 & 1`), so the press passes it over; `taiku` `P1[10]` and the
`koin3` dancers are on walled footprints that no walkable spot reaches.

### Clip-end latch for cross-context clip pokes

*Status:* resolved from the disassembly of both halves and ported; residual is
port fidelity, not an open question

`ctx[+0x62]` is the clip-control word and bit `8` (`0x0100`) is its end latch
([`script-vm/opcodes-effects-music.md`](../../../subsystems/script-vm/opcodes-effects-music.md#0x2b-0x33-flag-manipulation-triplets)). When a
flag triple carries a `0x80`-prefix target, the op runs against a **different actor record**, and the
latch is written by that actor's own anim tick `FUN_800204F8` - the same routine a prop reaches.

Resolver `FUN_8003C83C`:

- `0xF8` returns `_DAT_8007C364`, the live player object, without walking any list (`li v0,0xf8` /
  `bne a0,v0,0x8003c858` / `lw v0,-0x3c9c(v0)` / `jr ra`).
- `0xFB` walks a second list for the entry whose `+0xC` handler is `0x801DA51C`.
- Every other id walks `_DAT_8007C354` matching `*(u16*)(ctx+0x50)`.

Anim tick `FUN_800204F8` (`ghidra/scripts/funcs/800204f8.txt`):

| Half | What it does |
|---|---|
| Binder (`0x80020570..0x800205A8`) | Only when `+0x5C != +0x5E`: remember the id, `sh zero,0x68` (cursor to frame 0), point `+0x4C` at the clip. `+0x62` is **not** touched - hold / clamp / reverse are the script's to set, and clearing the latch is its `AC <t> 08`. |
| Advancer (`0x800205AC..`) | Consume `+0x62` bit `0x200` (restart), clear bit `0x100`, step `+0x68` by `+0x6A` unless bit `0x2` (hold) is set, then wrap or clamp at either end and set bit `0x100` there. |

- The advancer scales its step by the scratchpad frame-step byte `_DAT_1F800393` (`mult a0,v0` at
  `0x80020660` / `0x80020680`). `PropAnim::tick` advances one step per call, which is identical
  whenever that byte is `1`.
- Worked example, the retock innkeeper's Yes branch: `AC F8 01` (un-hold), `A2 F8 04` (poke the clip),
  `AC F8 08` / `AD F8 08` (clear, spin), `AC F8 03` (un-clamp), `4A 03 00`, `AB F8 03` (re-clamp),
  `AC F8 08` / `AD F8 08` again, then `A2 F8 02` handing the player back to the locomotion move.
  Every bit is an `ANIM_*` bit; none is a per-record local flag.

**Port.** `engine-scene::field_env::PropAnimBank` holds a cross-context cursor per target byte
(`actor_clips`, keyed the way the resolver keys its walk). `World::step_inline_dialogue` binds the
poked actor's `+0x62` into the executing context around each `2B` / `2C` / `2D`, mirrors it back, and
parks on the spin - the bind / re-sync / mirror-back discipline `World::step_prop_interaction` runs a
prop's whole record under, narrowed to one word. `PropAnim::tick` is the port's only latch writer, and
the cursor advances once per frame whichever driver reaches it first (the field frame's
`tick_prop_interactions`, or the runner itself for a host that drives only a conversation). Pinned by
`crates/engine-core/tests/inline_clip_latch.rs`: the latch appears on the poked actor's cursor, never
on the record's own flag word, and a stalled cursor never lets the spin through.

**Port fidelity.** An actor's drawn clip and its latch cursor are two objects in the port where retail
has one struct: the player's gesture is played by the host's `FieldPlayerAnim` off
`World::locomotion.player_move_cues`, an NPC's by the host's clip player, and the latch is timed by the
bank's cursor. Both take their step from `actor_tick::clip_step` with the record's gate and divisor
and are sized from the scene ANM bundle where it resolves the poked id; a clip the bundle cannot name
falls back to a stand-in length. No capture rules out another runtime writer of bit `8`; a script
could set it with a `2B <t> 08` of its own, and none of the records read does.

### Rim Elm's south gate

*Status:* resolved

The game's first scene exit is held shut by the collision grid, not by a trigger gate. The exit
record is ungated; grid row 47 walls `z in [5888, 5951]` across the doorway until a story-flag paint
opens it.

The gate's two `.MAP` kind-1 gate-1 bands:

| Record | Tiles | Script |
|---|---|---|
| `P2[10]` | `(24..26, 45)`, `(25, 44)` | `21 21 26 FE FF` - `Nop; Nop; JmpRel`-to-self. Five bytes, no scene change (inert). |
| `P2[0]` | `(24..26, 46)` | `CFlag.Set`, an `Effect` fade, `0x3F` naming `map01` at entry `(0x60, 0x19)`. `C1=[] C2=[]` (ungated). |

The wall is cut by `town01` `P0[20]`, the gate object's own record, bound by the gate-0 kind-1 trigger
at tile `(23, 43)` and executed by the scene-init bind prologue (`FUN_8003A55C`). It clears the
approach with three `4C 70` paints, then branches on system flags `327` / `321`:

| `327` | `321` | Paints | Gate |
|---|---|---|---|
| clear | - | none; the base row-47 wall stands | shut |
| set | clear | re-blocks rows 44..46, seats the gate at `(24, 44)` | shut |
| set | set | `4C 70 18 2D 19 2E` - cols `24..25`, rows `46..47` | **open** |

- A cold boot cannot leave Rim Elm in retail or in the port. On the port's loaded grid the three flag
  states give exactly the three collision states above, with col 26 re-blocked in the open one.
- An oracle that seats the player onto `(25, 46)` fires the exit; a player walking toward it is held
  by the wall, so the walk-on dispatch is not at fault.
- Carrier: `town0c` holds the paint sequence twice (entry script `P1[0]` and `P0[20]`); `town01` holds
  it only in `P0[20]`. Applying nibble-7 deltas from entry scripts alone leaves `town01`'s gate sealed
  in every story state.
- Pinned by `crates/engine-scene-host/tests/south_gate_disc.rs`; the pad-driven exit is a rung of
  `crates/engine-shell/tests/critical_path_replay.rs`.

Owning page:
[`script-vm/flag-writers.md`](../../../subsystems/script-vm/flag-writers.md#rim-elms-gate-paints-are-carried-by-an-object-record-not-an-entry-script).

### Town/field free-movement locomotion

*Status:* resolved

The player free-movement controller is `FUN_801d01b0` (field overlay 0897), pinned by a runtime
write-watchpoint on `*(0x8007c364) + 0x14/0x18` (`autorun_player_pos_watch.lua`). It camera-remaps the
held pad, computes a per-frame speed, and steps the player 2 units at a time with per-axis collision.
The `801db81c..801dbf9c` cluster is the field *camera* system, not movement.

- **Controller.** Pad remap `func_0x800467e8` + `FUN_80046494` -> direction bits `& 0xf000`; speed
  `base_step * player[+0x72] >> 12 * DAT_1f800393` with terrain-slow and diagonal modifiers; facing in
  `player[+0x26]`.
- **Wall collision, `FUN_801cfe4c`** (overlay `0897` @ `0x801CE818`, bias table `DAT_801f2214`): three
  leading-edge footprint probes (48 units ahead in the positive directions, 47 in the negative, ±16
  lateral), each sub-cell derived as `zc = (z>>6)+2`, `xc = ((x+0x3f)>>6)-1` (`0x801CFF04..0x801CFF40`). The `+2` Z bias is
  authored into the wall bits; the floor sampler `FUN_80019278` reads the same bytes with plain floor
  indexing. Pinned by the `rimelm_wall_press_down` (step-exact 47-unit standoff) and
  `rimelm_wall_press_left` captures.
- **Actor collision, `FUN_801cfc40`** (bits `1` / `4`): walks the active-actor table `DAT_801c93c8`,
  box-testing the three `DAT_801f21b4` probe points (64 / 63 ahead, ±32 lateral). A static entity
  anchors at its MAN object record (`tile*128 + sub*16`, half-extent `0x40+0x10`, footprint offset
  including the `+0x52 & 8` correction from record flag bit `0x8`, verified against four captures'
  spawned static actors); a moving actor uses its live
  position with caller extents (±40). Each 2-unit step is gated on the actor bits and the wall bit
  together.
- **Village NPCs take the moving-actor arm** (bit `1`, ±40 box). In `rimelm_npc_press_tetsu` the mutual
  `+0x98` collision link is active both ways and the NPC's `flags+0x10 = 0x08020884` carries the
  `0x20000` bit.
- **Touch / interact dispatch, `FUN_801d5b5c`** (decoded from a live overlay image; the static 0897
  copy is garbled at that VA): sets the player engaged flag `0x80000` and the actor touched mark
  `0x100`, bumps the counters, saves facing to `+0x5A`, and kicks the `FUN_8003c9ac` NPC-motion pause.
  It fires per contact step for static props (bit `4`), and for NPCs on the just-pressed interact
  button through the probe table `DAT_801f2254` (overlay file `0x23A3C`: a radius-64 compass point per
  45-degree facing sector, extents `0x20` -> ±72 NPC box) with a face-the-NPC turn
  (`func_0x80019b28`).
- **Interaction end.** The dialog SM `FUN_80039b7c` exit path restores the actor facing from `+0x5A`,
  drains the `+0x2A` / `+0xA` touch-counter pair, and clears the player's `0x80000` flag and
  `ctrl+0x60` when no interactions remain.

**Port.**

- Walls: `World::field_tile_is_wall` (retail's derivation; `sample_field_floor_height` keeps floor
  indexing) and `World::field_dir_blocked` (the three-probe footprint), gated by
  `World::locomotion.leading_edge_wall_probes` - on by default in `play-window`, `--no-edge-collision`
  clears it; the centre test stays the `World` default for the oracles and nav drivers. The engine
  stepper reproduces both retail rest positions byte-exactly, also through a real `enter_field_live`
  scene entry.
- Actors: `World::field_actor_dir_blocked` over `World::npcs.positions`, gated by `World::npcs.solid`
  (`--no-solid-npcs` clears it); props via `Scene::field_object_placements` collider centres
  (`field_prop_colliders_live.rs`); interact probe `World::field_interact_probe_slot`.
- NPC motion: `man_field_scripts::placement_motion_route` decodes each placement's pre-text
  `0x4C 0x51` move-to-tile waypoints and `World::tick_field_npc_motions` drives them through the ported
  motion VM (`FUN_8003774C`), writing live positions back. Autonomous patrol is gated by
  `World::npcs.animate` (`--no-live-npcs` clears it); an interaction prologue's `0x4C 0x51` walks the
  interacted NPC regardless.
- Cutscene cross-context walks: a partition-2 record's targeted `0x47` yield
  (`C7 <id> <tx> <tz> <mode>`) parks the record on `CutsceneTimeline::walk_wait` and glides the target
  (NPC channel or the `0xF8` player anchor) to the tile at the op's own speed; the paired
  `A2 <id> <move_id>` ExecMove surfaces the walk / idle clip cue (the `town01` Mei walk-in; see
  [script-vm.md](../../../subsystems/script-vm.md) § yield family).
- Walk-touch: `placement_walk_touch_event` classifies `0x3E` door warps and cross-context
  player-channel `0x23` teleports; `World::check_field_walk_touch` posts once per ±80-box contact
  through `trigger_field_interact`. A `.MAP` object bind's contact resumes the object's record
  through the prop runner; only a partition-1 placement's contact applies the decoded effect.
- Not modelled one-to-one: the full `FUN_801d5b5c` post-kernel state (engaged flag, facing
  save / restore, touch counters), per-actor field-VM channel execution for yield-paced patrol scripts
  (the engine loops the decoded waypoints), the exact retail NPC glide speed, and prop scripts beyond
  the two decoded walk-touch classes.

Tests: `parity/tests/field_collision_discriminator.rs` (probe-model + engine-rest legs,
including `npc_press_pins_moving_actor_arm`); `field_npc_motion_disc.rs` / `field_walk_touch_disc.rs`;
unit equivalence `world.rs::tests::field_tile_is_wall_matches_retail_subcell_derivation`; standoff
`leading_edge_wall_probes_rest_at_retail_standoff`. Both wall-press sessions park in `town0c`, whose
`.MAP` (PROT 0019) is byte-identical to `town01`'s.

Owning page: [`field-locomotion.md`](../../../subsystems/field-locomotion.md).

### Field collision-map source

*Status:* resolved

The collision grid at `*(_DAT_1f8003ec) + 0x4000` (1 byte per 128-unit tile) arrives whole from the
scene's `.MAP` - the live grid byte-matches PROT 0109 with zero diffs - and the field VM paints
story-conditional **deltas** over it.

- **Paint op:** `0x4C` outer-nibble 7 (`op0` in `0x70..0x7F`), inline operands
  `[4C, 0x7s, col0, row0, col1, row1, mask]`; sub-op = clear-walkable / block-all / clear-mask /
  set-mask. 6 bytes for subs 0 / 1, 7 for subs 2 / 3.
- The handler `0x801e1c64` is entry `[7]` of the jump table at `0x801CEE60` - an intra-function
  label, not a function. Its loops run columns `col0 ..= col1` and rows `row0 + 1 ..= row1 + 1`
  (`addiu a3,v0,0x1` / `addiu t2,v1,0x2` at `0x801E1C6C` / `70`, `addiu a2,v0,0x1` at `0x801E1CBC`): the
  row operands are one above the painted row. Sub `0` masks `& 0x0F` (`0x801E1CFC`), sub `1` ORs
  `0xF0` (`0x801E1D70`), and both advance six (`0x801E1D24`).
- **High nibble** = 4 sub-cell wall bits. **Low nibble** = floor-elevation tier, a 4-bit index into a
  16-entry `short` height LUT at scratchpad `0x1f80035c`, filled at scene entry by `FUN_8003aeb0` from
  the MAN header (`_DAT_8007b898+2`, 16 negated values) and consumed by the object spawn iterator
  `FUN_8003a55c` to offset each placed object's Y.
- **`+0x8000`** is a per-tile `u16` object / attribute map, not a terrain-flag grid: low 9 bits =
  object-record index into the `+0x0000` table; bit `0x400` = footprint flag ORed in by `FUN_8003aeb0`.
- Nothing zero-initialises the grid; there is no `+0x4000` init site to find.
- `town01` runs at game mode `0x03`, the same as the runtime-pinned field `map03`.

Owning page:
[`field-locomotion.md`](../../../subsystems/field-locomotion.md#where-the-collision-grid-comes-from).

### Intra-town (house / interior) door mechanism

*Status:* resolved

Entering a house is not a scene change. It is an **intra-scene reposition**: the scene-name buffers
`0x8007050C` / `0x80084548` stay put and only the player's position jumps to an interior sub-area of
the same loaded scene.

- **Writer.** Field-VM dispatcher `FUN_801de840` `case 0x23` (`0x801debc4 sh v0,0x14(s5)`), converting
  the tile operand to world as `tile*128 + 0x40`. Pinned by the `probe.step.find_writer` Lua primitive,
  a width-correct range write-watch over the player position block. A width-2 watch at `+0x14` catches
  only a 2-byte no-op re-store in the ledge-hop `FUN_801d1878`.
- **Captures.** `door_warp_rim_elm_to_mei_house` / `mei_house_inside` (mednafen),
  `mei_house_door_pcsx` / `mei_house_inside_pcsx` (PCSX).
- **Door marker.** House-door warps use the cross-context form `0xA3 0xF8 xb zb`: opcode
  `0x23 | 0x80` dispatched into the player system channel `0xF8`. Plain `0x23` moves the executing
  actor (NPC / prop positioning).
- **Carrier records.** Partition-0 records with their own header form
  (`[u8 n][n x 2 SJIS name][u8 attr]`, distinct from partition 1) and a naming convention pairing
  entries with exits: fullwidth `ＩＮ` / `ＯＵＴ`, `入口` / `出口` gates, `Ａ` / `Ｂ` elevator
  endpoints, optional digit suffixes. The Mei's-house warp is `0xA3 0xF8 0x61 0x36` in `town01`
  partition-0 record 34, an `ＩＮ` record.
- **Three player-move forms.** `A3 F8 <xb> <zb>` (op `0x23`, instant),
  `CC F8 51 <xb> <zb> <depth> <mv>` (op `0x4C` nibble-5 sub-1, teleport + move anim), and
  `C7 F8 <xb> <zb> <mode>` (op `0x47`, animated walk). A door record is a branching script whose arm is
  selected by story flags, so a door can also be a `0x44` SPAWN_RECORD of a partition-2 choreography
  that does the seating itself.
- The bind position is the `.MAP` **object's** contact box, not the trigger tile, which is a lookup
  key and usually a wall.
- **Kind-0 tile doors.** The `.MAP` trigger block's kind-0 sub-table is a second, larger door class:
  `[tile_x][tile_z][dest_x][dest_z]`, no object and no script. Crossing the tile seats the player at
  `(dest_x*64 + 64, (dest_z + 1)*64)` (`FUN_801D1EC4`'s kind-0 arm at `0x801d21c0` latches the record; the seat is the drain's
  `0x801D1F88..0x801D1FB0`). 2330 records across
  73 scenes (2319 across 72 inside the `.MAP`'s own `0x12000` footprint, the ones the randomizer
  rewrites); most house *exits* are these. Vahn's house has an `ＩＮ` record and no `ＯＵＴ` because
  its exit is the kind-0 tile `(97,9)` inside the room, ungated by any story flag.
- **Randomizer.** `legaia_patcher::house_door` shuffles only the classified door warps,
  class-preserving (`ＩＮ` among `ＩＮ`, `ＯＵＴ` among `ＯＵＴ`), so every exit still lands outside
  ([`randomizer.md`](../../../tooling/randomizer.md)).

Owning page:
[`field-locomotion.md`](../../../subsystems/field-locomotion.md#intra-scene-doorways---the-walk-touch-teleport-family).

### Field/town environment-geometry placement

*Status:* resolved (renders)

A town's environment meshes (terrain, buildings, props) are object-local Legaia TMDs in the LZS
streams of the scene's `scene_asset_table` PROT entry (`town01` = entry 4), placed by `FUN_8003a55c`
from the field `.MAP`.

- **Placement.** The object-index grid at `+0x8000` (`cell & 0x1FF` = object id) selects a `0x20`-byte
  record in the `+0x0000` table. Placed tiles (record `+0x12` bit `0x4`) give the world transform:
  `world_y = -floorHeightLUT[nibble] + y_off`, the LUT being 16 `s16` at the MAN header `+0x02`.
- **Mesh per object** is the record's `+0x10`, for **every** object id (retail `FUN_80020f88`,
  `actor+0x64 = record[+0x10] + prefix`); `anim_id` only animates. Records `1` / `2` / `3` are
  no exception: neither `FUN_80020f88` (`0x80020FDC..0x80020FF0`) nor the spawner `FUN_8003A55C`
  tests the id, and a live `conc2` actor list holds record `1` (the archway double door, `+0x10 = 61`)
  at `+0x64 = 0x42`. Reading them as "protagonist / NPC meshes from the shared pool" left that door,
  and the record-`2` props of `rikuroa` and `retona`, undrawn.
- **Validation.** A live `town01` save (Vahn's house id `137` -> mesh 36), and the retail GPU prim
  pool: `town0c` cell `(30, 17)` (id `99`, record `+0x10 = 2`) draws its surface from env mesh **2** -
  the quad's `cba` / `tsb` / UVs match that mesh's primitive byte-for-byte - not from mesh `94`.
- **Not** a positional "field-actor band" (`obj_idx - 5`, ids `93..=118`): that rule swaps ten town
  meshes per Rim Elm map, drops the terrain slab south-east of the spawn and leaves a clear-colour
  hole in the ground.
- **Port.** Parser `legaia_scene_formats::field_objects`; `Scene::field_object_placements`; `play-window`
  renders the town via `resolve_field_placement_draws`.

All 46 `town01` placements draw, on two pipelines (disc-gated
`field_object_placement_disc::town01_dropped_placements_split_untextured_vs_missing_clut`):

- **45 on the textured VRAM path.** That includes pack `74` / obj `347` (6 placements, 4 textured
  prims), whose CBA row 510 / texpage `(960,256)` source is the boot-resident system-UI bundle layered
  under the field build (`BuildOptions::system_ui`); no placement drops for a missing CLUT. Object
  `114` resolves through `+0x10` to the textured pack `84`.
- **1 on the vertex-colour path:** pack `31` / obj `315`, 30 untextured (per-vertex-RGB) prims. The
  textured-only builder `tmd_to_vram_mesh_filtered` skips prims with no UVs, so
  `legaia_tmd::legaia_prims` decodes the colour blocks into `Prim::colors`,
  `legaia_tmd::mesh::tmd_to_color_mesh` builds a `ColorMesh`, and `engine-render` draws it through a
  dedicated pipeline (`upload_color_mesh` / `Scene::color_draws`). Pack `109` (12 untextured prims)
  builds a colour mesh the same way.
- **Mixed meshes** render both halves: the colour mesh is built unconditionally and is disjoint from
  the VRAM mesh (`tmd_to_color_mesh` skips textured groups).
- A textured prim whose CLUT is not resident is dropped rather than drawn flat with `CLUT[0]`; a
  per-vertex-RGB fallback would render it wrong.
- Untextured colour block (per-mode record layouts F4 / G3 / G4, the `00 01 03 02` quad winding remap,
  no per-prim normal):
  [`tmd.md` § Per-prim color / texture block](../../../formats/tmd.md#per-prim-color--texture-block).

Owning page:
[`field-locomotion/object-records.md`](../../../subsystems/field-locomotion/object-records.md#object-record-format-0x0000-0x20-byte-stride).

<a id="npc-dynamic-facing---two-laws-and-an-execution-order"></a>

### NPC facing

*Status:* resolved. Evidence: `disassembly`.

How a facing changes after spawn (the spawn heading itself:
[below](story-flags.md#0x4c-0x51-byte-3-reconcile---facing-wins-no-motion-bytecode-synthesis)).

- **Walking snaps.** Every walk kernel - the `0x47` tail in `FUN_8003774C` and the directional /
  wander steps in `FUN_80038158` - quantises the frame's step to the eight-entry compass LUT at
  `0x80073F04` (eight entries, not sixteen of `0x100`: `entry[i] = i * 0x200`, `0` = -Z) and writes
  `+0x26` outright, with no walk-turn interpolation.
- **Rotate ops ramp.** The four dedicated rotate ops (`0x38` / `0x4C`, `0x04` / `0x0D`) step
  `arc * speed / frames_remaining` off the live heading over a budget the op carries, with an exact
  snap on the terminal frame.
- **Priority is execution order, not a field.** `FUN_8003BC08` runs the dialog SM, then
  `FUN_8003774C`, then `FUN_80038158`, then the anim consumer; an actor running both a scripted leg
  and an ambient stream ends the frame facing wherever the ambient stream put it.
- **Case bodies.** Op `0x38`'s case body is `0x800379FC`; only `0x4C` is at `0x80037DE0`. The jump
  table at `0x80010EE0` settles all 22 slots.
- **`0x4C` sub-modes** `0x85` / `0x8E` / `0x8F` all take one arm; `0x8F` alone forces the direction.
- **`+0x16`** is the terrain-conform angle sampled from the scene grid by `FUN_80019278`, not a
  facing. The yaw is always `+0x26`.
- **Live.** In a cold-boot `town01` sample off the static recompilation every field actor's `+0x26`
  is a multiple of `0x200`, all eight points present, except actors parked on the `(0x7F, 0x7F)`
  sentinel tile.

Owning pages: [field-locomotion.md](../../../subsystems/field-locomotion.md#npc-dynamic-facing) +
[motion-vm.md](../../../subsystems/motion-vm.md#how-an-actors-facing-changes).

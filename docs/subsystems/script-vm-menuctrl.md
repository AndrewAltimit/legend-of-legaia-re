# Field VM - `0x4C` `MENU_CTRL` outer-nibble dispatch

`0x4C` is the field script's grab-bag opcode. Despite the name it is not a
menu: the byte after `0x4C` picks one of sixteen small sub-dispatchers, and
between them they paint walls into the walkability grid, steer the camera,
tint and clone actors, wobble the floor, take items from the bag, spend casino
coins, start FMVs and schedule escape timers. This page is the reference for
all sixteen; the rest of the field VM is in [`script-vm.md`](script-vm.md),
whose opcode table links here.

```mermaid
flowchart LR
    OP["4C op0 ..."] --> HI{"op0 >> 4<br/>(jump table 0x801CEE60)"}
    HI --> N0["0: party-leader change"]
    HI --> N1["1: globals, screen tint,<br/>clear colour, actor clone"]
    HI --> N2["2: pad-rotation octant"]
    HI --> N3["3: ambient gate,<br/>camera-zone arms"]
    HI --> N4["4: write-or-ramp a slot"]
    HI --> N5["5: model set, move-to-tile,<br/>TAKE_ITEM, dialog polls"]
    HI --> N6["6: VRAM MoveImage,<br/>CLUT-cell halt-acquire"]
    HI --> N7["7: wall paint"]
    HI --> N8["8: heal, tint, shake,<br/>reflection, actor search"]
    HI --> N9["9: floor-height ladder"]
    HI --> NA["A: jump on flag bit"]
    HI --> NB["B: error printer"]
    HI --> NC["C: camera focus/glide,<br/>slot timers, teleport"]
    HI --> ND["D: SE, morph spawn,<br/>timed flags, STP bits"]
    HI --> NE["E: text balloon, FMV,<br/>AABB branch, coins"]
    HI --> NF["F: error printer<br/>(except 4C FF)"]
```

Sections of this page:
[How it works](#how-it-works),
[Nibble reference](#nibble-reference),
[Nibble 9: floor-height ladder](#nibble-9-floor-height-ladder),
[Which sub-ops act on the resolved actor](#which-sub-ops-act-on-the-resolved-actor),
[Port notes](#port-notes),
[Evidence](#evidence).

## How it works

### 0x4C MENU_CTRL - outer-nibble dispatch

The instruction is `[4C, op0, operands...]`. The **outer high nibble** of
`op0` indexes a sixteen-entry jump table at `0x801CEE60` (`srl v1,s3,4` at
`0x801E0C44`, bound `sltiu v0,v1,0x10` at `0x801E0C48`, base pair at
`0x801E0C50`/`0x801E0C54` in `FUN_801DE840`). Most arms then index a second
table on the low nibble, and each sub-op has its own width - so a linear walk
of a script must know every width (the disassembler `legaia_scene_formats::field_disasm`
carries them for all sixteen nibbles).

Three exits recur on this page:

- **Advance** - the arm adds its width to the script cursor `s8` and returns
  (often with the `addiu` in a branch-delay slot, which the decompiled C hides).
- **Halt at PC** - the handler returns the cursor unchanged, so the op re-runs next frame. Sub-ops *wait* in this way.
- **Halt-acquire** - the standard idiom for freezing another actor: on its
  predicate (`saved_pc != 0` or the target is the player, and not already
  halted or the scene busy) the arm writes the target's `+0x94` payload
  pointer, clears `wait_accum`, sets the halt bit `0x400`, then advances the
  caller; on failure it halts the caller at PC (`LAB_801dee50`). When the
  target is the player `_DAT_8007C364`, the arm raises the caller's own halt
  bit as well (`bne s5,v0` at `0x801E1C2C` for `4C 61`, `0x801E1F38` for
  `4C 80`, `0x801E21B4` for `4C 85` / `8E` / `8F`); port
  `legaia_engine_vm::field::step_with_caller`.

A halt bit does not stop a record. The dispatcher tests it on the extended-op
path only (`0x801DE88C` branches a plain op past `0x801DE90C..0x801DE944`), so
while a leg runs on the player the record goes on through its plain ops, its
text and its ops on other actors. What waits is an op aimed at the player or at
the caller by its own id, the caller's own next halt-acquire, and `33 0A`. The
leg's terminal frame zeroes the caller's `+0x54` (`0x80038020`), so a `4A` the
record ran on into starts counting again there. The talk runner
(`World::step_inline_dialogue`) and the spawned-record runner step it this way;
the prop runner (`World::step_prop_interaction`) runs on under a compass walk
but still holds the record through a player turn or walk-to-tile.

A record that turns its own actor, plain (`38 ..`, `4C 85 ..`) or by its own id
(`B8 18 82 14` from flat `0x18`), shares one `+0x54` between the turn and a
`4A` behind it, so the turn runs at twice its rate. The actor tick runs the
dialog SM before the walk kernel (`0x8003BD34..0x8003BD50`), so each step
follows that frame's count. `doman` `P1[15]` turns Dr. Usha five times this
way: a 20-vsync budget lands on the fifth game frame at frame step 2.

| Outer nibble | Range | Theme |
|---|---|---|
| 0 | 0x00..0x0F | Party-leader change. |
| 1 | 0x10..0x1F | Five-entry sub-table: global write, screen tint, the [field clear colour](#0x4c-nibble-1-sub-3---the-field-clear-colour) and the [actor clone](#0x4c-nibble-1-sub-4---the-actor-clone). |
| 2 | 0x20..0x2F | [Camera-octant / pad-rotation setter](#0x4c-nibble-2---the-camera-octant--pad-rotation-setter) - one arm, no sub-table. |
| 3 | 0x30..0x3F | The [ambient-particle master gate](#0x4c-nibble-0x300x3f---the-ambient-particle-master-gate), the [camera-zone arms](#0x4c-nibble-0x380x3e---the-camera-zone-arms), no-op cluster, player-resync chain, party-state clear. |
| 4 | 0x40..0x4F | [Immediate-or-ramp cluster](#0x4c-nibble-4---immediate-or-ramp-cluster): write or ramp ctx slots / globals. |
| 5 | 0x50..0x5F | [Five sub-ops](#0x4c-nibble-0x500x5f---the-five-sub-op-table): model select, move-to-tile, **TAKE_ITEM**, two dialog polls. |
| 6 | 0x60..0x6F | [VRAM `MoveImage` + CLUT-cell halt-acquire](#0x4c-nibble-6---vram-moves-and-the-clut-cell-write). |
| 7 | 0x70..0x7F | [Collision-grid rectangular wall paint](#0x4c-nibble-0x700x7f---collision-grid-rectangular-wall-paint). |
| 8 | 0x80..0x8F | [Multi-purpose dispatcher](#0x4c-nibble-0x800x8f---large-multi-purpose-dispatcher): party heal, tint, shake, reflection controller, actor-search jumps. |
| 9 | 0x90..0x9F | [Floor-height ladder](#nibble-9-floor-height-ladder). |
| A | 0xA0..0xAF | [Conditional skip on a flag bit](#0x4c-nibble-a---skip-on-a-flag-bit). |
| B | 0xB0..0xBF | [Error printer](#two-outer-nibbles-are-the-error-printer) - no valid sub-op. |
| C | 0xC0..0xCF | [Small per-actor / per-scene writes](#0x4c-nibble-0xc00xcf---small-per-actor--per-scene-writes): camera focus and glide wait, slot-table timers, script teleport. |
| D | 0xD0..0xDF | [Party state + inverted-Y mirror cluster](#0x4c-nibble-0xd00xdf---party-state--inverted-y-mirror-cluster): press-a-button prompt, morph-actor spawn, timed flags, [VRAM STP bits](#0x4c-nibble-d-sub-4--sub-5---vram-stp-bit-setclear). |
| E | 0xE0..0xEF | [Misc scene writes + emitter helpers](#0x4c-nibble-0xe00xef---misc-scene-writes--emitter-helpers): text balloon, FMV trigger, AABB branch, camera animate/zoom, casino coin delta. |
| F | 0xF0..0xFF | [Error printer](#two-outer-nibbles-are-the-error-printer); only `4C FF` passes through. |

The per-sub-op bodies are in the field-VM dump
`ghidra/scripts/funcs/overlay_0897_801de840.txt`.

## Nibble reference

### 0x4C nibble 0x30..0x3F - the ambient-particle master gate

Sub-`0` and sub-`1` are a 2-byte pair that raise and clear one word,
`_DAT_8007B854`, and run on. Both stores sit in the delay slot of
`j 0x801DF098` (`0x801E0F38` `sw v0,-0x47ac(v1)` with `v0 = 1`; `0x801E0F44`
`sw zero,-0x47ac(v0)`), reached off the 16-entry nibble-3 jump table at
`0x801CEEB8`. `0x801DF098` is the dispatcher's `PC += 2` continue
(`addiu s8,s8,2` / `j 0x801E3628`), the exit sub-`4` / sub-`B` / sub-`C` and
op `0x31` take, so the context's slice goes on to its next op: a walk film of
`vozz_ozma_hatching_hover` reads `P2[17]`'s `+0x9E` going from its `4A 3C`
past `4C 31` to its `4A 08` in one pass, and the port's slice goes on too; ending the slice there
would run every beat behind one of these ops a game frame late (`P2[17]` would seat
the Ozma shot's cast two vsyncs after retail).

The word is the **ambient-particle master gate**, not an input lock. Its six
references disc-wide, none of them pad state:

| Site | Form | Role |
|---|---|---|
| `0x800259AC` | `sw zero` | SCUS clear |
| `0x8003B690` | `sw zero` | SCUS clear (field reset `FUN_8003AEB0`) |
| `0x80026EBC` | `lw` | field render pass - stages the `0x8007322C` particle table into scratchpad `0x1F8002D0` when the game mode is `3` and the word is set |
| `0x801D605C` | `lw` | the ambient particle emitter `FUN_801D6058`, its opening `lui`/`lw` pair |
| `0x801E0F38` | `sw` | this sub-`0` |
| `0x801E0F44` | `sw` | this sub-`1` |

So a field script decides, per scene, whether ambience emits at all. The
emitter and its spawn are in
[`field-ambient-fx.md`](field-ambient-fx.md#mechanism-4---the-ambient-particle-emitter).

Sub-`4`, sub-`B` and sub-`C` are 2-byte no-ops: the arm at `0x801df208` jumps
with `addiu s8,s8,2` in the delay slot to the dispatcher's default continue
(the inline `_DAT_8007b5f0 = uVar31` write stores back the value it just read).

### 0x4C nibble 0x38..0x3E - the camera-zone arms

With `[4C 38]`, `[4C 39]` and `[4C 3E]` a script loads or applies the field
camera's parameter block (`0x8007B607..0x8007B627`, see
[`encounter.md`](../formats/encounter.md#man-section-3-the-camera-region-table))
at the player's position. `[4C C4]` also loads the block. `[4C 3D]` is in the
same range but does not change the camera.
Arm addresses are from the nibble-3 jump table at `0x801CEEB8` in PROT `0897`:

| Op | Arm | Body | Width |
|---|---|---|---|
| `[4C 38]` | `0x801E1048` | `FUN_801DE3E0((X - 0x40) >> 7, (Z - 0x40) >> 7)` - query + load at the player's tile. | 2 |
| `[4C 39]` | `0x801E1078` | the same query, then `FUN_80019278(player)` into `player[+0x16]`, then falls into the `[4C 3E]` tail. | 2 |
| `[4C 3D]` | `0x801E10F8` | `FUN_800180EC` at the player's tile - the walk-region **attribute** refresh, not a camera load. | 2 |
| `[4C 3E]` | `0x801E10BC` | `FUN_801DB8EC(player)` snap + `FUN_801DAA50()` focus clamp. | 2 |

Between them sits `[4C 3A]` (arm `0x801E10DC`): the player's heading
`+0x26` takes the **arrival facing** `_DAT_80073EFC` (`lhu v0,0x3efc(v1)` /
`sh v0,0x26(a0)`). Every scene's entry script issues it once. A door's
op `0x3F` sets the word from its `dir` byte through the compass table at
`0x80073F04`, and the card load (`FUN_8003AEB0`, `0x8003B778`) and the
new-game seed zero it, so a card-loaded hero stands at retail heading `0`,
facing the default camera. The values are retail headings; the engine's
`render_26` holds each a half-turn round (`World::apply_arrival_facing`).

`[4C 3E]`'s table entry points **inside** `[4C 39]`'s arm, seventeen
instructions in: the snap arm is the query arm with its head cut off, and
`[4C 39]` falls through into it rather than branching.
`FUN_801DE3E0` is query-and-load in one: `FUN_801DBA20` picks the record
covering the tile, `FUN_801DBC20` splits it into the block, and a miss
installs the fixed zone-miss set. `[4C 3D]` shares only the tile arithmetic
with `[4C 38]`; it calls a different routine.

### Who else loads the block

Nothing re-queries on a bare tile crossing. `FUN_801DE3E0` has seven `jal`
sites disc-wide:

| Site | Caller |
|---|---|
| `0x801E1068` | `[4C 38]` |
| `0x801E109C` | `[4C 39]` (`[4C 3E]` is its tail and has no call of its own) |
| `0x801E2884` | `[4C C4]` |
| `0x801D1FF4` | the player **seat / warp** path, which runs the `[4C 39]` sequence in code (query, `FUN_80019278`, `FUN_801DB8EC`, `FUN_801DAA50`) |
| `0x801D2BCC` | its sibling |
| `0x8003B800` | SCUS field init |
| `0x801D182C` | the field **per-frame** controller `FUN_801D1344` - gated |

The per-frame site runs only while scratchpad flag bit `22`
(`_DAT_1F800394 & 0x400000`) is set; otherwise the frame only eases
(`FUN_801DB510`) and clamps (`FUN_801DAA50`). The bit is not in the per-mode
seed of the flag word (the seed copies a `u16`), so it starts clear on every
game-mode change and only a script raises it, with op `0x2E` / `0x2F` operand
`0x16`. Eight CDNAME scenes carry such a site, every one a `0x2E` SET:
`ropeway`, `station`, `tunnela`, `tunnelb`, `tunnelc`, `nilboa`, `nilboa2`,
`noaru` (PROT `208`, `228`, `236`, `273`, `310`, `638`, `648`, `717`).

The per-frame arm uses the **other** tile convention, `(coord + 0x40) >> 7`,
where the seat path and every arm above use `(coord - 0x40) >> 7` - one tile
apart on the same position.

The site sits behind the tick's `s3` gate as the ease does (`beqz s3` at
`0x801D17DC`): the lock the tick read before its pad step, so a player held by
a record re-queries nothing. The tick leads the frame, ahead of every record
slice, so the query reads the tile the walk and the settle left and its block -
the visible-tile window `0x1F8003E8..EB` with it - lands before the frame's
script ops. A breakpoint film of `nilboa` `P2[11]` (stores into
`FUN_801DBC20` logged with `ra`) shows it: on the vsync the probe seats the
player on the walk-on tile, `FUN_801DE3E0` (`ra` `0x801DE400`) loads that
tile's record and writes `[-20, -9, 14, 16]`; the record then moves and holds
the player and no load follows. The port latches the tile in the player's tick
(`World::requery_region_mask_per_frame`) and the camera loads it ahead of the
frame's events (`Camera::route_camera_events`).

### 0x4C nibble 0x70..0x7F - collision-grid rectangular wall paint

`[4C, 0x7s, col0, row0, col1, row1 (, mask)]`, handler `0x801e1c64`. Writes
the walkability grid at `_DAT_1f8003ec + 0x4000` - one byte per 128-unit
tile, **high nibble = 4 sub-cell wall bits** - the grid the locomotion
collision check `FUN_801cfe4c` reads.

The painted rectangle is `col ∈ [col0, col1+1)`, `row ∈ [row0+1, row1+2)` at
index `_DAT_1f8003ec + col + row*0x80 + 0x4000`. The **row** bounds carry an
extra `+1` the column bounds do not (`0x801e1cb4`: `addiu a2, v0, 1` for the
row start vs the raw `lbu` for the column start). Those are grid rows: the wall
probe reads a tile's wall bits from the grid row below it
([the `+2` Z bias](field-locomotion/collision.md#the-2-z-bias)), so the extra row
cancels out and the tiles blocked are rows `row0..=row1`.

| Sub `s` | Effect | Width |
|---|---|---|
| `0` | clear walls, `byte &= 0x0F` (walkable) | 6 (exits via `s8 += 6` at `0x801e1d24`) |
| `1` | block all, `byte \|= 0xF0` | 6 |
| `2` | clear mask bits, `byte &= ~(mask << 4)` | 7 |
| `3` | set mask bits, `byte \|= mask << 4` | 7 |

These deltas layer on top of the disc-streamed base grid (see
[`field-locomotion.md`](field-locomotion.md)); they ride the scene event
script and are commonly gated behind system-flag tests (story-conditional
terrain). The byte's low nibble is a separate floor-elevation tier; the
sibling `_DAT_1f8003ec + 0x8000` grid is a per-tile object/attribute map.

### 0x4C nibble 0x80..0x8F - large multi-purpose dispatcher

Sub-table at `0x801CEF48`, indexed by `op0 & 0xF` under a `sltiu` bound of
`0x10` (base pair at `0x801E1EAC`).

| Sub | Form | What it does |
|---|---|---|
| 0 | `[4C 80 count records...]` | Child-actor allocator (halt-acquire family) - [below](#4c-80-the-child-actor-allocator). |
| 1 | `[4C 81 r g b blend_lo blend_hi ticks_lo ticks_hi]` | Actor draw **tint** - [below](#4c-81-the-actor-tint). |
| 2 | `[4C 82 slot]` | **Full HP/MP restore of one party slot**: `hp_cur(+0x106) = hp_max(+0x104)`, `mp_cur(+0x10A) = mp_max(+0x108)` on the `0x414`-stride record. |
| 3 | `[4C 83 c0 r0 c1 r1 value]` | Rectangular tile fill - [below](#4c-83-rectangular-tile-fill). |
| 4 | `[4C 84 amplitude]` | **Screen-shake amplitude** - [below](#4c-84-screen-shake). |
| 5 / E / F | `[4C op0 p0 p1 p2]` | Halt-acquire on the resolved target; aimed at the player, a face-turn - [below](#4c-85--8e--8f-halt-acquire-and-the-player-face-turn). |
| 6 | `[4C 86 w0..w5 actor]` (15 bytes) | Installs the [reflection controller](#4c-86--4c-87-are-the-reflection-controllers-install-and-teardown). |
| 7 | `[4C 87]` | Retires every reflection controller. |
| 9 | `[4C 89 lo hi]` | `_DAT_80073F00 = i16`, the dialog pager's **automatic press** - [below](#4c-89-the-dialog-auto-press). |
| B | `[4C 8B spell skip:i16]` | "Does a present member know `spell`?": for each present member below character 3, the learned-spell list at record `+0x13C` (count) / `+0x13D` (ids) (`0x801E2320..0x801E23E4`). A hit takes the [relative skip](#the-relative-skip-exit), else PC += 5. |
| C | `[4C 8C skip:i16]` | `ctx[+0x68]` zero takes the [relative skip](#the-relative-skip-exit) (`pc + 4 + skip - 2`), non-zero advances 4 (`0x801E23EC`). `+0x68` is the actor's clip cursor (`FUN_800204F8`), so the test means "has its clip moved past frame 0"; the port reads it from the clip state of the prop or placement. |
| D | `[4C 8D char skill skip:i16]` | "Has character `char` learned art `skill`?": the displayed-skill list at record `+0x185` (count) / `+0x186` (ids) (`0x801E2404..0x801E2474`). A match takes the [relative skip](#the-relative-skip-exit) (`pc + 6 + skip - 2`); an empty list or no match advances 6 - there is no halt. `town0c`'s Tetsu (P1[4]) asks it before teaching an art. |

The slot in sub-2 is a literal operand, not "every active member". It is the
primitive every inn / rest / infirmary script is built on; there is no inn
opcode - the charge is a separate op-`0x4E` gate plus op-`0x3A` debit, so the
price is per-scene script data (see
[field-menu.md](field-menu.md#inn-stay-there-is-no-inn-screen)).

#### `4C 80`: the child-actor allocator

Halt-acquire with `which = 0x80`. `count` is the byte at `operand+1`; the
`count` variable-length child records that follow are walked with the
[`packet_length`](script-vm.md#helper-functions) rule (`FUN_8003CA38`: a byte
`<= 0x1E` ends a record, a byte with top nibble `0xC` consumes one extra).
The parent's PC walks past them (`addiu s8,s8,3`, then each record's length plus
one, `0x801E1F78..0x801E1FB8`); the records stay embedded in the bytecode and
become the spawned actors' own scripts. The retail allocator
(`overlay_world_map_801de840.txt:7080-7123`) allocates from pool `0x801f28a0`
and writes `actor[+0x90]` (bytecode start), `actor[+0x94]` (parent
back-pointer) and `actor[+0x54] = 0`. It does **not** write `+0x3C` / `+0x3E`
- only the [`4C D8`](#what-the-0x4c-0xd8-spawner-builds) spawner carries
explicit immediates.

The records a script hands it are text pages, and the child is the narration
roller `FUN_80037174`: the [crawl](cutscene/narration.md#inline-narration-format), on
whatever context the op runs on.

The plain form `4C 80 N` runs the crawl on the executing context, and only
talk records carry it: the three read-a-letter talks (`bylon` `P1[47]`,
Maya's unfinished letter; `dolk` `P1[27]`, Drake III's; `retock` `P1[33]`,
Bon Saryu's). Each dims the screen with op `0x34`, rolls the letter, waits on
`33 0A` (its own halt bit, which the roller clears as it retires the last
page), lifts the dim and closes with one more line. The talk runner opens the
roller at the op and parks the talk on that test while it scrolls
(`legaia_scene_formats::cutscene_text::crawl_at`). Disc-gated:
`engine-scene-host/tests/letter_crawl_talk_disc.rs`.

#### `4C 81`: the actor tint

`+0x74 = colour` (`FUN_8003CEB8`, 24-bit `0xBBGGRR`) and `+0x78 = blend`
outright when `ticks` is `0`; otherwise tweened through `FUN_8003C5F0` - only
the blend when `+0x78` was `0` (the colour is written first), the colour and
blend otherwise (`0x801E1FC4..0x801E2068`); a zero new blend skips the colour
tween. The two installs are ordinary slots of the property-ramp pool: the
ticker `FUN_80036D80` lands each on `end + (start - end) * remaining / total`
(truncated, the colour as kind 3's packed lanes, stored as a whole word with a
zero top byte), and `ticks` is the signed halfword `FUN_8003CE9C` reads, so a
`0x8000..` count lands at the first tick rather than tweening for minutes.
Both rules are `legaia_engine_field::object_tint::ramp_visit`, checked through
the real pool by `field_ctx::a_tint_lands_where_retail_tints_the_actor`. The
actor draw stages the pair as
the GTE far colour and `IR0` (`FUN_8001ADA4` -> `FUN_80043390`,
`0x8001B46C..0x8001B474`), so `00 00 00 / 0x1000` pushes the actor fully to
black - on an additive prim, invisible.

The arm runs on the actor `FUN_8003C83C` resolves, never on the caller's
record, and the disc aims it everywhere: `CC F8 81 ..` tints the player,
`CC <id> 81 ..` an NPC; it appears in every kingdom MAN and most towns.
Typical uses:

- A cutscene blacks an actor out at full blend and tweens the blend back to
  `0` to fade it in, or washes it red at a low blend.
- `chitei2`'s hologram panels (partition-0 records 19..27) black themselves
  out in their spawn prologue once flag `0x4C5` (the generator destroyed) is up.
- `rayman`'s sinking set pieces (`P0[5]` / `P0[8]` behind `0x1EB`, `P0[6]` /
  `P0[9]` behind `0x1FC`) run `CC <own id> 81 00 00 00 FF 0F 00 00` in their
  spawn section after parking at `+0x8E = -768`, so on every visit after the
  collapse, and in the frozen `rayman2`, they stand sunk and black. The op
  names the object's own id while its bind-time prologue runs; the actor
  exists by then (`FUN_8003A55C` allocates it first), so the resolver finds
  it.
- The kingdom MANs' partition-0 records tint the overworld landmarks they bind
  (map02's records 2.. go black at `0x800` or `0x1000` depending on a story
  flag; a retail map02 state holds records 2..28 at `0x800`).

The pair is one per actor, so a tint one script puts on is the tint another
takes off. `korb3`'s gate maze leans on it: a stone's touch body blacks out
the electric arc across its gate (`CC <arc> 81 00 00 00 00 10 10 00`), and
the band behind the gate fades it back in (`CC <arc> 81 00 00 00 00 00 08 00`)
as it shuts the gate. The port keeps a placed object's pair on its channel
context whichever runner steps the op (`World::set_object_tint`); held in one
store per runner, the band tweened a blend that was already `0` and the arc
stayed dark over a shut gate. `rugi` (`P1[0]` holds object 8 dark, `P2[71]`
fades it in) and `nilboa` (`P0[8]` / `P0[22]` darken themselves, the lever
`P0[6]` fades them in) are the same shape. Disc-gated:
`engine-session/tests/object_tint_one_store_disc.rs`.

#### `4C 83`: rectangular tile fill

Walks the inclusive rectangle `[col_start..=col_end] × [row_start..=row_end]`
(X inner, Z outer), calling `FUN_801D5630(2, col, row)` per tile - `li a0,0x2`
in the delay slots at `0x801E20CC` / `0x801E2110`, so the lookup is the
**kind-2 elevation-override** table, primary block then fallback. On a hit it
writes `rec[+0x3] = 0; rec[+0x2] = value`: the record's whole-tile step becomes
`value` and every sub-cell step clears
([floor height](field-locomotion/collision-grid.md#floor-height-two-models)). A tile without a
record is left alone. The loop exits on `j 0x801e3624` with `addiu s8,s8,7` in
its delay slot (`0x801E212C`) and writes nothing else.

The op is a moving floor. `vozz` and `rikuroa` pair it with a `4C 7x` wall
paint over the same span, raising or dropping a stretch of floor and re-walling
it in one beat. Port: `World::fill_elevation_rect`.

#### `4C 84`: screen shake

The whole arm is five instructions at `0x801E2134` (jump-table slot
`0x801CEF58`): `addiu s8,s8,0x3` / `lbu v1,0x1(s6)` / `lui v0,0x8008` /
`j 0x801e3624` / `_sw v1,-0x49d0(v0)` - `_DAT_8007B630 = operand`,
zero-extended. That global is the only input to the LCG camera jitter
`FUN_801D9D30` (`0` = no shake, `1..=0x15` widens the sample window) and this
opcode is its only non-zero writer, so the field script is the sole source of
camera shake. The scene reset `FUN_8003A024` zeroes it on every load
(`0x8003A07C`): a shake left running ends at the door.

#### `4C 85` / `8E` / `8F`: halt-acquire and the player face-turn

The standard halt-acquire on the resolved cross-context target. The arm
(`0x801E2148..0x801E21DC`) stores the op's own address into the target's
`+0x94`, zeroes its `+0x54` and raises its `0x400`, then advances the caller
by five (`li s7,5` at `0x801E21B8`). Those bytes are the walk kernel's `0x4C`
FaceTarget leg (`FUN_8003774C`, [motion-vm.md](motion-vm.md)), which the
target's actor tick runs while `0x400` is up: the target turns toward actor
bind `<id>` (`0xF8` = the player) over the `u16` frame budget, a budget of
zero snapping at once, and the leg's terminal frame clears the target's halt
(`0x80038004`). So the op is not a freeze: every actor a cutscene record
acquires this way turns to face someone.

Aimed at an NPC or a party placement, the caller runs on while the actor
turns, and the record's next cross-context op on that actor waits for the
turn (the halted-target refusal). Cutscene records issue over a thousand of
these on NPCs and as many again on the Noa / Gala placements - "Noa turns to
Vahn" is `CC <noa> 85 <budget> F8`. The port arms the leg as
`CutsceneTimeline::npc_faces`.

The leg runs on the turner's own node of the actor list `FUN_8002519C` walks,
and reads the bind's live `+0x14` / `+0x18`, so a bind that walks in the same
frame is read where it stood after its own node's last visit: this frame's
step when the bind ticks ahead of the turner, last frame's when it ticks
behind. A seat op relinks its placement to the list's tail
([motion-vm](motion-vm.md#the-draws-are-the-worlds-stream)). `tunnelc`
`P2[14]` seats flat 15 (`A3 0F 17 32`), walks it (`B7 0F 00 81`) and turns
flat 16 onto it (`CC 10 85 12 00 0F`): flat 16 ticks first and its turn lands
on `0x2D2`, where the walker's new position each frame overshot to `0x25D`.

A bind a scripted arc carries is read after the frame's arc step. The arc
helper `FUN_801D5C08` is a list-`0` node (`FUN_801D25EC` links the pair with
`_DAT_8007C34C`) and the placements tick on `_DAT_8007C354` behind it, so the
helper has written the bind's `+0x14` / `+0x18` by the time the turner's leg
runs. `edson` `P2[0]` turns flat `8` onto flat `13` over 150 frames
(`CC 08 85 96 00 0D`) while flat `13` drops from tile `(19, 56)` to `(11, 62)`
on a 162-frame arc (`C3 0D 0A ..`, cursor step `0x1000 / 162 = 25` a frame):
the terminal snap reads the arc `75` game frames in and both credits states
hold `0x4FD`. The port steps a timeline's legs ahead of its arc walk, so the
leg reads the bind where that walk is about to put it
(`World::arced_seat_after_walk`) and lands on `0x4FC`; read a step behind it
landed on `0x4F9`.
The port steps a record's compass walks and face-at legs together in list
order (`World::actor_list_key`, `FieldNpcState::tail_relinks`).

The same rule holds for every way a bind moves, and for the record's own
ops. On one game frame the record's node runs first, then the player's, then
the placements' in list order; each placement's visit (`FUN_8003BC08`) runs
the walk kernel on its halt and then its scripted-motion stream
(`FUN_80038158`). So a turner reads:

- a bind that walks to a tile (`C7 <id>`) or on its stream, ahead of it in
  the list, after this frame's step. `kor5` `P2[3]` walks flat 14
  (`C7 0E 9E 5D 33`) and turns flat 23 onto it (`CC 17 85 14 00 0E`);
  retail's turn lands on `0x7AF`, the bearing to the walker's seat of that
  frame. The port steps the face-at legs ahead of the walk-to-tile legs and
  the streams, so it repeats such a step once they have run
  (`World::aim_face_legs_after_streams`).
- a bind whose compass walk the record armed this frame, behind it in the
  list, before the walk's first step. `taiku` `P2[24]` walks flat 39
  (`C1 27 04 41`) and turns flat 38 onto it (`CC 26 85 13 00 27`).
- the player after a walk the record armed on him this frame has taken its
  first step. `bubu2` `P2[2]` turns flats 23 and 24 onto the player and then
  walks him (`C1 F8 03 42`); on that frame both turns step toward his new
  seat.

The `0x47` arm writes no position: it seats the op on `+0x94`, zeroes `+0x54`
and raises `0x400` (`0x801DF00C..0x801DF044`). The walker stands where it was
until the kernel's first step, and a turner armed in the same slice aims
there, not at the tile.

A placement's own spawn section can aim the cross-context form at itself.
`kor3` `P1[11]` (flat 20) runs `CC 14 85 00 00 13` and `P1[6]` (flat 15)
`CC 0F 85 00 00 10` in the load-frame slice: each halts its own context,
and the walk kernel's first visit snaps it toward the placement beside it
and drops the `0x400`. `kor3_field_route_walk` holds flat 20 at `0x52E` and
flat 15 at `0xAD2` (the raw `+0x26` of flat 20 reads `0x152E`: the leg adds
its arc unwrapped). The port arms the leg from the pre-run
(`World::pre_run_field_channel_prologues`) whether the target byte names
another context or the executing one, and the landing clears the channel's
halt (`World::tick_field_npc_face_legs`).

Aimed at the player (`CC F8 85|8E|8F <lo> <hi> <id>`) the arm also raises the
caller's own `0x400` (`0x801E21B4..0x801E21CC`), and the leg's terminal frame
clears both, and the caller's `+0x54` with them (`0x80038004` / `0x80038020..
0x80038028`). The caller still runs on: the halted-target test sits on the
extended-op path (`0x801DE88C` branches a plain op past it), so only an op
aimed at the player, or at the caller by its own id, waits for the turn. A
`4A` wait under the turn counts, and the terminal frame zeroes what it had:
`town01`'s Tetsu record runs `CC F8 85 0C 00 <id>` then `CC 46 85 ..` and
`4A 0C 00` on one frame, and the wait ends with the 12-vsync turn. `jouine`
`P2[5]` turns Vahn toward Cort this way before the evolved-Cort fight.

#### `4C 89`: the dialog auto-press

While `_DAT_80073F00` is positive, each `0x19` call of `FUN_801D84D0`
subtracts the frame step, and the call that reaches zero clears it and presses
confirm (`0x801D8F4C..0x801D8F88`). While it counts, the pager zeroes the
pad word on entry in every state (`0x801D8600..0x801D8614`), so the player can
neither hurry the typing, turn the page nor move a picker until the automatic
press lands (`legaia_engine_dialog::dialog::pager_reads_pad`). This op is its
only writer, at 37 sites in 12 scenes; it advances by 4.

#### `4C 86` / `4C 87` are the reflection controller's install and teardown

`4C 86` makes the executing script's actor the **mirror image** of an actor it
names; `4C 87` stops every mirror.

```text
4C 86  w0 w1 w2 w3 w4 w5 (6 x s16)  actor_id      15 bytes
```

The `4C 86` arm at `0x801E21E0` reads the **last** operand byte
(`lbu a0,0xd(s6)`) as a cross-context actor id and resolves it through
`FUN_8003C83C`. An unresolved id returns early with the PC already advanced
(the `addiu s8,s8,0xf` sits in that call's delay slot). On a hit it decodes
the six `s16` at operand `+1..+0xB` through `FUN_8003CE9C` and calls
`FUN_801E573C(executing_ctx, resolved_actor, w0..w5)`.

That spawner allocates from the descriptor at `0x801F2948` (handler word
`0x801E5154`, the reflection tick) and writes `+0x90 = executing ctx`,
`+0x94 = resolved actor`, `+0x54 = 0` and the six halfwords into
`+0x80..+0x8A` - the controller's mirror line plus tracking rect, not a
transform for the named actor.

The tick decides direction: `FUN_801E5154` reads `+0x94` (`lhu 0x14(a2)`,
`lhu 0x5c(a2)`, the tile test) and writes `+0x90` (`sw 0x10(a3)`,
`sh 0x14(a3)`, `sh 0x26(a3)`). So the **named** actor is the source and the
executing script's own context is the destination. While the source stands
inside the rect the destination is written to `(x, y, 2*zz - z)` facing
`-0x800 - a`; outside it, the image stays put. The rect test quantises with
`(v + 0x40) >> 7`, half a tile the other way from the walk-on trigger compare.

Inside the rect the tick also copies the source's **clip** before the pose,
when both actors' model words `+0x64` agree (`0x801E5204..0x801E5250`): the
party-bank bit `+0x10 & 0x01000000`, the clip id `+0x5C`, the rate `+0x6A`
and the cursor `+0x68`. This is what makes the image walk, run and stand with
the player: every image record re-stages itself to the party model its source
spawns with before it installs the pair (`4C 50 F0` / `F1` / `F2`, then
`31 18` and its idle clip `22 02` / `22 09` / `22 10`), so the gate passes. A
capture of the `conc2` tick on a pad walk
(`scripts/pcsx-redux/autorun_w6c_spoke_walk.lua`, `LEGAIA_MIRROR=1`) reads the
player's and the image's `+0x64` both `0`, and at every tick entry the image
carries the player's `+0x5C`, `+0x68`, `+0x6A` and bank bit through idle (`2`),
run (`3`) and walk (`1`). The image's own clip tick restarts a newly copied
id at frame `0` (`+0x5C != +0x5E`), so a clip switch shows on the image one
tick late. The port copies the same words onto the image's world-owned clip
cursor (`World::tick_reflection_controllers`); a new id is cued for both
hosts' clip re-target. Disc-gated:
`engine-scene-host/tests/field_reflection_anim_concnow_disc.rs`.

`4C 87`'s arm at `0x801E2284` loads the same handler VA and actor list
`_DAT_8007C34C` and tail-jumps to the shared exit `0x801E2DC4`
(`jal 0x8003CF40`, `addiu s8,s8,2` in the delay slot). `FUN_8003CF40`
**retires** every node with that handler. `4C 9F` (arm `0x801E2548`) is the
same five instructions against `0x801DA930` and the same exit. Neither op
parks: the advance has already run before the call is entered.

On the disc:

- Four scenes issue `4C 86`, ten sites: `concnow`, `conc2`, `urudre2`, `opurud`.
  No scene issues `4C 87`; controllers drop on the scene boundary.
- All ten take `w0 = 0` (no X mirror) and put the Z plane one or two tiles past
  the rect's own `max_tile_z`, so the image stands beyond the far wall.
  `concnow` `p1[1]` is `w = (0, 0x37A0, 30, 90, 38, 110)` against `0xF8`, the
  player; its `p1[4]` and `p1[5]` name two further actors.
- **Every one is installed at scene entry, not on a talk.** Each sits in its
  record's spawn prologue - after the leading `0x25`, before the first `0x21`
  park where the `(Silence)`-style talk loop begins - so addressing the image
  only replays its line.

### 0x4C nibble 0xC0..0xCF - small per-actor / per-scene writes

| Sub | Form | What it does |
|---|---|---|
| 0 | `[4C C0]` | [Clip-phase randomiser](#4c-c0-seats-the-clip-at-a-random-phase): with a move on `+0x5C`, bind it (`FUN_800204F8`) and set the cursor to a random frame. |
| 1 | `[4C C1]` | **Fog-region enable reset** - [below](#4c-c1-fog-region-enable-reset). PC += 2. |
| 3 | `[4C C3]` | Script-table teleport + spawn-section re-run - [below](#4c-c3-script-table-teleport). |
| 4 | `[4C C4 x z]` | Camera-zone query at an explicit tile: arm `0x801E2878`, `FUN_801DE3E0(x & 0x7F, z & 0x7F)`. Uses the camera of a region in which the player is not standing. |
| 5 / 6 | `[4C C5\|C6 lo hi]` | Wait on system flag `lo hi` (`FUN_8003CE64`, the `0x7x` test): sub-5 waits until it is set (`0x801E2894` -> `0x801E2A10`), sub-6 until it is clear (`0x801E28B0` / `0x801E28C4`); then PC += 4. The shipped waits are on `0x0A`, `0x0B`, `0x556` and `0x557`, each changed by a move-VM part in the scene's stager table (`2F 1C` / `2F 1D`) - see [below](#the-system-flag-waits). |
| 7 | `[4C C7 char art]` | **Teach a Hyper Art** (arm `0x801E28D4`): `FUN_800402F4(char + 0x0B, art, 0, 0)`, the arts-book case of the applier, inserting `art` into roster slot `char`'s displayed-skill list. PC += 4. Every script that uses it passes `char` 0..2 - the masters (`town0c`'s Tetsu behind a `4C 8D` test, `geremi`, `son`, `kor5`, ...) and Drake Castle's book (`dolk2`) - and follows it with the [`49 09` notice](script-vm/overlay-0897.md#sub-op-9-the-art-learned-notice). Port: `World::teach_hyper_art`. |
| 9 | `[4C C9]` | PC += 2 unless `_DAT_8007BAB8 != _DAT_8007BA9C`, then halts. |
| A / B / C | `[4C CN slot lo hi]` | Slot-table set / add / subtract - [below](#4c-ca--cb--cc-script-counters). |
| D | `[4C CD]` | [Camera-glide wait](#4c-cd-waits-for-the-camera-glide). |
| E | `[4C CE value]` | **Player clip override** (`0x801E2A20..0x801E2A30`): `_DAT_8007B6AC = value`, pointing a party-flagged player's walk, idle and run at scene-bank records `base + value - 1`. Scene entry zeroes it; used by `jagaroom`, `urudre1` ([`field-locomotion/clip-base-settle.md`](field-locomotion/clip-base-settle.md)). |
| F | `[4C CF x z]` | [Script camera-focus override](#4c-cf-is-the-script-camera-focus-override). |

#### `4C C1`: fog-region enable reset

Walks `_DAT_80073ED8[..count]` (stride `0xB`) - the MAN section-4 fog-region
table the ambient particle spawner searches
([field-ambient-fx](field-ambient-fx.md#mechanism-4---the-ambient-particle-emitter))
- tests each record's 16-bit story-flag index at `+9..+10` through
`FUN_8003CE64`, and writes `record[0] = flag set ? 0 : 1`
(`0x801E2674..0x801E26EC`). Most scene entry scripts carry it, so a region's
fog goes out for good once its beat's flag is up: retail's `retock` inn holds
every region off under `0x51C` with the gate raised and the pool empty.

#### `4C C3`: script-table teleport

Resolves `func_0x8003C8F0(field_50, 0)` and writes `world_x/z` with the
tile-centre formula `b * 0x80 + 0x40`. It also rebases the context's script
offset `+0x9E` onto the byte after the placement header - a placement's first
opcode (`0x801E2798..0x801E27A4`) - and when that byte is `0x25` runs the record inline through `FUN_8003CF7C`
(`0x801E2800..0x801E2820`) - the same op-until-`0x21` slice the scene-entry
install gives a placement, so the spawn section's story-flag dispatch runs
again (a seat op seats that actor, never the player).

- `nilboa` `P2[17]`'s Fire Ravine arm (and `P2[27]`, the walk-on band at the
  boulder room's mouths) sends the two boulders (`P1[13]` / `P1[14]`) home with
  `CC 27 C3` / `CC 28 C3`; their spawn sections, finding `0x457` set, move them
  straight back to where they were pushed.
- `rayman` `P2[17]` re-seats the whole village cast after each quake beat, so
  the gate guard (`P1[18]`) returns beside the `tunnelb` door and, once `0x1FC`
  is up, steps aside to `(13, 44)`; that last re-seat is spawned by `P2[19]`'s
  closing `44 7A`.

A walk (`37`, `41`) or a budgeted turn (`38`) in the section does not end the slice. The op seats itself
on the actor and hands back the PC behind it (`0x801DEE90..0x801DEF1C`), so the ops after it still run,
and the walk starts on the actor's next tick. `town0b` `P1[41]`'s section ends on `41 00 01` and leaves
its actor walking.

A seat op the re-run meets binds its clip as it does on a live channel: the
`4C 51` arm stores `+0x5E = -2`, writes byte `+4` into `+0x5C` and calls
`FUN_800204F8` (`0x801E1A8C..0x801E1AB4`), so whatever the actor was playing
gives way. `rayman` `P2[7]` leaves Debora (`P1[13]`) and the man who catches
her (`P1[12]`) on their run clips (`A2 1A 2F`, `A2 19 21`); `P2[17]`'s
`CC 1A C3` / `CC 19 C3` re-run their sections, whose `4C 51 23 0A 06 30` /
`4C 51 1F 06 00 1F` stand them in their idles. The scene-entry install's own
pre-run leaves the bind to the hosts' header clip; a re-seat mid-scene
cannot, or the two run on the spot for the rest of the visit
(`engine-scene-host/tests/rayman_bridge_collapse_disc.rs`).

A section can also turn its actor, and the re-run arms that turn:
`bubu1` `P1[2]` and `P1[3]`, a couple who look at each other, open on
`CC 19 85 00 00 1A` / `CC 1A 85 00 00 19`, and the shop records send both back
to their spot with `CC 19 C3` / `CC 1A C3`. The turn lands on the actor's next
tick, once the seat is written.

The arm's last store is `sb zero,0x8b(s5)` (`0x801E2874`), the low byte of the
actor's ambient-stream wait cursor; the two seat ops do the same
(`0x801DECC0` for `0x23`, `0x801E1A80` for `4C 51`). A wanderer that is
re-seated therefore starts the wait it was standing in over again
(`World::restart_ambient_wait`).

The header read does not follow the record's partition. `FUN_8003D0BC`
skips the `[u8 N][N*2]` name field and the arm takes the next four bytes as
`[model, anim, bx, bz]`, rebasing `+0x9E` to the byte after them
(`0x801E2700..0x801E27A4`). That is the partition-1 placement header. A
partition-0 object record has a single attribute byte there
(`FUN_8003A55C` seats `+0x9E` at `1 + N*2 + 1`), so on an object context the
anim is the record's first opcode, the tile is the two bytes after it, and
`+0x9E` lands three bytes into the script, which is not `0x25`, so nothing
re-runs:

- `nilboa` `P2[11]` raises `0x455` / `0x456` and then sends the six ravine
  objects home (`CC 05 C3`, `CC 00 C3` .. `CC 04 C3`). Every one of those
  records opens `25 74 56 05` (the `0x456` test), so all six land on tile
  `(0x74, 0x56)`, off the walkable map: the ice gate `P0[4]` leaves the way
  west to Koru on the frame the beat sets the flag, rather than through its
  own spawn section's `23 7F 7F`.

#### `4C CA` / `CB` / `CC`: script counters

5-byte writes on the u16 array at `0x801C6460`: sub-A sets, sub-B adds, sub-C
subtracts; B/C substitute the per-frame tick `_DAT_1F800393` when the literal
is `0xFFFF`. The read side is op `0x4E` sub-ops 5..8 (`slot = sub - 5`;
[script-vm.md](script-vm.md) op table). Nothing else writes or clears the
table, so it survives scene loads.

Uses: cave01's interact counter gating the `0x15D` beat-key spawn, and
`tunnelc`'s hammer tremor - while system flag `0x360` is set, the scene-entry
loop adds the frame tick to slot `1`, raises the shake (`4C 84 02`) on counts
`1..=10`, drops it on `11..=30` and wraps by `-30`; Xain's script starts it at
`30` and stops it by writing `80`, which the loop's `79 < slot` exit turns
into a flag clear.

#### `4C CD` waits for the camera glide

The arm at `0x801E29E0` advances the PC by 2, then looks up the first node on
actor list 0 (`_DAT_8007C34C`) whose tick word is the cutscene camera mover
`FUN_801DC0BC` (`FUN_8003CF04`). No mover, or one whose `+0x10 & 0x8` dead
bit is up, returns the advanced PC (`0x801E29FC` / `0x801E2A10`); a live one
takes the restore-PC exit (`j 0x801DEE50` / `move s8,s4`), so the op re-runs
next frame. The mover raises its dead bit the frame its progress `+0x9C`
reaches the duration `+0x9E` (`0x801DD238..0x801DD260`), so an op-`0x45`
glide followed by `4C CD` holds the script until the shot has landed.
`town01`'s opening parks on it after each establishing glide; `jouine`
`P2[16]` after a 2200-frame pan. Retail allocates the mover inside op `0x45`,
so a `4C CD` later in the same slice already sees it.

#### `4C CF` is the script camera-focus override

The arm at `0x801E2A34` zeroes two halfwords, then rewrites each from its own
operand byte: `0xFF` takes the subject actor's live coordinate (`+0x14` for X
at `0x801E2A54`, `+0x18` for Z at `0x801E2A8C`), `0` leaves it cleared, any
other byte is the tile centre `(b << 7) + 0x40`. PC += 4 through the `+4`
epilogue at `0x801E3620`.

The destinations are `_DAT_8007B628` (X) and `_DAT_8007B62A` (Z). The focus
clamp `FUN_801DAA50` tests each halfword and, when non-zero, stores its
**negation** into the field camera's focus point - `0x80089118` for X at
`0x801DAB68`, `0x80089120` for Z at `0x801DAB84`, the words the field view
builder feeds the MVMVA as translation. So the op moves the camera's look-at
target, and a zero halfword means "no override", which is why both are
cleared first. All eight references to the pair are in the field overlay: the
two `lh` reads in the clamp and the six stores of this arm.

Only `uru` (PROT 0435) uses it: 46 coherent occurrences beside `0x45 C0`
camera applies and `CamCfg` writes - one scene's hand-framed shots. Its entry
record `P1[0]` opens with `4C CF 00 00`, and the bridge regions of the same
record's per-frame bounding-box chain pin the X focus on one tile column
(`4C CF 6F 00`, `0B`, `51`) or release it; the cutscene records use the
cross-context `CC F8 CF` form, whose `0xFF` byte snapshots the player's
coordinate once. Nothing clears the pair on a scene change, and no door
needs it to: the two walk-on exits that sit inside a bridge box, `P2[29]` to
`urudre1` and `P2[33]` to `urudre2`, each run `4C CF 00 00` before their
`0x3F`, which a capture walked onto `P2[29]`'s band shows live. The port
keeps the pair on `CameraRig::script_focus`, which both `clamp_focus` callers
read.

#### `4C C0` seats the clip at a random phase

The arm at `0x801E260C` is not a cancel. It reads the actor's move id
`+0x5C`; when it is positive it calls the move-table consumer `FUN_800204F8`
(which binds the clip that id names when it differs from the playing `+0x5E`,
zeroing `+0x68`), draws one BIOS `rand()` (`FUN_80056798`), and stores
`(rand() % frames) << 4` into the frame cursor `+0x68`, `frames` being the
bound clip's halfword `+2` (`0x801E2624..0x801E2670`). PC += 2.

Its shape on the disc is a `CC <t> 51 .. <move>` seat followed by
`CC <t> C0`: `town0d`'s `P2[31]`, the village gathered round Songi, issues the
op 41 times over sixteen placements and the player, so no two villagers run
their loop in lockstep. The port
takes the draw at the op and seats it when the cue's clip binds
(`World::randomize_npc_clip_phase`), since its clip binds when the cue drains
rather than inside the op.

### 0x4C nibble 0xD0..0xDF - party state + inverted-Y mirror cluster

Jump table at `0x801CEFC8`.

| Sub | Form | What it does |
|---|---|---|
| 0 | `[4C D0 x_lo x_hi y_lo y_hi]` | Press-a-button prompt (`0x801E2AE4`): a new press (`_DAT_8007B874`) of confirm or cancel (`_DAT_800846D0 \| _DAT_800846D4`) advances 6; otherwise `FUN_8002B994(1, 1, x, y)` draws the selection cursor and the entry PC is restored. `town0c`'s lessons, `balden`, `jou`. |
| 1 | `[4C D1 skip:i16]` | Tests `FUN_8003CF04(_DAT_8007C34C, FUN_801DC0BC)` (`0x801E2B3C`): a live camera mover takes the [relative skip](#the-relative-skip-exit) `pc + 4 + skip - 2`; no mover, or a dead one, advances 4. No shipped script issues it. |
| 2 | `[4C D2 channel]` | Resolve the channel via `FUN_8003C83C`; if there is no such actor, spawn the placement through `FUN_8003A1E4` inside the `*(_DAT_801C6EA4) + 8` bracket. PC += 3 (arm `0x801E2B7C`). |
| 3 | 14 bytes | `SCHEDULE_TIMED_FLAGS` - [below](#4c-d3-the-timed-flag-scheduler). |
| 4 / 5 | `[4C D4\|D5 x_lo x_hi y_lo y_hi]` | [VRAM STP-bit set / clear](#0x4c-nibble-d-sub-4--sub-5---vram-stp-bit-setclear). |
| 6 | `[4C D6 b1]` | `ctx.field_74`: `b1 == 4` clears the top bit only, else sets `0x80000000` and shifts `b1` into the top byte - the draw's primitive flags, semi-transparency in ABR `b1` ([below](#4c-d6-the-draws-primitive-flags)). PC += 3 (arm `0x801E2D64`). |
| 7 | `[4C D7]` | Retire every cutscene camera mover `FUN_801DC0BC` on actor list 0 via `FUN_8003CF40`; PC += 2 (arm `0x801E2DB4`). |
| 8 | 9 bytes | Synchronous morph-actor spawn - [below](#what-the-0x4c-0xd8-spawner-builds). |
| 9 | `[4C D9 v:i16]` | Hold the actor's height: `+0x10 \|= 0x20000000`, `+0x8E = v` (`9999` takes the live `-(+0x16)`), `+0x16 = -v`; PC += 4 (`0x801E2E28..0x801E2E6C`). |
| A | `[4C DA]` | Release the height: clear `0x20000000` and snap `+0x16` to the floor sample `FUN_80019278`; PC += 2 (`0x801E2E70..0x801E2E94`). |
| B | 13 bytes | Calls `FUN_801E57F0(operand)`, then PC += 13 (`LAB_801E2EA0`). |
| C / E | `[4C DC\|DE needle skip:i16]` (5 bytes) | "Does the party hold `needle`?" Sub-C searches the bag's active window (`FUN_80042EE0`), then the eight equipment bytes (`+0x196..+0x19D`) of each present member's record; sub-E reads the equipment alone. A hit takes the [relative skip](#the-relative-skip-exit) `pc + 5 + skip - 2`, a miss advances 5. |

#### `4C D2` / `4C D6` / `4C D7` advance in retail

All three advance: sub-2 and sub-6 exit through `0x801E00B8`
(`addiu s8,s8,0x3`), sub-7 through its own `addiu s8,s8,0x2`. `rugi` runs
`4C D2 0F .. 4C D2 16` back to back. A VM that halts on them holds a
cross-context `CC <ch> D6 <b1>` record forever.

A context's retire bit is what makes `4C D2` do anything: `31 03` on itself or
`B1 <id> 03` on another raises `+0x10 & 8`, `FUN_8002519C` stops walking the
node, and `FUN_8003C83C` then answers nothing for its id. The disc spends it on
story gates in spawn sections (`cave01` P1[3]), on the pickup itself (`cave01`
P1[9], after `39 A3` and `50 74`), and in paired records: `balden` `P2[18]`
retires ten placements and `P2[19]` re-seats them with `4C D2`, spawn section
included. A cross-context op at an absent id holds its PC in retail
(`0x801DE8C4` exits with `s8` unmoved); the port skips it by width, because a
modal timeline has no parallel context to wait on.

`ropeway` P1[44], the Cursed Book, is a talk that never ends for this reason:
its `B7 0F 87 02` at PC `0x20D` turns object `0x0F`, and nothing in the scene
spawns that object. A probe that stood the player beside the book and pressed
Cross read the same PC for over two thousand vsyncs. The port skips the op,
so its talk ends.

Port: `World::sweep_field_channel_lifetimes`, called from both field tick arms.
A retired placement parks in the hide box and leaves the channel set;
`crates/engine-scene-host/tests/field_placement_retire_disc.rs` runs both paths
through `SceneHost::tick`.

#### `4C D6`: the draw's primitive flags

The actor draw passes the whole `+0x74` word to the prim dispatcher
`FUN_80043390` (`lw a1,0x74(s0)` at `0x8001B46C`). Its low 24 bits are the
depth cue's far colour; its top byte is ORed into every packet the dispatcher
builds - bit 31 into the command's semi-transparency bit, bits 24..=25 into
each textured packet's texpage ABR ([`renderer-port/psx-rendering.md`](renderer-port/psx-rendering.md#semi-transparency)).
A non-zero top byte also engages the cue with `IR0 = +0x78 | 1`
(`0x800433C0..0x800433CC`), which at a zero `+0x78` is the identity.

`chitei2` is the only carrier. Its walk-on records bracket two corridors: `P2[0]`
(tiles `(101, 110..112)`, `(105, 94..95)` and siblings) runs `CC <ch> D6 03` over
the pillar objects `P0[5..11]` standing between the camera and the corridor,
and `P2[1]`, one tile further out on each side, runs `D6 04`; `P2[9]` / `P2[10]`
do the same for `P0[5, 6, 12, 13, 16]`. Inside, the pillars draw ABR 3
(`B + F/4`), so the party shows through them. The retail state
`chitei2_corridor_pillars_lit` holds it ([retail-compare](../tooling/retail-compare.md#the-seeding-model)),
and `World::object_draw_tints` hands the word to both hosts.

#### `4C D3`: the timed-flag scheduler

```text
4C D3  expiry_flag:u16  below_flag:u16  duration:u32  threshold:u32
```

Writes `_DAT_800845C0 = (expiry << 16) | below`, the duration into
`_DAT_800845B8` / `_DAT_800845A0`, the threshold into `_DAT_800845BC`, and
snapshots the clock (`_DAT_80073ED4 = _DAT_80084570`); PC += 0xE. Installer
at `~0x801E2C08` (0897 file `+0x143F0`). The per-tick consumer `FUN_801d2ebc`
decrements by the clock delta, calls `FUN_8003CE08(expiry & 0xFFF)` and
disarms on expiry, and `FUN_8003CE08(below & 0xFFF)` when under the threshold
(`0x88888889` magic divide for the seconds display). The slots live in the
persisted `0x80084140` save block (remaining `+0x460`, duration `+0x478`,
threshold `+0x47C`, flag pair `+0x480`). Retail uses: `chitei2`'s
collapsing-dungeon escape timer (flag `0x4C7`, duration 2400, threshold 910),
with disarm records in `chitei2` / `map03`; and the Floating Castle escape,
armed by `taiku` `P2[29]` at `+0x1533` with expiry flag `0x396`, below flag
`0x15`, duration 21600 and threshold 3600, and stopped by `taiku` `P2[16]` with
a zero duration. The stop does not clear the below flag, and flag `0x15` heads
the encounter condition lists of `deroa` and `chitei2`
([`field-oddities.md`](../reference/glitches/field-oddities.md#no-encounters-in-jettes-absolute-fortress)).
MAIN INIT takes `0x4B0` ticks off a running clock on every warp return to the
field - from a battle, a minigame or an FMV resume, the `_DAT_8007B8B8 == 2`
arm (`0x8003B62C..0x8003B648`); a cold entry through a door pays nothing - and
a card load restores it to the full duration (`0x8003B96C..0x8003B98C`). Port:
`EscapeTimer::field_return_penalty`, called on the battle and minigame returns
and on the FMV resume arm (`SceneHost::apply_pending_fmv_handoff`). The save
carries the four words (an `LGSF` file in its `LGXH` block, a card block at its
own offsets), and a load seats them through `World::install_loaded_escape_clock`,
which restarts an armed clock from its duration and respawns its HUD
(`EscapeTimer::card_load_restart`). Expiry zeroes the duration word
(`0x801D2F5C`), so a clock that ran out does not come back on a load.
`chitei2` carries a save point (op `49 01`), so a save inside its countdown is
reachable.

The remaining time is on screen while the clock runs. The tick is the handler
of an actor `FUN_801D596C` spawns at `(0xC0, 0x10)`, and it ends by drawing
`M'SS"hh` in the menu numerals over a blue plate (`0x801D30B4..0x801D3190`):
the minutes blank-padded, seconds and hundredths zero-padded, separator glyphs
`0xA` and `0xB`, and window style `1` round the `0x50` x `0xC` rect at
`x + 0x18`. The ink is white at `0x708` vsyncs or more, gold below, red at
zero. A pass that does not drain the clock does not draw it either, so it goes
away under a conversation or a warp. The party readout `FUN_801D0D38` looks
the same actor up by its handler (`FUN_8003CF04`, `0x801D0F28..0x801D0F58`)
and takes its low row while it lives. Port:
`engine-screens::field_screens::countdown_clock_draws`, on both hosts.

### 0x4C nibble-D sub-4 / sub-5 - VRAM STP-bit set/clear

6-byte `[4C, 0xD4|0xD5, x_lo, x_hi, y_lo, y_hi]`: a `(vram_x, vram_y)` origin
with a hard-coded `16 x 1` rect. The arm (dump lines 7621-7666) runs:

```c
DrawSync(0);
StoreImage(rect, buf16);   // FUN_8005842c - read 16 u16 pixels from VRAM
DrawSync(0);
for (i = 0; i < 16; i++) {
    if (sub_4) {           // op 0xD4: set STP on non-zero pixels
        if (buf16[i] != 0)      buf16[i] |= 0x8000;
    } else {               // op 0xD5: clear STP unless already STP-only
        if (buf16[i] != 0x8000) buf16[i] &= 0x7FFF;
    }
}
LoadImage(rect, buf16);    // FUN_800583c8 - write 16 u16 pixels back
return iVar47 + 6;
```

`FUN_8005842c` / `FUN_800583c8` / `FUN_80058104` carry the strings
`s_StoreImage` / `s_LoadImage` / `s_DrawSync`; the buffer is on the
dispatcher's stack, pixels read at runtime.

The bit matters for CLUT rows a CLUT-cell HSV cycler later darkens: the cycler
keeps each word's STP bit and maps zero to zero, so an entry taken to black
reads `0x8000` (opaque black) only if this op marked it first, and `0x0000`
(transparent) otherwise. `teien` `P1[0]`, behind flag `0x1C9`, runs `4C D4`
over every CLUT of rows 505..507 and then installs the dusk cycler
(`34 30 06`, H/S/V adds `-8 / -80 / -48` on those rows); unmarked, the hedge
texels behind the darkest entries go transparent and the clear colour shows
through.

### What the `0x4C 0xD8` spawner builds

```text
4C D8  vdf_idx:u8  tmd_idx:i16  rise:u16  fall:u16       9 bytes
```

The arm calls the overlay-resident `FUN_801D77F4`
([`functions/renderer.md`](../reference/functions/renderer.md#801d77f4);
`ghidra/scripts/funcs/overlay_cutscene_dialogue_801d77f4.txt`) and advances 9.
The spawn is synchronous. `FUN_801D77F4` allocates from the
**morph-weight descriptor** `0x8007068C`, whose `+0x8` handler word is
`0x8002174C`, so every actor this opcode spawns is a mesh-morph actor. Its tail
(`0x801D7848..0x801D79BC`, PROT 0897 file `+0x8FDC`) fills:

| Actor field | Filled from |
|---|---|
| `+0x4C` morph block | a **VDF** body: the VDF buffer at `0x8007B7DC`, indexed by operand 1 as `base + u32_at(base + 4 + idx*4)`, opening with its own `u32` record count |
| `+0x48` TMD base | the resident-object table `0x8007C018` at operand 2 **plus the scene-bank base** `*(u16*)0x8007B6F8` - see [below](#the-model-operand-is-a-scene-bank-index) |
| `+0x90` rest pose | a **snapshot**, not an asset - see below |
| `+0x3C` / `+0x3E` | the two `u16` immediates, verbatim |

The rest pose is built, not loaded: the spawner sums `n_vert` over the block's
records through the object table's `0x1C` stride, allocates `sum * 8` bytes via
`FUN_80017888`, and copies each named group's live vertices into it with
`lwl`/`lwr` + `swl`/`swr`. That is why no rest-pose asset exists on the disc.

The `+0x3C` / `+0x3E` immediates are **not** an actor class and variant:
`FUN_8002174C` reads them at `0x80021890` and `0x800218B4`, on the `+0x40`
direction gate, as the two per-frame steps of the morph-weight envelope it
drives at `+0x6E` - its **rise and fall rates**. `+0x56` (render mode),
`+0x68` and `+0x6E` (live weight) are zeroed, so a fresh morph actor starts at
rest.

#### The blend lands on the resident model

`FUN_8002174C`'s only call is the GTE blend `FUN_8005B038`, and it writes through
the object table of the resident TMD at `+0x48`: the actor sits on list 0 with
`+0x10` clear and draws nothing itself. What shows the blend is every environment
instance of that model, since those draws read the same vertices. `jagaroom`'s
flesh corridor is six of these actors (rates 34 to 68), so the walls heave on
their own ramps. The port's scene meshes are separate uploads of the same bytes,
so each morph-weight frame re-uploads the posed mesh over the instances of that
model (native `redraw_stage`, browser `play_morph_env_slots`), and
`World::actor_slot_drawn` leaves the actor out. An ambient part on
such a model names the same table entry (`0x80021BF4..0x80021C54`) and shows the
blend too: `juui2`'s sea floor is one, and it swells on the scene's one morph
actor. Both hosts take that part's mesh from `World::field_part_tmd`.

The blend reads `+0x6E` (`lh a3,0x6e(s4)` at `0x80021838`) before the handler's tail steps the
ramp (`0x80021880..0x8002190C`), so the mesh a frame shows trails the live weight by one step. Both
hosts pose at the weight the apply read (`MorphWeightActor::posed`), which the retail-compare
seat matches ([seeding](../tooling/retail-compare/seeding-timing.md)).

#### The model operand is a scene-bank index

The `0x4C` arm adds the scene-bank base before the call - `lhu s0,-0x4908(v1)`
(`0x8007B6F8`) then `addu s0,s0,v0` at `0x801E2DE0..0x801E2DE8` - and
`FUN_801D77F4` reads `DAT_8007C018[slot]` with no further adjustment
(`0x801D7854..0x801D7878`). With the base at `5` (the five player meshes ahead
of the scene's own), operand `n` names the scene's `n`th registered model.

The disc agrees structurally: every shipped morph block is one record
`[group][first_vertex][delta_count]`, and on all seventeen sites
`first_vertex + delta_count` equals the vertex count of object `0` of scene
model `n` exactly - `balden`'s operands `99` / `100` / `109` / `110` included,
through `balden2`'s count-`5` MAN-less table. Read as raw pool slots against
the battle effect-model library, `balden`'s operands resolve nothing and
`jagaroom` / `garmel` bind models whose vertex counts disagree on seven of
eight sites.

#### Three record pitches over one morph block

Retail walks the `+0x4C` block three times, and the loops disagree about where
record `n + 1` begins:

| Loop | Stride | Where |
|---|---|---|
| the spawner's size sum | `0xC` - the record header | `0x801D78D0..0x801D7900` |
| the spawner's rest-pose copy | `n_vert * 8` | `0x801D792C..0x801D799C` |
| the apply pass `FUN_8002174C`, both halves | `n_vert * 0x60` | `0x800217B4`, `0x80021860` |

Only a **single-record** block makes them agree, and that is every block the
disc ships: all seventeen sites resolve a VDF block whose count word is `1`,
naming TMD object `0`. The disagreement is real in the code and unobservable in
the shipped game.

#### Where `0x4C 0xD8` occurs on the disc

**17 sites in 5 scenes** - `balden` (4), `balden2` (4), `garmel` (2),
`jagaroom` (6), `juui2` (1) - every one in **partition 1 record 0** of a scene
MAN, the scene-entry system script. No interaction script or cutscene-timeline
record uses it. Within a scene the sites chain contiguously at the 9-byte
stride, walking successive `vdf_idx` values.

- **The carrier is the MAN** (bundle MAN or streaming variant), never the
  `scene_event_scripts` entries, which carry move-VM prescripts.
- **`balden` and `balden2` are two carriers, not one seen twice**: byte-identical
  clusters at the same record offsets, but different PROT entries (183, the
  `balden` bundle MAN; 320, the `balden2` streaming variant). No two MAN
  carriers on the disc share bytes.

### 0x4C nibble 0xE0..0xEF - misc scene writes + emitter helpers

| Sub | Form | What it does |
|---|---|---|
| 0 | `[4C E0 b1]` | Reading-box format: `b1 == 0` sets the instant-page latch `DAT_801F2744` (the pager's next page load enters every line at once and waits, `0x801D8798..0x801D88C4`), `b1 < 100` sets the row capacity `DAT_801F2740` (the pager's resets store `3`), `b1 >= 100` writes the option-cursor preset `picker[+0xE] = b1 - 100`, which the next line load copies into the cursor ([mes.md](../formats/mes.md#the-option-cursor)). PC += 3 on every path (`0x801E306C` exits through the `0x801E00B8` `+3` entry). `izumi`'s help pages issue `4C E0 00` / `4C E0 0C` before each page: twelve-row boxes, loaded one full page at a time. Port: `DialogState::window_rows` / `window_instant` / `picker_cursor_preset`, applied to the next box by `World::apply_dialog_window_format`. |
| 1 | variable | **Text balloon spawn**, used together with [`crates/mes`](../formats/mes.md). PC = `pc + 3 + packet_length(operand+1)` ([`packet_length`](script-vm.md#helper-functions)). |
| 2 | `[4C E2 lo hi _ _ _]` | **FMV trigger**: `(s16)bytecode[2..3]` -> `_DAT_8007BA78`, `_DAT_8007B83C = 0x1A` (next mode 26 `StrInit`); the trailing 3 bytes are reserved. See [`cutscene.md`](cutscene.md#field-vm-fmv-trigger-op). |
| 3 | `[4C E3 actor]` | Position-copy teleport - [below](#4c-e3-position-copy-teleport). |
| 4 | `[4C E4 x0 z0 x1 z1 lo hi]` | World-unit AABB branch - [below](#4c-e4-aabb-branch). |
| 5 | `[4C E5 lo mid hi]` | **Casino coin delta** - [below](#4c-e5-casino-coin-delta). |
| 6 | 8 bytes | `FUN_801D8280`. |
| 7 | 7 bytes | Camera animate: 24-bit LE target + 16-bit LE duration; `func_0x8003C5F0` tween, or an instant write when the duration is 0. |
| 8 | 10 bytes | The crawl roller's control op ([cutscene.md](cutscene/narration.md#narration-playback---the-crawl-roller-fun_80037174)): `w3 = 0` seeds the geometry words `+0x4C/+0x4E/+0x50`, `1` pauses the live roller or writes its release count `+0x52`, `2` resumes it, `3` kills it. Port `FieldHostImpl::configure_crawl_roller`. |
| 9 | `[4C E9]` | Clear `_DAT_8007B9C4`, the player pack's residency word, so the next field init reads PROT 0874 again (`FUN_8001E890`); PC += 2. `opurud` issues it before its change to `map01`. Port: `World::player_pack_dropped`. |
| A | `[4C EA]` | Call `func_0x8003C7EC` and advance past the op. |
| B | `[4C EB actor lo hi]` | Guard - [below](#4c-eb-actor-guard). |
| C | `[4C EC]` | [Encounter step-counter reroll](#encounter-step-counter-reroll-fun_801ddf48); no shipped script issues a clean `4C EC`. |
| D | 3 bytes | Set `_DAT_8007BA66`. |
| E | `[4C EE]` | Snapshot `_DAT_80084570 -> _DAT_800845DC`. |

#### `4C E3`: position-copy teleport

Resolves `actor_id` via `FUN_8003C83C` and copies that actor's
`+0x14`/`+0x16`/`+0x18` position and `+0x26` facing **into the executing
context** - in the ext form `CC <target> E3 <src>` the target lands on the
source's spot, the dolk2 market-swap seat primitive
([script-vm § mid-visit re-arrangement](script-vm/flag-actor-lists.md#mid-visit-npc-re-arrangement-beats-dolk2-market-swap--garmel-boss-staging)).
A ctx with the inverted-Y bit `0x20000000` also gets `+0x8E = -src_y`, and
only a **player** ctx refreshes the camera scroll (`0x801E3178..0x801E31AC`).
Arm `0x801E3108..0x801E31B0`; PC += 3 (in the `j 0x801E00BC` delay slot on
the player path, via the `0x801E00B8` entry on the NPC path).
The port applies it in `FieldHostImpl::teleport_to_actor`:
a placement destination takes the source's live position and heading
(`stone` `P2[6]` seats Noa and Gala on Vahn with `CC 09 E3 F8` /
`CC 0A E3 F8`), a player destination moves the player actor. The player
takes the source's `+0x16` as it is, with no floor sample under the landing,
and its `+0x8E` on the held-height arm, as a placement does; its re-centre is
`World::recentre_field_window` on `(x >> 7, z >> 7)`. The disc's player
copies are `chitei2`'s Rapid Transport switches (`P0[32..34]`,
`CC F8 E3 39`), `koin1` `P2[9]` / `P2[10]` (`CC F8 E3 45`) and `taiku`
`P2[29]` (`CC F8 E3 3E`). A placement destination on the
held-height arm takes the `+0x8E` write too, so it keeps the source's height:
`juui1` `P2[0]` seats Noa at `+0x8E = -32` and then stacks her on Vahn with
`CC 0A E3 09`, and retail's RAM holds all three party members at `+0x8E = 64`
(`Y = -64`). Without the write the port drew Noa 96 units low, under the
bottom of the vortex shot (`juui1_vortex_entry`).

#### `4C E4`: AABB branch

`0x801E31C0..0x801E3288`. Min corner `(b & 0x7F) * 0x80 + 0x20` (`+0x60` with
the high bit) from `x0` / `z0`; max corner `+0x60` (`+0xA0` with the high bit)
from `x1` / `z1`; signed compares against the actor's `+0x14` / `+0x18`.
Inside -> PC += 8; outside -> relative skip to `pc + 6 + LE16(lo, hi)`
through the interior label `0x801E3614` (`addiu v0,v0,-2; j 0x801E3624;
addu s8,s8,v0`), the same skip the `0x4D` arm takes.

#### `4C E5`: casino coin delta

`0x801E328C..0x801E32E4`: a 24-bit signed value via
[`load_u24_le`](script-vm.md#helper-functions) + `sign_extend_24`, added to the
coin bank `_DAT_800845A4` (`sw v0,0x464(v1)` off `0x80084140`), capped at
`9999999` with **no** lower clamp; then system flag 8 (`FUN_8003CE08(8)`) and
PC += 5. The disc's uses are the casino's fees and prices - see
[`minigame-slot-machine.md`](minigame-slot-machine.md#entry-from-the-field).
Not an XP add.

#### `4C EB`: actor guard

`0x801E34DC..0x801E34F4`: resolve `actor` through `FUN_8003C83C` (`0xF8` is
the player, anything else a live context's `+0x50` id) with `s8 += 5` in the
call's delay slot. A hit returns `pc + 5`; a miss takes the shared
`0x801E360C` exit - `FUN_8003CE9C` (signed LE16), then
`addiu v0,v0,-2; addu s8,s8,v0` - a **relative** skip to `pc + 3 + i16`. The
shipped uses guard the one op that follows: koin3's entry script pairs
`4C EB 39 05 00` with the 3-byte `B1 39 03` flag write.

### Encounter step-counter reroll (`FUN_801DDF48`)

`FUN_801DDF48` (PROT 0897, two `jal 0x80056798`) returns
`r1 % 487 - r2 % 487 + 0x3CE`: each draw is reduced by the `0x43491159` /
`sra 7` reciprocal and a shift-add rebuild of `* 487`, then
`s0 - (v0 - 0x3CE)` with the **first** draw as the added term. The result is a
triangular count over `488..=1460`, centred on 974. Every caller stores it in
the encounter step counter `_DAT_8007B5FC`:

| Caller | Store |
|---|---|
| op `4C EC` (`0x801E34F8`) | replaces the counter (`sw` in the `j` delay slot at `0x801E3508`) |
| op `0x3E` formation arm (`0x801E076C`) | replaces the counter after the `sys_ctx[+0x94]` install, before `FUN_8003CE08(0xE)` |
| the region roll `FUN_801D9E1C` | the same arithmetic inlined, on a trigger |
| SCUS system-script installer `FUN_8003AB2C` (`0x8003AC90`) | only when the counter is below `0x1E7`: adds **half** a reroll (signed halve toward zero) |

The last row is why the counter is one global rather than per-scene state:
`FUN_8003AB2C` runs once per field scene entry (from `FUN_8003AEB0`), and a
counter at or above 487 crosses the door untouched. The return from a battle or
a minigame is such an entry too (`0x801D6DA8`, `0x8003BAD8`, no test of the
back-from-battle word on the way), so a counter below 487 is topped up there as
well and moves the `rand()` stream by two draws ahead of the first field frame.
A roll leaves `488..=1460` behind it, so a random fight's own return never does.

### Two outer nibbles are the error printer

The outer table's bound cannot fail (a byte's high nibble is always below
`0x10`), and its `beqz` lands on `0x801E3550` - the nibble-`B` arm - so even
the unreachable exit is the error printer. Two of the sixteen arms are not
handlers:

- **nibble `B`** (arm `0x801E3550`) forms the string pointer `0x801CECAC` and
  falls into `jal 0x8001A068`, retail's message printer, returning the PC
  unchanged. No `case 0xb` exists.
- **nibble `F`** (arm `0x801E3538`) forms `0x801CEC98` (`"SUB_CMD_0F_ERROR"`)
  and jumps into `B`'s last three instructions (the `jal` at `0x801E3558` and
  the return) - except sub-`F` (`4C FF`), which first branches to the
  dispatcher's ordinary continue at `0x801DF098`.

The disc agrees: the [opcode census](../tooling/field-op-census.md) finds no
coherent `4C Bx` or `4C Fx` in any scene (its `4C FF` / `4C FA/FB` totals are
all inside records that had already desynced, i.e. text).

### 0x4C nibble 1 sub-3 - the field clear colour

Nibble 1's entry adds `7` to the cursor (`addiu s8,s8,0x7`) and indexes a
five-entry table at `0x801CEEA0` under `sltiu v0,v1,5` at `0x801E0CA4`. Slot 1
is the common exit `0x801E3624`, so `0x11` and `0x15..0x1F` advance seven
bytes and do nothing. The real arms are `0x10` (`_DAT_8007B7B0`), `0x12`
(screen tint), `0x13` (this one) and `0x14` (the clone below).

`4C 13 r g b n_lo n_hi` (`0x801E0D6C..0x801E0EAC`) is the frame's
**background**: it stores `r g b` into `0x8007B636 / 35 / 34` and, with a zero
frame count, straight into the `r0 / g0 / b0` bytes of both draw environments
(`0x8007BF5D..5F` and the `+0x74` mirror), which `PutDrawEnv` fills the frame
with wherever no primitive lands; a non-zero count schedules one
`FUN_8003C5F0` slot job per byte. The MAN loader `FUN_8003AEB0` zeroes the pair
on every scene load (`0x8003B470..0x8003B48C`), so a scene that issues no
`4C 13` clears to black. 38 carriers issue it:

- `teien` `P1[0]` sets `4C 13 14 30 6C`: the garden's sea is no mesh, it is this
  colour behind the walls (`(16, 49, 107)` through the 15-bit buffer, no
  primitive covering it in either ordering table).
- `town01`'s entry loop sets cave brown `(60, 40, 20)` inside its cliff region
  box and black outside it.

The pause menu's tint capture (`FUN_801ED308`, [world-map.md](world-map.md))
uses the same pair.

### 0x4C nibble 1 sub-4 - the actor clone

`4C 14` is the field VM's after-image: it duplicates one actor's transform
onto a fresh pool node that fades itself out and retires. It is the **only**
eight-byte instruction in nibble 1 and the only allocation site for the static
actor template at SCUS `0x80070644`.

```text
4C 14 <r> <g> <b> <rate_lo> <rate_hi> <src_id>
```

The arm at `0x801E0E80` reads `lbu a0,6(s6)` - a byte past the five every
other nibble-1 arm uses - resolves it through `FUN_8003C83C`, and calls
`FUN_801D835C(src, u24, s16)` with `FUN_8003CEB8(&operand[1])` (24-bit colour)
and `FUN_8003CE9C(&operand[4])` (signed rate). Its exit is `j 0x801E3624`
with `addiu s8,s8,1` in the delay slot, so the eighth byte is consumed on the
unresolved path too (`beqz s5` skips the helper).

`FUN_801D835C` (48 instructions, field overlay file `0x9B44`) stores the
source's `+0x64` into the descriptor's `+0x04` **low halfword** (`sh`, so the
`0xFFFF` marker half survives), allocates through `FUN_80020DE0` against the
generic effect-actor list, then copies `src[+0x14..+0x1B]` (position) and
`src[+0x24..+0x2B]` (rotation) through `lwl`/`lwr`, copies `src[+0x4C]` (the
bound model word) and `src[+0x68]`, and writes `dst[+0x54] = rate`,
`dst[+0x74] = colour`. A null allocation writes nothing else.

The clone's tick is the descriptor's `+0x08` word, `FUN_801D820C`:
`+0x78 += (i16)+0x54 * DAT_1F800393` each frame; at `0x1000` it pins `+0x78`
to `0xFFF` and sets the retire bit `+0x10 |= 8`. So the rate is the clone's
lifetime (`0x199` is about ten vsyncs) and `+0x74` is the modulation colour the
sprite / widget family reads as packed RGB (`FUN_801F7A9C` draws from it,
`FUN_801F8004` writes it; see [`move-vm.md`](move-vm.md)).

<a id="when-a-clone-ticks"></a>

#### When a clone ticks

The helper appends the clone to list `0` (`lw a1,-0x3cb4(v0)` at `0x801D838C`, the
head `0x8007C34C`), so it follows the rule of every node appended during the walk
([op `0x44`](script-vm/opcodes-spawn-state.md#0x44-spawn_record)): it takes its first
tick in the frame that spawned it unless its spawner stands last. `kor5` `P2[3]` in
retail RAM: the first after-image of the leap, spawned in the slice that also starts the
arc and the camera glide, reads `+0x78 = 0` for a frame; the next one, with those nodes
behind the record, reads `356` (two steps of its rate `178`) on the vsync it appears. The
five retire on vsyncs `1468`, `1471`, `1474`, `1477` and `1480`, and a clone is not drawn
on the frame that retires it. Port: `World::appended_actor_ticks_this_walk`.

The node runs `FUN_801D820C` and no other handler, so the rate in `+0x54` stands still.

<a id="how-a-clone-is-drawn"></a>

#### How a clone is drawn

A clone is a kind-`1` node (`+0x56`), so the draw walk `FUN_8001ADA4` takes it through
the animated renderer `FUN_8001B964` as it takes any body. Grade `disassembly`, with the
node's words read in retail RAM (`kor5` `P2[3]`).

| Question | Answer | Where |
|---|---|---|
| Is it semi-transparent? | No. The colour word's top byte carries the blend bits and is zero, so each primitive keeps its own | `FUN_80043390`, `a1 >> 24` |
| How does it fade? | Toward the colour `+0x74`: the depth-cued leaves take it as the far colour and `+0x78` as `IR0`. At `0` the plain leaves draw an exact copy | `0x8001BC7C`, `0x8001BC80` |
| How fast? | The rate in `+0x54` times the frame step, each game frame | `FUN_801D820C` |
| When does it go? | On the frame `+0x78` reaches `0x1000`; that frame draws none | `andi v0,v0,0xa` at `0x8001AE54` |
| Where does it link? | List `0` is the walk's first: behind the player, ahead of every placement. Its flag word `0x08000880` has no `0x80800000` bit, so it links at its own depth and not ten entries nearer | `0x8001B9B0..0x8001B9CC` |
| Does it cast a shadow? | No. The blob needs `+0x10 & 0x01020000` | `0x8001BE24` |
| Which light applies? | Its model's own rows, through the dispatcher every body takes | `FUN_80043390` |
| Is it culled? | Only by the near reject. Nothing asks the visibility cull, and the allocator clears its bit | `0x8001AE9C`, `0x80021128` |

It stands at the source's `+0x14` and `+0x24` at full scale (`+0x72 = 0x1000`), in the
pose the source's clip had at `+0x68`. The record runs ahead of the placements in the
walk, so it copies a source that has not had its own tick: `vozz` `P2[13]`'s first copy
stands where the dash starts, and its clip, named by an `A2` in the same slice, is one
step in (cursor `32`). A `4C 42` height of that slice is already in `+0x16`: `noaru`
`P2[30]`'s second leap leaves its copies at `-1100`.

Port: `World::field_clones` lists the copies and `World::field_clones_drawn` is what both
hosts draw, the window in `push_placed_actors` and the page through `play_field_clones`.
The pose is `Actor::clone_pose`, the rank `camera_frame::field_clone_link_rank`. With
smooth motion on, which draws a body one game frame behind, a copy waits for its source
to reach it.

Grade `capture`: four films hold the port's copies to retail's nodes, every vsync
([the clone log](../tooling/walk-film.md#the-clone-log)). The count and the colour match
for all 51 copies.

| Film | Copies | Same place, yaw and clip cursor |
|---|---|---|
| `kor5` `P2[3]` | 16 | 16 |
| `noaru` `P2[30]` | 12 | 12, on retail's vsyncs |
| `vozz` `P2[13]` | 16 | 12; four are 8 or 16 cursor units out, two of them by 8 units of place, where the film runs two or three vsyncs late |
| `urudre3` `P2[0]` | 7 | 5; the last two copy an actor parked off the map |

#### What the disc asks for

Ninety-four clean sites in six scenes - `vozz`, `retona`, `urudre3`, `kor5`,
`nilboa`, `noaru` - all eight bytes wide, always as short bursts joined by
`WaitFrames`. Three rates, five `(colour, rate)` pairs:

| colour word (`r`,`g`,`b`) | rate | vsyncs alive | where |
|---|---|---|---|
| `0x32,0x28,0x1E` / `0x37,0x2D,0x23` / `0x3C,0x32,0x28` | `0x0199` | 11 | `vozz` only - one word per ramp step |
| `0x3C,0x3C,0x28` | `0x00B2` | 24 | every other scene's bursts |
| `0x2A,0x2A,0x3F` | `0x0080` | 32 | `noaru` only |

- Nothing sets the colour word's top byte (the `sw` at `0x801D83FC` is a 24-bit
  write in practice), and every rate is positive - a clone always retires.
- **Trail depth is cadence against lifetime**, not a property of the opcode:
  `vozz`'s clones outlive their spacing by three frames (two copies deep);
  every other scene's rate is under half `vozz`'s, so trails run five or six
  deep.
- `vozz` P2[13] is one burst of four at eight frames (the ramp's foot
  `0x32,0x28,0x1E` issued twice, at `+0x0A2E` and `+0x0A39`), then three, six,
  three, eight, three, six and three, six.
- **The source id is per burst, not per scene**: `nilboa`'s P2 record switches
  from `0x25` to `0x23` partway through.

### 0x4C nibble-2 - the camera-octant / pad-rotation setter

Nibble 2 has no sub-table: `0x801CEE60[2]` points straight at one arm at
`0x801E0EB8` (PROT 0897), and every `0x20..0x2F` runs it. It writes the
**pad-rotation octant** `gp+0x2D8` (absolute `0x8007B5F0`; `gp = 0x8007B318`,
set at `0x80026CA8`/`0x80026CAC`):

```text
801e0eb8  lui   v1, 0x8008
801e0ebc  lw    v0, -0x4a10(v1)   ; old octant
801e0ec0  andi  a1, s3, 7         ; new octant = sub_op & 7
801e0ec4  beq   a1, v0, <exit>    ; unchanged -> nothing to do
801e0ed0  sw    a1, -0x4a10(v1)   ; gp+0x2D8 = sub_op & 7
```

The pad remapper `func_0x800467E8` re-emits `ring[(index + gp[0x2D8]) & 7]`
over the 8-entry compass ring `DAT_800766FC`, so raising the octant turns
"screen up" by that many eighth-turns. The rest of the arm keeps the party
**facing the same way on screen**, in one scene mode only:

```text
801e0ed4  lw    v1, -0x4950(v0)   ; 0x8007B6B0
801e0ed8  addiu v0, zero, -0x3e8  ; -1000
801e0edc  bne   v1, v0, <exit>    ; only when 0x8007B6B0 == -1000
801e0ee4  lw    a0, -0x3c9c(v0)   ; 0x8007C364 = player actor
801e0ee8  subu  v0, a1, s7        ; delta = new - old
801e0ef0  sll   v0, v0, 9         ; delta * 0x200
801e0efc  sh    v1, 0x26(a0)      ; actor[+0x26] += delta * 0x200
```

`0x200` is an eighth of the `0x1000` turn the `+0x26` yaw uses, so the actor
is counter-rotated by exactly the octant the pad gained.

**The octant is scene-authored, not camera-derived.** Nothing computes it from
a camera azimuth. Its complete write set is six stores, all in the field
overlay:

- this arm's `sw` at `0x801E0ED0`;
- a `sw zero` at `0x801E5664` (delay slot of the leaf `FUN_801E565C`, which the
  SCUS MAN loader `FUN_8003AEB0` calls at `0x8003B710` on every ordinary scene
  change - the `_DAT_8007B8B8 != 2` arm - so a scene starts unrotated);
- the tile-board walker's delay-slot clear and banded stores at `0x801EF8B0` /
  `0x801EF8B8` / `0x801EF8CC`
  ([tile-board.md](tile-board.md#the-walkers-octant-store));
- the walker's restore at `0x801EFE7C`.

The read set is four: the **pad remapper** loads it twice in `SCUS_942.54`
(`0x800467E8`, `0x80046840`) - which is what makes it a rotation - plus this
arm's compare at `0x801E0EBC` and the walker's save at `0x801EF320`.

### 0x4C nibble-0x50..0x5F - the five sub-op table

The arm at `0x801E1780` runs `andi v1, s3, 0xf; sltiu v0, v1, 0x5` against a
**5-entry** jump table at `0x801CEF30` (PROT 0897 file `+0x718`). Sub-ops
`5..0xF` have no arm and halt at PC. None of the five uses the halt-acquire
predicate.

| Sub | Arm | Instruction | What it does |
|---|---|---|---|
| 0 | `0x801E17AC` | `[4C, 50, lo, hi]` | Actor model select; `>= 0xF0` sets ctx flag `0x01000000`. See [sub-0](#sub-0-the-model-set-re-stages-the-actor). |
| 1 | `0x801E1828` | `[4C, 51, x, z, depth, move_id]` | Place on a tile and bind a looping move clip (always advances). See [sub-1](#sub-1-the-seat-binds-its-move-clip). |
| 2 | `0x801E1ABC` | `[4C, 52, item_id]` | **TAKE_ITEM** - see below. |
| 3 | `0x801E1AF8` | `[4C, 53]` | Dialog-wait poll, `FUN_801D65D8(1)`. |
| 4 | `0x801E1B0C` | `[4C, 54]` | Dialog-advance poll, `FUN_801D65D8(0)`. |

Both polls re-run their own PC while the switch is in flight (three or four
calls). A talk the inline runner steps parks on them like any timed wait
rather than ending: `town01` `P1[51]`, the Genesis Tree garden's panoramic
map, raises the screen tint and waits on `4C 53` before it seats the overview,
and switches back on `4C 54` before it lifts the tint. Under the runner `4C 54`
is the bare poll; the box it pages is the runner's.

#### Sub-0: the model set re-stages the actor

The arm resolves the operand against the scene bank (`_DAT_8007B6F8 + value`
below `0xF0`, clearing ctx flag `0x01000000`) or the player bank
(`_DAT_8007B824 + value - 0xF0`, setting it) and calls
`FUN_80024E08(ctx, model)`: `+0x5C = 0`, `+0x64 = model`,
`+0x10 &= ~0x1000`, the `+0x60` mirror on the world map, then the re-stage
`FUN_80020F88`, which binds the actor's render node to the TMD at pool slot
`+0x64` - the actor starts drawing the new mesh. The re-stage re-sizes the
render node too: `FUN_80024D78` writes the new TMD's object count into it
(`0x80024D94..0x80024D9C`) and one part pointer per object, so the clip bound
next poses the new mesh's parts, whatever the old model's count was. `dolk`
`P2[11]`, the pens beat after the Genesis Tree revives, turns a ten- and a
seven-part monster into four-part people (`CC 24 50 85 00` then `A2 24 1B`,
`CC 25 50 86 00` then `A2 25 1C`); the port drops the slot's bound bone count
on a new model (`World::set_field_npc_live_model`), which had refused the
four-bone clips and drawn each person under the monster's pose.

The cleared `+0x5C` freezes the actor's clip until a script writes the next move.
The clip consumer `FUN_800204F8` steps nothing while `+0x5C` reads `<= 0`
(`blez a0,0x80020730` at `0x8002052C`), and the re-stage keeps the clip pointer
`+0x4C` and the cursor `+0x68` (it zeroes `+0x7C` and the render node's
`+0x94..+0x98`, and sets its `+0x9A` to `-1`, at `0x800211B4..0x800211EC`), so the
model draw `FUN_8001B964` poses the mesh off the old clip at the frozen cursor
(`lhu v0,0x68(s0)` / `lw s8,0x4c(s0)` at `0x8001BAC0`). `uru` `P2[35]` re-models
its eight bodies to the model they already wear (`CC 1C..23 50 4B 00`) at vsync
`1377` of `uru_p2_32`, and the retail film holds every body's cursor there (flat
`33` at `608`) until the record binds clip `65` again at `1811`. The re-stage runs
from a record context on list `0` or from the actor's own stream, both ahead of the
actor's consumer, so the frame's step is already lost; the port's anim tick runs
ahead of the field VM and takes that step back (`World::hold_npc_clip`,
`FieldNpcState::clip_held`), on both hosts.

A placed object that re-stages itself in its spawn pass has no clip to freeze.
`FUN_8003A55C` copies the header's anim byte into `+0x5C` and runs the prologue
before the consumer's first tick, so the clip pointer `+0x4C` is still `0` when
the re-stage clears `+0x5C`, and the object draws its new model unposed (draw
kind `5`, as a clip-less object). `korb3`'s gate panels `P0[17]` / `P0[19]` carry
header clip `2`; with their gates open (`0x41B` / `0x41C`) their prologues run
`4C 50 38` / `4C 50 37` and no move, and the pool a battle state parked
(`gaza2_card_first_menu`) holds both at `+0x5C = 0`, `+0x5E = 0xFFFF`,
`+0x4C = 0`, `+0x56 = 5`, models `56` / `55`. With the gates shut the other arm
re-stages and binds clip `2` again (`4C 50 30`, `22 02`, `4C 35`). The port
drops the prop's clip on a re-stage in the spawn pass
(`World::unbind_object_prop_clip`), and both hosts ask one rule before they pose
a placement (`World::placed_prop_unposed`) and draw such a prop with its live
model. Grade `disassembly` + `capture`.

Past the spawn pass the consumer has bound the clip and stored the posed draw
kind (`sh v0,0x56(s0)` with `v0 = 1` at `0x800205A0`). `FUN_80020F88` rewrites
`+0x56` only under `+0x10 & 0x100000`, and `FUN_80024E08` masks that bit (and
`0x8000`) out around the call and restores the word after it
(`0x80024E48..0x80024E68`; game mode `15` skips the mask). So a placed prop
re-staged there keeps kind `1` and its clip pointer and draws the new model off
the old clip at the frozen cursor, as a placement does.

Across the disc's placed-object records two sites do it, both in `korb3`: the
big switches `P0[21]` and `P0[18]` play a seal panel's clip to its end, re-stage
it on the sunken model (`CC 11 50 38`, `CC 13 50 37`) and bind clip `2` again in
the same slice (`A2 11 02`, `CC 11 35`). A touched record's model set and move
land on the object they name (`prop_interact::is_object_word_op`), as every arm
runs on the actor the dispatcher resolved (`s5`: `0x801E1818`,
`0x801DEA88..0x801DEAB8`). The port stops the prop's clip on such a re-stage
until the next move (`World::hold_object_prop_clip`), and both hosts pose the
swapped-in model off the prop's clip (`World::placed_prop_live_model`; the play
page rebuilds the prop's mesh on the new slot). The host-pair scene
`korb3_switch` presses one. Grade `disassembly`; no retail film of the switch
exists.

The census counts hundreds of
clean sites across most field scenes. Aimed at the player (`CC F8 50 ..`, four
sites: `jagaroom` twice with `0x26`, `urudre1` with `0x5D` and then `0xF0`) it
resolves through `FUN_8003C83C` to the player object, so the party-bank bit and
the re-stage land on the player.

A swap lasts as long as the actor it re-staged, which is one map install.
`FUN_8003A1E4` allocates every placement's actor fresh on each install from a
template whose model word is the placement header's byte plus the bank base
(`0x8003A2E8..0x8003A324`, allocated by `jal 0x80024C88` at `0x8003A398`), so
no swap reaches the next scene, a return from battle included. The port's live
model table (`World::npcs.models`) is keyed by placement index, not by actor,
so every scene entry clears it (`World::seed_field_channels`,
`World::drop_man_installed_state`), and so does a `4C D2` re-seat of a
retired placement, which allocates through the same `FUN_8003A1E4`: the new
actor draws its header model, with the pitch and roll, the face row and the
playing clip the allocator `FUN_80020DE0` zeroes (`+0x24` / `+0x28`,
`+0x6D` / `+0x7A`, `+0x5E = -1`) dropped with it. Kept, a slot would inherit the previous
scene's id and resolve it through the new scene's bank: after `uru`'s
beat (`P2[35]`, `CC 1C..23 50 4B 00`) the `bubu1` villagers in
placements 7..14 would draw `bubu1`'s one-object bank model `0x4B`, a floor pelt,
and placement 14 would walk its loop as it. The oracle is
[`npc_live_model_scene_scope_disc.rs`](../../crates/engine-scene-host/tests/npc_live_model_scene_scope_disc.rs).

#### Sub-1: the seat binds its move clip

The arm writes, in order, on the actor `FUN_8003C83C` resolved (the
executing context, or the `CC <t> 51` target):

1. **Party-bank bit.** The depth byte's bit 7 sets or clears `+0x10` bit
   `0x01000000` (`0x801E1828..0x801E1858`), the bit `FUN_800204F8` routes
   clip ids through the party locomotion bank on. Party members are seated
   with depth `0x8_` (`korout` `P2[3]`: `CC 09 51 42 9E 84 0A`); `town0d`
   `P1[3]` seats a party model with depth `06` and so plays scene-bank clip
   `26`. The seater `FUN_8003A1E4` raises the bit at `0x8003A3B0`, before
   the install pre-run, so a prologue seat has the last word. The write
   lands on the **player** too: the identity compare that splits the
   player arm off (`0x801E1954`) comes after steps 1-3, so a player seat
   with bit 7 clear sends the clip of step 4 to the scene bank. `rugi`
   `P2[72]` flies the party into Rogue's Tower this way - Vahn on scene clip
   `7` (`CC F8 51 22 52 04 07`), Noa on `33`, Gala on `16` - and restores the
   player's bit with `B1 F8 18` before `A2 F8 02` lands him on idle. The
   census finds the same shape (target `0xF8`, depth below `0x80`) in a
   couple of dozen cutscenes, among them `noaru` `P2[34]`, `son` `P2[5]`,
   `taiku` `P2[12..18]` and `town0b` `P2[23]` / `P2[30]`.
2. **Anim control.** `+0x62 &= 0xFF75` (`0x801E1864`) drops hold, clamp and
   reverse, so whatever one-shot a beat left on the actor, the new clip
   loops forward.
3. **Seat.** The tile (`(b & 0x7F) * 128 + 0x40`, `+0x40` more on bit 7)
   into `+0x14` / `+0x18`, the compass LUT `0x80073F04` heading into
   `+0x26`, and a floor re-sample (`FUN_80019278`) into `+0x16` when
   `+0x10` carries a `0x20200` bit or `_DAT_8007B6A8` is set, never under
   `0x20000000` (`0x801E1904..0x801E1940`). No walk kernel is armed: it is a teleport.
   The sampler also rewrites the actor's near-bucket bit `0x800000` from the new
   tile's object-grid cell (set without `0x1000`, `0x800192F8..0x80019350`), so an
   actor seated on a placed object's floor draws ten ordering-table buckets nearer
   ([renderer-port.md](renderer-port/link-order.md#the-field-sorts-by-each-primitives-link)):
   `dolk2` `P2[7]`'s `CC 46 51 49 78 00 0C` puts King Drake in his throne, in front
   of its back.
   The parked-sentinel tile `(0x7F, 0x7F)` seats the player in the hide box like
   anyone else: `map01` `P2[29]` hides Vahn with `CC F8 51 7F 7F 80 02` before its
   pan from the Genesis Tree's light to Drake Castle, and the player arm then
   re-centres on that tile.
4. **Clip.** On the player (`0x801E1954..0x801E1A3C`) the `move_id` is the
   clip base `_DAT_8007BDD8`, picked and bound at once
   ([`field-locomotion/clip-base-settle.md`](field-locomotion/clip-base-settle.md)).
   On anyone else (`0x801E1A68..0x801E1AB4`) it records the tile in
   `+0x8C` / `+0x8D`, stores the byte into `+0x5C` with `+0x5E = -2` and
   calls `FUN_800204F8`, which re-binds and restarts the clip whatever was
   playing, then calls `FUN_801D81E0` and the visibility cull
   `FUN_801D79E8`.

The clip binds on every path that reaches the op - the install pre-run, a
cutscene's cross-context poke and a live channel alike. Two examples in the game: `teien`'s Berserker (`P1[6]`, model `0x14`) seats itself
beside its tree with `4C 51 AA 30 00 2A` on its pre-fight arm (system flag
`0x1C9` clear) and loops scene clip `42`, the tree-eating cycle, instead of
its header clip `39`; and `korout` `P2[3]` seats Noa and Gala with walk
clips `10` and `15` before the `C1` compass legs walk them up the bridge.
Port: `FieldHostImpl::run_to_tile` writes the bit, the mask and `+0x5C` on
every NPC arm, and the bit and the mask on the player arm (the player's
`World::locomotion.player_party_bank` and its `+0x62`) ahead of the clip
pick, binds the clip at the op (`bind_npc_scene_clip`, the binder an
`A2` ExecMove reaches, so a record's end-latch spin on the seated clip waits for
it) and raises the clip cue on the cross-context arm, and the seat's
floor re-sample drops any height the placement held (`World::seat_npc_floor_resample`:
`town01` `P2[5]` seats Mei in Vahn's house after `P2[4]` left her gliding at her
own door, and she stands on the house floor); the
pre-run's `+0x5C` is what `bind_scene_actors` binds at scene entry. The
`+0x5E = -2` restart holds there too: the seat drops the spawner's waiting
phase draw and restarts a cursor already on the move (`World::restart_npc_clip`),
so prologue-seated villagers start their idles together, as retail's do
([the spawner's phase](motion-vm.md#the-draws-are-the-worlds-stream)). The cue
is raised whatever the slot plays (`World::seat_npc_run_anim`), because the
forced bind re-reads the bank the depth byte just wrote, so the same id can name
another record: `juui1` `P2[2]` seats Vahn with `CC 09 51 68 4C 04 02`, scene clip
`2` (his flying pose), while he plays party-bank clip `2` (his standing idle).
A cue gated on the playing id, as the ambient walker's unforced requests are
(`World::carry_npc_run_anim`), drops there and leaves Vahn standing while Noa
and Gala fly (`engine-scene-host/tests/juui1_party_seat_rebank_disc.rs`). On the
same id and bank the hosts' bind keeps the world's restarted cursor.
The run's byte is the actor's one `+0x5C`, which the scripted motion VM
`FUN_80038158` also writes from its own ops, so the port stores it into that
VM's requested move as well (`World::script_npc_move`, with the `A2` ExecMove
write): otherwise the ambient tick re-requests the VM's older move and takes
the clip back. `rikuroa`'s post-Caruban beat seats Noa with
`CC 10 51 44 4A 00 18`, and the capture's `+0x5C` reads `0x18` over a tail
stream standing on move `8`.

#### Sub-2: TAKE_ITEM

The give-side mirror of op `0x39` `GIVE_ITEM`: the same inventory
active-window setup (`FUN_8004313C`), then the **consume** primitive
`FUN_80042310(item_id, 1)` instead of the adder `FUN_800421D4`. When the consume
returns the `0x100` not-found sentinel, the arm falls through to
`FUN_800430AC(item_id)`, the party accessory unequip-by-id (see
[`equipment-table.md`](../formats/equipment-table.md)) - so a script that takes
an item the player is *wearing* still removes it.

- **`0x100` is the miss sentinel**; the `== 0x100` branch is the fallback, not a
  success signal.
- **Both arms advance by 3.** The `addiu s8, s8, 0x3` rides the `jal 0x800430AC`
  delay slot, and the `bne` that skips that `jal` targets `0x801E00B8`, the
  shared advancing exit. There is no poll and no halt
  ([`script-vm/quirks-tooling.md`](script-vm/quirks-tooling.md#intra-function-label-catalogue) explains the
  `switchD_801e00f4::default()` trap).

63 sites (34 with a clean walker run-up) across 13 scenes, among them `balden`,
`balden2`, `deroa`, `geremi`, `korb3`, `nilboa`, `ropeway`, `ropeway2`,
`station3`, `town0c`, `vozz`.

### 0x4C nibble 6 - VRAM moves and the CLUT-cell write

- **`4C 60`** hands six literal words `[src_x, src_y, w, h, dst_x, dst_y]` to the
  libgpu `MoveImage` wrapper `FUN_80058490` (handler `0x801E1B28..0x801E1B90`,
  `jal` at `0x801E1B84`). Its known user is the one-shot face-frame stamps onto
  the player texture atlas (town01's opening record stamps the Noa blink/mouth
  cells; see [`character-mesh.md`](../formats/character-mesh.md)).
- **`4C 61`** is a 16-byte op whose payload is a **16x1 VRAM CLUT-cell
  write**: source `(x, y)` at `+5`/`+7` -> `MoveImage` cell copy, or a flat
  BGR555 fill of all 16 entries when the source y is zero; destination
  `(x, y)` at `+9`/`+0xB`; a frame count at `+0xD` turns the write into a
  cross-fade. It is the one-shot half of the world-map palette cycling (see
  [`functions.md` § 801E4C58](../reference/functions/script-vms.md#801e4c58)
  and [`world-map.md`](world-map.md) "Ocean animation").

  Its halt-acquire (`which = 0x61`) is conditional twice over. The arm reads
  the opcode byte back and the frame count (`lbu v0,0(s0)` / `andi v0,v0,0x80`
  at `0x801E1B9C..0x801E1BA8`, `FUN_8003CE9C` on `+0xD` at `0x801E1BB0`) and
  branches straight to the emitter call at `0x801E1C54`, with `a0 = 0` - no
  owning context - unless the op is the **extended** form `CC <id> 61 ..`
  *and* the count is non-zero. Only a cross-context fade raises the halt bit
  and waits for the fade actor's last row to clear it; a plain `4C 61`, and a
  zero-frame one-shot of either form, runs on. Every kingdom map's entry
  script issues plain one-shots (`map01` `P1[0]` `+0x56..+0x86`, behind flag
  `0x27B`), and its per-frame loop opens on a `CD F8` box test: a system
  context halted by them returns at the halted-target early-out on that test
  for the whole visit, and the loop never selects its room bit `0x528`.
- `4C 62..6F` have no arm.

### 0x4C nibble-4 - immediate-or-ramp cluster

The unified 6-byte "write or ramp a slot" pattern:
`[4C, op0, val_lo, val_hi, ticks_lo, ticks_hi]`, slot = `op0 & 0x0F`. With
`ticks == 0` the value is written directly; otherwise a `func_0x8003C5F0` ramp
runs from the current value to `val` over `ticks` frames. Both words come through
`FUN_8003CE9C`, which sign-extends, and the scheduler keeps `ticks` as a full word, so
`0x8000..=0xFFFF` is a negative count that lands on `val` at the first tick
(`ambient_motion::script_ramp_ticks`). The nibble-4 head
adds the 6 bytes before it dispatches (`addiu s8,s8,6` at `0x801E1138`), and
every ramping sub tails into the shared scheduler exit `0x801E205C`
(`jal 0x8003C5F0`, then `j 0x801E3628` with `v0 = s8`). The ramp is a
scheduled actor; **the script never waits on it**.

| Sub | Slot | Notes |
|---|---|---|
| 0 | `ctx[+0x72]` | Plain s16 write or ramp. Speed multiplier and draw scale (`0` = not drawn); aimed at `0xF8` it lands on the player ([world-map.md](world-map/walking.md#overworld-walk-speed-and-clip)). The ramp (`0x801E118C`) runs on the actor the op names, including placements and objects: `stone` P2[6] hides Gi Delilas with `CC 13 40 00 00 00 00` and makes him grow to full size with `CC 13 40 00 10 08 00`. |
| 1 | `ctx[+0x6A]` | Input is `value >> 1` (signed halve), with a zero result replaced by `1` (`0x801E11B4..0x801E11C0`); a negative rate stays negative. The actor's clip rate - [below](#4c-41-the-clip-rate). |
| 2 | `ctx[+0x8E]` | When ramp == 0 and `flags & 0x20000000`, also writes `world_y = -value`. |
| 3 | `ctx[+0x24]` | Plain s16 write or ramp (`0x801E1234`). No jump. The actor's X Euler angle, which the actor draw composes. |
| 4 | `ctx[+0x28]` | Plain s16 write or ramp (`0x801E126C`). No jump. The Z Euler angle. |
| 5 | `actor[+0x44].{0x9A,0x94,0x96,0x98}` | 11-byte instruction - [below](#4c-45-the-11-byte-form). |
| 6 | `_DAT_8007B92C` | Gated by `_DAT_800845A8 == 0`; when that word is set, both 6 and 7 are cleared. The rumble pulse word (`gp+0x614`): port `World::rumble`, which both play hosts send to the controller ([audio.md](audio/libpad-rumble.md#not-ssapi-the-0x801ce628-cluster-is-libpad)). |
| 7 | `_DAT_8007B930` | Like sub-6, for the large motor's level (`gp+0x618`). |
| 8 | `ctx[+0x26]` | Plain s16 write or ramp. The actor's drawn heading: nilboa's Delilas pair (`P1[4]` / `P1[5]`) face `0x300` from their spawn prologue's `4C 48 00 03 00 00`. Port: `FieldActorHost::set_actor_heading` and the sub-8 ramp into `World::npcs.heading_ramps`. |
| 9 | `_DAT_801C6EA4 + 0x4A` *or* player-relative *or* delta-bank | Branched on two bits of `_DAT_1F800394` - see below. |
| A | `_DAT_8007BCD0` | Plain global write or ramp. |
| B | `_DAT_8007BCD4` | Sister of A. |
| C | `_DAT_8007BCD8` | Sister of A. |
| D | `_DAT_8007B910` | Value `(input * _DAT_8008457C) >> 12` - a fixed-point fraction of the configured **audio** level, so `0x1000` means 100% ([battle-action-helpers.md](battle-action-helpers.md#the-_dat_8007b910-ramps-are-an-audio-duck)). Outright with `ticks` zero, else a shared-pool ramp over them. Port: `World::take_field_audio_levels` into `AudioDirector::script_level`; the MAN load's reset restores it. |
| E / F | - | No `case` arm: the inner `default:` prints `"SUB_40_ERROR"` and returns the PC the head already advanced, so the op steps 6 bytes like the rest. |

**Sub-3 and sub-4 do not jump.** Each arm either calls `FUN_8003CE9C` and
leaves through `j 0x801E3624` with the slot store (`sh v0,0x24(s5)` /
`sh v0,0x28(s5)`) in the delay slot, or tails into the ramp scheduler;
`0x801E3624` is `move v0,s8`, the shared exit with the PC already `+6`.
`taiku` P2[16] (Zora Castle's post-boss cutscene, `CC 25 43 00 00 00 00`)
depends on it.

**Sub-2's ramp moves `+0x8E` alone, and the actor tick turns it into Y.** The
tween writes the slot and nothing else; the `world_y = -value` mirror is the
immediate arm's. An actor carrying `+0x10 & 0x20000000` takes
`+0x16 = -(+0x8E)` every frame in the per-actor tick's height arm
(`FUN_8003BC08`, [motion-vm.md](motion-vm.md)) instead of the ground sample.
A `.MAP` placed object is drawn at its actor, and the height is absolute (not
an offset from the object's `.MAP` seat - see
[renderer.md](renderer/vram.md#field-static-object-placement-town01)), so this is how a script
lifts or drops scenery: `chitei2`'s boulder pieces (partition-0 records 28..30) raise
the bit (`31 1D`) and park at `700` in their spawn prologue, and the collapse
beat (P2[17]) seats them at the foot of the escape stairs with `A3` and tweens
the slot to `0` over 21..27 frames.

The arm sits ahead of both floor arms (`0x8003BC50..0x8003BC64`), so the held
height follows the actor wherever it moves. `rikuroa`'s Caruban (`P1[9]`)
raises the bit and parks at `540` in its prologue (`31 1D`,
`4C 42 1C 02 00 00`), then its motion stream walks it: retail holds it at
`Y = -540` on whatever tile it reaches. The port's placement NPCs take the arm
in `World::tick_field_npc_heights` from their context's flag word and `+0x8E`,
which both play hosts read through `World::field_npc_render_y`.

A scripted arc (op `0x43` sub `0` / `1` / `0xA` / `0xB`) writes the held
height too. Its helper `FUN_801D5C08` stores `-y` into a parent's `+0x8E` on
every flight frame and the landing's `-y` on the last
(`0x801D5CB0..0x801D5CBC`, `0x801D5D40..0x801D5D4C`); only the player, the
compare against `_DAT_8007C364`, skips the store. So a placement on the
held-height arm stays at its landing when it next walks: `nilboa` `P2[7]`'s
Delilas siblings hold `+0x8E = 470..580` on their ledges, leap down to the
floor and land with `+0x8E = 0`, then a `MoveTo` lines them up for their
pose. The port writes the placement context's `field_8e` in
`World::tick_field_script_arcs` and hands the slot back to the height arm on
the landing.

The ramp lands on whichever actor the op resolved: the arm passes
`a1 = &s5+0x8E`, the live `lh +0x8E` as the start and kind 2
(`0x801E1214..0x801E1230`), with `s5` the prefix-resolved target, so a
placement's slot tweens as readily as an object's. `rayman`'s bridge collapse
(`P2[7]`) is the case that shows: the fourteen planks (`P1[70..=83]`) hold
`+0x8E = 320` from their prologue, the beat snaps `0x53` to `-768`
(`CC 53 42 00 FD 00 00`) and tweens `0x54..=0x57` to `-768` over 240 / 260
frames while a `4C 45` look turn tips each one over, so the planks fall from
`Y = -320` to `+768` as they turn. The
[field-op census](../tooling/field-op-census.md) shape of the question - whose
`+0x8E` a tweened `4C 42` moves - is pinned by
`crates/engine-scene/tests/height_tween_target_census_disc.rs`: placements are
the commonest target, ahead of the player and placed objects. The port keeps a
placement's tweens in `World::npcs.slot_ramps` (installed by the host's
`ramp_ctx_slot`, stepped on the scheduler law by
`World::tick_npc_heading_ramps` into the context's `field_8e`); the height arm
then carries the slot into Y on both hosts. The arm also stores the
placement context's own `+0x16`, as retail's `sh v0,0x16(s1)` at
`0x8003BCF4` does: `kor5` `P2[5]` writes its Genesis Tree figure's
`+0x8E = 480` (`CC 15 42 E0 01 00 00`) *before* raising `0x20000000`
(`B1 15 1D`), so the immediate arm's mirror does not fire and only the
height arm lifts the figure's context to `Y = -480`, where the move-VM
mode-7 grab anchors.

Sub-3 and sub-4 tween the same way, from the resolved actor's live `+0x24`
/ `+0x28` (`0x801E124C..0x801E1268`, `0x801E1284..0x801E12A0`): an object's
into its context, which `World::object_draw_turns` composes; a placement's
into `World::npcs.slot_ramps`, which `World::field_npc_tilt` draws on both
hosts alongside the scripted-motion VM's own `0x15` / `0x16` tilts. The two
writers share one actor record, so each word draws the value it last took:
op `0x15` has no authored site, so the pitch is always this arm's, under the
channel's `0x16` roll. `juui1` `P2[0]` turns all three party members with
`CC 09..0B 43 B8 0B 2C 01` while the channel rolls two of them.

A retail film settles the order question for `juui1`
([`autorun_actor_angle_writers.lua`](../../scripts/pcsx-redux/autorun_actor_angle_writers.lua)
on `juui1_vortex_entry`, 1500 vsyncs): every store to the three party
members' `+0x24` and `+0x28` lands at `0x80036FBC`, inside the ramp
scheduler `FUN_80036D80` (pool `0x801C66A0`), called from the actor walk
(`ra` `0x800252BC`), and no frame carries two stores to one word. The pitch
ramps to `0xBB8` and holds; all three rolls sway on their own phases
(peaks `204`, `369` and `129`). Both writers install into the one scheduler
pool, so a word two ramps shared would draw whichever ramp the walk
reaches last (the walk stores in list order); in the filmed window no two
ramps ever share one, and the drawn angle is the one ramp that holds the
word.

Aimed at the player (`CC F8 42 ..`), the slot is the player's own `+0x8E`,
and it moves the player only while the player's `+0x10` carries
`0x20000000`: raised by `B1 F8 1D` or `4C D9`, dropped by `B2 F8 1D` or
`4C DA`. The census counts the player's tweened sites; most sit in a record
that raises the bit itself (`taiku`, `taiku2`, `jouinb` and `rugi` carry
the most). The port keeps the word as `World::locomotion.player_8e` with its
tweens in `player_slot_ramps`; the routed step (`field_step_routed`) runs
`CC F8 42..44` / `D9` / `DA` on a stand-in seeded from and written back to
the player, and the height arm's mirror (`World::field_actor_mirrored_y`)
then holds the player's Y - the player's settle `FUN_801d1ba0` carries the
same arm (`0x801D1C14..0x801D1C2C`). A scripted arc owns the player's Y
while it flies, and its watcher releases the record it halted on the
landing frame: `jouine` `P2[5]` wraps each `C3 F8` hop in `B1 F8 1D` /
`B2 F8 1D` and never writes `+0x8E`, so the port, which resumes the parked
record a frame later, keeps the mirror off for that frame
(`crates/engine-scene-host/tests/jouine_arc_held_height_disc.rs`). Several
records raise the bit and never drop it
(`deroa`'s shaft platforms, `station`, `taiku`), so the port clears it, with
`+0x8E` and the player's tweens, at scene entry (`World::install_field_player`);
whether retail's player object carries the bit across a scene change is not
pinned. The player's `+0x24` / `+0x28`, written or tweened, land in its move state
and draw: `World::player_draw_tilt` hands them to both play hosts, which
compose `Rx * Ry * Rz` with the heading whenever either is non-zero, as the
animated renderer does with the actor's whole angle triple (`addiu
a0,s0,0x24` / `jal 0x80026988` at `0x8001B9D0`). Four player pitch tweens
ship (`rugi` `P2[72]`, to `900` and back; `uru2` `P2[11]`; `noaru`
`P2[34]`); `rugi`'s is driven end to end by
`engine-session/tests/player_tilt_live_disc.rs`. Scene entry clears the two
angles with the tweens that drive them.

#### `4C 41`: the clip rate

`+0x6A` is the word the clip advance `FUN_800204F8` steps the cursor by, read
from the actor on every tick: the plain arm takes it whole (`lh a0,0x6a(s0)`
at `0x800205EC`) and the gated arm folds it through the record's divisor
(`lh v0,0x6a(s0)` at `0x800205C8`). So the rate belongs to the actor, not to
the clip, and it holds across every later bind.

A placement's spawn section can write it before the header clip ever plays.
`garmel` `P1[5]` (Zeto) opens with `4C 41 08` and `P1[7]` with `4C 41 04`, and
`garmel_zeto_appears_rising` holds `4` and `2` on the two actors over header
clips `55` and `56`: half and a quarter of the template's `8`. On a cold entry
of each scene, twenty-one placements in fourteen scenes stand on a rate their
spawn section set (`balden`, `balden2`, `bubu1`, `edstati3`, `garmel`, `jiji`,
`koin2`, `koin3`, `nilboa`, `nilboa2`, `other7`, `station3`, `teien`,
`town0d`), at `2`, `4` or `16`.

The ramp form moves the same word. With a non-zero tick count the arm hands
the scheduler `&actor+0x6A`, the live `lh +0x6A` as the start and the halved
value as the end (`0x801E11D4..0x801E11DC`, then the exit `0x801E2054`, kind
`2`). `bubu2`'s possessed villagers (`P1[2..=5]`) open with
`4C 41 08 00 01 00` and the like, a one-frame ramp, and retail plays their
header clip at `4` a vsync (`12` a pass at step `3`). Port:
`FieldHostImpl::ramp_ctx_slot` installs it on the placement's slot ramps
(`RAMP_DEST_RATE`) or an object's (`ObjectRampSlot::Rate6A`); dropped, the
villagers shook at the template's `8`.

Port: a clip a script binds steps live (`World::bind_npc_scene_clip`). A
header clip is bound by the host from its clip player, at the step the record
gives the template rate, and the NPC clip tick then moves that cursor onto the
actor's own word once it is live (`World::tick_npc_clips_scaled`). The scene
table has to describe the record and the actor has to be off the party bank,
whose ids name another bank.

#### `4C 45`: the 11-byte form

`[4C, 0x45, b1, w94_lo, w94_hi, w96_lo, w96_hi, w98_lo, w98_hi, ticks_lo, ticks_hi]`.
Splits on `ticks == 0` between a direct write and one scheduled
`FUN_8003C5F0` ramp per changed field. Both advance 11 bytes
(`addiu s8,s8,0x5` at `0x801E12A4` over the head's 6), leaving through the
common exit or the scheduler exit `0x801E2054`.

The fields are the actor's **look turn**. `b1` lands in the side buffer's
`+0x9A` at once on both arms (`sh v0,0x9a(v1)` at `0x801E12C8` /
`0x801E1304`); the three words are X / Y / Z angles at `+0x94` / `+0x96` /
`+0x98`, and the ramp arm schedules one only for an angle that differs from
its live value (`beq s7,a3` at `0x801E1318` / `0x801E134C` / `0x801E1380`).
The animated renderer `FUN_8001B964` turns the object whose index equals
`+0x9A` by `RotZ(+0x98) RotY(+0x96) RotX(+0x94)` ahead of that object's
keyframe rotation (`0x8001BB40..0x8001BB88`; each helper post-multiplies,
so the object draws with `R_look * R_key` about its own pivot). The
allocator seeds `+0x9A = -1`, and the static bracket `FUN_8001ADA4` never
reads it. Every captured state that holds a look names object `0` - the head
of a field rig - so this is how a cutscene turns a head toward a speaker:
`cort_evolved_pre_battle`
holds Vahn's and his party's at `X = -412`, looking up at the wall; the
casino counter clerk's is turned `Y = -512`. The op is common - the
[field-op census](../tooling/field-op-census.md) finds it in most town and
dungeon scenes.

Port: [`engine-field::actor_look`](../../crates/engine-field/src/actor_look.rs)
holds each actor's look and its ramps (ticked at the frame step, reset on a
scene entry); `CC F8 45 ..` lands on the player through the same stand-in
context `CC F8 40` / `CC F8 C2` use. `World::actor_look` answers per actor,
and both play hosts fold it into the pose with `actor_look::apply_look`
before they skin the mesh - the native window's player rig and NPC pose
cache (the look rides the cache key), the browser page's player rig and its
NPC `live_bones` (the look rides the clip-state generation, so a head turns
on a held frame).

#### Sub-9's tristate

| Bit `0x02000000` | Bit `0x01000000` | Path |
|---|---|---|
| clear | clear | write/ramp `_DAT_801C6EA4 + 0x4A` |
| clear | set | player-relative: write/ramp `value + player_anchor[+0x16]` into `+0x4A` |
| set | (ignored) | delta: write/ramp both the target slot **and** the delta global `_DAT_8007BCAC` |

Every path advances 6 bytes. In the cutscene-dialogue overlay's copy of the
dispatcher (`overlay_cutscene_dialogue_801de840.txt`, at the
`_DAT_1f800394 & 0x1000000` test) the bit-24 arm is the player-relative write,
not an absolute jump: `opurud`'s entry script reaches its op-`0x44` at `+0x7A`
with bit 24 set, unreachable under a jump arm. A VM that parks on a sub-9 ramp
stalls `conc3` `P2[10]` on its `4C 49` and never sets `0x3E5`.

"Write/ramp" is the `ticks` operand (`[4..6]`): zero stores, anything else hands
each store to the property-ramp pool (`FUN_8003C5F0`), which lerps the word from
its live value over that many frame steps. The delta arm ramps `_DAT_8007BCAC`
as a word to `target - player[+0x16]` (`0x801E14D8..0x801E150C`) and `+0x4A` as
a halfword to `target` (`0x801E1510..0x801E152C`); the player-relative arm
ramps `_DAT_8007BCAC` to `target` (`0x801E1564..0x801E1588`) and `+0x4A` to
`target + player[+0x16]` (`0x801E15B4..0x801E1760`); the neither-bit arm ramps
`+0x4A` alone (`0x801E1608..0x801E162C`). The endpoints are read at the op, so a
footing on a bobbing floor tier carries its phase into the end value. `concnow`'s
door-hop record runs `2E 18 2E 19 4C 49 0A 00 F0 00`: a 240-step delta ramp the
`concnow_field_door_hop` film shows climbing about a unit a vsync to `266`, with
bit 24 holding the per-frame easing off the word. Port: `CameraRig::offset_ramps`,
ticked with the frame-delta timers (`World::tick_field_timer_actors`).

### 0x4C nibble A - skip on a flag bit

Sub-0 reads `ctx.flags`, sub-1 `ctx.local_flags`, sub-2 the scratchpad word
`0x1F800394`. Bit SET -> the [relative skip exit](#the-relative-skip-exit)
over operand `[2..4]`; bit CLEAR, or sub-3..`0xF`, -> advance 5 bytes. The
asm dispatches on the sub-op first (`0x801e2568`), so sub-3..`0xF` skip both
the bank check and the skip. The shipped uses pair it with the op it steps
over: `town01` P0[35]'s `CC 00 A0 00 05 00` skips the 3-byte `JmpRel` after
it, and `jouinc`'s camera bands (`CC <ch> A1 0A 1D 00`) skip 27 bytes of
animation set-up.

Aimed across contexts the op reads the target's words and its skip stays
relative, as every other arm's does: it is not a wait. `town01` `P2[4]`
closes Mei's door that way - `CC 01 A0 00 05 00` lands on the close sequence
past the `26 1D 00` while the door's bit 0 is up, and `CC 01 8C 18 00` runs
the close only once the door's swing has moved its cursor. A cutscene runner
that forced the fall-through left the door open behind her.

### The system-flag waits

`4C C5` / `4C C6` hold the script until system flag `idx` is set / clear. The
VM asks `FieldFlagsHost::system_flag_wait_released`, whose default - and the
world host's answer - is retail's `FUN_8003CE64` test.

The shipped waits are on `0x0A`, `0x0B`, `0x556` and `0x557`, and no field
script raises most of them: the record clears (or sets) the flag, stages a
prescript record with op `0x34` sub-3, and waits for that record's **move-VM
program** to flip it with ext sub-op `0x1C` / `0x1D` (`2F 1C <idx>` /
`2F 1D <idx>`, the `FUN_801D362C` arms at `0x801D3DF4` / `0x801D3E08`). Every
bundle-MAN wait's scene carries that raiser in its stager table. `town01`
P2[25] is the shape: `60 0A`, `B4 29 30 09` (stage record 10), `4C C5 0A 00`;
record 10 waits `0x1E`, runs `2F 1C 0A`, then spins on `2F 13 0A` until the
script's own `60 0A` lets it spawn its tail.

The native writers of the same flags, all in the field overlay (PROT 0897):

| Writer | Flag | Sites | Port |
|---|---|---|---|
| Move-VM ext `0x1C` / `0x1D` | operand | `0x801D3DF4` / `0x801D3E08` | `MoveHost::ext_set_flag_bank` / `ext_clear_flag_bank` on the world |
| Scripted-scene actor `FUN_801D4A60` | `0x0B` | set `0x801D4F50`, `0x801D52C0`; clear `0x801D4C6C`, `0x801D4EB0`, `0x801D51F4`, `0x801D5514` | `engine-field::field_actor_program` (`FLAG_PLAYER_BUSY`) |
| Travel arts `FUN_801EE094` / `FUN_801EE328` | `0x0B` | set `0x801EE108` / `0x801EE39C` | `engine-field::travel_art_actor` |

The remaining `FUN_8003CE08` / `FUN_8003CE34` callers take a computed index
(a script operand, an actor word, a table entry) or a fixed one other than
these four; no `jal` to either helper outside the field, menu, dance and arena
overlays and `SCUS_942.54` exists.

The wait is a timed park in every runner, as `4C CD` is: the field loop and
the channel runners resume at the op, the inline-dialogue runner parks the talk
on it, and the cutscene timeline holds it (counted against its anti-hang cap,
which completes a record whose raiser never runs). The raising parts tick in
the frame tail's VRAM step (`World::step_field_vram_effects`, which runs
`World::step_ambient_fx`), not in `SceneHost::tick`: every play host and
`BootSession` run it, and any other headless driver owes
`SceneHost::step_headless_frame_tail` after each tick. Without it the
timeline holds on the wait until the cap completes the record, and the
record's tail never runs - `garmel` P2[12] stages record 2 with
`B4 1D 30 01`, parks on `4C C6 0A 00`, and lost its `3E FF 09` Zeto fight
that way. The disc-gated test
`crates/engine-scene-host/tests/system_flag_wait_raisers_disc.rs` pins the raiser
census, `town01` record 10's raise, and that every partition-2 wait a
cold-entered timeline reaches is passed under the tail.

### The relative skip exit

`LAB_801E360C` is the exit every conditional-skip arm of `0x4C` shares
(nibble A, `4C 8B` / `4C 8C` / `4C 8D`, `4C D1`, `4C DC` / `4C DE`, `4C EB`;
`4C 8D` enters one instruction early at `0x801E3608` to point `a0` at its
operand, and `4C E4` enters at `0x801E3614` with the halfword already in
`v0`, as op `0x4D` does):

```text
801e360c  jal  0x8003ce9c        ; v0 = signed halfword at a0 (the arm's operand + 2)
801e3614  addiu v0,v0,-0x2
801e3618  j    0x801e3624
801e361c  _addu s8,s8,v0         ; s8 += skip - 2
```

Each arm has already advanced `s8` past its own bytes (`s8 += 5`, plus the
one the extended header adds at `0x801DE94C`), so the skip lands at
`end_of_instruction + skip - 2`. It is not an absolute target: read as one,
`CC 00 A0 00 05 00` would jump to offset 5 of its record. The whole table of
the dispatcher's branch encodings, and the disc-wide test that holds the
port to it, are in [`script-vm.md`](script-vm.md#branch-encodings).

## Nibble 9: floor-height ladder

The tick output of `4C 90..92` goes to `0x1F800314 + 0x48 + rung * 2` =
`0x1F80035C + rung * 2`: the scene's 16-entry `i16` floor-elevation ladder -
the one `FUN_8003AEB0` fills from the MAN header, `FUN_80019278` interpolates
for ground height, and `FUN_8003A55C` adds to every placed object's Y
([`field-locomotion.md`](field-locomotion.md#where-the-collision-grid-comes-from)).

| Op | What it does |
|---|---|
| `4C 9E` | Installs all sixteen rungs: `-words[i]` into `0x1F80035C + i*2`. Its loop (`0x801E24F8..0x801E2538`) also stores each raw word into the MAN-header ladder at `*(_DAT_8007B898) + 2`, the copy that the camera composer `FUN_801DAB90` uses for its floor sample, so an installed ladder moves the follow camera. |
| `4C 90..92` | Makes one rung oscillate via `FUN_801DDE34` (live rungs only, so the camera does not follow). |
| `4C 9F` | Retires every oscillator: `func_0x8003CF40(_DAT_8007C34C, &LAB_801DA930)`, then PC += 2. This removes the oscillators and does not wait. |

`jou`'s scene-entry script is the clean example. `P1[0]` installs the linear
ramp `i * 0x20` with `4C 9E`, sweeps with `4C 9F`, re-installs a second ramp,
then issues `4C 90 <rung> 50 00 16 00 <phase> 80` over consecutive rungs -
period `0x50`, amplitude `0x16`, and a burst-arm word whose count rises by ten
per rung: a travelling wave across the ladder, the organic Seru interior's
undulating floor. `jou` carries 57 such sites and `concnow` 34; `concnow`'s
entry script installs a ladder about a thousand units off the one its MAN
header ships.

Two of the three oscillator sub-ops are dead. `FUN_801DA930` seeds its phase
from `+0x6C + 1`, so sub-`1` and sub-`2` land on phases 2 and 3 - and only the
phase-1 arm decrements the tick's outer loop counter, so those phases spin
forever. Nothing ships them: `4C 91` / `4C 92` occur in none of the 101
extractable scene MANs, while `4C 90` occurs 180 times across 19 scenes.

### What a moving ladder moves

Three readers see the live rungs:

- **The ground pass.** PROT 0900's per-cell emitter `FUN_801F6D48` takes each
  ground cell's four corner tiers through the ladder every frame it draws, so
  the ground deforms **per vertex** - `jouina`'s pulsing path, `concnow`'s flesh.
- **The decoration sweep** (`FUN_801F7088`) places each terrain / decoration
  cell at its corner-block floor term once per frame, so a whole mesh rides up
  and down. It skips every `flags & 4` record (`0x801F7580..0x801F758C`), so
  **placed objects are not on it**.
- **The floor sampler** `FUN_80019278`, so the player walks the same shape and,
  through the settle's every-frame glide, rides it while standing.

A placed object is an actor, and its Y is written once. `FUN_8003A55C` (bound
objects, at scene init) and the window sweep `FUN_801D7B50` (the rest, on every
re-plan) both store `ladder[nibble] + y_off` into the spawn record
(`0x8003A62C..0x8003A64C`, `0x801D7CF4..0x801D7D14`). Their template at
`0x80073E70` (handler `FUN_8003BC08`, flags `0x8082`) sets neither height-arm
bit (`0x20200`) that would make the per-frame driver re-sample the floor. So
when `concnow`'s system script lifts rungs 1..3 by up to about 1300 units after
the init sweep, the bound objects on those rungs stay where they spawned.
The exception is an object whose bind prologue raises the floor-follow class
(`31 11`): the actor tick re-samples its floor every tick it is in view, so it
rides the ladder like the ground. `rikuroa`'s summit cliff is one
([renderer.md](renderer/vram.md#field-static-object-placement-town01)).

On `jouina` and `concnow` almost every moving vertex is ground: `concnow`'s
animated rungs touch about 3500 ground vertices against about 120 translated
draws, and `jouina`'s touch none of its translated draws.

### Oscillators after a battle

Every MAN load runs the oscillators' retire sweep, the return from a battle
included: `FUN_8003AEB0` re-seats the live ladder from the MAN header
(`0x8003AF58..0x8003AF74`), and its inlined `FUN_8003CF40` sweeps
(`0x8003B374..0x8003B43C`) come ahead of the `_DAT_8007B8B8 == 2` branch at
`0x8003B510`, so the camera movers, the oscillators and the register ramps all
go. The scene system script's install `FUN_8003AB2C` (`0x8003BAD8`) then runs
on the same return: it kills the old system actor, spawns a fresh one at
`P1[0]`'s first opcode and runs its install slice, so a scene whose entry
script arms the oscillators arms them again. The floor keeps moving after a
fight, from the header's rest heights and the script's own phases.

A PCSX-Redux capture across a `tunnelc` fight pins it (retail disc,
`tunnelc_field_route_walk`, the formation row picked through
`autorun_battle_harvest.lua`'s `LEGAIA_WANT` with `LEGAIA_OSC_LOG`): three live
oscillators before the fight, rungs 13..15 frozen mid-swing through it; at the
sweeps' end the rungs sit at the header's `0, 0, 0` and the three are retired;
after the install three fresh ones are live; the rungs swing again once the
field is back. Port: `World::battle_return_man_sweeps` (from `finish_battle`),
then the host's entry-script reload (`SceneHost`'s post-battle return); before
it the engine kept the old oscillators beside the re-armed ones, one more set
per fight, and seeded the new set's rest heights off the old swing.

The header the loader re-seats from is the **shipped** one. The return
decodes the MAN afresh into its buffer (the asset dispatcher `FUN_8001F05C`'s
MAN arm runs ahead of `FUN_8003AEB0`), so a `4C 9E` install, which also
rewrites the resident header copy, does not survive a fight. Captures across
fights on `jou` and `jouinb` (`captures/w53-E/jou_return`, `jouinb_return`),
whose system scripts install a ladder off the one their MAN ships, log the
decode, the resident header back at the shipped words when the loader runs,
the rungs at those words through the fade, and the install back on the
field's first vsyncs, when the re-installed system script reaches its
`4C 9E`. The port keeps the shipped words beside the resident copy
(`FieldTerrain::floor_height_lut_header`) and re-seats both the live rungs and
the MAN-header copy from them.

Only `P1[0]` comes back. An oscillator armed by any other record - a story
cutscene such as `jou` `P2[2]`, `taiku` `P2[18]` / `P2[29]`, `uru` `P2[29]` /
`P2[31]` / `P2[33]` or `concnow` `P2[20]` - is retired with the rest and
stays retired until that record runs again. The disc-wide census of the nibble-9 sites by record is
`engine-scene/tests/floor_ladder_op_census_disc.rs`.

## Which sub-ops act on the resolved actor

A cross-context `CC <id> ..` reaches its arm with the target already in `s5`:
the dispatcher prologue resolves the id byte through `FUN_8003C83C` and keeps
the result there (`jal 0x8003C83C` / `move s5,v0` at `0x801DE8A8..0x801DE8B0`),
and every arm that touches an actor word addresses it off `s5`. So the sub-ops
below write or read the **named** actor, whoever runs the record:

| Sub-ops | Actor words |
|---|---|
| `35` / `36` | clip-control word `+0x62` |
| `37` | `+0x14` / `+0x16` / `+0x18` and `+0x26` from the player |
| `40` .. `45`, `48` | `+0x72`, `+0x6A`, `+0x8E`, `+0x24`, `+0x28`, the look turn, `+0x26` |
| `50`, `51` | model set, seat |
| `81` | tint `+0x74` / `+0x78` |
| `8C`, `C0` | clip cursor `+0x68` |
| `D9` / `DA` | height-law bit `+0x10 & 0x20000000` |
| `E3`, `E4` | position copy, box test of `+0x14` / `+0x18` |

The rest work on globals, the player object or the record's own flow, and the
target changes nothing. Object (partition-0) records aim these at placements
in `stone` (the Shadow Gate records hide and grow Gi Delilas with
`CC 12 40 ..`, tint him with `CC 12 81 ..`, seat Noa and Gala on Vahn with
`CC 09 37` / `CC 0A 37`), `chitei2` (the generator panels tint the switch
crew), `jiji` (the counters turn their keeper's head), `nilboa` and `vell`;
talk records do the same in `town0b`, `town0c`, `tunnelc`, `doman` and
others. The census is `crates/engine-scene/tests/object_record_placement_ops_disc.rs`.

## Port notes

The cutscene timeline and the placement channels step every cross-context
op on the resolved channel's context, and the system script steps these
sub-ops there too (`step_on_resolved_channel`; the runner table is in
[`script-vm/scheduling.md`](script-vm/scheduling.md#which-context-an-op-runs-on)). The prop runner
(`World::step_prop_interaction`) and the talk runner
(`World::drive_inline_dialogue`) run on a stand-in context of their own, so
they route the resolved-actor sub-ops above (`is_resolved_actor_4c`) onto the
named placement's channel (`step_npc_word_op`); stepped on the stand-in, the
named NPC never hid, moved, tilted or turned its head.
`4C 37` hands the copied heading to the actor's heading seat as `4C 48` does,
so a placement it lands on faces the player's way.


The dispatcher lives in `legaia_engine_vm::field` (`step/menu_ctrl/`), with one
`FieldHost` hook per sub-cluster implemented by `engine-core`'s
`FieldHostImpl`; per-feature homes include `field_actor_reflect`,
`field_actor_clone`, `morph_weight_apply`, `casino_coin_bank`,
`escape_timer::EscapeTimer`, `region_encounter` (step-counter reroll) and
`world::camera_hooks` (camera-zone requests).

## Evidence

- Dispatcher bodies: `ghidra/scripts/funcs/overlay_0897_801de840.txt`,
  `overlay_world_map_801de840.txt`, `overlay_cutscene_dialogue_801de840.txt`.
  All arm addresses above are from the disassembly, not the decompiled C.
- The ambient emitter at `0x801D6058` is a **phantom-VA** case: an unrelated
  93-instruction routine occupies that address in another image and reads
  nothing at `-0x47ac`. Cite the 145-instruction field body
  (`overlay_cutscene_dialogue_801d6058.txt` /
  `overlay_cutscene_mapview_801d6058.txt`).
- Reference sweeps: `find-gp-relative-refs.py 0x310 0x312` (`$gp = 0x8007B318`)
  for `4C CF`'s pair and `--va 0x8007b5f0` for the octant, over `SCUS_942.54`
  and every based overlay image. Both are `lui`+store / `gp`-relative forms
  that an absolute-word scan cannot see.
- Disc counts come from the [field-op census](../tooling/field-op-census.md)
  (`asset field-op-census extracted/PROT --only 2E --context` over all 203
  carriers for the bit-22 sites, cross-checked against an independent walker),
  taken at decoded instruction boundaries; for `4C D8` the walk and a raw
  byte-pair scan agree carrier by carrier.

<details><summary>Readings that turned out wrong</summary>

- **Bit-22 site count.** A count of fifteen came from testing flag bank and bit
  rather than the literal operand; the decoder masks (`bit = operand & 0x1F`),
  so other operands also reduce to bit 22, all inside already-desynced records,
  and the fifteenth needed op `0x30` (a TEST) counted. The real count is eight.
- **`4C 82`** was once a "party-page inventory mirror"; **`4C 81`**'s operands
  were once "model id + animation frame"; **`4C C4`** was a "sub-tile
  broadcast"; **`4C CF`** a "position broadcast"; **`4C CD`** a "script-context
  allocation" (the lookup read as an allocation); nibble 2 a
  "party-view-swap"; nibble 9 a "fade family" (the tick's destination had not
  been resolved).
- **`4C 83`** was given a post-loop `_DAT_8007B630 = col_start` trailer - those
  are the next arm's bytes (`4C 84` at `0x801E2134`), never reached.
- **`4C E3`**'s player-only scroll refresh was read as "syncs to the active
  camera".
- **`4C E4`** was read with the tile-centre formula for all four corners, a
  9-byte length, and `0x801E3614` as a halt helper.
- **`4C E5`** was read as an XP add clamped to `[0, 9999999]` with a party-stats
  refresh.
- **`4C EB`**'s operand was read as an absolute target, which sent every missed
  lookup into a record-header byte.
- **`4C 43` / `4C 44`** were read as absolute jumps because the decompiled C
  renders the shared exit as a `return` of the operand; on the disc that would
  restart `taiku` P2[16] at its first byte on every pass.
- **`4C 89`**'s "FUN_801E3620 dispatch" was Ghidra rendering an internal
  `goto code_r0x801e3620` label.
- **`4C 52`** (TAKE_ITEM) was read as a menu poll that halts, with `0x100` as
  success - both decompiler artifacts
  ([`ghidra.md`](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims)).
- **`4C 49`**'s absolute-jump arm read from the 0897 dump does not apply to the
  New-Game opening's cutscene-dialogue copy (live probe on `opurud`).
- **`4C D2` / `D6` / `D7` / `4C 87` / `4C 9F`** were read as halts; each
  advances, the `4C 87` / `4C 9F` advance sitting in the retire call's delay
  slot.
- **`4C D8`**'s operands were read as raw pool slots against the battle
  effect-model library, and its `+0x3C` / `+0x3E` as kind / variant; an
  event-script census of it once reported non-zero only because a one-sector
  prescript entry was read under the superseded PROT entry size and ran into
  the neighbouring bundle MAN (see [`prot.md`](../formats/prot.md)).

</details>

<details><summary>Captures</summary>

- **Reflection controllers.** A retail `conc` -> `conc2` crossing with exec
  breakpoints on `FUN_801E573C` and `FUN_801E5154`
  (`scripts/pcsx-redux/autorun_w6c_spoke_walk.lua`, `LEGAIA_MIRROR=1`) shows all
  three of `conc2`'s controllers spawned on one entry frame with no pad input,
  each returning into the arm (`ra` `0x801E227C`), each with words
  `(0, 0x3700, 37, 98, 46, 110)`: `P1[1]` reflects the player, `P1[4]` / `P1[5]`
  reflect the actors placed at `P1[2]` / `P1[3]` (targets `0x2A` / `0x2B`, the
  scene's global record indices). With the player held by tile poke, every tick
  whose source stood inside the rect wrote the mirrored pose (132 of 132 tick
  pairs) and every tick outside left the image (194 of 194); a player poked to
  the centre of tile 41 reads as tile 42 in the rect test.
- **Clear colour.** `teien_field_run` reads `(16, 49, 107)` in the sea with no
  primitive covering it in either ordering table; the same capture shows the
  dusk cycler's H/S/V adds on rows 505..507.

</details>

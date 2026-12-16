# Field script VM: the fourth flag bank

Part of [the field script VM](../script-vm.md): the extension opcodes, live position tests, spoke arrival writes and the flag census tooling.

The default arm of the dispatcher checks `*pbVar43 & 0x70`:

- `0x50`: `func_0x8003CE08((*pbVar43 & 0x8F) << 8 | pbVar43[1])` - **SET bit**.
- `0x60`: `func_0x8003CE34(...)` - **CLEAR bit**.
- `0x70`: `func_0x8003CE64(...)` - **TEST bit** (returns `0xFF` if set, `0` if clear). A set flag jumps `s8 + 2 + LE16(pbVar43[2..4])` - relative to the end of the index byte - and a clear one advances 4 (`0x801E35E8..0x801E3620`).

The route is `opcode & 0x70`, so `0x58..0x5F`, `0x68..0x6F` and `0x78..0x7F` are SET / CLEAR / TEST with a high index nibble like their `0x_0..0x_7` siblings. Every byte the arm reads is off `pbVar43`, the opcode pointer, which the cross-context prelude does not move: on the extended form `0xD0..0xFF` the index byte is the target-id byte, and only the PC (`s8`) counts the prelude's step. No shipped script carries an extended flag op outside the `FF FF ..` filler records.

The flag-op cluster's helper calls sit at fixed VAs shared by **every**
slot-A sibling's copy of the dispatcher (disc-byte-verified `jal` words in
PROT 0897 at file `+0x14D78/+0x14DA0/+0x14DC8`): SET `jal` at `0x801E3590`
(return `ra 0x801E3598`), CLEAR at `0x801E35B8` (`ra 0x801E35C0`), TEST at
`0x801E35E0` (`ra 0x801E35E8`). At these sites register `s0` holds
`pbVar43` (the VA of the current opcode byte in the script buffer) and
`s8` holds the running `pc_offset` (the byte offset the dispatcher was
entered with) - the anchor the runtime provenance probe
(`autorun_flag_reader_watch.lua`) uses to attribute each live flag
set/clear/test to its exact bytecode offset. Three secondary TEST call
sites (`jal`s at `0x801E26B4`/`0x801E28A0`/`0x801E28BC`, the high-byte /
gate op families) use different register allocation; the probe recovers
the op pointer there by scanning the saved registers for a pointer whose
bytes decode as the matching op + operand.

The three SCUS dispatchers all operate on the **same bitfield array based at `0x80085758`**:

- The disassembly of `FUN_8003ce64` (TEST) is `lui v1,0x8008; addiu v1,v1,0x4140` (`v1 = 0x80084140`) then `lbu v1, 0x1618(v0)` with `v0 = (idx >> 3) + v1`, i.e. the byte address is `0x80084140 + 0x1618 + (idx >> 3)` = `0x80085758 + (idx >> 3)`. Each does `index >> 3` to pick the byte and `0x80 >> (index & 7)` to pick the bit.
- So the `0x5x/0x6x/0x7x` opcode space encodes a 12-bit operand: the low 4 bits of the opcode plus the next operand byte form an 8-bit (1-byte) flag index - but with the "extended" prefix bit (0x80) preserved into the high bits, the addressable space is 12-bit, suggesting per-script-context banks within the same array.
- The base is `0x80085758` itself: the Ghidra symbol `DAT_80085758` is `0x80084140 + 0x1618`, and the array is indexed directly from there. The `0x1618` displacement is not applied a second time (which would give `0x80086D70`).

This is a **fourth flag bank** (per-script local at `ctx[+0x62]`, 32-bit globals at `_DAT_1F800394`, ctx flag word at `ctx[+0x10]` are the other three). It is **not** a wholly separate region: base `0x80085758` falls inside the story-flag RAM window `0x80085600..0x80085800` (at `+0x158`) and the bank extends past `0x80085800` (flag indices up to ~`0xFFF` reach `0x80085758 + 0x1FF`). In a retail SC save block the bank therefore lives at SC offset `0x1618` (= `0x200 + (0x80085758 - 0x80084340)`, via the `SAVE_GAME_DATA_RAM_BASE` formula in `crates/save`), overlapping the story-flag bitmap (`SC 0x14C0`, 512 bytes) and continuing to the inventory array (`SC 0x1818`). Seeding the engine's `World::flags.system_flags` from `sc_block[0x1618..0x1818]` reproduces the live bank as of the save.
Note this bank is **not** sufficient on its own to drive a scene's collision: see [`field-locomotion.md`](../field-locomotion.md) - the `0x4C` nibble-7 wall paints reached through it are story-conditional collision *deltas*, not the base walkable grid.

Decompiled bodies:

```c
// 0x8003CE08 (SET):
(&DAT_80085758)[(int)idx >> 3] |= (byte)(0x80 >> (idx & 7));
// 0x8003CE34 (CLEAR):
(&DAT_80085758)[(int)idx >> 3] &= ~(byte)(0x80 >> (idx & 7));
// 0x8003CE64 (TEST):
return ((&DAT_80085758)[(int)idx >> 3] & (0x80 >> (idx & 7))) ? 0xFF : 0;
```

Effective opcode space therefore includes the explicit 0x21-0x4F range *and* any byte whose high nibble is 0x5/0x6/0x7 (potentially 192 more "wide" opcodes routed to three SCUS dispatchers).

The MSB-first bit order is pinned at byte level against a live story beat: across
the rikuroa pre/post-Caruban save states, bank byte `0x80085780` flips
`0x43 -> 0x63` exactly when spine flag `0x142` sets - the changed bit is `0x20 =
0x80 >> (0x142 & 7)`, and no neighbouring byte moves. The same state corpus
confirms flags are cleared as well as set across the story (e.g. the
`0x150..0x154` band drops between the Sebucus and Karisto eras). The
`idx >> 3` shift is an `sra`, but every dispatcher-constructed index is positive
(`(opcode & 0x8F) << 8 | operand`, max `0x8FFF`), so the arithmetic/logical
distinction only matters for the move-VM's i16 wait-operand (see
[memory-map.md](../../reference/memory-map/gp-globals.md#debug-flags)).

Not every flag a C1/C2 gate names ever gets written: `0x482` (the `map01`
mist-wall C1 gate) has no writer that ever fires - a byte write-watch across the
whole post-Zeto beat (probe `autorun_flag_writer_watch.lua`) sees only the
`0x484` re-latch touch its byte, and the flag reads clear in every catalogued
state through the Karisto era. Such gates simply pass forever; see the
`0x482`/`0x63A` rows in
[open-rev-eng-threads.md](../../reference/open-rev-eng-threads.md). Neither
`koin` gate is that class: `0x5D6` (the `koin4` gate) is a script self-latch
whose SET sits behind the record's text, and `0x50A`'s writer is native
minigame-overlay code the script census cannot see
([native flag-bank writers: the minigame result toggle `0x50A` + the `0x5D6` negative](flag-writers.md#native-flag-bank-writers-the-minigame-result-toggle-0x50a--the-0x5d6-negative)).

<a id="a-system-flag-can-be-a-live-position-test-not-progress"></a>

## Position flags

A flag the census reports as "set in one scene, tested in another" is usually a
progress latch, but the same ops build a **continuously re-evaluated predicate**
when the entry script's per-frame body owns them, and the two are
indistinguishable from a single mid-visit save.

`conc`'s `0x6DE` is the worked case, measured with a bank-byte write watch plus
exec breakpoints on the SET / CLEAR helpers armed from the memory-card load
screen across a cold entry (`scripts/pcsx-redux/autorun_w5a_flag_watch.lua`;
each write is placed by the dispatcher's **pc offset** in `s8` at the helper
call - `FUN_801DE840` keeps the offset in `s8` (`move s8,a1`) and the op
pointer in `s0` (`addu s0,a0,s8`), so `s8` is an offset into the executing
record, not an address - matched against the record disassembly):

1. the save block's restore seeds the bank while the load screen is still up;
2. the scene load clears `0x6DE` **twice** before the field mode word settles -
   from `P1[1]`'s spawn prologue at `+0x0010` and from the `P1[0]` entry script
   at `+0x0018`;
3. from the first field frame on, `P1[0]`'s per-frame body re-runs its
   `CD F8 0A 0E 33 48` player bounding-box test at `+0x0100` and takes the
   outside arm's `56 DE` SET at `+0x010B`, once every other frame, for as long
   as the player stands outside tiles `10..=51` x `14..=72`.

Forcing the player inside that box mid-run stops the SET on the next pass and
nothing writes the flag again, which is what makes it a predicate rather than a
latch: the flag's value is a property of where the party is standing. It is the
`C2` gate on `conc`'s door records, so what it really encodes is "the party is
not in the plaza". A capture therefore cannot be read as evidence about what the
entry *ran* - `conc`'s entry both clears and re-arms it - and the engine's own
cold entry at entry point 0 stands inside the box, where retail writes nothing
either. Pinned both ways by
`crates/engine-scene-host/tests/conc_flag_6de_position_latch_disc.rs`.

The port consequence is the anchor these tests read. Retail resolves the
cross-context target `0xF8` to the live player object on every evaluation; the
engine's ctx-`0xFB` system context has no position of its own, so
`World::sync_field_ctx_player_anchor` re-seats it from the player actor before
each frame slice. Seeding it once at scene load is not equivalent: the script
buffer's install resets the context to the origin, tile `(-1, -1)` is outside
every authored box, and every `CD F8` gate in every scene's per-frame body -
`0x6DE` here, the camera-parameter gates elsewhere - then answers "outside" for
the whole visit.

A box test aimed at any other actor resolves that actor the same way
(`FUN_8003C83C`), and the `0x4D` arm reads **its** `+0x14` / `+0x18`. The
engine steps such an op on the target's channel, with a placed NPC's live
field position (`World::step_field_cross_context_bbox`): stepped on the
player-seated system context, `nilboa`'s `CD 31` (the leader **or member
`0x31`** in `(53..55, 62..64)` raises `0x4F2`, the boulders' push gate) read
the player, and the flag fell the moment the leader swapped away from the
box. Pinned by engine-core's `system_bbox_target` integration test.

A spawned record's `CD F8` reads the player the same way, not the record's
own context. `conc3`'s ceremony record `P2[10]` clears `0x527..0x52E` at
`+0x180C` and re-runs the system loop's plaza test inline (`CD F8 00 00 38 48`
at `+0x181E`), raising the room bit `0x528` at `+0x184D` while the party
stands in the plaza; the system loop runs no pass under the record, so that
is the bit's only writer until the record ends. Stepped on the record's
context the test read the record's words, answered "outside" and left the bit
down (`conc3_mist_night_free`). Pinned by engine-core's
`a_timeline_box_test_on_the_player_reads_where_the_player_stands`.

Not every `CD F8` arm is a predicate. `conc3`'s own loop raises `0x6DE` on the
outside arm of `CD F8 0A 0E 33 48` at `+0xAC` and nothing in the scene lowers
it, so there the bit is a latch: up once the loop has run a pass with the
party outside the plaza box.

<a id="what-arriving-in-a-spoke-writes"></a>

## Flags written on arrival

The region story-flag families are C1/C2 gates on partition-2 records, and a
family's SETs come from the records a visit plays - walk-on beats, talks - not
from the scene load. A tile-poke route with the SET / CLEAR helpers under exec
breakpoints (`scripts/pcsx-redux/autorun_w6c_spoke_walk.lua`, from card-boot
states) crosses into each spoke and logs every write of the arrival: the scene
load, the entry script and the first field frames. Each write below is placed
by its pc offset in the executing record (`s8`) and carries the bank bit as it
stood before the write. Writes in the ambient one-hot selector band
`0x19B..0x1AA` and in the `0x526..0x52E` band every entry clears and one exit
record re-sets are left out; they fire in every scene.

| Route (start state) | Arrival scene | Writes on arrival, in order |
|---|---|---|
| `tunnelb` `(12, 105)` (`tunnelb_field_card_boot`) | `rayman` | SET `0x491` at `+0x18` (already set), CLEAR `0x5A8` at `+0x28`, CLEAR `0x57F` at `+0x54` |
| `retock` -> `map02` -> `ropeway` `(30, 38)` (`retock_field_card_boot`) | `station` | nothing outside the two bands |
| `chitei2` -> `deroa` -> `map03` `(68, 17)` (`chitei2_field_card_boot`) | `station3` | SET `0x498` at `+0x18` (already set) |
| `doman` -> `map03` `(92, 52)` (`doman_field_card_boot`) | `bubu2` | SET `0x497` at `+0x36` (already set) |
| `chitei2` -> `deroa` -> `map03` `(92, 52)` (`chitei2_field_card_boot`) | `bubu1` | SET `0x497` at `+0x1C` (already set), CLEAR `0x57F` at `+0x6C` |
| `doman` -> `map03` `(66, 114)` (`doman_field_card_boot`) | `deroa` | SET `0x49B` at `+0x18` (**clear before**: the first arrival), CLEAR `0x60E` at `+0x65` |
| `chitei2` `(50, 18)` (`chitei2_field_card_boot`) | `deroa` | SET `0x49B` at `+0x18` (already set), SET `0x01F` at `+0x46`, CLEAR `0x60E` at `+0x65` |

Three things follow:

- No gate family fires on arrival. `rayman`'s `0x201 -> 0x1FB -> 0x200 ->
  0x1FC` chain, `bubu2`'s requires-all chain, the `station` / `station3` gates on
  `taiku`'s `0x38F` and `deroa`'s `0x3E1`-gated descent all belong to records a
  visit has to play. Their SET order needs a human play-forward (or a scripted
  one that walks each beat's tile and answers its text), which a door poke does
  not give.
- **The `0x49x` word at `+0x18` is an arrival latch**, written by each spoke's
  entry script whether or not it is set: `0x491` (`rayman`, and `ropeway`),
  `0x492` (`stone`), `0x497` (`bubu1` / `bubu2`), `0x498` (`station3`),
  `0x49B` (`deroa`) - with `retock`'s `0x493`, `nilboa`'s `0x499` and `doman`'s
  `0x49C` from the entry families already measured. Only the `doman`-era route
  into `deroa` finds it clear, so the endgame saves re-assert latches they
  already carry.
- `map03`'s entry keeps a one-hot story-stage word. From the `doman`-era save
  it clears `0x570` and sets `0x56D`; from the endgame save it clears `0x56D`
  and sets `0x56E`. The story state also picks which `bubu` the one door tile
  `(92, 52)` leads to: the `doman`-era save lands in `bubu2`, the endgame save
  in `bubu1`.

<a id="disc-wide-system-flag-census-tooling"></a>

## Flag census

An overworld progress gate reads a SYSTEM flag (`0x7x` TEST) in one scene, but the **setter** that opens it (`0x5x` SET / `0x6x` CLEAR) almost always lives in a *different* scene's MAN. To resolve a gate to its writer, `legaia_engine_scene::man_census` walks the flag ops out of the decoded MAN:

- `walk_partition_gflag_sites` reports every flag site in a MAN partition at real opcode boundaries, tagging each with its bank (`FlagBank::Scratchpad` for the `0x2E`/`0x2F` global ops, `FlagBank::System` for the `0x50..=0x7F` ops), the full flag number (`(lead & 0x8F) << 8 | operand` for system flags), and the SET/CLEAR/TEST kind.
- `system_flag_census` runs that walk over **every** CDNAME scene's MAN across all three partitions and returns `flag -> [(scene, partition, record, op, kind)]`, sorted by flag number - the setter-vs-gate map the progress-gate RE consumes.

CLI: `legaia-engine man-scripts --scene <name> --gflag-partition <N>` lists both banks for one scene; `legaia-engine man-scripts --system-flag-census` runs the disc-wide census. The flag-index arithmetic mirrors the dispatchers above, and the engine's own bit helpers are `World::system_flag_set`/`_clear`/`_test`.

<a id="shipped-scene-scripts-carry-developer-flag-setting-menus"></a>

### Developer flag menus

Not every clean SET in a scene's MAN is a story writer. Several shipped
records hold a **debug picker whose options write that scene's own story
flags**, and once the walk crosses text
([text segments and pickers are strides of the stream](man-format.md#text-segments-and-pickers-are-strides-of-the-stream)) the census
surfaces them alongside the beats. They are genuine instructions - they
decode at real boundaries and their operands are the scene's real flags - so
neither the decode-coherence bit nor the text-alias marker separates them.

Their own text names them. `map01` P1[2]'s option labels read `???` and
`Clear all flags`; `geremi` P1[1]'s read `Set all flags` / `Clear` / `Exit`;
`keikoku` / `suimon` / `town0b` / `town0c` label theirs `=Exit=` / `=Back=`
and `End flag setting`; `doman` P1[2], `kor5` P1[22] and `jou` P1[6] use the
plain triple `On` / `Off` / `Exit`. The shape behind the labels is uniform:
the label list's `0x00` terminator and the record's `0x21` stop, then one
**arm** per option - a run of flag ops terminated by an unconditional `0x26`
`JmpRel` back to the picker. An arm carries ordinary ops between its writes
(`geremi`'s Set arm runs an `0x39`, its Clear arm a `4C 52` `TAKE_ITEM`), so
the block is walked with the decoder's own widths rather than a byte stride.

```text
1F "On" 00  1F "Off" 00  1F "Exit" 00  21
51 42  26 07 00      <- ON  : SET   0x142, jump past the OFF arm
61 42  26 02 00      <- OFF : CLEAR 0x142, jump to the continuation
```

Two arms side by side is the discriminator, because a beat that sets a flag
and clears the same flag two instructions later is a toggle, not a latch.
A story writer's own `SET … JmpRel` back to its gate test is a *single* arm -
`doman` P1[15]'s Usha briefing latch is exactly that - and stays unflagged.
Engine: `man_field_scripts::debug_flag_menu_arm`, surfaced as
`GFlagSite::debug_menu` / `FlagCensusSite::debug_menu`; the census consumers
drop those sites before attributing a gate.

The widest of them is `rikuroa`'s streaming carrier, whose P1[10..12] each
carry a `Clear`-labelled picker with a nine-flag Set ladder
(`0x281..0x286`, `0x142`) and its mirrored Clear ladder (plus `0x2C9`) -
the beat-state editor for that dungeon. Those three records are **not** the
Caruban-beat writer, which is the post-victory record P2[50]: one `51 42`
followed by the staged-marker clear `62 89` and ordinary choreography, no
jump and no second arm.

The named scenes are a floor, not a count. They are the menus whose labels
name them; `dolk2`'s streaming carrier (`P1[1]`) and `dolk` `P1[26]` carry
the same toggle, and over every carrier the classifier marks 2,500 flag sites
in 74 scenes - many of them `P1[0]` entry records whose labels nobody has read.

This is the second debug affordance in the flag bank - the first is the
pad-driven flag editor resident in the field overlay
([native flag-bank writers: the minigame result toggle `0x50A` + the `0x5D6` negative](flag-writers.md#native-flag-bank-writers-the-minigame-result-toggle-0x50a--the-0x5d6-negative)),
which can write any index. These menus are per-scene and write named flags.

<a id="a-second-script-byte-carrier-the-streaming-variant-man"></a>

## Variant MANs

A live whole-playthrough capture (PCSX-Redux exec-bps on `0x8003CE08`/`0x8003CE34`, probe `autorun_flag_firehose.lua`) shows every story-flag write across the chapter-1 scenes returning to the dispatcher's own `0x5x`/`0x6x` arms (`ra 0x801E3598` / `0x801E35C0`, field overlay resident) - the ops above are the **only** story-flag writers observed. The remaining callers touch only low system indices: `0`/`3` staged by the world-map entity SM (`FUN_801DA51C`), `0x35` set at battle-end victory (`FUN_8004E568`) and cleared by the entity SM, `0xB`/`0xC`/`0x18` interaction/engagement locks, `0xE` by two dispatcher spawn ops.
That result is chapter-1-scoped: the mode-24 minigame overlays add native story-flag writers that are simply not resident in chapter 1 ([native flag-bank writers: the minigame result toggle `0x50A` + the `0x5D6` negative](flag-writers.md#native-flag-bank-writers-the-minigame-result-toggle-0x50a--the-0x5d6-negative)).

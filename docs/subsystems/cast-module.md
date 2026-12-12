# Cast modules: the slot-B summon and capture-class band

Every summon and every capture-class cast (Seru capture, the item-capture
Amulet, the boss cinematic specials) runs its choreography from its own small
overlay program, a **cast module**. The 64 modules are PROT entries
`0903..=0966`. The battle overlay (PROT 0898) pages one into the side overlay
window "slot B" at `0x801F69D8` and re-enters it every frame until it reports
done. A module owns the cast's phase machine, its camera, its particle
spawns, its voice cue and its damage constants, so anything that edits or
ports a special attack ends up here.

This page is the module anatomy: how an action reaches a module, the image
layout, the `ctx+0x279` phase machine, the tick ABI, the damage shapes, the
routine catalogue, and what the Rust port runs. Related pages:

- File layout and spawn records: [slot-b-module-layout.md](../formats/slot-b-module-layout.md).
- The streamed creature / texture side-band: [summon-readef.md](../formats/summon-readef.md).
- The battle action state machine that drives the band: [battle-action.md](battle-action.md),
  and its [Seru-magic summon-overlay dispatch](battle-action-helpers.md#seru-magic-summon-overlay-dispatch).
- Staged clip sequences per module: [monster-animation.md](../formats/monster-animation.md#a-special-attack-can-be-a-chain-of-entries).
- The damage wrappers and their per-module call census: [battle-formulas.md](battle-formulas.md).
- Per-arm behaviour rows and non-entry addresses: [functions/battle.md](../reference/functions/battle.md#slot-b-summon--cast-modules-prot-09030966),
  [functions/cast-modules.md](../reference/functions/cast-modules.md).
- What a player-caster port of a module has to change: [randomizer.md](../tooling/randomizer.md#the-retail-cast-route).

## At a glance

| Item | Value |
|---|---|
| Module band | extraction PROT `0903..=0966`, 64 images, one per stager-table row |
| Load base | slot B, `0x801F69D8` (shared by all 64, so a VA needs its owning entry) |
| Pager | `FUN_8003EC70(arg)`; TOC index = `arg + 0x381` |
| Summon tick dispatcher | `FUN_801F1ED4` (0898, file `+0x236BC`), table `0x801CF4EC`, row `id - 0x81` |
| Capture tick dispatcher | `FUN_801F2160` (0898, file `+0x23948`), table `0x801CF56C`, row = spell record `+1` sub-id |
| Stager table | `0x801F6734` (0898, file `+0x27F1C`), 64 words, called by move-VM opcode `0x20` through `gp[+0x714]` = `0x8007BA2C` |
| Battle context | pointer at `0x8007BD24`; module phase byte `ctx+0x279`, `ctx+0x278`, caster seat `ctx+0x13`, band timer `ctx+0x6D8` |
| Actor pointer table | `0x801C9370` (`DAT_801C9370`), eight seats: party `0..2`, monsters `3..7`, summon creature seat `7` |
| Damage wrappers | `FUN_801DD0AC`, `FUN_801DD4B0`, `FUN_801DD6B4` in 0898 |
| Port | `crates/engine-cast` (`cast_module_ticks`, `cast_arm_ticks`, `seru_magic_ticks`, `cast_module_camera`, `cast_fatal_decision`); `crates/engine-battle-vm` (`battle_cast_dispatch`, `battle_cast_cue`); band driver `crates/engine-core/src/world/battle/cast_band.rs`; spawn pool `crates/overlay-images/src/cast_effect_pool.rs` |

### The module band

| PROT | Class | Reached by | What it is |
|---|---|---|---|
| `0903..=0913` | player Seru magic | action ids `0x81..=0x8B`, `0x801CF4EC` rows 0..10 | Gimard, Theeder, Vera, Gizam, Nighto, Zenoir, Viguro, Swordie, Orb, Freed, Nova |
| `0914..=0934` | evolved / high summons and item casts | ids `0x8C..=0xA0`, rows 11..31 | Gola Gola .. Ozma; 0924 Ultimate Rave, 0925 the Spikefish flute, 0926 a null stub (id `0x98`, no tick arm) |
| `0935..=0966` | capture class (spell class byte `'c'`) | spell record `+1` sub-id `0x00..=0x1F`, `0x801CF56C` rows 0..31 | monster specials and boss cinematics: Earthquake (0935) .. Evil Seru Magic (0966) |

The spell-table side of the capture-class index is on
[spell-table.md](../formats/spell-table.md#capture-class-module-index-prot-09350966).
The three Delilas signature modules are the fully decoded exemplars: PROT
**958** (Blazing Slash `0x79`, Gi), **959** (Megaton Press `0x7A`, Che) and
**960** (Plasma Strike `0x7B`, Lu).

Module addresses below are VAs at the slot-B base, or file offsets with
`VA = 0x801F69D8 + off`. Because every image shares the base, an offset or VA
is meaningless without its module.

## How an action reaches a module

<a id="the-entry-tables-and-where-the-addresses-live"></a>

A module is a **library, not a program**: nothing inside it names its own
entry points. No entry VA appears in any extracted image as a word, a
`lui`+`addiu` pair or a `jal` / `j` target (five-form sweep,
`scripts/ghidra-analysis/find-address-word-refs.py`) except inside PROT 0898,
where they are fixed at link time. Each module has two callable routines, a
**tick** and a **stager**, and three tables in 0898 name them.

```mermaid
flowchart TD
    Q["Queued action id at caster +0x1DF"] --> C{"Spell class byte is 'c'"}
    C -- "no: id 0x81..0xA0" --> R1["row = id - 0x81"]
    C -- "yes" --> R2["row = sub_id + 0x20"]
    R1 --> PG["Pager FUN_8003EC70 loads PROT 903 + row into slot B"]
    R2 --> PG
    PG --> ST["0x801F6734 row copied to gp+0x714"]
    ST --> OP["Move-VM opcode 0x20 calls the stager"]
    PG --> T1["Summon band: FUN_801F1ED4 via 0x801CF4EC"]
    PG --> T2["Capture band: FUN_801F2160 via 0x801CF56C"]
    T1 --> TK["Module tick body"]
    T2 --> TR{"Trampoline in the module"}
    TR -- "id matches" --> TK
    TR -- "id not named" --> Z["returns 0, nothing ticks"]
    TK -- "returns non-zero" --> TK
    TK -- "returns 0" --> DN["Band exits"]
```

### Paging and the drive loop

Battle phase `0x28` routes a capture-class action to `0x6E..0x71` and pages
the module via `FUN_8003EC70(record[+1] + 0x28)`; a summon pages with
`id - 0x79`. Both arguments index the TOC at `+0x381`, which is the same
entry the tables below reach.

Phase `0x70` re-enters the module's tick **every frame and advances only when
the tick returns zero**. There is no timer and no bail-out, so a module phase
whose exit gate can never pass is a softlock
([re-do-not-re-walk.md](../reference/re-do-not-re-walk.md)).

While a module is resident, the word at `0x801F69D8` is the module's own
word 0. That is a third meaning for an address the corpus maps twice already
(PROT 0900's jump-table head, and the world-map band's `FUN_801F69D8`). A
probe watching it sees `0x001000E2` when slot B is empty (the bytes 0898's own
image holds there), then the module's word 0 at paging. Word 0 is **not** an
entry VA: it is arm 0 of the head jump table where the image has one, and the
first instruction where it does not.

### The three tables in PROT 0898

| Table | Dispatcher | Index | Entry it reaches | Battle-SM call sites |
|---|---|---|---|---|
| `0x801CF4EC`, 32 slots | `FUN_801F1ED4` | `id - 0x81`, bounded `< 0x20` | PROT `903 + row`: the tick, called directly | `0x801E4B1C`, `0x801E4C7C`, `0x801E4CA8` |
| `0x801CF56C`, 32 slots | `FUN_801F2160` (`0x801F2160..0x801F2410`, 688 B) | spell record `+1` sub-id, `sltiu v0, sub_id, 0x20` | PROT `935 + row`: a trampoline or the tick | `0x801E50C8` only |
| `0x801F6734`, 64 words | move-VM opcode `0x20` | row `i` = PROT `903 + i`, `i = 0..0x3F` | the stager | row copied at `0x801E44C8` and `0x801E4630` |

**The summon tick.** `FUN_801F1ED4` loads the caster `actor_table[ctx+0x13]`
from `0x801C9370`, takes its queued action byte `actor[+0x1DF]`, and jumps
through `0x801CF4EC`. Each arm is a hard-coded `jal` into the resident module
plus `s0 = v0`. The shared epilogue at `0x801F2128` calls `FUN_801F2410` when
`ctx[+0x27A] != 0` and returns `s0`. Id `0x98` has no arm: its slot points
straight at the epilogue, so that id ticks nothing. The three call sites in
the battle SM `FUN_801E295C` are:

| Site | Role |
|---|---|
| `0x801E4B1C` | cast start: zeroes `ctx+0x278` and the module phase `ctx+0x279`, seeds the countdown `s7[+2] = 0x78` |
| `0x801E4C7C` | per-frame re-entry; the countdown running out forces battle phase `0x36` |
| `0x801E4CA8` | proceeds only when the tick returns `0` |

**The capture-class tick.** `FUN_801F2160` derives the caster the same way,
reads `caster[+0x1DF]`, indexes the static spell table `0x800754C8` at
`id * 12`, takes the record's `+1` byte and jumps through `0x801CF56C`. Each
arm is a `jal` into the resident module plus `s0 = v0`; the epilogue at
`0x801F23D8` mirrors `0x801F2128` exactly. `jal 0x801F2160` occurs once in
0898's bytes, so one dispatcher entry is one module tick.

**The stager.** The battle SM copies the selected `0x801F6734` row into
`gp[+0x714]` = `0x8007BA2C` at `0x801E44C8` (capture class, row
`sub_id + 0x20`) and `0x801E4630` (row `move_id - 0x81`). Move-VM opcode `0x20`
calls it: `lw v0, 0x714(gp); jalr v0` at SCUS `0x80023764`, with `a0` = actor
and `a1` / `a2` = the move-table instruction's two signed halfwords. `a1` is an
arm index. 15 of the 64 stagers bound it with `sltiu vX, a1, N` and jump
through a table; the rest compare it against literals in a `beq` / `slti`
chain. `0x8007BA2C` is a code pointer, not an effect-data pointer, and the
table is bounded by byte tables below it and ASCII above.

All three indexings agree on the entry: the `move_id - 0x81` band
`0x81..0xA0` covers PROT 0903..0934, and the capture-class `sub_id + 0x20`
band covers 0935..0966.

**Identity check.** For every one of the 64 entries, the `0x801F6734` row and
the arm from whichever tick table covers it land on a function head recovered
from that image's own bytes and from no other image: all 64 stager rows, all
31 `0x801CF4EC` arms and all 32 `0x801CF56C` arms. The map rows in
[`static-overlays.toml`](../../crates/asset/data/static-overlays.toml) rest on
that test, which needs only the disc.

A module's entry can sit a few instructions **above** its prologue, where the
routine materialises the battle ctx `0x8007BD24` and the frame-delta scalar
`0x1F800393` before setting up the frame. PROT 0946 and 0953 both enter at
`0x801F69FC` with the prologue at `0x801F6A0C`. The table is the authority,
not a prologue scan.

### Capture-class trampolines

<a id="the-trampolines-are-their-own-port-and-one-cell-holds-six-spells"></a>

**21 of the 32** `0x801CF56C` arms do not call a tick body. They call a
trampoline, an 88 to 204 byte routine in the module that opens
`addiu sp, sp, -0x18`, materialises the battle ctx `*0x8007BD24`, loads the
caster `actor_table[ctx+0x13]` out of `0x801C9370`, reads `caster[+0x1DF]` and
`jal`s the tick body for that action id. An id the routine does not name
returns `a0 = 0`, so the module ticks nothing and the drive loop proceeds. The
other eleven arms (PROT 0935, 0936, 0937, 0939, 0946, 0947, 0948, 0949, 0953,
0954, 0966) point straight at a body.

The 21 trampolines name **48** `(action id -> body)` arms over 32 distinct
bodies. Eleven cells hold more than one choreography, so a dispatcher keyed on
the PROT entry alone runs the wrong one for the cell's other ids.

| Owner | Trampoline | Action id -> tick body |
|---|---|---|
| 938 (`cast_chaos_breath`) | `0x801F7A40` | `0x4E` -> `0x801F726C`, `0xB7` -> `0x801F69EC` |
| 940 (`cast_glare_divide`) | `0x801F8228` | `0x3C` -> `0x801F69F8`, `0x50` / `0xAE` -> `0x801F78B8`, `0xAC` -> `0x801F7240` |
| 941 (`cast_steal`) | `0x801F7D38` | `0x51` -> `0x801F730C`, `0xB9` -> `0x801F6A04` |
| 942 (`cast_power_up`) | `0x801F80A0` | `0x52` -> `0x801F7D34`, `0xAA` -> `0x801F69F4` |
| 943 (`cast_curse`) | `0x801F7624` | `0x40` -> `0x801F6EF4`, `0xB5` -> `0x801F6A04` |
| 944 (`cast_guilty_cross`) | `0x801F7EBC` | `0x37` -> `0x801F6A04`, `0x53` -> `0x801F7470` |
| 945 (`cast_water_column`) | `0x801F76F4` | `0x54` -> `0x801F6EDC`, `0xBA` -> `0x801F69F8` |
| 950 (`cast_rolling_flare`) | `0x801F8190` | `0x5A` -> `0x801F79F8`, `0xAB` -> `0x801F6A24` |
| 951 (`cast_chaos_flare`) | `0x801F816C` | `0x36` -> `0x801F6A20`, `0x5B` -> `0x801F77E8` |
| 952 (`cast_bloody_horns`) | `0x801F7B28` | `0x5C` -> `0x801F7118`, `0xB8` -> `0x801F6A0C` |
| 955 (`cast_white_shield`) | `0x801F92A4` | six ids, [below](#prot-0955-is-a-six-spell-cell) |
| 956 (`cast_water_hazard`) | `0x801F7E4C` | `0x71` -> `0x801F7298`, `0x75` -> `0x801F69D8` |
| 957 (`summon_effect_table`) | `0x801F9BA8` | `0x76` -> `0x801F798C`, `0x77` -> `0x801F6A14` |
| 958 (`cast_blazing_slash`) | `0x801F8E60` | `0x79` -> `0x801F6DD8` |
| 959 (`cast_megaton_press`) | `0x801F87F4` | `0x7A` -> `0x801F69F0` |
| 960 (`cast_plasma_strike`) | `0x801F8638` | `0x7B` -> `0x801F74E4`, `0xA6` -> `0x801F69D8` |
| 961 (`cast_dead_end_crisis`) | `0x801F7A54` | `0xA1` and `0xB4` -> `0x801F69D8` |
| 962 (`cast_blade_breath`) | `0x801F8080` | `0xA2` -> `0x801F7AE4`, `0xA3` -> `0x801F74A0`, `0xA4` -> `0x801F6D54`, `0xA5` -> `0x801F69D8` |
| 963 (`cast_genocidal_cannon`) | `0x801F8438` | `0xB3` -> `0x801F6A20` |
| 964 (`cast_element_change`) | `0x801F8E3C` | `0xAF` -> `0x801F88EC`, `0xB0`..`0xB2` -> `0x801F69D8` |
| 965 (`cast_doomsday`) | `0x801F7B1C` | `0xB6` -> `0x801F69D8` |

Two arm maps read against the grain of their `beq` chains. PROT 0940's `0x50`
and `0xAE` both reach `0x801F78B8` (the `beq` at `0x801F825C` and the `bne` at
`0x801F8288` land on the same `jal`). PROT 0964's second body is reached by a
**range** test (`slti v1, 0xaf` then `slti v1, 0xb3` at `0x801F8E88` /
`0x801F8E90`), so ids `0xB0`, `0xB1` and `0xB2` share it.

The port carries the map as data (`cast_arm_ticks::CAPTURE_TRAMPOLINES`,
`capture_tick_body`), and `crates/overlay-images/tests/cast_module_data_rows_real.rs`
re-derives each row off the disc from the `0x801CF56C` arm and the
trampoline's own `jal` set.

<a id="a-body-va-is-not-a-key---only-entry-body-is"></a>

**A body VA is not a key; only `(entry, body)` is.** Six trampolines send an
id to `0x801F69D8`, the load base itself: PROT 0956, 0960, 0961, 0962, 0964
and 0965. Those are six different routines, each its own image's word 0.
`0x801F6A20` is PROT 0951's Chaos Flare *and* PROT 0963's only arm.
`0x801F6A04` is an arm in PROT 0941, 0943 and 0944, frame-matching at three
different sizes (2312 B, 1264 B, 2668 B). On the summon side, five VAs cover
the eleven player-Seru arms, and `0x801F69D8` alone is the arm for six of them
(PROT 0903, 0904, 0905, 0908, 0911, 0912). Anything that resolves a body (a
dispatcher, a damage-shape lookup, a port tag) carries the owning entry beside
the VA.

#### PROT 0955 is a six-spell cell

`0x801F92A4` is the one trampoline that dispatches through a jump table. It
bounds `id - 0x60` with `sltiu 0x14` and indexes the module's **head table**,
twenty words filling file `0x00..0x50`. Fourteen point at the shared epilogue
`0x801F9360` and tick nothing. The other six are whole choreographies:
`0x60` -> `0x801F8F0C`, `0x6E` -> `0x801F86A4`, `0x6F` -> `0x801F7FA4`,
`0x70` -> `0x801F767C`, `0x72` -> `0x801F7158`, `0x73` -> `0x801F6A28`. The
image's first function opens at file `+0x50`, immediately past the table. This
head table therefore belongs to the trampoline, not to the tick or the stager
(see [image anatomy](#image-anatomy)).

## Image anatomy

<a id="image-anatomy-recovered-from-the-bytes"></a>

A function in these images starts at `addiu sp, sp, -F` and ends at the first
`jr ra` whose delay slot restores the **same** `F`. That frame-matched pairing
is exact over the band and survives a frameless leaf, an early `jr ra` inside
a body, and a `jr ra` word that is tail data (PROT 0906 has one at
`0x801F8070`). It recovers **196 framed functions** across the 64 images,
between one (0903, 0926, 0939, 0947, 0954) and eight (0955) each. 25 of the 64
images contain internal `jal`s (a multi-spell module calls its own bodies);
the rest call only SCUS and the resident battle overlay, so Ghidra dumps have
to be driven from an address list rather than a call graph.

| Region | Contents |
|---|---|
| head | one to three jump tables, 0 to 256 words in all, each owned by one routine; the first function's prologue is the first word past it |
| tick | the `ctx+0x279` phase machine, reached from `0x801CF4EC` / `0x801CF56C` |
| stager | the `a1` spawn switch, reached from `0x801F6734` |
| tail | data: the spawn / emitter records handed to `FUN_80050ED4` and `FUN_80021B04`, plus the module's scratch words |

**Which routine owns a head table varies; read the address pair.** PROT
0934's table is 26 words and its tick bounds on `sltiu a0, 0x1A`. PROT 0929's
is 9 words and its **stager** bounds on `sltiu a1, 9` (0928: 7 and 7). The
owner is the routine that forms the table's address (`lui 0x801F`, then
`addiu` of the low half) just ahead of that `sltiu`, never the nearest function
start above the table's words. Over the band 39 images open on a head and 25 on
none, and the 39 heads hold **51 tables**. The base table at `0x801F69D8`
belongs to:

- the tick PROT 0898's table calls directly, in 16 (0918, 0921, 0922, 0925,
  0930..0934, 0946..0949, 0953, 0954, 0966);
- a tick body behind a [capture-class trampoline](#capture-class-trampolines),
  in 12 (0938, 0940..0945, 0950..0952, 0958, 0963);
- the stager, in 10 (0906, 0909, 0910, 0913, 0914, 0916, 0917, 0928, 0929,
  0959);
- PROT 0955's trampoline `0x801F92A4` itself
  ([above](#prot-0955-is-a-six-spell-cell)).

Eleven heads stack more tables after the first, some one zero word apart. 0917
holds three, all its stager's. 0930, 0941, 0949 and 0966 hold a tick or body
table and then the stager's, so 0941's base table is its `0xB9` body's
(`sltiu 5` at `0x801F6A84`, phase byte `ctx+0x279`), not the stager's. 0943,
0944, 0950, 0951 and 0952 hold two trampoline-reached bodies' tables, and 0954
two of its tick's. PROT 0918's 166-word table is its tick's too, though the
reference sits deep in the 7744-byte tick (`0x801F8460`) and the switch indexes
a byte other than the phase. 0946 and 0953 enter at `0x801F69FC`, four words
above the prologue, and their tick forms the table at `0x801F6ABC` /
`0x801F6AC0` on `sltiu 9`. `crates/overlay-images/tests/slot_b_head_table_owners_real.rs`
pins every table, its bound and its owner off the disc, and that the layout parser's head
(`slot_b_module::parse`) covers the whole stack. Six stacks part on one zero word (0917, 0930,
0941, 0943, 0952, 0966), and the parser reads past it, so the bare byte account claims their
later tables as `toc` too (220 bytes over the six).

Of the 25 table-less images, 21 open on code (0926 on its
bare `jr ra` stub) and four on an ASCII name (0907, 0924, 0927, 0957). These
25 are not the 25 images with internal `jal`s above. The per-image answer is on
[`functions/battle.md`](../reference/functions/battle.md#slot-b-summon--cast-modules-prot-09030966).

The data tail is the bulk of the residue `disc-coverage.py` reports on these
images. PROT 0934's is `0x801F9C08..0x801FA9D8`, and the `lui 0x8020` +
negative-displacement operands its stager passes as `a2` resolve into exactly
that span.

### The three exemplar images

| Module | Size | Head shape | Tick trampoline | Tick body |
|---|---|---|---|---|
| PROT 958 | `0x3000` B | 256-entry VA dispatch table fills file `0x0..0x400` (default arm `0x801F8CFC`) | `0x801F8E60` | `0x801F6DD8` = file `+0x400`, 8024 B |
| PROT 959 | `0x3000` B | 6-entry head table (`0x801F8290, 82C4, 8478, 850C, 8600, 878C`), owned by its **stager** dispatcher at `0x801F8250` | `0x801F87F4` | `0x801F69F0` = file `+0x18`, 6240 B |
| PROT 960 | `0x2800` B | none, code at file `+0` | `0x801F8638` | `0x801F74E4` (`0x7B` Plasma Strike, 4436 B) / `0x801F69D8` (`0xA6` Neo Star Slash, 2828 B) |

958's 256 slots hold only 27 arms: `0..=25` and `0xFF` (`0x801F8CBC`). The
other 229 point at the default exit, which returns busy without advancing. Arm
25, once its countdown runs out, stores `0xFF` to the phase
(`0x801F8CB0..0x801F8CB8`), and arm `0xFF` clears the return register
(`sw zero,0x28(sp)` at `0x801F8CF4`): the module's one Done. The bound
`sltiu 0x100` covers the whole byte, so a port that only increments the phase
wraps and holds state `0x70` forever.

Two interior addresses are not entries. `0x801F6E9C` (958 file `+0x4C4`) is
0xC4 bytes inside the tick body's register-save block. `0x801F8290` (959 file
`+0x18B8`) is inside the 1444-byte stager `0x801F8250`.

### Inherited tails

<a id="a-module-image-ends-in-another-images-bytes"></a>

Every one of the 64 images ends in a byte-identical, same-file-offset run of
another extracted image, and the run always ends exactly at the shorter
image's own length. Nine end in **PROT 0899's** bytes (the menu overlay, a
slot-A image at a different base), which settles the direction: the module was
mastered over a buffer that still held the previous build. PROT 0926 is the
limit case: 2040 of its 2048 bytes are PROT 0925's, and its own content is the
eight-byte null stager at `0x801F69D8`.

Consequences:

- **A dump's filename does not name the owner.** Seven catalogued addresses
  sit in an image that only holds the residue: `0x801F6A14` and `0x801F798C`
  (owner 0957, residue in 0964), `0x801F74E4` and `0x801F86B0` (0960, in 0961),
  `0x801F8118` (0942, in 0943), `0x801F8578` (0919, in 0920) and `0x801F8EAC`
  (0904, in 0910). The decisive test is the residual trampoline's own `jal`
  targets: PROT 0961's copy of `0x801F8638` calls `0x801F69D8` and
  `0x801F74E4`, and in 0961's own bytes `0x801F74E4` is interior to the tick
  body.
- **The tail is not shared library code.** The words 958 and 959 hold in
  common past `~+0x2A00` are inherited. In the four 12288-byte images 904 /
  912 / 917 / 918 the inherited words are PROT 0899's, at file offset
  `0x2A80`: a routine that materialises the live game-state window
  `0x80084140` and tail-jumps to `0x801D1298 + 0x8C`. Its printed VA under the
  slot-B base, `0x801F9458`, names no routine.
- **The residue is what `disc-coverage.py` reports as un-dumped code.** Of the
  137 `ambiguous = no` runs of 64 bytes or more in this band, 103 are the
  module's own data tail, 24 are byte-identical residue of a sibling's real
  function, 4 are the PROT 0899 tail, and 6 are interior to a tick body (PROT
  0915, 0935). None is an un-dumped function of the image it is filed under.
- **A frame partition is not an own-content measure.** An inherited tail
  carries the donor's prologue / epilogue pairs. PROT 0949 partitions into two
  framed routines, and the second, `0x801F8504`, is PROT 0948's stager sitting
  in 0949's tail, while 0949's own stager `0x801F75BC` is frameless and
  invisible to the partition. What bounds an image's own content is the top of
  the record chain, walked as move-VM programs
  ([slot-b-module-layout.md](../formats/slot-b-module-layout.md#bounding-the-highest-record)).
- **The boundary is per image.** PROT 0912's tick uses three module-local
  words at `0x801F92A8` / `0x801F92AC` / `0x801F92B0` (file `+0x28D0` /
  `+0x28D4` / `+0x28D8`), inside the run `0x801F8D2C..0x801F99D8` filed as
  inherited from PROT 0899. The byte-identical run is exactly file
  `+0x2908..+0x3000` (slot-B `0x801F92E0..0x801F99D8`, 1784 bytes). The three
  words sit `0x38` bytes below it, in a window that is zero in 0912 while 0899
  carries code there: the image's own zero scratch.

**Same VA, different routine.** Six "also present in" pairs are byte-for-byte
residue at the same file offset, each run ending at the shorter image's
length: `0x801F8EAC` (904, also in 908 and 910), `0x801F7F2C` (944 in 945),
`0x801F8118` (942 in 943), `0x801F8504` (948 in 949), `0x801F8578` (919 in
920) and `0x801F86B0` (960 in 961). `0x801F81DC` is not: PROT 0910's words
there differ from PROT 0951's in the first instruction. They are two routines
at one VA, 0951's 272-byte spawn stager and 0910's 2040-byte damage applier.

**The appendix check.** A byte-level re-derivation of the seventeen
`ambiguous = no` runs large enough to reach `disc-coverage.py`'s 64-byte floor
names no new routine. Force-disassembled, each run's own half decodes 9-34%
implausible opcodes against 0% for a real body in the band. A prologue scan
over the seventeen images finds five `addiu sp, sp, -F` words outside the
partition (`0x801F8078`, `0x801F816C`, `0x801F88EC`, `0x801F89D4`,
`0x801F9458`), each inside an inherited tail and a function head of the donor
image. The run-by-run boundaries are on
[`functions/cast-modules.md`](../reference/functions/cast-modules.md), and
`ghidra/scripts/dump/dump_static_overlay.py`'s `NOT_CODE` record carries the band.

### The slot-B base cross-check

<a id="the-three-entries-that-nearly-lost-their-base-row"></a>

All 64 entries carry a
[`static-overlays.toml`](../../crates/asset/data/static-overlays.toml) row and
an extracted image. The base cross-check in
`crates/overlay-images/tests/static_overlay_extract.rs` counts each image's
`lui 0x801f` / `0x8020` + `addiu` pairs and asks how many resolve **inside**
the image. References that legitimately leave the image are excluded rather
than counted against the base, which lets the acceptance floor sit at 0.90
(0.60 when they were counted). Three entries make such references:

| Entry | Spell | Where the outside references point |
|---|---|---|
| 0915 | `0x8D` Mushura | `0x801F6978` / `0x801F6980`, below the slot-B base, inside PROT 0898's own data |
| 0935 | capture sub-id `0x00`, Earthquake | `0x801FA320..0x801FA3B8`, above the image end: post-image `.bss` working storage in the shared slot-B buffer |
| 0926 | `0x98`, no tick arm and no spell-table record | `0x801F7D3C` / `0x801F7F2C`, the same post-image scratch; a 1-sector stub has almost nothing else to measure |

All three also pass the stronger test: their `0x801F6734` row (and, for 0915,
its `0x801CF4EC` arm) lands on a byte-recovered function head.

### Null stagers and unreferenced routines

<a id="six-of-the-64-stagers-are-a-null-routine"></a>

**Six stagers are a null routine.** PROT 0920, 0939, 0940, 0947, 0952 and 0954
answer opcode `0x20` with eight bytes, `jr ra` + `nop`, byte-identical across
the six. Those spells stage nothing from the move script. PROT 0903's row
(`0x801F771C`) and PROT 0926's (`0x801F69D8`) are the same routine.

**`0x801F7948` is reachable from nothing.** PROT 0909 partitions into five
framed functions. Two are the tick (`0x801F69F4`) and the stager
(`0x801F7AF4`). The other three (`0x801F7948`, `0x801F7CC8`, `0x801F7D30`)
have real prologues and clean epilogues and no reference: the five-form sweep
over `SCUS_942.54` and 83 mapped overlay images reports no word, `jal`,
`j`, PC-relative branch or `lui`+`addiu` pair, and PROT 0909 holds no jump
table that could reach them. The sweep's only hits are cross-image aliases,
which its `--home` flag filters: a PC-relative branch inside PROT 0908 lands
on `0x801F793C` and one inside PROT 0949 on `0x801F7CD8`, neither of which can
leave its own image, and PROT 0958's head table carries `0x801F7D30` as one of
its own arms.

**PROT 0949's stager is a frameless table dispatch, and its caller is a part.** The
part programs call it through move-VM op `0x20`: in `battle_jou_freed_v3_water_crystals_mid_cast`
the victim's rate reads `7` from vsync `541` and then steps to `0` over vsyncs `622..651`, and the
hit's commit leaves it on `4` through the knockdown until the clip ends. `0x801F75BC` has no
prologue. It bounds its operand with `sltiu v1, a1, 8`, forms the table base
with `lui v0, 0x801F; addiu v0, v0, 0x69F0` and `jr`s through it. The table is
eight words, `0x801F69F0..0x801F6A0C` inclusive (`0x801F6A10` is the next
routine's `addiu sp, sp, -0x50`). The arms are one eight-step ramp writing the
victim's tint `+0x0C` (`0x200`..`0x1000`) and anim rate `+0x21D` (`7`..`0`).
Seven are 20-byte leaves ending in `jr ra` with the `sb` in its delay slot
(arm 0 at `0x801F761C` is the fall-through past the `jr`). Arm 7 at
`0x801F76A8` is twelve bytes with no `jr ra` of its own and falls into the
shared epilogue at `0x801F76B4`, where the out-of-range `beqz` also lands.

**Two entries carry no spawn record.** PROT 0926 is the null stub. PROT 0952's
two spawn sites sit in its inherited tail (file `+0x11E8..+0x1800`, PROT
0951's bytes), and their `lui` / `addiu` pairs resolve to `0x801F8348` /
`0x801F836C`, two of PROT 0951's records, past the end of 0952's
`0x1800`-byte image.

### SCUS calls into slot B at one VA (PROT 0920)

<a id="scus-calls-into-slot-b-at-one-fixed-va---and-only-prot-0920-arms-it"></a>
<a id="the-arm-is-an-in-battle-frame-path-not-a-teardown"></a>

`FUN_800480D8`, the per-actor battle draw tick, calls `jal 0x801F7B88` at
`0x800481A0` under `_DAT_8007BDC0 != 0` (`lui v0,0x8008` /
`lw v0,-0x4240(v0)` / `beq` at `0x8004818C..0x800481A0`,
`see ghidra/scripts/funcs/800480d8.txt`). The `jal` alone names no image:
sixty-five of the sixty-eight slot-B rows in `static-overlays.toml` are long
enough to hold a routine at base `+0x11B0`. The gate names it.
`_DAT_8007BDC0` is `gp+0xAA8`, and `find-gp-relative-refs.py --va 0x8007BDC0`
finds it in exactly two images across SCUS and 83 mapped overlays: SCUS,
which only stores zero (`0x80055BBC`), and **PROT 0920** (`summon_slippery`,
the Slippery / "Deadly Rain" module).

The word is a drain **budget**, touched by five sites in PROT 0920:

| Site | Effect |
|---|---|
| `0x801F6BBC` | zeroes it before the cast |
| `0x801F6FEC` | `addiu v0,zero,0x204` ; `sw v0,-0x4240(v1)`: seeds `0x204` (516) inside the module's 64-iteration spawn loop |
| `0x801F70CC` | `sw v0,-0x4240(t0)` after `subu v0,v0,a0`: drains it per frame by `2 * byte[s0+0x7F]` (`8` per frame across 64 writes in the capture) |
| `0x801F712C` | floors it at `4`, so it never reaches zero on its own |
| `0x801F7B4C` | `sw zero,-0x4240(v0)`: clears it, in the epilogue of the function that ends at `0x801F7B84` |

`0x801F7B88` is the next routine: 1632 bytes at file `+0x11B0`
(`addiu sp,sp,-0x60`, 408 instructions, reading the per-frame scalar
`_DAT_1F800393`). It reads the budget it never writes, walks the module's own
particle records and hands them to `FUN_80021B04`.

The call is an in-battle frame path, not a teardown. `FUN_800480D8` reaches
the gate when the request byte `gp[+0xA0C]->[+0x272]` is non-zero **and** the
battle-end signal `_DAT_8007BD71` reads `0xFF`, the *battle running* value
(`0xFE` is what the end sequence raises, see
[`battle-action.md`](battle-action.md)). The arm consumes its own request byte
(`sb zero, 0x272(v0)` at `0x800481B0`), so it is a per-frame one-shot.

Measurements (`capture`):

- Driving action id `0x92` pages PROT 0920 in (loader tracker `25`) and the
  `jal` fires **212 times in one cast**, with `_DAT_8007BD71 = 0xFF`
  throughout, across module phases `6..10` and once at `0xFF`. The module's
  own clear closes the arm 1039 VSyncs after it opened.
- Outside a Slippery cast the gate read is entered once per rendered frame
  and blocked by the budget alone: 123 entries across `rim_elm_gimard_victory`
  (`scripts/pcsx-redux/autorun_slippery_budget_gate.lua`, 1800 vsyncs), all
  with the budget zero, and none after the victory raises `0xFE` at vsync 323.
- `_DAT_8007BDC0` reads zero in all 176 states of
  [`scripts/scenarios.toml`](../../scripts/scenarios.toml). In the mednafen
  state `slippery_summon_mid_cast` PROT 0920 is byte-resident at slot B (8183
  of 8192 bytes) and the sixteen bytes at `0x801F7B88` equal the image's
  `+0x11B0`.

So the routine is a per-frame tick of the module while its effect drains:
it is the rain itself, spawning, moving, projecting and drawing up to
`0x400` streaks a call ([PROT 0920 below](#prot-0920-slippery)).

## The module phase machine (`ctx + 0x279`)

<a id="the-module-phase-byte-ctx--0x279"></a>

A tick body is a dispatcher over its own phase byte at battle-ctx `+0x279`
(ctx pointer `0x8007BD24`). It is a **second, module-local phase space** riding
under the battle SM's band state (`0x34..0x36` for a summon, `0x70` for a
capture-class cast); probes log it alongside the battle phase `ctx+7`. The
tick seeds a saved register with `1` and returns it, so the default answer is
"busy"; only a terminal arm zeroes it.

```mermaid
stateDiagram-v2
    [*] --> Phase0: cast start zeroes the byte
    Phase0 --> Arm: advance
    Arm --> Arm: hold while the gate is closed
    Arm --> Arm: advance by one or store a literal phase
    Arm --> Done: store 0xFF
    Arm --> Returned: in-range terminal arm clears busy
    Arm --> Parked: phase stored past the dispatch bound
    Parked --> Parked: default exit returns busy
    Done --> Returned: arm 0xFF returns 0
    Returned --> [*]: band state exits
```

| Phase value | Name | What the arm does | Exits |
|---|---|---|---|
| `0` | entry | first tick of the cast, typically the opening camera cut or shot | advances to `1` (dwell is one tick in every measured walk) |
| `1 ..= N` | working arms | stage clips (`+0x1DA` / `+0x1DC`), spawn records, move the camera, roll damage, write stats; `N` comes from the module's dispatch bound (`sltiu 0x1D` in PROT 0927 and 0966, for example) | holds (returns busy) while its gate is closed; then `+1`, or a literal store that skips arms (PROT 0905 arm 5 -> 8, 0907 arm 13 -> 15, 0911 arm 5 -> 9, 0966 arm 4 -> 10) |
| in-range terminal arm | finish | spends the countdown, tests the settle state, clears the busy register and `ctx[+0x0D]`; stores **no** phase | tick returns `0` |
| past the bound | parked | the default arm: nothing | returns busy forever; a softlock if reached |
| `0xFF` | Done | chain-dispatched and table-with-`0xFF`-arm bodies store `0xFF` from their last working arm; the `0xFF` arm clears the returned register | tick returns `0` after exactly one `0xFF` tick |

Dispatch takes two forms: a `sltiu` bound and a jump table (the head table, or
one inside the image), or a `beq` / `slti` compare chain over literals (960's
is at file `+0x0BB0..+0x0C70`, reaching arms `0..=0x10` before `0xFF`).
Measured arm sets match the bound walked: each table-dispatched body walks
exactly the arms its `sltiu` allows and stops on the terminal arm with no
`0xFF` (`0..7` for PROT 0940's `0xAC`, `0..4` for the three `sltiu 5` bodies,
`0..5` for PROT 0944's `0x37`). Each chain-dispatched body walks `0..3`
(`0..4` for PROT 0962's) and then latches `0xFF` for one tick.

**Exit rules.**

- *Out of range is busy, not done.* PROT 0949's out-of-bound `beqz` at
  `0x801F6AA4` targets `0x801F758C`, one instruction past the `move s7, zero`
  at `0x801F7588`.
- *A terminal arm is in range and stores no phase.* PROT 0951's Chaos Flare
  (arm 11, `0x801F76F4`) and Scythe Wind (arm 5, `0x801F801C`) and PROT 0952's
  Bloody Horns (arm 6, `0x801F79DC`) each end on the last word of their table:
  they spend the countdown, test the victim's settle state, then clear the
  busy register and `ctx[+0x0D]` and return without touching `ctx[+0x279]`
  (`0x801F77A0`, `0x801F8138`, `0x801F7AF4`). A port that advances through
  that arm walks into the parked state. PROT 0945's Water Column ends so on arm 7
  (`clear s6` at `0x801F769C`), and the summons 0921, 0922 and 0930..0934 on their
  last arm (0921's arm 11, `sw zero,0x38(sp)` at `0x801F7FD4`): state `0x70` or
  `0x36` reads the zero and leaves on that same pass, where a body that stores
  `0xFF` holds the band one pass more. The pass is a frame-driver `rand()` draw and a
  step of the yaw counter `ctx[+0x6DA]`, so one too many shows in the Done band's
  framing.
- *Most capture bodies end on three stores:* the busy result cleared,
  `sb zero,0xd` (the framing style) and `0x780` into the yaw counter
  `ctx[+0x6DA]` (Zora's Glare at `0x801F7208` in PROT 0940, for one). PROT
  0946..0948 and 0953 clear the style without the yaw store. Three bodies zero
  the counter beside the style clear: PROT 0959's Megaton Press
  (`sh zero,0x2(v1)` at `0x801F8214`, the base `ctx + 0x6D8`) and PROT 0960's
  Plasma Strike (`0x801F85FC`) and Neo Star Slash (`0x801F74A8`), so the Done
  band's case 6 frames from a counter of zero (retail films of all three read `0`
  on `0x71`). PROT
  0935..0937, 0939 and 0962 hold neither, so the Done band after them frames
  from half a turn round. Three bodies of split modules hold neither either,
  where the other body of their module has both: PROT 0945's Water Column
  (`0x54`, `0x801F6EDC`), PROT 0938's Chaos Breath (`0x4E`, `0x801F726C`) and
  PROT 0940's Slime Divide (`0x50` / `0xAE`, `0x801F78B8`). A film of Water
  Column reads the half turn in its Done band's yaw endpoint
  (`ctx[+0x6DA] - facing + 0x800`).

**Two store forms write the phase.** Every player-Seru tick materialises a
pointer to `ctx + 0x279` in its prologue (`addiu s6, s1, 0x279` at
`0x801F6A78` in PROT 0903, `addiu s5, v1, 0x279` at `0x801F6A54` in 0908) and
writes the byte through that register at displacement zero, beside the literal
`sb rX, 0x279(rY)` form. Eight of the eleven write their terminal `0xFF`
through the register form, and PROT 0908 writes the phase six times with no
literal-displacement store. A store census counts both forms.

**What gates an arm.** An arm holds on one of:

- the caster's or victim's clip state (`+0x1D9` playing id, see
  [staging](#tick-abi-caster-victim-staging));
- progress halfwords of the model or the scene (a travel distance, a range
  poll);
- the shared settle loop, which waits until no live actor plays anything but
  the settle id `8` (960 file `+0x0A40`);
- a **module countdown**: one word in the module's own image, seeded as a
  multiple of the speed scalar `*(0x1F80037D)` and drained per pass by a
  multiple of the frame-delta byte `*(0x1F800393)`.

The countdown's per-pass drain is part of each arm's code, not a property of
the word. Three forms appear, two of them inside one body:

| Drain per pass | Arm | Instructions |
|---|---|---|
| `*(0x1F800393) * *(0x1F80037D)` | PROT 0940 `0x50` arm 1; PROT 0941 `0x51`'s last arm | `lbu 0x69(v0)` / `lbu 0x7f(v0)` off `0x1F800314`, `mult`, `mflo`, `subu` at `0x801F7A88..0x801F7AA4`, `0x801F7CCC..0x801F7CE8` |
| `*(0x1F800393) << 1` | PROT 0940 `0x50` arm 2 | `lbu 0x393(v1)`, `sll v1,v1,1`, `subu a0,a0,v1` at `0x801F7B6C..0x801F7B7C` |
| `*(0x1F800393)` | PROT 0943 `0xB5` | `lbu 0x7f(a1)` off `0x1F800314`, `subu a2,v0,v1` at `0x801F6B88..0x801F6B94` |

PROT 0940's `0x50` drains the same word `0x801F864C` by two expressions in two
arms. The frame step is adaptive and changes inside a cast (the audio frame
driver rewrites `DAT_1F800393` per frame, see [`audio.md`](audio.md)), so a
dwell is the seed divided by the *sum* of per-pass drains. Measured dwells are
in [measured arm timing](#measured-arm-timing).

A pass takes the whole drain before its test. The arm subtracts the product in
one `subu`, tests the word, and an add-form re-arm keeps what is left, so a
passing pass leaves the next arm `seed - drain * delta` plus the residue. A
one-drain arm with no gate spends `delta` frames of the next arm's span: Ozma's
arm 17 drains once (`subu` at `0x801F7F20`) and arm 18 re-tests the same word
(`bgtz` at `0x801F7FA4`), so arm 18 runs `512 - 4 = 508`, one step-`4` pass short
of the `512` its arm 16 re-arm reads, and Gimard's arm 7 enters arm 8 on `1504`
of `1536`. The port's module ticks are one vsync each (`World::module_pass` runs
`delta` of them a pass), so `ModuleCountdown` carries the pass's remaining ticks
and a gate that opens mid-pass drains them too, as the one-drain arms do
(`pass_drain`).

The band timer `ctx[+0x6D8]` is a context word, not a module word. A
player-Seru cast finds it at `120` (`0x78`) on its first tick and the sustain
state `0x35` drains it by the frame step; a capture-class cast leaves it at
`20` throughout (333 tick entries of PROT 0959). PROT 0904, 0907 and 0908 take
it over as their own countdown, which holds the action SM in `0x35` until the
module lets it go negative ([state `0x35`](battle-action.md#state-0x35---summon---sustain)):
their arms in `0x35` drain the module's `rate * speed` plus the SM's `rate`
a pass.

### Worked example: PROT 0903 (Gimard)

Thirteen arms and `0xFF`. Dwell is in module ticks from one driven cast at a
frame step of `4` (see [measured arm timing](#measured-arm-timing)).

| Arm | What it does | Dwell |
|---:|---|---:|
| 0 | camera snap | 1 |
| 1 | camera pan | 1 |
| 2 | countdown gate | 64 |
| 3 | places the creature half a unit from the victim toward the caster, facing the victim, `0x200` under the floor with its render node's floor clip `+0x42 = 1`; spawns the arrival records | 1 |
| 4 | raises the creature a frame product a pass; camera cut, gate | 9 |
| 5 | raises the creature; gate; lands it (`+0x36 = 0`) and drops the floor clip (`0x801F701C`); prints the spell name, measured, at `x = 0xAC - width/2` (PROT 0903 and 0905 centre on 172, eight sibling modules on 166, the rest on 160 - see [name-centering.md](../reference/glitches/name-centering.md)) | 8 |
| 6 | camera cut, gate; replaces the caption with the actor record's attack name (`FUN_8003541C(.., 0x96, ..)`); spawns the fire tunnel | 99 |
| 7 | `0xC0`-frame pan, gate | 1 |
| 8 | gate; spawns the breath | 15 |
| 9 | gate; sets the creature's render flag and tint word (`+0x21C = 3`, red) | 8 |
| 10 | gate; stores depth `ctx[+0x6D0] = 0x800` and yaw base `ctx[+0x6DA] = 0x200`; its exit queues the walk clip | 24 |
| 11 | walk-in: `FUN_801D5854(7, 6)` every pass, holds on the range poll `FUN_8004E2F0(7, victim)`; lands the hit, turns the victim onto the creature (`0x801F756C`), re-runs the target-size framing `FUN_801F0348` and scales `ctx[+0x6D0]` by `3/2` while the victim stands (`0x801F75A0..0x801F75DC`); adds `scalar * 192` to the countdown | 16 |
| 12 | drains that countdown, then waits for the victim to settle; case 8 on the caster every pass, at that depth | 87 |
| `0xFF` | Done: case 8 on the caster once more (`0x801F76E0`) | - |

Arm 11's `3/2` reads the victim's HP after the hit, and the port folds that hit on the
pass behind it: arm 12's first tick finds the victim still standing, and without a rule its first
case 8 frames on `0x1200` where retail's reads the bare `0xC00`, so the shot covers five
sixths of its TR z gap on that pass for retail's third. The pass's correction to the
depth reaches case 8: it reads `ctx[+0x6D0]` as it builds (`0x801D67C8`), not the
value the host installed ahead of the tick (`BattleCamera::set_action_depth_raw`).

The run from arm 1 to the hit is about 500 display frames, so the module, not
a fixed stager script, sets how long battle state `0x36` lasts. Arm details
are under [spawn reports](#a-module-that-reports-its-spawns) and
[the summon-band camera](#summon-band-camera).

## Tick ABI: caster, victim, staging

| Datum | Where | Notes |
|---|---|---|
| ctx | `*0x8007BD24` | battle context |
| caster | `actor_table[ctx+0x13]` | `actor_table` = `DAT_801C9370` |
| victim | `actor_table[caster+0x1DD]` | the caster's target-slot byte |
| queued action | `caster+0x1DE` (category, `2` = Magic), `+0x1DF` (id) | read by dispatchers and trampolines |
| staged clip | `+0x1DA`, restage counter `+0x1DC` | the commit mirrors the id into `+0x1D9` (playing) and `+0x1DB` |
| clip loop count | `+0x1F4` | counts loops while a staged clip repeats |
| reaction map | `+0x1F1` knockdown, `+0x1F2`, `+0x1F3` Block | the victim's own ids, copied to its `+0x1DA` |
| HP / damage popup | `+0x14C` / `+0x10` | combo accumulator at `+0x00` |
| status / targetable | `+0x16E` | bit `4` skips a seat (Stone); bit `0x400` set by the turn steal |
| anim rate | `+0x21D` | `8` is normal |
| tint / render | `+0x0C` tint, `+0x04` prim word, `+0x21C` render flag | |
| party / monster count | `ctx[+0]` / `ctx[+1]` | see [below](#ctx0-is-the-party-count-not-the-actor-count) |
| return | `v0` | non-zero = busy, `0` = done |

**Derivation.** The tick prologue derives caster and victim as above (958 at
file `+0x0438..+0x0460`, 960 at `+0x0B44..+0x0B6C`). Register discipline
differs per module and matters to any patch: 959 keeps the victim in `$s4`
(written exactly twice, the derivation and the epilogue restore); 960 keeps it
in `$s3` (derived once at `+0x0B6C`); 958's `$s1` holds the victim only until
an arm reuses it, and its finale arm burns `$s1/$s3/$s4` (and `$s2`) as
GPU-packet constants.

**Staging.** The module drives clips through the actor anim channel
([battle-actor-rendering.md](battle-actor-rendering.md#one-staged-anim-channel-actor0x1da)):
store the action id to `+0x1DA` and bump `+0x1DC`. Victim reactions are staged
from the victim's own reaction map (`lbu +0x1F1` stored back to its `+0x1DA`),
with Block (`+0x1F3`'s id) held through build-up phases. Two caster idioms
appear, literal (`li <id>`) and stepper (`lbu +0x1DA; addiu; sb`). The
per-module walks are on
[monster-animation.md](../formats/monster-animation.md#a-special-attack-can-be-a-chain-of-entries).

**Paired stage / confirm gates.** A staging literal can have a twin. 960's
phase-5 arm stages id `0x0D` per tick and holds the phase until
`lbu caster+0x1D9` equals the same literal (compare at file `+0x118C`, VA
`0x801F7B64`), ANDed with a progress check (`ctx[+0x22C]->+0x68 >= 0x90`). An
edit that remaps the stage without the compare stalls phase 5 forever
(probe-measured on a natural duel cast). 959's two gates compare `+0x1D9`
against `+0x1F2`, register-register and immune to id remaps. 958 has no
caster-literal gate: its `+0x2134` gate is victim `+0x1D9` vs `+0x1F1`, and
the shared-tail gates compare the settle id `8`, which no cast stages.

**The victim is the core's target, not the caster.** The monster AI's Delilas
arms (`FUN_801E9FD4`, `0x801EB7C0..0x801EB81C`) store only `+0x1DE = 2` and
`+0x1DF = id - 0x29`; `+0x1DD` keeps the generic core's party pick, so the
derived victim is a party seat.

**The attacker seat differs by band.** Player-Seru wrapper calls pass the
summon seat `7` as a literal (`addiu a1, zero, 7` at `0x801F74A8` in PROT 0903
and `0x801F8880` in 0910; the capture reads `a1 = 7` with `ctx[+0x13] = 0`).
Capture-class bodies pass the caster's seat: PROT 0959's three sites set
`a1` from `lbu a1, 0x13(...)` (`0x801F71E4`, `0x801F7A8C`, `0x801F7EB8`), and
its tick returns to `0x801F8838`, inside slot B, not to a 0898 arm.

### `ctx[+0]` is the party count, not the actor count

The two bytes bound disjoint halves of `actor_table`:

- **`ctx[+1]` = monster count**, the fight's seated monsters: a downed one
  stays counted, and an empty slot is none. The port counts the engine slots
  a monster sits in, not the active ones - a slot an earlier fight left
  active once held Theeder's and Gizam's arm-14 row poll for good, and the
  battle entry clears every row past the fight's layout. The two party-wipe
  sweeps read it as the loop
  bound (`lbu a1,1(ctx)` at `0x8004B10C`, `lbu v0,1(ctx)` at `0x8005039C`) and
  index `actor_table[(i + 3)]` (`addiu v0,v0,3; sll v0,v0,2` at `0x8004B12C` /
  `0x800503B4`), the enemy row.
- **`ctx[+0]` = party count.** `0x8004B3F0` reads it as the bound of a loop
  indexing `DAT_8007BD10[i]`, the per-seat 1-based party character id, and
  turns it into a `0x414`-byte party-record address: `v1 = DAT_8007BD10[i] - 1`,
  then the shift / add chain at `0x8004B430..0x8004B444` multiplies by `0x414`
  and adds `0x80084140`, reading `+0x6C0` off it. Only party seats have such a
  record.

Retail seats monster `k` at pool slot `3 + k` whatever the party size, and
leaves a small party's seats `1..2` empty (`FUN_800513F0`,
`addiu s0,s2,0x3` at `0x8005185C`). In the Tetsu tutorial's solo capture those
two slots are zeroed structs: HP `0`, `+0x16E` flags `0`, prim word `+0x04`
`0`. The port's seat mapping is under [what the port runs](#retail-seats-in-the-engine).

### The seat-0 hardcode

<a id="the-seat-0-hardcode-and-where-it-does-not-hold"></a>

In the three exemplars every apply site loads `actor_table[0]`
(`lw rX, 0x9370(base)`) instead of the derived victim: twelve sites in 958
(six clamp / write pairs), five in 959, two in 960 (`+0x17AC` / `+0x17DC`).
Retail never notices, because a boss cinematic's victim is the party's seat 0.
Any reuse that points the cast at a monster inherits friendly fire from these
sites. The finale has the same assumption: a dead-victim arm declares game
over on the spot. It is not a band-wide rule: the [AoE sweeps](#the-two-aoe-sweeps)
index the table by their own loop counter and pass that seat as `a2`.

## Damage

Each hit is one call into a roll wrapper with a **baked per-hit power** in
`a0`, then an apply: clamp the roll against the victim's HP `+0x14C`,
accumulate into the damage-popup word `+0x10`, write HP back. The power is an
immediate compiled into the module image, so a cast never reads the
move-power table for its magnitude. Which wrapper a module calls is tabulated
on [battle-formulas.md](battle-formulas.md).

### Baked power constants

<a id="the-baked-power-constants"></a>

Read off the `a0` set at each `jal` into `0x801DD0AC` / `0x801DD4B0` /
`0x801DD6B4`:

| Module / routine | Wrapper | Powers (call-site order) |
|---|---|---|
| 903 tick | `FUN_801DD0AC(.., 7)` at `0x801F74AC` | `0x12` |
| 904 tick | `FUN_801DD0AC` at `0x801F7D38` | `0x11` |
| 908 tick | `FUN_801DD0AC` at `0x801F76CC`, `0x801F7C14` | `0x12`, `0x10` |
| 910 applier `0x801F81DC` | `FUN_801DD0AC(0x12, 7)` at `0x801F887C` | `0x12`, four slashes from one site |
| 927 (Juggernaut) stager and tick | `FUN_801DD0AC` with `a1 = 7`, the shared kernel's summon branch | `0x12` at `0x801F8758` (stager) and `0x801F7E0C` (tick) |
| 935 (Earthquake) | capture wrapper at `0x801F7AFC` | `0x1AE` |
| 945 (Water Column) | `FUN_801DD4B0` | `0x30` |
| 949 tick | `FUN_801DD4B0` at `0x801F7318` | `0xC0`, baked at `0x801F72F8` |
| 957 tick `0x801F6A14` | `FUN_801DD4B0` | `0x100` |
| 958 (Blazing Slash) | `FUN_801DD6B4` | `0x30, 0x38, 0x38, 0x38, 0x40, 0x30` (the sixth site is `0x801F88D8`) |
| 959 (Megaton Press) | `FUN_801DD6B4` at `0x801F71E8`, `0x801F7A90`, `0x801F7EBC` | `0x80`, `0x80`, `0x30` (the last fires four times inside arm 15) |
| 960 (Plasma Strike) | `FUN_801DD6B4` | `0x1C0` |
| 966 stager `0x801F8D64` | `FUN_801DD4B0` | `0x100` |
| 966 tick body | `FUN_801DD4B0` at `0x801F8610` | `0x327` |

Further constants are in the [tick-body tables](#tick-bodies).
`World::baked_module_power` seeds the engine's wrappers from these
(`cast_module_ticks::baked_power_for`, `CAPTURE_SITE_POWERS`), feeding
`capture_bypass_predamage` / `capture_respect_predamage`.

Reading rules:

- **Stager and tick are two routines.** 966's stager bakes `0x100` and clamps
  shape B; its tick bakes `0x327` and clamps shape A at `0x801F863C`. 0927 has
  `0x12` on both sides and only the clamp differs. A module's entry number
  answers for its stager.
- **Read the delay slot.** PROT 0951's `0x5B` body sets `a0` after the call
  word: `jal 0x801DD4B0` at `0x801F7F88` with `addiu a0, zero, 0x80` in its
  delay slot.
- **A power can ride a reused register.** PROT 0918's arm gate
  `addiu v0, zero, 0x12; bne v1, v0` compares the phase byte against `0x12`
  and the call reuses the register (`move a0, v0` at `0x801F8798`), so the
  phase number and the baked power are one constant.

Measured rolls (`capture`, one driven cast each; see
[measured arm timing](#measured-arm-timing)):

| PROT | Call site | `a0` | Wrapper return | HP lost |
|---|---|---|---|---|
| 0903 | `0x801F74AC` | `0x12` | 247 / 417 | 76 (bar emptied) / 417 |
| 0904 | `0x801F7D38` | `0x11` | 371 | 371 |
| 0908 | `0x801F76CC` | `0x12` | 522 | 130 (a quarter) |
| 0908 | `0x801F7C14` | `0x10` | 541 | 405 (three quarters) |
| 0910 | `0x801F887C` | `0x12` | 427, 427, 380, 384 | 106, 106, 95, 96 |
| 0959 | three sites | `0x80`, `0x80`, `0x30` | 67 / 71 / 26 / 25 / 30 / 25 | applied unscaled |

PROT 0910 takes `return >> 2` per slash: the `srl s1, s1, 2` at `0x801F8898`
sits between the two operands of the running-total update at `0x8007BD14` and
rewrites the register the clamp at `0x801F88F0` and both stores at
`0x801F8900..0x801F8910` then use. The two heals land on their arithmetic: at
magic level `3`, PROT 0905 restored `320` (`3 * 0x20 + 0xE0`) into a seat on
`42` of `999` HP and PROT 0911 restored `640` (`(3 << 6) + 0x1C0`). MP costs
read off the same casts: `0x81` 10, `0x82` 24, `0x83` 6, `0x85` 13, `0x86` 36,
`0x88` 32, `0x89` 18.

### Astral Slash rolls no wrapper

<a id="astral-slash-rolls-no-wrapper"></a>

PROT 0952's `0xB8` body (`0x801F6A0C`) has no damage site. Arm 2 stages clip
`0x0A` on the caster and parks the battle's strike cursor (`ctx[+0x15] = 0xFF`,
`0x801F6E74..0x801F6E78`), and the damage is the melee kernel's: the anim tick
`FUN_80047430` calls `FUN_801EC3E4` on the playing entry every frame
(`0x800478A0`), and Gaza's entry `0x0A` carries four beats (`14 15 16 17`) with
power bytes `0D 0E 0F 10`. Four melee hits accumulate and, the cursor parked,
the total lands in live HP on the fourth beat. The guard ladder is the kernel's
inlined copy, keyed on the attacking monster's element, so a Luminous Jewel
halves the cast against light-element Gaza
([melee ladder](battle-formulas.md#underdog-rewrite-chip-floor-and-cap)).

The body arms its own camera. Arm 2 turns the caster onto the victim's body
pair (`0x801F6D58`) and frames the caster at pitch `0x40`, yaw `0xA00 - facing`,
TR `(0, 0x500, 0x600)` over `0xC` frames (`0x801F6DE8`), seeding the countdown
`scalar << 6`. Arm 3 re-aims on the caster every pass (`0x801F6F8C`): yaw
`cd / 8 + 0xBC0 - facing`, TR z `0x700 - cd / 2`, writing back both pairs. Arm 4
frames the victim's body pair (`0x801F70BC`): yaw `cd / 32 + 0xB80 - facing`, TR z
`0x900 - cd / 8`. A retail film of `battle_kor_gaza_165_astral_slash_mid_cast`
reads the arms pass for pass; `cast_module_camera::astral_slash_camera` is the
port.

The strike plays on a black stage, and no store of the body's makes it so.
Entry `0x0A` carries the solo byte `+0x87 = 2`; the commit `FUN_8004E13C`
writes it to `ctx[+0x243]` (`0x8004E2C0`), and the stage ramp of
`FUN_80050120` then lifts the backdrop pair's ceiling from `0x800` to `0x1000`
([the stage meshes](battle-stage-camera.md#near-colour-and-depth-cue)). A
retail film with the pair's `+0x78` words watched reads the weight held at
`0x800` through the walk, climbing `step << 6` a pass from arm 2's commit to
`0x1000`, where the pair leaves the draw, and falling back from the `0x71`
exit's clear.

**Port.** `World::run_cast_module_code` parks the caster's strike index on arm
2 and marks the band's fold as owed nothing (`module_skips_fold`), so the
cast's outcome is the hits `World::tick_battle_hit_events` lands off the
staged clip. That word and the arm latch beside it (`module_hit_arm`) are one
cast's bookkeeping: both arming seams clear them (`World::arm_summon_stager`,
`World::arm_capture_cast_module`), so a split cast whose second hit arm raises
the word after its fold has run cannot hand it to the next cast. The clip commits from inside the action SM's step, which runs on
a copy of the context: in the module band `World::step_battle` carries the
commit's stores (`CommitCtxStores`: the latch, the swing re-seed, the coin)
over the copy's write-back, as retail's commit writes the context in the anim
tick. Lost
there, the latch stayed `1` and the film drew the arena behind the strike.
Disc oracle: `engine-core/tests/astral_slash_clip_damage_disc.rs`.

### The three clamp shapes

<a id="the-three-clamp-shapes"></a>
<a id="the-two-clamp-shapes"></a>

The 64 images hold **83** `jal` words into the three wrappers, **79** inside a
frame-matched function of the image carrying them. The other four sit in an
inherited tail: PROT 0911's `0x801F887C` is 0910's, 0951's `0x801F8E04` is
0934's, 0952's `0x801F7F88` is 0951's and 0965's `0x801F853C` is 0964's. Of
the 79 own sites, **70 clamp shape A, seven shape C, two shape B**. All three
are ported in `cast_module_ticks`.

| Shape | Cap | Compare | Can kill | Negative roll | Sites |
|---|---|---|---|---|---|
| A | live HP | `sltu` (unsigned) | yes | reads as huge, rewritten to the whole bar: kills | 70, including 0945, 0957 (both bodies), 0958, 0960 |
| B | `HP - 1` | `slt` (signed) | no, leaves 1 HP | passes unclamped: the subtract raises HP | 2, both stagers: `0x801F8758` (0927), `0x801F8F08` (0966) |
| C | `HP - 1` | `sltu` (unsigned) | no | rewritten to `HP - 1` | 7, all tick bodies or their callees |

```text
shape A                    shape B                    shape C
a0 = victim[+0x14C]        v0 = victim[+0x14C]        v0 = victim[+0x14C]
sltu v0, a0, dmg           v1 = v0 - 1                v1 = v0 - 1
if v0 { dmg = a0 }         slt v0, v1, dmg            sltu v0, v1, dmg
victim[+0x10]  += dmg      if v0 { dmg = v1 }         if v0 { dmg = v1 }
victim[+0x14C] -= dmg      (same two stores)          (same two stores)
```

The wrapper's return is a signed word, which is what makes the
signed / unsigned choice matter. "0927 / 0966 never kill" is true of their
stager sweeps and false of their ticks, which clamp shape A.

Shape C sites:

| Wrapper site | Owner | Routine |
|---|---|---|
| `0x801F76CC` | 908 `summon_zenoir` | tick `0x801F69D8`, the `/4` splash arm |
| `0x801F7108` | 915 `summon_mushura` | tick `0x801F69D8` |
| `0x801F8114` | 928 `summon_palma` | tick `0x801F69F4` |
| `0x801F7E4C` | 929 `summon_mule` | tick `0x801F69FC`; the apply is 117 instructions later at `0x801F8020` |
| `0x801F7BA0` | 932 `summon_meta` | tick `0x801F6A34` |
| `0x801F7CCC` | 933 `summon_terra` | tick `0x801F6A30` |
| `0x801F8E04` | 934 `summon_ozma` | tick `0x801F6A40`; apply at `0x801F8F9C` |

0929 and 0934 park the return in a saved register across a branch, so a census
has to follow the roll register to its apply rather than window the call.

**PROT 0910 picks its cap at run time.** The applier `0x801F81DC` counts its
slashes in the module word `0x801F8DAC` and chooses the cap from that count:
`HP - 1` on slashes 1..3 (`0x801F88D8` / `0x801F88E4`), live HP on slash 4
(`0x801F88E8`), with one `sltu` at `0x801F88F0` either way. Kill capability
there is per hit. A cap of `HP - 1` on a victim already at `0` is `0xFFFFFFFF`
(`lhu` then `addiu -1`), so nothing clamps.

The applier is a per-slash state machine. Each slash owns a progress word at
`0x801F8D9C + slash * 4`. A call returns at once when the word has reached
`speed << 6` (`0x801F8264`); otherwise it grows the word by `rate * speed`
(`0x801F8280`, `rate` = `0x1F800393`, `speed` = `0x1F80037D`) and lands the
hit (counter, wrapper roll, cap, reaction) only on the call that carries it
over the limit. The tick `0x801F69EC` calls it from three sites
(`0x801F78E8`, `0x801F7928`, `0x801F7A08`); the roll is
`addiu a0, zero, 0x12` / `addiu a1, zero, 7` / `jal 0x801DD0AC` at
`0x801F8874..0x801F887C`, and the HP store is `sh v1, 0x14C(s2)` at
`0x801F8910`. Arm `9` starts slash `i` once `ctx[+0x6D8]` passes
`(i + 2) * speed * 16`, so the four slashes overlap, and arm `0x0A` keeps
calling all four until the last has landed and a `speed << 7` countdown
(`0x801F8DB0`) has drained. Arm `9` tests its exit once a pass (`0x801F7960`), so at a
frame step of `4` it leaves on timer `800`, a whole pass past `96 * speed`; leaving on the first
vsync over that drops the pass's other slash steps and lands the later three hits a pass late.
At four vsyncs a tick those gates give arm `7` 65
ticks and arm `9` 25, the measured dwell. Port:
`seru_magic_ticks::swordie_slash_step`, driven by
`World::run_cast_module_code` on the world's frame step. Each landing rolls for
real and applies its quarter, and the four are the cast's damage. Slashes 1..3
store `0` into the readout flag (`0x801F88DC`) and the fourth does not, so the
cluster opens on it as `4 HIT`.

### Row sweeps

<a id="the-two-aoe-sweeps"></a>

Two **stagers** apply damage across a row, driven by the move script through
opcode `0x20` rather than by the phase machine:

| | PROT 0927 (Juggernaut) `0x801F85A8` | PROT 0966 (Evil Seru Magic) `0x801F8D64` |
|---|---|---|
| seats swept | `actor_table[3 ..]`, the enemy row | `actor_table[0 ..]`, the party row |
| bound | `ctx[+1]` (monster count) | `ctx[+0]` (party count) |
| skips | `+0x14C == 0`, `+0x16E & 4` | the same two |
| wrapper | `FUN_801DD0AC(0x12, 7, seat)` | `FUN_801DD4B0(0x100, ctx[+0x13], seat)` |
| clamp | shape B | shape B |
| also writes | - | `+0x1DA = +0x1F1`, `+0x1DC += 1`, `+0x21D = 2` |

Cort's ESM sweep stages each victim's knockdown and drops every hit seat into
slow motion. Four **tick** bodies sweep the party row
`actor_table[0 .. ctx[+0]]` too, all with shape A, so they kill:

| Body | Sweep arm | Site |
|---|---|---|
| 938 `0x4E` Chaos Breath | phase `2` | `0x801F7750` |
| 938 `0xB7` Mystic Circle | phase `3` (table word 3 at `0x801F69E4`) | tests only `+0x14C == 0` (`0x801F70D0`): **no Stone guard**, it hits a petrified seat |
| 965 `0xB6` Doomsday | phase `0x0B` (the `beq v1,0x0C` / `slt` pair at `0x801F6AE8` sends it to `0x801F7648`) | |
| 966 tick | arm 26 | power `0x327`, see [PROT 0966](#prot-0966-evil-seru-magic) |

**Only Chaos Breath draws between seats.** Its seat body follows the wrapper with two
`rand()` calls for Venom and Toxic (`jal 0x80056798` at `0x801F7888` / `0x801F78B0`).
Mystic Circle's (`jal 0x801DD4B0` at `0x801F70EC`, the numeral at `0x801F7100`) and
Doomsday's (`0x801F77B4..0x801F7840`: the wrapper, the numeral, the clamp, the HP store
and the knockdown stage) run from one wrapper call to the next with no draw. A
`--wrapper-trace` recording of Doomsday enters its three rolls on seeds exactly three
draws apart. The port drew the status pair for all three bodies, so the second and
third victims rolled on other words: on retail's seed the film landed `2243`, `2370`
and `2359` against the recording's `2243`, `2188` and `2308`, and lands all three with
the two draws gone (`World::sweep_status_rolls`). Grade `disassembly` + `capture`.

**Each of the three raises its numerals.** Every seat body pushes the raw roll
through the popup push `FUN_801F44A0(roll, seat)` between the wrapper and the clamp:
`0x801F77D4` in Chaos Breath's, `0x801F7100` in Mystic Circle's and `0x801F77C8` in
Doomsday's. The bodies own the HP outcome and the band's fold is waived, so nothing
else raises them, and the port's three sweeps landed their HP with no number over the
party. With the pushes (`World::push_sweep_popups`) `dohaty_dohati_chaos_breath`'s
arm 3 holds retail's `366`, `343` and `358` over the row and reads `.936` against
`.926` on `--retail-steps`. Grade `disassembly` + `capture`.

### The hit tint: colour, blend and impact selector

Beside its HP write a hit arm stores the struck seat's colour word `+0x04`,
its blend `+0x0C = 0x1000` and the impact selector `+0x21F`. The selector is
not a tint: the anim decode `FUN_8004998C` sheds an effect-`0x0B` fire puff off
a selector-`1` body once its node's red lane reaches `0xB0`, and an
effect-`0x10` spark off a selector-`2` one
([the emitter](battle-action-helpers.md#the-burning-body-emitter-at-the-tail-of-fun_8004998c)), for as long as the tint state
machine keeps the byte. Blade Breath's burning victim is that emitter, not a
spawn record of the module: PROT 0962's arm 3 writes `1` (`0x801F7F68`) and the
fire comes off Gala's body on the anim tick's accumulator.

| Module | Arm, edge | Seat | `+0x04` | `+0x21F` |
|---|---|---|---|---|
| 0904 Theeder | 4, pass (`0x801F6EDC`); 5's pass clears it (`0x801F70AC`) | creature | - | `2` |
| 0908 Zenoir | 7, pass (`0x801F761C`) | creature | - | `1` |
| 0908 Zenoir | 8, pass (`0x801F7800`) | victim | `0x3FF` | `1` |
| 0908 Zenoir | 11, pass (`0x801F7D5C`, `0x801F7F64`) | victim, live row | `0x3FF` | `1` |
| 0909 Viguro | stager arm 0 (`0x801F7B74`, `0x801F7BA8`); arm 1 clears it (`0x801F7C60`) | creature | `0` | `2` |
| 0909 Viguro | 11, pass (`0x801F7260`) | live row | - | `2` |
| 0909 Viguro | 13, pass (`0x801F76F8`) | live row | `0x3FF00000` | `2` |
| 0914 Gola Gola | 12, pass (`0x801F7470`) | live row | - | `1` |
| 0914 Gola Gola | 13, pass (`0x801F7804`) | live row | `0x3FF` | `1` |
| 0916 Aluru | 18, pass (`0x801F8684`) | victim | - | `2` |
| 0923 Gilium | 20, pass (`0x801F8A24`) | live row | `0x3FF00000` | `1` |
| 0932 Meta | 18, pass (`0x801F7C78`) | live row | `0x3FF` | `1` |
| 0934 Ozma | 17, 18, every pass (`0x801F7F38`, `0x801F7F58`) | creature | - | `2` |
| 0934 Ozma | 21, pass (`0x801F85D4`); 22 and 23, every pass, at the arm's head (`0x801F86CC`, `0x801F8948`); 24, every pass, ahead of its countdown (`0x801F8D4C`) | live row | `0x3FF003FF` | `2` |
| 0937 Hyper Lightning | 7, every pass (`0x801F7580`) | victim | - | `2` |
| 0948 Cross Beam | 3, pass (`0x801F7044`) | victim | `0x3FF` | `1` |
| 0950 Rolling Flare | 3, countdown at most `0x40` scalars (`0x801F7F44`, `0x801F7F48`) | both seats | - | `1` |
| 0958 Blazing Slash | 6, 7, every pass (`0x801F7440`, `0x801F7574`) | victim | - | `1` |
| 0960 Plasma Strike | `0x0D`, pass (`0x801F8200`) | victim | `0x3FF00000` | `2` |
| 0962 Blade Breath, Thunder Needle | 3, pass (`0x801F7F68`, `0x801F78E8`) | victim | `0x3FF`, `0x3FF00000` | `1`, `2` |
| 0963 Genocidal Cannon | 14, pass (`0x801F7D20`) | party row | `0x3FF` | `1` |

The table is `legaia_engine_cast::cast_module_impact`, applied by
`World::apply_module_impacts` after the views' fold-back; PROT 0962 stores
through its chain (`BladeBreathShape::strike_sub_flag`), and PROT 0903 and 0904
through their tick ports. Theeder's arm 4 stores its creature's `2` right behind the
installer `FUN_801F19EC` (`0x801F6EC4..0x801F6EDC`), which the host runs after the tick,
so the store waits for the seat (`ModuleCamState::creature_impact`) as a clip staged on
the same pass does. A store is told from a word the tick left alone by the view's copy
from before the tick, and the view of a creature not yet seated starts on the words the
installer leaves (`+0x04 = -1`, `+0x21C = 0`), not on what the slot last held: a hide
that stores a colour word of `0` over a slot already at `0` is still a store, and a
flag-only store carries no colour.

**A selector outlives its colour only under a full blend.** The tint pass retires
`+0x21F` once `+0x0C` has drained to zero, so a hit arm that stamps the selector
without the blend leaves the fire a few frames. Blade Breath's `0xA2` and `0xA3` hit
arms stamp `+0x04` and `+0x0C = 0x1000` beside it (`0x801F7F50..0x801F7F68`,
`0x801F78CC..0x801F78E8`): a write watch of the victim reads the blend draining `0x80`
a battle frame from the fourteenth frame on, the fire burning some forty. Plasma
Strike's arms 5 and `0x10` clear the victim's selector with its colour and state as
they pass (`0x801F7C0C..0x801F7C18`, `0x801F85CC..0x801F85D4`). Grade `disassembly` +
`capture`.

**The selector burns only a red body.** A selector-`1` body sheds fire once its red
lane reaches `0xB0`, and a store of the selector alone leaves a body's colour where it
stood. Rolling Flare's arm 3 also stores the tint state `+0x21C = 7`, the soft red,
through the last `0x60` scalars of its countdown (`0x801F7F00..0x801F7F28`), ahead of
the selector's last `0x40`, and its pass puts the state back to `0`
(`0x801F800C` / `0x801F8010`) while the selector stands: the red ramps down and the
fire stops with it. The table carries a tint-state store beside the selector. Without
the red the Gola Gola recording's two bodies shed nothing and its `rand()` stream ran
four draws a body a battle frame short; with it the draws match retail frame for frame
and the film reads `.893` against `.878`. Grade `disassembly` + `capture`.

The same pass turns the victim onto the caster: `FUN_80019B28(caster, victim) + 0x800` into
`+0x46` (`0x801F7FE4..0x801F7FFC`), behind the knockdown's stage, so the knockdown slides along
that heading and arm 4's shot on the victim's display pair follows it.
`rugi_gola_gola_v2_rolling_flare`'s Vahn turns `684` to `724` on the hit; unturned, his slide ran
`40` units of heading off and the film read `.9801` on `--retail-steps`, where it reads `.9976`
(arm 4 `.994` against `.935`). Grade `disassembly` + `capture`.

**Both stores read the drained word.** Arm 3 stores the word less `scalar * delta`
(`sw v1,-0x7950(s0)` at `0x801F7ED8`) and loads it back for each test (`lw` at
`0x801F7F10` and `0x801F7F30`), so the red and the selector land on the pass whose drain
takes the word to `scalar * 0x60` and `scalar << 6`. The pass also adds `scalar << 6` to the
drained word for arm 4 (`0x801F7F64..0x801F7F74`). Tested on the word the pass opened on,
both stores come a pass late, the fire starts a frame behind retail's, and its `rand()`
draws part from the recording there: `rugi_gola_gola_v2_rolling_flare` reads `.956`
against `.906` on the opening word plain, `.971` against `.915` on `--retail-steps` and `.974` against `.972` on arm 3 with
`--rand-track`. Grade `disassembly` + `capture`.

**PROT 0964's Element Strike body** writes through the standing-in creature (seat 7)
and its hit loops. Its arm 1 forks into Flame (phases `2..=7`), Wind (`0x32..=0x37`)
and Thunder (`0x64..=0x69`), and the stores sit on each run's `k = 3` and `k = 4`:

| Run, arm | Edge | Seat | `+0x04` | `+0x21C` | `+0x21F` |
|---|---|---|---|---|---|
| Flame `k = 3` (`0x801F828C..0x801F829C`) | pass | creature | - | `3` | `1` |
| Flame `k = 4` (`0x801F82D0`) | every pass | creature | - | - | `1` |
| Flame `k = 4` (`0x801F8608..0x801F8618`) | pass, the hit loop | party seats with HP | `0x3FF` | - | `1` |
| Wind `k = 3` (`0x801F7AD0`) | pass | creature | - | `8` | - |
| Thunder `k = 3` (`0x801F7208..0x801F7218`) | pass | creature | - | `4` | `2` |
| Thunder `k = 4` (`0x801F7238`) | every pass | creature | - | - | `1` |
| Thunder `k = 4` (`0x801F7598..0x801F75A8`) | pass, the hit loop | party seats with HP | `0x3FF00000` | - | `2` |

`k = 4`'s every-pass store reads the prologue's stack word `1` (`lbu t3,0x28(sp)`),
on Thunder too. The hit loops skip a seat with no HP or with `+0x16E & 4` ahead of the
hit (`0x801F850C..0x801F8528`); the host reads the HP after the tick's hits and does
not read the status bit. With these the Rogue Flame recording's arm-6 `rand()` draws
read `293` against retail's `645` (`27` without them), arm 7 `791` against `1590`. Grade
`disassembly`.

What the burn still sheds in retail shows on a rand-word watch of the same cast
(`--watch 0x80009010`, each draw with its caller). Through arm 7 retail runs `322`
burning-body emits (`0x8004A61C`, four draws each, `ra` `0x8004A634`, `0x8004A670`,
`0x8004A6B0`, `0x8004A744`) over its `49` passes, some six a pass to the arm's end,
beside `200` draws from `0x801E01D4` and one frame-driver draw a pass (`0x80046D34`).
On the engine's film arm 7's draws fall from `61` a pass to `11` by its fourteenth
pass (`1178` against `1632`), and retail's ghost walk keeps drawing seat 7 through the
arm's first `294` vsyncs where the engine's stops twenty ticks in. Grade `capture`.

No store keeps the party lit. Sampled each vsync on
`battle_rugi_rogue_rogue_flame_mid_cast`, a party seat's `+0x21F` is `1` from the hit
loop's pass to the moment its colour word reaches neutral: `+0x21C` is `0`, `+0x0C` is
`0`, and the tint machine's decay arm eases the word from `(0x3FF, 0, 0)` by `32` a lane
a battle frame (step `4`) and then retires the selector, `16` frames on and well before
the arm ends. The engine's party seats run the same law. What burns to the arm's end is
seat 7: the golem's `+0x21F` stays `1` (the `k = 4` every-pass store) under a red word
`0x3FC`, and its strike clip `1` keeps the committed id `0x11` until its natural end,
`265` vsyncs into the arm, so the after-image walk draws its two ghosts and each sheds
the body's fire. `k = 4` stages `0` bare (`sb zero,0x1da(v0)` at `0x801F8378`, Wind's at
`0x801F7B78`, Thunder's at `0x801F72E4`, no `+0x1DC` store beside it), which waits for
that end; the engine had committed it at once, and the golem stood on its idle from
the arm's first pass. The port holds the stage to the clip's end
(`CLIP_GATED_MODULES`, the capture band's spell naming the module), and a creature the
`k = 5` pass takes off draws no ghosts from the history it keeps
(`battle_ghost_draws`). The engine's clip still ends sooner in the arm than retail's,
which is the arm's [frame span](battle-stage-camera.md#a-frames-span). Grade
`disassembly` + `capture`.

### The draws a recording names

Every frame draws the frame driver's `rand()` word, and every other draw of a cast
comes off the same stream, so a summon film on its own steps stays on retail's words
only while each frame makes retail's draws. A `--watch 0x80009010` recording logs every
store into the seed word with its `ra`: the module's own sites (slot-B addresses), the
burning-body emitter (`0x8004A634..0x8004A884`), the effect walker
(`0x801DFF6C` / `0x801DFFD4` / `0x801E01D4`) and the frame driver (`0x80046D34`).
Held against the engine's per-tick `rand` column at the first pass whose word leaves
retail's (the LCG distance of each side's next word from the last shared one), each place
the plain films parted named one unported site:

- **A tick body's own pool spawns.** Some arms call the `efect.dat` pool spawner
  `FUN_801DFDF0(id, point, angle)` behind their part spawns, and the effect's children
  draw on the stream from that pass on. The port carries them as
  `ArmDirection::effects`, staged behind the arm's seats on the same anchor:

  | Module | Arm | Effect | Point | Angle |
  |---|---|---|---|---|
  | 0905 Vera | 9, pass (`0x801F7B9C..0x801F7BA8`) | `0x14` | the restored target's `+0x34` | its heading |
  | 0908 Zenoir | 4, pass (`0x801F6FA0..0x801F6FBC`) | `3`, then `0x20` | the seat's grid point | `0` |
  | 0911 Orb | 9, pass, behind each live member's ring (`0x801F7A4C..0x801F7A60`) | `0x14` | the member's `+0x34` | its heading less `0x800` |
  | 0918 Kemaro | 8, pass (`0x801F773C..0x801F774C`) | `1` | the creature, grounded (`+0x36 = 0`) | `0` |

  Zenoir's arm 4 draws `97` words on its pass and `8` a frame after it; without the two
  spawns the plain `0x86` film leaves retail's stream at arm 5, with them it holds it
  to arm 11, and the film reads `.964` against `.924` (arm 7, the rays
  stager arm 1 jitters, `.962` against `.807`). Vera's and Kemaro's films hold retail's
  words to the end of the cast.
- **Theeder's creature sheds sparks through arm 5** (the selector row above): twelve
  emitter words a frame.
- **Mushura's arm 0 scatters the empty monster seats.** For each retail seat `3 + i`,
  `i` from `ctx[+1]` to `3`, the ground pair takes `rand() % 1025 - 0x200`, `x` first
  (`0x801F6BC8..0x801F6C58`): six words on a lone-monster fight, ahead of every later
  deal of the cast.
- **Orb's arm 2 seats its sixteen stars on its own pass** (forty words,
  `0x801F6CDC..0x801F6D70`), not on arm 3's first tick with the flash discs the
  body-paced director hands over.
- **Iota's stager caller lives to late in arm 9.** Arm 3 seats record `0x801F8420`,
  which calls the stager every frame (three words a call, `0x801F8050..0x801F8100`),
  and parks it in handle `0x801F8C3C`. Arm 9 halts it only on a held pass that finds
  the drained countdown at or under `scalar << 6`, and clears the handle
  (`0x801F790C..0x801F794C`); the presentation decoder places that kill on the arm's
  first pass, since a `beq` on the handle stands between the guard and the store, and
  stops the volley a whole arm early. The hand port makes the kill
  (`World::apply_iota_writes`): the `0x93` film reads `.995` against `.986` (arm 9
  `.996` against `.913`) and holds retail's words to the Done band.
- **Orb's heal effects fall on arm 9's own pass.** The arm's pool spawns
  (`0x801F7A4C..0x801F7A60`) are made from `World::orb_arm_writes` on the pass.
- **Juggernaut's row sweeps fall on the caller's frame.** Stager arms 3 and 4 roll the
  summon damage inside the calling part's step (`0x801F8698` falls into arm 4); their
  rolls run with the frame's other stager calls (`World::run_juggernaut_sweeps_now`),
  and the fades and shakes the same calls make stay on the module's tick.
- **Swordie's strike clip draws at its wrap.** PROT 0910's arm 7 stores the solo byte on the clip while it plays (`0x801F7708`), so its first commit draws no track coin and the re-commit at the clip's end does (`0x8004BE18`, `0x8004E2BC`).
- **A seat pass that commits a clip walks it again.** The node tick commits and then runs the new clip's script and cues on the same pass (`0x80047BC4..0x80047C38`): Mushura's arm 5.
- **Meta's puff tail reads the phase the arm left.** It reloads the byte behind the arm's store (`0x801F83C8`), so the pass that leaves arm `0x15` sheds nothing.
- **Chaos Flare burns nobody.** Its arm 8 stores the colour word alone (`0x801F7478..0x801F749C`). No capture-class module reads the move-power record's status, so `apply_enemy_move_status` skips them all.
- **A stager call that opens a record's program runs on the seating frame.** Megaton Press's arm 9 emitter calls stager arm 2 as its first op: 72 words on that pass. A part a call seats is followed in the walk by the call's later seats: arm 10's emitter `0x801F8E18` has `0x801F8E60` behind it, so the ring its first walk step calls for takes its own first step on that frame.
- **The parts tick ahead of the effect walker.** A stager's words come off the stream before the mirror word of each child the draw seeds (`jal 0x801E0080` at `0x80048128`). The port walks the pool first, so `World::tick_summon` deals the walker's words again when a stager drew.
- **Zenoir's kill does not sink.** The hit stores `+0x225 = 2` on a seat it kills (`0x801F7D98`, `0x801F7FB0`), and the defeat fade tests it ahead of its sink (`0x8005042C..0x80050438`). The body shatters where it stands; a sunk one drops puffs below the floor, which draw nothing.
- **Jedo's sparks are jittered.** Arms 5..7 seat record `0x801F8E20` every pass at
  `x = rand() % 0x301 - 0x180`, `y = rand() % 0x301 - 0x600`, on the creature's
  `z + 0x180` (`0x801F6FA0..0x801F7028` and its two copies).
  Arm 7 seats it only while its drained word stands at `0xA1` or more (`slti v0,v0,0xa1`
  at `0x801F72A0`, which branches past the spark to the ring shrink): arm 6's pass
  leaves the word `0xC0` up, so a `--watch` of the seed reads seven sparks over the
  arm's 48 passes. Seated on every pass, the spark draws `81` words more in the arm and
  every later deal stands off retail's; gated, the `0x9D` film reads `.981` against
  `.973` (arm 7 `.979` against `.867`).

Grade `disassembly` + `capture`. The sites a recording names that stay open are listed
in the [open threads](../reference/open-rev-eng-threads.md#battle--rendering).

### A bare stage byte waits for the clip's end

A creature's `+0x1DA` store with no `+0x1DC` bump commits at the playing clip's
natural end (`FUN_80047430` -> `FUN_8004AD80` at `0x80047B54`), a looping clip's
included; the bump cuts at once. The arms that wait on a cursor or on a clip read
the difference. PROT 0914 stages clip `1` bare beside the installer on arm 3, so
Gola Gola's fall from the sky (appear clip `0`, 75 keyframes at the installer's
rate `2`) carries arms 4 to 7. Committed at once, the fall never played, and arm 8
parked out its wait on the wrong clip. `CLIP_GATED_MODULES` lists the modules whose
directors carry their bumps (`creature_restage`). PROT 0932 is one: its arms `0xA`,
`0xC` and `0xE` bump, `0xD` and `0xF` do not, and it also seats its creature at
scale `0x1800` (`0x801F6EF4`). Modules outside the list keep the at-once commit
until their stage stores are read the same way: enlarging the list without the
bumps parks the arms that wait on a cut.

### A cut bit over the playing clip re-commits it

The anim tick's two cut paths call the commit `FUN_8004AD80` with no compare of the
staged byte `+0x1DA` against the playing clip `+0x1D9`: bit 0 of `+0x1DC` at once,
bit 1 once the cursor is two frames past the entry's gate frame, both refused only by
the entry's `+0x76` lock (`0x800478EC..0x80047A40`). The commit itself compares the
two bytes only to key off a held sustained cue (`0x8004AE54..0x8004AE68`) and
re-installs the entry whatever they hold: cursor `0` (`0x8004B064..0x8004B068`), the
effect and cue cursors zeroed, the rate decay. So a byte equal to the playing clip
under a cut bit is a re-commit, and only a byte with neither bit waits, for the
natural end, which re-commits it too. The port's commit takes a byte equal to
the playing clip under a cut bit as well (`World::commit_staged_battle_anim`),
the battle actors' one commit path for the party, the monsters and the creature seat
(the field's actors run another). A bump an earlier cast left on a bare seat, and
PROT 0915's own bump behind its installer (`0x801F6E64..0x801F6E70`), reach the
creature's first tick as that bit over the installer's zeroed byte, and the seat pass
ends on cursor `0` with the rate lifted to `4`, as the recordings read.

Over the film sets the rule moves little: it fires on Mushura's seat, three enemy casts
(Blazing Slash and the Rogue golem's two) and fifty of the sixty-five strike films,
where the strike loop's bit-1 stages over the idle re-commit it. The strike and arts
means hold (`.9839`, `.9428`), the Seru set holds `.9717`, the enemy casts move by at
most `.001`, and no `battle_` still moves. Grade `disassembly`; the measurements
`capture`.

### A staged caster clip between its stage and its idle

A capture-class body stages its caster's clip once and says nothing more until its
closing store, and three rules of the anim tick decide what the body does in between.
Each was read off a film whose caster stood on another clip, or another keyframe, than
retail's.

- **The natural end commits whatever is staged.** `FUN_80047430` zeroes `+0x1DA` only
  when `+0x1DC` bit 2 is up (`0x80047B30..0x80047B44`), then calls the commit
  unconditionally (`0x80047B54`). The action SM routes a capture cast past the state
  that raises bit 2 (`0x2A`'s terminator), so a clip the module staged and left staged
  re-commits from its first keyframe at every end. Ultra Charge stages `7` with the bump
  in arm 0 and stores nothing until arm 1's pass: `nilboa_koru_pre_ultra_charge`'s
  recording wraps the clip at cursor `464` three times. Port:
  `cast_module_ticks::capture_caster_clip_loops`, read by `World::finish_staged_clip`.
- **A park stands until the module clears its budget.** The closing store is a trio,
  `sb zero,0x21b` / `sh zero,0x176` / `sb zero,0x1da`, on one arm's pass: the park is
  released, the clip runs on from its window to its natural end, and the idle commits
  there. The idle byte alone leaves the clip on its park until the band ends.
- **A monster under a zero colour word does not tick** (`0x800474D4..0x800474E0`), so a
  cut that hides the caster by colour stands it on the keyframe the cut found until
  something shows it again.

| Body | Closing store | What the recording holds |
|---|---|---|
| 0962 `0xA5` Ultra Charge | arm 1's pass, `sb zero,0x1da` with the bump (`0x801F6D14..0x801F6D20`) | clip `7` wrapping through arm 1, cut to idle on the pass |
| 0935 Earthquake | arm 5's pass, the trio (`0x801F7A80..0x801F7A8C`) | clip `9` off its window at `512`, idle from cursor `712` in arm 6 |
| 0936 Hyper Crush | arm 6's pass, the trio (`0x801F78B0..0x801F78B8`) | clip `0x0B` parked on `128` through arms 4 to 6, idle after `272` in arm 7 |
| 0937 Hyper Lightning | the `0xFF` arm, the trio (`0x801F780C..0x801F7814`) | the park to the band's end |
| 0950 `0x5A` Rolling Flare | arm 3's pass, the trio (`0x801F8000..0x801F8008`) | clip `8` parked on `304`, running out through arm 4 |
| 0940 `0x3C` Glare | arm 1 stages the idle bare on every pass (`0x801F6D94`); its cut hides the caster (`sw zero,0x4` / `sb 0xFF,0x21c` at `0x801F6EC4..0x801F6EC8`) | Medusa's clip `8` on cursor `1024` through arms 2 and 3, running out in `0x51` |
| 0960 `0x7B` Plasma Strike | arm 16's pass, the trio with the bump (`0x801F8568..0x801F857C`) | the close clip `0x0F` cut to idle on the pass, at cursor `382` |

Glare's arm 1 also hides every party seat but the victim and every monster seat but the
caster on each pass, ahead of its gate (`+0x21C = 0xFF`, `+0x04 = 0`,
`0x801F6CB8..0x801F6D80`), and its cut shows the victim (`0x20080200`, flag `0`). Zora's
rate drops to `4` on the same passes (`0x801F6C90..0x801F6C9C`). Ultra Charge's `0xB5`
formation stores rate `4` on both arms (`0x801F6AF4`, `0x801F6C30`). Ports: the bodies'
directors (`CaptureSeatWrite::loop_release`, `CaptureCamArm::others_every_pass`).

Over the enemy set, with the closing stores against without them, the films read `.987` against `.952` (Glare), `.864` against `.839` (Ultra
Charge), `.913` against `.900` (Rolling Flare), `.904` against `.899` (Hyper Crush) and `.990` against
`.988` (Van Saryu's Earthquake) on the plain seat, with no cue moved. A body whose
closing store is not ported keeps the one play and the converge on idle. Grade
`disassembly` + `capture`.

**The close decides the Done band's rates.** Plasma Strike's trio comes with the
`+0x1DC` bump, so Lu Delilas is on idle when the band leaves. The action SM's rate
restore `FUN_801E93C8` runs only while the acting monster's committed clip carries a
zero `+0x87`, and the close clip `0x0F` is a solo clip: left to play out, it holds the
caster on rate `2` and the victim on `4` through `0x51` where the recording reads `8`
on both from the band's first pass. With the store the film's `0x71` reads `.987` against
`.782` without it and `0x51` `.985` against `.955`.

**What the films still list.** A pass over every enemy film on the recording's own
steps, holding each seat's clip, cursor (off the idle) and rate against retail's at
each pair, lists no other capture caster on another clip than retail's for more than a
handful of pairs: the rows of `CAPTURE_CASTER_STAGES` whose clips park on a window
never reach a natural end while staged, and Ultra Charge is the one whose clip wraps
there. Cross Beam's caster stands on clip `8`, cursor `416`, for the three passes of
`0x71` and `0x50` where the port's is already on idle.

That one is the tick, not the close. Arm 5 shows the Curry Devil (`+0x04 = 0x20080200`)
and stages idle with the bump on one pass (`0x801F7238..0x801F7240`), and the bump's
commit is the anim tick's (`0x800478EC..0x80047948`); the clip carries no `+0x76` lock.
But the tick skips a seat whose render node's colour word is zero
(`0x800474D4..0x800474E0`), arm 2's hide left it zero, and only the body's next deep
draw refreshes it. A `--ghost-trace` recording of `ropeway_curry_devil_pre_cross_beam`
holds the staged byte at `0` from vsync `559` and the clip on `416` until `569`, four
passes into `0x51`, as the Done band's pan brings the body back into the frame; its
first after-image ghosts are drawn from `565`, and the frames cost `327` to `505` until
then and the clamp after. The port holds a module's caster bump for the anim tick only
where the skip lets it through: a monster caster whose node word last latched zero keeps
the bit (`CastFxState::module_bump_deferred`) until the tick runs, and the tick commits it
then. The film's Curry Devil holds clip `8` on cursor `416` through `0x71` and `0x50`
and takes idle four ticks into `0x51`, where the recording's takes it six vsyncs in. The
body is out of the frame through those passes, so the film's image does not move. Grade
`disassembly` + `capture`.

### One owner per hit

**The flurry lands in the module, not in the hit kernel.** A cast clip's hit
events run the damage kernel `FUN_801EC3E4` like any swing, but the kernel
only applies the combo total once the strike cursor `ctx[+0x15]` is parked at
`0xFF`, and during a cast it is not (it reads `0` mid-cast in a captured
Plasma Strike). Each hit adds to the victim's combo accumulator `+0x00` and
the bar's `+0x10`, and live HP keeps the damage. 960's arm `0x0C`
(`0x801F8098..0x801F80C8`) lands it: `total = victim[+0x00]` clamped to
`+0x14C`, `+0x14C -= total`, `+0x00 = 0`. Arm `0x0D` then fires the burst:
`li a0,0x1C0` / `lbu a1,0x13(ctx)` / `clear a2` / `jal 0x801DD6B4` at
`0x801F8160..0x801F816C`, aimed at seat `0`, followed by the shape-A clamp,
the `+0x10` accumulate and the HP write (`0x801F818C..0x801F81CC`). A Plasma
Strike is exactly two HP writes. A port that stops 960 short of arm `0x0C`
leaves the bar below live HP, and the action SM's `0x51` settle gate
(`FUN_801E7250`, a plain `+0x14C` vs `+0x172` compare) never opens.

Every `jal` to a wrapper in `0903..0966` is a hit the cast owes once. The port
gives each exactly one owner:

- **The fold** is the default. A body the port runs with a neutral wrapper
  return (`None`, `|_| 0`, a zero heal) writes no HP, and the band's generic
  fold rolls the cast with the baked power. That covers the player-Seru and
  summon ticks with one whole-roll hit and every single-target capture body
  except Plasma Strike's burst.
- **The tick** owns the outcome where a body rolls in-tick, and the fold is
  waived:
  - PROT 0927 for a party caster: both stager sweeps (arms 3 and 4,
    `0x801F8758`, leaving 1 HP) and arm 26's hit (`0x801F7E0C`, which can kill)
    take the whole summon roll, so three hits are the cast's damage and the fold
    only banks their XP.
  - The player summons whose hits are scaled rolls, through
    `World::summon_module_roll`: PROT 0908's three sites (`/ 4`, `* 3 / 4`,
    `* 2 / 3`), PROT 0910's four slashes (`/ 4` each) and PROT 0915's two sites
    (`/ 4` each). A fold here would land the whole roll on top. The roll still
    does what the finisher does on any roll (spell XP, spirit gauge, rumble)
    and the XP banks when the fold is waived. A monster's cast of these ids has
    no such roll and keeps the fold.
  - PROT 0927 / 0966's stager sweeps: the fold runs the stager itself,
    `run_cast_module_aoe_for`.
  - The three whole-row tick sweeps (PROT 0938's two and 0965's), waived by
    `tick_body_owns_the_fold` once the phase is past the sweep arm. The waiver
    is keyed on `(entry, body)`, because six images put a body at
    `0x801F69D8` and only 0965's is Doomsday.
  - The three trampoline-arm sweeps (PROT 0941 `0xB9`, 0950 `0xAB`, 0956
    `0x71`), waived by `arm_sweep_arm` past the arm.
  - PROT 0966's arm-11 stager hit and PROT 0960's burst, which raise
    `module_skips_fold`.
  - PROT 0959's eleven wrapper hits, which its director names one by one
    ([above](#prot-0959-megaton-press)) and which waive the fold for the
    whole cast. The waiver holds through the chain arm that opens the fold
    (arm 7, the first with a wrapper site): that arm's own skip computation
    ORs into it rather than replacing it. Replaced, it opened the fold on a
    cleared skip and Megaton Press's first pass landed a generic roll beside
    the site-0 hit, `141` where a retail recording of
    `nivora_duel_pre_megaton_press` lands `67`
    (`megaton_press_folds_no_generic_roll_beside_its_sites`). Grade
    `capture`.

Whatever rolls the wrapper in-tick must waive the fold on the same branch.
Two module HP writes are not wrapper rolls and owe the fold nothing: PROT
0907's kill / confuse fork and PROT 0924's finale `sh zero, 0x14c` at
`0x801F76A0`. The tests
`no_capture_module_lands_its_hit_through_both_the_tick_and_the_fold` and
`no_seru_or_summon_tick_writes_hp_beside_its_fold`
(`crates/engine-core/src/world/tests/cast_band.rs`) drive every choreography
and check the rule.

### Stat-block writers

<a id="the-band-has-eight-stat-block-writers-not-one"></a>

A sweep of all 64 images for `sh` with an immediate in `+0x150..+0x16D` (the
HP / MP / AGL triplet, the five `(working, base)` stat pairs and the
initiative key) finds stores in **eight** images:

| Image | Routine | What it does to the block |
|---|---|---|
| 0940 `cast_glare_divide` | `0x801F78B8` | the `0xAE` coin flip: `+0x14C` / `+0x150` / `+0x154` / `+0x156` / `+0x158` on one of two exclusive branches of five stores, plus `+0x16C` at `0x801F8064` |
| 0942 `cast_power_up` | `0x801F7D34` | one store: `+0x156` (AGL base) `= record[+0x0E] * 3 / 2` |
| 0943 `cast_curse` | `0x801F6A04` (`0xB5`) | the MP pair `+0x150` / `+0x152` at `0x801F6D08` / `0x801F6D1C`, over `0 .. ctx[+0]` with no liveness guard |
| 0945 `cast_water_column` | `0x801F69F8` (`0xBA`) | arm 2 (`0x801F6DA8..0x801F6E44`): all ten stat halfwords `x + (x >> 2)`, then the same `+0x156` write as 0942 |
| 0954 `cast_fatal_decision` | `0x801F6A58` | halves stat halfwords (`srl 1`, then `bnez` / `addiu +1`: floor of `1`), ORs status bits into `+0x16E` |
| 0955 `cast_white_shield` | six bodies | [below](#the-four-prot-0955-bodies-that-write-no-damage), plus two turn-steal `+0x16C` clears |
| 0925 `summon_spikefish` | `0x801F6A00` | `+0x16C` only, at `0x801F7A70..0x801F7A88` |
| 0956 `cast_water_hazard` | `0x801F69D8` | `+0x16C` only, at `0x801F7098` |

0945's operands are all `lhu` and the shift is `srl`, so a stat near `0xFFFF`
wraps. The AGL write is shared verbatim: `+0x156` takes
`record[+0x0E] * 3 / 2` through `0x801C9348[ctx[+0x13] - 3]`, in PROT 0942 at
`0x801F8060..0x801F8074` and in 0945 at `0x801F6E38..0x801F6E44`. Neither
writes `+0x154`, so the working gauge picks the buff up at the next round
reset. Ports: `cast_module_ticks::power_up_tick`, `all_stats_surge_tick`.

#### The four PROT 0955 bodies that write no damage

<a id="the-four-prot-0955-bodies-that-write-no-damage"></a>

| Body | What its working arm writes |
|---|---|
| `0x801F8F0C` White Shield | both halves of both defence pairs (`+0x15C` / `+0x15E`, `+0x160` / `+0x162`) = the caster's **record** base `x 3/2`, read through `0x801C9348[seat - 3]`; idempotent, since the source is the record |
| `0x801F7158` Power Charge | both halves of the ATK pair (`+0x158` / `+0x15A`) `+= x >> 2`, each capped at `999` (`sltiu 0x3E8` at `0x801F74D4`) |
| `0x801F7FA4` Melt Spray | ten halfwords (ATK, UDF, LDF, SPD, INT, working and base), each `x - (x + 9) / 10` |
| `0x801F6A28` Void Accessories | `rand() % 3` picks one of the victim's accessory slots (`record[+0x19B + slot]`); on a second `rand() & 1 == 0` and a non-empty slot it refunds the id to the bag (`FUN_800421D4`), clears the record byte and rebuilds the ability bitfield (`FUN_80042558`) |

Melt Spray's cut is the `0x66666667` reciprocal with `sra 2`: a tenth of
`x + 9` (`0x801F8324..0x801F83E4`, and the base halves from `0x801F8448`), never
more than the stat, so the difference is never negative. Each store is followed
by `bnez ...; addiu v0,v0,1`, which lifts the zero a stat of `0` or `1` lands
on to `1`. This differs from the item buffs' `x * 6/5` clamped to `0xFFFF`
([battle-formulas.md](battle-formulas.md)). Read as a fifth, the reciprocal would
make a Melt Spray take twice the stats retail takes and turn a stat of
`0` or `1` into `65535`; the capture-camera differential runs the debuff on
the pass arm 3's countdown runs out over random stats and the floor's edge
values, and the two agree. The `battle_map03_acid_slime_melt_spray_mid_cast` state
played forward in PCSX-Redux confirms it: the victim's ten halfwords read ATK `122`,
UDF `190`, LDF `183`, SPD `110` and INT `126` (both halves) through arms 1..3 and
`109`, `171`, `164`, `99` and `113` from the pass arm 3 leaves, a tenth each, where a
fifth would have left ATK at `96`. Grade `disassembly` + `capture`.

**The turn steal.** The other two 0955 bodies steal the victim's turn.
Kiss of Death's miss arm (`0x801F8CF4..0x801F8D54`) refunds the victim's
queued item when `+0x1DE == 1` and `+0x16C != 0`, clears `+0x1DE`, and only
while `+0x16C` is non-zero clears it and bumps the turn cursor `ctx[+0x1A]`.
Terror Scream's arm 3 (`0x801F7E18..0x801F7E4C`) tests the Item category
alone: it refunds on `+0x1DE == 1`, then clears `+0x1DE` and `+0x16C` and bumps
the cursor whatever the key held, so a victim that has already acted still
advances the cursor. It cannot get a used item back twice: the item band's
exit, state `0x40`, clears the acting member's `+0x1DE` as it stores `0x50`
(`sb zero,0x1de(s3)` at `0x801E4274`), so only an item committed and not yet
used (the item window took the copy out of the bag at commit) is refunded. The port keeps the two apart, not both as
Kiss of Death's; the capture-camera differential runs arm 3 on every
category and key, with the refund call `FUN_800421D4` logged. Grade
`disassembly`. Kiss of Death
reaches it only on the odd half of a `FUN_80056798() & 1` coin flip and sets
`+0x16E` bit `0x400` beside it; its even half clears `+0x16E & 0x0F80`,
applies exactly one point of damage and stages the victim's reaction.

### Cure tiers

<a id="where-a-cure-tier-comes-from"></a>

Three ticks switch on a cure tier `1..=4` and `and` a keep-mask into the
target's `+0x16E`: PROT 0905 (Vera) at `0x801F7D68`, 0911 (Orb) at
`0x801F7BE4` and 0919 (Spoon) at `0x801F8168`. The masks are `0xFFFC` /
`0xFF84` / `0xFB84` / `0xFB84`. Tier `4` also doubles the battle AP gauge
`+0x170` under a `0x64` clamp (Vera `0x801F7F24..0x801F7F48`, Orb
`0x801F7E10..0x801F7E3C`, Spoon `0x801F8394..0x801F83C0`), the level-9 heal
doubling first reported by the_rabidsquirel from retail save-state testing
([battle-formulas.md](battle-formulas.md#the-battle-ap-gauge---every-writer)).
Orb and Spoon skip a dead seat whole, but `+0x16E & 4` skips only their HP
store; the cure ladder still runs on that seat.

The tier is not module data. All three read the battle-overlay word
`0x801F6960`, below the slot-B base: the Seru side-effect stager's output
latch. `FUN_801F3D3C` selects an 8-byte record from the
`[element][level band]` table at `0x801F6870`
(`0x801F6870 + ((level - 3) >> 1) * 8 + element * 0x20`, built at
`0x801F4420..0x801F4440`) and stores its first byte there
(`sw v1,0x6960(v0)` at `0x801F4480`). On the light row that byte is the cure
class `1, 2, 3, 4` by magic-level band. On the six damaging rows it is a
percent `5 / 10 / 15 / 20`, which matches none of the four arms, so a
non-light summon cures nothing with no second test. Below magic level `3` the
stager returns before staging, the latch holds `0`, and each module's own
`sltiu v0,v0,0x3` skips the ladder too. The table is on
[`battle-formulas.md`](battle-formulas.md#seru-magic-side-effects---the-element-debuffs-fun_801f3d3c--the-finisher-switch).

Parser: [`legaia_game_tables::seru_side_effect`](../../crates/game-tables/src/seru_side_effect.rs).
Masks and constants are in `seru_magic_ticks`; the latch is
`BattleActionCtx::follow_up_pending`, and `World::cure_selector` feeds the
ported ticks.

## Routine catalogue

<a id="the-band-as-a-port-worklist"></a>

Every routine in the band is one of the two PROT 0898 names per module (tick,
stager), a body one of those reaches, or an artefact (a null stager, an
unreferenced routine, inherited residue). "Owner" is the image whose 0898
table row or own trampoline names the VA, established from the bytes.

### Stagers

The `0x801F6734` rows, plus the bodies the catalog once listed beside them.
Verdicts:

- **DATA**: an arm switch on `a1` whose arms only call `FUN_80021B04` /
  `FUN_80050ED4` / `FUN_801DFDF0` / `FUN_80024E80` with a module-resident
  record pointer and a scale literal. The spawn pool produces its whole
  output, so the routine is not a port site: a scope row under
  `[slot_b_spawn_stagers]` in `scripts/ci/port-catalog-ignore.toml`.
- **PORT (spawn-only)**: the same shape, hand-ported. The engine runs the
  arms one by one (`cast_module_ticks`' `*_stager_spawns` modules), seating
  each spawn call on the arm and pass that makes it instead of seating the
  module's whole record set at once. The routine still writes no simulation
  state, but a hand port is a port site: each carries a `// PORT:` tag and
  none is on the ignore list.
- **PORT**: reads or writes simulation state (a damage roll with the HP
  clamp, the staged-clip bytes, `ctx+0x279`, `ctx+0x278`, the victim's
  fields). Ported in `cast_module_ticks`.
- **SCOPE-IGNORE**: nothing there. Scope rows under `[slot_b_cast_module]`: six
  null stagers and PROT 0909's three unreferenced routines (the table lists
  the stager-adjacent one).

`crates/overlay-images/tests/cast_module_data_rows_real.rs` re-derives the
spawn-only shape off the disc for every DATA and PORT (spawn-only) row, and
for PROT 0912's stager `0x801F835C`: the routine frame-matches in its owning
image, its spawn count is the one below, and it calls no damage wrapper.

| VA | Owner | Routine | Verdict |
|---|---|---|---|
| `801F6A14` | 957 (`summon_effect_table`) | cast tick body via the trampoline; damage roll (resist); writes HP `+0x14C`, staged `+0x1DA`, restage `+0x1DC`, `ctx+0x278`, phase `ctx+0x279` | PORT |
| `801F74E4` | 960 (`cast_plasma_strike`) | cast tick body via the trampoline; damage roll (bypass); writes `+0x0C`, HP `+0x14C`, `+0x1DA`, `+0x1DC`, `ctx+0x278`, `ctx+0x279` | PORT |
| `801F798C` | 957 (`summon_effect_table`) | cast tick body via the trampoline; writes HP `+0x14C`, `+0x10`, `+0x1DA`, `+0x1DC`, `+0x225`, `ctx+0x279` | PORT |
| `801F81DC` | 951 (`cast_chaos_flare`) | spawn stager, 4 spawn calls | DATA |
| `801F81DC` | 910 (`summon_swordie`) | per-slash damage applier, three `jal`s from the tick; rolls `FUN_801DD0AC(0x12, 7)`, run-time cap, writes HP `+0x14C`, `+0x1DA`, `+0x1DC` | PORT |
| `801F8EAC` | 904 (`summon_theeder`) | spawn stager, 1 spawn call (residue in 908, 910) | DATA |
| `801F6A0C` | 952 (`cast_bloody_horns`) | cast tick body (`0xB8`, Astral Slash), 5 phase arms; arms 2..4 arm the module camera and hold both pairs; writes `+0x1DA`, `+0x1DC`, anim rate `+0x21D`, `ctx+0x279`, strike cursor `ctx+0x15`; no damage site ([below](#astral-slash-rolls-no-wrapper)) | PORT |
| `801F6DD8` | 958 (`cast_blazing_slash`) | cast tick body via the trampoline; damage roll (bypass); writes HP `+0x14C`, `+0x1DA`, `+0x1DC`, `ctx+0x278` | PORT |
| `801F6EDC` | 945 (`cast_water_column`) | cast tick body via the trampoline; damage roll (resist); writes HP `+0x14C`, status `+0x16E`, `+0x1DA`, `+0x1DC` | PORT |
| `801F7F2C` | 944 (`cast_guilty_cross`) | spawn stager, 3 spawn calls (residue in 945) | PORT (spawn-only) |
| `801F8118` | 942 (`cast_power_up`) | spawn stager, 2 spawn calls (residue in 943) | DATA |
| `801F8504` | 948 (`cast_cross_beam`) | spawn stager, 1 spawn call (residue in 949) | DATA |
| `801F8578` | 919 (`summon_spoon`) | spawn stager, 4 spawn calls (residue in 920) | DATA |
| `801F86B0` | 960 (`cast_plasma_strike`) | spawn stager, 2 spawn calls (residue in 961) | DATA |
| `801F74B4` | 939 (`cast_spore_gas`) | null stager | SCOPE-IGNORE |
| `801F75BC` | 949 (`cast_water_crystals`) | frameless stager, `sltiu a1, 8`, 0 spawn calls; writes the **victim**'s `+0x0C` and anim rate `+0x21D` | PORT |
| `801F769C` | 943 (`cast_curse`) | spawn stager, 3 spawn calls | DATA |
| `801F76C4` | 946 (`cast_call_wave`) | spawn stager, 5 spawn calls | PORT (spawn-only) |
| `801F7740` | 906 (`summon_gizam`) | spawn stager, `sltiu a1, 7`, 4 spawn arms; writes `+0x0C`, `ctx+0x279` | PORT |
| `801F776C` | 945 (`cast_water_column`) | spawn stager, 2 spawn calls | DATA |
| `801F7820` | 924 (`stager_ultimate_rave`) | spawn stager, 1 spawn call | PORT (spawn-only) |
| `801F7850` | 937 (`cast_hyper_lightning`) | spawn stager, 5 spawn calls; each ray's spin, roll and height on `rand()` draws | PORT |
| `801F78A4` | 961 (`cast_dead_end_crisis`) | spawn stager, 6 spawn calls | PORT (spawn-only) |
| `801F78F8` | 947 (`cast_v_windhash`) | null stager | SCOPE-IGNORE |
| `801F7948` | 909 (`summon_viguro`) | framed routine no table names and nothing references | SCOPE-IGNORE |
| `801F7A80` | 914 (`summon_gola_gola`) | spawn stager, `sltiu a1, 6`, 2 spawn calls | PORT (spawn-only) |
| `801F7AB8` | 938 (`cast_chaos_breath`) | spawn stager, 3 spawn calls | PORT (spawn-only) |
| `801F7AE8` | 925 (`summon_spikefish`) | spawn stager, 3 spawn calls | PORT (spawn-only) |
| `801F7AF4` | 909 (`summon_viguro`) | spawn stager, `sltiu a1, 7`, 2 spawn calls; writes `+0x0C`, `+0x1DA`, target `+0x1DD`, `ctx+0x279` | PORT |
| `801F7B74` | 965 (`cast_doomsday`) | spawn stager, 2 spawn calls | PORT (spawn-only) |
| `801F7BA0` | 952 (`cast_bloody_horns`) | null stager | SCOPE-IGNORE |
| `801F7BD0` | 936 (`cast_hyper_crush`) | spawn stager, 4 spawn calls; each ray's spin and roll on `rand()` draws | PORT |
| `801F7DB0` | 941 (`cast_steal`) | spawn stager, `sltiu a1, 5`, 2 spawn calls | DATA |
| `801F7EA4` | 930 (`summon_horn`) | spawn stager, `sltiu a1, 7`, 8 spawn calls | PORT (spawn-only) |
| `801F7EC4` | 956 (`cast_water_hazard`) | spawn stager, 5 spawn calls | DATA |
| `801F7FA8` | 907 (`summon_nighto`) | spawn stager, 2 spawn calls, called by its own parts; writes into the parts it seats and into a record's bytes | PORT |
| `801F7FE8` | 911 (`summon_orb`) | spawn stager, 1 spawn call | PORT (spawn-only) |
| `801F800C` | 921 (`summon_iota`) | spawn stager, 2 spawn calls | PORT (spawn-only) |
| `801F8078` | 905 (`summon_stager_x83`) | spawn stager, 2 spawn calls | PORT (spawn-only) |
| `801F813C` | 962 (`cast_blade_breath`) | spawn stager, 3 spawn calls | PORT (spawn-only) |
| `801F81A0` | 963 (`cast_genocidal_cannon`) | spawn stager, 4 spawn calls; arm 2 a fade | PORT (spawn-only) |
| `801F81E8` | 920 (`summon_slippery`) | null stager | SCOPE-IGNORE |
| `801F8208` | 950 (`cast_rolling_flare`) | spawn stager, 1 spawn call | PORT (spawn-only) |
| `801F8250` | 959 (`cast_megaton_press`) | spawn stager, `sltiu a1, 6`, 11 spawn calls | DATA |
| `801F82CC` | 940 (`cast_glare_divide`) | null stager | SCOPE-IGNORE |
| `801F82D8` | 917 (`summon_barra`) | spawn stager, `sltiu a1, 5`, 3 spawn calls | PORT (spawn-only) |
| `801F8310` | 908 (`summon_zenoir`) | spawn stager, 5 spawn calls, called by its own parts; writes into the parts it seats | PORT |
| `801F835C` | 912 (`summon_freed`) | spawn stager, 3 spawn arms and a fade, called by its own parts; writes into the parts it seats | PORT |
| `801F84A4` | 932 (`summon_meta`) | spawn stager, 1 spawn call | PORT (spawn-only) |
| `801F85A8` | 927 (`summon_juggernaut`) | spawn stager, `sltiu a1, 9`, 7 spawn calls; damage roll (shared); writes HP `+0x14C` | PORT |
| `801F85D4` | 954 (`cast_fatal_decision`) | null stager | SCOPE-IGNORE |
| `801F864C` | 913 (`summon_nova`) | spawn stager, `sltiu a1, 6`, 3 spawn calls | PORT (spawn-only) |
| `801F8748` | 933 (`summon_terra`) | spawn stager, 2 spawn calls | PORT (spawn-only) |
| `801F88F8` | 916 (`summon_aluru`) | spawn stager, `sltiu a1, 8`, 7 spawn calls | DATA |
| `801F89D4` | 910 (`summon_swordie`) | spawn stager, `sltiu a1, 5`, 1 spawn call | PORT (spawn-only) |
| `801F8AB0` | 918 (`summon_kemaro`) | spawn stager, `a1` arms 0..2, 3 spawn calls (the last a 16-iteration loop); keeps arm 0's handle in `0x801F92C4` | PORT (spawn-only) |
| `801F8ADC` | 931 (`summon_jedo`) | spawn stager, 1 spawn call | PORT (spawn-only) |
| `801F8B90` | 923 (`summon_gilium`) | spawn stager, 3 spawn calls; writes `ctx+0x278` | PORT |
| `801F8BF8` | 964 (`cast_element_change`) | spawn stager, 2 spawn calls | DATA |
| `801F8C30` | 929 (`summon_mule`) | spawn stager, `sltiu a1, 9`, 10 spawn calls | PORT (spawn-only) |
| `801F8D30` | 958 (`cast_blazing_slash`) | spawn stager, 7 spawn calls | PORT (spawn-only) |
| `801F8D64` | 966 (`cast_evil_seru_magic`) | spawn stager, `sltiu a1, 9`, 7 spawn calls; damage roll (resist); writes HP `+0x14C`, `+0x1DA`, `+0x1DC` | PORT |
| `801F8E68` | 928 (`summon_palma`) | spawn stager, `sltiu a1, 7`, 12 spawn calls | PORT (spawn-only) |
| `801F90E4` | 922 (`summon_puera`) | spawn stager, 0 spawn calls; writes `ctx+0x278` | PORT |
| `801F92AC` | 934 (`summon_ozma`) | spawn stager, 11 spawn calls | PORT (spawn-only) |
| `801F7F34` | 915 (`summon_mushura`) | spawn stager, two arms sharing one `jal` and two record pointers | PORT (spawn-only) |
| `801F7FF0` | 935 (`cast_earthquake`) | spawn stager, arm 0 only, 1 spawn call | DATA |
| `801F9370` | 955 (`cast_white_shield`) | spawn stager, 1 spawn call | DATA |
| `801F99F4` | 957 (`summon_effect_table`) | spawn stager, `sltiu a1, 5`, 3 spawn calls | DATA |

A null stager is `jr ra` + `nop`, the whole routine. Of the PORT rows, four
have a byte-recovered arm map because their head is a word table: PROT 0906,
0909, 0949 (stagers) and 0952 (the Astral Slash tick).

### Tick bodies

<a id="tick-bodies"></a>

Sizes are the frame-matched extent in the **owning** image. "Wrapper" counts
`jal` to `FUN_801DD0AC` / `FUN_801DD4B0` / `FUN_801DD6B4`. Every body here is
ported unless a row says otherwise; `World::run_cast_module_code` drives them.

#### Player Seru magic (PROT 0903..0913)

<a id="the-player-seru-bands-tick-bodies-are-code-not-data"></a>

A stager's DATA verdict answers for the stager only. Each of the eleven
`0x801CF4EC` arms for ids `0x81..=0x8B` is a full tick body:

| Id | PROT (spell) | Tick | Size | Wrapper calls | HP `+0x14C` stores | Stage `+0x1DA` stores | Phase stores (literal + register) |
|---|---|---|---|---|---|---|---|
| `0x81` | 903 `summon_gimard` (Gimard) | `0x801F69D8` | 3396 B | 1 | 1 | 3 | 4 (2 + 2) |
| `0x82` | 904 `summon_theeder` (Theeder) | `0x801F69D8` | 6020 B | 1 | 1 | 3 | 6 (4 + 2) |
| `0x83` | 905 `summon_stager_x83` (Vera) | `0x801F69D8` | 5792 B | 0 | 1 | 3 | 4 (3 + 1) |
| `0x84` | 906 `summon_gizam` (Gizam) | `0x801F69F4` | 3404 B | 1 | 1 | 4 | 8 (5 + 3) |
| `0x85` | 907 `summon_nighto` (Nighto) | `0x801F69E8` | 5568 B | 0 | 1 | 2 | 10 (9 + 1) |
| `0x86` | 908 `summon_zenoir` (Zenoir) | `0x801F69D8` | 6456 B | 3 | 3 | 10 | 6 (0 + 6) |
| `0x87` | 909 `summon_viguro` (Viguro) | `0x801F69F4` | 3924 B | 1 | 1 | 4 | 6 (3 + 3) |
| `0x88` | 910 `summon_swordie` (Swordie) | `0x801F69EC` | 4652 B | 0 (+1) | 0 (+1) | 3 (+2) | 5 (3 + 2) |
| `0x89` | 911 `summon_orb` (Orb) | `0x801F69D8` | 5648 B | 0 | 1 | 1 | 3 (3 + 0) |
| `0x8A` | 912 `summon_freed` (Freed) | `0x801F69D8` | 6532 B | 1 | 1 | 3 | 6 (4 + 2) |
| `0x8B` | 913 `summon_nova` (Nova) | `0x801F69F0` | 7260 B | 1 | 1 | 4 | 5 (1 + 4) |

`(+n)` on 0910's row is what its callee `0x801F81DC` adds
([above](#the-three-clamp-shapes)). The image labels are the
`static-overlays.toml` ones, kept for filename stability; `summon_stager_x83`
is Vera ([spell-table.md](../formats/spell-table.md)), whose tick restores HP
and cures status, hence zero wrapper calls. The arm pairing and entry VAs are
confirmed from live RAM: a probe decoding the `jal` in each 16-byte
`0x801CF4EC` arm reads the same eleven targets, and PROT 0907 enters at
`0x801F69E8` with `ra = 0x801F1F84` (stub 4 + 8), 0910 at `0x801F69EC` with
`ra = 0x801F1FB4`, 0911 at `0x801F69D8` with `ra = 0x801F1FC4`.

Ports: `seru_magic_ticks` (`gimard_tick`, `theeder_tick`, `vera_tick`,
`gizam_tick`, `nighto_tick`, `zenoir_tick`) and `seru_magic_ticks`
(`viguro_tick`, `swordie_tick` with `swordie_slash`, `orb_tick`, `freed_tick`,
`nova_tick`, plus PROT 0919's `spoon_cure_sweep`); the module heal amounts `vera_heal_amount` /
`orb_heal_amount` / `spoon_heal_amount` are `battle_formulas`'. The
damage folds once at `World::cast_spell_on_slots_prepaid` with the module's
magnitudes routed in (Vera's `level * 0x20 + 0xE0`, Orb's
`(level << 6) + 0x1C0`), so no body applies HP twice.

A module restore raises no number over its target. Vera's arm 9 stores
`+0x14C += heal` and `+0x10 = -heal` (`0x801F7CFC` / `0x801F7D0C`) and the
readout rolls up on its own; none of the three healing images (PROT 0905, 0911,
0919) calls the popup push `FUN_801F44A0`, which every damaging module calls
beside its HP write. The `0x83` and `0x89` recordings show the readout roll and
no number. The fold drops its heal popup for these casts.

A sweep arm throws its numbers where it rolls. Each of the three trampoline-arm
sweeps calls the push per swept seat on the raw wrapper roll, between the roll
and the clamp: PROT 0941 `0xB9` (`jal 0x801dd4b0` / `jal 0x801f44a0` at
`0x801F6FAC..0x801F6FC0`), PROT 0950 `0xAB` (`0x801F770C..0x801F7720`) and PROT
0956 `0x71` (`0x801F78D0..0x801F78E4`, the other leg's at `0x801F7A40`). The
tick lands the HP and the fold is waived, so the numerals are the tick's to
raise as well (`World::push_sweep_popups`): Water Hazard's three stand over the
party through the whole of arm 3 on retail's recording, where the port's sweep
landed the same HP on the same pass and showed nothing. An audit of the arm in
which each seat's HP column moves finds no other cast of the enemy set landing
on another arm than retail's. Grade `disassembly` + `capture`.

#### Other directly-called ticks

| Tick | Owner | Reached from | Phase arms | Damage |
|---|---|---|---|---|
| `0x801F6A00` | 925 (`summon_spikefish`) | `0x801CF4EC` row 22 | `sltiu a0, 0x0A` -> 10, table at file `+0` | none |
| `0x801F6A18` | 924 (`stager_ultimate_rave`) | row 21 | `sltiu a1, 0x0C` -> 12, table at `0x801F69E8` | none; the finale arm zeroes `+0x14C` outright |
| `0x801F6A3C` | 922 (`summon_puera`) | row 19 | `sltiu a0, 0x19` -> 25 | `FUN_801DD0AC(0x12, 7)` at `0x801F8E1C`, shape A |
| `0x801F6A84` | 927 (`summon_juggernaut`) | row 24 | `sltiu a1, 0x1D` -> 29 | `FUN_801DD0AC(0x12, 7)` at `0x801F7E0C`, shape A (`sltu a0, s1`) |
| `0x801F6C70` | 918 (`summon_kemaro`) | row 15 | `beq` / `slti` chain, literals `1 ..= 0x14` + `0xFF` | `FUN_801DD0AC` at `0x801F87A4`, shape A |
| `0x801F6A10` | 949 (`cast_water_crystals`) | `0x801CF56C` row 14 | `sltiu v1, 6` -> 6 | `FUN_801DD4B0(0xC0)` at `0x801F7318`, shape A |

The summon-branch wrapper `FUN_801DD0AC(0x12, 7)` is not itself a never-kill
shape: 0922 and 0927's ticks pair it with shape A. PROT 0918's damage arm also
credits a kill: past the clamp it increments the word at `+0x664` of the
caster's per-character record in the `0x80084140 + n * 0x414` block
(`0x801F87D4..0x801F881C`).

The summon ticks of PROT 0914..0917, 0920, 0921, 0923, 0928..0934 are ported
as directors, not as tick bodies: a director carries each one's whole phase
chain ([summon-creature directors](#summon-creature-directors)), and the band
folds the damage on the director's hit arm.

#### Twelve capture-class bodies with full ports

<a id="the-twelve-bodies-the-trampoline-map-names"></a>

Each is a whole choreography behind a trampoline arm, ported in
`cast_module_ticks`:

| Body | Owner | Action id | Size | Phase bound | Damage |
|---|---|---|---|---|---|
| `0x801F726C` | 938 | `0x4E` Chaos Breath | 2004 B | `beq` / `slti` chain | `FUN_801DD4B0(0x274)` at `0x801F77C0`, shape A, party row |
| `0x801F69EC` | 938 | `0xB7` Mystic Circle | 2176 B | `sltiu 5`, table `0x801F69D8` | `FUN_801DD4B0(0x309)` at `0x801F70EC`, shape A, party row |
| `0x801F6A20` | 951 | `0x36` Chaos Flare | 3528 B | `sltiu 0x0C`, table `0x801F69D8` | `FUN_801DD4B0(0x3A0)` at `0x801F7414`, shape A |
| `0x801F77E8` | 951 | `0x5B` Scythe Wind | 2436 B | `sltiu 6`, table `0x801F6A08` | `FUN_801DD4B0(0x80)` at `0x801F7F88`, shape A |
| `0x801F7118` | 952 | `0x5C` Bloody Horns | 2576 B | `sltiu 7`, table `0x801F69F0` | `FUN_801DD6B4(0x1D0)` at `0x801F7948`, shape A |
| `0x801F69D8` | 965 | `0xB6` Doomsday | 4420 B | `beq` / `slti` chain | `FUN_801DD4B0(0x600)` at `0x801F77B4`, shape A, party row |
| `0x801F8F0C` | 955 | `0x60` White Shield | 920 B | `beq` / `slti` chain | none: a defence buff |
| `0x801F86A4` | 955 | `0x6E` Kiss of Death | 2152 B | `beq` / `slti` chain | no wrapper; a coin flip, a status mark and a literal `-1` HP |
| `0x801F7FA4` | 955 | `0x6F` Melt Spray | 1792 B | `beq` / `slti` chain | none: a five-stat debuff |
| `0x801F767C` | 955 | `0x70` Terror Scream | 2344 B | `beq` / `slti` chain | none: a turn thief |
| `0x801F7158` | 955 | `0x72` Power Charge | 1316 B | `beq` / `slti` chain | none: an ATK buff |
| `0x801F6A28` | 955 | `0x73` Void Accessories | 1840 B | `beq` / `slti` chain | none: strips an equipped accessory |

`0x801F69EC` runs `0x880` bytes to where the `0x4E` body opens, and 0965's
`0x801F69D8` runs `0x1144` bytes from the load base to where its trampoline
begins. The 0955 bodies' writes are under
[stat-block writers](#the-four-prot-0955-bodies-that-write-no-damage).

**Chaos Breath spends the gauge that gated it.** Monster `0x8A`'s pick fires
the breath once its own `+0x170` gauge passes `0x31` and clamps the gauge to
`0x32` (`FUN_801E9FD4`, `0x801EB960..0x801EB984`). The breath's arm 3 closes
the gate: every seat the sweep hits re-arms the module timer `0x801F8040` to
`0x32` (`0x801F7880`), and arm 3 spends that timer out of the caster's
`+0x170` a frame step at a time (`0x801F793C..0x801F7978`). A cast leaves the
gauge at zero, and the breath returns only after the monster takes fresh
damage. The timer stops on zero:
a pass with less than its step left spends the rest and stores `0`
(`0x801F7930..0x801F7944`), so the word the walk below tests never goes negative.
The drain is visible: Dohati's actor-pass arm writes his node scale `+0x72` and
radius `+0x58` off the gauge every frame
([battle](battle.md)), so he shrinks over arm 3 as the gauge empties. RAM images
of the arm hold the scale at `3768` and then `2949` twenty vsyncs on. Folded whole
at the sweep, the port's Dohati dropped to half size on the sweep's pass and stood
lower and further off than retail's through the arm; spent a step a pass off the
director's word (`CaptureCamArm::caster_gauge_drain`, the budget armed only by a
sweep that hit a seat), `dohaty_dohati_chaos_breath`'s arm 3 reads `.950` against
`.936` on both seats. Grade `disassembly` + `capture`.

**Chaos Breath's shove is once a pass.** Arm 1 pushes each party seat along its
bearing from the caster by `(table * 2 * step) >> 12` on each plane lane, once a
pass (`0x801F74E8..0x801F7554`). Pushed by `2` on each one-vsync tick of a pass,
the shift truncated every tick's share, and a step-4 pass moved a seat about half
of retail's distance; the capture-camera differential compares the pair at every
step.

**Chaos Breath waits for the party to get up.** Once arm 3's timer reads `0`,
the body walks every `ctx[+0]` party seat before it stores `0xFF`
(`0x801F797C..0x801F79F4`): a live seat must be back on idle (`+0x1D9 == 0`),
a downed one on the down clip `8`. Doomsday's arm `0x0C` and Neo Star Slash's
arm 6 (PROT 0960, `0x801F7404..0x801F7484`) make the same walk. The port holds
Chaos Breath's and Neo Star Slash's on the band (`gated_hit_arm`, the chain
arm's `ChainSettle::PartyRow`) and Doomsday's in its director, all three on
the same per-seat rule (`World::capture_party_settled`).

#### Fourteen trampoline-arm bodies

<a id="the-fourteen-trampoline-arms-that-are-the-bands-other-tick-bodies"></a>
<a id="the-fourteen-trampoline-arms-that-are-unported-tick-bodies"></a>

Ported as `cast_arm_ticks`, keyed on `(entry, body)`. Per-arm behaviour rows
are on [`functions/battle.md`](../reference/functions/battle.md#slot-b-summon--cast-modules-prot-09030966).

| Body | Owner | Action id | Size | Damage wrapper |
|---|---|---|---|---|
| `0x801F7240` | 940 `cast_glare_divide` | `0xAC` | 1656 B | none |
| `0x801F78B8` | 940 `cast_glare_divide` | `0x50` / `0xAE` | 2416 B | none |
| `0x801F730C` | 941 `cast_steal` | `0x51` | 2604 B | none |
| `0x801F6A04` | 941 `cast_steal` | `0xB9` | 2312 B | one |
| `0x801F6EF4` | 943 `cast_curse` | `0x40` | 1840 B | none |
| `0x801F6A04` | 943 `cast_curse` | `0xB5` | 1264 B | none |
| `0x801F6A04` | 944 `cast_guilty_cross` | `0x37` | 2668 B | one |
| `0x801F7470` | 944 `cast_guilty_cross` | `0x53` | 2636 B | none |
| `0x801F79F8` | 950 `cast_rolling_flare` | `0x5A` | 1944 B | one |
| `0x801F6A24` | 950 `cast_rolling_flare` | `0xAB` | 4052 B | one |
| `0x801F7298` | 956 `cast_water_hazard` | `0x71` | 2996 B | two |
| `0x801F7AE4` | 962 `cast_blade_breath` | `0xA2` | 1436 B | one |
| `0x801F74A0` | 962 `cast_blade_breath` | `0xA3` | 1604 B | one |
| `0x801F6D54` | 962 `cast_blade_breath` | `0xA4` | 1868 B | one |

Notes on individual arms:

- **PROT 0941 `0x51` (enemy Steal) seats no record.** Its caster walks into
  reach on arm 1 (halving `ctx[+0x6D0]` from arm 0 until the steal), turns its
  back, and each of arms 1 and 2 rings a voice through `FUN_8004FE5C` by the
  caster's monster id. Arm 0 is one pass: it stages the walk entry
  (`FUN_80050E2C(table, 1, count)` at `0x801F7564`) and bumps the phase
  (`0x801F7578..0x801F7584`), so the walk runs on phase `1`, where arm 1 turns
  the caster onto the victim and holds while `FUN_8004E2F0` reads non-zero
  (`0x801F75EC`). The band runs no approach leg ahead of it
  (`capture_module_walks`): a leg held the module on phase `0` for the whole
  walk and left arm 1 a two-tick pass, which paired every walk frame against
  one engine tick and missed both voice cues by up to 51 ticks.
- **The Steal frames ahead of its turns.** Each of arms 0 to 3 calls case 6
  before it stores the caster's facing (arm 1: `jal 0x801D5854` at `0x801F75A8`,
  the turn's `sh` at `0x801F75D0`; arm 0 `0x801F7450` / `0x801F7478`, arm 2
  `0x801F7B54` / `0x801F7B78`), so retail's one call a pass frames the heading
  the pass before left. The port's module runs each display tick of a pass and
  its later ticks found the heading the first had turned; the walk-in's yaw
  endpoint read a unit over, its `ceil(gap / 12)` step `144` where retail steps
  `147`, and the whole frame sat three yaw units off for twenty vsyncs. The
  follow frames the seat the pass's opening tick saw
  (`CaptureCamArm::follow_ahead_of_writes`). The `0xFF` arm returns `0` and
  frames nothing (`0x801F7D00`), so the pass that leaves the module walks the
  tween arm 3 built. On retail's steps and words `retona_hells_rat_steal` reads
  `.985` (`.933` before) and `jou_kemaro_v3_steal` `.986` (`.959`), each camera
  on retail's pose to the unit.
- **The Steal's framing style.** Arm 2 stores `ctx[+0xD] = 0` ahead of its
  case 6 on every pass (`0x801F7B44`) and the `1` back after it on its pass
  (`0x801F7BF8`), so the hold frames tight behind the thief on style `0`. No
  arm clears the style at exit (the module's `0xB9` body does, `0x801F72CC`),
  so the Done band's case 6 frames on style `1`, half a turn round
  (`capture_exit_clears_style` keys on the action).
- **The Steal's way out of reach.** On arrival arm 1 turns the caster to
  `FUN_80019B28(victim, caster)`, its back to the victim, and steps it along
  that heading by its playing clip's stride (`*(+0x22C)+0x4C` entry `+0xC`, the
  entry the root-motion term `FUN_80047430` reads) x the frame step x `+0x21D`,
  `>> 15` per axis, until the range poll reads it out of reach - a step, then
  the poll, in one pass (`0x801F7620..0x801F76E4`; `World::steal_back_off`).
  Both ends of that heading are live pairs (`+0x34` / `+0x38`, `0x801F75F4..0x801F7600`), not
  the victim's body pair: `retona_hells_rat_steal`'s rat backs off on `737`, to `(466, -836)`.
- **The Steal's depth is halved before arm 0 frames.** The halving store (`0x801F7434`) sits
  ahead of arm 0's case 6 (`jal 0x801D5854` at `0x801F7450`), so the walk's first table already
  heads for the halved depth (TR z `4792`, `4189`, `3736` toward `2380`), and arm 1's way out
  doubles it back after its own case 6 (`0x801F7B24`). Each case 6 call builds the table on the
  walker's per-frame increments, as [a module's case 8](battle-stage-camera.md#a-modules-call-into-case-8)
  does. On `--retail-steps` the film reads `.9962` against `.9773`. Grade `disassembly` + `capture`.
- **PROT 0941 `0x51` (enemy Steal) reaches no damage wrapper.** Its ten
  distinct `jal` targets are `0x80019B28`, `0x8003CA78`, `0x8003CAC4`,
  `0x80042310`, `0x8004E2F0`, `0x8004FE5C`, `0x80050E2C`, `0x80056798`,
  `0x801D5854` and `0x801D8DE8`. The outcome is an inventory consume
  (`FUN_80042310`) or a roll against the static steal table
  ([`functions/cast-modules.md`](../reference/functions/cast-modules.md)).
  The module's wrapper belongs to its `0xB9` body.
- **PROT 0943's `0xB5` body (Lapis Wave) zeroes every party seat's current
  and maximum MP and sits at `0x801F6A04`.**
  `0x801F69D8` there is the head table: eleven words holding two stacked
  five-arm tables (the `0xB5` body's at `0x801F69D8`, the `0x40` body's at
  `0x801F69F0`, one zero word between), with the first prologue at file
  `+0x2C`.
- **PROT 0940's `0x50` / `0xAE` body is the only routine in the band that
  allocates a battle seat** (the Glare split's clone, seated at
  `3 + ctx[+1]`, bounded `ctx[+1] < 5`). The clone takes the caster's HP
  (`0x801F8090`) before `0xAE` throws its one `rand()` (`0x801F8134`; `0x50`
  draws none), so when the coin weakens the caster the clone stands at full HP.
- **PROT 0956's Water Hazard draws seat by seat**: the `0xD0` wrapper, then the
  1-in-8 Venom `rand()` (`0x801F78D0`, `0x801F797C`), before the next seat. A
  target code that names a single monster seat still sweeps the whole monster
  row (`0x801F79D0..0x801F7B6C`), the caster's seat skipped.
- **PROT 0964's Element Change draws on demand**: one `rand() % 3`, re-drawn
  only while it equals the last roll `0x801C8FE4` (`0x801F89F0`, `0x801F8A3C`).
- **PROT 0940's `0xAC` is Cort's Mystic Shield.** It blanks
  `actor_table[3]`'s reaction-clip run through a reassigned `s0`, and stores
  the handle of the effect it spawns into `_DAT_8007BD84` (`0x801F7678`), the
  word's only non-zero writer. While the handle is non-null the damage
  finisher halves every hit on an enemy defender (`FUN_801DDB30`,
  `0x801DDB98..0x801DDBC8`), and the `0xB4` pick's Evil Seru Magic arm, which
  tests the word for null, stays shut. The shield breaks in the per-frame
  actor pass `FUN_8004CE2C` (`0x8004D534..0x8004D668`): with the first
  formation id `0x8007BD0C` at `0xB4`, once the first monster seat's HP falls
  to half its maximum, the pass restores the reaction run
  (`+0x1EF..+0x1F2 = 3, 2, 4, 5`), retires the effect, fires cue `0x10D` and
  clears the word. Engine: `MonsterAiState::flag_bd84`,
  `World::raise_mystic_shield`, `World::tick_mystic_shield`. It is the one
  module effect retail keeps alive across actions
  ([below](#the-mystic-shield-effect)). The blanked reaction
  run has a second consequence: Mushura (PROT 0915, lockout load `0x801F7870`)
  and Theeder (PROT 0904, `0x801F7CF0`) use `+0x1D9 == 0` as their only re-hit
  lockout, a hit stages clip `0`, and the lockout never engages. Captured on a
  forced `0xB4` fight with injected casts: Mushura's run-over hits on every
  contact tick (28 against 4 unshielded) and Theeder hits at both centre
  crossings (2 against 1); restoring the run to `3, 2, 4, 5` with the handle
  still set returns both counts to normal. Mule (PROT 0929) tests the handle at
  `0x801F7E34` in front of its roll.
- **`0x40` (Curse) and `0x53` (Curse All) are cast by the AI switch, not by a
  record.** No monster record's `+0x21..+0x23` magic slots name them; the AI
  picker's per-id switch queues Curse for Skull Knight (`0x0E`) and Curse All
  for Dead Bone (`0x0F`) ([`spell-table.md`](../formats/spell-table.md); both
  halves are disc-gated assertions in
  `crates/engine-cast/tests/cast_arm_retail_gating.rs`).
  `battle_kor_dead_bone_curse_all_mid_cast` is a retail Curse All. Arm 0 of
  both stages clip `0x0B` on the caster (`sb 0x0B, 0x1DA(s1)` at
  `0x801F6FBC`; Curse All's at `0x801F758C`), which only a monster record
  with twelve or more spell entries can resolve; both casters carry twelve
  (see [measured arm timing](#clip-index-overrun)).

#### Fourteen phase-chain bodies

<a id="the-fourteen-phase-chain-bodies"></a>

Seven sit behind a trampoline arm: PROT 0942 `0xAA`, 0956 `0x75`, 0959
`0x7A`, 0960 `0xA6` (Neo Star Slash), 0961 `0xA1` / `0xB4`, 0963 `0xB3` and
0964 `0xB0..=0xB2`. Seven are called directly: PROT 0919 (Spoon), 0935, 0936,
0937, 0939, 0947 and 0948. Each is the band's skeleton and nothing more: a
head over the phase, arms that stage clips and set `+0x21D` rates and
`ctx[+0x278]`, one exit per arm, and at most one damage site per arm. The port
is therefore data. `cast_module_ticks::chain_bodies` holds one descriptor per
body, with every arm's landing VA and every stage, rate and wrapper site;
`run_chain_body` interprets them. The disc-gated
`crates/engine-cast/tests/cast_chain_bodies_real.rs` re-derives each descriptor
from the owning image.

Four need more than a descriptor:

- **PROT 0964 forks three ways inside the body.** Its three ids run the same
  code, and nothing in it reads `+0x1DF`. Arm 1 picks one of three six-arm
  variants (phases `2..`, `0x32..`, `0x64..`) from `0x801C8FE4`, which holds
  the roll the module's own `0xAF` Element Change body last accepted.
- **PROT 0956 `0x75` steals a turn.** After its hit it sets
  `+0x16E |= 0x400` on a live victim and runs the turn-steal idiom
  (`0x801F6FC4..0x801F70A8`). The record immunity bits
  (`+0x6BC & 0x18000000`) that spare a victim are not visible to the port.
- **PROT 0961's arm 2 draws a dead word.** Every pass, ahead of its countdown test,
  it draws one `rand()` into the cut's roll (`0x801F6ED8`) and the passing cut stores
  `0` over it (`0x801F7074`); only the stream moves. The port draws it once a battle
  frame (`capture_arm_pass_rands`). Final Crisis (`0xB4`) reads `.738` against `.704`
  with it.
- **PROT 0961 is two casts.** In formation `0xB5` (the evolved Cort) it rolls
  `FUN_801DD4B0(0x880)` per party seat. In any other formation (the one other
  caster is Koru, whose round-4 finisher is `0xA1`) arm 3 keeps the `9999` it
  loaded in the `bne` delay slot (`0x801F739C`), calls no wrapper and draws no
  RNG, so every party seat goes to zero. Arm 5 then finds no one standing and
  raises the party-wipe end itself (signal `0xFE`, cause `5`), the same end
  the action SM's `0x5A` gate raises. The port lands both through the fold
  (`World::dead_end_crisis_wipes`).
- **PROT 0961's wipe freezes the fallen.** Arm 5's count (`0x801F75B0..0x801F7618`)
  takes a seat with HP, or, in formation `0xB5` only, a fallen seat whose
  character record has bit `0x80` of its `+0xF8` word. With none, it stores rate
  `0` on actor rows `0..3` (`0x801F76E4..0x801F770C`) and raises the end
  (`0x801F7734..0x801F7740`), so the frame driver runs the results sequencer from the
  next frame and arm 6 never ticks. The seats the hit felled hold the fall they
  committed: a mednafen run from `cort_evolved_final_crisis_mid_cast` commits Vahn's
  and Gala's clip `7` and keys none of its cues in the `490` vsyncs it holds, and the
  phase stays `6`. The port raises the end on the arm's last pass with the same
  freeze (`World::dead_end_crisis_party_standing`); run through arm 6, the Done band
  and the `0x5A` scan instead, the fallen played their falls and cried out. The `0xB5` fork also turns the evolved Cort's after-images off: arm 2's
  pass zeroes his ring ids (`0x801F7018..0x801F7028`) and the solo byte `+0x87`
  of clip `6` in his record (`0x801C9348[0]`, `lw v0,0x64(v0)`, `sb zero,0x87(v0)`
  at `0x801F7044`), and the `0xFF` arm stores `1` back (`0x801F786C`)
  (`CaptureCamArm::caster_clip_solo`).
- **PROT 0919 heals.** It writes `+0x14C` directly, with no wrapper.

The hit on every chain body is the fold's; the descriptor records the site
without applying it. Two runner rules:

1. **Caster stages.** A body with a `CAPTURE_CASTER_STAGES` row has its
   caster clips staged by the band - ahead of its arms, or on the pass of the
   arm the row places them in (PROT 0961's arm 1) - so the runner does not
   stage those literals again.
2. **Rates.** A `+0x21D` store on the caster or the views' victim is carried only
   when the body itself returns the actor to rate `8`. PROT 0942's `0xAA`, 0960's
   `0xA6`, 0961 and 0963 leave their caster slowed or frozen and rely on a reset
   outside the module. A rate on the seats a hit strikes (`ChainArm::hit_rate`) and
   an arm's per-pass party-row store (`party_rate_sweep`) are carried: they pace the
   reactions, and the Done tail's `FUN_801E93C8` puts them back. A store past a
   sweep's skip label lands on every party seat (`ChainArm::row_rate`, PROT 0963's
   arm `0x0E`), and Earthquake's `0xFF` arm restores `8` on every living seat of the
   actor table's first seven rows, monsters included (`live_seat_rate_sweep`).

**Arm gates.** Every capture-class chain body opens its arms on the countdown
shape, and its table sits in `cast_module_camera::capture_countdown`, keyed
`(entry, body)` behind a trampoline and the entry alone otherwise. The drain
is the product on every body but PROT 0963, which drains the bare step and
re-arms literals. Four arms do not fit one word:

- PROT 0956's `0x75` arm 3 leaves on a ramp
  (`0x801F86A8 += (scalar * step) << 2`) reaching `0x1000` long before its
  countdown would; the row runs the arm at the ramp's rate.
- PROT 0937's arm 7 paces its four hits on a second word that arm 6 zeroes;
  the row carries that cadence on the main word, and the director names each
  hit as it lands ([split casts](#split-casts)). Arm 6 also re-arms the main
  word `scalar << 7` as it leaves (`0x801F7550..0x801F7564`), and arm 7 tests
  the hit count as the pass opens (`0x801F7588`), ahead of the drain that lands
  the pass's hit: at a frame step above 1 the cut onto the victim waits for the
  pass after the first hit (`ModuleCamState::pass_latch`).
- PROT 0936's arm 4 holds on its own tick counter reaching `6` while it
  drains the word untested; the row passes it at once and carries the six
  drains forward.
- PROT 0935's arms 1 and 3 hold on the caster's `+0x21B` and on its model's
  `+0x68`, which no table carries; the rows keep only their seeds.

**Slime Divide's camera** (`slime_divide_camera`, PROT 0940 `0x801F78B8`): arm 0 cuts to the caster over `0xC` frames at `TR (0, 0x300, 0x600)` (`0xAE`: `(0, 0x400, 0x800)`), and arm 1, once its gate passes, lifts to pitch `0x100` at TR z `0x1000` over `0x100`. Arms 2 and 3 frame nothing.

**Slime Divide's shake and split point** (`slime_divide_shake`) ride the same countdown. Arm 0 saves the caster's ground pair into the module words `0x801F865C` / `0x801F8660`, and arm 1's exit zeroes the counter `0x801F8650`.

Each pass of arm 2 stands the caster off that point by `axis * (0x200 - word) >> 12` along its side axis (the cosine view at `0xFFF - facing`, the sine base at `0x1000 - facing`), on the side the counter's parity names, then bumps the counter. The passing pass pushes the point by `axis / 8` and the body seats the clone there (the spawn-node builder at `0x801F7F44`). The clone's node wears the caster's heading, and its colour word is stamped `0x3FCFF3FC`, full white, which eases back to neutral. The caster stays where its last shake left it, so the two halves stand about a thousand units apart across the old seat.

The passing pass makes one shake step, on the counter as it stands, and pushes the point on the
counter that step bumped, so the caster and the clone always land on opposite sides. The port steps
the shake on the tick that opens a battle frame; stepped again on the tick the word runs out, inside
a frame already stepped, the caster crosses back and stands on its clone
(`battle_map01_green_slime_divide_mid_cast` and `battle_deroa_jette_clone_mid_cast` both read the
acting seat about `1025` units off through arm 3).

Which side each half takes is the parity of the passes the arm ran, and the word drains by twice the
frame step a pass, so the side follows the frame steps: on `--retail-steps` both films land retail's
way (`.990` and `.979`, against `.962` each stepped twice), and on the engine's own steps Divide does (`.972` against
`.955`) while Clone runs one pass more than retail and lands mirrored (`.949` against `.961`), which is
[the frame step's thread](../reference/open-rev-eng-threads.md). Grade `disassembly` + `capture`.

Evidence: `battle_map01_green_slime_divide_mid_cast` played forward in PCSX-Redux. The caster faces `0x800` on `(26, -178)` and rocks out to `-485` by the passing pass. The point moves to `537`, where the clone (pool slot 6) is seated, and the two separate a few units more on the next frame. Arm 1's flag `10` eases the caster toward white from its neutral colour word. In the port the engine's resting word is `0`, which reads as a blacked-out body under a raised flag, so the host seeds the neutral word when the flag goes up.

**Spore Gas's camera** (`spore_gas_camera`): arm 0 eases in over `0x80` frames (pitch `-0x20`, `TR (0, 0x600, 0x800)`), arm 1 lifts to pitch `0x200` over `0x50`, arm 2 drops to `-0x40` over `0x40`, and arm 3 hides the caster, shows the victim turned on it, and cuts to it at `TR (0, 0x500, 0x400)`. Arm 4 adds `step * scalar` to the TR z global `0x800840C0` every pass ahead of its gate (`0x801F6FD0..0x801F7014`), so the shot pulls back through the hits. The finishing arm shows the caster again.

**Spore Gas's cloud** is arm 1's: on the gate the arm hides the victim and seats nine
records `0x190` ahead of the caster at height `-0x1C2` (`0x801F6C60..0x801F6E24`), stepping
one stack yaw between calls. Each of arm 4's hits adds a camera-locked burst (`0x801F74BC` at
`(0, 0, 0x100)`, `0x801F70C8`): a `128`-square draw-kind-4 sprite (`+0x52 = 0x780`, colour word
`0xC9000000`) stepping a `32`-texel flipbook and drifting `-32` in `z` toward the lens. It is the
purple cloud the victim stands in through the knockdown; the call is the hit's own, made in the
same pass after `FUN_801DD4B0(0x60)` (`0x801F70E0`) whenever the victim is up and not Stoned.

The port seats each burst on the tick its hit lands (`module_debris_with_hit`), not on the pass's
opening tick, which is where a held arm's per-tick calls are seated. On retail's steps the fourth hit
lands mid-pass, and seated by the opening-tick rule it was dropped: a `--retail-parts` recording of
`rugi_berserker_2_pre_spore_gas` holds four bursts through vsyncs `588..635` where the port held
three, and the frames there read `.70` with the cloud gone. Seated with the hit, the film reads
`.9996` against `.9918` on `--retail-steps` (min `.991` against `.695`); the plain seat, whose fourth
hit already landed on an opening tick, and `teien_berserker_pre_spore_gas` on both seats do not move.
Grade `disassembly` (the call) + `capture` (the parts table).

<a id="split-casts"></a>

**Split casts.** Two enemy bodies cut one cast into four wrapper hits on one victim, each
rolled for real and cut to a share, and the band lands each hit itself through one path
(`SplitHits`, `World::land_split_hit`); the fold owes the cast nothing. A hit rolls the
body's site, pushes its share as the popup (`FUN_801F44A0` ahead of the clamp), clamps, writes
HP and the bar, stages its reaction with `+0x1DC = 1` and turns the victim onto the caster; a
victim already down or Stoned takes nothing.

| Body | Site | Share | Clamp | Reactions | Pacing |
|---|---|---|---|---|---|
| 0937 `0x4C` Hyper Lightning arm 7 | `FUN_801DD4B0(0x26A)`, `0x801F76AC` | a quarter | hits 1..3 `HP - 1` (beside `sb zero,0x8007B64C`), hit 4 HP | `+0x1EF` x3, `+0x1F1` | the director's beat, `scalar << 3` apart; the arm holds until the count reads 4 (`0x801F77AC`) |
| 0939 `0x4F` Spore Gas arm 4 | `FUN_801DD4B0(0x60)`, `0x801F70E0` | a third | HP | `+0x1EF` x2, `+0x1F0`, `+0x1F1` | `SporeGasBeat`, plus each hit's Rot roll |

Folded as one, Hyper Lightning's cast landed one full roll on the arm's first pass, played one
reaction (cue `0x62`, none of the first hit's `0x60`) and left arm 7 on it:
`battle_retona_songi_hyper_lightning_mid_cast` read sound `.000`. Landed in quarters it
matches retail cue for cue and arm 7 runs `147` ticks to retail's `144` vsyncs. The other
multi-hit casts are not this shape: PROT 0959's three Megaton Press sites each bake their own
power (`hit_site`), and Swordie's four slashes (PROT 0910) and the summons' pre-hits are
player-summon state machines of their own.

Each bolt also moves its victim. The hit stages the reaction with `+0x1DC = 1`
(`0x801F775C..0x801F7764`), so the victim's own anim tick cuts the clip it is in and steps the
live pair by that entry's pro-rated `+0x0E` along the heading the arm turned it onto
([the end-of-clip step](../formats/monster-animation.md#the-end-of-clip-step-0x0e)). A hit that
cuts the idle moves nothing; one that cuts the flinch before it slides the victim back, and
`retona_songi_hyper_lightning`'s Noa steps `(+12, +6)`, `(+25, +13)`, `(+25, +13)` on hits 2 to
4, the arm's re-cut on her display pair following her. With the step (`SplitHits::steps_on_cut`)
the film reads `.9989` against `.9831` on `--retail-steps` and its camera holds retail's to the
unit. Spore Gas stages the same way (`0x801F73C8..0x801F73D8`), and the module undoes each step a
pass later. Arm 0 copies the victim's live `+0x34..+0x3B` into `0x801F7B00`
(`0x801F6B70..0x801F6B94`) and every pass of arm 4 copies it back at its top, ahead of the hit
(`0x801F7018..0x801F703C`). A `--watch` recording of `rugi_berserker_2_pre_spore_gas` on Vahn's
pair holds exactly those two writers: the cut's `sh v1,0x38(s2)` (`0x800479CC`, `-80` on hits 2
and 3, `-53` on the knockdown's) and the module's restore. So each hit's flash and flinch stand
at the stepped-back seat for the pass it lands on, and the knockdown slides from the seat the
last restore left, holding `-207` where the port slid to `-343` without it. The port restores on
the pass head only (`CastFxState::spore_gas_pin`): Vahn's live and display pairs then read
retail's to the unit through the knockdown, and the film reads `.9918` against `.9842` on
`--retail-steps` (arm 4 `.941` to `.962`), `.9828` against `.9762` plain. Grade `disassembly` +
`capture`.

**Spore Gas's four hits** are not a fold. Arm 3's pass seeds a beat word at `scalar <<
5`; arm 4 counts a hit each time it runs out and re-arms it at `scalar << 4`, so the hits
land `33`, `49`, `65` and `81` passes in (`SporeGasBeat`). Each rolls `FUN_801DD4B0(0x60)`,
keeps a third, stages `+0x1EF`, `+0x1EF`, `+0x1F0`, `+0x1F1` in turn, and hits 1 to 3 roll
Rot's left, right and low limb on `rand & 1`, `rand % 3 != 0` and `rand & 3 != 0` behind
the record's two immunity bits (`+0x6BC & 0x11000000`). A limb newly rotted clears the
head byte of both Auto command strings (record `+0x76F` / `+0x77F`,
`0x801F7348..0x801F73A0`), as the melee arm's Rot does. A victim already down or Stoned
takes nothing, though the hit still counts. A victim that dies takes the knockdown and
ends the count. Its caster stage sits on arm 1 (`0x801F6C54`).

**Water Column, Water Crystals and Rolling Flare's `0x5A`** gate on the same countdown shape
with no chain descriptor (`capture_countdown::WATER_COLUMN`, `WATER_CRYSTALS`, `ROLLING_FLARE`).
One hit lands as an arm passes, arm 5, arm 3 and arm 3, and the terminal arm then waits for the
victim to settle (`gated_hit_arm`). Chaos Breath, Chaos Flare, Melt Spray, White Shield and Power
Charge have the same shape: without their tables every arm took one pass, so Chaos Breath's sweep
landed `384` game frames early and a body that stepped off the end of its arms walked on to `0xFF`. Water Column runs its caster at half rate from arm 0 and halves the
victim's beside the hit, so the knockdown's cues sit twice as far apart, and doubles both
back in arm 7.

Arm 7's leaving pass also shows the caster outright: beside the two rate stores it writes the
neutral colour word and a clear render selector (`sw 0x20080200,0x4(s3)`, `sb zero,0x21c(s3)` at
`0x801F76C0..0x801F76C4`), so Gizam stands fully lit on the first frame of `0x51` with no fade.
Those stores sit on the one path that clears the arm's return: the arm first drains the
countdown arm 6 re-armed (`scalar << 6` on `0x801F7E5C`) and returns `1` while it stays
positive (`bgtz` at `0x801F764C`), then holds on the victim test (`0x801F7654..0x801F769C`), so
the caster keeps the band's hide on every pass the arm holds. The retail kernel differential
(`capture_cameras`, band seats) reads it there; a port that wrote on the first unheld-looking pass
showed the caster `(0x20080200, 0)` where retail's executed routine leaves `(0, 0xFF)`.
The arm calls case 8 on the caster every pass ahead of that test
([the module's end frame](battle-stage-camera.md#a-modules-call-into-case-8)), and the shot
frames the victim's body pair through her knockdown. On `--retail-steps`
`vozz_gizam_water_column` reads `.9935` with the three (arm 7 `.990`, `0x51` `.984`). Grade
`disassembly` + `capture`.
Water Crystals hides the monster row by its count, a fifth monster at seat 7 included
(`0x801F6D98..0x801F6E04`), and its arm 5 lets a fallen victim through on clip `8` or once its
prim word `+0x04` reads `0` (`0x801F7460..0x801F7478`, `CaptureVictimSettle::RestOrFaded`).

Kemaro grows in on a spin: its seat leaves the creature at node scale `0`, and arm 6 adds
`4 * scalar * step` a pass up to `0x1000`, the facing six times the scale. Its arm `0x12` hit
stages no clip, a kill's knockdown included, so the victim stays frozen on its flinch until
arm `0x13`; in a scripted fight that arm lays a killed victim in front of the caster.

Nighto's instant death, once resisted, waits out its own countdown before the cast ends; that wait runs at the
pass's whole `scalar * step`, one tick's share a tick.

Gimard's walk-in hit (arm 11) skips a Stoned victim, as the hit loops in `STONE_SKIPPING_HITS` do
(`0x801F7494..0x801F749C`): no roll, no reaction and no turn onto the creature. Its arm 4 sinks the
creature by the pass's whole `step * scalar` before the gate, so the arm's leaving tick owes the rest of
its pass's sink.

**Settle waits** are carried (`ChainSettle`, held by the band's caller). Each
tests a seat the same way: live (`+0x14C != 0`) once its playing clip `+0x1D9`
is back at `0`, dead once it reads the down clip `8`.

| Body | Arm | Seats | Dead monster settles on |
|---|---|---|---|
| PROT 0935 Earthquake | 6 | the row the caster's `+0x1DD` names | prim word `+0x04` at `0` |
| PROT 0936 Hyper Crush, 0960 `0xA6` | 8, 6 | party seats `0 .. ctx[+0x00]` | - |
| PROT 0937, 0939, 0956 `0x75` | 7, 5, 3 | the victim | clip `8` |
| PROT 0947, 0948 | 5, 5 | the victim | clip `8` or prim word `0` |

Retail's waits have no bound. The port lets go after `SETTLE_TICK_LIMIT`,
since an engine clip that never reports the id retail waits for would hold the
band for good. The engine's prim word is its colour word: a monster's defeat
fade has run out when it reads `0`. PROT 0919 (Spoon) stays ungated; it is a
summon-band module and the stager decides that band's length.

## Module notes

### A strike turns the seat it hits

Most hit loops end a struck seat's branch with a facing store, `+0x46 =
FUN_80019B28(..)`: the seat turns toward a point, and the reaction's knockback,
which runs along the facing, carries the body straight away from it. A strike
without its store throws the body along the facing battle setup gave it.

| Module | Arm | Store | The seat faces | Port |
|---|---|---|---|---|
| 0904 Theeder | 12 | `0x801F7E58..0x801F7E7C` | the creature | `World::face_theeder_victims` |
| 0906 Gizam | 13 | `0x801F7460..0x801F7488` | the creature | `World::face_struck_seats` |
| 0908 Zenoir | 6 | `0x801F7328..0x801F7370` | the creature, which faces the victim back | `World::face_zenoir_pair` |
| 0908 Zenoir | 11 (splash) | `0x801F7FB4..0x801F7FDC` | the creature | `World::face_struck_seats` |
| 0910 Swordie | each slash | `0x801F8984..0x801F89A0` | the creature | the Swordie slash hits |
| 0912 Freed | `0x11` | `0x801F810C..0x801F8128` | the stage origin | `World::face_struck_seats_to` |
| 0916 Aluru | `0x12` (damage path) | `0x801F8644..0x801F867C` | the creature | `World::apply_aluru_seat_writes` |
| 0920 Slippery | 9 | `0x801F7938..0x801F7968` | the camera's focus point | `World::slippery_hit_exit` |
| 0921 Iota | `0xA` | `0x801F7CEC..0x801F7D10` | `(0, 0x400)` | `World::apply_iota_writes` |
| 0923 Gilium | `0x15` | `0x801F896C..0x801F8990` | the stage origin | `World::turn_row_away_from` |
| 0929 Mule | `0x12` | `0x801F87D4..0x801F87FC` | the stage origin | the Mule seat writes |
| 0932 Meta | `0x15` | `0x801F7FF0..0x801F8014` | `(0, 0x200)` | `World::turn_row_away_from` |

The loops that test Stone (`+0x16E & 4`) skip a Stoned seat's store with its
hit; PROT 0921's skip also leaves the seat where arm 9 lifted it, off the floor
and shrunk, until arm `0xB` puts the row back. PROT 0929's turn reads its point
off the stack, `sp+0x30` / `sp+0x34`, which on the hit arm's pass hold the
prologue's zeros (`0x801F6A58..0x801F6A60`): the arm that stores the negated
camera focus there (`0x801F8548..0x801F856C`) leaves through the epilogue
(`j 0x801F8B0C` at `0x801F85D8`), so the hit arm, entered at `0x801F85E0`,
never sees it. The point form is `seru_magic_ticks::struck_seat_facing`. Grade
`disassembly`; [the summon shadow's fold](../tooling/retail-kernel-differential.md#the-fold-on-the-hit-arm)
and [the tick-body walk](../tooling/retail-kernel-differential.md#the-tick-body-walk)
compare them.

### PROT 0904 (Theeder)

The creature is seated once, in arm 4 (`0x801F6EEC..0x801F6F8C`, right after
`FUN_801F19EC`): facing `atan2(victim -> caster) + 0x800`, standing half a
unit (`sin / 2`, `cos / 2`) short of the victim on the caster-victim line. No
later arm stores to the seat's `+0x34` / `+0x38`. Port:
`seru_magic_ticks::theeder_seat_placement`, re-seated on every pass of arm 4.

The creature still moves once, through arm 11, and the module moves it by its
clip rather than its seat. Arm 10 stores the root speed `-2` into the creature
record's second part entry (`lw v0,-0x6CA8(v0)` the record pointer `0x801C9358`,
`lw v1,0x50(v0)`, `sh v0,0xc(v1)` at `0x801F7774..0x801F7780`), clip `1`, the
attack clip it holds on its last frame from arm 8 on; arm 11's pass stores `0`
back (`0x801F794C`). A negative speed steps every pass without a range test
(`bltz` at `0x80047D3C`), so the creature backs off along its facing through
arm 11: a `--watch` of its live pair holds the root-motion stores
(`0x80047DC0`, `0x80047E18`) at `-4` in `z` a step-`4` pass, from `(30, -2307)` to
`(9, -2374)`, and no other writer after arm 4. Arm 12's sweep and its camera both
read the moved stand (`lhu v0,0x34(s4)` with `s4` the table's slot 7). Held on
the arm-4 seat for the whole cast, the creature stands `21` units forward
through arms 11 to 14 and the fan, framed on the held seat, swings off retail's; the port moves it
(`THEEDER_BACKOFF_SPEED`, `World::write_clip_root_speed`). `s82` reads `.9804` against
`.9734` on the held seat on `--retail-steps --rand-track` and `.9774` against `.9708` on its own steps.
A retail-compare state taken past arm 11 seats a creature that already stands where the
back-off left it (`BattleState::summon_seat_seed`, off arm 4's placement); that seat
holds for the rest of the replay with no second back-off (`TheederFx::seat_past_backoff`,
a harness seat). Grade `disassembly` + `capture`.

Arm 3 spawns record `0x801F8EE4` on that point at `y = 0`, turned to the
facing (`0x801F6D64`): the glow on the ground and the light column the
creature comes down through. On its pass it also raises a held
`(0xC0, 0xC0, 0xFF)` additive fade over ten frames, parked at `ctx[+0x102C]`
(`0x801F6DB4`), which arm 4's exit kills before it spawns the
`(0x80, 0x80, 0xFF)` fall to black over `0x5A` frames (`0x801F6E80..0x801F6EBC`).
Every holding pass of arms 4 and 5 draws four streak ribbons (`FUN_801E1D98`,
trail `0`, `0x801F70BC..0x801F7104`) on the camera focus `0x80089118` /
`0x80089120` negated back to a world point, at height `-0x80` (arm 4) or
`-0x15E` (arm 5): arms 0 and 3 aim the focus at the seat-to-be, so the bolts
stand where the creature appears. Arm 7's pass seats records `0x801F8F70` and
`0x801F9014` at the creature's mouth (`0x5C` ahead, `y = -0x11D`) on its angle
trio, and the module's stager `0x801F8EAC` seats `0x801F90B0` on its caller
(arm 0 only). Ports: the director's `THEEDER_RISE_SPAWNS` and
`theeder_bolt_hold`, the host's arm-7 pass (`THEEDER_ATTACK_SPAWNS`),
`theeder_stager_spawns`; the two fades fire as
[presentation calls](#presentation-calls).

The creature comes down white. Arm 4 stores the tint arm `+0x21C = 4` behind the
installer (`sb v0,0x21c(s4)` at `0x801F6ED0`) and no colour word, so the blue arm
eases the installer's `+0x04 = -1`: a store watch of seat 7 reads `0x3FCF3FCF` on
the seat pass and `0x40` a lane off red and green each step-`4` pass after it,
with the blend at `0x1000`. The body draws its own texture over-bright and
reaches blue as arm 5 ends, whose exit stores the arm `0` back (`0x801F70A4`).
The host carries a seat-pass store of the colour word or the flag only where the
tick made it (`ModuleCamState::creature_tint`); with the pair carried whole, a
flag-only store wrote the seat's stale neutral word over the installer's and the
creature stood flat blue from its first frame (`0x82`'s arm 5 `.960` to `.999` on
`--retail-steps`). Grade `disassembly` + `capture`.

The module prints its own line: the spell name on arm 5's exit (measured at
`0x801F7024`, printed at `0x801F707C` on centre `0xA6`), cleared on arm 6's
(`FUN_800319A8(0)` at `0x801F7140`), the attack name on arm 7's once the
creature's `+0x21B` has left `0xFF` (`0x801F71E4..0x801F7218`, centre `0xA0`), and
cleared again on arm 13's once the retract reports done (`0x801F7FC4`). The
director carries the four (`theeder_direct`); arms 7 and 13 are the body's to
pace, so their two land on the next arm's first pass, a tick after retail's.

Each seat arm 12 strikes turns to face the creature: after staging the
reaction (`+0x1DA`, `+0x1DC |= 1`) it stores
`+0x46 = FUN_80019B28(victim +0x38, +0x34, slot 7 +0x38, +0x34)`
(`0x801F7E58..0x801F7E7C`; slot 7 is the actor table's `+0x1C`, read at
`0x801F6A2C`). The reaction's knockback runs along that facing, so every
victim is thrown straight away from the creature (the rising frame's Gilium
face `1420 / 1268 / 1632`). Port: `World::face_theeder_victims`.

Arm 11's exit lights the monster row again: every live seat `3..7` takes the
neutral word `+0x04 = 0x20080200` behind its HP test
(`0x801F7934..0x801F7978`), its render flag left at the band's `0xFF`. The
draw tick's tint pass refreshes each node's colour word `+0x74` off it, so the
node tick's zero-colour skip lets the row's anims run through the sweep: a
retail recording walks the victim's idle from arm 12's first pass and commits
its reaction clip on the hit pass, and the port, which left the row dark, held
the victim frozen and rang its reaction cue a pass late. Arm 12's pass ramps
the word first (`0x801F7ADC..0x801F7AF0`) and builds and tests its ray from
the ramped word, so the `0x800` crossing strikes on the pass that reaches it;
the port's per-tick ramp tests the word its tick's ramp reaches
(`theeder_pass_tested`).

Arms 10 to 12 are ramps on `ctx[+0x6D8]`. Arm 10 zeroes it (`0x801F7768`).
Arm 11 adds `(step * scalar) >> 1` a pass and holds below `0x100`
(`0x801F778C..0x801F77BC`) before it retargets and zeroes the word. Arm 12
adds `(step * scalar) << 3` until `0x1000` (`0x801F7AE4` / `0x801F7EF0`); at the
captured step 4 and scalar 8 that is 256 a pass, 16 passes over 64 vsyncs. The
word is a sweep **phase**: the ray runs from a root `0x5C` ahead of the summon
(height `-0x11D`) to a tip `2/3` of a unit away at the summon's facing plus
`sin[phase & 0xFFF] / 16` (`0x801F7B90..0x801F7C4C`), so it swings `+-0x100`
(22.5 degrees) about the facing, and the cone (`+-0x30`, both bearings from
the root) reaches only the monsters in that arc. The port runs both ramps at
64 ticks (`theeder_ramp_per_tick`), builds the ray with `theeder_ray_tip`,
tests the cone against it on the ticks that carry a retail pass
(`theeder_pass_tested`), and gives the module a profile whose outcome arm is
the sweep, so the band holds `0x36` until the phase has run its turn. Retail's passes
follow its frame step: a Mednafen frame-stepped recording of `theeder_summon_mid_cast`
runs arm 11 at steps 2 then 1, arm 12 at step 2 (the word `0x80` a pass, tested from
`0x80`) and arm 13 at step 3, and strikes seat 3 (dead ahead) on arm 12's first test,
seat 5 at `0x280` and seat 4 at `0x980` (vsyncs `+0 / +8 / +36`). A pass ramps the
word by `step * 0x40` (`scalar * delta << 3` at `0x801F7AC8..0x801F7AF0`) and tests the
ramped word, so the port tests on the ticks that close a pass at the step its clock runs the
arm at (`World::module_frame_step`): `0x100 * k` on the arm table's step 4, the console's
clock that the PCSX-Redux film `s82` scores (its five cues on retail's ticks), and `0x80 * k`
under a Mednafen step track. A phase fitted to the Mednafen vsync gaps on the step-4 clock
(`0x40 + 0x100 * k`) moved `s82`'s arm-12 and arm-13 cues 28 ticks early. Arm 13 retracts one a pass,
so on retail's step 3 the trail empties in 45 vsyncs where the engine's step 4 takes 60.
A hit in
the sweep arm stages the victim's knockdown id `+0x1F1` when its get-up id
`+0x1F2` is non-zero (`0x801F7DF0..0x801F7E08`) and the flinch id `+0x1EF` /
`+0x1F0` only otherwise (`0x801F7E0C..0x801F7E24`); the playing-clip test at
`0x801F7CF0` then keeps the second centre crossing from hitting a victim that
is still reacting.

Every seat the cone reaches takes the arm's own hit (`FUN_801DD0AC(0x11, 7, seat)`,
`0x801F7D38`), so Theeder strikes every monster in the arc although its spell record names
one enemy: `theeder_summon_mid_cast`, frame-stepped under mednafen, takes seat 3 to `2949`,
seat 5 to `2955` and seat 4 to `2950` at vsyncs `783`, `791` and `819`. A party cast rolls
each hit in the host's cone callback (`World::summon_module_roll`) and skips the generic
fold, which struck the latched victim alone; a monster's cast of the id has no roll and keeps
the fold.

The packet arms are drawn:

| Arm | Routine | What it draws |
|---|---|---|
| 8, 9 | `FUN_801F815C` | arm 8 seeds `ctx[+0x6D8] = scalar * 0x78`, arm 9 drains it, drawing two lightning prongs a pass: a textured `POLY_FT4` on texture page `0x27` / CLUT `0x7700`, one of four 32-texel cells by `rand() & 3`, from the beam root to points `0xA0` ahead and `0x5C` to either side |
| 10 | - | empties the trail ring at `0x801F90FC` (count `0x801F91FC`) |
| 11 | `FUN_801F83A4` | the charge beam: two `POLY_G4` glowing four pixels out from the line in `(L >> 5, L >> 5, L)`, `L` its ramp; on exit one call of the fan routine `FUN_801F8634` on the rest tip (`0x801F792C`) |
| 12 | `FUN_801F8634` | shifts the ray tip into the ring, fans a blue quad from each consecutive pair of past tips back to the root (`(16 - i) * 15`), edges it with a one-pixel line, caps the count at `0xF`, draws the core root-to-tip in `(0x40, 0x40, 0xC0)` |
| 13 | `FUN_801F8B84` | the same fan without the core, dropping the count by one a pass until empty |

The ring holds the rest tip before the sweep starts. Arm 11's exit pass calls the
fan routine with the tip straight down the facing, which finds the count at `0`,
draws the core alone and leaves the count at `1`; arm 12's first pass then draws
one pair, its new tip against the rest tip, and every later pass one more. The
port's ramp is a tick's and reaches `0x100` on the last tick of its pass, so the
exit's sample is a pass of its own wherever it falls (`TheederTrail::sample_pass`);
taken as a live tip it never entered the ring, and the fan ran one sector short
of retail's through the arm. The retract fans the count its pass opens on and
drops it after the loop (`0x801F8BD4..0x801F8EA0`), so each tick of a pass draws
that count (`TheederTrail::retract_pass`). Grade `disassembly` + `capture`.

**The packets project through the last pass's view.** All four routines call the
billboard projector `FUN_800195A8` from inside the module tick, which the action
SM runs ahead of the frame's camera update, so the GTE still holds the matrix
the previous pass drew through. Arm 12 turns its camera with the sweep, and the
fan stands a pass of that turn behind the scene it is drawn over: projected
through the drawn camera it sat a sector's width ahead of retail's on every
frame. `World::theeder_draw_pose` keeps the pose the pass's module tick ran
under, and the hosts project through the projector's port
(`battle_trail::project_trail_point`), which hands back the point's
ordering-table entry as retail's does. The prong routine reads that depth:
each end is `1 + w` pixels thick either way, `w = (0x100 - z) >> 5` for an entry
at most `0x100` (`0x801F823C..0x801F8280`), and the packet links at the two
ends' average (`0x801F8340..0x801F8384`). Arm 9's shot stands at the creature's
mouth, where both ends are inside that band, so the prongs are thick bolts
crossing in front of the body; at the fixed one-pixel width, composited without
a link, they were hairlines. On `--retail-steps` the `0x82` film reads `.998`
against `.986`: arm 9 `.961` to `1.000`, arm 12 `.927` to `.988`, arm 13 `.970`
to `.991`. Arm 12's first frame stays at `.85`: its one pair projects through
arm 11's close shot, which the rest tip stands behind, and retail's frame holds
a screen-wide wedge the port's projection does not reproduce. Grade
`disassembly` + `capture`.

Port: `seru_magic_ticks::theeder_tick` with `TheederFx`, sampled once per
retail pass; both hosts build the primitives with `engine-ui::cast_theeder`
(`crates/engine-ui/src/cast_theeder.rs`) from `World::theeder_draw`. The
prong cells are the game's stream's: `FUN_801F815C` draws `rand() & 3` for
the cell and a second word it discards (`jal 0x80056798` at `0x801F8304` and
`0x801F8310`), once a prong, behind arm 9's drain and test
(`0x801F73E0..0x801F73F4`), so every prong pass takes four words and the pass
that spends the word takes none (`TheederFx::deal_prong_cells`). The `0x82`
recording draws five words a frame through arm 9, the frame driver's and
those four; dealt off a private counter, the port left the stream `120` words
short by arm 10 and the sweep rolled and shed on other words.

The creature sheds from its seat pass. Arm 4 stores the spark selector
`+0x21F = 2` behind the installer (`0x801F6EDC`), and the draw decode's
burning-body emitter reaches the new body on that frame: the recording draws
two sparks' words (`12`) on the frame that leaves arm 4. The engine's hosts
seat a creature after the pass's draw has shed, so the seat pass runs the new
body's share of the emit on the pass's own count
(`World::emit_seat_pass_burn_sprites`). With both the plain `0x82` film holds
retail's words through arm 10, where it parted in arm 5. Grade `disassembly`
+ `capture`.

The arms ahead of the packets hold on `ctx[+0x6D8]` too. Arm 1 requests the
creature stream and steps to arm 2 while the band timer is still running,
which then holds until the sustain `0x35` has drained it (`0x801F6C80`).
Arm 3 arms `scalar * 10`; arms 4, 5 and 6 each drain the word and hold while
it reads non-negative, re-arming `scalar * 60` and `scalar * 180` on the way
out. Arm 7 holds while the creature's `+0x21B` reads `0xFF`
(`0x801F71C4`): the clip arm 6 staged has to commit and take its loop count
off the sentinel. Arm 13 arms a settle word `0x801F9204 = scalar * 96` once
the trail is empty, and arm 14 drains it and then polls the monster row
(alive and on idle, or dead with the node's `+0x74` colour gone) before it
stores `0xFF`. Port: `cast_module_camera::theeder_direct` (the countdown
gates, the settle word and the camera arms 0, 3, 6, 8, 9, 11, 12 and `0xFF`'s
case 8) beside the tick body (arm 7's wait and arm 14's poll). Arm 4 writes
its seat into slot 7 (`0x801F6EEC..0x801F6F8C`) and every later shot frames
slot 7, so the port keeps one seat: the body's pin is the director's creature
(`ModuleCamState::creature`), and the director's own placement stands only
where nothing has seated slot 7. Clip 1 parks
on frame 17, so arm 7 holds about 140 vsyncs
([the loop counter](#the-creatures-loop-counter-0x21b)).

Theeder's stager `0x801F8EAC` seats its one record `0x801F90B0` (a cyan pulse that fades
in over fourteen vsyncs and out over fourteen more) on its caller. Record `0x801F9014`
calls it eleven times in a loop, nine vsyncs apart. The port runs PROT 0904's
op-`0x20` calls on the caller's frame as the other Seru stagers' do; dispatched without them, the arm seats no pulse.
The `0x82` film's arm 9 reads `.960` against `.950` without the calls.
Grade `disassembly` + `capture`.

### PROT 0905 (Vera)

Arms 4, 5 and 8 kill the effect parts earlier arms spawned, through the
handle block `0x801F8828`: arm 4 the four arm-0 glows
(`0x801F6ECC..0x801F6F2C`), arm 5 the three arm-4 parts
(`0x801F71A0..0x801F71E8`), arm 8 all ten handles (`0x801F78FC..0x801F7924`).
The last set holds arm 5's two glows, whose programs never halt
(`0x18 0x4000` / `WAIT 4095` / `0x19`), and the eight sparks the stager's arm 0
(`FUN_801F8078`, record `0x801F8568`) seats into handles 2..9. Without the
kills the two glows stayed on screen past the cast. Port:
`cast_module_camera::vera_arm_kills`; the host tags each part a module arm
seats with its record and marks the named ones done on the arm's pass. Arm 5
steps the phase by three (`0x801F7434`), which the tick body does.

Arm 4 also hides the target behind the cut's flash: render flag `0xFF` and
`+0x04 = 0` (`0x801F6FC8..0x801F6FD8`). Arms 5 and 8 frame the point over
the target's head and the hovering creature with nobody under it; arm 8's
exit shows the target again (`+0x04 = 0x20080200`, `+0x21C = 0` at
`0x801F7A20..0x801F7A24`). Ahead of its gate, every arm-8 pass restages the
creature's hover clip `2` and zeroes `+0x21B` / `+0x176`
(`0x801F78D0..0x801F78F4`), so the creature hovers until the countdown runs
out; the exit stages clip `3`. Ports: the tick body's `VERA_HIDE_ARM` and
`VERA_CAST_ARM`, and the director's held-pass clip
(`ModuleCamState::creature_stage`).

Arm 2's white rise and arm 4's warm and blue pair spawn on the pass the gate
lets go, and the fade actor's tick `FUN_80025000` runs later in that same pass, so
each ramp has taken the frame's step by the time the frame is drawn. The port
spawned them after its own fade step and ran every ramp a pass behind: the
`0x83` film's arm 5 (the warm flash fading out over the cut) read `.853`, the
background `16` luma over retail's on every pair. Stepped on the spawn pass, as
the decoded exit fades already are, arm 5 reads `1.000`. Port: the director-fade
loop of `World::summon_stager_tick`.

Arms 8..10 write the camera globals ahead of their gate, so the pass that hands
over drifts by the whole `p` too. The port's pass runs its one-vsync ticks and
stops on the one that hands over, and repeated the rest of the pass's capture
drift but not a director's nudge: arm 9's last pass moved pitch `108` to `109`
where retail's moved it to `112` (TR y `-48`, TR z `+96`), and arm 10 ran its
whole length that far off. Arm 10 also lifts the creature by `p / 2` a pass
(`lhu v0,0x36(s4)` / `sh v0,0x36(s4)` at `0x801F7FF0..0x801F8000`, `s4` the
creature seat `*(0x801C938C)`), so Vera rises out of the shot as the camera pulls
back; retail's `creature.csv` walks `y` by `-16` a step-`4` pass. With both the
`0x83` film's arm 10 reads `.955` for `.877`. Port: `ModuleNudge::creature_y`,
`World::nudge_rest_of_pass`.

Arm 5's pass stages clip `1` beside the seat with the `+0x1DC` bump and rate `8`
(`0x801F730C..0x801F733C`), so the creature opens on clip `1`; arm 8's bare `2`
then waits for that clip's natural end, which PROT 0905's place on the band's
clip-gated list gives it. The host seats the creature after the pass, so the
director holds its bare `2` until the bumped clip has committed.

### PROT 0906 (Gizam)

Gizam's tick parks in a phase hole: no arm answers phase 5, and only stager
arm 2 (`ctx[+0x279] += 1`) moves it on. The stager is reached through move-VM
op `0x20`, from record `0x801F7B80`, one of the three parts arm 4 spawns. Its
program runs `WAIT 95, WAIT 63, WAIT 30, op20(0), WAIT 0, op20(1), WAIT 63,
op20(2)`: the white and blue flash pair, the creature shown (`+0x21C = 0`,
`+0x0C = 0x1000`), then the release. The engine runs all of the stager's
arms off the part's own calls ([spawn reports](#a-module-that-reports-its-spawns)):
the record is seated by arm 4 and its three state calls reach the module's next
tick (`World::run_gizam_record_calls`), where arm 2 steps the phase. Retail makes
the release inside the caller's move-VM step, so the frame that makes it already
runs arm 6: the `0x84` recording's frame behind it opens on phase 6 at step `3`
where arm 5's frames ran `4`. The port prices the pass again on the phase it
leaves on (`World::reprice_pass_on_rendezvous`, as for PROT 0909); priced under
arm 5, the first arm-6 pass ran step `4`, the yaw counter drifted `5`
(`4 * step / 3`) where retail's drifts `4`, and the Done band's case-6 tween
(`ceil(|delta| / 12)`) stepped `136` a frame for retail's `135`. The hole's
length is therefore the record's own: each wait is `v << 3`, drained
`scalar * step` a pass until it runs out, so a wait that does not divide by the
pass's step runs a pass over, and the hole lasts as many passes as the step
history gives it. `cast_module_camera::gizam_direct` keeps the same program as
one 256-vsync clock (a wait `v` lasting `v + 1` frames, arms 0 and 1 on ticks
191 and 192) for a host that seats no record. Counted on that clock where the
record runs, arm 5 ran `65` passes on a recording's own steps for retail's
`66`, one frame-driver `rand()` short for the rest of the cast: the `0x84` film
reads `.965` plain and on `--retail-steps` (`.899` on both) off the
record. Retail's hole lasts 309 vsyncs on that recording, its frames running
past their step. Arm 4 hides the creature behind both its flag and its colour word
(`+0x21C = 0xFF`, `sw zero,4(s4)` at `0x801F6D34`), so through the hole it
neither draws nor ticks its node: retail's clip waits on its first frames
until stager arm 1 lights it. With the flag alone the port drew the creature
at the caster through arm 5, which on the Gobu Gobu film (`0x84`) read `.887`
against `.985` with both. Both stores sit right behind the installer
`FUN_801F19EC` on the same pass (`jal` at `0x801F6D10`), which the host runs after
the tick, so they wait for the seat as Theeder's impact selector does
(`ModuleCamState::creature_tint`); landed on the unseated slot, the installer's
reset lit the creature again and it stood at the caster through the hole.

The other arms are countdowns on `ctx[+0x6D8]`: arm 3 waits on the band
timer, arms 6, 8, 11 and 12 arm `scalar * 180`, `170`, `40` and `<< 8`, arm 9
re-arms `scalar * 20`, and arms 7, 9, 10, 12 and 13 drain and hold while the
word is non-negative. Arm 13 arms the settle word `0x801F7FD4 = scalar << 7`,
and arm 14 drains it and polls the row before `0xFF`: every monster seat
`3 .. 3 + ctx[+0x01]` alive with `+0x1D9 == 0`, or dead with `+0x04 == 0`
(`0x801F7644..0x801F76DC`). The clip bump sits in arm 7 (`0x801F6F4C`), which
also clears the render flag of each living monster seat and lights it
(`+0x04 = 0x20080200`). Both stores sit past the `beq` on the seat's HP at
`0x801F6F74`, whose delay slot is a `nop`, so a foe that died before the cast
keeps its defeat-fade state and its spent colour word. Clearing the dead
seat's flag as well hands it to the tint pass's decay arm, which never brings
`+0x04` back to zero, and the poll then holds for good. Arm 12's pass ends
on a loop over seats `3..7` storing render flag `4`, the tint pass's blue
arm, on every seat whose `+0x14C` is non-zero (`0x801F72C4..0x801F72FC`):
the row goes blue under the bubbles. Arm 13's hits take it off again: each
stamps `+0x04 = 0x3FF00000`, `+0x0C = 0x1000` and `+0x21C = 0`
(`0x801F7440..0x801F745C`) inside the live / targetable branch but outside
the damage, so `gizam_tick` makes those stores even when the host folds the
damage elsewhere; without them a killed foe enters its defeat fade from the
full blue lane and arm 14's poll holds sixty ticks longer than retail's. The
same branch turns the seat to face the creature (`0x801F7460..0x801F7488`,
[struck seats' facing](#a-strike-turns-the-seat-it-hits)) and closes on
`+0x16E |= 1` (`0x801F749C`): every seat the sweep reaches is left in Venom,
whatever its roll did.
Arm 13's pass also clears the caption after its exit shot (`FUN_800319A8(0)`
at `0x801F75D4`). The director frames arms 0
and 1 on the caster and arms 7..12 on the creature; arm 9 frames the
creature's display pair `+0x3C` / `+0x40` (`0x801F7058`), the others its seat. Arm
13's exit snaps onto the sweep's outcome at yaw `-facing` of the creature
(`0x801F7514..0x801F75CC`): on a group target (`caster[+0x1DD] >= 8`) the
negated centroid `FUN_801DCEAC` returns, pitch `0x80`, TR y `0x500` and TR z
three times the group's extent; on a single target the victim, pitch `0x40`,
TR y `0x600` and TR z two thirds of `ctx[+0x6D0]`
(`cast_module_camera::gizam_sweep_exit_shot`). No arm moves the creature: it
stays where `FUN_801F19EC` leaves it, on the caster
([the creature seat](#the-creature-seat)).

The record's first call (stager arm 0, `0x801F7788..0x801F7804`) spawns the white
and blue flash pair from inside the part walk, which runs after the pass has ticked
its fade actors, so the pair first steps and first draws on the next pass. The port
runs the call on the module's next tick, whose fade step it has already taken, and
spawned there unstepped the flash's tail at the end of arm 5 stands one step
brighter than retail's on every pass (`.03` to `.86` within, the `0x84` film's lowest
pairs). Stepped once as it spawns (`World::run_gizam_record_calls`), the film reads
`.977` against `.966` unstepped.

Arm 13's bubbles agree part for part with a `--retail-parts` recording of `0x84`:
the six points and their `rand()` offsets in the same order, one bubble a pass, the
sixteen-pass flipbook of `0x801F7C8C` (UVs, tpage and CLUT, read off the RAM at the
frame), its closing `+0x78` / `+0x7A` ramps (`1024` and `32` a pass) and the nineteen
live at once, over a VRAM page that matches retail's word for word. They also reach the
screen at retail's size: a bubble that reads larger in a film pair is the next
flipbook frame, the pair standing a pass apart where retail's frames run slow, and
the engine frame a pass earlier holds retail's bubbles to the pixel.

What held arm 13 low (`.927`) was its ray fan. The spray record `0x801F7EBC` and the
part its stager arm 6 seats on it (`0x801F7F44`) are `+0x52 = 0x380` billboards, and
arm 7 seats the record on the creature's display trio and angle trio (`addiu
a0,s4,0x3c` / `addiu a1,s4,0x44` at `0x801F6F28`), which stands on the arm-13 shot's
view axis: retail's twenty rays converge on the screen's centre. The port seated it
on the seat (`+0x34`), `133` units lower, so every ray converged twenty to thirty rows
below retail's. On the body point (`SpawnAnchor::CreatureBodyFacing`) arm 13 reads
`.999` and the `0x84` film `.998` for `.979`. PROT 0927's stager fades take the same
path and the same step (`World::run_juggernaut_stager_calls`). Grade `disassembly` +
`capture`.

### PROT 0907 (Nighto)

The tick writes no wrapper damage; its outcome is a kill / confuse fork. The
resist word has two producers. `0x801F6BF0..0x801F6C24` reads `ctx[+0x287]`
(the scripted-fight flag) and, when it is set, indexes
`0x801C9348[victim_seat - 3]` and tests the monster record's `+0x20`: a
non-zero byte branches to `0x801F6CB8`, which stores a literal `1` into
`0x801F853C`, and the `rand()` throw at `0x801F6C28` never runs. So a scripted
boss's immunity is forced, not rolled.

The phase target forks on the **kill roll alone** (`beqz v0, 0x801F7E48` at
`0x801F7E04`): a non-zero roll takes the confuse path and its unconditional
`sb 0xF, 0x279` at `0x801F7E28`. The resist word only suppresses the victim
writes inside each path.

`capture`: on the Gaza 2 fight (`ctx[+0x287] = 4`, record `+0x20 = 1`) the
driven cast reads `0x801F853C = 1` on the first tick after arm `0`, kill roll
`0x801F8534 = 6`, leaves the boss's `+0x14C` at 15000 and `+0x16E` and
`+0x21C` untouched, and still walks `13 -> 15`. The same record carries the
scripted boost profile live: record ATK 288 / UDF 222 / INT 220 install as
360 / 444 / 247 (`x5/4`, `x2`, `x9/8`), against the random encounter's
17 / 15 / 10 installing as 17 / 25 / 12.

**Arm 0's credits.** Once both words are drawn, arm 0 credits the outcome
(`0x801F6D30..0x801F6F28`), the resist word first: a resisted cast adds `4` to
the caster's XP word for the spell and points `0x800774AC` at the line
`0x801F8528` ("No effect."); otherwise the victim's name `+0x1BC` goes into the
buffer `0x801F8544` (`FUN_8003CA78`), and the confuse leg adds `8` and appends
`0x801F8518` while the kill leg adds `0xC`, appends `0x801F8500` and adds one
to the caster's record `+0x9C` (`0x801F6F0C..0x801F6F18`). Each XP add is
skipped while the special-battle word `_DAT_8007BAC0` is up. Arm 13 raises the
message bar on its pass, ahead of the fork (`FUN_801D8DE8(0x5B, 0)` at
`0x801F7DDC`, `ctx[+0x18] = 0x5B`), so every outcome shows its line, and
frees the attack name arm 8 put up (`FUN_800319A8(0)` at `0x801F7DF0`), so
the line opens with no caption over it. The body
holds no damage call, so the cast folds nothing: `capture`, the cast-sequence
recording of a confused Nighto on `party_basic_attack_vs_gobu_gobu` holds the
Gobu Gobu's `+0x14C` at 76 through the whole cast. Port:
`World::nighto_verdict` (the credits, `NightoOutcome::arm0_credit`), the fold
waived for a party's cast, and the bar from
[`World::apply_cast_kill_results`](#instant-kills-records-and-result-lines).

**Arm gates.** Every counted arm drains the halfword `ctx[+0x6D8]` by the
frame product and holds while it reads non-negative; the director
`cast_module_camera::nighto_direct` carries them and the body runs on the pass.

| Arm | Gate | Countdown it leaves |
|---|---|---|
| 3 | the band timer reads `0` | - |
| 4 | the stream poll | `scalar * 129` |
| 5, 6, 7, 8 | the countdown | `scalar * 96`, `scalar << 6`, `scalar * 180`, - |
| 10 | the creature's loop counter `+0x21B` stops reading `0xFF` (`0x801F7AC0`) | `scalar << 7` |
| 11, 13, 15 | the countdown | -, the leg's (`scalar * 120` kill, `scalar * 70` confuse) |
| 14 | the victim's colour word `+0x04` reaching `0`; a resisted kill also lets go once the countdown is spent | - |

Arm 10's `+0x21B` is the clip's loop counter
([the loop counter](#the-creatures-loop-counter-0x21b)): the commit of clip 2,
which arm 8 staged with the `+0x1DC` cut, seeds it with the count `0xFF`, and
it leaves the sentinel when the clip reaches its park on frame 19. The port
also waits for clip 2's commit, so its own pass order cannot let clip 1's
count through. Arm 12 writes the victim's colour word `0x20080200` before arm
14 polls it.

**What it puts on screen.** Four arms call `FUN_80021B04`, and every record
they seat calls back into the module's stager `0x801F7FA8` through move-VM
op `0x20`; the director reports the arm calls (`nighto_direct`) and the band
runs the stager calls (`World::run_part_stager_calls`).

| Arm | Seats | Where | Its stager calls |
|---:|---|---|---|
| 4 | `0x801F81D0` (the black summoning disc), `0x801F8280` (its flash) | the grid point on the floor | the disc calls arm `1` in a loop of count `5`, `0x12` frames apart: a yellow ring `0x801F8370` each, sized off the disc's live inner radius |
| 5 | `0x801F82C0` (the crystal, library mesh `18`) | the grid point `0x200` under the floor, yawed by the heading from the victim to the point | arm `0` once: eight rays `0x801F8314` fanned round the crystal |
| 10 | `0x801F83BC` | `0xA0` ahead of the creature, `y = -0x1A4` | arm `2` in a loop of count `8`: the yellow rings `0x801F8414` of the song |
| 11 | `0x801F845C` | back from the victim by `sin(f) * ctx[+0x6D0] / 0x6000`, `y = -0x140` | arm `3` in a loop of count `7`: the red rings `0x801F84B8` that close over the victim |

Arm 4 writes only the point's `x` / `z` and a zero yaw into its stack trios
(`0x801F7228..0x801F72C8`); the height and the pitch / roll slots keep what
earlier code left there, and the port seats the disc flat on the floor, as
the capture shows it. Arm 5 likewise leaves the pitch / roll slots unwritten
and the port seats the crystal level. The crystal rises through the floor
clip its program raises (op `0x10`), and once its rays are out it drops the
clip and ramps `+0x7A` (op `0x11`): the model draw's shatter gate breaks it
into shards that fly off and reveal the creature
([renderer.md](renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)).
The red wash of arms 11..13 is the rings' own colour: `0x801F845C` and
`0x801F83BC` are `0xC8`-red discs of radius `0x200`, and each ring they call
for expands over the frame.

The stager's arms `1..3` seat their record on the calling part's position and
rotation (`a0 = part + 0x14`, `a1 = part + 0x24`). Arm `1` first stores the
caller's `+0xB4 - 0x20` over the ring record's two radius words
(`0x801F8388` / `0x801F838A`, op `0x13`'s `v10` / `v11`), so each ring starts
where the disc's edge stands. Arm `0` seats its eight rays at
`trunc(sin / 32)` / `trunc(cos / 32)` back along the crystal's `+0x26`, at
`y = -0x15E`, and writes into each ray it seated: `+0x54 = i`,
`+0x84 = ((rand & 0xFF) - 0x80) / 2`, `+0xBA = -0x160`,
`+0xB4 = rand % 0x3F + 0x40`, `+0xB6 = rand % 0xFF + 0x200`,
`+0x28 = i * 0x200 + (rand & 0x1FF)` (`0x801F8080..0x801F8154`).

### PROT 0908 (Zenoir)

**The seat lands on arm 4's pass.** Arm 4 polls the creature stream
(`jal 0x8003F2B8` / `bne` to the busy return at `0x801F6E20..0x801F6E28`) ahead
of the installer (`0x801F6FC0`) and stands the creature on its stage point
right behind it, so retail's creature is first drawn there with one advance
(cursor `4`, phase byte `5`). Seated as the phase reaches arm 4, it would stand one pass early on the caster's point and take an extra
step-`1` advance (`4`, `8` against `4`). PROT 0903 and 0906 poll the same way
(`module_seat_arm::SEATS_ON_PASS`); Gimard's first rows read `2`, `8` and
Zenoir's `4`, `16`, `32`, retail's. What still differs is the seat pass's
length: retail's overruns to three vsyncs, the engine's runs one, which is the
[frame span](battle-stage-camera.md#a-frames-span)'s. Grade `disassembly` +
`capture`.

**The slam clears the caption.** Arm 11's exit, the pass the creature lands on
the victim, calls `FUN_800319A8(0)` (`0x801F7BE0`) before it raises the readout flag
(`0x801F8104`), so retail's shatter runs with no attack name over it. The port kept
`Vertical Hammer` up through arm 12. Grade `disassembly` + `capture`.

**Stepping over the victim.** Arm 8 holds on `FUN_8004E2F0(7, victim)`
(`0x801F7628`) while clip 2's root motion walks the creature on a fixed
facing, and it has no other exit. The step is `speed * frame step * +0x21D /
8`: speed 255, step 4 and rate 4 go 510 units a pass. The range law reads slot
7's size off `0x801C9348[4]`, the cast's streamed actor record `FUN_801F19EC`
installs, so the window is `(creature + victim) * 3 / 5 * 16` units either
side: Zenoir's record reads `30`, and against a Theeder (`+0x1F = 14`) the
compare's sum reads `26`, a window of `416` either side, which a 510-unit
stride cannot clear. Captured with the [forced-battle
probe](../tooling/pcsx-redux-automation.md#the-forced-formation-battle-probe)
on `battle_jou_theeder_v3_strike` against each of the three Theeders and
against one moved between two stride points: the poll returned `1254`, `744`,
then `0` at `235`, and arm 8 exits every time. The port reads the same size
(`World::creature_size_class`, from the cast record's `+0x1F`);
`World::creature_ran_past` stays as a guard for a body with no record, read as
size `0`. Grade `disassembly` + `capture`.

The director `cast_module_camera::zenoir_direct` carries every arm's gate:

| Arm | Gate (address) | Then |
|---|---|---|
| 5 | countdown (`0x801F7234`) | `scalar * 180` |
| 6 | the creature's clip `+0x1D9` leaves `0` (`0x801F7328`); the countdown drains untested | turns the creature onto the victim, `ctx[+0x6D8] = 0` |
| 7 | the creature's clip reads `2` (`0x801F754C`) | the word climbs a frame product a pass and every pass snaps a pull-back framing off it, focused on the creature's body pair `+0x3C` / `+0x40` as arms 6 and 8 are (`0x801F755C`), which the pose carries a few hundred units off its ground pair |
| 8 | `FUN_8004E2F0(7, victim) == 0` (`0x801F7628`) | the opening hit |
| 10 | countdown (`0x801F797C`) | the creature moves onto the victim's body pair, and every live monster seat whose ground pair lies under a Manhattan `0x400` of it is shown (`0x801F7A2C..0x801F7A9C`): the seats arm 11's splash can strike |
| 11 | the creature's `+0x36` falls to `-0x12B` (`0x801F7BA8`) | the finisher; `scalar * 192` |
| 12 | countdown (`0x801F8294`) | `0xFF` directly |

The victim every arm names is the one arm 0 latched: the prologue reads the
caster's `+0x1DD` on arm 0 alone and stores it into the module word
`0x801F8BA8` (`0x801F6B6C..0x801F6B74`), and every later arm reads it back
from there (`0x801F6A5C`). Arm 8 turns the caster's `+0x1DD` to the enemy-row
code `9`, so a live read past it names no seat. The port reads the latch
(`World::run_cast_module_code`); read live, arm 10's reach stood on an empty
slot's pair and arm 11 struck the victim with the splash's two thirds and a
monster out of reach with the rest (`battle_kor_spoon_strike`, Dead Bone
`999` to `776` where retail leaves it whole, its cues the film's three extras).

**Only a seat the finisher kills fades.** Both arm-11 hits clear the struck
seat's `+0x21C` and then raise the defeat fade (`+0x21C = +0x225 = 2`) only
when the hit has emptied its HP: `sb zero,0x21c` / `lhu v0,0x14c` /
`bne v0,zero` at `0x801F7D70..0x801F7D98` for the primary and
`0x801F7F88..0x801F7FB0` for the splash. A survivor keeps `0` and stays
drawn (`zenoir_tick`). Read the other way round, a victim that lives through
Zenoir fades to a zero colour word and fights on invisible until the next
round's reset. Because the fade goes up before the knockdown ends, the
clip commit's death arm finds `+0x21C` already at `2`; its defeat cue `0x0D`
and its Monsters Defeated credit both sit behind the victim's `+0x1DC` bit 3
(`0x8004B184`, `0x8004B200`), not the fade, and the port's death arm reads
the same bit (`World::finish_battle_reaction`). Grade `disassembly`.

Arms 9..12 move the creature's height themselves (`8 * scalar * delta` a
pass, up in 9 and 10, down in 11 and 12). The strike and the shatter have no
shot of their own: arm 10 cuts to the victim at the band's depth
`ctx[+0x6D0]`, and arms 11 and 12 add to pitch, yaw, TR y and TR z every
pass (`0x801F7B40..0x801F7B88`, `0x801F8184..0x801F81B0`), the pull-back the
shards fly in.

The creature's render node `+0x42` (the floor clip, see
[renderer.md](renderer.md#what-a-raised-0x42-draws)) goes up as arm 4 seats
it (`0x801F7094`) and down on arm 5's exit (`0x801F7254`): its appear clip
starts under the floor and climbs out through the summoning beams, so nothing
of it shows while the beams stand. Arm 11's hit raises it again
(`0x801F7D7C`, inside the targetable-victim branch), and the creature sinks
through the floor in arm 12. The director carries the byte
(`ModuleCamState::creature_floor_clip`); the host puts it on the seat's draw
every pass. The branch test is the victim's `+0x16E & 4`
(`lhu v0,0x16e(s6); andi v0,v0,0x4; bne v0,zero,0x801F7D9C` at
`0x801F7BF8..0x801F7C04`): a non-targetable victim takes neither the hit nor
the clip, and the director reads the bit off
`ModuleCamState::victim_untargetable`. Arms 4, 6 and 11 spawn their records
on the creature's plane pair (`ZENOIR_SEAT_SPAWNS`, `ZENOIR_STRIKE_SPAWNS`,
`ZENOIR_SLAM_SPAWNS`).

The green mound that rises inside the summoning beams is two of arm 4's
records, `0x801F85D4` and `0x801F8638`: textured cones (op `0x1F`'s texture
mode `4` over tpage `0x0D`) whose inner height climbs for nine frames, after
which op `0x11` ramps their `+0x7A` and the model draw's shatter gate throws
them apart in shards.

Its records call the stager `0x801F8310` (op `0x20`), which the band runs
off the calling parts (`World::run_part_stager_calls`):

| Stager arm | Caller | Seats |
|---:|---|---|
| 0 | the flash `0x801F8584`: a loop of count `0xC` calling it `9` frames apart, then once more | the red floor ring `0x801F869C` on the caller |
| 1 | `0x801F880C` (arm 6): a loop of count `5`, `0x13` frames apart | the flash `0x801F8880` on the creature's body point `+0x3C..+0x40`, then eight rays `0x801F8828` on the same point, each written as Nighto's are but with spin `(rand & 0xFF) - 0x80`, length `-0x80` and radius `rand % 0x1F + 0x20` (`0x801F83D4..0x801F84A0`) |
| 2 | the slam `0x801F8AA0` (arm 11): a loop of count `0xF` with no wait, turning `+0x26` by `0x100` between calls | two blasts `0x801F8ABC` on the caller, the second's speed `+0x98` halved (`0x801F84E0..0x801F8500`): the final explosion's fireballs |

The body point stager arm 1 reads is the creature's whole display trio `+0x3C / +0x3E /
+0x40` (`a0 = creature + 0x3C` at `0x801F83E0..0x801F83EC`): the pose centroid off the
ground pair, at the centroid's height. The port seated the flash and the rays on the
creature's live ground `x` / `z` at its seat height `0`, so they fanned out from the floor
a few hundred units off retail's point (`(256, 0, -2304)` against retail's
`(273, -316, -2488)` in a `--retail-parts` recording, whose ray spins, radii and rolls the
engine matched word for word on the rand track); on the display trio arm 7 of the `0x86`
film reads `.962` against `.822` on `--retail-steps --rand-track`. PROT 0906's arms 4 and 5
read the same point. Grade `disassembly` + `capture`.

The run over the victim slows as it goes. Arm 9's pass and every pass of arm 10 take
`(step * scalar) / 4` off the root speed of the creature record's third part entry, clip `2`
(`lw a1,0x54(v0)` off the record pointer `0x801C9358`, `sh v0,0xc(a1)` at `0x801F7870` and
`0x801F7954`), ahead of arm 10's countdown test, and arm 10's leaving pass zeroes it
(`0x801F79E4`) as it stands the creature on the victim's body pair. Run at the disc's
speed through the arm, the creature crosses `6367` units where a recording's crosses
`4940`, gaining `936, 872, 808, ..` every two passes; with the brake
(`seru_magic_ticks::zenoir_brake`) the engine's run ends on retail's `(-455, 5408)` and arm
10 reads `.965` against `.951` unbraked on `--retail-steps --rand-track`. Grade `disassembly` + `capture`.

### PROT 0909 (Viguro)

The two phases the tick does not name (`3`, `8`) are released by the module's
stager `FUN_801F7AF4`, which only the move VM's op `0x20` reaches. Arm 2
spawns record `0x801F7E18`, whose script is `WAIT 0x7F` then op `0x20` arm
`0`: the stager seats the creature at `(0, 0xC00)` facing `0x800` and steps
phase 3. Arm 7 spawns record `0x801F7F20`, which waits `0x13`, loops a
20-vsync body six times and calls arm `1`, stepping phase 8. The port queues
every op-`0x20` call a module's parts make (`CastFxState::module_stager_calls`)
and runs PROT 0909's through its stager on the module's next tick, so both
rendezvous fall where the parts' own waits put them. Arm 7's record is the charge ball,
seated on the creature's display trio (`a0 = creature + 0x3C`, `0x801F6F6C`): a
`--retail-parts` recording holds it at `(-3, -269, 386)`, the body's centre, over a seat
at `(0, 0, 492)`. On the seat anchor the ball stood off the body and showed as a glint
on one claw (`0x87`'s arms 8 and 9 `.965` / `.967` to `1.000` on retail's steps). The seating arms `2`, `3`, `4` and
`6` run on the caller's frame instead, right after the frame's part tick
(`World::seat_viguro_stager_spawns_now`), as retail's call inside the caller's step
seats them: queued to the next tick, every ring arm 12's emitter `0x801F8158` seats
stood a battle frame (one `+0xC0` step of radius) behind retail's, and arm 12 read
`.590` frame by frame (`.667` on the caller's frame; the rest is the bolts' `rand()`). So do
the two rendezvous arms, phase step and all (`World::run_viguro_rendezvous_now`). The
frame that makes arm 0's call already runs arm 4 on retail: the recorder's first row
behind it reads phase `4` and a cost of `246` hblanks, the step-`2` rung of arm 4's
[table](battle-stage-camera.md#what-the-arm-step-table-is) entry, so the next pass opens
on step `2` and sheds the creature's first spark (`0x8004A634..0x8004A884`, six words).
Queued to the module's next tick, the step stayed with arm 3, that pass ran on step `1`
and shed none, and the film's `rand()` stream parted from retail's there. The engine's
part tick runs in the frame tail, after the pass has pushed its cost, so the stepped pass
is priced again on the arm it leaves on (`World::reprice_pass_on_rendezvous`, from the
ring as it stood before the push). The `0x87` film reads `.920` against `.911`, and its
stream holds retail's words through arm 4. A host that does not
seat one of the two records (no disc, or a driver that steps the module
without the band seam) keeps that record's clock in its place
(`cast_module_camera::VIGURO_STAGER_CALLERS`, `CastFxState::module_record_clocks`):
armed on the pass whose arm spawns the record, dropped when the record is
seated as a part. A rendezvous phase with no record behind it holds, as
retail's does.

The director `cast_module_camera::viguro_direct` carries the rest: arm 4 holds
while the creature's `+0x38` is at or past `0x200`, read off the seat the stager's
arm 0 has just stood at `z = 0xC00` (an early seat idles at the caster,
which reads as arrived and cuts to the creature shot while retail's still frames the
vortex: arm 4 `.982` against `.036` frame by frame); arms 5, 7, 9 and 11 drain
the countdown; arm 12 **climbs** it by a quarter of the frame product until
it reaches `0x201`; arms 11..14 add to the yaw global every pass.

Arm 9's pass hides the creature: `+0x21C = 0xFF` **and** its colour word
`+0x04 = 0` (`0x801F6FD0..0x801F6FE4`), the pair the hosts' draw gates read,
then stores the neutral word `0x20080200` on every enemy seat with HP left
(`0x801F705C..0x801F7084`). With the flag alone the creature stayed drawn on
its arm-7 blue tint through arms 10..14, over the enemy-row shots retail
frames without it.

Stager arm 0 also zeroes the creature's colour word and gives it impact
selector `2`, which arm 1 clears (`viguro_stager`): the burning-body emitter
sheds effect-`0x10` sparks off the creature through arms 4..7, the blue crackle
round it in the close-ups. A `--retail-parts` film holds the same number of live
effect-pool children on both sides at every sampled pair (fifteen through arm 5).
They draw at 0.6 of the default size: the tick's arm 0 stores the effect pool's
sprite scale `0x600` (`0x801F6BC4..0x801F6BCC`) and arm `0xFF` restores `0xA00`
(`0x801F7908..0x801F7910`) ([effect VM](effect-vm.md#pass-2---render)). At the
default scale the port's sparks covered about three times retail's pixel area;
at the module's, the `0x87` film's arm 5 reads `.946` and arm 8 `.948`.

Stager arm 1 also spawns a held additive fade, black to `(0xC0, 0xC0, 0xFF)`
over `0x1E` frames, and parks it at `ctx[+0x102C]` (`0x801F7BFC..0x801F7C4C`):
the pale blue the screen rises to while arm 9 counts down, which arm 9's
pass kills before its own fade-out. Arm 11's pass draws one streak
(`FUN_801E1D98`, trail `5`) and seats `0x801F7FE0`, `0x801F8094` and
`0x801F8158` on the camera's focus negated back to a ground point - the
ring and the column of light; arm 12 draws sixteen streaks every pass, ahead
of its gate, about the same point (`viguro_charge_ring`: angle
`(i << 8) + (w/2 & 0xFF)`, each lane `table * (w/2 + 0x200) >> 11` off the
climbing word `w`). The pass climbs `w` by a quarter of the whole frame product first
(`0x801F73BC..0x801F73C0`) and lays the ring off the climbed word (`0x801F73CC`); the
port deals the ring on the tick that opens the pass, so it reads the word that tick
has climbed plus the rest of the pass's climb. Off the one tick's word, every
streak's anchor stood about `0.8` of a pass behind the `--ribbon-trace` recording's,
and the streaks whose chain length sits on a segment's edge drew a segment fewer or
more; with it the anchors match the recording's unit for unit, the cast's `rand()`
stream holds retail's words through arm 13, and arm 12 reads `.756` against `.672`.

**A streak is drawn as its call built it.** With the stream seated, the frame's draws
fall in retail's order: counted in LCG steps between the seed word's per-vsync samples,
the frame driver's discard and the sixteen calls come first (`253`), then two words, then
the burning bodies' twelve, on both sides; and a `--ribbon-trace` recording's seed for every
call matches the engine's deal, the three anchors whose top edge spans more than `0x40`
(`0x801E1E5C`) drawing nothing on both. The bolts still differ when the hosts
re-run each call on the drawn frame's camera and the point as it stood at the draw, a
few units off the pass's: every jitter draw is taken modulo a span read off the
projected box (`rand() % (w / 2 + 1)`, `0x801E1EA0`), so the same words would draw other
bolts. The deal keeps the packets each call built
(`BattleState::cast_ribbon_quads`, `flight_ribbon_quads`) and the hosts draw those, as
retail's frame shows the packets the call linked. Arm 12 reads `.881` against `.755`
on `--rand-track` and the film `.964` against `.935`; the same draw serves every module
ring and a landed bolt's ribbons. Grade `capture`.

**Arm 12's ground ring is retail's part for part.** The ring `0x801F7FE0` and the column
`0x801F8094` turn from red `0xCB0000FF` to green `0xCB00FF00` on their own programs, and a
`--retail-parts` recording holds the same radius, height and level channels on both sides
(inner `1024`, outer `2976`, heights `-512` / `0`, level `3808` at the green's peak). A
`--prim-calls` recording shows each drawn once a frame through the dispatcher with a
`128`-packet object, the battle VRAM's texture page `0x8A` and CLUT row `490` match the
engine's byte for byte, and both parts' model lists hold one slot. The recorded green floor
is the PCSX-Redux instrument's arithmetic, not a second layer. A RAM image of an arm-12
frame, its ordering table walked over the frame's VRAM, puts four layers on a floor pixel:
the stage floor, the ring (`0x3E`, colour `(8, 246, 8)`, ABR `3`), and the stager's held
additive fade (`0x2B`, `(0x73, 0x73, 0x9B)`, ABR `1`) over them. The recorded pixel is that sum
with the ring's modulate unsaturated, `texel * 246 / 128` quartered (`G` `27` against `27`
predicted, `31` where it saturates): that emulator clamps only the sum, where the console
clamps the foreground first ([renderer](renderer.md#psx-mode-blends-at-the-gpus-5-bit-precision)).
With the instrument blending the raw modulate, arm 12 reads `.978` against `.881` and the
`0x87` film `.986` against `.964` on `--rand-track`. Grade `capture`.

### PROT 0910 (Swordie)

<a id="prot-0910-swordie"></a>

Arm 2 seats the creature and stages clip `1` with the bump on one pass
(`sb s8,0x1DA` / `sb s8,0x1DC`, `0x801F6DB0..0x801F6DB4`, right behind the
installer); the host seats after the tick, so `World::run_cast_module_code` holds a
store made while a seat is owed or pending, as a director's is, and the seat lands it
behind the installer's resets on the same pass ([the seat pass](#the-seat-pass-ticks-the-new-node)).
Arm 3's bare clip `0` then waits for clip `1`'s natural end (the clip-gated list).
Arm 3 also stores the creature's cursor (`0x70`) and radius (`0x2A0`) on every pass
(`0x801F6EC0..0x801F6EDC`), so clip `1`'s first seven frames never show. Grade `disassembly`.

The cast opens on two **opaque** panels that cover the whole frame and fall
away along a diagonal cut. Both are drawn by the module's own builders, which
read only module words:

| Routine | Called from | What it draws |
|---|---|---|
| `FUN_801F7C18` | arms `0..=4`, every pass, held or not (`0x801F6C80`, `0x801F6C90`, `0x801F6CD4`, `0x801F6F44`, `0x801F7030`) | two `0x38` `POLY_G4` from the vertex tables `0x801F8D6C` / `0x801F8D7C` in grey ramps (`0xC0` / `0xB0` over `0x80` / `0x70`, and `0xB0` / `0xA0` over `0x70` / `0x60`), linked at entry `3` |
| `FUN_801F7DD0` | arm `3`, every pass, before the panels (`0x801F6F3C`) | the slash: below a split counter of `0xE` two `0x32` `POLY_G3` heads riding the cut at row `16 c` with two `0x3A` `POLY_G4` trailing to the top of the frame; from `0xE` two quads along the whole cut that widen with the counter. Red `(0x80, 0x40, 0x40)` on the cut, `(0x40, 8, 8)` outside, entry `2` |

Arm `0` seeds the tables with the frame's two halves cut along
`(0x80, 0)..(0xC0, 0xE0)`. The split counter `0x801F8D8C` grows by
`(rate * speed) / 4` a pass in arms `3`, `4` and `5`: arm `3` holds below
`0x40` (the streak runs down the cut), arm `4` rewrites the tables from it
(the left panel by `(-4c, 8c) .. (-2c, 2c)`, the right by `(6c, 3c) .. (4c,
2c)` per corner) and holds while it is at most `0x80`, arm `5` holds below
`0x169`. At a step of `32` that is 8, 17 and 46 passes, the measured dwell.
The streak's packets set no draw mode; retail frames show it brightening the
grey panels to near-white pink, which only `B + F` does.

Port: `seru_magic_ticks::swordie_tick` carries the counter, the tables and
the arm gates and records which builder ran on the pass
(`SwordieDraw`); `legaia_render_kernels::cast_swordie` builds the packets and
`engine-screens::screen_layers` draws them for both hosts from
`World::swordie_draw`.

Arm `2` ends the band's flash-out before the panels open: past its CD poll it
sets the done bit on the fade parked at `ctx[+0x102C]` (`0x801F6CFC..
0x801F6D14`), which is the band's own `0x34` flash-out (`sw v0,0x102C(v1)` at
`0x801E4BC0`), and spawns a short additive flash of its own, `(0xC0, 0xC0,
0xE0)` down to black over `0x10` frames (`0x801F6DD8..0x801F6E08`). The
panels therefore show grey a few frames into arm `3`, not white. Arm `2` also
seats the creature half a unit from the victim toward the caster, facing that
way (`+0x46 = h`, `+0x34 = victim.x - sin(h) / 2`, `+0x38 = victim.z -
cos(h) / 2` at `0x801F6D40..0x801F6DD4`, `h` the heading from victim to
caster turned half round).

Port: the arm gates are the ones above plus the arm-`6..0x0A` timers
(`swordie_tick`); `cast_module_camera::swordie_direct` carries arm 0's cut,
arm 2's placement, the captions of arms 4 and 5, the creature framings of
arms `5..9` and arm 10's sway ([body-paced directors](#body-paced-directors));
the presentation hook fires arm 2's kill and flash.

The settle arm `0x0A` leaves on the victim, as Gimard's does: past its countdown a dead
victim (`+0x14C == 0`) holds the arm until its defeat fade has walked the render word
`+0x04` to zero, and a living one until its committed clip `+0x1D9` is idle again
(`0x801F7B8C..0x801F7BBC`). Let through at once, a dead victim runs the arm `173` ticks on the Gobu
Gobu film where retail's runs `185`; on the fade it runs `185`,
and the Done band behind it reads `.984` against `.972`. Grade `disassembly` + `capture`.

Arm 10 makes its four slash calls ahead of its sway (`jal 0x801F81DC` at `0x801F7A08`,
then the hit count read at `0x801F7B04`), so the sway adds the yaw of the count this
pass's slashes leave. Each landing stages the victim's reaction with the bump
(`sb v0,0x1DA` / `ori 1` at `0x801F8960..0x801F8980`) and the victim's own node tick
cuts its playing flinch there, carrying the body along its facing by the flinch's
`+0x0E` pro-rated by the advanced cursor (`0x80047950..0x80047A28`): a `--watch` on Gobu
Gobu's `+0x38` reads `+23` from `0x800479CC` on each of the three cuts of arm 10. A
director that runs ahead of the body reads the count the pass before, re-arming
the landed slash's sway a pass late (`+116` units of yaw where retail turns `-228`), and
a module's stage committed at once from ahead of the seat's tick carries nothing, which
leaves the victim `69` units short by the arm's end. The port's director reads the count
this pass's slash calls leave (`World::feed_seru_cam`), and a module's reaction is staged
for the seat's own tick (`World::stage_battle_reaction_entry`). Both sides then hold the
victim's pairs and the camera to the unit through the arm: arm 10 reads `.984` against
`.911` without the two and `s88` `.987` against `.975`. Grade `disassembly` + `capture`.

The strike's after-images are a store of the module's, not the disc's. Arm 7's pass
writes the solo byte `1` into the creature record's third part entry (`lw v0,-0x6CA8(v0)`
the record `0x801C9358`, `lw v0,0x54(v0)`, `sb s8,0x87(v0)` at `0x801F7708`), clip `2`, the
strike clip arm 5 staged, over the disc's `0`. The anim tick keys the history ring on
the playing entry's byte (`0x80048044..0x80048060`: id `0x11` for a byte of exactly `1`),
so from that pass the ghost walk draws the creature: a `--ghost-trace` recording holds
seat 7 at ring depths `2` and `4` on every pass of arm 9 (`0x88`, `46` draws). Without the store
no ghost of the creature draws; with it (`SWORDIE_SOLO_FLAG`, `World::write_clip_solo_flag`)
`s88` reads `.9751` against `.9694` on `--retail-steps --rand-track` and `.9732` against `.9675`
on its own steps. From arm 10 the creature stands behind the eye, and the render
dispatcher's near reject drops its draw tick and the ghost walk inside it, so the
recording holds no ghost there although the clip, ring and rate run on
([a body behind the eye](battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348)). Grade `disassembly` + `capture`.

### PROT 0911..0913 arm holds

<a id="prot-0911-0913-arm-holds"></a>

Orb, Freed and Nova hold almost every arm on **one module countdown** (Orb
`0x801F8558`, Freed `0x801F92A8`, Nova `0x801F9124`): the arm subtracts
`rate * speed` (`lbu 0x7F` times `lbu 0x69` off `0x1F800314`), holds while
the word stays positive (`bgtz` to the busy return, the `sw` in the delay
slot), and on its pass stores or adds the next arm's span as a multiple of the
scalar. Because the drain scales with the frame step, an arm's length in
vsyncs does not depend on the cadence, so the engine, which runs the body
once a vsync, drains the scalar alone. With the scalar at `8`:

| Module | Arm: ticks |
|---|---|
| 0911 Orb | 3: 128, 4: 100, 5: 180, 9: 256, `0x0A`: 256 |
| 0912 Freed | 3: 128, 4: 64, 5: 64, 6: 64, 7: 32, 8: 32, 9: 32, `0x0A`: 148, `0x0B`: clip, `0x0C`: 16, `0x0D`: 128, `0x0E`: 64, `0x0F`: 128, `0x10`: 64, `0x11`: 64, `0x12`: 128, `0x13`: 32 + row |
| 0913 Nova | 3: 64, 4: 160, 5: 64, 6: 32, 7: 240, 9: 128, `0x0A`: 128, `0x0B`: 64, `0x0C`: 64, `0x0D`: 48, `0x0F`: 64, `0x10`: 257, `0x13`: 129, `0x14`: 128 + victim |

The holds that are not the countdown:

- **Orb arm 4** holds on the creature's own height: arm 3 seats it at
  `+0x36 = -0x320` (`0x801F70EC`), arms the clip's park (`+0x21B = 8`,
  `+0x176 = 0x80`) and stands its cursor on the park frame (`+0x68 = 0x30`
  through the anim node, `0x801F70D8..0x801F70E4`), so the orb holds its pose
  from the drop's first pass; the port walked the cursor up to the frame and
  released the park three passes late (`SeatArmWrite::cursor`), arm 4 adds `rate * speed` a pass and holds
  while it reads negative (`bltz` at `0x801F7408`), so the creature drops to
  the ground. Arm 5's pass steps it an eighth of a unit along its facing and
  lifts it to `-0x400`, then jumps to arm 9.
- **Freed arm 9** holds on the shatter word `+0x1BA`, which arm 8 already
  drained beside its countdown: `scalar << 7` less `2 * rate * speed` a pass
  over arms 8 and 9.
- **Freed arm `0x0B`** holds until the creature's clip cursor (the anim
  node's `+0x68`, a 12.4 keyframe cursor) reaches `0x49` (`slti v0,v0,0x49`
  at `0x801F785C`), then stores `scalar << 4`.
- **Nova arm `0x10`** raises the word by `(rate * speed) / 2` and holds while
  it is at most `0x400` (`slti a2,0x401` at `0x801F80A8`), lifting and
  spinning the victim on the way; arm `0x13` drains it again and holds until
  it is spent (`blez` at `0x801F82A0`) before rolling the damage.
- The settle arms (Freed `0x13`, Nova `0x14`) add the row or victim poll to
  the gated drain.

Retail's measured dwell runs longer than these on the arms that draw the
heavy effects (Swordie's wind-up 347 vsyncs for 64 passes, Freed's shatter
arms three times their pass count): the frame step stays at `4` while a frame
takes longer, so the drain per pass undercounts the vsyncs. The port matches
the pass count. The overrun is the emulated frame cost, which no game state
the engine carries decides; the cast-sequence oracle measures retail on its
[game clock](../tooling/cast-sequence-oracle.md#the-game-clock) so the overrun
does not score as engine error.

Port: `seru_magic_ticks::{orb_tick, freed_tick, nova_tick}`. Each of 0910..0913
has a `ModuleProfile::body_paced` profile, so `0x36` holds on the body and the
creature walks nowhere the module does not move it (the stager's generic walk
otherwise drove Swordie's root-motion clip off the stage and parked the band
in phase `0xFF`). Nova's victim lift, spin and landing and its handle writes
are ported beside the tick
([module stagers and spawn reports](#module-stagers-and-spawn-reports)). The
camera arms are the [body-paced directors](#body-paced-directors).

### Body-paced directors

<a id="body-paced-directors"></a>

PROT 0910..0913's tick bodies are ported and hold their own arms, so their
directors (`cast_module_camera::{swordie,orb,freed,nova}_direct`) run before
the body, never hold, and see only the phase the body is about to run. What a
retail arm does on **every** pass (drifts into the camera globals ahead of the
gate, a shot re-armed before the gate) runs on every tick the body spends in
the arm. What it does on its **pass** - the `FUN_801D829C` call after the gate,
a caption, its spawn calls - comes on that same pass, and the walker steps the
new shot on it: the host calls the director a second time behind a body that
has just let its arm through (`ModuleCamState::body_pass_now`,
`World::body_paced_pass_now`), for the passed arm's pass alone. The clock lives
in the director's countdown word: `(phase + 1) << 16 | ticks in the arm`, its
low half `0xFFFF` while the new arm's first own tick is still to come. A drift
`P` below is the frame product `scalar * delta`, per engine tick the scalar
alone.

The arm's drift ahead of its gate is in the globals before the pass builds its
shot, so the host drifts first on that tick, and a yaw the pass stores straight
(Nova's arms 3 and 4) replaces the drift's yaw. A pass that seats the creature
(Orb's arm 3, behind the installer `FUN_801F19EC` at `0x801F70B0`) frames it
where the installer and the seat arm stand it, before the host has seated it
(`World::predicted_summon_seat`, the seat `World::seat_summon_actor` then
makes): retail's installer runs inside the module call, ahead of the pass's
shot, and the `0x89` recording's camera leaves pitch `3776` on arm 4's first
row. Left to the next arm's first tick, Orb's arm-3 pull ran a pass behind
retail's for the whole of arm 4 (`.943`, `.986` on the pass). A pass the
second call does not make (no victim latched yet, or a seat owed to a later
arm) falls to the next arm's first tick, which carries both the passed arm's
shot and the new arm's first drift,
armed shot first (`ArmDirection::drift_after_shot`). Drifted first there, Freed's arm-16 yaw drift
(`+2P` a pass) enters the arm-15 shot's start (yaw `0x810` onto `0x800`): the
shot walks the yaw back and then holds it on its endpoint until it lands.

Made on the next arm's first tick, every pass shot of the four casts steps a
pass behind retail's for its whole length: on the `0x88` film's camera channel
Swordie's arm-6 and arm-8 pulls read retail's previous row on every pass of
arms 7 and 9, Nova's arm-4 and arm-5 pulls on `0x8B` the same. On
`party_basic_attack_vs_gobu_gobu` (plain seat):

| Film | On the next arm's first tick | On the pass |
|---|---|---|
| `0x88` Swordie | `.925` | `.965` |
| `0x89` Orb | `.953` | `.964` |
| `0x8A` Freed | `.946` | `.988` |
| `0x8B` Nova | `.925` | `.962` |

Orb's arm-5 pass steps and lifts the creature in the pass that cuts to it
(`0x801F75E4..0x801F7634`); the seat lands before the second call, so the cut
frames the lifted creature (arm 9 `.943`, against `.893` without the lift in the cut's pass). Grade `disassembly` +
`capture`.

Three inputs come from the host beside the seats
(`World::feed_seru_cam`): the live yaw `0x8007B792`, for an arm that re-arms
a shot on the yaw it drifts or stores a yaw straight into the global;
`FUN_801DCEAC(caster[+0x1DD])` over the cast's own target code; and PROT
0910's module words (hit counter `0x801F8DAC`, fourth-slash progress
`0x801F8DA8`).

**PROT 0911 (Orb)**, `f` the creature's heading:

| Arm | When | Camera |
|---|---|---|
| 0 | pass | cut: pitch `-0x140`, yaw `0x800 - caster[+0x46]`, TR `(0, 0xC00, 0xC00)` on the caster (`0x801F6B74`) |
| 3 | pass | pitch `0x40`, yaw `0x800 - f`, TR `(0, 0x300, 0x800)` on the creature, `0x80` frames (`0x801F7130`) |
| 4, 5 | pass | the spell name, then the attack name and a cut: yaw `0x800 - f`, TR `(0, 0x1400, 0x400)` (`0x801F7634`) |
| 9 | every pass / pass | TR z `+= 2P`; cut: pitch `0x80`, yaw `0x600 - f`, TR z the group's extent, focus its centroid (`0x801F7890`) |
| 10 | every pass | yaw `+= 4 * delta`, then pitch `0x80` on the live yaw, TR z six extents, `0x80` frames (`0x801F7EF4..0x801F7F6C`) |

**PROT 0912 (Freed)**: arm 2 stores the creature's heading `0`
(`0x801F6C54`) and nothing turns it after.

| Arm | When | Camera |
|---|---|---|
| 0 | pass | cut: pitch `0x40`, TR `(0, 0x800, 0x1000)` on the caster |
| 2, 3, 4 | pass | on the creature: TR `(0, 0x600, 0x1200)` over `0x80`, TR `(0, 0x800, 0x800)` over `0x40`, cut pitch `-0x40` |
| 5..8 | every pass | yaw `+= P`; TR z `+= 2P` (5, 6), `+= 8P` with TR y `-= P` (7), `-= 4P` (8) |
| 8, 10 | pass | spell name; pitch `0x40`, yaw `0x840`, TR `(0x100, 0x300, 0xA00)` over `0x30` - attack name; cut pitch `0x100`, yaw `0x980`, TR `(0, 0x300, 0x800)` |
| 11 | pass | cut: yaw `0x800`, TR `(0x140, 0x600, 0x600)` |
| 13 | every pass / pass | TR y `+= 4P` up to `0xC00`; cut pitch `-0x200`, yaw `0xA00`, TR `(0x200, 0x800, 0x100)` |
| 14, 15 | every pass / pass | TR y `+= 2P`, cut yaw `0x800`, TR `(0, 0x2000, 0x600)` on the origin - TR z `-= P / 2`, pitch `0x180`, TR `(0, 0, 0x1000)` over `0x40` |
| 16..19 | every pass | yaw `+= 2P` (16, 17), TR z `+= 4P` and pitch `-= P / 2` (17), TR z `+= 4P` and pitch `+= P / 4` (18), TR z `-= P` (19) |

Arm `0x0B` (the creature's clip cursor) and arm `0x13` (the enemy row idle)
are the body's waits, not camera waits: their length follows the creature's
and the monsters' animation rates.

**PROT 0913 (Nova)**, `f` the creature's heading, `v` the victim, `d` the
depth `ctx[+0x6D0]`:

| Arm | When | Camera |
|---|---|---|
| 0 | pass | cut: pitch `0x400`, yaw `0x900 - caster[+0x46]`, TR `(0, 0, 0x400)` on the caster |
| 1, 2 | every pass | TR z `+= P / 4` |
| 2 | pass | pitch `0x80`, yaw `0x900 - f`, TR `(0, 0x300, 0x800)` on the creature over `0x40` |
| 3 | every pass / pass | yaw `+= 8P`, one whole turn over the arm; yaw global `= 0x900 - f` |
| 4 | every pass / pass | TR z and yaw `+= P / 4`; yaw global `= 0xA40 - f`, then pitch `-0x100`, yaw `0x940 - f`, TR `(0, 0x600, 0x400)` over `0x40` |
| 5..9 | pass | on the creature: `(0, 0x900, (0, 0x800, 0x800), 0x20)`, spell name and `(-0x80, 0x900, (0, 0x400, 0x800), 0x20)`, attack name and `(-0x80, 0x700, (0, 0x400, 0x600), 1)`, `(-0x40, 0x780, (0, 0x600, 0x400), 0x80)`, `(0x40, 0x800, (0, 0x600, 0x800), 0x80)` as (pitch, yaw `- f`, TR, frames) |
| 11 | every pass | TR y `+= 4P`, TR z `+= 2P`, pitch `-= P / 4` |
| 12, 13 | pass / every pass | pitch `-0x200`, yaw `0x800 - f`, TR `(0, 0x1000, 0x200)` on the creature over `0x10` |
| 13 | pass | the globals stored straight (`0x801F7B10..0x801F7B5C`): pitch `-0x200`, yaw `0x800 - v[+0x46]`, TR y `0x1000`, scaled TR z `0x200`, focus the victim; the creature hidden (`+0x04 = 0`, `+0x21C = 0xFF`); `d` re-run through the target-size framing `FUN_801F0348` (`jal` at `0x801F7B6C`) |
| 14, 15 | pass | on the victim: pitch `0x40`, TR `(0, 0x600, d)` over `0x40`; pitch `-0x300`, TR `(0, d / 2, -d / 2)` over `0x100`; yaw `0x800 - v[+0x46]` |
| 16 | every pass | yaw `+= sin(W / 2) / 2`, `W` the climbing countdown - a fixed step a pass, so two engine ticks take half each |
| 17, 18 | pass | on the victim: cut pitch `-0x300`, yaw `-v[+0x46]`, TR `(0, 4d, 0)`; pitch `0x40`, yaw `0x800 - v[+0x46]`, TR `(0, 0x600, d)` over `0x80` |
| 20 | every pass | `FUN_801D5854(caster, 8)` |

Arm `0x13`'s landing pass takes the victim off arm `0x0F`'s red: `sb zero,0x21c(s2)`
at `0x801F83B8`, ahead of the `+0x16E & 4` guard and the roll. The tint then eases
home through the knockdown, and the body lies in its own colours when the defeat
fade takes it. With the arm left raised the victim lay solid red, the dead-idle
fallback (which wants arm `0`) never put it into the fade, and arm `0x14`'s poll of a
dead victim's colour held `56` ticks past retail's (`0x8B`'s arm `0x14` `.969` to `.991`
on retail's steps, `194` ticks to retail's `138`). Grade `disassembly` + `capture`.

Arm 16 turns the victim by `sin(W) / 2` a pass and lifts it `-sin(W) * d >> 14`
(`nova_motion`), so the shots of arms 14..18 and the lift all scale with the
`d` arm 13 framed: Gobu Gobu frames at the `0x0C00` floor. Left on the summon
route's `0x600`, the victim climbed half as high under a camera at half the
distance, and the shot filled with it. Arm 13's hide is the colour word as
well as the byte ([renderer](battle-actor-rendering.md)): with the byte alone
the creature stood in front of arm 15's pulled-back camera.

The turn and arm 16's camera yaw `+= sin(W / 2) / 2` are each a fixed step a
**pass** (`0x801F8000..0x801F8038`, `0x801F8068..0x801F80A4`), taken at the
countdown the pass climbs to, and so is arm `0x13`'s `0x600` landing spin:
none scales with the frame step. Both sit ahead of the arm's gate (`slti 0x401` at
`0x801F80A8`), so the pass that leaves arm 16 turns the victim too, by close to
half a turn at the top of the climb; skipped there, the victim stands a half turn
off retail's from arm 17 on, and the framings of arms 18..20 that read its heading
look at its back (arm `0x14` `.966` against `.899` skipped). The yaw add is a step a pass as well, so the rest of the
passing pass repeats none of it (`ArmDirection::rest_drift`); repeated over that pass's
second tick it lands twice, and arm 17 opens `1457` yaw units past the recording's.
Arm 13's straight stores (`0x801F7B10..0x801F7B5C`, TR z `0x200` into `0x800840C0`) meet
the arm's every-pass pull (pitch `-0x200`, TR `(0, 0x1000, 0x200)` over `0x10` frames)
still walking, and the walker `FUN_8002149C` steps the stored globals on the same frame.
A translation lane lands on its endpoint once at or past it, so TR z goes back to the
pull's `819`, which the recording reads from arm 14's first row (a stored `0x200` read
`512` and opened arm 15's pull `287` short). An angle lane counts down its own arc
instead (`0x800214C0..0x80021534`): re-armed `8` short of `-0x200`, the pitch steps one
more increment past the store, and arm 14's shot opens from `3580`. Its ceiling increment
over `0x40` frames is `10` a vsync from there. Cut onto `3584`, the port's came out `9`
and arm 15 trailed the recording's pitch by up to `44` units (`.960` on retail's steps;
stored under the running pull, `ArmDirection::globals_store`, `1.000`). With both, the
`0x8B` film's camera matches the recording's from arm 13 through arm 20. Retail's arm 16 runs 85 passes over its 260
game ticks on Gobu Gobu (steps `4`, `3`, then `2`), so the port lands each on
the tick that opens a battle frame (`ModuleCamState::opens_pass`, the body's
countdown fed through `module_words`) rather than spreading a step-`2`
pass's turn over every tick. On retail's frame steps the camera's 83 yaw adds
match the recording's one for one and end on its `2587` (`1506` spread per tick). Grade `disassembly` + `capture`.

The sixteen whirlwind rings draw on the game's one `rand()` stream. Arm 13's pass
gives each its yaw `rand() % 0xFFF` as it seats it (`0x801F7BBC..0x801F7C5C`), and
arms 14, 15 and 16 each run the same loop over the sixteen handles at `0x801F9134`
on every pass, ahead of the arm's countdown: `x = v.x + rand() % 63 - 0x20`, then
`z` the same, ring by ring (`0x801F7C80`, `0x801F7D8C`, `0x801F7F48`). That is
`32` words a pass, which the recording's per-frame seed words hold and which the port
drew in arm 16 only, off a private seed. On the world stream
(`World::nova_victim_motion`, the stores held until the director seats the rings)
every pass of arms 13..17 draws retail's count on the rand track, and arm 16 reads
`.785` against `.729`. Grade `disassembly` + `capture`.

Each yaw lands before the ring's program has turned it, and the program's spin
(`+0x26` by `128` a vsync) adds to it from the ring's first tick. The port seats the
ring after the pass, so its program has turned it once from `0` when the held store
lands: a plain store drops that first pass's turn and stands every ring `512` behind
retail's through arms 14..16 (a `--retail-parts` recording of `s8B` against
`LEGAIA_DIAG_CAST_PARTS`, every `0x801F8DC0` ring). The held store adds. `s8B` reads
`.992` (`.969` on a plain store), arm 16 `.995` (`.836`). Grade `capture`.

### The shatter effect on monsters

The actor word `+0x1BA` reaches the draw as the node's `+0x7A`, where a
non-zero value breaks the body into flying triangles
([`renderer.md`](renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)).
Eight cast modules write it. Six (Gimard `0x801F76C4`, Aluru `0x801F7138`,
Gola Gola `0x801F792C`, Spikefish `0x801F7358`, Swordie `0x801F6E28`, Freed
`0x801F74EC`) write their own creature in seat 7 (`0x801C9370 + 0x1C`). Two
write monsters:

| Module | Loop | Which monsters | Gate |
|---|---|---|---|
| 0908 Zenoir | phase `0xC`, `0x801F81C8..0x801F8264`, after the damage of phase 8 (`FUN_801DD0AC` at `0x801F76CC`) | seats 3..6 with `+0x14C == 0` and `+0x04 != 0`: the ones the blast killed | skipped when `ctx[+0x287]` and record `+0x20` are both set, or when the formation's first id is `0x4D`, `0xAD` or `0xAE` (the Berserkers) |
| 0931 Jedo | phase `0x1E` (jump-table word 30), `0x801F86E0..0x801F874C`, ahead of the kill store at `0x801F8814` | seats 3..6 with `+0x14C != 0`: every living monster, which the module then kills | the whole loop is skipped when `ctx[+0x287]` is set |

Each pass adds a step: `[0x1F800393] * [0x1F80037D]` for Zenoir, 32 per tick
in the capture; `[0x1F800393] << 2` for Jedo (`lbu v0,0x7f(a2)` off
`0x1F800314` is the frame byte, not the rate scalar). Zenoir's record test
reads the **latched victim's** record for every seat: the pointer `t5` is set
from the victim seat `s3` before the loop (`0x801F813C`) and never stepped.
The arm runs until the countdown its finisher arm seeds,
`ctx[+0x6D8] = scalar * 192` (`0x801F7BBC..0x801F7BD0`), drains negative, and
a seat stops growing once its `+0x04` colour word, which the defeat fade
drains, reaches zero - near `+0x1BA = 1000` in the capture. Nothing in either
module clears the word. A battle node's `+0x6D` reads `0xFF` in the capture,
whose row reads zero, so the default shatter (spin and outward push) is what
shows.

The summon writers, on seat 7:

| Module | Sites | What |
|---|---|---|
| 0903 Gimard | settle arm 12, `0x801F76A4..0x801F76C4` | `+= 2 * frame * scalar` on every pass, past the countdown's jump-in: the creature dissolves |
| 0910 Swordie | arms 2 and 3, `0x801F6E28` / `0x801F6E8C` | `= 0`: the creature appears whole |
| 0912 Freed | arm 7 `0x801F74EC`; arms 8 and 9 `0x801F75B8..0x801F75D4`, `0x801F7720..0x801F7744` | `= scalar << 7` as it hides the creature, then `-= 2 * frame * scalar` a pass until it reads non-positive, then `= 0`: the creature re-forms |
| 0914 Gola Gola | `0x801F790C..0x801F792C` | a ramp clamped at `0x7530` |
| 0916 Aluru | arm 4 `0x801F7138` `= 0x800`; drains `0x801F727C` (to `0x400`) and `0x801F7338` (to `0`) | assembles the creature white on deformation row 1 ([below](#prot-0916-aluru)); the kill path's `0x801F81AC` writes the **victim** (`s3`), not seat 7 |
| 0925 Spikefish | arm 8, `0x801F7348..0x801F7358` | `+= frame << 3` a pass |

The **Jette hook** at the tail of `FUN_8004CE2C`'s pass 2
(`0x8004D330..0x8004D438`) is the one writer outside the cast band. When the
first formation cell is Jette (`0xAA`), the acting actor targets a monster
seat and the action SM sits in `0x1E..0x20`, a target playing clip `2` takes
row `2` of `0x8007BE60` (offset zero, flags `6`: shrink, no push) and
`+0x1BA = cursor * 18` up to its node cursor `0xE0`, `0x1F80 - cursor * 18`
after; any other clip clears `+0x6D` and `+0x1BA`. Outside those states the
pair is cleared once the target's clip is back to `0`, unless the SM sits in
`0x32..0x3B`. Jette's dodge shrinks to nothing and grows back.

**Why scripted bosses are left out.** A monster killed in a random fight fades
to black and stops being drawn (the tint SM's arm 2, `+0x21C = 2`), so its
shatter plays out during the fade. A lone monster in a scripted fight does not
fade away: the draw tick `FUN_800480D8` stamps its colour word to `0x808080`
and keeps drawing it when `ctx[+0x287] != 0`, `0x8007BD0D == 0` and
`+0x21C == 2` (`0x800481D4..0x8004823C`, `0x80048278..0x800482DC`). A
shattered boss would stay on stage in pieces until the battle ends. Jedo
avoids that by skipping every scripted fight; Zenoir uses record `+0x20` as a
stand-in for "boss" and adds the three Berserker ids, which are lone scripted
monsters whose byte is `0`.

The stand-in leaves two lone scripted fights uncovered: the Golem (id 128,
`rikuroa` / `rikuroa2`) and the lone Puera (id 156, `taiku` row 8). Both have
record `+0x20 = 0` and are not on the list. (The tutorial Piuras, ids 19 and
20, also qualify but Zenoir cannot be cast there.)

`capture`: on forced formations with an injected cast, a scripted lone Golem
shatters and its node colour reads `0x00808080` from the first shattered frame
until the victory camera, while an unscripted one fades to black with its
shards; a scripted Berserker reaches the list test every tick and is never
written. The write-up is
[`glitches/status-and-damage.md`](../reference/glitches/status-and-damage.md#zenoir-leaves-a-lone-golem-in-pieces).

### Instant kills: records and result lines

<a id="instant-kills-records-and-result-lines"></a>

Five modules can kill without a damage roll, and each adds one to the
caster's Monsters Defeated word (record `+0x9C`, the record picked by
`0x8007BD10[ctx[+0x13]]`; [save-record.md](../formats/save-record.md#the-battle-records-words))
itself. A sweep of the 64 images for `sw` with offset `0x664` finds these
five and no others.

| Module | Store | When |
|---|---|---|
| 0907 Nighto | `0x801F6F18` | arm 0, the kill leg ([above](#prot-0907-nighto)) |
| 0916 Aluru | `0x801F7E58` | arm `0x11`'s kill pass |
| 0918 Kemaro | `0x801F881C` | arm `0x12`, when the roll reaches the victim's HP (`sltu` at `0x801F87C8`), before the clamp |
| 0924 Ultimate Rave | `0x801F758C` | arm 9's pass on the kill path (head-table word 9, `0x801F7480`) |
| 0931 Jedo | `0x801F8658` | arm 29's pass off a scripted fight, once per monster seat with HP (`0x801F8558..0x801F8658`) |

The other credit site is the monster death arm of `FUN_8004AD80`
(`0x8004B184..0x8004B1F4`), which needs the victim to finish a tag-4 entry on
zero HP. Four of the five never stage one: Nighto and Aluru put the victim
into the defeat fade or hide it, Kemaro puts it back on idle, Jedo fades the
row. So each of their kills counts once. Ultimate Rave's arm 10 does stage the
knockdown (`+0x1DA = +0x1F1`, `+0x1DC += 1` at `0x801F76A4..0x801F76B0`) on
zero HP, so its kill also reaches the death arm and counts twice (`inference`
from the disassembly; no capture of the one-in-128 kill).

Two of them compose a result line at run time and raise it on the message
bar (element `0x5B`, [battle-hud.md](battle-hud.md#the-bottom-message-bar-record-0x5b)):
the victim's name copied into a module buffer (`FUN_8003CA78`) with the
module's tail appended (`FUN_8003CAC4`). The same sweep for `FUN_8003CAC4`
calls finds these two besides PROT 0941's and 0954's.

| Module | Composed | Raised |
|---|---|---|
| 0907 Nighto | arm 0, by outcome ([above](#prot-0907-nighto)) | arm 13's pass, every outcome (`0x801F7DDC`) |
| 0916 Aluru | arm `0x11`'s kill pass, tail `0x801F8FEC` | arm `0x13`'s last pass on the kill path (`0x801F87BC`) |

Port: `World::apply_cast_kill_results` on each module pass (Kemaro's credit
rides its fold, `World::fold_cast`); the line goes up through
`World::raise_composed_message_bar`, which reads the tail off the resident
image and leaves the name to the HUD, so it carries the twin letter the
plaques print. Test: `world::tests::cast_band::kill_records`.

### PROT 0916 (Aluru)

<a id="prot-0916-aluru"></a>

The blast lands as a horizontal beam of light: four full-width `0x3B`
`POLY_G4` drawn inline by the tick (`0x801F7E74..0x801F8548`), a white core
line at `y = 0x70` with a green-tinted band above and below it and a yellow
one either side, all four under ABR 1 (a `SetDrawMode` of tpage `0x3F`
linked after them at the same entry, the framing depth `ctx[+0x6D0] >> 3`).
Arm `0x11` draws them once at rest on the pass its `ctx[+0x6D8]` drain runs
out; arms `0x12` and `0x13` grow that word by `rate * speed` a pass and draw
them every pass spread by `(i16)ctx[+0x6D8] / 24` rows, until it passes
`192 * speed` (`capture`: arm `0x12` 35 vsyncs, `0x13` 160).
The entry puts the victim in front of the light: it stands nearer than the framing
depth and draws after the bands, a dark figure in the glow. The port tests the bands at
that entry's depth (`cast_aluru::aluru_band_prims_linked`); drawn over the finished
scene they washed the victim out (arm `0x12` `.972`, arm `0x13` `.969` on the `0x8E`
film).

Arm `0` draws the module's verdict into `0x801F9010` (`0` kills): `rand() %
(0x11 - level) < 8` kills, where `level` is the caster's level for the spell;
a scripted fight (`ctx[+0x287]`) against a record with `+0x20` set skips the
draw and never kills, unless the victim carries `+0x16E` bit `4`. A kill
trains the spell on the same pass: the arm adds `0xC` to the caster's XP word
for the cast spell (`+0x5D0` off `0x80084140`, `0x801F6E7C..0x801F6E88`; the
slot the `+0x13D` search found, `0x20` when it found none) unless the
special-battle word `_DAT_8007BAC0` is up. The kill waives the fold, so this is
the cast's whole gain, and on an unlearned spell it is what the level check at
`0x36` levels on, raising the "magic level increased" banner. The kill
path zeroes the victim's HP on arm `0x11`'s pass (`0x801F7E14`), breaks it up
through arm `0x13` (`+0x1BA += 2 * frame * scalar` on the victim,
`0x801F81AC`) and stores `0xFF` as that arm ends, raising banner element
`0x5B` (`FUN_801D8DE8(0x5B, 0)` at `0x801F87BC`, `ctx[+0x18] = 0x5B`). Its
line is composed on arm `0x11`'s kill pass: the victim's name `+0x1BC` and the
overlay string at `0x801F8FEC` into `0x801F9014` (`FUN_8003CA78` /
`FUN_8003CAC4` at `0x801F7E54` / `0x801F7E64`), with `0x800774AC` pointed at
it, which is the "has been annihilated" window a retail Done band shows under
the magic-level banner; the same pass adds one to the caster's record `+0x9C`
(`0x801F7E48..0x801F7E58`). Both are ported
([instant kills](#instant-kills-records-and-result-lines)). The damage path rolls `FUN_801DD0AC(0x12, 7, victim)` as arm `0x12`
leaves for `0x13` (`0x801F85A8`), steps on to arm `0x14` and stores `0xFF`
once the victim has settled.

**Arm 14 backs the creature off.** The arm's pass writes `-16` straight into the
creature's running clip entry (`lw v0,-0x6CA8(v0)` / `lw v1,0x50(v0)` / `sh
v0,0xc(v1)` at `0x801F7994..0x801F79A8`), beside its fade spawn and the `scalar * 55`
countdown; the disc's speed is `0`. A negative root speed steps every pass with no
range test (`bltz` at `0x80047D3C`), so from arm 15 on the creature walks back along
its facing. A `--watch` of its `+0x38` on the `0x8E` film reads only the anim tick's
root-motion store (`0x80047DC0`), `-24` a step-`3` pass, `z` `-2307` to `-3075` over
arms 15..18. `World::apply_aluru_seat_writes` makes the store. Grade `disassembly` +
`capture`.

Port: `cast_module_camera::aluru_direct` carries the whole chain
(`ModuleProfile::director_body`, hit arm `0x12`): the gates on the band word,
every shot and the arms 5 / 6 yaw drift, the captions, the spawn calls of arms
3, 4, 9 and 14, the creature's assembly (`+0x1BA` stored `0x800` on arm 4,
drained to `0x400` and `0`) and the band spread. `World::draw_aluru_verdict`
draws the verdict once per cast on the world's `rand()` stream (the Nighto
skip rule), `World::apply_summon_body_writes` makes the kill path's HP and
colour-word stores and waives the fold, and `World::aluru_band_draw` hands
the spread to `legaia_render_kernels::cast_aluru` in both hosts' screen
layers.

**Arm 4 holds the band in `0x35`.** Arm 3's countdown is the band word itself: the pass
that hears the drive idle stores `ctx[+0x6D8] = scalar * 20` (`0x801F703C`), and arm 4
drains it by `step * scalar` (`0x801F7058..0x801F7064`) on top of the action SM's own
`step` a pass. `0x35` re-reads the word after the stager call and leaves only once it is
negative, so retail runs arms 3 and 4 in `0x35` and enters `0x36` on the pass arm 5
opens (`160`, `133`, .. `25`, then `-2` at step `3` on the `0x8E` film). With
the countdown on the director alone, the SM's word stands at `0` from arm 3 on and the
band leaves for `0x36` on arm 4's first pass, which also puts arm 4 under another key than
the recording's: on the recording's own steps it runs a vsync a pass where retail runs
step `3`, and its white flare (`0x801F8B3C`) stops at level `4096` where retail's last
pass lands `4864` and draws on. PROT 0916 shares the word
(`BAND_WORD_MODULES`, [the band word](#summon-band-camera)), and arm 5 reads `.979` against
`.662` on the director's countdown on `--retail-steps --rand-track`, the film `.978` against `.930` (plain `.965` against
`.942`). Grade `disassembly` + `capture`.

The wash over the blast is a held fade arm 15 parks at `ctx[+0x102C]`
(`0x801F7BC4..0x801F7C24`). Arms `0x12` and `0x13` share their tail, and its end sits
behind `word > 3 * scalar << 6` (`slt` at `0x801F86AC`): the kill of the parked fade
and the `0x1E`-frame white fall that replaces it run only on arm `0x13`'s last pass.
Arm 15's pass also ends the three arm-14 records through their handles
(`0x801F7B24..0x801F7B64`) and hides the creature. Arm `0x11`'s pass puts the victim on
rate `1` and the flat `0xC8` tint (the grey silhouette), turned to the creature's facing
plus `0x800`, and arms `0x12` / `0x13` hold that while its clip is `0`; the damage path
leaves it on rate `2`, impact `2`, `+0x21C = 0` beside its roll, and arm `0xFF` hides
the victim (`World::apply_aluru_seat_writes`). The victim the summon band hid comes back
before that: arm 4's pass drops its `+0x21C` (`sb zero,0x21c(s3)` at `0x801F71E0`, `s3`
the caster's `+0x1DD` seat) and arm 7's pass stores the neutral word
(`0x801F74C0..0x801F74D0`), so the far shots of arms 13 and 14 hold it in frame.

**The assembly.** Arm 4's pass seats the creature (`jal 0x801F19EC` at
`0x801F7074`) and then dresses it: colour word `+0x04 = 0x3FFFFFFF`, blend
`+0x0C = 0x1000` and `+0x21C = 0xFF` (`0x801F70AC..0x801F7134`), so every lane
stands at `0x3FF` and the tint pass draws the shards white, and its node's
deformation byte `+0x6D = 1` (`sb t3,0x6d(v0)` at `0x801F71B8`, `t3` the `1`
the prologue spills to `sp+0x3C`). The same pass writes that row of the table
`0x8007BE60` (`0x801F71BC..0x801F71D8`): offset `(0, 0, 0)`, `+6 = -0x800`,
flags `0xC`, the view-Y sweep with shrink PROT 0912 re-forms Freed under, its
front starting twice as far down
([renderer](renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)). As
`+0x1BA` drains through arms 5 and 6 the creature comes together from the floor
up instead of spinning in from every side, and arm 6's exit drops `+0x21C`
(`sb zero,0x21c(s2)` at `0x801F7430`), which hands the white word back to the
tint ease. The engine's host seats the creature's mesh when it has bound it,
which can be after arm 4's pass, so the port lands the stores on the first pass
of arms 4..6 the seat exists on (`World::apply_aluru_seat_writes`); ahead of
the seat the installer's reset would undo them. Measured on
`party_basic_attack_vs_gobu_gobu` `0x8E`: arms 5 and 6 read `.684` / `.682`
with the default row (the shards strewn over the screen) and `.701` / `.731`
with row 1. The white past the colour word's doubling is the creature's own
palette: arm 4's four spawn records (`0x801F8F4C..0x801F8FC4`) are mode-3 CLUT
cyclers over `(0..0x50, 486)` with saturation `-181` and value `+181` (retail
`parts.csv`), and a retail RAM / VRAM read on arm 5 holds that row near white
(`(208..248)` grey ramps where arm 6's end reads `(104..152)`). Row `486` is
the creature's because the seat installer always uploads its pool into battle
texture slot 2 (`li a3,0x2` in `jal 0x80055468`'s delay slot, `0x801F1D14`;
[summon-readef](../formats/summon-readef.md#actor-record-slot-last-streamed-slot-of-a-group)).
The port seated the creature in the first slot past the monsters', so the
cyclers whitened an empty row; seated in slot 2, arms 5 and 6 read `.753` /
`.811`.

The kill path's arm `0x11` pass rewrites that row as offset `(0, 0, -0x200)`
with the same front and flags and points the victim's node at it
(`0x801F7DD8..0x801F7E0C`), so the victim arm `0x13` breaks up comes apart from
the floor up as well.

Not carried: the kill tallies in the character record and banner `0x5B`; the arm `0x14` framing focuses the
victim's seat rather than its `+0x3C` / `+0x40` pair; arm `0xFF`'s hide on a living
victim, whose way back is not read.

### PROT 0920 (Slippery)

<a id="prot-0920-slippery"></a>

Deadly Rain is the module's per-frame routine `0x801F7B88`
([above](#scus-calls-into-slot-b-at-one-va-prot-0920)) plus the tick that
sets its words. The tick's arms are countdown gates on `0x801F8440` (drained
`rate * speed` a pass) with camera writes; arm `0` sets the colour word
`0x801F8444 = 0x808080` and frees the `0x400` records, arm `5`'s exit seeds
the budget `_DAT_8007BDC0 = 0x204`, arm `6` drains it by `2 * rate` a pass
(`0x801F70CC`) and pins it at `4` on its exit, arm `9` steps the colour
towards red once a vsync and pins `0xFF4040` on its exit, where the damage
lands on every living monster, and the `0xFF` arm clears the budget.

On each call the routine:

1. gives every free record a `rand()` whose remainder by the budget must be
   zero to seed it - `x`, `z` in `0x600 - rand() % 0xC00`, `y` in
   `-0x400 - rand() % 0x400`, length `0x100 + rand() % 0x80` - so the budget
   is the spawn odds, `1` in `0x204` falling to `1` in `4`;
2. drifts every live record against the creature's facing by
   `(trig * 4 rate) >> 12` and drops it `rate << 6`;
3. frees a record whose `y` turns positive and, while fewer than `16` have
   this call, projects it on the ground and spawns a splash from the module
   record `0x801F81F0` where `IR3 > 0x100` and its `SX` or `SY` is on screen;
4. draws every other record as an additive `0x53` `LINE_G2` from its
   projection to the projection of the point `2 len / 3` higher and upwind,
   the head in the colour word scaled by `0x100 - min(IR3 + IR3', 0x8000) /
   128`, the tail black, linked at its depth with a `SetDrawMode` of ABR 1.

The `RTPS` calls run on the GTE state the battle draw tick leaves: the
camera rotation scaled by the battle world scale `4` and
`TR = tr + (R * stored_focus) >> 12` (`capture`: the control registers at
the routine's entry reproduce exactly).

Port: `cast_module_camera::slippery_direct` carries the whole phase chain
(`ModuleProfile::director_body`), so the band lasts as long as retail's and
the outcome lands at arm `9`'s exit; `CastFxState::slippery_rain_words` writes the
budget and colour words around it; `World::step_module_rain` makes the call
once a battle frame through `legaia_render_kernels::cast_rain` on the world's
`rand()` stream, at that frame's step; both hosts draw `World::module_rain_lines` through
`engine-screens`. The call is the draw tick's, latched once a frame by `ctx[+0x272]`
(`0x80048104..0x800481B0`), and its rate is the step: the arm runs at step `4`, so a
call per vsync at rate `1` fell each drop a quarter as far and rolled its spawns four
times as often, and the storm stood about four times as dense as retail's. On retail's
cadence a module pass is `step` one-vsync ticks, and the call is the last one's: the draw
tick runs behind the module's whole pass, so the routine reads the budget the pass left
(arm 6's `2 * step` drain is the spawn odds) and the pass that seeds it already rains. A
`0x92` recording draws `1033` words on the frame that leaves arm 5 and `1031`, `1025`,
`1024` on the next three, one roll a free record and four words a seeded drop; called on
every tick the port drew about `4100`. With the one call the plain film holds retail's
words through arm 9 (`.9964` for `.9859`, arm 6 `1.000` for `.957`). Grade `capture`. Arm `3`'s exit
prints the spell name at the label's place and arm `5`'s exit the attack name over it
(`0x801F6E08..0x801F6E94`, `0x801F6F70..0x801F6FC0`). Arm `8`'s exit frames the cast's target off the creature's
target byte `+0x1DD` (the caster's, copied by the installer at
`0x801F1D98..0x801F1DB8`): Slippery's own group code frames the monster row's
centre through `FUN_801DCEAC` with its extent doubled into TR z
(`0x801F7564..0x801F7590`). Arm `9`'s exit, past the hit, tints every struck monster magenta (`+0x04 =
0x3FF003FF`, `+0x0C = 0x1000`) and seats the two purple rings `0x801F8344` / `0x801F8398`
and the burst `0x801F83EC` on the camera focus, on the creature's angle trio
(`0x801F7910..0x801F79E8`, `World::slippery_hit_exit`); its purple flash is the
presentation decoder's. Without the rings arm 10 read `.830` frame by frame, `.900`
with them. Arm `9`'s hit loop also turns each struck seat to the camera's focus
point ([struck seats' facing](#a-strike-turns-the-seat-it-hits)), and arm `10`
holds, its countdown spent, until every monster is idle or faded
(`0x801F7A90..0x801F7B1C`, `slippery_direct`). Not carried: the breath parts and
fades. Arm `6` builds the storm under the stage byte `2` that hides the backdrop:
every fourth pass one of the four cloud records `0x801F8244..0x801F8304`, `rand() % 4`,
stands a quarter of the trig table behind the creature at `y = -0x280`, and the arm's exit
halts them all (`World::slippery_storm_clouds`). The exit is the arm's opening test: the
pass's whole drain is subtracted and `bgtz` at `0x801F70D8` either holds on to the spawn
counter (`0x801F7194..`) or takes the halting loop (`0x801F715C..0x801F7184`), so a pass
that leaves seats no cloud. The port's pass runs `delta` one-vsync ticks and can leave on
any of them, so the halt runs on the leaving tick and the first tick seats only when the
whole pass holds: retail's part list holds no cloud a frame into arm 7. The clouds are
bank-3 quads ([effect VM](effect-vm.md#the-sprite-arms-draw)). The splashes are default-arm rings
(`+0x9E = 1`, ten columns, radius `16` and height `32` growing at `+0xC0` / `+0xC2`) in the
rain colour, which the routine writes into the record before each spawn; it then stores
the landing point's `min(IR3, 0x2000) >> 1` into the part's `+0x78`, so a splash starts on
its depth cue and its `LEVEL_RATE` fades it from there. The routine runs in the draw tick,
behind the frame's part walk, so a splash takes only the seater's run on the frame it lands
and its first part tick a frame later (`SummonPartRuntime::after_walk`); stepped on its
spawn frame it stood one stage larger and fainter than retail's. A storm holds up to `64` live at
once on both sides. Each streak
is depth-tested at the entry it links at (`rain_line_prims`), so the creature covers the ones
behind it. The call follows everything the module's pass does, the hit's roll included
(`World::run_due_module_rain`): with the rain's draws ahead of the roll the `0x92` film hit for
`792` where retail hits for `717`.

Arm 10 of the `0x92` film stays near `.977` with the words, the damage and the camera on retail's. Its recording
lacks every streak whose head is right of its tail. PCSX-Redux's software `drawSoftwareLineShade`
overwrites one end's colour with the other's when `dx < 0`, so such a line takes the tail's black at
both ends and adds nothing. The routine has no such test, so the port keeps those streaks.
Grade `capture`, with the emulator's source for the cause. Slippery's seat arm stores
only a height (`+0x36 = -(scalar << 8)`, `0x801F6D18..0x801F6D28`) and a clip
bump, so the creature hangs over the caster where `FUN_801F19EC` leaves it.

### PROT 0925 (the Spikefish flute)


<a id="prot-0925-the-spikefish-flute-flees-or-skips-the-round"></a>

Arm 8 of `FUN_801F6A00` carries the outcome. With the no-escape byte
`ctx[+0x287]` clear it stages the party's flee (the run band's staging:
members walk off at facing `0x800`, the group re-centred on `(0, 0x400)`; where
the run band halves `x` and quarters `z` by arithmetic shift, rounding down,
the flute divides toward zero, `0x801F7480..0x801F74B4`), the
reverse-angle camera (`0x801F78C8`, armed after the arm's own far shot and so the one
that stands), the escape line and the plaque's exit (`FUN_801D8DE8(0x43, 0)` /
`(0x44, 1)`, `0x801F7900..0x801F7910`), live HP floored at `1`, and stores `ctx[7] = 0x65` with
`ctx[+0x6D8] = 0x3C` and the escape outcome, so the action SM leaves the
summon band for the run band's wait and then the escape teardown. It also halts
the creature's node, its shards with it (`0x801F799C..0x801F79B0`). On a
scripted fight none of that runs, except the arm's **round tail**, which runs
on every fight (`0x801F79B4..0x801F7A88`):

- every living party seat bumps the turn cursor `ctx[+0x1A]`, and a seat
  still due an Item turn has the item refunded (`FUN_800421D4`);
- the cursor is then decremented once, and seats `0..2` have their initiative
  key `+0x16C` zeroed.

The cursor moves by the living party, not by the members who still had a
turn. Cast early in a round of a scripted fight, the flute pushes the cursor
past the monsters still due to act: the round ends before they move, and the
next round's picker (`FUN_801DABA4`, run at the round top before the
round-end check in state `0x5A`) chooses their action afresh. A boss's charged
move chosen the round before (an evolved Cort's Final Crisis) is lost that
way, and Koru's four-turn strip counts a round in which Koru never acted. That
is retail behaviour and the port reproduces it:
`cast_module_ticks::spikefish_round_tail`, `World::spikefish_outcome`, and
the action SM's write-back carries the module's cursor and flee stores over
its own context (`World::step_battle`).

### Summon countdown holds

<a id="summon-countdown-holds"></a>

PROT 0918 (Kemaro), 0919 (Spoon), 0922 (Puera), 0924 (Ultimate Rave), 0925
(the Spikefish flute) and 0927 (Juggernaut) each keep one countdown word in
their own image and open most arms on it: drain, store, return busy while it
is positive, and on the tick it is not run the arm's writes, re-arm the word
and advance. Their tick bodies are ported; the holds are
`cast_module_camera::summon_holds`, one table per module, run as a director
ahead of the body. 0919's and 0924's carry the body's camera, captions and spawns
(`spoon_direct`, `ultimate_rave_direct`). 0925's adds the body's
camera writes (`spikefish_direct`), all literal: arm 0 cuts to pitch `0`,
TR `(0, 0x500, 0x300)`; arm 3 drifts TR y `-2` and TR z `+8` a frame step;
arm 5 drifts TR y `+12`, TR z `+8`, yaw `+8` and pitch `-1` a step and
cuts to pitch `0x80`, TR `(0, 0x1400, 0x4000)` on its pass; arms 6 and 8
re-arm a `0x40`- and a `0x20`-frame tween to TR `(0, 0x2400, 0x2400)` and
`(0, 0x2400, 0x4E20)` on every pass ahead of their gates. Every shot's
focus is the stage origin. 0918, 0922 and 0927 have
full directors over the same tables ([below](#prot-0918-0922-and-0927-directors)).
Each module's profile paces the band, so `0x36` lasts as long as the module.

PROT 0925's records wait for their arms: arm 4's pass seats the ring emitter
`0x801F7D3C` on the creature and arm 6's halts it (handle `0x801F801C`), arm 6's
seats the ray part `0x801F7F2C`, arm 7's the five shells `0x801F7DB0..0x801F7EE0`,
and arm 8's flushes the pool. Every ring but the first is seated with an earlier
one behind the emitter, so the part walk reaches it on that frame and it first
shows one step along (level `0x1000 - 0x80 * step`). The creature's stores are
`World::apply_spikefish_writes`: the seat's colour word `0x3FFFFFFF` and node
scale `0x300`, arm 5's `+0x72 += 10 * step`, arm 6's freeze (`+0x21D = 0`) with
the red tint state `+0x21C = 3`. Seating the record set at the band's entry
draws every additive shell over the whole cast, which is a white frame.

PROT 0924's finale is a one-in-128 kill. Arm 0 draws `rand()`
(`0x801F6B0C`) and raises the word `0x801F7C4C` only when the low seven bits
are zero; arm 2 picks its cue off the word (`0x189` on the kill path, `0x18A`
otherwise), arm 9 puts up the module's own "Ultimate Rave" title off the
kill path, and arm 10 - head-table word 10, `0x801F75A8` - zeroes the
victim's HP and stages its knockdown only on it (`beq a0,zero` at
`0x801F7664`, the store at `0x801F76A0`). The port draws the verdict at the
arming seam - the module's first tick - from the world `rand()` stream
(`World::ultimate_rave_verdict` over `ultimate_rave_kill_verdict`), raises
the cue it picks (`ultimate_rave_cue`) there, and lands the kill on arm 10's
pass. The head-cue census reads `0x189` for 0924 because the scan takes the
kill path's literal; a missed roll plays `0x18A`.

Its exit is three stores. Arm 10's pass clips the creature at the floor
(`sh v0,0x42(v1)` at `0x801F7668`) and arm 11 sinks it through, `+0x36 += 4 * step`. Past
arm 11's countdown (`bgtz` at `0x801F77C8`) the module clears the stage byte
`ctx[+0x278]`, closes the caption and zeroes the yaw counter `ctx[+0x6DA]`
(`0x801F77E0..0x801F77E8`), so the backdrop stays black until the creature is gone and
the Done band frames the caster from yaw `0`.

Both flutes keep the Item category while they cast: the seed arm swaps the queue head
for the spell id ([the summon override](battle-action.md#the-item-arms-summon-override)),
so a HUD that reads module captions for category `2` alone shows none of theirs.

| PROT | word | drain | gate shapes beyond the plain countdown |
|---|---|---|---|
| 0918 | `0x801F92E4` | `scalar * step` | arm 6 counts the creature record's `+0x72` up `4 * scalar` a frame to `0x1000`; arm 17 has no gate |
| 0919 | `0x801F8E5C` | `scalar * step` | arm 1 drains with no gate |
| 0922 | `0x801FA0B8` | `scalar * step`, positive words only | arm 8 walks the creature's clip frame `+0x68` back from `0x1D0` while it drains; arm 24 waits for every monster seat to settle |
| 0924 | `0x801F7C48` | `step` | arm 1 drains with no gate |
| 0925 | `0x801F800C` | `step` | none |
| 0927 | `0x801F9C8C` | `step` | none |

The arms that store a literal phase are the tick bodies': PROT 0927's arm 2
stores `0x0B` and its arm 21 steps by two (arms 3..10 and 22 are never
reached), PROT 0922's arm 20 steps by two, PROT 0918's arm `0x13` stores
`0xFF`, and the terminal arms (0922's 24, 0924's 11, 0925's 9, 0927's 28) end
the module without advancing. The stream waits every module opens with
(`ctx[+0x276]`, `FUN_8003F2B8(1)`) pass at once: the engine's creature is
resident.

Measured against the cast-sequence oracle's retail captures (`0x90`, `0x94`,
`0x99` on seat 3), every arm retail runs at a frame step of `1` to `3`
matches the table within a battle frame. Arms retail runs at step `4` read
up to twice their countdown in vsyncs: a frame that takes longer than four
vsyncs still drains four vsyncs' worth, so those arms carry the lag of a
scene the hardware cannot draw at speed, and the port keeps the countdown.

### The side-band poll arm

<a id="the-side-band-poll-arm"></a>

Every summon image `0903..=0934` reads the side-band applier stage
`ctx[+0x276]` once (`lbu v0,0x276(..)`, then `bne v0,zero` to the busy
return) and, once it reads zero, issues its creature seek
`FUN_8003EAE4(0, n)` and moves on. The arm that holds the read, from each
image's phase switch (a `beq` on the register holding `1` counted as phase
`1`):

| Arm | Modules |
|---|---|
| 1 | 0904, 0909, 0910, 0911, 0912, 0913, 0916, 0917, 0919, 0920, 0921, 0922, 0923, 0925, 0927, 0928, 0929, 0933 |
| 2 | 0903, 0905, 0906, 0907, 0908, 0914, 0915, 0918, 0930, 0931, 0932, 0934 |

(0924 has no dump; 0926 is the null image.) PROT 0923's arm 1 drains its countdown
`0x801FA4F8` ahead of the poll (`0x801F6BEC..0x801F6C2C`) and seeks `FUN_8003EAE4(0, 0xD)` after it, so
the word keeps draining while the byte holds the arm: `gilium_summon_mid_cast` stands on arm 1 with the
word at `456`, `56` under the `0x200` arm 0 stored. In retail the byte is up from
state `0x32` until the applier has read the cast's last slot, about `30`
vsyncs a slot ([cast-sequence oracle](../tooling/cast-sequence-oracle.md#waits-the-engine-does-not-run)),
so the arm holds for whatever of that the band head did not cover. The
engine's side-band is resident, but the byte is up for the reads' CD time
(`World::tick_sideband_token`, `sideband_token_vsyncs`), and
`cast_module_camera::sideband_wait_arm` names the arm: the band holds a director
there while the byte is up. The poll holds the arm's way out, not what runs ahead of it: PROT 0917's arm 1 finishes its rise first, PROT 0919's drifts while its word runs, and PROT 0920's arm 1 pushes TR z out by `p` every pass before it reads the byte. The band keeps a held pass's drift and nudge both; it kept only the drift, so Slippery's camera fell `p` behind for every pass the read held it. The summon-camera differential holds the byte up for the first three passes of every image's poll arm. Among the
corpus's summon states only `jedo_summon_mid_cast` sits in a poll arm with the
byte still up (`8`, one pass into the sustain).

### PROT 0918, 0922 and 0927 directors

<a id="prot-0918-0922-and-0927-directors"></a>

Gola Gola's arm `0xD` exit shot reads the yaw global back after the pass's own
drift (`0x801F74F0..0x801F74FC`, the read at `0x801F7630`), so its yaw gap is
zero and the drift of arm `0xE` runs on it (`gola_gola_direct`).

Kemaro (`0x90`), Puera (`0x94`) and Juggernaut (`0x99`) run a director
over their hold tables that carries every camera write of the body, read off
each image's own disassembly: the `FUN_801D829C` cuts on the arms' passes,
and the drifts the arms add to the camera globals (pitch / yaw `0x8007B790`
/ `0x8007B792`, TR `0x800840B8..C0`) on every pass, held or not - Puera's
only while its countdown is still positive, since its drifts sit past the
`blez`. Ports: `cast_module_camera::kemaro_direct`, `puera_direct`,
`juggernaut_direct`. Kemaro's arm 4 drifts only while its drained countdown
stays above `scalar << 5`, tested once a pass on the whole pass's drain, so the pass
that crosses drifts none of its frames; tested per tick it drifted three of four
(pitch `3970`, TR z `4316` against retail's `3976`, `4348`). Juggernaut's cuts and drifts are PROT 0966's one for one
(the Evil Seru Magic body is the same choreography, numbered differently).

Each director reports its spawn calls, so the records are seated on the arm
that makes the call rather than all at once on the stager's first tick.
Every anchor is a literal stack trio or a seat: Puera's arm 13 seats two
rings and its arm 18 a standing ring of 23, each point off the trig table the
arm indexes. The fades are the presentation hook's, decoded off the image
([Presentation calls](#presentation-calls)); the captions are the arms' own
(`ModuleCaption::ModuleString` prints the string at the head of 0927's
image, its attack name).

Beside the directors an engine-side pass applies each arm's seat writes
(`World::apply_kemaro_writes`, `apply_puera_writes`, `apply_juggernaut_writes`):

| PROT | Writes |
|---|---|
| 0918 | the victim's flinch on arm 15's pass, the one reaction of the cast: arm `0x12`'s hit stages none, and arm `0x13` drops it to clip `0` at rate `8` and fades it if dead; the victim moved to `(0, -0x800)` and back, hidden and re-shown; the creature's spin as it grows (`facing = +0x72 * 6`), its landing at `z = 0x400`; `ctx[+0x278] = 2` on arm 4, `3` on arm 16 |
| 0922 | the monsters re-formed at half their alternate-family seats and restored on arm 24; the creature's sink, its ring pose `(0, -0x1100, -0x1100)` and rise; the part halts each arm makes by handle; arm 18's ring re-seated as the crystals on arm 19's pass and dropped by arm 20 ([below](#puera-crystals)); `ctx[+0x278]` `0` / `2` / `0` on arms 0 / 11 / 12, `3` from the stager, which only its parts' op-`0x20` calls reach, and `0` with `ctx[+0x27A]` on arm 23's pass, which puts the stage back under arm 24 |
| 0927 | `ctx[+0x278] = 3` and the backdrop pair dropped on arm 0; the monster row re-formed off `0x80077628` and restored; party and monsters hidden and re-shown; the creature's clips and rates; its emergence clipped by object-effect row 1 (`+0x42 = 2`); the pool flushes of arms 26 / 27; its stager run off the parts' calls (spawn arms, the salmon fades, the shake word `0x801F9C90` the epilogue runs down on TR y, and arm 4's sweep, which lands the outcome) |

0927's epilogue copies the first of arm 23's fourteen kept handles over the other
thirteen on every pass, held or not (`+0x14..+0x1B`, `0x801F832C..0x801F8570`): the
first record's program carries the point, and the rings and the ray fan of arms 24..26
stand on it (`World::juggernaut_ride_lead`, records `JUGGERNAUT_ARM23_LEAD` and
`JUGGERNAUT_ARM23_RIDERS`). PROT 0966 keeps the same copy at `0x801F8AF0..0x801F8D30`
(`World::evil_seru_ride_lead`, records `EVIL_SERU_ARM23_LEAD` and
`EVIL_SERU_ARM23_RIDERS`), until arm 26 flushes the pool and zeroes the lead's handle.

0927's clip stores of arms 19 and 24 are bare (`sb v0,0x1da(s3)` at
`0x801F7524` and `0x801F7AD4`, no `+0x1DC` bump), so they commit at the
playing clip's natural end, as on the other
[clip-gated creatures](battle-actor-rendering.md#one-staged-anim-channel-actor0x1da):
arm 23 commits clip `4` at rate `2` and the head holds it through arm 24,
not clip `5`'s lunge toward the camera.

`ctx[+0x278]` bit 0 with the stage ambient on its floor also takes the
ground grid off the screen
([battle-stage-camera.md](battle-stage-camera.md#near-colour-and-depth-cue)),
which is the black stage of Juggernaut's summoning.

**Puera's clips.** Arm 5 stages clip `1` bare at rate `8`
(`0x801F6EE4`); arm 7 parks it at cursor `0x1D0` at rate `0`, every pass once
the cursor reads `0x1C0` or more (`0x801F7070..0x801F7114`); arm 8 walks the
cursor back a frame product a pass and leaves clip `2` with the bump at rate
`8` (`0x801F7180..0x801F719C`); arm 9 bumps clip `3`, arm 10 stores `4` bare
and arm 18 bumps `5` (`0x801F8000`). Port: `cast_module_camera::puera_direct`.

Kemaro's arm 8 lifts and lands the creature as its word drains: height
`-(6w + sin(4w) / 4)` while the word `w` is at or under `scalar << 6`
(`0x801F7640..0x801F7674`), then `z = 0x400`, facing `0x800` and pitch
`+0x44 = (w << 4) & 0xFFF` under `scalar << 5` (`0x801F7690..0x801F76A8`), height
and pitch `0` on the pass (`World::apply_kemaro_writes`).

Kemaro's arm 9 restarts the appear clip as it stages the next. Its exit bumps
the staged byte bare and zeroes the node's cursor beside it (`sb v0,0x1da(s3)`
at `0x801F782C`, `sh zero,0x68(v1)` at `0x801F7830`, no `+0x1DC` bump), so clip
`0` plays through once more from its first frame and clip `1` commits at that
cycle's end: the `0x90` recording's creature row reads cursor `432`, then `16`
on the exit's frame with `+0x1D9` still `0` through the whole of arm 10. With
the stage alone the appear clip ran out two frames later and clip `1` cut in
under arm 10's shot (`.943` on the film, `.999` with the cursor store, on its
own steps and on retail's). Port: `kemaro_direct`
(`ModuleCamState::creature_seek`). Grade `disassembly` + `capture`.

<a id="the-tr-y-shakes-are-a-frames"></a>

**The TR y shakes are a frame's.** Kemaro's arm 4 and Puera's arms 14 and 15
store TR y straight on every pass off a word they bump once a pass: Kemaro's
parity halfword `0x801F92F8` (`0x801F7088..0x801F70C4`) gives `0x600` and
`countdown / 2 + 0x600` on alternate passes while its countdown is above
`scalar << 5`, and `0x600` below it; Puera's alternation word `0x801FA0BC`
(zeroed on arm 13's way out, the word its rumble reads too) gives `0x400` on an
odd read, else `0x500` on arm 14 and `countdown * 8 / scalar + 0x400` on arm 15
(`0x801F7A0C..0x801F7A60`, `0x801F7BDC..0x801F7C6C`), the store ahead of the
arm's gate. Kemaro's arm 4 also takes `product / 4` off the **pitch** halfword
`0x8007B790`, not the yaw (`lhu v0,-0x4870(a0)` at `0x801F710C`). PROT 0927's
epilogue shake runs the same once a frame: the tick body steps its word
`0x801F9C90` once a call, and the battle frame driver calls it once a frame.
The directors (`kemaro_arm4_shake`, `puera_shake`) and
`World::juggernaut_shake` take each word once a pass, on the pass's last tick
or the tick that leaves the arm. Stepped on every vsync of a step-`4` pass,
Juggernaut's twenty-frame swing on arm 12 would run out in five frames as a flat
`-16` a frame. On the Gobu Gobu films the engine's camera holds retail's
pitch and TR y pass for pass through these arms (`camera.csv`), and the films
read `0x90` `.976` (arm 5 `.967`), `0x94` `.937`
(arms 14 and 15 `1.000` / `.998`), `0x99` `.899` (arm 12
`.889`). Grade `disassembly` + `capture`.

Kemaro's spear draws through object-effect row 1: arm 9's pass stores
`[-0x400, 0, 0, -0x8000, 0x320]` and arm 13 moves the row with the spear; on the boot row the
spear is clipped away. Arm `0x13`'s pass halts the seven parts it holds handles on, the cliff
slab among them (`World::apply_kemaro_writes`). Gilium's arm 5 walks the portal's six bolts in to
its middle as the word drains (`0x801F72F8..0x801F73F0`, `gilium_bolt_seat`).

Not carried: Kemaro's arm-`0x12` quiver (`0x801F86E4..0x801F8758`), its arm-12 absolute pose store and the
heights its arms 13..17 walk the arm-9 parts through, and 0927's second,
kill-capable hit at arm 26: the band folds the cast once.

<a id="puera-crystals"></a>

**Puera's glow and crystals.** The yellow glow at the screen's edge through
arms 13..19 is arm 12's record `0x801F939C`, a camera-locked additive ring
that only the GTE's divide cap brings on screen
([renderer](renderer.md#the-gtes-register-limits)); arm 13's `0x801F93E8`,
an additive polar-textured disc of radius `0x680` on the stage, is a
separate part. Arm 18 seats twenty-three spikes (`0x801F989C`, effect-library
mesh `0x19`) on a standing ring before the creature; arm 19's pass
(`0x801F8318..0x801F85B8`) deals each a height from a shuffled table of
`1..=23` (`rand() % 23`, redrawn while the slot is taken), puts it on a floor
ring of radius `0x2000 / 7` at `y = -0x2000 - (k << 10)`, and turns it by
three more draws (pitch and roll `rand() % 0x101 - 0x80`, yaw `rand() & 0xFFF`;
two further draws per part are overwritten). Arm 20 drops them `(step *
scalar) << 7` a pass, held or not, until each lands on `y = -0x100`, and
each landing raises the pad's rumble. Ports:
`cast_module_camera::puera_crystal_seats` / `puera_crystal_fall`, applied by
`World::apply_puera_writes`. 

**Puera's structure breaks up.** Arm 23 (`0x801F8A98..0x801F8D10`) drains its word by the whole
pass and then steps the parts arm 13 stood. Under `scalar << 6` the body's four (handles `1..=4`)
gain `2 * step` of shatter word `+0x7A`; under `56 * scalar` the rim's twelve (handles `5..=16`)
gain `step`. Rim part `i` falls once the word is under `48` times byte `i` of arm 19's height
table (`0x801FA0D0`): down `2 * step * scalar`, out `4 * step` on each axis, pitching by half the
product, its sign from bit 0 of byte `i + 12`. The pass halts handles `0..=26`. Ports:
`puera_body_shatter`, `puera_rim_step`, `World::break_puera_structure`.
Grade `disassembly`, with the parts of a `--retail-parts` recording.

Arm 20's half-step drift lands on the pitch
`0x8007B790` (`0x801F8704..0x801F871C`), not the yaw. The monsters' half render scale under 0927 (`+0x72 = 0x800` on
arm 0, back to `0x1000` on arm 27) is carried (`BattleActor::render_scale`).

### Summon-creature directors

<a id="summon-creature-directors"></a>

Two modules write the creature's per-channel model table
(`*(node + 0x44) + 4 + channel * 4`), the one [the draw pass](battle-actor-rendering.md#model-table)
reads. PROT 0932 saves channels 14 and 16 on arm 4 and stores the second into the
first on arm `0xC` (`0x801F7738..0x801F7758`): object 16, which no stream's part count
reaches on its own channel, is drawn on channel 14 from then on. PROT 0931 saves
channels 6 and 22 on arm 4, and the tail of every pass stores object 22 into channel
6 while the creature plays clip 4 or later (`0x801F89A0..0x801F89F0`). The port
carries the store as `CastFxState::creature_channel_object`, set from
`engine-effects::summon::creature_channel_object` (the same rule the Seru-magic
page's Model only view applies to the clips it plays on their own); the anim pass
poses the object on the channel, and `battle_drawn_objects` swaps which of the two draws. Both
weapons sit past every clip's part count (Jedo's clips have 22 parts over 23 objects,
Meta's 15 or 16 over 17), so the anim pass grows the pose to reach the object before it
copies the channel's entry there. Without the entry the native window drew the weapon
unposed at the body's origin and the browser page, which poses an object only from its
own entry, drew nothing (`web-play` `summon_channel_object_page`).

PROT 0914..0917, 0921, 0923 and 0928..0934 (with 0920 above) are ported as
directors rather than as tick bodies: each director carries the body's whole
phase chain, read off its own disassembly (`gola_gola_direct`,
`mushura_direct`, `barra_direct`, `aluru_direct`, `iota_direct`,
`gilium_direct`, `palma_direct`, `mule_direct`, `horn_direct`, `jedo_direct`,
`meta_direct`, `terra_direct`, `ozma_direct` in
`cast_module_camera::gola_mushura_barra`, `aluru`, `jedo_iota_mule`,
`gilium_palma_horn` and `meta_terra_ozma`). The other summon modules run a
ported tick body (`seru_magic_ticks` for 0903..0913, `cast_module_ticks` for
0918, 0919, 0922, 0924, 0925 and 0927) beside their hold tables; 0926 is a
null stub. Every arm is a gate on the
module's countdown word plus writes, so the director is the phase chain: it
drains the word by the module's own product (the delta alone, `8 * delta`, or
the scalar times the delta), holds `0x36` while the gate holds, stores the
arm's literal phase where it has one, and lands each shot, per-pass drift of
the camera globals and caption on the pass retail makes it. A module whose
last arm returns `0` without storing a phase (Iota, Horn, Jedo, Meta, Terra,
Ozma) has the director stand at `0xFF` for it, so the band lets go. The band
folds the cast's outcome once the phase passes the hit arm:

| PROT | Hit arm | Outcome there |
|---|---|---|
| 0914 Gola Gola | `0xD` | the living row, `FUN_801DD0AC(0x12, 7)` |
| 0915 Mushura | `0xC` | the rampage; arm 7 lands a quarter pre-hit on the victim first |
| 0917 Barra | `0xD` | the dropped target, on landing |
| 0921 Iota | `10` | the living row |
| 0923 Gilium | `0x15` | the living row |
| 0928 Palma | `0x13` | the living row; arm `0xF` sweeps it once with a pre-hit first |
| 0929 Mule | `18` | the living row; arm 16's wave strikes each monster it passes first |
| 0930 Horn | `0xA` | the party's full heal and status clear (no damage call) |
| 0931 Jedo | `29` | a scripted fight's row hit; any other fight's kill of every living monster at arm 30's exit |
| 0932 Meta | `0x15` | the row; arm `0x12` sweeps it with a pre-hit first |
| 0933 Terra | `0x13` | the row; arm `0xC` sweeps it with a pre-hit first |
| 0934 Ozma | `0x18` | the row; the hit ladder strikes it three times first |

The stores Meta, Terra and Ozma make on other seats are
`World::apply_meta_writes`, `apply_terra_writes` and `apply_ozma_writes`, tabled
on each: the monster row re-seated in front of the creature and put back, hidden
and shown, the creature's animation rate arm by arm (which is what keeps its
clips on retail's frames), Terra's orbit of the row and the whirl its arms 6 and 7
walk (each pooled part's `+0x7A` and height climbing, killed at a level of `0xA00`
or under, so four stand where twenty have been seated). Both of Terra's walks are a pass's,
by the frame step byte `0x1F800393`, not a vsync's: the whirl `+0x7A += step`,
`+0x16 += 4 * step` ahead of the gate (`0x801F70FC..0x801F7124`), and the orbit
`speed += 3 * step`, then `angle += speed` and the row's facing `+= speed` once
(`0x801F75D4..0x801F7790`). The port takes each on the tick that opens the pass; a
`--retail-parts` recording of the Gobu Gobu cast holds the arm-7 whirl at the
heights it gives (`96`, `192`, `288`, `+0x7A` `24` / `48` / `72`), and its `body.csv`
holds the victim on the orbit's points through arms `0xA` and `0xB`.

The part stagers of Jedo, Meta and Terra seat every record through the pool wrapper
`FUN_80050ED4` (Terra's arms share the call at `0x801F8800`), so a pool flush halts
them too (`creature_stager_pool_records`): on arm `0xB`'s pass (`0x801F78CC`) a
`--retail-parts` recording holds the halt bit on all six of Terra's green rays.

Meta's and Terra's
re-seat halves each living monster's node radius `+0x58` beside its half scale, and the
restore arm doubles it back, which shrinks the row's ground shadows to a quarter
([the ground shadow](renderer.md#the-ground-shadow)). Then Ozma's blue ease
(`+0x21C = 4`, `FUN_80050120`'s arm 4) and the loop window its arm `0x12` writes
into clip `3`'s entry. The rate stores the Ra-Seru modules (Meta, Terra, Ozma) and Spoon make on their creature's `+0x21D` land as the module returns, ahead of the frame's anim tick, so the pass that stores a rate already advances the clip at it (`World::ra_seru_creature_rate`). Held for the next pass's seat writes, every store lands a pass late: Ozma's cursor reads `4` ahead of the recording from arm 9 and `4` behind from arm 19, which moves arm 10's clip commit and the stream words behind it; on the recording's cursors the `0xA0` film reads `.9325` against `.9164` held (arms 11..15 `.99` against `.73..97`, arm 20 `.980` against `.862`), Meta `.9506` against `.9505` and Terra `.9852` against `.9841`. Ozma's arms 5..9 also store TR y straight, a rise word with
a shake on the low bit of a pass word, and draw eight streak ribbons on a ring,
whose `rand()` words the pass deals ahead of its two rumble words
([effect VM](effect-vm.md)); the rumble words are drawn once a battle frame.
Meta's closing arms keep the creature on its idle clip and raise it
(`y = (cursor - 800) * 16`) with two effect-`0xB` puffs per pair of retail frames:
the tail reads the pass word `0x801F8F1C` for its low bit and bumps it once a pass
(`0x801F83EC..0x801F8400`), so the puffs follow the pass count at any frame step.
Counted in vsyncs at a fixed step of `4`, the puffs drift off retail's on the
step-`3` and step-`2` frames of arms `9..0xF`, and the `0x9E` film reads `.951`; on the
pass count it reads `.978` (arms `0xA`, `0xE` and `0xF` `.98` against `.88..93`). Grade
`disassembly` + `capture`.
Ozma's arm `0x18` hits four times on its way down: the word falling to a threshold
that arm `0x17` leaves at `0x60` and each hit lowers by `0x20` hits every living,
targetable monster for a quartered roll plus `0x40 + rand() % 0x40`, clamped to
`HP - 1`, with a flinch and a `0x10`-frame flash; the fourth, at threshold `0`, is
the band's fold. Every pass of arms `0x15..0x18` first draws the spray's six offsets
(`rand() % 0x101 - 0x80`, x then y for each of three records, `0x801F8B74..0x801F8CD4`
on arm `0x18`), so a hit pass rolls its ladder after them; the band seats the records
after the module's tick, so `World::draw_ozma_spray` takes the draws ahead of it. Its arm `0x19` flushes the pool only when its countdown runs out
(`0x801F91D0`), so the rays stay up through the closing fade
(`summon_holds::gate_va`).
Gola Gola's closing arms tint the creature (`+0x21C = 7`, arm `0xB`), blank the row
(colour `0`, `+0x21C = 7`, arm `0xC`), show the row turned away from the caster and
park the creature on `0x3FF` (arm `0xD`), and hide the creature (arm `0xE`):
`World::apply_gola_gola_writes`.
Arm `0xB`'s pass also gives the attack clip its after-images: it stores the solo
byte `1` into the creature record's fourth part entry, clip `3` (`lw v0,0x58(v0)` off
the record `0x801C9358`, `sb s7,0x87(v0)` at `0x801F72FC`), over the disc's `0`, and a
`--ghost-trace` recording of `s8C` holds seat 7's ghosts at depths `2` and `4` from
arm `0xC`'s rate ramp to the cast's end (`GOLA_GOLA_SOLO_FLAG`). Arm `0xE` shatters
the creature, and its ghosts shatter with it
([a shattering body's ghosts](battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348)):
drawn whole, they would stand across arm `0xE`'s shot as an olive copy of the body:
the arm reads `.953` with them shattered and `.897` with them drawn whole. With both, `s8C` reads `.9605` against `.9601`. Grade `disassembly` + `capture`.
Ten bodies re-run the target-size framing `FUN_801F0348` at the head of an arm whose
shot then reads `ctx[+0x6D0]`: 0903, 0906, 0907, 0910, 0913, 0914, 0916, 0917, 0918
and 0920. Without that call the shot reads the band's `0x600` and frames at half
retail's depth or less.
Mushura's seat arm bumps the creature's `+0x1DC` right behind its installer call
(`0x801F6E64..0x801F6E70`), over the clip bytes the installer zeroed, so the new node's
first tick commits idle `0` at once and the commit's decay lifts the installer's rate `2`
to `4`, as a bump an earlier cast left on the seat does. A retail recording holds seat
7's `+0x21D` at `4` from arm 6 on, the walk clip's cursor climbing `32` a pass; at the
installer's `2` the walk's effect frames (`FUN_801DEA50`'s pool spawns, `ra 0x801DEEA4` on a
write watch of the master slots) shed half the dust, and the cast's `rand()` stream
parted from retail's at arm 6. With the bump the stream stands within a word or two of
retail's at the start of arms 7, 8 and 9. The bump is bit 0 over the playing clip's own id, so the
node's first tick advances and then re-commits idle `0` (the re-commit's cursor zero at
`0x8004B064..0x8004B068`): the seat pass ends on cursor `0`, as the recording's first
creature row reads, where a commit path that takes no staged byte equal to the
playing clip stands the walk a pass ahead (`World::run_seat_pass_node_tick` makes the
rewind). With both the `0x8D` film reads `.934` against `.931` (arms 6..8 `.98` to
`.999`). Grade `disassembly` + `capture`.

Mushura's creature runs: `World::apply_mushura_run` carries its fall and spin
down the victim's lane (arms 6..8), the victim stepped back a sixth of its body radius on
arm 6's pass (`*(+0x22C)[+0x58] / 6` into `+0x38`, the `0x2AAAAAAB` divide at
`0x801F6FB0..0x801F7000`: `112` on Gobu Gobu's `672`) and turned down the lane by arm
7's pre-hit (`+0x46 = 0x800` at `0x801F7254`, whatever it staged), so the reaction
staged there (clip 4, then 5) slides it straight back to `z = 426` before arm 9's
`+0xCA`, as a retail RAM image holds it, the heading on its target and the soft-red word
(arm 9's pass), the parked-red word with the additive mode word `+0x08 = 0x81000000`
(arm `0xA`, cleared on arm `0xB`'s pass) and arm `0xC`'s chase, in which each monster in reach with no clip playing takes a
quartered roll and the creature closes on a target, trading it
for another once in reach: `do t = rand() % 4 + 3 while t == old` (`0x801F7ABC..0x801F7AE8`),
over the four monster seats whether a monster stands there or not. The turn is a pass's
law: the bearing reads the target's body pair `+0x3C` / `+0x40` (`0x801F7B18`), the
facing moves `(step * scalar) << 3` and holds inside that of the bearing rather than
snapping (`0x801F7B8C..0x801F7C24`), and the creature banks `+0x48` by `step * scalar`
toward the turn, clamped at `-0x100` / `0x100` and levelled on the bearing
(`0x801F7BC4..0x801F7D10`); arm `0xD` levels it (`0x801F7DBC..0x801F7E64`). The fall
of arms 7 and 8 banks it too, `-sin(word * 32) / 8` (`0x801F70A8..0x801F70D4`), level
on arm 8's pass. Those hits clamp to live HP and are what kills: the module
has no other hit, so the band folds nothing for it.
The reach is `FUN_8004E2F0(7, seat)`, whose attacker size is seat 7's record
`0x801C9348[4]`, the cast record the seat arm copied in (`32` for Mushura in a
retail RAM image), so a monster is in reach under `3 * (32 + size) / 5 * 16`.
A chase target on an empty seat reads its body pair as `(0, 0)` and, through
the seat's null record pointer, its size from RAM `0x1F`, which holds `0x81`
in every retail image: in reach from anywhere near the field, so it is traded
again on the next pass and the creature keeps after the row
(`World::mushura_chase`). Grade `disassembly` + `capture`.
Each pass of the chase seats a trail disc on the creature it has just banked
(`sh v0,0x48(s4)` at `0x801F7D10`, then `addiu a1,s4,0x44` / `jal 0x80021B04` at
`0x801F7D68..0x801F7D74`), and the creature anchor's `a1` is the seat's whole angle
trio `+0x44..+0x48`, so every disc keeps that pass's bank for its life: a
`--retail-parts` recording holds each at `+0x28 = 0x100` or `0xF00` through the turns.
Seated on the facing alone the discs lay flat and the fire trail stood wider and
brighter than retail's (`0x8D`'s arm `0xC` `.955` to `.998`, arm `0xD` `.977` to `.997`
on retail's steps). Any record a module seats on `creature + 0x34` / `creature + 0x44`
takes the pitch and roll with the facing (`World::stage_module_arm_spawns`).
The chase is one call a pass: the hit loop, the trade and the turn run once on the
pass's opening tick, the turn by the pass's own frame step. A `--watch` of the target
word `0x801F8154` reads one store a pass, the traded seats `5, 3, 5, 4` and then `3`
held for ten passes; traded on each of a pass's one-vsync ticks, an empty seat came up
several times a pass and the creature turned toward whichever was left. The struck
body turns a quarter off the creature by the bearing onto its **body** pair
`+0x3C` / `+0x40` (`0x801F79F8`), and a body dead ahead (`bne a0,s1` at `0x801F7A40`
not taken) draws one `rand()` it never reads and takes `+0xC00`, the side a bearing
past the creature's own takes (`0x801F7A48..0x801F7A60`); a `--range-trace` recording
reads Gobu Gobu's facing `0xC00` off the first hit, which finds it straight down the
creature's line. The port draws the `rand()` and takes `+0xC00` too; turned `0x400` without the draw, its knock-back
would walk it the other way and the chase read it in reach on passes retail reads it out.
Arm 8's pass also writes `3` into the rate byte `+0x78` of the entry the creature's
cast record `0x801C9348[4]` points at from `+0x4C` (`0x801F7324..0x801F7338`), idle
`0`'s. The entry is archive RAM, so every later commit keeps the byte, and from arm 9 on
the idle advances `24` a pass where it otherwise runs `32`, as the recording's cursors read; its
walk dust (`FUN_801DEA50`) falls with it. Without the store the cast sheds seven dust
spawns more in arm 9, `19` `rand()` words, and every later deal of the cast stands off
retail's. With the three the `0x8D` film holds retail's stream to the end of the cast
and reads `.978` against `.934` (arm 9 `1.000` against `.975`, arm `0xC` `.954` against `.797`).
Grade `disassembly` + `capture`.
Spoon's director (`spoon_direct`) carries the camera, captions and the spawns of arms
2 and 7 over its holds. Arm 4's pass stores rate `1` beside the clip it stages, and the commit lifts it to
`4` (`0x8004B080`), so arm 5 runs at `4` until arm 6 stores `1` again: the eye close-up
sits on that cursor. The twenty parts of arm 4 ride the creature's decoded pose
objects `ctx+0x6F4`, which no director can read, so the band seats them on arms 5..7
(`seat_spoon_eye_parts`) from the same pool the creature's own draw reads.
Its arm 7 pass raises the roster panels as Orb's arm 9 does (`0x801F83E4..0x801F8450`). Both arms pass the healed
group's extent as their records' scale with `lh a3,0x2C(sp)`, which reads the stack TR z
after the tween builder `FUN_801D829C` rewrote it in place (`(z << 8) / 0xA0`), so an
extent of `0x400` seats Spoon's column and fans at `0x666`. Arm 7 turns those records to
the arm's shot yaw, `0x800 - creature[+0x46]` (`0x801F7DF8..0x801F7E14`), and adds `0x400`
after the second (`0x801F7E78..0x801F7E88`): the creature's facing is **subtracted**, where
Orb's arm 9 adds it (`0x801F7984..0x801F7998`). The two share the shot-point anchor but not
its turn (`SpawnAnchor::ShotPointAgainstFacing` for Spoon). Turned the Orb way, every fan
and column of the heal, and every part they spawn, stood twice the facing off retail's
yaw (`68` units on the Gobu Gobu cast, a constant offset part for part in a
`--retail-parts` recording), and the spinning heal of arm 8 read `.737` frame by frame;
turned the Spoon way it reads `.980`. Grade `disassembly` + `capture`.
Jedo's creature advances `+0x38 += step << 2` on every pass of arms 5 and 6
(`0x801F70A0`, `0x801F7214`), from `-0x800` to `-0x400`, which is where arm 10's
framing expects it. Arm 23's pass stands it at `y = 0x400`, facing `0x200`, and shows the row
frozen under the neutral word (`0x801F7DC4..0x801F7E28`), which arm 0 parked at
half its reach (`World::apply_jedo_writes`). Arm 26's cut takes its TR y off the
living row, `-4 * +0x3E` averaged (`0x801F80C8..0x801F812C`). Terra's arm `0xC` cut takes the same
middle (`0x801F7C70..0x801F7DA4`), which is what keeps the orbiting row in the
whirl's centre through arm `0xE`. A retail recording's
`creature.csv` reads these directly. Jedo's arm 7 shrinks its three rings every pass, the drained word `<< 12` over `192` into each part's scale `+0x72` (`0x801F7354..0x801F73B0`), and its pass halts them (`JEDO_ARM7_RING_RECORDS`, `World::apply_jedo_writes`). Jedo's arm 4 pass raises the creature node's `+0x42 = 2` over object-effect row 1, `[-0x400, 0, 0, -0x600, 0x7FFF]` (`0x801F6E98..0x801F6EC8`), and arm 6's pass clears it as it shows the creature (`0x801F7244`): the store pair Meta makes, so both go through `World::ra_seru_creature_clip`.

Kemaro's arm 16 is a dark tint on the victim, not a hide (`+0x04 = 0x401004`, `+0x21C = 0xC8`, `0x801F81E0..0x801F825C`): the reaction arm 15 staged has to tick, and its cue reaches the screen on arm 17.
The flag is the tint pass's cursor-dim arm (colour `0x010101` at weight `0x1000`, [battle actor rendering](battle-actor-rendering.md)), so the victim draws as a dark silhouette through arms 16 to 19. Arms 16 and 17 focus on the first arm-9 part's height, which arm `0xE`'s pass sets to `trunc(victim[+0x3E] * 4 / 3)` (`0x801F7F5C..0x801F7F7C`, read back at `0x801F8280` / `0x801F83A8`):
`228` above the floor on Gobu Gobu (a retail RAM image of arm `0x12` holds the focus word).
With both, arm `0x12` reads `.820` and arm `0x13` `.736` on the Gobu Gobu film, against `.638` and `.570`; the spear's walk below takes them further. Grade `disassembly` + `capture`.

Arm 17's first two records, `0x801F911C` and `0x801F9160`, are static discs
(`ROT_ADD` roll `-0x400`, op `0x13` radius `0` to `0x1800` / `0x2800`, both heights
`-0x8000`) seated on the victim's position but on the stack's angle trio, not the
victim's (`a0 = victim + 0x34`, `a1 = sp+0x20` at `0x801F85CC..0x801F8630`, the shot's
yaw `0xC00` with its pitch zeroed): a `--retail-parts` recording holds them at
rotation `(0, 0xC00, -0x400)` (`SpawnAnchor::VictimRot`). Turned that way each disc
stands `0x8000` units out along the view axis, four times that in the battle's eye
space, so every corner saturates `SZ` and `AVSZ4` links the `GT4`s in the table's last
word. The band wash the dispatchers' tail linked there first is drawn after them and
covers the screen: a retail table of arm `0x12` holds the `32` packets in bucket `4095`
between the fill and the wash's two `G4`s, and its raster with or without them is the
same picture ([the far bucket under the wash](renderer-port.md#the-far-bucket-under-the-cast-wash)).
Grade `disassembly` + `capture`.

The streak that crosses the screen is the spear arm 9 seats on the creature
(`0x801F8ED8`, `0x801F8F48`, `0x801F8FB8`, handles at `0x801F92CC..0x801F92D4`), which
arms 13 to 17 walk by handle (`World::kemaro_spear_writes`): arm 13 walks its `z` down
`(scalar * step) << 5` a pass while the word, read ahead of the pass's drain
(`0x801F7C2C`, the drain from `0x801F7D40`), is at or under `scalar << 5` and the first
record stands at or past `-0x7FF`, and its pass sets `z = 0x1400`; arm `0xE` sets
`z = word * 32 - 0xA00` each pass and on its pass `z = ctx[+0x6D0] / 8 + 0x800` at four
thirds of the victim's height; arms 15 and 16 walk it down again, arm 16's pass stands it
at `z = -0xB00` and arm 7's record at `y = 0x200`; arm 17 sets its height off the
victim's `+0x3E` by monster id (`5 h / 4`, or `7 h / 8`, `h`, `9 h / 4`, `3 h / 4` for
the ids the jump table at the slot-B base names, `0x801F8408..0x801F8524`). Unwalked,
the spear stood at the creature through arms `0x12` and `0x13`, and the port's streak
was a stub. With the walk and the discs under the wash the Gobu Gobu film reads arm
`0x12` `.982` and arm `0x13` `.973` on every seat, against `.825` and `.741`, and its
meta, body and camera channels are the same tick for tick. Grade `disassembly` + `capture`.

Slippery's creature comes up out of the floor: arm 2's exit seats it at
`y = -(scalar << 8)` and stages clip 1 bare, arm 3 lifts it `4 p` a pass and stands
it on the floor (`0x801F6D18..0x801F6DE0`, `World::apply_slippery_writes`), and arm 7's
exit bumps clip 2.
Spoon and Mushura raise their creature's `+0x42 = 2` over object-effect row 1, as
Juggernaut does: Spoon's top starts at `-0x280` and climbs a frame product a pass on arm
3, so the creature rises through it; Mushura's is tilted `-0x400` and cut at the
victim's plane less `0x800`.
Iota hides its creature until arm 3's seat and again from arm 8, and shrinks the row
into the eye of its vortex on arm 9 (`World::apply_iota_writes`).

The directors' camera and rumble writes are held to the images pass by pass by
the [retail kernel differential](../tooling/retail-kernel-differential.md)
(`crates/retail-exec/tests/summon_cameras.rs`): every image above runs off its
slot-B base from arm 0 to its Done, and each pass compares the hold, the phase,
the tween's length and where the camera globals are headed after the pass with
the director's shot, stores and drifts in the band's order. Several of the
writes it pins sit where a reading of the arm misses them. Jedo's arm 30 exit
lifts a TR y under `0x400` onto it (`0x801F8884..0x801F88A0`). Barra's arm
`0xF` exit stores the focus words and the yaw onto the victim's saved seat
after its last shot (`0x801F81B4..0x801F8204`), and its straight TR z stores
land as stored, not through the builder's prescale. Palma's arm 3 stores the
globals on its exit pass too; its arm 6 exit shot keeps the arm-5 shot's TR x
`0x240`, which the exit leaves on the stack (`0x801F77C0..0x801F77F8`); its
arm `0xD` pass jolts the controller through arm 18's tail (`j 0x801F880C` at
`0x801F7E8C`). Ozma's arm 5 stores its shake on the exit pass as well. Vera's
arm 8 and Slippery's arm 9 push the camera ahead of the gate, so an exit with
a cut carries no push and one without carries it. Mushura's arm `0xC` turns
the creature before it frames it, so the host runs the chase ahead of the
director (`World::mushura_chase_ahead`). Ozma's arm `0x15` aims its exit cut
at its spray's last point: the loop leaves the third record's `rand()` pair at
`sp+0x30` / `sp+0x32`, the exit stores `z = 0x400` over the third word
(`0x801F8534`) and hands `sp+0x30` to `FUN_801D829C` as the focus, which arms
`0x16..0x19` keep (`ModuleCamState::ozma_spray_point`).

Palma's sweep also rolls the camera. Arms 3 and 4 store the roll global
`0x8007B794` beside the others: `sin(2 t) / 64` in arm 3 below `t = 160 S`
(`0x801F7208`), `sin(2 t) / 32` above it (`0x801F70B4`) and in arm 4
(`0x801F73B4`), each rounded toward zero, up to `0x80` either way. The camera
matrix build `FUN_800172C0` reads it as the third angle (`FUN_80026988`,
`Rx * Ry * Rz`), so the roll turns the lifted row about the world's Z axis rather
than the screen. Left out, the lifted Gobu Gobu draws `10..25` pixels off retail's
with the camera and its seat matching. The tween builder `FUN_801D829C` walks the
roll as a third angle lane, but every battle shot hands it `0` and both arms end on
`sin(0x1000) = 0`, so the port holds the global beside the pose and lands only the
module's stores (`ArmDirection::roll_store`, `BattleCamera::store_module_roll`,
`BattleCamPose::roll`). Each exit pass clamps its word onto the arm's end before
its stores (`0x801F6EE8`, `0x801F72DC`). The `0x9A` film reads arms 3 and 4 `1.000`
against `.949` and `.863` without the roll on retail's steps. Grade `disassembly` + `capture`.

Palma's arm 3 lifts the monster row and frames on the first seat's height. Below
`T = scalar * 160` each pass raises every monster with HP by `2 p` (`+0x36 -= 2 p`
behind a `+0x14C` test, `0x801F7108..0x801F7138`), then stores TR y as
`0x200 - 4 * actor_table[3].y` (`0x801F714C..0x801F7170`). With the first
monster seat down, nothing lifts it and the camera holds at `0x200` while the
sweep runs. The director's TR y climbs `8 p` a pass while the lead monster stands and
holds while `ModuleCamState::lead_monster_down` is set (`feed_seru_cam`).
The summon-camera differential runs every director on three seatings: the walk's
own row, and retail's stage seats with the caster on a wing and the victim across
a three- and a four-monster row, each also with a fallen seat. Only Palma's arm 3
then disagreed, on the four-monster row with seat 3 fallen. Grade `disassembly`.

A **pre-hit** is the module's own non-lethal hit ahead of the fold: the
summon branch of `FUN_801DD0AC` rolled per target, clamped to `HP - 1`, with
the reaction staged in the `OR` form (`World::apply_summon_pre_hits`,
`seru_magic_ticks::summon_pre_hit`). Mushura's is quartered and floored at
`1`. Each of Mushura's and Zenoir's rolls also adds to the readout's value
window `0x801F6980` through the finisher, and the module trades the raw roll
there for the amount it applied; every Mushura roll keeps the readout flag down
until arm `0xC`'s pass raises it, which opens the [value rows](battle-hud.md). PROT 0933's pre-hit stages no reaction
(`0x801F7D2C..0x801F7D3C`), and PROT 0928's stages a flinch at rate `0`
(`0x801F81C8`) whose cues arm `0xF`'s pass then skips, running the row's cue cursor
`+0x1F6` off its eight-slot track (`0x801F8360`), so neither sounds a cue before
the kill. The `0x10` / `0x12` mode the wrapper is called with is read only on
the monster branch, so a summon roll ignores it.

Every one of these rolls is a whole `FUN_801DD0AC`, which calls the finisher
`FUN_801DDB30` on the way out (`0x801DD478`): the spell XP tail and the victim's
spirit gauge run on the raw roll, whatever the module then lands. The pre-hits,
Mule's wave and Ozma's ladder all roll through `World::summon_module_roll`, and
the band's fold banks their XP beside its own hits'.

The fades are the presentation hook's, fired off the image's decoded sites
on the arm timing the director paces ([Presentation calls](#presentation-calls)).
Arms that wait on the creature read what the host feeds: its playing clip,
its node cursor `+0x68` (Gola Gola arms 4..6 and 8 until it reaches
`0x100` / `0x200` / `0x300` / `0x200`, Jedo arm 22 until `0x120` - an
equality in retail, a reach in the port, since the engine's cursor steps in
its own increments), and its loop counter `+0x21B` off the `0xFF` sentinel
(Gola Gola arm `0xB`, Palma arms 8..`0xA`: the clip has reached its park).
The arms that write those words are carried too: the park re-armed (`+0x21B
= 0xFF`, `+0x176 = 0xFF0`; Gola Gola arms `0xC` and `0xE`, Gilium arms
9..`0xB`, Palma arms 8 and 9), Palma's cursor put back on keyframe 15
(`+0x68 = 0xF0`), and Gola Gola's rate ramp (`+0x21D = word >> 4 + 2`). Every
such wait is bounded (`HOST_WAIT_CAP` passes), so a creature the host stops
animating cannot hold the band; with no clip fed the wait passes. Mushura
arm `0xD`'s wait on the creature's tint word `+0x04` passes: the writer that
drains it is not identified.

Mushura's arm `0xD` re-arms its framing every pass on the focus pair
`0x80089118` / `0x80089120` itself, the camera's own focus, so the focus holds
where arm `0xC`'s last glide left it. Framed on the creature, the focus
walks from `(720, 262)` to `(817, 520)` through the arm while retail's holds:
held, the `0x8D` film's camera error reads `0` px against `21.0` framed on the creature, image `.984` against `.978`.
Port: `ModuleCamState::live_focus`. Grade `capture` + docs (the focus trio,
[battle action helpers](battle-action-helpers.md)).

Arms that store the camera globals straight (Barra arms 3..6 and `0xC`, Palma
arms 3 and 4) land each store as a one-frame cut on the origin, the TR z
through the inverse of the tween's prescale. The builder keeps its endpoints in
halfwords, so a stored word past `0x7FFF` lands as a word store beside the cut
(`ArmDirection::tr_z_store`): Barra's arms 3 and 4 store `0xFFFF` (`sw` at
`0x801F6E68` / `0x801F6F3C`), which arms 4 and 5 pull in to `0x800` and `0xC00`,
and as a halfword endpoint it wrapped to `-13109` and the pull ran on past
`-68000`; Meta's arm-6 and Ozma's arms 5..9
TR y stores are not carried. Palma's arm 4 exit stores before it pans: the
pass runs its per-pass stores at the word it reached, then TR x `-0x2000` and
TR z `0x2000` straight (`0x801F7418..0x801F7424`), and only then arms its
`0x160`-frame shot, whose tween sets out from those globals. The director
lands the stores as a drift off the live pose
(`ModuleCamState::live_pitch_tr`), applied ahead of the shot; armed off the
sweep's last pose instead, the pan set out a fifth of the way to the planet
and arm 5's frames filled the screen with it. Two module words are modelled on the director's
`ramp`: Barra's TR z pull and its victim's fall, and Mule's world-anchor Z
`0x80089120`, which the port otherwise keeps no twin of (from `0`).

**A pass's own sums.** A director arm's per-pass arithmetic is one store over the
whole pass, and the port runs a pass as one-vsync ticks (`World::module_pass`), so
two shapes need the pass, not the tick. A test on a word the arm has just added to
reads the pass's sum: Barra's arm 6 adds `(p + 7) >> 3` and tests the sum against
`0xA1` (`0x801F70D4..0x801F7104`), so every vsync of the pass that carries the word
across the line climbs. Tested tick by tick, the `0x8F` film's turn-round pass sinks a
vsync first, and every later pass of the arc stands `352` TR z units short (camera
`2.7` px against `15.2` tick by tick on `--retail-steps`). And a one-shot store beside a rate is not repeated over
the rest of a handing-over pass: Gilium's arm `0xF` exit drops TR y by `0x100` once
(`addiu v0,v0,-0x100` at `0x801F81A8`) beside its `yaw += 4 delta`
(`ArmDirection::rest_drift`); repeated, arm `0x10` opens at TR y `-512` where the
`0x95` film's retail camera reads `-256` (image `.986` against `.966` repeated, on `--retail-steps`).
Grade `disassembly` + `capture`.

<a id="barra-seat-writes"></a>

**Barra's seats.** PROT 0917 carries its victim through the cast, and the
engine applies those writes beside the director (`World::apply_barra_writes`;
`s3` the victim, `s4` the creature, `w` the module word `0x801F934C`). Arm 4's
pass saves the victim's pose and facing and stands it on the stage origin;
arm 5's stores the drop word `0x801F935E = trunc(victim[+0x3E] * 4 / 3)` and
shows the creature at `(0, drop - 0x1000, -0x2000)`. Arm 6 flies the creature
on an arc (`sin((w << 11) / 160) - 0x1000` up, `(w << 14) / 160 - 0x2000`
out) while `w <= 0xA0`, the victim on it from `0x51`, and its pass sets the
victim `drop` under the creature. Arm 9 turns both round a circle,
`z = 2 sin 8w`, `y = cos 8w - 0x1000`, the victim `drop` off it along the
radius, both pitched `+0x44 = 8w`, and its pass leaves them at `y = -0x800`,
pitched `0xC00` into the dive. Arm `0xC`'s pass doubles the creature's rate
`+0x21D` (`sll v1,v1,1` at `0x801F7B84`), so clip `3` runs out into clip `4`
in time; arm 6's pass halves the victim's rate (`0x801F7338`) and arm `0xD`'s
landing gives it back (`0x801F7EA4`). Arm `0xB` lowers both `8 p` a pass and its
pass tints both green (`+0x21C = 8`, the presentation tick's arm 8) and cuts
onto the creature (focus `z = 2 drop`); arm `0xC`'s pass hangs both at
`y = -0x2000` and takes the tint off. Arm `0xD` drops the victim `16 p` a
pass to the ground and flies the creature on `y = trunc(15 sin 12w / 8) -
0x2000`, `z = 0x1000 - 2 drop - cos 12w`, pitch `12w + 0xC00`, which arm
`0xE` continues; arm `0xF` re-runs the target-size framing `FUN_801F0348`
on every pass (`jal` at `0x801F805C`) before its shot reads `ctx[+0x6D0]`
and frames the victim's display pair, draws the creature off, and on its pass puts the victim back on its saved
seat and facing. The pitch is `BattleActor::render_pitch`, composed by both
hosts as `Rx(-pitch)` outside the facing (the frame flip conjugates it).

<a id="barras-sky"></a>

**Barra's sky.** Arm 6's pass arms the colour wash in scanline mode `1`
(`0x801F73D0..0x801F7400`, height `8`, no wobble, alpha `0x80`), so from arm 7 on
the sky is the uploaded page resampled line by line. Its sample origin moves. The
tick keeps two words, `u` at `0x801F9360` and `v` at `0x801F9362`, which arm 0 zeroes
and the arms slide with `p` the pass's scalar times its frame step:

| Arm | Every pass | On the pass |
|---:|---|---|
| 7 | `v += 4p`, `u -= p` (`0x801F7484..0x801F74A8`) | |
| 8 | `u -= p` (`0x801F75A0`) | `v = 0x2000`, `u -= 0x6000` (`0x801F7650..0x801F7664`) |
| 9 | `v -= 4p` (`0x801F76A8..0x801F76BC`) | |
| `0xA` | `v -= 2p` (`0x801F7800..0x801F7818`) | |
| `0xB` | `v -= p` (`0x801F78B0..0x801F78BC`) | `v = 0`, `u -= 0x6000` (`0x801F793C..0x801F794C`) |
| `0xC` | `v += 8p` while the wash alpha it ramps down lasts (`0x801F7AEC..0x801F7AFC`) | |

The tick epilogue (`0x801F8230..0x801F82A0`) stores `u >> 8` as the wash's start
`u` `ctx[+0x285]` and `v >> 8`, clamped to `0..=0x20`, as its start row `ctx[+0x286]`
on every busy pass, and the Done arm stores both `0`. The words are register
arithmetic the presentation decode cannot fold, so the port carries them by hand
(`cast_module_camera::barra_backdrop_scroll`). Drawn from `(0, 0)` throughout, the
sky stands still while retail's slides down and back, and arms 7 to `0xB` of the Gobu
Gobu film (`0x8F`) read `.75` to `.92` on retail's steps; with the scroll they read
`.97` to `1.00`.

Barra's seek leaves on arm 1's way out. The arm climbs TR y to `0x800` over some hundred
and thirty passes (`slti` at `0x801F6CF8`), then tests the side-band stage `ctx[+0x276]` and
seeks (`jal 0x8003EAE4` at `0x801F6D5C`), and arm 2 polls the read (`jal 0x8003F2B8` at
`0x801F6D7C`) before it seats its three records: a `0x8F` recording holds arm 2 four frames.
The port issued the seek as arm 1 opened, as it does for a module whose seek arm opens on the
call, so the drive was long done and the poll never held, four passes and four `rand()` words
short of retail's from arm 2 on, on every seat. Issued on the pass that leaves arm 1
(`World::module_seek_on_arm_exit`, as PROT 0905's), the film's seek seat settles and the
`0x8F` film holds retail's words to the end of the cast on retail's steps (`.9868` for
`.9828`, arm 8 `1.000` for `.974`). Grade `disassembly` + `capture`.

The climb's gate reads the TR y global itself (`lw a1,0x4(0x800840B8)` at `0x801F6CF0`).
Arm 1's first climb lands on the pass whose walker stores arm 0's one-frame cut back on its
endpoint, so that climb is spent and the arm climbs `128` more times, leaving at TR y `2048`
and pitch `3584`. The port's module-side mirror (`ModuleCamState::tr_y`) kept the spent climb
and let the arm go a vsync early at `2040` / `3588`, an offset the rest of the cast held; the
mirror now reads the battle camera's TR y on every tick, and the `0x8F` film's camera holds
retail's pose on every paired row. Grade `disassembly` + `capture`.

Barra's dive parts ride on the seats, not the poses. Arm `0xB` seats five records at
`z = -2 * word` (`0x801F7998..0x801F79B8`), and the word is the creature seat's own `z`,
which arm 6 walked back by it: a `--retail-parts` recording holds the five, and the
streak rings the fifth's stager calls seat through arm `0xC`, at the seat's `456` where
the display pair, carried ahead by the flying clip's root, reads `503`. The port read the
pair, and every streak of the dive stood `47` units off retail's round a camera that
sits among them (arm `0xC` `.961` on retail's steps, `1.000` on the seat). The first
four of those records are kept in the handle block `0x801F932C`, and arm `0xC`'s pass
and every pass of arm `0xD` copy the victim's position trio `+0x34..+0x3B` over each
(`lwl` / `lwr` off the victim, `swl` / `swr` to the handle's `+0x14`,
`0x801F7BA0..0x801F7C30` and `0x801F7D34..0x801F7DC4`): the cone falls with the victim
from `-8192` and stands round it on the floor. Left on their seat the four hung in
the sky over the creature (`World::barra_dive_parts_on_victim`; arms `0xD` to `0xF`
`.956` / `.946` / `.983` to `1.000` / `.990` / `.999`, the `0x8F` film `.987` to `.999`).
Grade `disassembly` + `capture`.

The module's stage byte `ctx[+0x278]` is ported by hand too
(`cast_module_camera::barra_stage_byte`): `2` on the passes of arms 2, 4 and `0xC`,
`3` on arm 3's, and `3` in arm 6 only on the passes whose arc word has reached
`0xA1` (`slti` at `0x801F7100`, the store at `0x801F71F4`). Fired at arm 6's entry,
as a decoded store is, it took away the dimmed ground retail keeps through the
first half of the arc.

The white pulses over arm 7 are the clouds. The emitter `0x801F8B18` calls stager
arm 1 once a pass (`SLOT_B_HOOK` then `WAIT 1`), and arm 1 seats one of four records
`0x801F8B40` / `0x801F8B78` / `0x801F8BB0` / `0x801F8BE8` by the module word
`0x801F9364`, stepping it `(w + 1) & 3` (`0x801F83DC..0x801F848C`). The four are one
record but for their texture band: each draws a quarter of the cloud page (`v`
`0..63`, `64..127`, `128..191`, `192..255`) as a `0x800`-wide sprite flying at the lens
for `31` vsyncs. The frame whitens as a sprite of the cycle reaches the lens, so the
pulse comes once every four passes: twelve vsyncs at step `3`, sixteen at `4`, and
irregular because retail's arm-7 frames run a mix of the two. Its phase is the pass
count since arm 6's pass seated the emitter, which is why it follows the frame step
and not the `rand()` stream: on the engine's own steps the pulses drift a frame or
two off retail's and arm 7 reads `.75`; on `--retail-steps` they land pair for pair
and it reads `.995`.

<a id="the-victims-display-pair"></a>

**The victim's display pair.** A few summon shots focus on the victim's display pair
`+0x3C` / `+0x40`, the live pair plus the pose's facing-rotated centroid, rather than on
the live pair `+0x34` / `+0x38` the walks and headings read: Barra's arm `0xF`
(`0x801F8068`), Aluru's damage-path framing of arms `0x13` / `0x14` (`0x801F873C`,
`0x801F87D4`), Swordie's arm 9 and settle arm (`0x801F7980`, `0x801F7A9C`), and Zenoir's
arms 9 and 10 (`0x801F7874`, `0x801F7984`; arm 10 also stands the creature on the pair).
The two part ways when a clip carries the body off its seat. Barra's knocked-down victim
lies about `370` units from its live pair in arm `0xF`, and framed on the live pair the
camera stood inside the body: the arm read `.630` on the Gobu Gobu film, `.941` on the
display pair. The directors take the pair as `ModuleCamState::victim_body`, which the
host feeds every summon director as it does the capture directors. Grade `disassembly` +
`capture`.

**Spawns.** Each module's `FUN_80021B04` / `FUN_80050ED4` calls are seated on
the pass their arm makes them (`cast_module_camera::creature_arm_spawns`,
`ModuleProfile::stages_spawns`), with the record its `a2` names and the
point, angles and scale its `a0` / `a1` / `a3` carry. The table is read off
each image's disassembly: a straight-line walk of every arm from its entry
(the stack trios the prologue zeroes, the halfword stores into them, the
`lui` / `addiu` of the record), with the loops (Gilium's rings, Meta's ten
steps, Ozma's columns, Horn's party loop) and the seat-relative points read
by hand. A few calls run on every pass of their arm, held or not (Mushura's
rampage, Jedo's sparks, Ozma's flames). Two kinds of point are not carried:
a `rand()` spread (seated at the spread's centre) and a height off the victim's
`+0x3E` (Barra arm `0xB`, seated at `z = 0`). Mule arm 17's five calls stand
on the live camera focus at the TR z global as the scale
(`SpawnAnchor::CameraFocusTrZScaled`), whose `0x380` sphere draws on the
wrapped halfword lanes of [the camera-relative node matrix](renderer.md#camera-relative-nodes-fun_8001cf50). The records only a module's
own stager seats (reached through a part's op-`0x20` call) are seated whole on
the stager's first tick, except where the stager is ported and runs off those
calls.

**Horn's stager** `FUN_801F7EA4` is the ported one
(`cast_module_ticks::horn_stager_spawns`). Arm 0's record `0x801F857C` runs
a `0x4000`-pass loop (op `0x18`) of an op-`0x20` call to arm 0 and a wait of
`0x0B` (op `0x09`), and each call seats four sparkle triples `0x801F859C` / `0x801F85FC` /
`0x801F865C`: a base angle `rand % 1024` and, a quarter turn apart, a radius
`rand % 6 + 20` and a jitter `(rand % 4096) / 5`. Each record's halfwords
`+6` / `+8` are overwritten with the spoke's `trunc(sin * r / 4096)` /
`trunc(cos * r / 4096)` before the seat, and the seat stands at `-64` times
those, depth `0x800`, on a stack trio rather than the caller's point
(`0x801F7EFC..0x801F80B4`). `horn_summon_mid_cast` (arm 2, the stream wait)
holds twelve of each live, three calls' worth. Arms 1 and 3 seat three wisps
each with the Freed-shaped wait / spin / length / radius / roll pokes, arm 3
three point pairs more; arms 2, 5 and 6 one record each on the caller.

Against a retail Horn cast (PCSX-Redux, RAM written mid-arm), the engine's
live parts match record for record: in arm 4 the stager's loop record, its
three sparkle records twenty or fourteen each, arm 3's six pool parts and a
dozen wisps `0x801F8900`; in arm 9 the nine records arm 4 and arm 8 seated,
`0x801F8BEC` ten or eleven times. Arm 9's camera matches too (pitch `0`, yaw
`0`, TR y `0x158C`, TR z from `0x200` scaled, `+16` a vsync).

**Horn's ring of glows** is arm 6's loop (`0x801F7148..0x801F7330`):
sixteen passes of four calls, `0x801F8C44` / `0x801F8CA0` twice each, every
call on the arm's zeroed stack trios. Pass `k` reads the SCUS sine pair at
angle `0x100 k` (byte offset `k << 9`) and writes into the part each call
hands back `+0x3C = trunc(sin / 768)` and `+0x3E = trunc(cos / 1024)` for
the first call of each record, `/ 384` and `/ 512` for the second
(`mult 0x2AAAAAAB` with `sra 7` / `sra 6`; `addiu 0x3FF` / `0x1FF` under a
negative, `sra 10` / `sra 9`). The sixty-four camera-relative glows (`+0x52
= 0x580`, world `(0, 0, 0x100)`) then drift out on sixteen spokes at two
speeds through the motion block. A retail capture in arm 7 holds all
sixty-four, each record thirty-two times, with exactly those drifts
(`cast_module_camera::horn_ring_drift`). Seated once per call site, the
engine drew four glows stacked in the centre: the one green disc.

The drifts are small, and the motion block truncates per part tick
(`(v << 12) * delta >> 18`), so the glows only move when the parts tick on
the battle pass the way retail's do: one part tick a battle frame, the delta
`step * 8` (`World::summon_fx_pass_vsyncs`). Ticked every vsync at the
one-vsync delta, a drift under `8` never moves. Retail runs Horn's arms 4
to 10 at step `4`, so a glow there moves `trunc(v / 2)` every four vsyncs;
the engine's step-`2` frame moves it `trunc(v / 4)` every two, the same
rate for the even drifts and short of it for the odd ones. The mode-3 HSV
adds and the mode-4 scroll countdown take the pass's span on both part lists,
the summon scene's and the effect-script table scenes'
(`World::queue_battle_part_scrolls_over`).

Arm 9's close-up is filled by the creature itself: the crystal blades are
its mesh (CLUTs `0x7980..0x798B`, texture page `0x37` in the ordering
tables), not the fans. Which pose they stand in is a clip commit. Arm 8
stages clip `1` with the `+0x1DC` bump (`+0x1DA` and `+0x1DC` both `+1`,
`0x801F750C..0x801F7524`), so it cuts the idle at once; arm 9 then stores
`2` into `+0x1DA` bare on every pass (`sb v0,0x1da(s4)` at `0x801F7590`),
and a bare byte waits for the playing clip's natural end. Retail RAM
through arm 9 holds `+0x1D9 = 1`, `+0x1DA = 2`, `+0x1DC = 0`, rate `4`,
the cursor climbing `8` to `280`: the close-up is clip `1`'s wing spread,
and clip `2` takes over in arm `0xA`. The engine carries both
(`ModuleCamState::creature_restage`, PROT 0930 among the clip-gated modules
of `module_creature.rs`).

Their draw state matches too, part for part, once each is paired by age (its
wait word): the `+0x9C..+0xCC` block, draw kind `+0x56`, render mode `+0x5A`
and the camera-relative word `+0x52 = 0x580` (op `0x15`). Arm 9's crowns
`0x801F8BEC` (mode `0x18`: shape 3, thirty-two columns, phase `4`) grow
their radii `+0xB4` / `+0xB6` twelve units apart from crown to crown on
both sides, and its fans `0x801F8B0C` / `0x801F8B68` (mode `0x10`: shape 2,
eight columns, radii `0x100` / `0x2000`) sit `0x2000` ahead of the eye on
both. Retail's ordering tables draw those fans as eight packets each running
off every edge of the screen, the crowns as rings of thin spokes over the
whole frame. Built from the same RAM words, the engine's meshes project onto
those packets corner for corner (within a pixel of the GTE's rounding): each
fan packet is a thin spike, one corner on the eye axis and one `0x2000` out,
and the crowns' and the `0x801F8964` ring's corners land where retail's do.
What dimmed them was the arm's armed wash (`FUN_8004695C(0x202020)` every
pass), composited over the finished frame instead of under it
([the armed wash](#presentation-calls)). Retail's fans also hold a
non-zero `+0x22` (the keyframe cursor, `0x1BC0`) that no renderer reads:
the node matrix is `FUN_80026988` of `+0x24..+0x28` alone, so the port's
node rotation takes the banks and nothing else
(`effect_ribbon::node_rotation`). Some parts with draw kind `0` carry
a non-zero block in retail and a zero one in the engine; nothing draws from
it, and it reads as words a previous actor left in the reused slot.

The stagers of PROT 0914..0917, 0919, 0921, 0928, 0929 and 0931..0933 run
the same way (`cast_module_ticks::creature_stager_spawns`, arm by arm off
each image's second dump). Most arms seat one record on the caller; the ones
with more shape are Gola Gola's arm 3 (thirty-two copies turned `0x80` apart
about the caller's heading), Barra's arms 0 / 2 (a record per call argument)
and arm 1 (four records in turn off the module word `0x801F9364`), Iota's
`rand()` spoke, Palma's arm 4 (forty-eight records scattered off `rand()`
over a far plane) and arm 5 (an eight-ray fan), and Mule's `rand()`
scatters (arms 0, 1, 4) and ray fan (arm 8). Mule's arm 3 seats nothing: it
is two additive screen fades over one rewritten template
(`0x801F8E30..0x801F8EAC`), black to white over `0x20` frames and then, after
a `0x20`-frame delay, white to black (`MULE_STAGER_FADES`), carried on the
same stager-fade seat as PROT 0912's arm 6.

The stagers of PROT 0918, 0924, 0925 and 0934 do more than seat on the
caller, and run off the same calls
(`cast_module_ticks::late_creature_stager_spawns`):

- **PROT 0918 (Kemaro)**: arm 0 seats `0x801F8C40` and keeps its handle in
  `0x801F92C4`; the module's arm 4 lifts that part `6 * scalar * step` a
  battle frame to `-0x800`, ahead of its countdown gate
  (`0x801F712C..0x801F718C`). Arm 1 seats one record, arm 2 sixteen copies
  rolled `k << 8`. The tick's own arm 13 seats the bite's ring and cross on the
  creature's display trio (`addiu s1,s3,0x3c` at `0x801F7CF0`), at the jaws, and
  arms 15 and 16 walk the spear a whole pass's step ahead of their gates, the
  leaving pass included (`0x801F7FF4..0x801F8004`).
- **PROT 0924 (Ultimate Rave)**: one record on the caller per arm.
- **PROT 0925 (Spikefish)**: arm 1 turns its caller's roll to
  `rand % 1025` plus a quarter turn off the table `0x801F8008` and seats on
  it. While the module sits in arm 7 with fewer than sixteen ring parts it
  also moves the caller onto a circle of radius `rand % 129 + 0x40` at
  `z = 0x200` and seats a ring part there, kept in the handle table
  `0x801F809C`; arm 7's pass halts every one of them. The arm writes into
  its caller, so the engine runs it inside the caller's op-`0x20` step and
  seats what it returns right after that part tick, as every part-called
  stager's seats are ([below](#part-called-stager-arms)).
- **PROT 0934 (Ozma)**: arm 0 seats three records on the caller's `+0x3C`
  trio. Arms 1..3 scatter sparks `0x801F9E28` and bolts `0x801F9F2C` off
  `rand()`, each with a random wait `+0x54`; arms 1 and 2 grow their volley
  with the word `0x801FA410` the module zeroes in arms 0 and 10.

Their records leave the module's whole-set seat.

<a id="ozmas-close-up-is-drawn-whole"></a>

**Ozma's close-up is drawn whole.** Arms 7 and 8 fly the camera along the
shell, and a retail frame there shows a straight-edged block of dark scales
over a pale lower shell, which reads like a row of quads cut out. Nothing is
cut. A retail ordering table of arm 7 (a RAM image, `ot-raster.py`) holds
the creature's `GT3` packets on CLUTs `0x7980..=0x7987` in buckets
`285..=572` with none past the GPU's size limit, and rasterised alone they
draw the whole shell, seams included: the block is the nearest plate,
painted last. The pale wash is the stager's sparks `0x801F9E28`, additive
`GT4` billboards on CLUT `0x76C0` about `110` pixels across, linked at their
own view depth (`+0x34 >> 4`, buckets `288..=368`) and so painted over every
shell packet behind them. The engine's shell and sparks match that table
part for part and count for count (`parts.csv` on both sides; the sparks'
level, rise and frame walk agree tick for tick). What differs between a
retail frame and an engine frame of these arms is where the volleys fall,
which is `rand()`.

Palma's arm 1 holds on the side-band token `ctx[+0x276]`
(`0x801F6D58..0x801F6D60`, [The side-band token](#the-side-band-token)): its
four-slot read outlasts most of the sustain, and with the stage cleared at
once the arm-3 / 4 sweep ran a sustain early. Palma's arm 7 holds until the
creature plays clip `2`, which arm 6 stages bare (`sb v0,0x1da(s4)` at
`0x801F7828`): retail commits it at the end of clip `1`, so the creature seat
waits for its clip's boundary there as PROT 0907..0909 and 0913's do. Palma's
arm 3 stores the stage byte `3` once its word has climbed to `scalar << 7`
(`sb a1,0x278(v0)` at `0x801F6F1C`, `a1` the phase byte the switch loaded),
so the stage drops away under the starfield its scanline wash draws from arm
3 to arm `0x11`; the decoder reads that store with no value
(`cast_module_camera::palma_stage_byte` carries it). Barra's
arm `0xD` steps the countdown word by `p / 8` a pass as the creature arcs
(`0x801F7CB0..0x801F7CE0`), and arm `0xE` climbs on from that value to
`0x56`, a third of its length from zero; arm `0xE`'s pass puts the creature
into the defeat fade (`+0x21C = 2`, `+0x225 = 2`, `0x801F7FE4..`), so it is
gone when arm `0xF` frames the struck row.
Horn's arm 0 re-seats the party for the whole cast (`0x801F6B94..0x801F6C68`): each
seat below `ctx[+0]` keeps its pair and heading in module words, then stands at two
thirds of its formation point's `x` and half its `z` (the SCUS table `0x800775E0`, a row
of three 8-byte entries per party count, both quotients toward zero), facing `0`. Arm
`0xB`'s pass puts them back (`0x801F7D3C..0x801F7D88`) before its cut reads the caster,
so the closing shot frames the caster's own seat. A lone Vahn stands at `(200, -400)`
through arms 1..`0xB` (a recording's `body.csv`), and every record arm `0xA` seats on him
with him. Seated where the fight left him, arm `0xB`'s burst stood a hundred units off
retail's in the frame, and the `0x9C` film's arm `0xB` read `.893` on every seat; re-seated
it reads `.998` on `--retail-steps --rand-track` (`World::seat_party_for_horn`,
`ModuleCamState::caster_saved`). Grade `disassembly` + `capture`.
Horn's heal arm `0xA` cures as well as it heals: the loop over every seat below `ctx[+0]`
stores `+0x14C += max - hp`, then clears the status word (`sh zero,0x16e` at
`0x801F7ACC`) whatever it held, first reloading the seat's palette row and raising its
limb bytes `+0x220..+0x223` for a Stone or Rot bit (`andi 0x3C` at `0x801F7A50`).
Without it a Venomed or Stoned member would keep the ailment through the
summon; the port clears each seat's status list on the arm's pass
(`World::horn_cures_the_party`), and the summon walk compares it. Grade `disassembly`
+ differential.
Mushura's arms 0 and 1 show the latched victim the band's freeze hid
(`World::apply_mushura_writes`). Horn's seat visibility is carried
(`World::apply_horn_writes`): arm 1 shows
the party, arm 3 seats the creature hidden and arm 4 shows it white
(`+0x04 = 0x3FFFFFFF` under the idle tint state, which eases it back), arm
8 hides the party for the rise, and the heal arm `0xA` shows the party
again. Arm `0xA`'s pass does not hide the creature: it relights it for the
closing burst, `+0x04 = 0x3FFFFFFF`, `+0x0C = 0x1000` and `+0x21C = 0xFF`
at `+0x36 = 0x480`, `+0x38 = -0x200` (`0x801F77A8..0x801F77EC`). The
`0xFF` byte is the tint machine's hold state and leaves the white word
drawn; a retail capture in arm `0xB` holds that word on the creature seat,
and the white crystal silhouette fills arm `0xB`'s frames until its own
pass zeroes the word (`0x801F7D04..0x801F7D10`). Palma's monster-row visibility is carried for its opening
(`World::apply_palma_writes`): arm 1 shows every living monster of seats
3..6 on each of its passes, held or not (`+0x21C = 0`, `+0x04 = 0x20080200`,
`0x801F6CFC..0x801F6D48`, ahead of the side-band token gate), so
`palma_summon_mid_cast` frames the row standing while the stream fills, and
arm 4's pass hides it (`0x801F73BC..0x801F73FC`) as it seats the creature.
Arm `0x11`'s exit puts the creature into the defeat fade (`+0x21C = 2`,
`+0x225 = 2`, `0x801F7CA4..0x801F7CB0`) and seeds arm `0x12`'s `96 * scalar`,
whose exit zeroes the creature's word (`sw zero,0x4(s4)` at `0x801F7D70`): the
creature is gone by the time the meteors fall. Until the creature's pool sat in
retail's texture slot 2 the port drew it on a slot of zeroes and the missing
fade did not show.
The rest of the row's choreography is carried too, on seats 3..6. Arm 0
parks each living seat's ground trio and facing (`0x801FA0A8` /
`0x801FA0C8`) and pulls its ground pair to an eighth (`sra 3` into
`+0x34` / `+0x38`, `0x801F6C44..0x801F6CF0`). Arm `0xE`'s pass re-shows the
living row on the far plane (`+0x38 = -0x4000`, facing `0`) and marks a
dead seat by bumping a zero facing to `1` (`0x801F7F3C..0x801F7FD0`). Arm
`0xF` holds the living row on that plane every pass, hides every seat
once its word is under `0x1C1` (after the pre-hit), and on its pass lights
each unmarked seat with the colour word `0x3C0` under the soft-red tint
state `7`, standing it at `+0x38 = |+0x34| / 4 - 0x400`
(`0x801F82CC..0x801F8370`); arm `0x10` keeps that stand every pass and arm
`0x11`'s pass hides the living row. The hit arm `0x13`'s pass puts each
living seat's parked trio and facing back, turns it away from the creature
(`FUN_80019B28` plus `0x800`) and shows it lit `0x3C0`
(`0x801F892C..0x801F8B40`). Not carried: the render node's colour word
`+0x74 = 0x00F00000`, the `+0x1F6` cue cursor arm `0xF` stores, and the
node yaw `+0x26` arm `0xE` zeroes, which the anim tick's copy of `+0x46`
overwrites. Arm `0x10`'s node cursor store is carried: every pass pins each standing
monster at `+0x68 = 0x10` (`0x801F8474`). Arms `0xB` and `0xC` tip the creature
nose-up every pass, pitch `+0x44 += (scalar * step) >> 1` (`0x801F7C60`,
`0x801F7D0C`).
Gilium's arm-21 rings are its stager's arm 2, which seats `0x801FA414` on the caller
(`lhu a3,0x72(v1)` at `0x801F8C94`) from inside the caller's move-VM step: the emitter
`0x801FA3FC`, a seventeen-pass loop of the op-`0x20` call and a wait of `0x0B`. Arm 21's
pass seats the emitter, whose own seat run makes the first call, so retail's first ring is
seated ahead of that frame's part-list walk and takes its first `+0x100` level step on the
pass arm 21 opens (a `--retail-parts` recording holds it at `256` on arm 21's first
vsync). Run on the module's next tick, a battle frame late, Gilium's stager calls
stand every ring one step small and dim through the arm (`.789` on every film seat). The port
seats arm 2's ring on the caller's frame, reached by the walk where its caller has a
node behind it (`SummonScene::seat_walk`); arms 0 and 1, which write the module's context,
stay on the tick. Arm 21 of the `0x95` film reads `.996`. Grade `disassembly` + `capture`.

Neither stager record stands before a part calls the stager. Arm 0's bowl `0x801F9450`
(`FUN_80021B04(caller+0x14, caller+0x24, 0x801F9450, 0x1000)`) and arm 2's ring are seated
by the stager alone, and its first arm-0 call comes from a part of arm 5. The port's pager
seats every record of a creature module that no arm names, and it did not know these two
as the stager's (`creature_stager_records`), so it stood the bowl's orange dome over the
sky from arm 1 until a halt took it, where a `--retail-parts` recording first holds the
bowl on arm 5. Arm 2 of the `0x95` film reads `1.000` for `.872` on both the plain and the
`--retail-steps --rand-track` seats. Grade `disassembly` + `capture`.

Juggernaut's last arm (28, `0x801F81D8`) zeroes the yaw ladder `ctx[+0x6DA]` on its way
out (`sh zero,0x2(t3)` at `0x801F82CC`), so the Done band's case 6 frames the caster from
`0`. Left at the body's value, the port's exit camera swung `222` yaw units a pass off
retail's (the `0x99` film's camera error `46.8` px to `0.1`). Grade `disassembly` +
`capture`.

PROT 0927 (Juggernaut) has the same shape: its stager's spawn arms seat from inside the
calling part's step, so the port seats them on the caller's frame too, while the fades,
the shake word and the row sweep the same calls make stay on the module's tick
(`World::run_juggernaut_stager_calls`). On the `0x99` film arm 12 reads `.989` against
`.889` and arm 27 `.947` against `.836` on `--retail-steps --rand-track`, the cues alike.
Grade `capture` (the seat path is the one the disassembly gives the other stagers).

Gilium's creature flight is carried (`World::apply_gilium_writes`): arm 3's
pass seats the creature at `(0, -0x100, -0x800)`, each held pass of arm 4
flies it `24` a frame delta along `+0x38` and `2` down `+0x36`
(`0x801F6E30..0x801F6E58`), the draining pass included, so it lands at
height `0`; and arm 4's pass stands it at `+0x38 = 0x400` (`0x801F718C`),
the point a retail cast holds from arm 5 on. Arm 3 also zeroes the
creature's colour word (`sw zero,0x4(s6)` at `0x801F6DD8`), which the tint
pass's decay arm eases back up to neutral, and its render node's scale
`+0x72` (`0x801F6DDC`), which arm 4 grows `32 * delta` a draining pass and
stands at `0x1000` on its exit (`0x801F71A4`): the creature fades and swells
in through the portal. The battle draw `FUN_80048A08` scales a body's matrix
by that word (`0x80048ABC..0x80048AF8`), and both hosts carry it
(`BattleActor::render_scale`). Arm 3's stores run on the pass that seats the
creature, after the installer, so the engine makes them in the seat arm
(`module_seat_arm`). Arm 4's creature-anchored spawns
(`0x801F7118..0x801F7168`) seat on the landed height `0`, and arm `0xB`'s
pass hides the creature for the rest of the cast (`0x801F7D38..0x801F7D40`).
The stager's arm 0 seats the fire bowl `0x801F9450` on its caller, the ring
rising from radius `0x800` at the floor to `0x1000` at height `-0x400` that
fills the frame from arm 5 on, and its arm 2 seats `0x801FA414` at the
caller's scale (`cast_module_ticks::gilium_stager_spawns`). Its arm 1 halts
arm 8's last three parts (slots 12..14, `0x801FA4A8..0x801FA4B0`) and spawns
an additive grey `(0x80, 0x80, 0x80)` fading to black over `0x80` frames
(`0x801F8C08..0x801F8C84`, `cast_module_ticks::GILIUM_STAGER_FADE`): the
grey the beam's flash leaves over arm 11, which a retail RAM read in that
arm holds as the one live fade beside arm 10's two still-delayed ones. Arm 0 parks the
bowl's handle in slot 22 of the module's handle table `0x801FA478`
(`0x801FA4D0`), which arm `0xB`'s halt loop walks with the tick body's own
parked parts ([presentation calls](#presentation-calls)), so the bowl goes
with the ring and the arm-8 and arm-`0xA` parts and the frame returns to the
stage. Its stage
byte is carried by hand (`cast_module_camera::gilium_stage_byte`): `0` in
arm 0, `2` on the passes of arms 3, 4 and `0x11`, and the stager's arm 0
(`FUN_801F8B90`) stores `3` on the op-`0x20` call of the part that reaches
it, which a retail cast makes partway through arm 5. Run off the module's
phase instead, the stager's `3` dropped the stage from the cast's first
tick. Mule's monster-row visibility is carried too
(`World::apply_mule_writes`): arm 1 shows every living monster on each of
its passes, held or not (`0x801F6D04`, ahead of the stream-token gate),
arm 0 re-seats the row on the alternate-family seat at half `x` and half
`z` less `0x226`, facing `0x800`, and the last arm puts it back
(`World::mule_row_seat`); arm 16 lifts each monster its wave front has
passed to `+0x36 = -0x100` and rolls it `16 * step * scalar` a pass about
its forward axis (`+0x48`, which both hosts draw as `BattleActor::render_roll`),
and strikes each idle one it has passed on every pass (the walk covers every monster seat, so a fallen one, like any seat the wave skips, has its staged clip `+0x1DA` cleared): a third of the
summon roll (`rand() % 16 + 16` when that is zero) plus `rand() % (hit / 8 +
1)`, clamped to `HP - 1`, its popup up and its reaction staged, with the
readout flag `0x8007B64C` cleared so the combo cluster stays shut
(`World::mule_wave_hit`, `0x801F7DD8..0x801F80A8`). The wave stages each
struck monster's `+0x1EF` (else `+0x1F0`) with no `+0x1F2` test, so the row
flinches rather than falls; with the knockdown clip the port staged before,
the monster's root motion carried it twice as far as retail's. Arm 5's pass
hides the row, arm 11's shows it again turned to the party at half its
render scale and half its rate (node `+0x72 >>= 1`, `+0x21D >>= 1`,
`0x801F75BC..0x801F75E0`), arm 16's pass hides it and doubles the scale back
(`0x801F842C..0x801F8460`; arm 17 opens at `0x801F8488`), and the hit arm 18
shows the monsters it strikes and doubles their rate back
(`0x801F888C..0x801F8898`). The creature takes three stores: arm 11's pass lifts
it to `+0x36 = -0x100`, arm 14's lights it white and holds the word
(`+0x04 = 0x3FFFFFFF`, `+0x21C = 0xFF`, `0x801F7AB0..0x801F7AF0`), and arm
16's hides it (`0x801F83C4..0x801F83D0`). Mule's arms 1..4 also push the
anchor `0x80089120` under arm 0's landed cut, which the view builder reads
every frame, so the director re-arms that cut on the moved anchor each
pass; without it the row filled the screen where retail frames it small in
the distance. Mule's arm 1 waits on the side-band applier stage
`ctx[+0x276]` and arm 2 on the band timer; the stage stays up for the
engine's stand-in for the applier's reads
([The side-band token](#the-side-band-token)), so the two arms split their
sum as retail's do. Mule's part kills are carried by their parked handles
(`cast_module_camera::mule_arm_kills`): arm 12 halts arm 3's bubble volley,
arm 14 arm 12's three creature-borne parts, arm 16 arm 15's far parts and
arm 14's glows, arm 19 arm 17's spray, and arm 16 zeroes the loop counters
of arm 14's two CLUT-cell cyclers so each runs out its loop and halts
(`0x801F82A8..0x801F82C0`). Arm 16's exit frames a lone target on its own
`+0x34` / `+0x38`, unnegated, at ten times its body radius (at most
`0x1800`). Mule's per-pass tail (`0x801F8B08..0x801F8BF8`) points the
scanline backdrop's sample origin at the live camera once arm 9's pass has
set the word `0x801F9A84`: `ctx[+0x285] = -((yaw & 0xFFF) / 8 + TR x / 24)`
and `ctx[+0x286] = pitch / 16 - (TR y - 0x400) / 48`, clamped to
`0..=0x20`, so the underwater backdrop pans as the shots turn
(`cast_module_camera::mule_backdrop_origin`; four retail RAM reads in arms
15 and 16 hold exactly those values). Palma's tick epilogue
(`0x801F8C78..0x801F8E30`, every pass) does the same off three words of its
own: a turn `0x801FA0D4` stepping `p / 4` a pass, and `u` `0x801FA0D8` and
`v` `0x801FA0DC`, which arm 0 zeroes and arms 3..6, `0x10` and `0x11` slide
by their own shares of `p`. It stores `(u & 0xFF) + sin(yaw) / 16 +
sin(turn) / 64` into `ctx[+0x285]`, `(v & 0xFF) + sin(pitch) / 16 +
cos(turn) / 64 - TR y / 64` into `ctx[+0x286]`, unclamped, and turns arm 2's
planet record (handle `0x801FA0E0`) by a roll `+0x28` built off the same
angles (`cast_module_camera::PalmaSky`). The epilogue reads the camera after the
pass's whole `k * delta` of moves, so the port stores the origin again once
`World::module_pass` has run the pass's last tick; six RAM reads of a Meteor
Cluster recording hold the stored bytes exactly, and the two per-line arrays
`ctx[+0x32E]` / `+0x4EE` read zero in each. Arm 3 stores the amplitude
`ctx[+0x27B]` from `t0`, the `2` the dispatch tree loads in a branch delay slot
on the way into the low arms (`li t0,0x2` at `0x801F6A9C`), which the decoder's
arm seed does not carry; the hook stores it by hand. Mule's arm 14 seats its last four parts on
the creature's display trio `+0x3C` (`SpawnAnchor::CreatureBody`), and arms
15 and 16 copy that trio over two of them on every pass
(`MULE_CREATURE_RIDERS`), so the two camera-facing domes ride with the
creature: seated on its floor point instead, they sat low in the frame and
the backdrop read dark under them. Mule's creature swims in on clip `1`:
arm 5 calls the seat installer `FUN_801F19EC` and then bumps `+0x1DA` and
`+0x1DC` on the same pass, the cuts of arms 6 and 7 set its cursor to `0x78`
and `0x20` (`sh` into the node's `+0x68`), and arm 9's bare `+0x1DA`
decrement leaves clip `0` to the swim-in's natural end, deep in arm 11. The
host seats the creature after the tick that asks for it, so the director's
creature writes wait for the seat rather than land on the installer's resets
(`World::apply_seru_seat_writes`), and the seat applies them on the pass that asked
([the seat pass](#the-seat-pass-ticks-the-new-node)). Arm 15's `0x801F9398` is a VRAM-rect
scroller (op `0x1E`, rect `(0x2C0, 0, 0x3F, 0xFF)`, one halfword a step):
it rolls page `0x2B`, the swirl texture the caustic nodes sample. Through arm 15
the replay's rect matches retail VRAM reads exactly. In arm 16, where retail's
frames overrun their step most, it stands `9` and then `12` halfwords off,
which is most of that arm's low score. Arm 4's exit seats the bubble emitter `0x801F9194`, which
calls stager arm 1 from its seat run and from each walk step after: two volleys of twenty-four
on its first frame, one a frame for the next two. Each bubble is a kind-`4` sprite stepping one
of eight texture frames a pass (`+0xA8` by `0x20`), and all forty-eight of the first frame stand
one step along at its end ([a part seated during the walk](move-vm.md#a-part-seated-during-the-walk)).
With the second volley a frame behind, arms 5 and 6 read `.825` and `.923` on every seat; walked
with the first they read `1.000` and `.998`. Grade `capture`. Otherwise not carried by any of them:
the writes to the other seats (the monster row's hiding, orbits and
restore, Mushura's walk and steering, Barra's seat swaps and arcs), the
other modules' stage words `ctx[+0x27A..+0x286]` beyond what the
presentation hook decodes, the camera block `0x80083FF8`, and pad rumble. Jedo's kill is the host's
(`World::apply_summon_body_writes`): on a fight that is not scripted arm 29
makes no damage call and arm 30 breaks every living monster up and kills it.

**Dead seats fade.** The row polls wait on every dead monster's colour word
`+0x04` draining in the defeat fade. Two ways a dead body stood lit outside
it are closed in the tint pass: the fade gate compares the committed clip
against the cached knockdown entry `+0x1F1` itself (a knockdown committed on
the action channel, as a seat seeded dead from retail RAM carries it), and a
dead, idle, lit monster the death arm never reached - a hit on a seat a
module had frozen - enters the fade. That stand-in waits eight passes: a
kill's HP lands passes before the knockdown commits (four on Gimard's), and
a body put into the fade there drains to black first. A seat whose colour
word reads zero does not tick (`0x800474D4..0x800474E0`), so the knockdown
held on its frame `31` of `36`, never reached its natural end, and the
death arm with its defeat cue `0x0D` (`0x8004B27C`) never ran: the
Gobu Gobu films of Gimard, Iota, Barra, Slippery and Gizam lost the cue
retail plays in the cast's last arm, and Gimard's arm 12 read `.618`
against `.943` with the knockdown played out.

**The band lets go of a stalled module.** A module still busy
`SUMMON_LINGER_STALL_FRAMES` ticks after its outcome is held on a poll the
engine cannot answer - a dead seat whose defeat fade never runs, so its
colour word `+0x04` never drains to the zero the row polls wait for - and the
summon stager's Linger phase ends the band anyway. The bound is twice the
longest post-hit tail a ported module runs (Palma's settle arm `0xC8`).

### PROT 0942 (Power Up)

`cast_module_camera::power_up_camera` carries the `0x52` body (`0x801F7D34`): the
charge record and a twelve-frame shot on arm 0, then a slow `0x100`-frame pull-out
under the `+0x21C = 7` tint that reads as the caster turning red. The message bar
goes up through the [presentation decode](#module-notes) off the image's own
`FUN_801D8DE8` call, on the pass that leaves arm 0.

### PROT 0947 (V-Windhash and Neo Windhash)

The caster winds up and swings a blade of light across the stage. Its body
(`0x801F69F0`) is a chain body with a director, `cast_module_camera::v_windhash_camera`.
Arm 0 hides every party seat and live monster and shows the caster alone; arm 2
swaps the victim in and the caster out, so neither is ever on screen with the
other. The monster walks of arm 0's hide and arm 5's show run by the count
(`3 .. 3 + ctx[+0x01]`, `0x801F6C2C`, `0x801F77D0`), so a fifth monster at seat 7
hides and shows with the row; PROT 0948's two walks are the same
(`0x801F6BE8`, `0x801F7140`). Grade `disassembly`. Arms 2 to 4 keep a moving point in `0x801F7B48` and seat the blade's
two sides, `96` units across its heading, around it: once on arm 2 and on
**every pass** of arms 3 and 4, held or not. The director only names those calls;
the host seats them once a battle frame, the way PROT 0962's
rays are seated, so the trail's density follows the frame step, and retail's
recording runs these arms at step `4` ([the capture table](battle-stage-camera.md#what-the-arm-step-table-is)). Arm 3's shot closes on the
victim as the countdown falls.

Arm 3 drains the word by the whole pass's `scalar * delta` in one `subu` and only
then works out the shot's focus and the blade on it (`0x801F70FC..0x801F7398`), so
the newest pair sits on the focus. The port runs a pass as `delta` one-vsync ticks;
seated from the first, one tick's drain in, on a step-`4` pass the newest
pair stands about `190` units further out than the focus, the older pairs reach past
the eye, and their sixteen-way split quads paint broad sheets either side of the
narrow V a retail table of the arm holds. The director marks such calls
(`CaptureCamArm::spawns_at_pass_end`, arms 3 and 4, whose blade walks a tick at a
time) and the host seats them from the pass's last tick
(`World::module_tick_closes_pass`), one set a pass, the handing-over pass included.
Arm 3 reads `.901`, `.862` and `.926` on the three
PROT 0947 films, against `.730`, `.704` and `.752` seated from the first tick, on every seat. Grade `disassembly` + `capture`.

Arm 3's hit bakes one power per action. The `bne` on `+0x1DF != 0xA7` at `0x801F73D8`
carries `li a0,0x7b` in its delay slot and lands on the `jal 0x801DD4B0` at `0x801F7414`, so
V-Windhash (`0x57`) rolls at `0x7B`. Neo Windhash falls through, rolls its 1-in-4 Curse
(`jal rand` at `0x801F73E0`, `rand() & 3 == 0` sets `+0x16E |= 0x1000`) and loads `0xEA` at `0x801F7410`. `CAPTURE_SITE_POWERS`
keys the two by action; a module-wide `0xEA` deals a Spirit-stance Vahn
`120` to `133` where `battle_tower_guardian_v_windhash_mid_cast` takes `61`.
The Curse draw comes ahead of the damage call, so the hit rolls one word later
(`ticks::chain_pre_hit_roll`, drawn by the band just before the fold). Without it the
seated `battle_korb2_ghost_knight_neo_windhash_mid_cast` film drew four words on the hit
pass where retail draws five, and landed `807` against retail's `771`; with it the two
streams agree through the Done band and the hit lands `771`. Grade `disassembly` + `capture`.

The hit's reaction is the arm's own pick (`0x801F7474..0x801F74C0`): the knockdown `+0x1F1` when the
victim's gate byte `+0x1F2` is set or the hit downs it, else the flinch `+0x1EF`, or `+0x1F0` when that is
empty, with the bump `+0x1DC = 1`; then the victim turns away from the caster (`FUN_80019B28` plus a half
turn, `0x801F74C4..0x801F74E8`). `v_windhash_hit` runs the arm off the disc beside the band's pass and fold
with the wrapper `FUN_801DD4B0` live on both sides, and the fold stages the same reaction, HP, bar delta,
spirit, Curse and facing. It found the fold landing the hit on a Stoned victim whose Stone bit only the raw
status half held: the finisher tests the whole word (`+0x16E & 4`, `0x801DE2E4`), and so does the fold's
absorb. Grade `disassembly` + differential.

### PROT 0943, 0945, 0949 and 0956: a director, the arm tables and a stager

These enemy bodies share one shape. The camera arms and the seat writes live in the body,
each arm seats its records on its own pass, and the records' op `0x20` calls run the
module's stager. A body with a countdown table and no such row in
`capture_spawns_per_arm` still runs its arms on time, but the pager seats the whole image on
the first tick: every program runs out within a few ticks and the screen holds nothing of
the cast. `water_crystals_camera`, `water_column_camera`, `lapis_wave_camera` and
`water_hazard_camera` carry the arms, with the tables `capture_arm_spawns` and
`enemy_cast_stager_spawns`.

- PROT 0949's arm 2 halts twelve records by handle (`0x801F8214..=0x801F8240`, walk
  `0x801F7024..0x801F713C`), not the pool: the backdrop `0x801F76BC` has no handle there and
  `0x801F7720` keeps running, carried onto the victim's ground through the handle at
  `0x801F8210` (`0x801F6F48..0x801F6F64`). `capture_arm_halts_records`,
  `capture_arm_moves_to_victim`. The parts film shows both. Set against a
  `--retail-parts` recording of `battle_tunnelc_freed_water_crystals_mid_cast`, the ice
  shell's sixteen arm-2 parts match retail's at each paired frame field for field (colour
  word, level and `+0x7A` ramps, radius and height channels, UV / tpage / CLUT, the `+0x26`
  spin), and the shell's texture page `0x88` and CLUT rows `488` / `490` match the
  state's VRAM byte for byte. Arm 0 seats `0x801F7720` on the caster's own seat
  (`addiu a0,s4,0x34` / `addiu a1,s4,0x44` at `0x801F6C4C..0x801F6C50`), where its first
  thirteen calls take the stack's zeroed trios: the record is the sea disc under Freed,
  and a `--retail-parts` recording of `battle_jou_freed_v3_water_crystals_mid_cast`
  holds its node at the caster's `(-600, 0, 825)` from arm 1 on. Seated at the stage
  origin the disc's far edge falls short of the horizon and the stage floor shows
  through to it: the film reads `.981` against `.782` there on `--retail-steps --rand-track`, its
  long arm `.996` against `.726`. Grade `disassembly` + `capture`.
- PROT 0943's arm 2 seats two records on each party seat (`0x801F6C9C..0x801F6D30`),
  `capture_arm_party_records`. Its gate drains the bare step, its seeds are literals.
- PROT 0956's `0x75` (Paralyzing Wave) arm 2 marks a live victim `+0x16E |= 0x400` and
  steals its turn only when its character record's `+0xF4` word carries neither Numb
  Guard nor Master Guard (`0x08000000` / `0x10000000` through `+0x6BC`,
  `0x801F6F80..0x801F6F98`); a guarded or downed victim is staged with its reaction
  instead. The marking leg alone raises the caption, the line picked by the victim's
  character id (`0x801F8664` / `0x801F8678` / `0x801F868C`), `World::raise_paralyzing_wave_caption`.
  Raised by the decode, every victim read "Vahn is paralyzed.", and
  `battle_jou_iota_v3_paralyzing_wave_mid_cast`'s Master-Guarded Noa was marked where
  retail marks no one. The reaction is the guarded branch's alone: the `+0x1F1` store and
  bump (`0x801F6FA0..0x801F6FB4`) jump past the marking leg, which stages nothing, so a
  marked victim plays no reaction clip and keys none of its cue track. The fold lands that
  hit quietly (`chain_hit_stages_no_reaction`): `battle_deroa_iota_v2_paralyzing_wave_mid_cast`'s
  marked Noa sounds no `0x62` or `0x15`, as retail's recording holds no cue at all, and a victim the hit downs
  still takes the dead branch's knockdown.
- PROT 0956's Water Hazard arm 0 turns the caster onto its target before the cut: for a
  group code the centroid `FUN_801DCEAC` measures (`jal 0x801DCEAC` at `0x801F73A0`), a
  seat's pair otherwise, through the bearing `FUN_80019B28` plus a half turn
  (`0x801F73D4..0x801F73E4`). Every later shot frames `0x800 - facing`, so a caster turned
  onto the wrong point frames the whole cast off it: the port's director took the victim
  seat's pair for the party code and stood `169` yaw units off retail's on
  `battle_jou_gizam_v3_water_hazard_mid_cast`. Grade `disassembly` + `capture`.
- PROT 0956's Water Hazard arm 3 waits twice: its countdown, then the seats its target code
  `+0x1DD` names (`0x801F7C2C..0x801F7DA4`) - a party seat until idle (on clip `8` once
  down), a monster seat until idle (its colour word `+0x04` zero once dead), the party for
  code `8` and the monster row for any other group code - before it latches `0xFF`. The
  host feeds the second wait as `ModuleCamState::target_unsettled`
  (`World::capture_target_settled`). Grade `disassembly`, held by the capture camera walk.
- The same opening turn is an idiom of the band. Every capture-class image that calls
  `FUN_801DCEAC` (PROT 0935, 0936, 0938, 0939, 0944, 0946, 0953, 0956, 0963; the disc test
  `capture_target_aim_sites` derives the list from the module bytes) turns its caster with
  it, the centroid for the party code `8` and the victim seat otherwise, and PROT 0937 and
  0954 turn onto the seat alone. Hyper Crush (`0x801F6B48..0x801F6B8C`), Hyper Lightning
  (`0x801F6B04..0x801F6B30`), Spore Gas (`0x801F6AC4..0x801F6B18`), Big Wave's branch of
  0946 (`0x801F6B04..0x801F6B58`, behind the caster's latch; Call Wave does not turn) and
  Terio Punch's centroid case had no port of it, so a live cast kept the caster's previous
  heading and framed its shots off that. `cast_module_camera::caster_turn_onto_target` is
  the turn. A `*_mid_cast` film hides it, since the state carries retail's facing. Grade
  `disassembly`.
- PROT 0956's arm 2 seats a ring of twenty-four records at twelve bearings, a third and a
  sixth of `sin` / `cos` off the caster (`0x801F7704..0x801F7838`), `water_hazard_ring`.

### PROT 0955 (Kiss of Death)

`kiss_of_death_camera` carries the body's records and tints beside its shots.
Arm 0 seats two records on the caster seat (`0x801F9440`, `0x801F94E8`,
`a0 = caster + 0x34`, `a1 = caster + 0x44`, scale `0x1000`,
`0x801F87A4..0x801F87C8`): the lips the frame fills with through arms 3 and 4,
over black. The same arm hides every standing seat (`+0x04 = 0`,
`+0x21C = 0xFF` behind the HP test, `0x801F887C..0x801F88B0`) and shows the
caster again. Arms 1 and 2 bump a pass counter (`0x801F9D30`, zeroed by arm
0) ahead of their gate and seat the burst record `0x801F9568` on the caster
whenever it read odd, keeping each handle in a list (`0x801F9B28`, count
`0x801F9D2C`); arm 2's passing pass halts every listed record
(`0x801F8B14..0x801F8B60`). Arm 1's passing pass sets the caster's tint state
`7`, the soft red (`0x801F8A28..0x801F8A34`).

Without them the body's records went in all at once on the band's first tick
and drew nothing a retail frame of the cast holds, and the camera cut to an
unhidden victim. A `--physical` film of `battle_map01_lippian_kiss_of_death_mid_cast`
read `.449` frame by frame; with them `.815` (arm 4 `1.000`, arm 3 `.880`).
Grade `disassembly` + `capture`.

Arm 3's cut shows the victim and hides the caster on the pass it leaves
(`+0x04 = 0x20080200`, `+0x21C = 0` on the victim and `+0x04 = 0`,
`+0x21C = 0xFF` on the caster, `0x801F8C24..0x801F8C50`), so arms 4 and 5 frame
the victim alone; the `0xFF` arm shows every combat slot whose HP `+0x14C` is
non-zero again (`0x801F8E8C..0x801F8ED4`). Two things in arm 4 sit on the roll's
branch. The body draws one `rand()`, arm 4's past its gate (`jal 0x80056798` at
`0x801F8CBC`), and no other arm draws. The message bar (`0x800774AC = 0x801F9A9C`,
`FUN_801D8DE8(0x5B, 0)` at `0x801F8CD4..0x801F8CE0`) belongs to the odd leg, the
miss that marks Numb; the hit leg branches past it at `0x801F8CC8`. Both legs
leave arm 4 for arm 5, so the generic presentation decode cannot tell them apart,
and the port raises the line by hand on the miss
(`MESSAGE_BAR_BODIES_PORTED_BY_HAND`, `KISS_OF_DEATH_MISS_LINE`). With the victim
hidden through arm 5, the miss line raised on a hit and a draw on every passing
pass, the same film reads `.815`; with them `.848` (arm 5 `.883` against `.770`, the
HP-bar settle `0x51` `.793` against `.688`). Grade `disassembly` + `capture`.

Arm 5 waits, once its word runs out, on the victim: a standing one back on clip
`0`, a fallen one (the one-point hit can down a victim on `1` HP) on clip `8`
(`0x801F8E14..0x801F8E80`), then stores `0xFF`. The band holds it there
(`cast_module_ticks::gated_hit_arm`, settle `Victim`). The monster-victim half of
that wait is unreachable: the target shape `0x44` aims at a party seat. Grade
`disassembly`.

The hit leg throws a numeral: `FUN_801F44A0(1, seat)` at `0x801F8D6C`, behind the
Stone guard at `0x801F8D60` that also gates its one-point HP write, so a landed
Kiss of Death shows a `1` over its victim. The miss leg throws none. Port:
`World::run_cast_module_code`'s PROT 0955 arm. Grade `disassembly`.

Retail runs the cast's arms 1 to 4 at frame step `4` (the lips and the burst records fill the frame) and arm 5, the victim alone, at `2`; the engine takes those steps from the capture band's table (`cast_module_frame_step::CAPTURE_ARM_STEPS`). With the roll held on retail's draw (`--rand-at 0x70:4`) the film reads `.859` on the ordinary step and `.886` on these (module phase 1 `.826` against `.692`, phase 2 under the pull-in `.689` against `.649`). Arm 0's table and countdown at the film's gate are the replay's, which is what keeps arm 1 a pass long. Grade `capture`.

The roll decides the cast's sound as well as its outcome. Only the hit leg cues: a
`--physical` film of `battle_map02_lip_kid_kiss_of_death_mid_cast` records no cue on
retail's side, where the miss left every HP as it was, and the engine's own stream rolls a
hit (`9999` to `9998` on the victim) and plays three (`0x5C`, then `0x17` twice, from arm 5's
first pass). Held on retail's word (`--rand-at 0x70:4`: the arm-4 draw reads `7791`, odd,
the miss) the engine plays none, and arm 5 reads `.914` against `.809` on its own stream, the Done tail `.902` against
`.804`. The `battle_map01_lippian_kiss_of_death_mid_cast` film is the hit: five cues on each
side, matched. The difference is the replay's `rand()` stream, a seat of the harness, not
the cast. Grade `capture`.

The leg labels are right: retail's roll on the `map01` film is `rand() = 20064`, even, the hit
(probe at `0x801F8CC4`, `andi v0,v0,0x1` / `beq` to the hit leg at `0x801F8CC8`), from the seed
word `0x4DE7668F`. The roll's draw is the pass count's. Arm 3's gate re-arms the countdown
`0x801F9D28` by `scalar << 7` (`0x801F8C34..0x801F8C40`) and arm 4 drains `scalar * step` a pass
(`0x801F8C6C..0x801F8C98`, the step `0x1F800393`): retail's arm 4 runs `34` passes, the last ones at
step `3` once the line's read stops loading the frame (vsync `445` on this film, `448` on Lip King's,
`444` after the line's start), the frame cost falling from the clamp to about `595`. A table that ran
every pass at `4` gave `32` passes, the coin two draws early, and the miss. The table drops the
arm to `3` after `27` passes (`CAPTURE_ARM_READ_TAILS`); `26` to `28` roll retail's hit on both
recordings, and both films read cue `1.000` ([the oracle](../tooling/cast-sequence-oracle.md#what-each-side-records)).
Grade `capture` for the count, `disassembly` for the drain and the coin.
This is the step table's per-arm reading ([the frame step](battle-stage-camera.md#the-frame-step)), not the
roll. Grade `capture` + `disassembly`.

The lips sample the side-band page, not the module image: record `0x801F9440`'s
sprite names tpage `0x88` (8bpp at `(512, 0)`) and CLUT `0x7A00` (row 488), which
the applier fills from `readef.DAT` on the caster's own turn
([battle_sideband_textures](../formats/summon-readef.md)). In a mixed formation the
page holds whatever monster acted last, so the port streams each monster's group on
its turn; with the formation's groups written once in seat order, the Lip King fight
(`[0x21, 0x44]`) draws a dev placeholder page where the lips belong (`.552`, against `.765` streamed on each turn).

### PROT 0952 (Bloody Horns)

`cast_module_camera::bloody_horns_camera` carries arms 2 to 6 of the `0x5C` body
(`0x801F7118`); arms 0 and 1 are the walk into reach. Arm 2 slows both seats to rate `1` and
cuts to the caster on clip `9`; arm 3's shot re-aims every pass and stages clip `0xA` for when
`9` ends. On its gate the caster runs at full rate again and the victim flinches, and arm 4
turns the shot onto the victim, who rises three drains a pass for `0x40` passes. Arm 5 sets
the height to `-0x1400` and drops it at eight drains a pass, so the victim falls out of the
sky over the same `0x50` passes, and on its gate the hit lands with the victim turned off the
caster. Arm 6 follows the victim's body through the knockdown. Arm 0 saves the victim's pair
(`0x801F7218..0x801F723C`) and arms 0 to 2 write it back; arm 2 saves the caster's, and arms 3
to 5 write both back every pass, holding off the clips' root motion.

**Scythe Wind turns its caster on arm 2.** The arm writes the victim's saved pair back
and turns the caster onto the victim's **body** pair (`FUN_80019B28(victim[+0x40],
victim[+0x3C], caster[+0x38], caster[+0x34]) + 0x800` at `0x801F7B3C..0x801F7B64`),
and its shot reads the turned heading; arm 4's hit turns the victim off the caster
(`0x801F7FEC..0x801F8004`). Every later shot's yaw subtracts the caster's heading, so
a walk that leaves it on the live pair stands the Done band's case 6 some `20` units of
yaw off retail's. On retail's frame steps the `dohaty_nova_v2_pre_scythe_wind` film reads
`.854` with the body-pair turn and `.841` without (arm 4 `.840` against `.822`, `0x51` `.824` against `.796`).
Grade `disassembly` + `capture`.

**The last arm drains twice a pass.** Bloody Horns' arm 6, Scythe Wind's arm 5 (PROT 0951
`0x5B`) and Rolling Flare's arm 4 (PROT 0950 `0x5A`) each take `scalar * delta` off the
countdown ahead of the shot, which aims on the drained word (`0x801F7A18..0x801F7A30`,
`0x801F8058..0x801F806C`, `0x801F8088..0x801F8090`), and again behind it while the word is
still positive (`blez` / `bgtz` at `0x801F7A8C`, `0x801F80C0`, `0x801F80C0`); past it each
waits on the victim's clip. `dohaty_nova_v2_pre_scythe_wind`'s recording shows the rate: the
arm-5 yaw `cd / 8 + 0x900 - facing` falls `6` a step-`3` pass, the engine's single drain `3`.
The port makes the pass's whole arithmetic on its opening tick
(`ModuleCamState::twice_drained_pass`): the aim, the second drain only while the first left
the word positive, and the hold while the second does; the pass's later ticks repeat that
answer. Drained a tick at a time, a later tick's word had taken the second drain too, which
at a step of `2` aimed the shot one tick low, and a word the first drain took below zero
was drained again on the pass's later ticks (`-24` against retail's `-8` at a step of `3`).
Arm 6's poll (`0x801F7AB4..0x801F7AE4`) passes a live victim on clip `0` and a fallen one
on `8`; the hit clamps the roll to the victim's HP (`0x801F796C`) as
`cast_module_ticks::apply_hit_floor_zero` does, compared on rolls either side of the HP.
Below zero the aim's `cd / 8` rounds toward zero as the `addiu 7` /
`sra 3` does (`0x801F7C8C`, `0x801F7DC0`). Grade `disassembly` + `capture`.

**A compare behind the drain reads the whole pass's word.** Retail drains a pass's
`scalar * step` (or `step`, or `step << 1`) in one `subu` and every compare behind it reads
the stored word; the port drains a tick at a time, so a compare made once a pass, or one
whose effect is the pass's, reads `ModuleCountdown::pass_end`: the word the pass opened on
less the whole pass. The arms that compare against something other than zero:

| Arm | Retail | A tick-at-a-time read takes | Film on `--retail-steps`, pass end / tick read |
|---|---|---|---|
| Blazing Slash (0958) arm 22, the paced flame and hit | `0x801F8878..0x801F888C` | the opening tick's word | `.988` / `.958` |
| Megaton Press (0959) arm `0x0F`, the paced hit | `0x801F7EA4..0x801F7EAC` | every tick | `.962` / `.962` |
| Rolling Flare (0950) arm 3, the soft red and the burn | `0x801F7F10`, `0x801F7F30` | the word the tick opened on | `.971` / `.915` |
| Guilty Cross (0944) arm 3, the cross's fall | `0x801F7018..0x801F701C` | per tick: the crossing pass falls only past the crossing | `.9977` / `.9976` |
| Slime Divide (0940) arm 2, the shake's reach | `0x801F7B7C..0x801F7BB0` | one tick's `2` | `.9909` / `.9898` |
| Jedo (0931) arm 7, the spark | `0x801F7298..0x801F72A4` | one tick's drain | `.9809` / `.9808` |

The zero gates need no such reading: a word that crosses zero within a pass crosses on the
same pass either way. Grade `disassembly` + `capture`.

### PROT 0935 (Earthquake)

The caster turns on its target and holds the shot pitch `0`, yaw `0x800 - facing`,
TR `(0, 0x600, 0xA00)` while clip `9` plays. Arm 1 waits for the clip's window to run
once, drops the rate to `0` and seats seven records around the caster; arm 2 pins the
node cursor at `0x130`; arm 3 walks TR y and z until the node reaches `0x160`. Arms 4
and 5 shake TR y on the pass word's low bit and burst a rock pair a battle frame at a
point off two `rand() % 1023 + 0x100` draws, the quadrant walking with the same word.
Arms 3 and 4 re-arm their countdown by `step << 8`, not `scalar << 8`, so the rock
arms last as long as retail's frame step says.

The window arm 1 waits on is the module's own. Arm 0 writes clip `9`'s action entry
through the caster's monster record (`*(0x801C9348 + (seat - 3) * 4) + 0x70`, entry
`9` of the `+0x4C` array): `+0x85 = +0x86 = 0x13` (`0x801F6BCC..0x801F6C00`), a park
on frame `0x13`. The first pass the cursor reaches `0x130` the park spends the
overshoot from the `0xFF`-cycle budget, `+0x21B` leaves `0xFF`
(`0x800477A4..0x800477E8`), and arm 1 runs. On its pass arm 2 puts the window back
at `0x16..0x21` (`0x801F702C..0x801F7060`) and moves the start to `0x20` unless the
first formation monster is Van Saryu (`0x89`, `0x801F7064..0x801F70A4`), so a Rock
Lizard's clip loops on frames `0x20..0x21` through the rock arms. The disc entry reads
`0x16..0x21`: without the park the clip would run on to frame `0x21` before the counter
moves, arm 1 hold `17` step-`4` passes where retail's holds `11`, and every later arm
open six passes late. On `nilboa_rock_lizard_pre_earthquake`'s film arm 1 runs
retail's `43` game frames and the `rand()` draws from the cast's begin agree with the
recording's up to arm 4's opening. `battle_jagaroom_van_saryu_earthquake_mid_cast`'s
film, which seats the state's own stream, reads `.977`. Grade
`disassembly` + `capture`.

Each rock pass ends on a dust puff at the rocks' point and yaw:
`FUN_801DFDF0(2, &point, yaw)` (`0x801F7698..0x801F76A0`, arm 5's at `0x801F7A40`).
The puff's particles draw two `rand()` words each as they spawn (`0x801DFF64` /
`0x801DFFCC`) and the pool walker more each frame (`0x801E01CC`). The module tick runs
ahead of the frame's pool walk, so the port's puff takes the sweeps the tick's walker
already gave the rest. A `rand()` watch of the Rock Lizard recording reads `24, 26, 28,
28, ..` draws a battle frame through arm 4; the port drew `4` without the puff and
reads the same series with it. Grade `disassembly` + `capture`.

### PROT 0964 (Element Change, Rogue Wind / Thunder / Flame)

`0xAF` cuts to the caster, then hides every party seat each pass while TR z creeps.
`0xB0`..`0xB2` run one body: arm 1 forks on the AI counter `0x801C8FE4`, the roll
Element Change last accepted, into three six-arm variants that share their shape (the
camera walks and cuts sit on the same `k`), with only Wind's first two walks and first cut
differing.

The Rogue itself is the crystal, and the body stands another creature in for it. Arm 1's
pass calls `FUN_801F19EC` on the stream of the [group Element Change
wrote](../formats/summon-readef.md), so a golem takes seat 7 on the caster's seat, flushes
the pool and hides the crystal (`+0x21C = 0xFF`, `+0x04 = 0`, `0x801F6E90..0x801F6EA0`).
The group's texture page is what the flame, wind and bolt sheets of arms `k = 1` on
sample (CLUT row 489, tpage `9`); the engine writes it on the strike's arm 0, standing in
for the per-turn seed. Arm `k = 5`'s pass flushes again, takes the golem off (node
`+0x10 |= 8`, HP `0`) and lights the crystal in the element's colour with `+0x0C = 0x1000`
(`0xFFC00`, `0x3FF00000`, `0x3FF`), the word the hold state `0xFF` keeps until the `0xFF`
arm clears it.

**The golem's rate is the last strike's leftover.** The `0xFF` arm stages seat 7's idle
with the bump (`sb zero,0x1da` at `0x801F8880`, `+0x1DC += 1` at `0x801F888C..0x801F8898`)
after `k = 5` took the node off, so no tick consumes the bit, and the installer leaves
`+0x1DC` alone. The next golem's first node tick, on the install pass, finds bit 0 up
(`0x800478F4`) and commits the staged idle: the commit's decay row lifts the installer's
rate `2` to `4` (`0x8004B080..0x8004B090`) and the golem idles at `4` from cursor `0`. A
`--watch` recording of `rugi_rogue_pre_rogue_wind` holds the installer's store
(`0x801F1DFC`) and the commit's on one vsync, and the state's seat 7 reads `+0x1DC = 1`
before the cast; `rugi_rogue_pre_rogue_flame`'s state reads `0` and its golem runs at
the installer's `2`. So the first strike of a battle opens at a quarter rate and every
later one at half. Port: `BattleState::creature_seat_restage`, raised by the chain's
`0xFF` stage on the bare seat and spent by `World`'s creature spawn. Grade `disassembly`
+ `capture`.

The install pass's own node tick is what spends the bit, so the golem's first advance is
the pass after its seat. `rugi_rogue_pre_rogue_thunder`'s recording seats the golem at
vsync `286` and reads cursor `16` at `290`, then `28`, `40`, `52` a pass. Ticked only from
the next pass on, the port's golem held the installer's rate `2` for a pass, committed a
pass late and stood one keyframe behind retail's for the rest of the cast: its limbs read
up to `1.4%` wider on screen and a share of its semi-transparent packets linked a bucket
deeper. Seated with its seat-pass tick (`World::run_seat_pass_node_tick`), the replay
reads `16`, `28`, `40` from the same seat, and the strict films read Thunder `.955` to
`.974`, Flame `.973` to `.999` and Wind `.993` to `.997`. Grade `capture`.

**Element Change's flame cones turn with the passes.** Arm 0 seats the emitter `0x801F8EB8` on
the caster's `+0x34` trio and `+0x44` angles (`jal 0x80050ED4` at `0x801F8AB0`). Its program sets
the yaw rate `+0x82 = 0x10 << 3` (op `0x04`) ahead of its loop, so the part tick's motion block
turns it `(+0x82 * delta) >> 6` on every pass; every eleven units its op `0x20` has the stager
`FUN_801F8BF8` seat a cone (`0x801F8EDC` / `8F38` / `8F94` by the roll) on its `+0x24` angles as
they stand (`0x801F8C88..0x801F8E18`), and the cone keeps that yaw. A cone's yaw is a clock of every
frame step since arm 0. On `battle_rugi_rogue_element_change_mid_cast` the battle primitive census
(`LEGAIA_DIAG_BATTLE_PRIMS`) matches both of the state's tables packet for packet on the replay's own
frames (the six cones' `192` additive `GT4`s, their colours and buckets), but each cone's quads lie
up to `10` pixels off, ring by ring: the RAM's emitter and cones stand `48` units (three vsyncs)
ahead of the replay's, the waits, radii and levels equal. The capture harness seats the cones and
the emitter from the RAM (`ELEMENT_CHANGE_CONE_RECORDS`, the emitter only beside a live cone, since
PROT 0958 shares its address); the still reads `1.000` against `.974`. Grade `disassembly` + `capture`.

Thunder's `k = 5` arm (phase `0x69`, `0x801F75F8`) seats its spray every pass ahead of the
countdown test, in two rounds (`s8 = 0, 1`, `sltiu v0,s8,0x2` at `0x801F7710`): each round draws
`x = 0x80 - rand() % 257`, then `y` the same way, and seats `0x801F9AD0` and `0x801F9B20` at
`(x, y, 0x100)`. Seating one round, every pass of the arm draws two words short of
retail's (`57` against `59`, `27` against `29` on `rugi_rogue_pre_rogue_thunder`) and none of its
`48` passes ends on retail's word; with both rounds all `48` do, and the arm reads `.823` against
`.795` on one round on `--retail-steps --rand-track` (`THUNDER_SPRAY_ROUNDS`). Grade `disassembly` + `capture`.

The spray's point is the arm's stack trio `sp+0x20`, and the cut on the arm's leaving pass hands
the same trio to the shot builder as its focus (`move a2,s1` at `0x801F77B4`, `jal 0x801D829C`
at `0x801F87C8`). The shared tail stores the caster's negated `x` and `z` over it (`0x801F8798`,
`0x801F87A8`) and nothing stores `sp+0x22` after the last round's `y` (`0x801F76F4`), so
Thunder's closing shot frames a point up to `128` units above or below the floor, on that pass's
last draw. Flame and Wind draw nothing into the trio and cut to height `0`. With the height
`rugi_rogue_pre_rogue_thunder__B1` reads `.9911` against `.9842` on `--retail-steps --rand-track`
(arm `0x6A` `1.000` against `.920`). Grade `disassembly` + `capture`.

What held the arm there was the ring, not the spray. Arm `0x68`'s leaving pass seats eight
`0x801F9A34` ribbons round the caster (`0x801F73C8..0x801F7460`) and stores each one's seed
`+0xB8 = 0x56CE - (k << 5)` (`sh v1,0xB8(v0)` at `0x801F7458`) over the `0x3039` its
`DK4_RIBBON` op wrote. The seed is the ribbon's own `rand()` stream, so it picks every segment of
the arcs that fill the `k = 5` frame. Keeping `0x3039` on all eight draws the same arc
eight times; a `--retail-parts` recording against `LEGAIA_DIAG_CAST_PARTS` holds retail's seeds
`22226, 22194, ..` (one channel-rate step on) where that store reads `12349`, while the spray stood
on retail's points to the unit. With the store (`seated_ribbon_seed`, which also carries
Ozma's and Death Game's runs (`ozma_ray_seed`) and Gilium's six-ribbon ring, `0x801F928C`,
`0x801F6F50`) `rugi_rogue_pre_rogue_thunder__B1` reads `.936` against `.903` on the op's seed (arm `0x69` `.876`
against `.736`), and `.968` against `.927` on `--retail-steps --rand-track` (arm `0x69` `.998` against `.828`);
`s95` `.982` against `.981`. Grade `disassembly` + `capture`.

Arm 1 holds the opening's ray emitter `0x801F8FF0` through its countdown: every
eleven units its op `0x20` calls `FUN_801F8BF8`'s arm 1, four `0x801F9008` rays on
six `rand()` draws each. Arm 0 seats the emitter on the caster's display trio
(`FUN_80050ED4(caster + 0x3C, caster + 0x44, ..)` at `0x801F6C70..0x801F6C94`),
not its live pair: `+0x3E` is the height the pose decoder raises by the pose
centroid (`0x8004A430..0x8004A458`), so the rays fan out of the crystal's middle,
`(28, -388, 1007)` in a `rugi` capture, where a seat on the floor put their
origin under the HUD. The pool flush `0x801F6E34` and the white `0x801F6E74` sit
past the countdown test `0x801F6E2C`, on the arm's pass, so the fan lives the whole
arm. The flush reaches only the pool's words: arm 0 seats the white glow `0x801F9058`
and the element's coloured one (`0x801F90BC`, `0x801F9120`, `0x801F9184` by the roll)
straight through `FUN_80021B04` (`0x801F6CAC`, `0x801F6D28`), not through the pool
wrapper the emitter takes (`0x801F6C94`), so both outlive arm 1's flush and the `k = 5`
ones. A `--retail-parts` recording of `rugi_rogue_pre_rogue_wind` holds them at
`(0, 0, 128)` through the Wind run's arm `0x32`, the green one's radius `+0xB6`
shrinking `510` to `134`, while the flush pass halts every other part; the port's flush
had taken them too, and the arm framed the bare stage where retail's frames the green
glow (`ELEMENT_STRIKE_FLUSH_SPARES`). Grade `disassembly` + `capture`. Each ray is a default-arm fin (shape `1`, one column), whose three vertex pairs
stand `+0xC8 >> 3` apart, so its length channel is its width: the record's program
fades it in and widens it at `+0xCA = 96` for one wait of `248`, then narrows it at
`-96` while it fades out, and halts (`0x0D -128`, `0x1C 12`, `0x09 31`, `0x1C -12`,
`0x0D 128`, `0x09 31`, `0x08`). The arm's phase store sits behind the fork on the last roll, which the
presentation decoder reads as `Every`; `summon_holds::gate_va` names the test.

### PROT 0941 (Stone Circle, `0xB9`)

Stone Circle petrifies no one. The image has no store to `+0x16E` and no call to the
applier `FUN_800402F4`; its strike calls the bypass wrapper `FUN_801DD4B0` with power
`0xC0` on each party seat that stands and is not Stoned (`0x801F6F68..0x801F6FAC`).

The charge record's part calls the stager, which seats the column; arm 1 hides the
party, then cuts up to pitch `0x200` over the origin and seats three records at each of
eight ring points, a `rand() % 8` slot landing on each one's `+0x54`. The hide is two
stores per seat on every held pass, `+0x04 = 0` and `+0x21C = 0xFF`
(`0x801F6B94`, `0x801F6BA0`), and the cut writes `0x20080200` and `0` back
(`0x801F6C70`, `0x801F6C7C`). The draw tick reads the colour word, so the byte alone
hides nothing.

Arm 1's pass halts the part pool (`jal 0x80050E74` at `0x801F6BF0`) ahead of the cut
and the ring, so the charge and its column are gone once the stones rise, and arm 3's
pass halts it again (`0x801F71D0`). The port marks both passes `flushes_pool`
(`stone_circle_camera`). Without the halts the cast-sequence film stands the column beside the
stones through arm 2 (with them arm 2 reads `0.790` against `0.784`, arm 4 `0.915` against `0.906`); what
stays apart there is which stones are up, each rising off its `rand() % 8` slot.

Arm 2's pass seats six records, the emitter `0x801F8154` last (`0x801F6ECC..0x801F6F44`),
then lands the hit and spawns two screen fades (`jal 0x80024E80` at `0x801F70E4` and
`0x801F7120`), which link behind the emitter. The emitter is therefore not the walk's tail
when its first step calls the stager for a ground ring (`0x801F8184`) and a ray burst
(`0x801F81C8`), so the walk reaches both on that frame: a `--retail-parts` recording first
shows them one level step along, as every later pair is. The port marks the arm
`capture_arm_fades_behind`; without it the first ring and burst ran a frame behind through
arm 3 (the film's arm-3 moment `2.07` against `0.68`, `exact` `.9685` against `.9744`).

### The stagers of the enemy cells

A part's op `0x20` reaches a module's stager. A charge record whose whole program is
that call draws nothing itself: PROT 0942's Power Up glow and PROT 0941's column come
from `FUN_801F8118` and `FUN_801F7DB0`, not from the record the arm seats. The table at
`0x801F6734` names one stager per image; `enemy_cast_stager_spawns` carries PROT 0935,
0941, 0942, 0951 and 0964, `blazing_slash_stager_spawns` carries PROT 0958's
([Blazing Slash](#prot-0958-blazing-slash)), and `rolling_flare_stager_spawns` /
`genocidal_cannon_stager_spawns` carry PROT 0950's and 0963's;
`World::runs_part_stager_calls` names every image whose calls run. A cell's calls run
only under a body directed arm by arm; under a body the pager seats whole they are
dropped, since the whole set already holds what they would seat.

**PROT 0950's stager** `FUN_801F8208` has one arm: arm 0 seats `0x801F8610` on its
caller at the caller's own scale `+0x72` (`lh a3,0x72(v0)` at `0x801F8224`), and
every other arm returns. Under Shadow Break (`0xAB`, directed per arm) its parts call
it over and over (the engine's film seats a stream of them while the record
`0x801F85EC` lives), where a whole-set seat at arm 0 stands one; `deroa_jette_shadow_break` reads
`.971` against `.937` on the whole-set seat plain and `.984` against `.952` on `--retail-steps --rand-track` (arm 1
`.961` against `.737`). Rolling Flare's body (`0x5A`, `0x801F79F8`) seats none of the cell's
records: it calls neither `FUN_80021B04` nor `FUN_80050ED4`, so no part reaches the stager, and a
`--retail-parts` recording of `battle_rugi_gola_gola_v2_rolling_flare_mid_cast` holds no live part
until the hit's burn at vsync `232`. Paged whole, the ten records (`0x801F8240..0x801F8654`) drew a
red floor ring and a fire pillar from arm 1; the port seats none for it, as for Melt Spray
(`capture_director_seats_all`), and the film reads `.980` against `.975` plain and on its own
steps against `.974`. Grade `disassembly` and `capture`.

**PROT 0963's stager** `FUN_801F81A0` (Genocidal Cannon) has four arms, each seat
through `FUN_80050ED4` on the caller's `+0x24` angles at its scale `+0x72`. Arm 0
seats `0x801F8678` on the caller's `+0x3C` trio. Arms 1 and 3 aim off battle slot 3
(`lw v0,0xC(v1)` off `0x801C9370`): its `+0x34` trio with `y = -0x300`, pushed `0xC0`
along its facing `+0x46` (`x += trunc(sin f * 0xC0 / 4096)`, `z += trunc(cos f *
0xC0 / 4096)`, `0x801F8214..0x801F82E0`); arm 1 seats `0x801F8940` and then
`0x801F8984` there, arm 3 `0x801F8984` alone. Arm 2 writes the fade template
`0x801C9070` (additive `(0xFF, 0xF0, 0xC0)` to black over `0x18` frames) and spawns
it with `FUN_80024E80(.., 1)`. The body is directed arm by arm
(`cast_module_camera::genocidal_cannon_camera`), so its parts' calls run. The stager
differential covers both images. Grade `disassembly`.

**PROT 0963's body** `0x801F6A20` opens on a one-frame cut `0x4E20` out on the caster,
turned on the party row's centroid (`FUN_801DCEAC(8)`), and pulls in at `256` units of TR z a
frame step through arms 1 and 2 with the party hidden. Arms 3 to `0x0B` cut close on the caster
and seat its runs of records (three on arm 3, the same six on arms 7, 9 and `0x0B`), the caster's
rate swinging between `3` and `4`; arm `0x0C` hides the caster, shows the party and cuts on the
origin; arm `0x0E` seats twelve records at the origin beside the party sweep; arm `0x0F` pulls
back to TR z `0x3C00`; arm `0x10` shows the caster and hides the party again, and arm `0x11` shows
them at rate `8`. Every gate drains the bare frame step. Arms 2 and 6 also rewrite the
bounds `+0x85` / `+0x86` of clip 8's action entry (`record[+0x6C]`): `0x0C..0x11` for the
charge, `0x15..0x17` once the cannon is up; the window test reads the committed entry every
tick, so the playing clip loops on the new frames at once. The colour wash (scanline mode `1`,
`ctx[+0x27A..+0x286]`), the armed wash `FUN_8004695C(0x202020)`, the fades and arm `0x0C`'s kill
of arm 0's parked part come from the presentation decode; the words behind `0x800845C8` are
rumble.

The wash's starfield is the side-band page the turn streamed. The stream's base is
`3 * record[+0x1C]`, and Songi's third form uses that byte as its cannon latch: the AI arm
stores `0x17` (`0x801EBB84..0x801EBC34`), so a cannon turn streams group `0x17`, `readef.DAT` slot `0x45`,
the starfield, where the record's own group `0x16` holds another page; the body's arm `0x11`
stores `0x16` back (`0x801F80F8`). The engine streams the latch (`monster_ai_state.b3_armed`).

Film from `noaru_songi_pre_genocidal_cannon`, per arm, with the records seated
per arm, the latched stream and the loop bounds against the director alone: arm 3 `.995` against `.184`, arm 6 `.975` against `.484`,
arm `0x0F` `.994` against `.201`, arm `0x10` `.996` against `.284`, arm 2 `1.000` against `.392`; mean `.975`
(the mid-cast `--physical` film `.974`), sound `1.000`. Grade `disassembly` (the arms), `capture` (the film).

The white over arms 8, `0x0A` and `0x0C` is the stager's arm 2 fade, spawned by a pulse record's
op `0x20` inside the part tick. Retail's part walker runs after the pass has ticked its fade
actors, so the fade first steps, and first draws, a pass after the call: retail's first white
frame is already one step down the ramp, where a fade stepped on the call's pass draws the template's own colour a
pass earlier. A stager fade joins the fades on the next pass
(`ScreenFxState::module_fades_next_pass`): the mid-cast film reads `.981` against `.974` on the call's pass, arms 8,
`0x0A` and `0x0C` `.998` / `.994` / `.998` against `.926` / `.924` / `.962`. Grade `capture`.

Arms 8 and `0x0A` also set the caster's anim node back: `lw v1,0x22c(s3)` then `sh 0x110,
0x68(v1)` (`0x801F73EC..0x801F73FC`, `0x801F75F4..0x801F7604`), frame `0x11` of the charge clip,
from which it plays back up into the `0x15..0x17` loop. Without the store the engine's Songi
stands in the loop through arms 9 and `0x0B` while retail's rises out of its crouch; with it the
mid-cast film reads `.987` against `.981`, arm 9 `.997` against `.852` and arm `0x0B` `.998` against `.813`;
with both, the pre-cast film reads `.987` against `.975`. Grade `disassembly` (the store),
`capture` (the film).

Arm 6 arms the wash `0x202020` every pass (`0x801F6FA8..0x801F6FB0`), so its frames
build on the page two frames back, and the white the arms before it raised decays off
those pages. The arm's passes run under the cast's streaming clip at span `5`, a vsync
past the step, and a page read a fixed eight vsyncs back is one
frame newer than retail's, so the white brightens and falls a frame ahead. Read two
spans back ([renderer-port](renderer-port.md#a-casts-frames-build-on-earlier-ones)), the mid-cast
film's arm 6 reads `.993` against `.975` eight vsyncs back and arm 3 `.998` against `.995`, mean `.990` against `.987`.
Grade `disassembly` (the arm), `capture` (the film).

### PROT 0948 (Cross Beam)

The image's other routine, `0x801F726C`, is the beam's packet builder, called
only from arm 3 of the body (`0x801F6EF4`) ahead of the arm's gate, so it
draws on every tick the arm holds. It writes no actor or context state. It
advances its own counter (`0x801F8858`, zeroed by arm 2) by `step * 2` and
builds every packet from that counter and the sine table: two `POLY_G4` beams
swept up from the bottom corners along
`(sin[16 i] / 12, 0xE0 - sin[12 i] / 32)`, each a red-to-yellow head and a
trail of core, glow and flare quads that dims by `2` per segment, the right
beam the left's mirror run `0x20` steps behind, all under ABR 1.
`World::cross_beam_draw` carries the counter and `legaia_render_kernels::cast_beam`
builds the packets for both hosts.

The stager `FUN_801F8504` has one arm: arm `0` spawns a subtractive screen fade, `0x15`
frames from `(0, 0x20, 0x20)` to black, with id `0x80` (`0x801F8510..0x801F8550`; any
other arm returns at `0x801F8508`). Record `0x801F867C` calls it after its opening
`WAIT 0x3F`: the red cast the beams flare under. The port makes the call
(`CROSS_BEAM_STAGER_FADE`), and the three Cross Beam films' charge arm reads
`.993` / `.994` / `.995` against `.980` / `.976` / `.974` without it. Grade `disassembly` + `capture`.

The fade's id is its ordering-table entry: at `0x80` it links among the bodies, so it washes what stands behind it and leaves the beams in front white. The port sorts a battle fade with such an id into the scene (`screen_layers::scene_fade_prim`).

### PROT 0951 (Scythe Wind)

`cast_module_camera::scythe_wind_camera` carries arms 2 to 5 of the `0x5B` body
(`0x801F77E8`); arms 0 and 1 are the walk into reach. Arm 2 slows both seats to
rate `1`, and arms 3 and 4 put each back as they pass. Arms 3 to 5 re-aim a
twelve-frame shot on every pass, so the framing trails a countdown-driven endpoint
rather than cutting. Below `scalar << 6`, arm 4 seats four scattered records a
pass, each on five `rand()` draws of the world stream. Arm 0's `MoveImage` copies
the CLUT at `(0xD0, 0x1DC)` onto `(0xE0, 0x1DC)`; the wind draws through the copy.
Each of arms 3 to 5 calls the builder `FUN_801D829C` ahead of its hold (`0x801F7CD4`,
`0x801F7E08`, `0x801F80B0`), so the tween table the RAM holds is the current pass's,
built off that pass's gap; Bloody Horns' arms 3 to 6 do the same (`0x801F7624`,
`0x801F7798`, `0x801F78EC`, `0x801F7A7C`). Both bodies build their arm-2 shot once
(`cast_module_camera::capture_shot_rearms_every_pass`).

**The arms pin both seats.** Arm 0 saves the victim's `+0x34..+0x3B` at `0x801F89D4`
(`0x801F78E8..0x801F790C`) and arm 2 the caster's at `0x801F89DC`
(`0x801F7AEC..0x801F7B10`). Arms 0 to 2 write the victim's back every pass, arms 3 and 4
both (`0x801F7BF4..0x801F7C44`, `0x801F7D2C..0x801F7D78`), ahead of the shot, the wind's
record (`FUN_80021B04` on `victim + 0x34`, `0x801F7CEC`) and the knock-back bearing.
Arm 5 writes neither, so the knock-back carries the victim off. Unpinned, the victim the
walk-in nudged stands `(-1, -819)` beside retail's `(0, -812)`, and the wind's rings with
it. Pinned, the `dohaty_nova_v2_pre_scythe_wind` film reads `.856` against `.854` unpinned (arm 3 `.894`
against `.885`) and `tunnelb_nova_pre_scythe_wind` `.906` against `.891` (arm 4 `.890` against `.875`,
`0x51` `.884` against `.857`). Grade `disassembly` + `capture`.

### PROT 0951 (Chaos Flare)

<a id="prot-0951-chaos-flare"></a>

`cast_module_camera::chaos_flare_camera` carries the `0x36` body (`0x801F6A20`, twelve
arms through the table at `0x801F69D8`); arms 0 and 1 are the walk into reach. Arm 2
turns the caster on the victim, steps it back an eighth of its heading's sine and cosine,
cuts on it (pitch `0x70`, TR `(0, 0x800, 0x800)`), stages the charge clip `8` with the
bump at rate `2`, seats the charge's seven records through `FUN_80050ED4`
(`0x801F83FC` .. `0x801F8978`) and hides every party seat but the victim. Arm 6 flushes
the pool and seats the flare's seven (`0x801F8644` .. `0x801F895C`), takes the backdrop
off and stores stage byte `3`; arm 8 cuts on the victim for the strike; arm 10 flushes
again and clears the stage byte; arm 11 shows every seat with HP at rate `8`. Arms 3, 5,
8, 9 and 11 drift the camera every pass, held or not. The records' op `0x20` calls run
the module's stager (`FUN_801F81DC`).

Without the director the pager seated all of the image's records at once and the camera
held `0x6F`'s pose: a `--physical` film of `battle_noaru_songi_chaos_flare_mid_cast`
read `.233` frame by frame, `.703` with it. Its charge clip `8` goes in on arm 2's pass
(`capture_caster_stage_arms`), not ahead of the module. Not carried: the light words behind
`0x800845C8`. Grade `disassembly` + `capture`.

**Arms 2 and 6 move the charge clip's loop.** Each writes the bounds `+0x85` / `+0x86` of
the action entry at `record[+0x6C]` (the record `0x801C9348` names, the caster's): `0x0C` /
`0x11` on arm 2 (`0x801F6E94..0x801F6EC0`) and `0x15` / `0x17` on arm 6
(`0x801F7214..0x801F7238`), the stores Genocidal Cannon's arms 2 and 6 make on the same clip
`8`. The entry's count `+0x84` is `0xFF`, so through arms 3 to 5 Songi holds the crouch of
frames `12..17` and from arm 6 the rear of `21..23`: a `body.csv` of the recording reads the
cursor cycling `200..268` and then `338..366`, where a restaged clip `8` runs through to its
end and stands on idle from arm 6. The director's arm-2 seat write stages `8` with the bump
itself, so the stage row's arm-2 restage (`stage_caster_on_arm_pass`) finds the clip already
committed and would release its fresh park; a stage row leaves a clip the pass has already
committed alone. On `--retail-steps --rand-track` the film reads `.984` against `.838` restaged (arm 5
`.995` against `.598`, arm 6 `.995` against `.644`, arm 8 `.996` against `.640`), cues `1.000`. Grade
`disassembly` + `capture`.

The strike's knockdown plays at rate `2` (arm 8's exit, `sb v1,0x21d(s1)` at
`0x801F7498`), and arms 9 and 10 hold it there: on every pass, ahead of the gate, each
stores `2` into the victim's `+0x21D` while its playing clip `+0x1D9` is still its
knockdown `+0x1F1`, else `0`, which stops the clip it went on to where it stands
(`0x801F7520..0x801F753C`, `0x801F75C0..0x801F75DC`); arm 10's passing pass ends on `2`
(`0x801F76DC`). Without the hold the knockdown ran at the reaction's own rate, twice as
fast, and its two `0x17` steps on `battle_noaru_songi_chaos_flare_mid_cast` landed `48` and
`68` ticks ahead of retail's (cue score `.750`); with it every cue matches on the plain
run and on `--retail-steps --rand-track` (`1.000`), the film reads `.818` against `.800`,
and the band's exit `0x71` `.963` against `.458`. Grade `disassembly` + `capture`.

### PROT 0954 (Fatal Decision)

<a id="prot-0954-fatal-decision-is-ported-whole"></a>

A roulette. Its body (`0x801F6A58`, thirteen arms and a terminal `0xFF`) runs
the whole cast: camera, records, wheel and outcome. Port:
`cast_fatal_decision` (the arms) and `world::battle::fatal_decision` (the
battle side), dispatched ahead of every other body; nothing of it reaches the
fold.

- **The wheel.** Arm 4 fills eight slots at `0x801F9020` from the caster's
  formation id (`rand() % 8` for `0x77`, `% 12` for `0x78`, `% 16` for
  `0x79`), blanks a Stone slot when the victim already carries a Rot bit
  (`& 0x38`), and blanks slot `rand() % 8` when no slot came out blank. A
  monster victim trades the four party-only outcomes for monster ones (Stone
  to Death, Rot to Halve HP, Steal to Halve ATK, Gold to Halve DEF). Each
  slot spawns its outcome's icon record (`0x801F86DC + id * 0x4C`) at render
  scale `0x20`; the sprite is authored `0x1000` wide.
- **The spin.** Arm 5 spirals the icons out to the ring
  (`sin * r / 6 >> 10`, `r` growing a frame-delta a frame) while the angle
  `0x801F9010` falls `32` a delta. Arm 6 holds the ring (radius `85`)
  spinning.
- **Who stops it.** Arm 6 holds while the countdown is positive and the
  packed pad edge misses the confirm mask `_DAT_800846D0`. The countdown is
  `scalar * 1200` for a party victim, with "Press the (button) to decide your
  fate!" in the message bar, and `scalar << 6` for a monster victim. The edge
  is `_DAT_8007B874 | _DAT_8007B938` (`0x801F76C4..0x801F76E0`), so a confirm
  held across the pad pump's 32-vsync window stops the wheel as a press does.
  The port reads the engine's confirm (Cross), pressed or held through the
  window.
- **The landing.** Arm 7 decelerates over `scalar << 9` drained `2 * scalar`
  a frame, snaps the angle back to the slot boundary it crosses, flashes white
  (`FUN_80024E80`, a `0x20`-frame ramp, which the actor walk steps on its
  spawn pass as it does the action SM's fades; see
  [the fade spawn](battle-action.md)), retires the backdrop, spawns the
  three landing records and raises cue `0x14A` (`0x14B` on the full heal). The
  slot at angle `0x800` is the outcome. Arm 9 opens the ring out, grows that
  icon (`+0x72` and `+0x16` up a delta a frame) and puts its name
  (`0x801F8D50 + id * 0x28`) in the move-name label.
- **The outcome.** Arm 10 retires the icons and applies one of sixteen
  effects through the jump table `0x801F6A18`: nothing; HP and max HP halved;
  HP to zero; MP and max MP halved; MP and max MP to zero; Venom, Toxic, all
  three Rot limbs, Curse; Numb or Stone, each also cancelling a queued item
  action and handing the item back; the ATK pair or both defence pairs halved
  with a floor of `1`; a full heal that clears every status bit; one bag item
  destroyed (the PROT 0941 draw over the whole 256-slot bag, written into the
  thief's cell and cleared in the same arm, so a slain caster hands nothing
  back); a tenth of the gold. The HP and MP arms do nothing to a petrified
  victim. Nothing, Numb, Stone and the full heal skip arm 11 (the victim's
  reaction clip), as do the HP / MP arms on a petrified victim and a steal
  that finds nothing.

- **The tick.** The epilogue every arm leaves through (`0x801F8530..0x801F859C`)
  takes the angle's remainder over `0x200` and calls
  `FUN_8004FE5C(0xFD, ctx[+0x13])` when it rose since the last pass, so the wheel
  clicks once a slot, about every sixteen vsyncs while it spins. The router's ring
  id is `0x299`.
- **The reaction is staged, then framed.** Arm 11 stores the reaction entry in
  `+0x1DA` and the commit bit `+0x1DC = 1` (`0x801F83E8..0x801F83F0`), turns the
  victim, and frames through case 8 (`jal 0x801D5854` at `0x801F8438`); the
  victim's own anim tick commits the clip after the pass (`0x8004BDE0`). Case 8's
  live-target arm therefore reads the clip the victim still plays: a `--watch`
  recording of `jou_nightmare_forced_fatal_decision` holds `+0x1D9 = 0` through
  arm 11's pass, so the arm takes the idle height (`height[char] - 0x140`, TR y
  `640`) rather than `-4 * +0x3E` over the flinch. The port stages the entry
  (`World::stage_battle_reaction_entry`, bits `1`).
- **The settle.** Arm 12 reads the victim's clip off the reaction channel, and a
  party seat at zero HP settles on its Defeat pose, the engine's clip `8`.
- **Once a pass.** Retail enters the body once a battle frame and every drain, spin,
  spread and snap scales by the frame step (`lbu 0x7f(0x1F800314)`), so the host runs
  it on the tick that opens a pass at that pass's step and holds on the rest
  (`World::run_fatal_decision`). Arm 7's slowdown spins by `step * word / 128` on the
  pass's drained word; run a vsync at a time it spun on each tick's, and above step 1
  the wheel could stop on another slot.
- **The spin's frames.** Arm 6 drains its countdown `scalar * step` a pass
  (`0x801F75EC..0x801F7630`), so how long the wheel spins, and where it stops, is
  the arm's frame steps. On `kor_shade_pre_fatal_decision`'s recording the arm's
  first `57` frames cost `549`..`596` hblanks and the rest about `183`, so the
  ring reads `3` for `72` frames and `1` after, `1202` vsyncs in all. The port's
  capture table names the cheap `1` for the arm, and on that step the dear frames run three
  vsyncs long, a third of a drain each: the spin holds `78` vsyncs
  longer. The arm's two cost classes are capture tail rows
  (`CAPTURE_ARM_COST_TAILS`): `219` vsyncs at `3` and `983` at `1`. Which slot
  the wheel lands on is also the slots arm 4 fills off `rand()`, so the arms
  before it count too: arms 1 and 4 open over the step-`3` edge and run just
  under it, and on the table's `3` arm 1 took two more passes than retail's and
  the fill dealt another wheel (Halve HP, where retail's lands an outcome with
  no reaction). With their rows the film lands retail's outcome on the port's
  own steps.

- **The message bar.** The body calls the element spawner on the bar four
  times with mode `0` and once with mode `1`. Arm 5's exit raises the stop
  prompt (`li a0,0x5b` / `move a1,zero` / `jal 0x801D8DE8` at
  `0x801F7564..0x801F7598`), and the steal and gold outcomes raise their lines
  the same way (`0x801F82EC`, `0x801F8374`): each spawns the bar at seat A and
  glides it up. Arm 6's exit, on a party victim, calls it with mode `1`
  (`li a0,0x5b` at `0x801F7704`, `li a1,0x1` in the delay slot of the `jal`
  at `0x801F7708`): the bar spawns at seat B and glides down to seat A with
  its line still on it, under the display's last rows, and the readout shows
  again as its frame clears the plate. The call at `0x801F7CD4` is not the
  bar's: it is arm 9 re-opening the move-name label, element `0x4C`.
- **The outcome stays in the label.** Arm 9 stores the outcome's name pointer
  into the label's own placement record (`sw v0,0x734(a2)` at `0x801F7CD8`,
  the table at `0x80076C10`) and nothing in the body puts the spell's name
  back, so the label reads the outcome through arms 10 to 12 and the Done
  band.
- **The camera's counter.** Arm 10 zeroes the yaw ladder and the framing style
  as its countdown passes (`sh zero,0x6da(a0)` / `sb zero,0xd(a0)` at
  `0x801F7D68..0x801F7D6C`), so the case-8 framings arms 11 and 12 arm each
  pass, and the Done band's pan, count from `0`. The band stores the style `1`
  back on its next pass and the `0xFF` arm (`0x801F8504..0x801F852C`) holds no
  `sb zero,0xd`, so the Done band's case 6 frames half a turn round
  (`capture_exit_clears_style`). A recording of Shade's cast reads the counter
  `4288` on arm 10's last pass and `0` on arm 12's first, and the `0x50`
  endpoint `4580` on counter `146` over heading `1710`.

Against a recording of `kor_shade_pre_fatal_decision` on its own frame steps
the three read arm 12 `.975` against `.928` without them, `0x50` `.988` against `.898` and `0x51`
`.997` against `.737`. On the engine's own steps arm 6 stays low: retail runs the
hold on step `1` for most of its `1202` vsyncs, which is the frame's cost and
not the body's. Grade `disassembly` + `capture`.

The full heal on a party victim (`0x801F80A0..0x801F8114`) reloads the seat's
CLUT row from `ctx[+0x894 + seat * 0x1E0]` (`FUN_800583C8`), re-arms the four
status latches `+0x220..+0x223` and expands cue group `2` on the seat
(`FUN_801E22C8(0x808080, 0xFFFFF, seat, 2)`). In the port the reload is the
status-word sync's restore (a mark leaving `+0x16E` uploads the pristine row and
re-arms the latches, as `FUN_8005133C` does), and `World::apply_fatal_outcome`
expands the group through `battle_action::expand_cue_group_on`, the item
applier's expander. Arm 12's settle wait has no bound in retail; the port lets
go after `600` ticks.

**The icon art is the caster's own side-band page.** The icons sample texture
page `0x8A` (8bpp at `(640, 0)`) through CLUT row `490`, the side-band
applier's second texture target. A capture-class cast streams nothing of its
own (the band has no case `0x32`), so what sits there is what the caster's
turn streamed. The initiative scheduler `FUN_801DABA4` seeds the applier's
base byte with `3 * monster_record[+0x1C]` on every monster turn. The
roulette's casters (monster ids `119..=121`, Evil Shadow / Shade / Nightmare)
all carry group `7`, so the turn streams `readef.DAT` slots 21 and 22, and
slot 22 is the 4x4 icon sheet
([summon-readef.md](../formats/summon-readef.md)). A retail capture of a
Skeleton fight (group `7` too) holds that page at `(640, 0)` with its CLUT on
row 490. The engine streams nothing per turn;
`engine-core::battle_sideband_textures` writes every formation group's pages
into the battle-entry VRAM log both hosts replay.

### PROT 0955 (Terror Scream)

`cast_module_camera::terror_scream_camera` carries the `0x70` body (`0x801F767C`).
Its opening frames by the caster's own monster id: Terror Face (`0x7F`) stages clip
`7` on the far framing and a slow pitch drift, `0x28..=0x2A` clip `9` and
`0x83..=0x85` clip `8` on the near framing and a yaw drift. Arms 1 and 2 each cut
to a seat and seat the same four ring records on it, the caster and then the victim.

The cue and the framing fork on different bands. Arm 0 plays cue `0x190` for
`0x7D..=0x7F` (`0x801F7758..0x801F77B8`), but its shot fork (`0x801F78B8..0x801F78F0`)
and arm 1's drift fork (`0x801F7A30..0x801F7A60`) frame only `0x7F`, `0x28..=0x2A`
and `0x83..=0x85`: Gold Face `0x7D` and Lava Face `0x7E` would hear the cue under an
unmoved camera, where the director frames the near shot. No retail cast reaches that.
The AI picker `FUN_801E9FD4` queues `0x70` from one arm of its monster-id switch
(`li v0,0x70` at `0x801EB3FC`, the disc's only immediate `0x70` stored to `+0x1DF`),
which the jump table `0x801CF1CC` enters for `0x28`, `0x29`, `0x2A`, `0x7F` and `0x85`,
and no monster record's magic window `+0x20..+0x27` holds `0x70`. Gold Face sits in a
scripted formation and Lava Face in random ones, but both take the switch's common
tail; Medusa `0x83` and Nurga `0x84` never cast it either. The
`capture_cameras` differential holds the census
(`terror_scream_casters_all_sit_in_a_framed_band`). Grade `disassembly` + disc data.

Arm 0 writes its victim into the line arm 3 raises: it finds the `0xC1` name escape of the string at `0x801F9AD0` (`FUN_8003CBF8`) and stores the victim's character id less one behind it (`0x801F7860..0x801F7898`). The image's own operand is `0`, so an unpatched line names Vahn whoever froze.

Arm 4 drains its word and then waits on the victim, and the wait forks on the victim's
seat before its HP (`sltiu v0,s1,0x3` at `0x801F7EB0`): a standing victim settles on
idle clip `0`, a fallen party seat on the down clip `8`, and a fallen monster seat only
once its prim word `+0x04` reads `0`, with no clip read at all (`0x801F7EE4..0x801F7F18`).
Melt Spray (`0x801F85F8..0x801F8660`) and Kiss of Death (`0x801F8E14..0x801F8E7C`)
carry the same fork, so every PROT 0955 body takes
`CaptureVictimSettle::PartyRestMonsterFaded`: a monster the cast felled holds the arm
through its defeat fade. A pass the wait holds is still one drain of the word
(`ModuleCountdown::drain_above_or_unsettled`); the port drained the rest of the pass
again on each held tick. The `capture_cameras` differential aims every third Terror Scream
round at a monster seat and fells some of them. Grade `disassembly`.

### PROT 0955 (White Shield, Power Charge, Melt Spray)

<a id="prot-0955-white-shield-power-charge-melt-spray"></a>

The cell's three other bodies each place their own records, so none takes the pager's
whole-image placement (`capture_director_seats_all`). The two that draw something do it
through the cell's stager `FUN_801F9370`, reached from a record's op `0x20`: arm 0 seats
`0x801F93EC`, arm 1 `0x801F9744`, each on the caller's `+0x14` / `+0x24` at its `+0x72`.

- **White Shield** (`0x60`, `white_shield_camera`). Arm 0 seats `0x801F93D4` on the
  caster seat (`0x801F8FB4..0x801F8FC8`), a twenty-byte record whose op `0x20` calls stager
  arm 0: the shield column the frame holds through arms 1 and 2.
- **Power Charge** (`0x72`, `power_charge_camera`). Arm 0 frames the caster's display pair
  (pitch `-0x80`, TR `(0, 0x300, ctx[+0x6D0] / 2)`, `0xC` frames), hides every seat with HP
  and shows the caster on tint `7` (`0x801F72D4..0x801F732C`), stages clip `0x0A` and
  seats `0x801F972C`, which calls stager arm 1: the aura. Arm 1 drifts pitch `+2` and TR y
  and z by the frame product until its gate, then cuts to `(0, 0x300, ctx[+0x6D0])`; arm 2
  is the buff; `0xFF` shows every seat with HP.
- **Melt Spray** (`0x6F`, `melt_spray_camera`) makes no spawn call at all. Its arm 2
  stages the spray clip `7` with the bump, and arm 3 clears the staged byte once that clip
  plays (`0x801F828C..0x801F82A0`).

Power Charge's `0x0A` and Melt Spray's `7` are staged on the arm that stores them
(`capture_caster_stage_arms`), and the module runs on while they play; staged ahead of
the module, the caster plays its whole clip before arm 0 runs. Without the stager and the
directors, all three draw the pager's records - other bodies' rings and lips - at the
caster's feet, or nothing. Frame by frame against `--physical` films of the `*_mid_cast`
states, with them against without: White Shield `.797` against `.577`, Power Charge `.898` against `.587`, Melt Spray `.827` against
`.795`. Grade `disassembly` + `capture`.

White Shield's arm 1 reads `14` game vsyncs on a `--retail-steps` film against the engine's
`11`, and the cast is not slow: arm 0 seeds the word on its first pass and steps the phase
there (`0x801F9068..0x801F9078`), so retail's recording opens on phase `1` with that pass
already counted, where the engine's opens on phase `0` for the pass's `3` ticks. Phases 0
and 1 together run `14` on both sides. Grade `disassembly` + `capture`.

### PROT 0957 (Death Game)

<a id="prot-0957-death-game"></a>

Body B (`0x801F798C`, the `0x76` arm) is `cast_module_camera::death_game_camera`:
four cards dealt face up, shuffled, one picked, and the card's result on the caster
and its victim. Only monsters cast it, but the player steers it: arm 5 reads the pad
on a monster's turn. Its word `0x801FA278` drains `8 * delta`, and the arm lengths
below match a retail recording (`battle_jou_puera_v3_death_game_mid_cast`).

| Arm | What it does | Word |
|---|---|---|
| 0 (`0x801F7ADC`) | cue `0x153`; the caster turned on its victim, every live seat hidden, the caster shown at rate `2`; the deal; a cut behind the caster | `= 0x700` |
| 1 (`0x801F7D14`) | rate `2`, TR z `+8`, TR y `-1`; on the pass four records `0x801F9C20` | `= 0x200` |
| 2 (`0x801F7E04`) | rate `0`, the same drift; on the pass the four faces, by each card's value | `= 0x600` |
| 3 (`0x801F7F50`) | the labels beneath the cards while the word is in `0x180..=0x580` | - |
| 4 (`0x801F8130`) | thirteen swaps of sixteen frames | `= 0x960` |
| 5 (`0x801F87F0`) | the sprites and the pad, until confirm or a spent word | `= 0x200` |
| 6 (`0x801F8BEC`) | the sprites with the digit frozen; then the pick | - |
| 7 (`0x801F8F0C`) | thirty-two frames: the pick to the centre, the others away and off | `= 0x100` |
| 8 (`0x801F9054`) | cue `0x154`, `+0x74 \|= 0x81000000` on the pick | `+= 0x200` |
| 9 (`0x801F90C4`) | TR z `-8`, the pick's `+0x78 += 32`, `+0x72 -= 32` a vsync, off at `0x1000`; then the result | below |
| `0xFF` (`0x801F9964`) | every live seat shown at rate `8`; done | - |

**The deal** (`0x801F7BB8..0x801F7C30`) draws `rand() % 4` until each of `1..=4` has
found a free card, so it makes a variable number of draws. The caster's monster byte
`0x8007BD09 + ctx[+0x13]` then stacks it: `0x9D` turns the first `3` or `4` into a
`1`, and `0x9E` turns all of them, which leaves three `1`s and one `2`
(`battle_jou_puera_v3_death_game_mid_cast`). Each swap opens on
`FUN_8004FE5C(0x44, caster)` (ring id `0x2C5`) and two `rand() % 4`, both redrawn
until they differ, then one `rand()` whose low bit picks the crossing: the depth axis
alone, or depth and height together.

**The cards change record as they run.** A card's own script calls the module's
stager `0x801F99F4` through op `0x20`. Arm 0 turns a face to its back
(`0x801F9E54`), arm 1 turns a pick up by the table's value
(`0x801F9EB0..0x801F9FC4`), both storing the new part into the caller's handle at
`0x801FA2B8`, and arm 4 seats `0x801FA088` with no handle. Arm 5's pick spawns
`0x801FA020` on each handle's live point, so the body reads each card's point rather
than holding its own: the script is what walks a card in.

Arms 2 and 3 store the caller's height `+0x16` (`0x801F9B64..0x801F9B78`). A face falls
at `0x23` a step for `0xB` waits, is stood on `-0x1C`, rises at `-8` for three more and
is stood on `-0x3C`. How far the fall overshoots depends on the frame step; the two
stores take that out, so the cards rest on one line in every fight. The port makes them
inside the card's own step (`death_game_card_height`).

**The pad.** Bits `0x2000` / `0x8000` of `0x8007B874` move the target `0x801FA2AE` by
`+0x4C` / `-0x4C` with cue `0x22`. A step past `0x158` lands on `0x10C` and one below
`-0x23` on `0x28`, so it stops at both ends. The cursor `0x801FA2AC` eases a third of
the way a pass. A confirm press (`0x800846D0`) or the spent word plays cue `0x21`.
The module is entered once a pass, so a press is one step; the port runs a pass as a
frame step of one-vsync ticks and feeds the pad to the first alone.
What it feeds is the word the pad pump builds once at the start of a game frame,
`held & !prev` against the frame before ([the dance's pad pump](minigame-dance.md)),
so the first tick builds it from the held pad against the held pad the last pass
read (`DeathGame::pad_held_at_pass`). Under the battle frame cadence a pass opens
on one tick of its two- or three-tick frame; read as the host's per-tick edge, a
press that began on another tick of the frame was lost although it was still held,
and with the immediate pad a pointer whose presses kept missing the pass's tick
stood still until the timer took the leftmost card. Where the pad changes only on
frame boundaries (the retail-faithful pipeline) the two words are the same.
The swap's frame counter `0x801FA27C` moves the same way: by the pass's step, once,
on the opening tick (`0x801F8240..0x801F8264`, `0x801F84CC..0x801F84F0`), clamped to
`16` before the end test, and the next swap is drawn on the pass that opens it. Moved
a tick at a time, a step of `3` runs each swap one tick short and draws the next swap
inside the pass that ended the last. Arm 9 drains and grows the pick a pass at a time
too, so a tick that leaves ahead of the pass's last takes the rest of both.
So the shuffle follows the frame steps: each swap's draws come off the word the
frame driver has reached on the pass that opens it, and a film whose
passes run another step than retail's ends its swaps on other passes, deals other
crossings and turns another card up: `taiku_puera_death_game` runs arms 2 and 3 on step
`4` where retail's run `3`, picks a `1` (arm 10) where retail picks the `2` (arm 11) and
reads `.877`. On `--retail-steps` it takes arm 11: the gap is the frame step's, not the
module's. Grade `capture`.
Arm 6's pick is the handle whose `+0x14` equals `(target - 0x28) * 192 / 76 - 0x120`.

**The two sprites** are screen-space `0x2C` `POLY_FT4` (textured, opaque, colour
`0x808080`), tag `9`, linked at entry `1`, drawn through `battle_fx_prims` on both
hosts:

| Sprite | Arms | Geometry and texture |
|---|---|---|
| Countdown digit | `5` (`0x801F8818..0x801F88DC`), `6` (`0x801F8BEC..0x801F8CBC`) | `(0x94, 8)..(0xAB, 0x1F)`; texture page `0x29`, CLUT `0x7A40`; `u = 24 q .. 24 q + 0x17`, `v = 0 .. 0x17`, with `q = (t + 0x1DF) / 480` the seconds left on the word (arm 6 freezes it at the pick's value, `0x801FA27C`) |
| Pointer | `5` (`0x801F89FC..0x801F8B1C`), `6` (`0x801F8D40..0x801F8E4C`) | `(x - 10, 0x8A)..(x + 0x19, 0xB1)` with `x` the cursor; texture page `0x28`, CLUT `0x7A08`; two frames `0x24` texels apart (`u = 0xB0` or `0xD4`) flipping every 16 vsyncs of the counter `0x801FA280`, `v = 0x88 .. 0xAF` |

**The results** (`0x801F91EC`), which owe the band's fold nothing:

| Card | Stores | Next arm |
|---|---|---|
| `1` (`0x801F922C`) | The victim brought before the caster, a twelfth of the unit circle out, turned to it; its whole bar gone, `+0x10` taking it; its `+0x1F1` staged. The caster on rate `8`, clip `0` | 10: TR z `-8` until the victim's `+0x1D9` is `8` |
| `2` (`0x801F935C`) | The caster's HP `0` with no damage word, `+0x21C` and capture state `+0x225` at `2`, its `+0x1F1` staged | 11: TR z `-8` until its colour word is `0` |
| `3` (`0x801F9390`) | Each loses `(hp + 3) >> 2` with a number pop (`FUN_801F44A0`) and staged `+0x1F1`; the victim brought before the caster on rate `4` | 12: the focus between them, TR z `+8`, until both settle |
| `4` (`0x801F95D0`) | Each gains `(max + 3) >> 2`, capped at what it is missing, with `FUN_801E22C8(0x808080, 0xFFFFF, seat, 2)` and cue `0x20F`; the victim brought before the caster | 13: TR z `+8`, word `+= 0x800` |

**The move-name label** goes with the faces: arm 2's face pass calls
`FUN_800319A8(0x21)` (`0x801F7F34..0x801F7F40`), which destroys the text window
`0x21`, the id placement record 76 opens the monster cast's label under. The port
raises `ModuleCamState::move_label_closed` there, and the battle HUD leaves the label
off for the rest of the cast. PROT 0966 (Evil Seru Magic) makes the same call on arm
10's pass (`0x801F7058`).

`0x801FA2B8`'s four handles, the deal and the swap words are
`cast_module_camera::DeathGame`; `World::feed_death_game` makes the draws and reads
the pad ahead of a pass, and `carry_death_game_pass` plays the cues and writes through
the handles after it. Result `4`'s two `FUN_801E22C8` calls expand cue group `2` on
the caster and the victim through `battle_action::expand_cue_group_on`.

**The labels** (arm 3, `0x801F7F50..0x801F810C`) draw while the drained word is in
`0x180..=0x580`: two `FUN_80036888` lines under each card, at `y = 0x90` and `0x9C`, each
centred on the card's column by its `FUN_80035F04` width, `x = i * 0x4C + 0x30 - (width >>
1)`. The card's value picks the pair out of the victim's name (`+0x1BC`) and the module's
five head strings (`0x801F69D8 + 8 n`): `1` the victim over head `0`, `2` head `1` (the
caster's name) over head `0`, `3` head `2` over head `3`, `4` head `2` over head `4`. The
port is `DeathGame::labels` with `engine-battle-hud::battle_death_game_labels`, which reads
the head strings off the module image and is drawn by the battle HUD's builder on both
hosts in the captions' ink. A retail frame of `battle_jou_puera_v3_death_game_mid_cast` in
arm 3 and the engine's on the same pass put an equal label on the same pixels.

### PROT 0966 (Evil Seru Magic)

<a id="prot-0966-evil-seru-magic"></a>
<a id="prot-0966-evil-seru-magic-is-ported-whole"></a>

Cort's Evil Seru Magic (action `0xAD`) runs one tick body, `0x801F6A74`: 8944
bytes, 29 arms behind `sltiu a1, 0x1D`, the longest choreography in the band.
Arms 5..9 are the table default and never entered; arm 4 writes
`ctx[+0x279] = 10` itself. The body returns `1` until arm 28's gate passes.
Its countdown `0x801FA464` is armed in absolute vsyncs and drained by the
frame delta alone, with no speed scalar. The whole cast runs `0xCC4` vsyncs,
close to a minute. It is ported whole.

- **The camera** is `cast_module_camera::evil_seru_magic_camera`: arm 0's
  `0x30`-frame opening shot, eight cuts and arm 22's re-armed `0x24`-frame
  shot, plus the drifts the arms add to pitch, yaw and all three TR globals.
  This is the only body that walks TR x `0x800840B8`.
- **The seats** are `cast_module_ticks::evil_seru_magic_seat_writes`. The
  party is hidden (`+0x04 = 0`, `+0x21C = 0xFF`) from arm 0, shown at arm 10,
  hidden at 18 and shown at 21. The caster stages clip `6` at rate `2` on arm
  1's pass, hides at arm 10, comes back on clip `0` at arm 21, takes the
  defeat-fade tint state `2` at arm 23 and is shown again at arm 27. Because
  the body stages its own caster, it has no row in the caster-stage table.
- **Arm 10 seats Juggernaut.** The arm calls the seat installer `FUN_801F19EC`
  (`0x801F70E4`), which installs the cast's streamed actor record as seat 7,
  Juggernaut's body (the caption reads "Juggernaut"; the engine seats
  `summon.dat` group `72`, the `0x99` cast's). The arm then stands it at
  `z = 0x1C0`, `x = 0`, heading `0x800`, rate `0`, with the node's floor clip
  `+0x42 = 2` and object-effect row 1's bounds `(-0x300, 0)`
  (`0x801F7108..0x801F7148`). From there the body runs PROT 0927's creature
  stores on the same arm numbers: rate `8` on arm 11's pass, rate `0` once
  the cursor reaches `0x240` (arm 12) or `0x2D0` (arm 14), a stage with the
  bump on the passes of arms 13, 18 (rate `8`) and 23 (rate `2`), clip `3` bare
  on every arm-19 pass and `5` on every arm-24 pass, arm 18's lift to
  `y = 0x100`, `z = 0x800`, arm 19's walk of `3 * dt` a pass
  (`0x801F7C94..0x801F7CA8`), the floor clip off on arm 26 and the hide and
  node kill on arm 27 (`0x801F8918..0x801F8990`). The bare stores wait for the
  playing clip's end, as the recording's creature rows read (clip `2` runs to
  cursor `1024`, clip `4` to `1536`). Port `esm_creature_writes`,
  `World::evil_seru_magic_creature`. Grade `disassembly` + `capture`.
- **Arm 20 names the creature.** Arm 10 closes the spell label's window
  (`FUN_800319A8(0x21)`, `0x801F7058`), and arm 20's pass prints the streamed
  record's name `rec[0]` (`*(0x801C9348 + 0x10)`) as a frameless line at
  `y = 0x96`, centred on `0xA6` (`0x801F7DDC..0x801F7E28`). Arm 27's pass
  takes it down (`FUN_800319A8(0)`, `0x801F87E0`), both behind their gates.
  The recording shows the Seru-plated "Juggernaut" from arm 20's pass to arm
  27's. Port: the director's `CaptureCamArm::caption`, the move label's
  monster branch reading `ESM_CREATURE_SPELL`'s record name
  (`capture_caption_record_cast`). Grade `disassembly` + `capture`.
- **Arm 26's pass spawns three fades** (`0x801F84F8..0x801F85AC`, each
  `FUN_80024E80(0x801C9070, 1)`): a `0x40`-frame white flash to black, a
  `0x100`-frame blue grade from `(0x10, 0x10, 0x20)` to `(0x80, 0x80, 0xFF)`
  held, whose actor goes into the part pool's word `0x801C92E8`
  (`0x801F857C`) so arm 27's pool flush ends it, and the white-in after a
  `0xC0` delay that arm 27's fade replaces. Port
  `EVIL_SERU_MAGIC_ARM26_SIDE_FADES` beside the seat's fade. Grade
  `disassembly` + `capture`.
- **Two of its records are in no pool word.** Arm 10 seats `0x801F98B4` and arm 26
  `0x801FA268` straight through `FUN_80021B04` (`0x801F729C`, `0x801F84D0`), every
  other body record through the pool wrapper. Both are page scrollers (op `0x1E`), and
  the pool flushes of arms 26 and 27 (`0x801F8404`, `0x801F8794`) do not reach them: a
  `--retail-parts` recording holds both live to arm 28, and RAM images of arm 27 roll
  the page `(576, 0)` a row a vsync. Arm 27's white burst samples that page (CLUT
  `0x7A40`, the bank-3 split disc `0xE9000000`); flushed with the rest, the engine's
  page stood still from arm 27's first pass, `68` rows behind by its middle, and the
  burst drew a clean disc where retail's is torn by the page's streaks. Spared
  (`capture_arm_flush_spares`), arm 27 reads `.9999` against `.8905` on
  `--retail-steps`. Doomsday's arm-3 scroller `0x801F7C8C` is seated the same way
  (`0x801F6EA8`) and still halts on arm 8's pass: a `--retail-parts` recording holds it
  halted there. Grade `disassembly` + `capture`.
- **The first two hits are the stager's.** Arm 10 seats record `0x801F937C`,
  whose script is `WAIT 0x7F` then op `0x20` with arm `4`, and record
  `0x801F94D0`, `WAIT 0x187` then op `0x20` with arm `3`. Op `0x20` calls
  `gp[+0x714]`, which holds the stager `0x801F8D64` in the
  `cort_evil_seru_magic_mid_cast` capture. Arm 4 (`0x801F8E4C`) is the `0x100`
  never-kill sweep, and arm 3 (`0x801F8E38`) adds `0xC` to the shake word and
  falls into it, so the party row is swept twice before the tick's hit. A
  retail recording of the cast (`chitei2_cort_pre_mystic_circle` with the
  action rewritten to `0xAD`) drops every member's HP on three frames: arm
  11's last, arm 14's first and arm 26's pass. Each wait is `n << 3`, drained
  `scalar * delta` a battle frame. The port runs both calls off the seated
  records' own programs, inside the calling part's frame as retail's stager
  does (`World::run_summon_part_stager_calls`), and reports the hits on the
  module's next tick: the recording's HP falls one battle frame ahead of the
  hit's cues. A host that seats no record lands them on the passes of arms 11
  and 13. Grade `disassembly` + `capture`.
- **The stager is PROT 0927's over its own records.** Nine arms behind
  `sltiu a1, 9` and the table at `0x801F6A50`: arms 0, 1, 2, 6 and 8 seat
  records on the calling part (`evil_seru_magic_stager_spawns`: the pulses
  record `0x801F94D0` and `0x801F937C` loop out every `0x0B` vsyncs, the four
  records `0x801F96B8` seats seven times, the pair arm 26's emitter
  `0x801FA2D0` seats for as long as it lives), arm 5 is the long salmon flash,
  and arm 7 jitters its caller's `+0x84` / `+0x28` off three `rand()`s, the six
  rays of arm 23. The seats land on the caller's frame, as
  [Gilium's and Juggernaut's](#summon-creature-directors) do. The salmon
  fades of arms 3..5 spawn inside the part walk, which runs after the pass has
  ticked its fade actors, so each first steps and first draws on the next
  pass, the frame after the HP falls; joined at once, the flash comes up a pass
  ahead of retail's on all three sweeps (`ScreenFxState::module_fades_next_pass`;
  the film's arms 11, 14 and 18 read `.961` / `.955` / `.947` against `.992` /
  `.983` / `.992` with it). Grade
  `disassembly`, each arm held to the module image by the
  [differential](../tooling/retail-kernel-differential.md); the cast's
  [film](../tooling/cast-sequence-oracle.md#evil-seru-magic) reads `.788` with
  the calls run, against `.672` without.
- **The last hit is the tick's.** Arm 26 walks `actor_table[0 .. ctx[+0]]`,
  skips a dead or non-targetable seat, and calls
  `FUN_801DD4B0(0x327, ctx[+0x13], seat)` with the shape-A clamp
  (`0x801F8610` / `0x801F863C`), so it can kill a member the sweeps left
  low. It also stages the seat's knockdown at rate `2`.
- **Every hit raises its numeral.** Both the stager's sweep (`jal 0x801F44A0`
  at `0x801F8F1C`, behind the wrapper at `0x801F8F08`) and arm 26's hit
  (`0x801F8624`, behind `0x801F8610`) push each rolled seat's raw roll through
  the popup push before the clamp, and the band's fold is waived for these
  hits, so nothing else raises them. The recording shows the numbers over the
  party after each sweep and through arm 27, and so does the port. Port `World::push_sweep_popups` from both. Grade `disassembly` +
  `capture`.
- **Arms 12..15 cut each get-up two keyframes short.** Each arm opens, ahead
  of its countdown, on the same walk over the party row (`0x801F7418` in arm
  12, copies at `0x801F75FC`, `0x801F77CC`, `0x801F7998`): a seat whose
  committed clip `+0x1D9` is its get-up `+0x1F2` and whose node cursor has
  reached `stream[1] - 2` (`node[+0x4C][+0x88][1]`) gets `+0x1DA = 0` with the
  `+0x1DC` bump. The module runs ahead of the pass's anim tick, which advances
  the cursor once more and takes the bump's bit 0 to the cut (`FUN_80047430`
  `0x800478F4` -> `0x80047A3C`), so the get-up ends on keyframe `frames - 1`,
  a pass before its natural end, and its effect record gated on `frames + 1`
  never fires. Every other seat off its idle, the get-up before its release
  included, slides instead: `+0x38 +=
  dt * 0x801FA460[id]` (`0, 1, 1, 2` by character id), `dt` the frame delta
  `0x1F800393` (one vsync a tick on the engine's clock, not the battle frame
  step), and Noa's release takes `0x10` off it (`esm_get_up_slide`). A watch on the seats' `+0x1DA` / `+0x1DC` names the stores
  (`0x801F765C` / `0x801F7674`, `stream[1] - 2` = `23`, `26`, `13`) and the cut
  at `0x80047A40` on one pass. Port `evil_seru_magic_seat_writes` with
  `esm_releases_get_up`, held to the image by the differential
  (`esm_release.rs`). Grade `disassembly` + `capture`.
- **Arm 27 lets the knockdown play.** Every pass it stores rate `2` on each
  party seat and then `0` only on a seat whose committed clip `+0x1D9` is not
  its knockdown `+0x1F1` (`beq` at `0x801F8730` over the store at
  `0x801F8738`): a struck member falls at rate `2` and freezes where the clip
  ends, until arm 28 stores `2` again. The recording walks each member's node
  cursor through the arm and reads rate `0` from the clip's end.

- **Arm 0 stands the party in a half-size row.** For party seat `i` of `n`
  the loop (`0x801F6BE0..0x801F6D1C`) saves `+0x34..+0x3B` and the heading,
  then stores `+0x34` = the formation point's x (`0x800775E0 + (n * 3 + i) *
  8`) over six toward zero (`mult 0x2AAAAAAB` / `mfhi`, `2^32 / 6` with no
  shift), `+0x38 = 0x190`, `+0x46 = 0`, node `+0x72 = 0x800` and the node
  radius `+0x58` halved, which the separation pass reads as well. Arm 18's
  pass stands every party seat at `z = -0x400` as it hides them
  (`0x801F7C10..0x801F7C28`), in front of Juggernaut, and arm 26's
  knockdowns walk them on toward the lens. Arm 21 lifts the caster to
  `+0x36 = -0x380`, `x = 0`, `z = 0x400`, heading `0x800` at the same half
  scale (`0x801F7E80..0x801F7EB4`). Arm 27's pass copies every saved seat
  back and doubles the scales and radii (`0x801F8828..0x801F8904`), and only
  then reads the caster's `+0x34` / `+0x38` / `+0x46` for its shot
  (`0x801F8930..0x801F895C`), so arm 28 frames the restored pose; arm 28
  copies the party's back on every pass (`0x801F89E0..0x801F8A3C`). RAM dumps
  of a recording of the cast hold the row at `x = 0, -100, 100` and
  `z = 400` on arm 10, `-1024` from arm 19 to arm 26, the radius at `320`,
  and the caster at `z = 1024` from arm 21. Port `World::evil_seru_magic_row`
  over `esm_row_x`. Grade `disassembly` + `capture`.

- **Arm 0 halves each member's entry-5 end step.** The halfword it halves
  beside the scale is `+0x0E` of the sixth pointer of the member's action-entry
  table `0x801C9360[i]` (`lw 0x14` / `lhu 0xE` / `sra` at `0x801F6CD0..0x801F6D04`,
  saved at `0x801FA49C`): the end-of-clip displacement the commit paths apply in
  proportion to how far the clip got. Arm 27 copies it back. The port rewrites
  the installed entry in place (`esm_half_end_step`). Grade `disassembly`.

Arm 10 seats the creature at seat 7: Juggernaut's body (`jal 0x801F19EC` at
`0x801F70E4`), carried by `World::evil_seru_magic_creature` with the stores of
`0x801F70E4..0x801F7148`. From arm 20's pass the creature record's name stands at
the closed spell label's place until arm 27 takes it down (`0x801F7DDC..0x801F7E28`;
the battle HUD's `capture_caption_record_cast`). The screen fades are carried on
the engine's one fade seat; arm 26 spawns three at once, and the seat keeps the
last, the delayed white-in that arm 27 fades out of.

## The module owns the camera

Neither band's tick state calls a framing case of the action SM. The camera
is the module's, moved with two kernels:

- **the shot**: three stack trios (`sp+0x20` pitch / yaw / roll, `sp+0x28` TR
  with TR z raw, `sp+0x30` the negated focus) and a duration in display
  frames, handed to the tween builder `FUN_801D829C`. What varies per arm is
  where the halfwords come from: immediates, the negated creature seat
  `actor_table[7]`, a yaw `K - facing`, or a heading between caster and victim
  through `FUN_80019B28`. The builder runs once, on the arm's pass: each
  component's per-vsync increment is `ceil(|gap| / frames)`
  (`0x801D845C..0x801D8464`), and the walker adds it times the pass's frame
  step and lands each component on its own. A shot is therefore not an
  arrive-together glide over `frames / step` passes: a gap that does not
  divide by `frames` runs on the rounded-up increment and lands early.
  PROT 0905's arm-1 shot (yaw `1000` units over `0x60` frames) walks yaw
  `11` a vsync, which a PCSX-Redux cast's `cam.csv`
  ([cast-sequence oracle](../tooling/cast-sequence-oracle.md)) and
  `vera_summon_mid_cast`'s step table both read;
- **drifts**: values added straight into the pitch / yaw / TR globals every
  pass an arm runs (pitch `0x8007B790`, TR x / y / z `0x800840B8` /
  `0x800840BC` / `0x800840C0`), behind the module countdown. Under a shot
  still in flight a drift is spent on every component the shot moves: the
  walker `FUN_8002149C` adds `increment * step` and stores the endpoint back
  once the component reaches it (`0x800215C8` / `0x8002165C`), and its task
  lives until every component has landed, so the shot ends on its own
  endpoint. A component the shot leaves alone has increment `0`, which the
  walker skips, and keeps the drift; so does every component once the shot
  has landed (`BattleCamera::drift_module`). The two angle lanes land
  differently from the translation and focus lanes: the arming routine
  `FUN_80021248` stores each one's shortest arc to the endpoint
  (`0x80021330..0x80021364`), the walker takes the increment off that arc
  every pass and stores the endpoint the pass the arc goes negative
  (`0x80021510..0x80021534`). The live angle is never compared, so a turn
  across the `0x1000` wrap ends after its own arc whatever the live word
  reads: PROT 0962's arm-2 shot turns the yaw from `2484` onto `0x011`
  under arm 3's TR z drift and holds there.

A **one-frame cut spends its arc exactly on a step-`1` pass.** Over one
frame the builder's increment is the whole gap, so on a pass whose step is
`1` the walker takes the arc to `0`, which `bgez` at `0x8002151C` does not
count as landed: the task lives one more pass, adds the increment again and
stores every lane back onto the endpoint, the angles because their arcs go
negative and the translation and focus lanes because they stand at or past
it. Whatever the next arm drifts onto a lane the cut moved is spent on that
pass. PROT 0918's arm 0 cuts TR z onto `3276` and arm 1 adds `2 * scalar *
step` from the next pass; a `0x90` recording holds `3276` on two vsyncs and
climbs from the third, which the port reads row for row once the cut walks
as the walker does. Over the 29 Seru films the rows whose camera parts from
the recording's fall on eleven and rise on none (`0x90` `383` to `27`, Spoon's
`0x91` `432` to `15`, Terra's `0x9F` `1299` to `658`), the image means level. On a step of `2` or more the first pass overshoots the arc
and the task ends there. A module that stores the camera globals itself
arms no task at all: PROT 0917's arms 3..6 and `0xC` and PROT 0928's arms 3
and 4 write them with `sw` / `sh` and call no builder (arm 5's stores at
`0x801F6FB4..0x801F6FD4`), so a drift after one of them stands. The port
hands those directors' stores in as shots of `0` frames, which land at once
and arm nothing; kept alive like a cut, Barra's arm-4 store spends the arm-5
pull and its film reads `.938` for `.949`. Grade `disassembly` + `capture`.

Port: `cast_module_camera` (`ModuleCountdown`, `ModuleFollow`; the shot itself,
`ModuleShot`, is `battle_cam_script`'s) with one director per module. A director runs on the phase the body is about
to run and withholds the body's pass while an arm's gate holds. The battle
camera steps the shot (`BattleCamera::arm_module_shot` /
`arm_module_follow`) on both hosts. A module with no director arms no shot and
keeps the held pose.

The walker's translation and focus lanes add the signed increment and land once at or
past the endpoint, whichever side of it the value reads: a drift that starts as a shot
lands (PROT 0913's arm 11 over arm 9's `0x80`-frame shot) comes back to the endpoint
once and then runs free, where a step toward the endpoint would chase it for the rest
of the arm with the task alive and the angle lanes pinned.

### Summon-band camera

<a id="summon-band-camera"></a>
<a id="the-module-owns-the-camera-and-the-bands-length"></a>

From the actor freeze `0x34` on, states `0x35` and `0x36` only re-enter the
module through `FUN_801F1ED4`. The countdown is one word in the module's own
image (`0x801F7960` in PROT 0903), armed as a multiple of `*(0x1F80037D)` and
drained by `*(0x1F80037D) * *(0x1F800393)` per battle frame.

A walk arm hands the camera back to the action SM's framing: PROT 0903's arm
11 calls `FUN_801D5854(7, 6)` (case 6 on the creature) every pass, with
`6 * scalar * delta` added to the yaw base per pass. The yaw base
`ctx[+0x6DA]` is the action SM's own counter, not a module copy: the prologue
keeps drifting it, and once the module returns, the Done band's case 6 frames
the caster from whatever the walk and the drift left. The port loads the
director's `yaw_base` from the battle camera's counter before each pass and
stores it back after (as it does for PROT 0966's `0x780`).

A done arm can hand the camera back the same way. Aluru (`0x801F8894`), Theeder
(`0x801F80E4`) and Viguro (`0x801F78D4`) end on an arm that calls
`FUN_801D5854(ctx[+0x13], 8)` and returns done on that pass, so `0x36` leaves for
`0x37` there. The walker `FUN_8002149C` steps the case-8 tween in that frame, and
`0x37`'s case 6 builds from the walked pose on the next pass. An Aluru RAM image at
the done arm holds the dead victim's colour word `0x20080200` and `+0x21C = 0xC8`
(the arm hides it only after the call, `0x801F88BC`), so case 8 takes the death
framing, pitch `0x140` and TR y `0x300`, and the walker's first pass reads pitch
`108`. The port's camera walks a case-8 frame the module armed on the band's last
pass before it lets the shot go, and holds the next framing for that pass
(`BattleCamera::release_module_shot`). The same holds for a module with no done-arm call:
`0x36`'s exit pass frames nothing (`0x801E4CA8..0x801E4D4C`), so the walker steps the
module's last shot there, and `0x37`'s case 6 starts a pass later. `0x37` stores the exit
depth `0x800` behind its case-6 call (`0x801E4D68`, `0x801E4E70`) and `0x38` calls no
framing case, so the camera first reads `0x800` at `0x50`'s call.

Directors, each read off its own tick's disassembly:

| PROT | Kind | Covers |
|---|---|---|
| 0903 Gimard | full | the whole choreography ([phase table](#worked-example-prot-0903-gimard)), its spawn calls and its two caption arms; the caption shows through `battle_hud::battle_move_name` until the band's `0x37` exit |
| 0904 Theeder | camera-beside, gating | the countdown gates of arms 2..6 and 14 and the camera arms beside the ported tick body, which paces arms 7..13 ([module notes](#prot-0904-theeder)) |
| 0906 Gizam | camera-beside, gating | every countdown gate, the phase-5 stager record clock and the camera arms 0, 1 and 7..13 ([module notes](#prot-0906-gizam)) |
| 0905 Vera | full | the whole choreography, plus a third kernel: arms 8..10 write the camera globals directly every pass (pitch `0x8007B790`, TR y / z), a drift on top of arm 8's cut. Its gate is the `bgez` form (hold while the word is non-negative). Arm 5 advances the phase by 3, so arms 6 and 7 are unreachable |
| 0907 Nighto | full, beside the ported body | the summoning on the victim's grid cell (the same arithmetic as Zenoir's), the TR z drift of arms 5..7, the creature framings of arms 8..12, the spell and attack captions of arms 7 and 8, and every countdown gate; arm 10's clip gate. [Notes](#prot-0907-nighto) |
| 0908 Zenoir | full, beside the ported body | the framed point is the victim's `0x200` grid cell half a unit back toward the caster; arm 3 waits on the **band's** timer `ctx[+0x6D8]` (the sustain `0x35`'s own `0x78` frames) before arm 4 seats the creature and reuses that word as the module's countdown. Arms 6..12 gate on the creature's clip, its reach and its height, and arms 11 and 12 write the camera globals. [Notes](#prot-0908-zenoir) |
| 0909 Viguro | full, beside the ported body | the countdown gates, arm 4's arrival gate, the creature and enemy-row framings (arm 13's on the live yaw) and the yaw drift of arms 11..14; its two rendezvous are released by its own parts. [Notes](#prot-0909-viguro) |
| 0910 Swordie, 0911 Orb, 0912 Freed, 0913 Nova | body-paced | every camera arm, drift and caption, on the arm clock of [body-paced directors](#body-paced-directors); the ported holds pace the band ([arm holds](#prot-0911-0913-arm-holds)) |
| 0914..0917, 0920, 0921, 0923, 0928..0934 | whole chain | every gate, phase store, shot, drift, caption, the creature seat and its clips; owns the module phase to `0xFF`, paces the band and lands the outcome on its hit arm ([summon-creature directors](#summon-creature-directors), [Aluru](#prot-0916-aluru), [Slippery](#prot-0920-slippery)) |

Per-module details:

- **0903 walk-in.** It is the creature clip's root motion: arm 11 turns the
  creature onto the victim, whose seat is its target `+0x1DD`, and the anim
  tick's positive-speed term steps it while the range poll fails. The
  capture's creature runs at `+0x21D = 4`, half rate, on its record's walk
  clip, whose root speed is `56`: about 28 units a vsync. The port sets the facing and target and lets that term move the
  body; a 32-unit step remains for a creature whose clip carries no speed.
- **0923** counts its drift on the frame delta alone (`8 * delta` off the
  word, `4 * delta` off TR z). **0917**'s arm 1 gates on the camera itself,
  climbing TR y until it reaches `0x800`. **0931** and **0930** dispatch
  through a jump table at the image head (`sltiu 0x20`).
- **Terra and Meta** drain their countdown by the frame delta alone; **Iota**
  by `scalar * delta` while pulling TR z in by the same amount; **Aluru** moves
  the band timer `ctx[+0x6D8]` itself (`scalar * 20`, drained under `bgez`).
- **Meta**'s arm 1 is a swing written into the globals (pitch `-4 * delta`,
  TR y `+12 * delta`, TR z `-12 * delta`) that passes once its `0xC0` word
  falls below `0x41`. Its arm 4 writes five halfwords of the camera block at
  `0x80083FF8`, and Mule's arms 1 and 2 drift `0x80089120`; a module nudge
  carries neither.
- Aluru's arm 1 and Ozma's arm 2 skip the band-timer wait when the timer is
  already spent (a phase step of `2`), which the directors store as a jump.

Two gates the engine reads as already open: the creature stream load
(`FUN_8003EAE4` / the `0x8007BDB0` token) and the CD poll `FUN_8003F2B8(1)`.
The engine has the record resident, so a module that spends its opening frames
on the load (Nova sits in arm 2 on that poll through most of the sustain)
frames differently until a director models the read.

### Capture-band spawns

<a id="capture-band-spawns"></a>

The capture band's pager (`0x6E`) only streams the module image in: nothing
of the module is on screen through `0x6E` / `0x6F`
(`che_delilas_megaton_press_mid_cast` holds `0x6F` with no part alive). A
module whose arms are not ported seats its whole record set at the caster on
the band's first `0x70` tick, where its first arm runs
(`CastFxState::capture_fx_pending`); seated at the pager, the records drew
through the fade and ran out before the arms that seat them. The bodies
below instead seat their spawn calls on the passes their arms make them inside
`0x70` (`cast_module_camera::capture_arm_spawns`, keyed on the module and the
body the trampoline picks, `capture_spawns_per_arm`), which also keeps a
cell's other bodies' records off the screen:

| Module, body | Arms that seat | Stager (op `0x20`) |
|---|---|---|
| 0966 Evil Seru Magic, `0x801F6A74` | 46 calls at literal points over arms 2, 4, 10, 23, 26 | not ported: the records only it seats go in as the body first ticks |
| 0938 Mystic Circle (`0xB7`), `0x801F69EC` | arm 0 the circle `0x801F7D5C` and the ray caller `0x801F7DC4`; arm 1 `0x801F7FE8` on the countdown's expiry; arms 2 and 3 on the caster, each pass flushing the part pool first (`jal 0x80050E74`) | `FUN_801F7AB8`: arm 2 seats a ray `0x801F7DF4` on the caller, which `0x801F7DC4` calls every eleven frames |
| 0962 Ultra Charge (`0xA5`), `0x801F69D8` | arm 0 the ring caller `0x801F86B8` on the caster and three camera-locked discs; arm 1 one ray `0x801F876C` on **every** pass, rolled `rand() % 0x1000` about Z (`capture_arm_spawns_every`) | `FUN_801F813C`: arm 2 seats three rings on the caller, which `0x801F86B8` calls every fifteen frames |
| 0940 Mystic Shield (`0xAC`), `0x801F7240` | arm 1 `0x801F82D4` and arm 3 four records on the caster as each passes; arm 2 every eighth pass `0x801F8370` and every fourth an `efect.dat` effect `3`, arms 4 and 5 every eighth pass `0x801F84EC`, off the body's pass counter `0x801F8650` (`capture_arm_counted`, keyed on the action: Glare runs arms of the same numbers and makes none of them); arm 4 the [sphere](#the-mystic-shield-effect); arm 7 flushes the pool | `FUN_801F82CC` is a bare `jr ra` |
| 0940 Glare (`0x3C`), `0x801F69F8` | arm 0 the sphere `0x801F858C` on the shot it built (the negated caster focus and the shot angles, scale `0x1000`, `0x801F6C58..0x801F6C6C`); arm 1's pass flushes the pool (`0x801F6DE4`), which ends the sphere and the two held fades arm 0 parked in the pool's tail words `0x801C92E8` / `0x801C92EC` (`capture_arm_spawns_for`, `capture_arm_flushes_pool_for` key both on the action) | shares Mystic Shield's |
| 0944 Guilty Cross (`0x37`), `0x801F6A04` | arm 1 two camera-locked records on the zeroed stack trios; arm 2, after flushing the pool, three on the victim, the third `0x801F81E8` then stored `+0x16 = -0x1200`, `+0x42 = 1` (`capture_spawn_pokes`); arm 3 three on the victim as the hit lands; arm 4 flushes the pool | `FUN_801F7F2C`: arm 0 `0x801F7FE8`, arm 1 `0x801F8244` and `0x801F8290`, arm 2 `0x801F8290`, each at the caller's scale; the arm-3 record `0x801F8210` calls arms 1 and 2 |
| 0946 Call Wave (`0x55`) / Big Wave (`0x56`), `0x801F69FC` | Call Wave's arm 0 the ray caller `0x801F78CC` on the caster's `+0x3C`; Big Wave's arm 4 the wave caller `0x801F7C44`, arm 5 nine records, arm 6 four, after halting every handle it keeps (`capture_arm_spawns_for` keys arm 0 on the action) | `FUN_801F76C4`: arm 0 three rings and eight rays `0x801F7970` with per-ray `rand()` waits, leans, lengths and rolls; arm 1 one wave `0x801F7BF8` into a sixteen-slot handle table while the phase is below `7`, whose ended waves the module's epilogue frees every pass (`0x801F7654..0x801F7690`) |
| 0959 Megaton Press (`0x7A`), `0x801F69F0` | arm 0 `0x801F884C` on the caster; arm 8 ten records on the caster; arm `0xB` five on the caster mid-jump, after a pool flush; arm `0xD` five on the victim's body point turned to the caster; arm `0xE` eleven on the victim's body point at floor height (scales `0xC00` / `0x800` / `0x1000`), after a flush; arms 4 and `0xF` flush | `FUN_801F8250`: arms 1 and 4 two rings of twelve rocks around the origin, rolled off `rand()`; arm 3 four rolled records and a held white parked at `ctx[+0x102C]`; arm 2 a flush, the kill of that white and a `0x40`-frame fade-out ([below](#prot-0959-megaton-press)) |
| 0960 Plasma Strike (`0x7B`), `0x801F74E4` | arm 0 `0x801F8768` on the caster; arm `0xD` four records on the victim's floor point turned to the caster; arm 4 flushes | `FUN_801F86B0`: arm 0 `0x801F8784` and `0x801F87E0`, arm 1 `0x801F8B40`, arm 2 `0x801F8C74`, each on the caller |
| 0961 Final Crisis / Dead End Crisis (`0xB4` / `0xA1`), `0x801F69D8` | arm 0 `0x801F7AB4` on the caster; arm 2 three records and arm 3, after flushing the pool, eleven, all on the caster's trio lowered `0x200` on height and depth in the evolved Cort's formation (`CasterShifted`, `capture_arm_spawns_in`); arms 1, 3 and 5 flush the pool on their pass | `FUN_801F78A4`: arm 0 `0x801F7AD0` and `0x801F7B1C`, arm 1 `0x801F7DB0`, arm 2 two records then four shards `0x801F7E80` with five `rand()` pokes each, arm 3 `0x801F8234` and `0x801F8278` |

The ported stagers run off the parts' own calls
(`chaos_breath_cell_stager_spawns`, `guilty_cross_cell_stager_spawns`,
`call_wave_stager_spawns`, `blade_breath_cell_stager_spawns`,
`dead_end_crisis_stager_spawns`, via
`World::run_part_stager_calls`) and
only for the bodies above; the cells' other bodies (Chaos Breath, Glare, Curse All and
the rest of their cells) keep the whole-set placement. Big Wave's arm 6 also
ORs `0x20` into `+0x52` of the first two records it seats
(`0x801F7204..0x801F723C`), which lifts the model draw's origin near reject
(`0x8001B1A8..0x8001B1DC`); a recording holds those two at view depths from `328`, so
the reject never fires on them and the engine does not model it. The sheet that
reads "too few packets" is a [raised `+0x42`](renderer.md#what-a-raised-0x42-draws).

The Call Wave rays grow their length channel `+0xC8` off the rate op `0x1C`
stores at `+0xCA` ([move-vm.md](move-vm.md#opcode-reference)); with the rate
kept in a field nothing read, they had drawn at length zero.

**A pass is a battle frame, not a tick.** Ultra Charge's arm 1 seats its ray
once per pass of the body, and the frame driver re-enters the body once per
`VSync(step)`. The engine ticks the module on every display tick, so it seats
the ray on the tick that opens a battle frame (`BattleFrameClock`); seated on
every tick, `cort_evolved_ultra_charge_mid_cast` drew 127 live rays where the
state holds 33. The state's consecutive rays stand four vsyncs apart (their
waits differ by `32`, eight a vsync): that pass runs past its step, an
overrun the engine's two-vsync default does not reproduce, so the engine
holds about twice retail's count.

The same holds for an arm's **hand-over**. An arm that finishes stores the
next phase and returns, so the next arm runs on the next pass - a battle
frame later. On the per-vsync cadence the engine enters the module every
tick, so a run of arms that each finish on their first pass (Big Wave's
arm 0 cut, `0x801F6B08..0x801F6C34`, then arm 4's pan,
`0x801F6E90..0x801F6F2C`) would walk one arm a vsync. `World::module_pass`
holds the band after a hand-over until the tick that opens the next battle
frame; the arms keep their one-vsync drains, so an arm's own span is
unchanged. On retail's cadence the pass is already a frame.

<a id="the-rest-of-a-handing-over-pass"></a>

The pass that hands over still drifts the camera globals by `k * delta` before
it stores the phase (Gola Gola's arm `0xB` adds `yaw += 4 p` and only then tests
the park). The port's pass stops on the tick that hands over, so on a step-`4`
pass that tick alone drifts a quarter of retail's: Gola's arm 12 would open `96` yaw units
short and stand `128` short to the band's end. `World::module_pass` re-applies
the handing-over tick's own drift (`CastFxState::module_tick_drift`) for the
ticks of the pass it does not run. A body-paced director's first tick in an arm
carries the new arm's drift (`drift_after_shot`), which is left out. So does a
pass that drifts and then cuts: PROT 0933's arm 8 drifts the globals ahead of its
gate (`0x801F73C4..0x801F7424`) and its passing pass then builds its shot from
them (`0x801F7504`), so the shot's pose is where the pass leaves the camera. Re-applied
after the shot, the rest of the pass would stand Terra's arm 9 `12` yaw units off the cut it
opens on, and arms `0xA` / `0xB` `36` TR units off; the summon band drops the rest
when the handing-over tick armed a shot ahead of its drift. Grade `disassembly` +
`capture`.

A shot built over the drift keeps the rest of it. Gola Gola's hit arm `0xD` drifts yaw,
pitch and TR z by the whole pass (`0x801F74F0..0x801F74FC`) and then reads the yaw global
back for its `0x40`-frame framing of the target (`0x801F7630`), so the shot's yaw has no
gap: its increment is `0` and the walker leaves the lane to arm `0xE`'s drift. The port's
director aims the yaw at the whole pass's drift, and a band that drops the rest of the pass
behind the shot would, on a pass that hands over on its first tick, open the lane `64`
units short, walk them as a tween and store its endpoint over arm `0xE`'s drift when
it lands: the `0x8C` film's yaw would fall back `252` units forty vsyncs into the arm. The
director raises `ArmDirection::drift_first` there, and the band drifts the rest of
the pass and arms the shot again over it (`World::module_pass`, the capture band's
drift-first order); the film's arm `0xE` reads `.996` (`.956` without it) and its camera holds
retail's yaw to the unit. Grade `disassembly` + `capture`.

The pass whose last gate returns `0` drifts the same way: the drift sits ahead of the gate, so
retail's one call spends `k * delta` there before the band leaves. Glare's arm 3 (PROT 0940,
`0x801F71B4`) pulls TR z `-8` a vsync, and the recordings read `2032` on the pass that leaves
`0x70` where the port's one finishing tick stopped at `2048`, a gap the Done band's tween then
carried; Iota's last arm reads `1620` on the pass that leaves `0x36` against the port's `1612`.
`World::module_pass` re-applies the finishing tick's drift and nudge for the ticks of the pass
it does not run, as it does for a hand-over, in the capture band's `0x70` and the summon band's
`0x36`. The summon stager also lets go in the sustain `0x35`, where the module runs on in `0x36`:
owed there too, a pass of drift landed on `s9C`'s arm 4 and the film fell `.994` to `.862`.
Grade `disassembly` + `capture`.

Spoon's arm 6 (PROT 0919, TR z `+= p >> 3`, then `jal 0x801D829C` at `0x801F7874`) and Nighto's
arm 5 (PROT 0907, the `0x10`-frame shot at `0x801F764C`) build their passing shot over the whole
pass's drift the same way, and raise `ArmDirection::drift_first`; armed off the handing tick's
one vsync, their TR z lanes opened `3` and `8` units short and stood there until they landed.
Grade `disassembly` + `capture`.

That drift goes in **ahead of** the pass's stores and shot, the order
[every capture body runs](#capture-drift-ahead-of-the-gate): each arm drifts the globals first, tests its
countdown, and only then makes its pass stores and its builder call `FUN_801D829C`
(PROT 0959 arm `0x0A`: the drift at `0x801F756C..0x801F7590`, the `jal` at
`0x801F7664`). A cut made over the whole pass's drift lands on its own endpoint, so
`World::module_pass` re-makes the tick's pose stores and re-arms its shot
(`CastFxState::module_tick_after_drift`) after the rest of the drift. Drifted after
the cut instead, Plasma Strike's arms 7, 9 and `0x0B` each open a step-`2` or `3`
drift past retail's (`yaw 496`, TR z `1075` against `512` / `819` on arm 8 of the
`--retail-steps` film), and that offset rides through arm `0x0E`, where the column
stands off its frame: `nivora_duel_pre_plasma_strike` (`--retail-steps`) reads arms
`8..0x0D` `.97..1.00` against `.59..81` drifted after and arm `0x0E` `.90` against `.47`. Drifted
after, PROT 0959's arm `0x0A` cut carries three ticks of its own drift
into arm `0x0B` (pitch `-12`, TR y `+96`); drifted first, `nivora_duel_pre_megaton_press`
(`--retail-steps --rand-track`) reads arms `0x0B..0x11` on retail's camera to the
unit. Of the other enemy films only the Thunder Storm, Dark Typhoon, Shadow Break,
and Earthquake (Saryu, Rock Lizard) casts reach a pass of this shape;
`battle_jouind_gilium_lv3_thunder_storm_mid_cast` (`--retail-steps`) reads arms 5 / 6
`.90` / `.87` against `.80` / `.77`, the rest move by `.003` or less. Grade `disassembly` +
`capture`.

The seat moves an arm makes ahead of its gate scale the same way, and so does its
focus z drift. PROT 0958's runs carry the caster `-8 s` a vsync on every pass of
arms 9 / 10 (`0x801F76AC`, `0x801F78E0`), and a retail film walks it `-256` a step-`4`
pass from `0x180` to `-0x540`, the passing passes included. The port's runs lost the
rest of each passing pass and stood it about `330` units short as arm 11 cut to the
victim. `World::module_pass` therefore repeats the moves of the arm's last held tick
(`CastFxState::module_held_moves`: the caster's and the victim's writes that store
no position, and the focus z) for the same ticks. The handing-over tick's own writes
are not the record, since they also carry the arm's passing stores (a knockdown's
`0x300` shove). Grade `disassembly` + `capture`.

### The Mystic Shield effect

<a id="the-mystic-shield-effect"></a>

PROT 0940's arm 4 (`0x801F7640..0x801F7684`) seats two **SCUS-resident**
records on the first monster seat - position its display trio `+0x3C`,
rotation `+0x44`, scale `0x1000` - and keeps the first as the shield word
`_DAT_8007BD84`:

- `0x80078644`, the sphere: a draw-kind-4 default-arm disc (`+0x9E = 0x100`,
  sixteen columns, radius ramping to `224`, heights `-256` / `-192`),
  camera-relative (`+0x52 = 0x380`), additive (`+0x74 = 0xC9000000`),
  textured off page `0x16` / CLUT `0x7940` - the [boss effect
  page](battle.md#the-boss-effect-page);
- `0x80078720`, a render-mode-4 scroller rolling that page's rect
  `(0x180, 0x100, 0x20, 0xFF)`.

The sphere's program loops on a `0xFFF` wait, so nothing ends it but the
actor pass `FUN_8004CE2C` (`0x8004D534..0x8004D674`). Every frame of an
`0xB4` fight with the word up it reads the first monster seat's colour word
`+0x04`: non-zero, the sphere is drawn (`+0x56 = 4`), takes the seat's render
scale and its display trio (`+0x3C..+0x43` over the node's `+0x14..+0x1B`),
and the half-HP break test runs; zero, the sphere is hidden
(`sh zero,0x56(v1)` at `0x8004D670`) and the test is skipped. The break seats
the burst `0x800786C4` on the sphere, retires it, clears the word and sounds
`FUN_8004FE5C(0x10D, 3)` (`0x8004D648..0x8004D660`) - the cue funnel's high
runtime leg on the first monster seat's bank.

Port: `World::raise_mystic_shield` at the arm-4 seam and `World::tick_mystic_shield`
in the actor pass, over `CastFxState::mystic_shield_fx` - a scene of its own,
since the cast scene is retired when the next action opens.

The scale is the seat's node `+0x72` (`lw 0x22C` / `lhu 0x72` / `sh 0x72` at
`0x8004D578..0x8004D590`), not the spawn's `0x1000`. It shows under
[Evil Seru Magic](#prot-0966-evil-seru-magic): arm 21 stands Cort at half scale and
arm 27 restores him, so a shield still up from an earlier turn draws at half size
through arms 22..26, and arm 22's dolly reaches it on retail's pass. A
`--retail-parts` recording holds the sphere at scale `0x800` from arm 22's first
pass. Grade `disassembly` + `capture`.

The two parts are list nodes of the battle pass, so they take one part tick a
battle frame, `step` vsyncs of it, like the cast's own parts. The scroller's
period countdown shows why it matters: `FUN_80021DF4` drains `+0xC6` by the step
and rolls the rect `(i16)+0xCE * step` rows on the pass the counter underflows,
reloading the period `2`. A step-3 or step-4 pass fires every pass (one row a
vsync); a one-vsync tick fires every third (a row every three vsyncs), and an
engine that ticked the scene every vsync left the sphere's colour bands a third
as fast as retail's - blue where retail's sphere stands purple. The boss-stage
effect trees (`CastFxState::stage_fx`) run on the same pass. The records are read
off the disc's executable (`DiscTables::scus`). The Guilty Cross and Mystic
Circle captures hold the sphere from an earlier turn, which their seed raises
([retail-compare](../tooling/retail-compare/battle-walks.md#the-mystic-shield-a-capture-already-holds)).

### Capture-band camera

<a id="a-capture-class-module-owns-the-camera-in-0x70"></a>

State `0x70` runs the module through `FUN_801F2160` and leaves for `0x71` when
that returns zero (`0x801E50C8..0x801E50E8`). The camera holds the pose
`0x6F`'s last case-6 pass left and moves only where the module moves it. Port:
`cast_module_camera::capture_camera_director`, keyed on `(entry, body)`. The
finishing arm's yaw store `ctx[+0x6DA] = 0x780` is applied as the module finishes
(`capture_exit_yaw_base`, which lists the bodies and their store sites). The action SM
advances the counter once a pass ahead of its state switch (`0x801E29E4..0x801E2A24`),
so the store from inside `0x70`'s arm stands that pass undrifted: `0x71` reads `0x780`
and the first Done pass `0x784` (`cort_evolved_card_pre_doomsday`). Stored ahead of the
pass's drift, the yaw stands one step on, and Doomsday's `0x50` / `0x51` camera runs three
to six units of yaw off retail's (`0x51` `.943` against `.809`;
`BattleCamera::set_action_yaw_base_after_drift`). So is the
style clear beside it: `0x70` stores style `1` each pass and the finishing arm's
`sb zero,0xd` undoes it, so the Done band's case 6 frames from the default side, not
half a turn round (`rugi_rogue__rogue_flame`'s `0x71` and `0x51` track retail's yaw to
three units). The bodies without that store keep the half turn
(`capture_exit_clears_style`).

| Body | Shots and drifts | Countdown |
|---|---|---|
| 0940 `0xAC` Mystic Shield, `0x801F7240` | arm 0's shot behind the caster (pitch `0x200`, TR `(0, -0x100, 0x400)`, `0x40` frames); drifts on arms 2, 4, 5, 6 | `0x801F864C` gates arms 1..7: seeded `scalar * 0x60`, re-armed `scalar << 8` / `<< 6` / `* 0xC0`. `cort_mystic_shield_mid_cast` sits in arm 1 with `496` left, 34 vsyncs into the shot |
| 0944 `0x37` Guilty Cross, `0x801F6A04` | arm 0's `0x20`-frame shot behind the caster (TR `(0, 0x600, 0x800)`), arm 2's cut to the victim (pitch `0x100`, TR `(0, 0x400, 0xA00)`), arm 4's cut back; TR z drift on arms 1 / 2 / 5 (`+4`) and 3 (`+32`); arm 3 drops the cross arm 2 parked at `0x801F836C` (`+0x16 += step << 8` once the word is at or under `scalar << 4`, `-0x200` as it passes) | `0x801F8360` gates arms 1..5 |
| 0962 `0xA5` Ultra Charge, `0x801F69D8` | arm 0's `0xC`-frame shot behind the caster (TR y `0xC00` when the formation's first monster is `0xB5`, `0x240` otherwise; TR z `0xC00`); arm 1's TR z drift of `scalar * delta` | `0x801F89AC`, seeded `scalar * 0x180`. The body has no other port, so the director owns the phase (`0 -> 1 -> 0xFF`) |
| 0961 `0xA1` / `0xB4` Dead End Crisis / Final Crisis, `0x801F69D8` | four `a3 = 1` cuts on the caster at depth `ctx[+0x6D0]`: arm 0 behind it (TR y `0x800` in formation `0xB5`, `0x200` otherwise), arm 1's low cut, arm 2's pull-out (`depth + 0x400` in `0xB5`), arm 5's return (TR y `0x800`); drifts below; in `0xB5` the caster's rate `+0x21D = 3` beside the clip `6` arm 1 stages (`0x801F6D5C`) and on every arm-2 pass (`0x801F6ED4`) | `0x801F82E4`; the phase chain is ported (`DEAD_END_CRISIS_CHAIN`), so the director runs the countdown table and leaves the phase alone |
| 0938 `0xB7` Mystic Circle, `0x801F69EC` | arm 0's cut behind the caster (pitch `-0x40`, TR `(0, 0x600, 0x600)`), arm 2's cut to the front (pitch `0x180`, TR `(0, 0x600, 0xC00)`); drifts on arms 1 / 2 (TR z `+4`, TR y `-1` a vsync) and 3 (`+96`, `-29`); the caster's rate `+0x21D = 4` beside the clip `7` arm 1 stages (`0x801F6CD8`) and on every arm-2 pass (`0x801F6D9C`) | `0x801F8040`, **absolute**, not scalar-scaled: `0x800`, drained `8 * delta` |
| 0938 `0x4E` Chaos Breath, `0x801F726C` | arm 0's `0x100`-frame shot on the caster (pitch `-0x40`, TR `(0, depth / 3, depth / 2)`, the caster turned on the row's centroid), arm 1's `0x100`-frame pull-out (pitch `0x40`, TR `(0, depth / 2, 3 * depth)`); records `0x801F7BC8` at the model scale and `0x801F7C40` ahead; every arm-1 pass pulls the party row in `2 * step` | `0x801F8040`, the `CHAOS_BREATH` table |
| 0950 `0xAB` Shadow Break, `0x801F6A24` | arm 0's `0xC`-frame shot, the party hidden through arms 1 and 2 and shown on 2's pass, `0x20`-frame cut (pitch `0x180`, TR `(0, -0x200, 0x600)`) and three one-frame cuts on the caster (arms 4, 6, 7); each arm's TR z, TR y, pitch and yaw drift ahead of its gate; arm 2's blades, arm 8's rise, arm 9's fall with its blade halt, arm 10's burst and a thirteen-point ring of three records; arm 11 fades every record | `ROLLING_FLARE_SWEEP` table |
| 0946 Call Wave `0x55` / Big Wave `0x56`, `0x801F69FC` (`SINGLE_BODY`) | below | `0x801F7F20`; the director owns the phase and finishes the module at arm 8 |
| 0953 Terio Punch, `0x801F69FC` (`SINGLE_BODY`) | below | - |
| 0957 `0x77` Thunder Storm, `0x801F6A14` | [below](#prot-0957-thunder-storm) | `0x801FA278`, seeded `0x600`, drained `8 * delta`; the director owns the phase |
| 0944 `0x53` Curse All, `0x801F7470` | arm 0's `0x20`-frame shot on the caster (TR `(0, 0x400, ctx[+0x6D0] / 3)`), arm 1's `0x80`-frame pull to TR z `ctx[+0x6D0]`, arm 2's cut on the row's `FUN_801DCEAC` centroid (TR `(0, 0x500, 2 * extent)`), arm 3's `0x60`-frame pull to `3 * extent` | `0x801F8360`, seeded `scalar << 5`; PROT 0944's per-arm record tables and pool flushes are Guilty Cross's ([below](#curse-all-keeps-its-rings)), and this body seats `0x801F7FD0` and `0x801F8038` itself |
| 0941 `0x51` Steal, `0x801F730C` | case 6 on the caster through every arm; no `FUN_801D829C` | `0x801F83EC`, seeded `scalar << 5`; arm 1 holds on `FUN_8004E2F0` instead |
| 0955 `0x73` Void Accessories, `0x801F6A28` | arm 0's `0xC`-frame shot on the caster, arm 1's `0xA0`-frame pull (pitch `-0xA0`, TR `(0, 0x740, ctx[+0x6D0] / 3)`), arm 2's cut on the victim (TR `(0, 0x300, 0x600)`), TR z `+scalar` through arms 3 and 4 | `0x801F9D28`, seeded `scalar * 12` |
| 0960 `0x7B` Plasma Strike, `0x801F74E4` | [below](#prot-0960-plasma-strike) | `0x801F8E50`, seeded `scalar * 12`; arms 5, 6 and `0xD` gate on the caster's clip instead, arms 7..`0xF` re-arm by storing |
| 0958 `0x79` Blazing Slash, `0x801F6DD8` | [below](#prot-0958-blazing-slash) | `0x801F93B8`, seeded `scalar * 12` and re-armed by adding; arm 24 holds on the victim's knockdown clip instead. The phase port (`blazing_slash_tick`) keeps the phase, so the director carries the countdown |
| 0959 `0x7A` Megaton Press, `0x801F69F0` | [below](#prot-0959-megaton-press) | `0x801F9624`, seeded `scalar * 12`; the phase chain is ported (`MEGATON_PRESS_CHAIN`), so the director runs the countdown table and leaves the phase alone |
| 0962 `0xA2` / `0xA3` / `0xA4` Blade Breath / Thunder Needle / Gigaton Press | [below](#prot-0962-koru-charge-bodies) | none: each strike waits on the caster's node cursor, each tail on the cursor or the victim's settle |
| 0965 `0xB6` Doomsday, `0x801F69D8` | [below](#prot-0965-doomsday) | `0x801F8370`, counted in **vsyncs** (drained by the bare frame step), seeded `0x20`; arm `0x0C` then waits on the target row's settle |
| 0960 `0xA6` Neo Star Slash, `0x801F69D8` | [below](#prot-0960-neo-star-slash) | `0x801F8E50`, seeded `scalar << 5`; the chain (`NEO_STAR_SLASH_CHAIN`) carries the phase, so the director carries the countdown |
| 0955 `0x6E` Kiss of Death, `0x801F86A4` | arm 0's `0xC`-frame shot on the caster (pitch `-0x20`, TR `(0, 0x400, ctx[+0x6D0] / 3)`), arm 1's `0xA0`-frame pull-in (pitch `0x80`, TR z `ctx[+0x6D0] / 2`), arm 3's cut on the victim after turning it to the caster (TR `(0, 0x500, 0x600)`); TR z drift `scalar * delta` on arms 4 and 5 | `0x801F9D28`, seeded `scalar * 12`, re-armed `<< 7` / `<< 5` / `<< 7` / `<< 7`; the body's chain is ported (`kiss_of_death_tick`), so the director carries the countdown, the records and the tints ([below](#prot-0955-kiss-of-death)) |
| 0942 `0xAA` Dark Typhoon, `0x801F69F4` | arm 0's `0xC`-frame shot on the caster (TR `(0, 0x500, 0x600)`), arm 1's cut (pitch `0x40`, yaw `0x900 - facing`, TR `(-0xC0, 0x900, 0x200)`), arm 2's cut (pitch `0xC0`, TR `(0, 0x600, 0x400)`); drifts on every arm past 0 and the vortex records ([below](#prot-0942-dark-typhoon)) | `0x801F88B4`, seeded `scalar * 0x180`; the chain is ported (`POWER_UP_AA_CHAIN`), so the director carries the countdown. Without the director the cast's camera stood still and its parts were the whole-set placement, all run out before arm 1 |
| 0936 `0x4B` Hyper Crush, `0x801F69D8` (`SINGLE_BODY`) | arm 0's `0x40`-frame shot (pitch `-0x40`, TR `(-0x100, 0x500, 0x400)`); arm 1 re-issues a `0x40`-frame shot every pass off the module word; arm 2's cut (pitch `0xC0`, yaw `0xF00 - facing`, TR `(0x800, 0x500, 0x800)`); arm 4's TR y shake (`0x580` odd passes, `0x500` even); arm 5's cut on the point ahead of the caster; TR z drifts `4s` / `2s` / `s` on arms 6..8; arms 5 and 6 draw sixteen streak ribbons (trail `4`) round the arm-3 point off the ring word `0x801F8178` | `0x801F8174`; the chain carries the phase. Arm 4 leaves on its sixth pass (`0x801F817C`), which the director holds; arms 1 and 3 seat three and eight records on points `(104, 88)` and `(449, 134)` off the caster's facing |
| 0937 `0x4C` Hyper Lightning, `0x801F69D8` (`SINGLE_BODY`) | arms 0 and 1 are Hyper Crush's on their own three records; arm 2's cut (pitch `-0x20`, yaw `0x900 - facing`, TR `(0x1C0, 0x480, 0x800)`, `0x20` frames) with the party hidden and six records `600` ahead of the caster at height `-0x166`; arm 4's five more; arm 5 turns the victim to the caster and cuts on it (yaw `0xA80 - facing`, TR `(0, 0x480, 0x500)`), shows it, hides the caster and seats two records on it; TR z `+4s` on arms 4 / 5, `+s` on arm 6; arm 7 pushes TR z `+s` until its first hit, then re-cuts every pass to the victim (TR `(0, 0x480, 0x800)`), each hit flashing it; `0xFF` shows the caster again | `0x801F8090`; the chain (`HYPER_LIGHTNING_CHAIN`) carries the phase |
| 0956 `0x75` Paralyzing Wave, `0x801F69D8` | arm 0's cut on the caster's display pair (TR `(0, 0x280, ctx[+0x6D0] / 2)`), every seat hidden but the caster, four records on the shot; arm 1's cut on the victim (TR `(0, 0x380, 0x600)`), the victim shown and the caster hidden, three records after the pool flush; TR z `+s / 2` on arms 1..3; arm 3 raises the pooled parts' level to `0x1000`, which ends the cast, and its leaving pass still drains the countdown by its whole step (`0x801F7148..0x801F71B0`) | `0x801F86A0`, seeded `scalar << 8`; the chain (`WATER_HAZARD_75_CHAIN`) carries the phase |
| 0955 `0x60` White Shield, `0x801F8F0C` | three shots behind the caster on its live pair, TR y `0x400`: arm 0's `0xC`-frame shot (pitch `-0x20`, TR z `ctx[+0x6D0] / 2`), arm 1's `0x100`-frame pull (pitch `0x80`, TR z `ctx[+0x6D0]`), arm 2's `0x40`-frame level-off (pitch `0`); arm 3 is the buff | `0x801F9D28`, seeded `scalar * 12`, re-armed `<< 8` / `* 0x60`; the chain is ported (`white_shield_tick`), so the director carries the countdown and its hold. `battle_bubu2_spoon_white_shield_mid_cast` holds arm 0's table with `96` left |
| 0945 `0xBA` Jugger Power, `0x801F69F8` | arm 0's cut far down the stage (pitch `0x80`, yaw `-0x80`, TR `(0, 0x1800, 0x4000)`, focus `(0, 0, -0x1D00)`), three records at `(0, 0, 0x1D00)`, every party seat and the caster hidden; yaw `+2` and TR z `+16` a vsync through arm 1, `+8` through arm 2; arm 1's cut on the caster (TR `(0, 0x400, 0x800)`), which it shows with three records and the message bar. [Below](#prot-0945-jugger-power) | `0x801F7E5C` (Water Column's word), stored `scalar << 7`, `<< 7`, `<< 6`, not added |

<a id="curse-all-keeps-its-rings"></a>

**Curse All keeps its rings.** PROT 0944's pool flushes (`jal 0x80050E74` at
`0x801F6E50` and `0x801F7268`) sit in Guilty Cross's body `0x801F6A04`; Curse All's
body `0x801F7470` makes none. So the purple rings arm 1's record `0x801F7FD0` keeps
emitting run on through arm 3 and into arm 4 beside arm 3's record: a `--retail-parts`
recording of `battle_kor_dead_bone_curse_all_mid_cast` holds the ring children
cycling level `0x1000` to `0x400` through both arms. The port keeps them through
Guilty Cross's arms 2 and 4 for Curse All (`capture_arm_flushes_pool_for`): the film
reads arm 3 `.843` and arm 4 `.868` with them flushed, `1.000` and `.994` kept. Grade `disassembly` + `capture`.

The other cells hold the same rule, a flush being one body's own call. PROT 0938's
arms 2 to 4 (`0x801F6DE4`, `0x801F6FA4`, `0x801F7220`) are Mystic Circle's body `0x801F69EC` (arm 4's
takes the circle's rings down with the cast), and
Chaos Breath's `0x801F726C` makes none (`dohaty_dohati_chaos_breath` arm 3 `.920` against
`.898`); PROT 0943's arm 2 is the `0xB5` body's and Curse's `0x801F6EF4` makes none;
PROT 0940's `0x50` / `0xAE` body `0x801F78B8` makes none. PROT 0962 flushes per body:
Blade Breath and Thunder Needle on arm 3, Gigaton Press on arm 3 and on arm 4's
leaving pass (`0x801F70F8`, `0x801F745C`), Ultra Charge on arm 1's leaving pass
(`0x801F6CB8`). Grade `disassembly`.

<a id="what-a-row-sweep-turns"></a>

**A row sweep turns the seats it strikes.** Nine capture modules store a heading on each
party seat their hit loop damages, behind the same HP and Stone tests: `FUN_80019B28` from
the source to the seat, `+ 0x800`, into `+0x46`. The source is the caster's live pair,
except in Stone Circle (PROT 0941, `0x801F7034`) and Genocidal Cannon (PROT 0963,
`0x801F7CDC`), which blast outward from the battle's origin. The knockdown's root motion
runs along the heading, so the store picks where the seat lands and which way it stands
back up. The store sites are the table on `capture_sweep_turn`; the port is
`World::turn_swept_seats`. Grade `disassembly`, with `capture` on the Stone Circle, Shadow
Break and Neo Star Slash films.

<a id="capture-drift-ahead-of-the-gate"></a>

**The drift is ahead of the gate, the shot behind it.** That order holds in every capture
body whose arm does both, so the band runs it for all of them and no director states it. A
cut lands on its own endpoint. Drifted after the cut, each of Final Crisis's shots stands
one vsync of drift past retail's (pitch `+1`, TR z `+8`), which a party body close to the
lens shows as about fifty pixels: `cort_evolved_card_pre_doomsday` `0xB4` (`--retail-steps`)
reads arm 3 `1.000` against `.975`. Grade `disassembly` + `capture`.

<a id="final-crisis-first-ring-pair"></a>

**Final Crisis's first ring pair moves on the pass it is seated.** PROT 0961's arm 3 seats
eleven records (to `0x801F728C`) and then spawns two screen fades (`jal 0x80024E80` at
`0x801F72D8` and `0x801F7320`). The fades link behind the last record, so the ring pair
that record seats from its first step is reached on the same walk
(`capture_arm_fades_behind`, `SummonScene::tail_followed`). Grade `disassembly` + `capture`.

<a id="split-names-and-records"></a>

**The split's names.** PROT 0940's `0x50` / `0xAE` body seats no effect records. Divide
runs the seat installer `FUN_80054CB0` with `ctx[+7]` raised, which leaves the earlier
seat's name alone (`bne v0,zero` at `0x800550BC`): a lone slime keeps its plain name and
the newcomer takes ` B`. Clone then cuts the newcomer's name at the caster's length
(`0x801F80FC..0x801F8120`), so both halves read the same. Nothing writes the new seat's
tint weight `+0x0C`, so its white colour word tints nothing. Port: `SplitName`,
`actor_names::seat_letters`. Grade `disassembly` + `capture`.

<a id="prot-0945-jugger-power"></a>

**0945 `0xBA` Jugger Power** (Van Saryu's self-buff,
`cast_module_camera::jugger_power_camera`) shares Water Column's image and its
countdown word. Its body calls no damage wrapper: its `jal` set is the head cue,
the framing builder, the two spawn wrappers, the pool flush and the message bar
(`0x800774AC = 0x801F7E44`, `FUN_801D8DE8(0x5B, 0)`), so the band's fold owes the
cast nothing. The port once folded Water Column's baked power through it, a hit on
the caster with two hit cues retail's recording lacks. Nothing in the body shows
the party again. A `--monster-pick` film from `battle_jagaroom_van_saryu_strike`
reads arms 1, 2 and 3 at `128`, `128` and `64` game frames, the gates' own dwells,
and the whole film `.976`, cues `1.000` (one pass an arm, `.331`). Grade
`disassembly` + `capture`.

- <a id="prot-0942-dark-typhoon"></a>**0942 `0xAA`**: the drifts, with
  `s = scalar * delta`, are TR z `+s` (arm 1); TR z `+s`, TR x `+s/4`, TR y `-s`,
  yaw `-s/2`, pitch `-s/8` (2); TR z `+12s`, TR y `-2s` (3); TR z `-s/2`, TR y
  `+s/8` (4); TR z `-s/2`, TR y `-s/4` (5); TR z `-6s`, TR y `+s` (6). Arm 0
  seats the vortex on the shot's trios: three records straight through
  `FUN_80021B04` at `0xA00` / `0x400` / `0x1000` and four through the pool. Arms
  1..3 walk the vortex's `+0x14` / `+0x16`, arm 6 halts it.
- **0942 `0xAA`'s caster and vortex stores** (`dark_typhoon_camera`). Arm 0 puts the
  caster on tint state `9`, the yellow (`+0x21C`, `0x801F6B54`), at rate `4`, and
  writes a loop window into its clip-9 action entry, `*(record + 0x70)` `+0x84..+0x86`
  = `FF 0D 0E` (`0x801F6C08..0x801F6C98`), so the clip parks on frames 13..14 through
  arm 1. Arm 1's passing pass releases the park (`+0x21B` / `+0x176` zeroed) at rate
  `2`, arm 4's clears the tint after its ring, and arm 6 writes the window back to
  zeros. Arm 3's passing pass recolours the vortex to `0x8060C0` in both packed
  colours and shifts its spin `+0x84` left by two (`0x801F7300..0x801F7338`); arm 4's
  sets its depth-cue rate `+0x90 = 0x200`. Arm 6's pool flush sits past the countdown's
  `bgtz` (`0x801F7C20`), so the arm-4 ring's columns stand through the closing pull-out.
  On `battle_taiku_zora_dark_typhoon_mid_cast` the film reads Zora yellow and the
  vortex pink-white, where without the stores they read dark and blue.
- **0936 `0x4B` / 0937 `0x4C`'s caster clips.** Each body stages clip `0x0D` on its arm 0
  and its second clip (`0x0B` / `0x0C`) past arm 2's countdown gate (`0x801F6EB0` /
  `0x801F6E80`); `0x0D` parks on its own entry window (`255, 15, 15`) between them.
  Replayed at the band's head, both clips ran out ahead of arm 1 and Songi's wind-up
  was gone from the frame. Hyper Crush's arm-4 counter `0x801F817C` steps once a pass,
  a battle frame (`ModuleCamState::opens_pass`): retail's six passes run about 25 vsyncs
  of game clock, and counted once a vsync the arm left in 8. The arm drains the module
  word `0x801F8174` by `scalar * step` on every pass, its sixth included (the `subu` at
  `0x801F7260` sits ahead of the pass test at `0x801F72D4`), and arm 5's countdown runs
  on from what it leaves. The sixth pass hands over on its opening tick, so the port
  drains the pass's rest there (`ModuleCountdown::drain_rest`); without it arm 5 holds a
  pass longer than retail's, every ribbon ring of arms 5 and 6 stands a pass behind, and
  `battle_retona_songi_hyper_crush_mid_cast` reads `.913` (arm 6 `.765`) against
  `.991` (`.986`) with it.
- **0942 `0xAA`'s party swirl**
  (`World::dark_typhoon_party_swirl`). Arm 2's pass copies each party seat's plane
  pair into `0x801F88C4 + 8 * seat`. Arm 3's pass clears the pull `0x801F88B8` and
  the spin `0x801F88BC`. Every arm-4 pass grows the pull by `2 * delta` and the spin
  by the pull, then stands each seat with HP at the bearing from its mark to the
  caster (`FUN_80019B28`) turned by the spin, at the mark's sin / cos weighted reach
  less half the pull (no nearer than `0x200`; a mark already inside `0x200` keeps
  its reach, `0x801F7578`), facing turned by twice the pull, height minus half of
  it (`0x801F7488..0x801F76AC`). The loop runs ahead of the arm's countdown and its
  hit sweep (`0x801F7710..0x801F7830`), so the engine runs the swirl before the
  fold: on the pass that lands the hit a seat it downs is still pulled once more,
  and each seat the sweep strikes (HP, no Stone) turns its back to the caster from
  where the pull left it (`FUN_80019B28(caster, seat) + 0x800` at `0x801F77D8`).
  Run after the fold, the swirl would leave a downed member one spin step short
  and every struck member on the swirl's heading. Arm 5 lets each seat back
  down by `scalar * delta` a pass and its pass stands them on the floor.
  The pull grows once a pass by the whole `2 * delta` (the frame step `0x1F800393`,
  `sll 1` at `0x801F7458`) and the spin by the grown pull once, so the engine runs the
  pull loop on the tick that opens a pass, at the pass's step, and holds the pose
  through the pass's other ticks. Grown on each of a pass's one-vsync ticks, the spin
  takes the pull `delta` times over: the kernel differential parts from retail on
  every pass at step `2` to `4`, and on `battle_taiku_zora_dark_typhoon_mid_cast`
  the party swings well past retail's bearings, so the struck members fall elsewhere
  (once a pass against once a tick: film `.944` against `.924`, arm 4 `.983` against `.938`, the Done band `.974` against `.864`).
- **0944** frames on the caster's facing, which the cast begin points at its
  target, so a replay is steered onto the capture's target too
  ([retail-compare](../tooling/retail-compare/battle-drive.md)).
  Guilty Cross's arm-2 pass, the cut to the victim, hides the caster by its colour
  word as well as its flag (`sw zero,0x4(s5)`), shows the victim on the neutral
  word and clears the caster's loop counter `+0x21B` and budget `+0x176`
  (`0x801F6F08..0x801F6F1C`): Cort's clip 8 leaves the loop window it held since
  arm 0 and runs to its end, where it parks until arm 5 plays it out into the idle.
  Arm 4's pass shows the caster again (`0x801F7320`) and arm 5's puts every seat with
  HP back on the neutral word, flag `0` and rate `8` (`0x801F73C4..0x801F7418`).
  The colour word is also what PROT 0940's shield sphere keys on, so the sphere is
  off while Cort is hidden.
- **0944 `0x37`'s hit** is rolled on arm 0 and lands on arm 3's pass: the popup
  `FUN_801F44A0` on the latched roll (`jal` at `0x801F7198`), the clamp, the
  `+0x10` accumulate (`0x801F71E0`) and the HP write (`0x801F71FC`). The
  accumulate is the bar's travel, so the readout counts down from the HP the
  hit found while the `DAMAGE` line stands. The port pushes the popup from the
  arm (`World::run_cast_module_code`), and a kernel's `+0x10` write arms the
  port's display word on the view's write-back (`write_cast_actor_state`).
- **0961 drifts**, stored before each gate tests the countdown, with
  `s = scalar * delta`: arm 1 TR z `+s`, TR y `-s/4`, pitch `+s/8`; arm 2 in
  `0xB5` TR y and pitch `+delta`, TR z `+s`; arm 3 TR z `+3s`, TR y `-s`,
  pitch `+s/8`; arm 6 TR z `+s`; and the terminal arm's
  `ctx[+0x6DA] = 0x780`.
- **0946** Call Wave tints its caster through the charge: arm 1 stores the soft red
  arm `7` of the tint SM into `caster[+0x21C]` (`0x801F6D8C..0x801F6D98`), and arms 2
  and 3 store `0` on their passes (`0x801F6E44`, `0x801F6E7C`), after which arm 0 of
  the SM eases the body home. Big Wave's branch makes no such store.
- **0946** arm 0 forks the two choreographies off a per-seat word retail
  toggles on every cast (the port keys on the action id). With
  `z = ctx[+0x6D0]`: Call Wave cuts to `(0, 0x600, 2z)` and pans to `z/2` then
  `z` (arms 1..3); Big Wave cuts to `z/2` and pans to `2z` over `0x100` frames
  (arms 4, 5), then cuts to pitch `0x180`, yaw `0xF00 - facing`,
  TR `(0, 0x600, 3z/2)` (arm 6) and spins the yaw `delta * scalar / 4` a frame
  through arms 7 and 8. Big Wave's arm-0 branch also halves the caster's
  animation rate `+0x21D` beside its stage store (`0x801F6BFC..0x801F6C08`;
  `zeto_big_wave_mid_cast` holds Zeto at `4`), so Zeto sways at half speed
  until the Done arm's restore; the port halves it on the same store.
  Arm 6's halt walk (`0x801F7174..0x801F71A8`) sets the halt bit on the 32 words of
  the handle table `0x801F7F30` only, and arm 5 keeps the handles of seven of its nine
  calls (`+0x44..+0x5C`, each stored in the next call's delay slot): the eighth's
  `0x801F7AA8` is overwritten by the ninth's call and the ninth's `0x801F7B0C` is never
  stored. Both run on into arm 7, and `0x801F7B0C` is the floor-wide water sheet (radius
  `4096` on the caster) the party stands in through the hit
  (`capture_arm_flush_spares`); halted with the rest, the engine's arm 7 showed the
  dark arena floor.
  Arm 7's way out is the party's hit (`0x801F7398..0x801F74A8`): the fold lands
  there, each struck seat's rate halved and its heading `caster[+0x46] + 0x800`.
  The restore of the stage byte `ctx[+0x278]` (`0x801F7638`) sits behind that same
  settle test, so the backdrop stays off to the arm's last pass.
  Arm 8's exit waits on every party seat's `+0x1D9` (`0`, a downed one `8`), and
  that wait, not the word, sets the arm's length: a retail recording holds it `238`
  vsyncs on a `160`-vsync word.
  Call Wave never reaches arm 7, the module's one damage site (`jal 0x801DD4B0` at
  `0x801F73DC`): arms 1 and 2 step on, and arm 3 ends the module once its countdown
  drains (`s6` cleared at `0x801F6E84`). The cast is the warning and owes no fold
  (`cast_module_ticks::call_wave_folds`, and its baked power `0x120` is Big Wave's alone in
  `CAPTURE_SITE_POWERS`); folded as a hit it would land on its own
  target, Zeto himself, whose knockback cues would sound where retail is silent
  ([real retail PCM](audio.md#the-cast-channel)).
- **0953** arm 0 forks on the caster's battle-scoped latch word
  `0x801C8FE0 + (ctx[+0x13] + 1) * 4` (the monster AI's cooldown
  `dat[m + 4]`). Zero takes the **charge**: the body sets the latch and leaves
  without reaching its `FUN_801DD6B4`, so the fold owes that cast nothing (the
  director reports `skips_fold`). Non-zero takes the **punch** (arms 4..8):
  the latch is cleared and arm 7's way out of its gate is the party sweep at
  power `0x274` (`0x801F73CC..0x801F74DC`), each struck seat's rate halved and its
  heading `caster[+0x46] + 0x800`. Arm 8 returns once the word is spent and every
  party seat has settled. The branches hold different caster stages (`0x5E` charge,
  `0x5D` punch). The punch's arm 0 stores the caster's rate `1`
  (`0x801F6CA0`) beside its stage of clip `0xA` with the `+0x1DC` bump, and the
  caster's own anim tick commits that clip on the same pass: the commit lifts any
  rate but `8` to `4` (`0x8004B080..0x8004B090`), so the arm's `1` never reaches an
  advance. A write watch on the caster's `+0x21D` reads both stores on the arm-0 vsync,
  `1` from `0x801F6CA0` and then `4` from `0x8004B090` with the old `1` in `v1`, and the
  cursor's `8` a step-`4` pass through arms 4 to 6 is rate `4`'s
  ([battle-actor-rendering](battle-actor-rendering.md#the-animation-rate-byte-actor0x21d)).

  Each branch seats its own records at the world origin on zero angles: the punch's
  arm 0 seven (`0x801F7BD0` .. `0x801F7A0C`, `0x801F6B0C..0x801F6BB0`), the charge's
  four (`0x801F7854`, `0x801F77C8`, `0x801F7838`, `0x801F78CC`). The charge hides every
  party seat, its arm 1 tints the caster `7` and its arm 2 shows the party again. The
  punch's arm 6 seats two trail records `0x801F7AF8` a battle frame, held or not, each
  with three `rand()` draws stored over it (`+0x84 = r % 3 - 1`, `+0xB4 = r % 0x400 +
  0x80`, `+0x28 = n * 0x600 + r % 0x200` for its running index `n`), and on its pass
  halts every one and seats the fist `0x801F7D20` `620` units ahead of the caster at
  height `-0x154`. The records' op `0x20` calls run the stager `FUN_801F7624` (arm 2:
  three triples turned off the caller's yaw). With the pager seating the whole image
  at once, arm 7 draws a black stage where retail's frame is the burst over a bright
  wash: frame by frame, the punch (`battle_tunnelc_xain_terio_punch_mid_cast`) reads `.554`
  against `.346` paged whole (arm 7 `.695` against `.190`), the charge (`..._bull_charge_mid_cast`) `.887` against
  `.602`. Arm 8's starfield is record `0x801F799C`, a camera-space sprite on the
  side-band page `(512, 0)`, over a stage the byte `3` keeps dark; the arm's clear
  (`sb zero,0x278` at `0x801F75E4`) sits behind its countdown and settle gates, so
  the director stores it rather than the presentation decoder at the arm's entry
  (arm 8 `.898` against `.264`, the punch `.747`).

- **Capture bodies run no strike setup.** A capture-class cast's arm calls its
  damage wrapper itself, so `FUN_801E09F8`'s effect lists and the move-power
  record's cue `+0x0D` (`0x801E184C`) never run for it. Chaos Flare (`0x36`)'s record
  carries cue `0x48`, and a retail recording of the cast plays none. The strike
  also stores the victim's rate `2` (`0x801F7494`), and the reaction's cues run on it.

<a id="prot-0957-thunder-storm"></a>

**0957 Thunder Storm** (`cast_module_camera::thunder_storm_camera`) is the one
body the module's image holds for `0x77`. Arm 0 hides every live seat but the
caster, cuts behind it (TR `(0, 0x500, z/2)`) and seats `0x801FA06C`. Arm 1 pulls
TR z `+16` a vsync; its exit plays clip `0x0A` and cuts to pitch `0x400`, yaw
`-facing`, TR `(0, 0, z/2)`, the party back on the draw. Arm 2 runs TR z `+0xC0`,
TR y `-8`. Arm 3's exit hides the party, flushes the pool and seats `0x801FA0D4`,
`0x801FA174` and a ring of six `0x801FA194` on `i * 0x1000 / 6`, each with the
`+0xB8` seed Ozma's rays take. Arms 4 to 6 seat four pairs of `0x801FA1D8` /
`0x801FA228` a battle frame on `x, y = 0x80 - rand() % 257`, `z = 0x100`: eight
`rand()`s a frame (the reciprocal `0x7F807F81` with `sra 7` divides by `257`, and
`(q << 8) + q` is its product, `0x801F70B4..0x801F70D4`). Arm 5 ends on the party's
hit (`FUN_801DD4B0(0x100, ..)` at `0x801F7514`, a seat with HP and no Stone, turned on
the caster), after that pass's scatter and ribbons. Arms 5 and 6 draw six streak
ribbons (`FUN_801E1D98`, trail `0xB`) on a ring whose word gains the frame step once
a battle frame (`0x801F73D0..0x801F73E4`, `0x801F76E4..0x801F76F0`; arm 6 only while
the word is at most `0xC0`), `32` units of radius a word; arm 5's height is the stack
word its scatter loop left, arm 6 draws ahead of its scatter and reads zero. Arm 6
climbs a fade word `16 * step` a frame into every part's level `+0x78`, then flushes
and leaves for `0xFF`.

**The camera reaches the hit through the ribbons.** A ribbon draws `7` words for its
bottom segment and `4` for each chained one, and how many segments it chains is
where its projected anchor stands under the GTE view the pass inherits
([the streak ribbon](battle-actor-rendering.md#move-fx-streak-ribbon-fun_801e1d98)), so the ring's radius, its height and the camera's TR z
each move the count, and the hit at the end of arm 5 rolls on the words that
leaves. A `--ribbon-trace` recording logs each call's seed, anchor, corners and GTE
view ([oracle](../tooling/cast-sequence-oracle.md#the-rand-stream)); held against
it, the port's ring stood three words short at every deal (it gained one word a
tick, and a step-`4` pass dealt on its first tick), its heights were the `% 255`
reading's, and on a pass whose countdown opens on its first tick the hit rolled
ahead of the scatter. Ported (`thunder_storm::ring_step`,
`World::seat_storm_scatter_pairs`, the early deal at the arm's hit), the anchors,
corners and seeds agree call for call, and on `--retail-steps --rand-track` both
recordings of `battle_jouind_gilium_lv3_thunder_storm_mid_cast` deal retail's three
numbers (`134` / `128` / `160` and `148` / `148` / `156`) where the port dealt
`159` / `160` / `147`. The GTE view at the call is the pose the previous pass left,
which is what the port reads. Grade `disassembly` + `capture`.

Arm 6 seats its scatter pairs (`jal 0x80050ED4` at `0x801F7834` / `0x801F784C`) ahead
of the loop that stores the fade word into every pooled part (`sh a0,0x78(v0)` at
`0x801F78D4`), so a pair seated on the pass takes the fade over the level its own
`CTRL_74` set. The two sides' `parts.csv` agree: every retail spark reads the fade plus
one ramp step. Seated after the store, the port's fresh sparks stood at full brightness
through the fade-out, a ring of blue discs retail's frames lack; seated before it, arm 6
reads `.855` against `.772` on `chitei2_gilium_thunder_storm`. Grade `disassembly` +
`capture`.

The scatter's density follows the frame step: retail reads step `4` through arms 4
to 6 and the engine's default is `2`, so the engine seats twice retail's sparks a
vsync ([the frame step](battle-stage-camera.md#the-battle-frame-step-is-the-frames-own-cost)).

Arms 4 to 6 each arm the wash every pass: `0x202020` on arm 4 (its high half
set in the switch's delay slot, [above](#presentation-calls)), `0x102010` on
arms 5 and 6 (`0x801F7324`, `0x801F76C4`). The farthest bucket then holds the
subtractive quad, not the opaque clear, and the frames build on each other: a
retail ordering table of arm 4 rasterised on black shows thin ribbons on a dark
field, where the displayed frame holds a white cloud and a lavender wash, the
ribbons of each pass's seed over the passes before. Built that way, arm 4 reads
`.838`, `.835` and `.839` on the three Gilium films (`chitei2`, `jouind_lv3`,
`noaru_lv2`) against `.58` on a cleared target. Arm 3's exit pass draws on the
opaque clear and arm 4's body arms the wash from the pass after, so the first pass
that keeps the buffer builds on a page from before the arm: retail's frames
alternate, the page arm 3's exit drew white and the other one dark. Read off
`noaru_lv2`'s left edge, retail's passes go `208`, `144`, `160`, `52`, and the
engine's held `214`, `231`, `165`, `136` while its frame ring was seeded from the
last frame; with the ring kept from the module's residency
([renderer-port](renderer-port.md#a-casts-frames-build-on-earlier-ones)) the
early pairs read `159` against `160` of luma and arm 4 `.862`. Grade `disassembly` +
`capture`.

<a id="prot-0959-megaton-press"></a>

**0959 Megaton Press** (`cast_module_camera::megaton_press_camera`) stages
the whole cast on the seat axis: arm 0 stands the caster at `(0, 0x140)`
facing `0x800` and the victim at `(0, -0x140)` facing `0`, stores yaw `0`,
TR z `0x1000` and the focus at the origin into the globals, then arms a
`0xC`-frame shot behind the caster at `3/4` of the framing depth. Its arms
then walk the globals directly, with `s = scalar` per vsync: TR z `+s/2`
through arms 1..6 (arm 3 spins the yaw `4s` a vsync, a full turn over its
`128`-vsync dwell, and cuts back to `0x800 - caster` as it passes), three
one-frame cuts on the caster's body point (arms 4..6, arm 4 also hiding the
victim with `+0x04 = 0`, `+0x21C = 0xFF` and arm 6 showing it again), the
climb of arms 7 / 8 (TR z `+16s`, TR y `-4s`, pitch `+s/8`), arm 9's shake
(the word `0x801F9628` seeded `0x100` by arm 8, decremented by the frame
step and added to TR y with an alternating sign once a battle frame), arm
`0xA`'s cut onto the sinking victim, arm `0xB`'s jump (the caster's height
`-(sin(12 w) * 1920 / 4017)` off the same word, now a clock), arm `0xD`'s
dive (focus z `+2s`, TR z `+28s`, the caster walked `-s/4` in z), arm
`0xE`'s rise of the victim back to the floor and arm `0xF`'s cut to its
landing. Arm `0x11` stands the pair at `z = 0x200` / `-0x200`. The anim-rate
stores ride the same seat writes; the director's table carries each one.

Arm `0x0A`'s passing pass sinks the victim by its whole step ahead of the gate
(`0x801F75BC..0x801F75C8`) and only then stores its height `-0x780`
(`0x801F7674`). The port's pass hands over on its first tick and repeats the
held arm's seat moves for the ticks it owes (`World::repeat_module_seat_moves`),
so it would sink the victim again after the store: Gala stands `24` units under Che
through arms `0x0B`..`0x0E`, a body the frame holds beside Che's, which reads as
Che drawn `8` pixels off. A passing tick's store takes that axis out of
the repeat. On retail's steps the film's arms `0x0B` and `0x0C` read `.999` against `.950` and
`.899` with the repeat, the cast `.978` against `.966`. Grade `disassembly` + `capture`
(a `LEGAIA_RAM_AT` image of the victim's `+0x36`).

The body's `+0x1DA` stores are arm 4 (`0x0A`, `0x801F6F40`), arm 7's victim knockdown (`0x801F7278`), arm `0x0A` (one up, `0x801F768C`), arm `0x0F` (`0`, `0x801F7FDC`) and arm `0x11` (the victim, `0x801F81AC`). Arms 5 and 6 bump `+0x1DC` with the byte unchanged (`0x801F7038`, `0x801F7120`): bit 0 commits the staged byte, so clip `0x0A` restarts on each and is still playing through arm 10. Only arm 7 stages a reaction, so the hits at `0x801F7A90` and `0x801F7EBC` land on the victim still parked in its get-up clip and sound nothing. `nivora_duel_pre_megaton_press` reads `.730` with cues `1.00` against `.647` with cues `.46` without these stores; `--rand-track` `.772` against `.671`. Grade `disassembly` + `capture`.

Arm `0xF` lands a hit (`FUN_801DD6B4(0x30)`) on every pass the threshold word
stands at or above the countdown, and lowers the word `scalar << 5` each
time: with arm `0xE`'s `+ scalar << 8` that is nine hits over the arm, which
with arms 7 and `0xD` (`0x80` each) is the eleven-hit total retail shows. The
director names each hit (`CaptureCamArm::hit_site`) and the band lands it
in-tick, `FUN_801DD6B4(power, ctx[+0x13], 0)` on seat 0 with the shape-A
clamp, pushing the raw roll as its popup first; the fold is waived. Every hit
stores `0` into the readout flag `DAT_8007B64C` and arm `0xF`'s pass raises
it to `0x78`, so the cluster opens once, already reading `11 HIT`
([battle-hud.md](battle-hud.md)). In the captured duel Gala stands in the
Spirit stance (`+0x1DE == 4`): the defender roll doubles in `FUN_801DD864`
and the finisher halves the net, which puts the `0x80` hits at `67` / `71`
and the `0x30` hits at `24..30`, `378` in all. Unguarded the cast is the
fight: from `nivora_duel_che_vs_gala_start` (the monster-pick probe) it lands
`218`, `238` and nine hits of `~145` on a full `1446`-HP Gala and drops him.
Che casts it on every round whose mode counter `ctx[+0x28A]` reads `2` mod 3
(the monster AI's `0xA2..=0xA4` arm), so a player guards that round.

Arm `0x11` closes the cast: caster to `z = 0x200`, victim to `-0x200`, both rates
back at `8`, and a living victim staged to idle with the `+0x1DC` bump
(`0x801F81A8..0x801F81B4`, behind the HP test at `0x801F8158`). The phase chain
carries that store (`MEGATON_PRESS_CHAIN`). It cuts the knockdown the victim has
held frozen since arm 9, so state `0x71`'s settle test, which waits for a live
target on clip `0`, passes on its first pass. The engine plays a reaction on its
own channel, so the view's fold-back cuts it to idle when a non-acting seat comes
back staged `0` with the bump (`World::cut_battle_reaction_to_idle`). Without the
cut the engine's `0x71` holds `54` ticks on the knockdown and the Done band opens
on case 6's endpoint instead of easing from the module's last shot
(`nivora_duel_pre_megaton_press`: `0x51` `.889` against `.678` uncut).

Che jumps at rate `4`, not the `2` arm `0x0A` stores. The arm stores the caster's `2`
on every pass (`0x801F7598`) and, on the one that leaves, bumps her next clip
(`0x801F768C`); the action SM runs the module and the anim tick commits the clip after
it, and the commit lifts any rate but `8` to `4` (`0x8004B080`). A retail film's
`rates.csv` holds seat 3 at `4` from the arm-`0x0B` clip's first vsync, and its cursor
reaches `368` by the jump's end. The port commits a tick body's bump at once
(`World::write_cast_actor_state`), ahead of the director's seat writes, so without a rule the `2`
lands over the decay and the jump plays at half pace (cursor `184`): Che stands low
and near the camera through the arc and the landing. A rate the director stores on a
seat whose bump the same tick committed meets the decay
(`CastFxState::module_bump_commits`). With the drift-first order above,
`nivora_duel_pre_megaton_press` (`--retail-steps --rand-track`) reads arm `0x0B` `.95`
against `.78` without it, `0x0C` / `0x0D` `.90` / `.92` against `.92` / `.93` and `0x0E..0x11` `.83..93` against
`.70..87`; of the other enemy films only Koru's Thunder Needle meets the case, and its
film does not move. Arms 9 and `0x0A`, the rock rings, read `.98` / `.99` under `--rand-track` and
`.71` without it: their residue on the other seats is the `rand()` deal. Grade
`disassembly` + `capture`.

<a id="prot-0958-blazing-slash"></a>

**0958 Blazing Slash** (`cast_module_camera::blazing_slash_camera`) is the
third body of the same family: 26 arms off the 256-word table at the image
head, then `0xFF`, with eleven `FUN_801D829C` shots. Arm 0 stands the caster
at `(0, 0x80)` facing `0x800` and the victim at `(0, -0x80)` facing `0`,
stores yaw `0`, TR z `0x1000` and the focus at the origin, and arms a
`0xC`-frame shot behind the caster at half the framing depth. Arms 1..5 walk
TR z (`+s/4`, then `+s/8`) through a `0x40`-frame rise, a full yaw turn on
arm 3 and two one-frame cuts on the caster's body point (TR z `depth / 8`,
then `depth`). Arm 6 pulls in (`-4s` TR z, `-s/2` pitch) and cuts to the
victim as the first hit lands; arm 7 stands the caster at `z = 0x180` on clip
`0x0C`, and arm 8 zeroes its body radius so the runs pass through the victim.

Three runs follow, each a drift pair and a cut. Arms 9 / 10 carry the caster
`-8s` a vsync with the focus (`-7s`), yaw `-2s`, TR z `+8s`, TR y `-3s`; arm
11 cuts to the victim's body point and stands the caster at `z = -0x580`
facing `0`. Arms 12 / 13 run it back (`+7s`, yaw `+4s`), arm 14 cuts again
and stands it at `z = 0x140` facing `0x800`, and arms 15 / 16 run it through
once more (`-7s`, yaw `+3s`). Each run's first arm stages the victim's own
knockdown (`+0x1F1`) as it passes, turned (`0x800`, then `0`) and shoved
`0x300` along z on the second and third. Arms 10, 13 and 16 hold the
victim's cursor at `0x10` or past.

Arm 18 stands the caster at `(-8, -0x400)` on clip `0x0A` behind a cut, arm
19 lifts the camera, arm 21 hops the caster forward (`+2s` a vsync, height
`-(sin(8 w) / 8)` off the countdown word `w`, stored once a pass from the word
the pass opens on: `lw` at `0x801F85FC` ahead of the pass's one drain,
`sh +0x36` at `0x801F8640`) and lands it at `z = -0x200`
with cue `0x56` and two records. Arm 22 zooms out (`+4s` TR z) while the
flame record `0x801F9348` is seated again each time the countdown falls to
the pacing word `0x801F93BC` (seeded `84 s`, lowered `12 s` a call), then
flushes the pool and cuts to the caster at `(0, 0x1C0)` on clip `0x0D`. Arm
24 waits for the victim to leave its knockdown clip, and arm 25 clears both
stages, zeroes `ctx[+0x6DA]` and cuts to the hand-back framing.

**Arm 24 puts the victim's fire out.** Arms 6 and 7 store the impact selector
`+0x21F = 1` on the victim every pass (`0x801F7440`, `0x801F7574`), which is
what makes it shed fire puffs through the rest of the cast. Arm 24's leaving
pass clears it (`sb zero,0x21f(s1)` in the delay slot at `0x801F8B88`) when the
victim still stands: HP `+0x14C` non-zero, or a felled party victim whose
character record's `+0x6C0` word carries `0x80`. A felled victim takes the
other branch, which raises the battle-end signal and closes the move label
(`FUN_800319A8(0x21)`), and keeps its selector. A `--retail-parts` recording of
`nivora_duel_mid_blazing_slash` holds Vahn's selector at `1` from arm 6 through
arm 24 and `0` from arm 25 on (`tint.csv`). The port's table row
(`cast_module_impact`, `ImpactSeat::StandingVictim`) ends the puffs there, where
they had burned on over the hand-back framing: arm 25 reads `.943` against
`.902`. Grade `disassembly` + `capture`.

Records: arm 0 `0x801F8EB8`, arm 5 `0x801F9164`, arms 9 / 12 / 15
`0x801F91EC` / `0x801F9260` / `0x801F92D4`, arm 21 `0x801F9164` and
`0x801F9348`, all on the caster's live trio; arms 4, 6 and 22 flush.

The flames under the caster are the stager's (`FUN_801F8D30`,
`blazing_slash_stager_spawns`), paced by two emitters. `0x801F8EB8` calls arm 0
thirty-one times, eleven vsyncs apart, and each call seats the cone pair
`0x801F8ED4` / `0x801F8F30`, which rises and dies inside `38` vsyncs, so four
pairs stand at staggered levels through arms 1..4. `0x801F9164` calls arm 2
once (five flame rows and the ring `0x801F9188`) and then arm 1 thirty-one
times (the ring alone). Seated whole at the pager, as the port once did, one
cone pair and the rows grew unchecked through arm 4; a retail `--retail-parts`
film holds the staggered pairs. On `--retail-steps --rand-track` arms 1..4 read
`.976..990` for `.765..857`, arm 6 `.965` for `.836` and arm 22 `.862` for
`.623`. The stager differential seats what retail seats on every arm.

The six `FUN_801DD6B4` sites are the module's own hits, one shape each
(`0x801F74EC`, `0x801F7854`, `0x801F7CA4`, `0x801F80E4`, `0x801F8754`,
`0x801F88D8`): the wrapper's roll with `ctx[+0x13]` as the attacker, the popup
`FUN_801F44A0(roll, 0)`, the unsigned clamp to the live HP of
`0x801C9370[0]`, the roll added to that seat's `+0x10` and taken off its HP,
and the readout flag `0x8007B64C` cleared. Arms 6, 9, 12, 15 and 21 land
theirs as they pass, beside the knockdown each stages; arm 22 lands the sixth
on every paced flame call, so the victim takes it once a flame. Arm 23 stores
`0x78` into the readout flag as it passes, which is where the damage cluster
opens. Arm 7 zeroes the caster's committed-clip ring `+0x1FB..+0x21A` beside
its `0x0C` stage, so the dash leaves no after-image of the wind-up. The
director names each site on its pass (`CaptureCamArm::hit_site`) and the band
waives its fold, as for PROT 0959. A frozen seat
(`+0x21D = 0`) takes no root-motion step, so the victim the module freezes
mid-knockdown stands still. `nivora_duel_mid_blazing_slash` reads `.766` with cues `.74`,
against `.504` with cues `.00` without them. Grade `disassembly` + `capture`.

**Arm 22 paces on the whole pass's drain.** The arm's one `subu` takes `scalar * step`
off the word and the pacing compare reads the stored word (`0x801F8878..0x801F888C`), so a
paced call lands on the pass whose whole drain reaches the pacing word. The port drains a
tick at a time; compared on the opening tick's word, wherever the pass's rest carries
the word under the pacing word the call comes a battle frame late. A `--watch 0x80009010`
recording names the cost: retail's call (`FUN_801DD6B4` at `0x801DD70C` / `74C` / `7EC`)
sits on the frames whose burning caster sheds one puff (`0x8004A634`, the accumulator
alternating one and two a frame on step `3`), the opening tick's compare sits on the two-puff frames, so
each hit rolls on other words and its numeral stacks over the last. Compared on the word
less the pass's rest, the draws and HP match the recording frame for frame: arm 22 reads
`.983` against `.804` on the opening tick's word and the film `.988` against `.977` on `--retail-steps --rand-track`, `.988` against
`.958` on `--retail-steps`, `.923` against `.917` plain. Grade `disassembly` + `capture`.

Arms `0x0D` / `0x0E` read `.967` / `.948` on `--retail-steps --rand-track`
(the film `.972`). What held them at `.44` / `.42`, with the camera on retail's to
a tick, was two things. The flame puffs
are a deal: a `--retail-parts` film puts the same number of effect-pool children per
arm on both sides, their centroids within the spread of the rolled offsets
(`fxpool.csv`, arm `0x0D` six against five about `(11, -268, -717)` and
`(-35, -224, -745)`). The popup is a shape. Retail's number is a primitive in the
ordering table, linked at slot 1 (`*(0x1F8003F4) + 4`, `jal 0x8003D2C4` at
`0x801DFC14`), and the film shows it first about four frames after the hit, low over
Vahn, rising to the top over the next two; the earlier hit's number stands beside it
until then. A `--popup-trace` recording reads the arm-13 hit's numeral pass by pass: its
first draw (ring timer `64`) projects a `7`-pixel square at `(153, 146)`, too small to
read; the next (`128`) returns depth `74`, under the near arm's `0x80`, and is reseated
as a `32`-pixel square at `(50, 144)`, low on the screen; then `(98, 55)` at depth `126`
(near again) and `(89, 14)`, clamped to row `32`. So the number appears low and climbs
because the close camera's square starts small and its anchor rises `3/2` of the timer
a frame, and the near arm, which the port lacked, decides where the second and third
draws stand. With it ported ([the numeral renderer](battle-action-helpers.md#fun_801df6b8---damage-number-popup-renderer))
the engine's numeral for that hit stands on the near square too (view Z `1137`), and
the film's arms 13 and 14 read as before (`.43` / `.41`): what holds them is the
scene, not the number. The recording also pins the numeral's clock: every hit's first
draw is at timer `0x10 * step` (`64` on step `4`, `48` on step `3`) and the next one a
battle frame later, so the timer steps once a frame, in the draw. The engine had aged
it a vsync at a time from `1`, drawing `0x50` on the push and rising between draws, up
to a battle frame ahead; on the frame clock arms `0x0A..0x10` gain `.003..005`. Grade `capture` (puffs) and `disassembly` + `capture` (the
popup's link and its near arm).

<a id="prot-0960-plasma-strike"></a>

**0960 Plasma Strike** (`cast_module_camera::plasma_strike_camera`) is
Megaton Press's sibling body. Arm 0 stands Lu at `(0, 0x80)` and the victim at
`(0, -0x80)` with the same global stores and a `0xC`-frame shot at half the
framing depth, staging Lu's `0x0E` at rate `1`. Arms 1..4 walk TR z `+s/4` a
vsync (arm 3 spins the yaw a full turn); arm 4 stages `0x0C`, stores
`0x1000` into both backdrop records' `+0x78` and the stage byte `3`, so the
backdrop leaves the screen for the rest of the cast, and zeroes Lu's ring ids
(`sb zero,0x1fb(v0)` over `0x20` bytes, `0x801F7AA4..0x801F7AB4`), so no
after-image of the clip she leaves outlives the stage. Arm 5 cuts to the pair's
midpoint every pass and waits for Lu's clip `0x0D` to reach cursor `0x90`;
arm 6 waits for its loop counter to leave `0xFF`. As arm 5 passes it also stores zero
into the root speed `+0x0C` of Lu's action entry for clip `0x0D` (the record off
`0x801C9348`, `+0x80`; `0x801F7BF4..0x801F7C08`), which the anim tick's root-motion term
reads each tick, so her charge stops at `z = -0xC0` while the clip plays on
(`CaptureCamArm::caster_clip_speed`). Arms 7, 9 and `0xB` climb
(TR z `+16s`, yaw `-s`) and cut onto Lu's body at TR y `-5` times its display
height, with one-pass arms 8 and `0xA` between; arm `0xD` holds for cursor
`0x160`, fires the `0x1C0` burst and seats four records on the victim's floor
point; arm `0xE` hides the victim and cuts to TR `(-0x80, 0x200, 0x340)` on
Lu. The decoder reads arm 4's stage byte as `0` (its `s6` is loaded by the
phase switch ahead of the arm), so the director stores it.

Arm `0xD`'s pass stages the victim's knockdown with the `+0x1DC` bump and Lu's
close `0x0F` without one: the bump at `0x801F8208` is the victim's (`s3`), and
`li v0,0xF; sb v0,0x1da(s2)` (`0x801F820C..0x801F8214`) stores the caster's byte
alone. Lu therefore plays `0x0D` out from cursor `0x160` to its end (about `0x26A`)
and takes the close as arm `0xF` opens; bumped, the close cuts in at the burst and
Lu stands in another pose through arm `0xE`. `nivora_duel_pre_plasma_strike`
(`--retail-steps --rand-track`) reads arm `0xE` `.46` against `.36` bumped and arm `0xF` `.95`
against `.82`. Grade `disassembly` + `capture`.

Arm `0xE`'s exit pass makes the bump the close waits for: `lbu v0,0x1dc(s2)` / `addiu v0,v0,1`
/ `sb v0,0x1dc(s2)` on Lu (`0x801F83D8..0x801F83E8`), with no `+0x1DA` store, so the `0x0F`
arm `0xD` staged cuts `0x0D` on the pass arm `0xF` opens rather than at its end. On retail's
steps `0x0D` stands at cursor `608` when the arm turns, so the port's natural end put the
close two passes late and every after-image of arm `0xF` trailed a pose two passes old
(Lu's ring of `8` and `16`: `--ghost-trace` against `LEGAIA_DIAG_CAST_GHOSTS`). With the cut
(`CaptureSeatWrite::cut`) the close opens with the arm, and the film reads `.9893` against
`.9798` on `--retail-steps` (arm `0xF` `.904` to `1.000`, arm `0x10` `.991` to `1.000`); the
plain seat is unchanged (`.9293`), its `0x0D` already at its end when the arm turns. Grade
`disassembly` + `capture`.

The burst raises its numeral. Behind the wrapper call the arm pushes the popup
`FUN_801F44A0(roll, 0)` on the raw roll (`jal` at `0x801F817C`, ahead of the clamp,
the `+0x10` accumulate and the HP write), then clears the readout flag `0x8007B64C`
(`0x801F81BC`); arm `0xF` raises it to `0x78` as it passes (`0x801F84B8..0x801F84BC`),
which is where the `DAMAGE` cluster opens. Retail's film shows the burst's number
over Noa through arm `0xE` and the cluster through the Done band. The port pushes the
popup with the roll and holds the cluster (`BattleState::combo_cluster_held`) from the
cast's start to arm `0xF`'s pass; no earlier arm raises the flag, and the flurry's
banked hits write neither it nor HP. Grade `disassembly` + `capture`.

The flurry's hits are deals, not shapes. A `--hit-trace` recording of the cast shows all
seven of Lu's hits blocked by Noa's Spirit stance (`blocks.csv`, every row `blocked 1`;
category `4`, block entry `11`), so retail lands nothing until the burst and draws no
number before it. The engine rolls the same inputs (SPD `165` / `193`, ATK `123` /
`127`, `LEGAIA_DIAG_BLOCKS`) on its own `rand()` words and lets one of the seven through,
whose `37` and cluster then stand in frames retail holds clean. Grade `capture`.

<a id="capture-walk-in-bodies"></a>

**The walking bodies.** PROT 0950 `0x5A`, 0951 `0x36` and `0x5B`, 0952 `0x5C`
and `0xB8`, 0955 `0x6F` and 0962's charge bodies share one walk-in: arm 0 turns
both seats (`+ 0x800` onto the caster, the victim back onto it) and stores phase
`1`, and arms 0 and 1 frame the caster through case 6 every pass. The bodies in
0951 and 0952 also store the yaw counter `ctx[+0x6DA] = 0x200` on arm 0. The port's
approach leg holds the module while the caster walks, so it makes these
calls on the body's behalf (`capture_approach_follows`,
`capture_approach_yaw_base`) and runs the walk on phase `1`.

The walk's framing style is two stores. Arm 0 rolls it,
`ctx[+0xD] = rand() % 4` (`0x801F71D0..0x801F71F8` in PROT 0952 `0x5C`; the same
at `0x801F6AC4`, and in PROT 0951 at `0x801F6AE0` and `0x801F78A0`), next to the
counter's `0x200`, and its case 6 frames on the roll. Every later pass of `0x70`
stores `1` in the delay slot of its module call (`0x801E50CC`), so arm 1's
case 6 frames half a turn round. `battle_tunnelc_xain_bloody_horns_mid_cast`,
taken on the arm-0 pass, holds endpoint yaw `3658` (`0x202 - 3000 + 0x800`, roll
`1`); a PCSX-Redux film of the same cast from `battle_tunnelc_xain_strike` holds
`1917` on its arm-0 pass (roll `0`, heading about `2690`).

Arm 0 makes its stores and its case 6 on both sides of its range poll: it turns
both seats (`0x801F7250..0x801F7270`), polls (`0x801F7278`), and from the
in-reach side (the thirty-two pushes below, phase `2` at once) or the walking
side reaches the case 6 at `0x801F72E4`. The port's approach leg makes the
arm's turn, stores and case 6 ahead of its own poll, so a caster already in
reach takes them too (`World::open_capture_walk_pass`); the film's counter then
reads `516` on arm 2 as retail's does, where the leg left it on the seed's
`2092`. The camera's own copy of `ctx[+0xD]` is a pass behind either store, so
the step hands the `0x70` pin to the host (`BattleActionHost::camera_variant_pinned`)
and the leg passes the live byte to `BattleCamera::arm_module_follow`. PROT 0941's Steal
frames on other arms and keeps its own director.

The arrival is not a stop. The pass that reads the range metric at zero runs
`FUN_80050BB8(caster, victim)` thirty-two times, which steps the caster back off
the victim's body while their body pairs overlap, and puts the victim's saved pair
back at the arm's tail. The walk clip stays staged for that pass, so its root motion
steps once more before arm 2 stages the wind-up. Scythe Wind's recording reads
`(376, -502)`, `(-64, +127)` of push, `(+38, -50)` of walk: `(350, -425)`.

`capture_cameras::the_walk_in_arrives_and_stands_off_as_the_hosts_leg_does` holds
the leg against the walk-in arms of all nine bodies. The range poll answers "out of
reach" for up to three polls and `FUN_80050BB8` runs live in the module image. Each
hold keeps the arm with the caster on the walk clip `1`, the leg's
`CAPTURE_WALK_ENTRY`. The arrival pass leaves the arm with the caster's live pair
where `World::settle_capture_approach` puts it, pushed or not. Grade `disassembly`.

Rolling Flare (PROT 0950 `0x5A`) walks further out than the others. Its arm 0 stores
the caster's size class `0x34` (record `+0x1F`) and body radius `0x680` (`+0x58`
behind `+0x22C`), so the range poll stops the walk at `0x340` units, and arm 2 and the
finish store `8` / `0x100` and `0x25` / `0x4A0` as literals, not a saved copy
(`capture_approach_reach`, `rolling_flare_camera`). Melt Spray (PROT 0955 `0x6F`)
shares the walk and its arm 4 jumps straight to `0xFF` on the victim's settle
(`0x801F8664`), so a chain that only advances climbs a pass at a time through 250
phases that name no arm.

<a id="prot-0962-koru-charge-bodies"></a>

**0962's charge bodies** (`blade_breath_camera`, `thunder_needle_camera`,
`gigaton_press_camera`) share the walk-in: arms 0 and 1 turn the caster onto
the victim's body pair (`FUN_80019B28`, `+ 0x800`; arm 0 also turns the victim
back) and frame it through the action SM's case 6 every pass (`jal
0x801D5854` with `a1 = 6`). The port's approach leg holds the module while
the caster walks, so it makes that call on the body's behalf
(`capture_approach_follows`). Arm 2 cues the voice, stages the wind-up clip
and arms one `0xC`-frame shot on the victim's live pair: pitch `-0x20`, yaw
`0x500 - facing` for `0xA2`; pitch `0x20`, yaw `0x800 - facing` for the other
two; TR `(0, 0x400, 0x800)` for all three. From there:

- **`0xA2` Blade Breath** (`0x801F7AE4`): arm 3 drifts TR z `-s/2`, pitch
  `-s/8` and yaw `-s/4` every pass and waits for the caster's cursor `0x300`;
  its pass flushes the pool, seats four records on the victim, lands the
  `0x200` hit, colours the victim `0x3FF` and frames through case 8. Arm 4
  holds case 8 until the victim's `+0x1D9` reads `0` or `8`.
- **`0xA3` Thunder Needle** (`0x801F74A0`): TR z `+s` on arms 3 and 4; arm 3
  waits for cursor `0xF0` (three records on the victim, the hit, victim colour
  `0x3FF00000`), arm 4 for cursor `0x1C0`, then bumps the caster's `+0x1DC`.
  It calls no case 8. The caster's node holds its floor clip through phases
  2 to 4. Arm 4 also draws sixteen streaks (`FUN_801E1D98`,
  trail `0xC`) on every pass, ahead of its gate, while its word `0x801F89B0`
  (zeroed on arm 2, stepped by the frame step once a pass ahead of the ring,
  `0x801F796C..0x801F7978`) is under `0x41`: streak `i`
  stands on the ground at angle `(i << 8) + (w & 0xFF)` and radius `w`
  about the caster's live pair (each lane `table * w >> 7` off the sine and
  cosine views), a ring of lightning that widens and turns for 64 vsyncs
  (`thunder_needle_ring`; the hosts draw it beside the clip-tag ribbon).
  The host deals the ring on a pass's first tick, so the word steps there by
  the whole frame step: stepped one a tick, each ring stands `step - 1` short
  of retail's, its streaks draw fewer `rand()` words, and every later bolt's
  zigzag draws on a shifted stream (Koru's Thunder Needle film, arm 4 `.949`
  against `.876` stepped one a tick).
- **`0xA4` Gigaton Press** (`0x801F6D54`): arm 3 drifts TR z `+2s` and lifts
  the caster on `-sin(16 w) / 8` off a word stepped by the frame step, waiting
  for cursor `0x100`; its pass seats five records on the caster at the pass's
  jump height (`sh v0,0x36(s2)` at `0x801F70E0`, the records off `caster +
  0x34` at `0x801F70FC..0x801F7178`), only then grounds it (`sh zero` at
  `0x801F72AC`) and lands the hit. The strike comes late in the jump, where
  the height is below the floor, so the pillar and its disc stand that deep:
  stood on the floor instead, the disc lies edge-on under arm 4's low camera
  (`CaptureCamArm::spawn_caster_y`; Koru's Gigaton Press film, arm 4 `.887`
  against `.875` on the floor). The height is the passing pass's: the word steps by the whole
  frame step ahead of the cursor gate, so on a step-`4` pass the records stand
  on `w = 128 + 4` (`50` deep, a `--retail-parts` recording's pillar at
  `y = 50`), where the port's pass, handing over on its first tick, read
  `w = 129` (`12`) and stood the pillar's base `38` units high, which read as
  the floor covering it. Arm 4 shakes TR y by a word seeded `0x100`, its sign flipping
  a pass and the word falling `s d / 2`, until the victim settles: its playing
  clip `+0x1D9` on idle `0` or the down clip `8`, whatever its HP
  (`0x801F7440..0x801F7454`, and Blade Breath's arm 4 the same). The host
  feeds that rule (`capture_victim_settle`, `World::capture_victim_settled`),
  where the other capture bodies take a standing victim on `0` and a fallen
  one on `8`. Arm 3's
  pass also seats sixteen falling rocks after the five caster records and
  before the hit (`0x801F717C..0x801F7294`, `gigaton_press_debris`): point
  `i` on a ring of radius `0x400` round the victim's ground pair at angle
  `i << 8`, on the floor, unturned, each one of four records
  (`0x801F8588..0x801F866C`) by its own `rand() % 4`. The four differ only
  in their start height (`-0x500` to `-0xB00`) and in how long they fall, so
  which rock comes down where, and when, is the rand stream's. A retail RAM
  read on the arm's pass holds the BIOS seed (`0x80009010`) one draw ahead
  of the picks; the cast-sequence oracle's `--rand-at 0x70:3` holds the
  engine's stream on that word, and without it the engine's frames carry
  another fall pattern.

The hit lands on the arm's pass, mid-band (`CaptureCamArm::folds_hit` folds
the owed cast there), so the victim's reaction plays out under arm 4 as
retail's does.

<a id="prot-0960-neo-star-slash"></a>

**0960 Neo Star Slash** (`neo_star_slash_camera`, the Sim-Seru Gaza's `0xA6`)
frames the caster throughout: arm 0's `0xC`-frame shot at TR
`(0, 0x800, depth / 2)`, arm 2's low cut (pitch `0xC0`, TR z `3 depth`) with
seven records on the caster, arm 3's cut (pitch `0x60`, TR
`(0, 0x300, 3 depth / 4)`) that also hides every party seat (`+0x04 = 0`,
`+0x21C = 0xFF`), and arm 4's flush, white and red fades and the party shown
again. TR z drifts `+s/2` (arms 1, 2), `-s/2` (3), `+8s` (4, 5) and `+4s` (6).
Its one damage site is `FUN_801DD4B0(0x2C6, ...)` per live party seat at arm
6 (`0x801F7280`), not the `0x1C0` of the image's other body
(`capture_site_power`). Arm 5 seats two records on the caster, three on each
point of a ten-point
ring about it (`SpawnAnchor::CasterRing`: angle `(i << 12) / 10`, radius
`0x1000 / 3`) and three on every live party seat. Arm 4's pass freezes the
caster (`sb zero,0x21d(s4)` at `0x801F6F8C`, past its gate and the two fades):
a recording holds Gaza on cursor `288` at rate `0` through arms 5 and 6, the
`0xFF` arm, `0x71` and `0x50`, and the Done band's restore runs the clip on
from there on `0x51`. The band's close does not wait on a frozen caster, whose
clip cannot end (`World::close_caster_stages`). Grade `disassembly` + `capture`.
Arm 5's spawns all sit behind its countdown's expiry (`bgtz t0,0x801F74B0` at
`0x801F708C`), so they are seated on arm 6's first pass. Its two caster
records are radius-`0x800` cylinders textured off page `0x9` / `0x8A` (op `0x1F`
ORs texture mode `2` into `+0x9E`): `0x801F8D44` with word `0xC1000000`, which
keeps the dispatcher's winding test, and `0x801F8DA8` with `0xC9000000`,
which draws both sides ([renderer](renderer.md#the-field-pass-culls-back-faces)).

<a id="prot-0965-doomsday"></a>

**0965 Doomsday** (`doomsday_camera`, the evolved Cort's `0xB6`) is the
longest capture body, about 1900 vsyncs. Arm 0 stages Cort's clip `7` and
arms a `0x20`-frame shot behind it (pitch `0x100`, TR `(0, 0x200, 0x1800)`);
arms 2 and 3 pull out (pitch `-12d`, TR y `+192d`, TR z `-224d` a pass) while
arm 2 lifts Cort on `-sin(lift) / 2` and fades to white. Arm 3 flushes the
pool, stores the stage byte `3`, takes the backdrop off and hides the party
and Cort; arms 7..`0x0A` cut between the origin and Cort (TR z `0x4650`, the
`0x2C00` overhead, the `-0x1964` and `-0xA8C` reverse shots, the last
re-armed every pass over `0x20` frames), toggling the party and Cort hidden
and shown and the stage byte with them. Arm `0x0B` shows the party, lines it
up at half of the seat table `0x800775E0`'s x for the party count with
`z = 0` and heading `0x800` (`DOOMSDAY_LINE_UP_X`), and lands the `0x600`
sweep; the `0xFF` arm puts every seat back. The spawns are at the origin.
Arm 8 is the one arm whose stack still holds its cut when it spawns: its
two records and the ten its loop seats (`0x801F7EE4`) take the cut's trios,
the caster's negated pair `(-x, 0, -z)` and the angles `(-0x200, 0x800 -
facing, 0)`, not the origin, and the loop stores ring words into each part
it seats, `+0xB6 = 0x240 k`, `+0xB4 = 0x300 k` and the level
`+0x78 = 0x180 k` for `k = 1..10` (`0x801F73C4..0x801F73F8`,
`doomsday_ring_part_words`): ten nested rings. Arm 6's `0x801F7DF0` is
the other ring source: its program calls the stager `FUN_801F7B74` (op
`0x20`, arm 1) every twenty-four frames, and each call seats one
`0x801F7E0C` on it, a ring that widens off its own `+0xB4` / `+0xB6` rates
- the expanding rings behind arms 7 and 8 (`doomsday_stager_spawns`; a
retail state 120 vsyncs into arm 8 holds eight of them, `+0xB4`
stepped `0x300` apart). The tick stores `0xFF` on arm
`0x0C`'s pass (`DOOMSDAY_LAST_ARM`), so the phase does not walk past the
body's last arm.

**What outlives the body.** Arm `0x0B`'s flush halts every module part, and the cast scene
ends on the pass after (the port drops it once every part is halted). What a `--retail-parts`
recording (`cort_evolved_card_pre_doomsday__B6`) still lists past arm `0x0C` is the battle
overlay's, not the module's: the party's hit flashes (`0x801F5484`, colour `0xC9000000`, level
`1024`, one on each lined-up member at `(296, -402, 195)`, `(-291, -324, 50)`, `(6, -359, 177)`)
seated on the pass arm `0x0B` rolls the damage, and three widening rings (`0x801F5EB0`, colour
`0xD9000000`) `21` vsyncs on. The port seats both in its effect-script scene on the same pass,
at the same points, and their programs ramp and halt where retail's do (the rings at level
`4608`, `33` vsyncs in). Retail's list keeps two of them linked after their halt to the end of
the recording: each sits on a node the flush freed (the flash at `0x800821A4` keeps the
flushed ring's `+0xB4` / `+0xB6`, `7872` / `5904`) and the probe's walk lists it twice a vsync,
so the halt's unlink frees one link and the walk still reaches it, halted at level `4608`
(its tick goes to the halt handler at `0x80023040`; whether that links anything is not traced).
Grade `capture`; the double link is inference from the doubled listing. Doomsday's Done band
costs `531..538` on nine `0x51` frames where the engine prices `484..493`, and those nodes
outlive that stretch, so they are not its cause.

Three arms spawn their fade through one call site, `0x801F7624`, laid out
in arm `0x0A`. Arm `0x0A` falls into it with its own words (kind `1`, a
`0x20`-frame white rise after a `0x20` delay, held); arm 2 stores kind `1`,
`0x40` frames, no delay, held, and jumps to `0x801F7620`; arm 6 stores
kind `2` (subtractive), `0x20` frames after a `0xE0` delay, held, and jumps
to `0x801F7624` - the fade to black that closes arm 7, `0xE0` vsyncs into
its `0x100`. The presentation decoder
([`cast_presentation`](../../crates/overlay-images/src/cast_presentation.rs))
places a site in every arm laid out over it or jumping into its straight
block, and follows such a forward `j` when it folds the template, so each
arm spawns its own fade.

The rest of the measured set carries its gate as a countdown table with no camera arms
(`cast_module_camera::capture_countdown`: per arm, the drain form and the
re-arm store): PROT 0940's `0x50` / `0xAE`, 0941's `0x51` and `0xB9`, 0943's
`0x40` and `0xB5`, 0944's `0x53`, 0950's `0x5A` and `0xAB`, and 0956's `0x71`.
Dividing each seed by the capture's per-tick drain reproduces the
[measured dwells](#capture-class-walks) arm for arm. PROT 0962's `0xA2` /
`0xA3` / `0xA4` drain no module word: their gates are the caster's cursor and
the victim's settle, which their directors carry.

## The cast voice (CD-XA)

<a id="the-casts-own-cd-xa-voice"></a>

Near its head every module calls the cue dispatcher `FUN_8004FCC8` (a few
reach the battle sound funnel `FUN_8004FE5C`) with a **literal** id in `$a0`.
That id selects the `XA*.XA` file, the sector-filter channel and the read
span the CD-XA clip starter `FUN_8003D53C` runs with. Nothing about the caster
enters the choice.

The call sits on one arm of the phase byte `ctx[+0x279]`, after the arm that seeks
(`FUN_8003EAE4`) and the poll of the drive (`FUN_8003F2B8(1)`): arm `3` in PROT 0903..0905,
`4` in 0906..0908, `2` in most of the rest and `0` in the capture band from 0935
(`module_head_cue_arm` walks each tick's dispatch). The poll holds the arm for as long as the drive
takes over the seek and the one the battle's seek-ahead selector issued before it, which the port runs
on a drive model ([the drive holds a summon's voice](audio.md#the-drive-holds-a-summons-voice)). So a cast
is heard well after it arms: PROT 0904's call comes `119` vsyncs into arm 2, PROT 0927's `3`. PROT 0926's
call is outside its tick, and raises at the arming seam.

PROT 0905 (Vera) seeks on its seek arm's way out, not at its head. Arm 2 (`0x801F6DA4`)
drains its countdown and waits on `ctx[+0x276]` before the `jal 0x8003EAE4`, so the seek
goes out on the pass that leaves the arm and arm 3's `FUN_8003F2B8(1)` returns busy on its
first pass (`World::module_seek_on_arm_exit`). Issued at the arm's head, the seek was long
done when arm 3 came round thirty passes on, and the poll arm ran one frame where the
`0x83` recording runs two: one frame-driver `rand()` short for the rest of the cast.

A multi-spell module's bodies make their own calls (`body_head_cue`), and some pick the line from who
is casting or which branch arm 0 takes (`forked_head_cue`, `latch_forked_head_cue`): Call Wave's `0x150`
against Big Wave's `0x151`, Terio Punch's charge `0x159` against its punch `0x15A`, Glare is Zora's line or everyone's (`0x801F6ACC`), PROT 0947 forks on Neo
Windhash, PROT 0961 and 0962 on the formation's first monster, Terror Scream on three monster-id bands
with no line outside them (`0x801F7758..0x801F77B8`), and the Rogue strikes on their element. PROT 0944's
fork on the victim's HP (`0x801F6B20..0x801F6B38`) is not carried.

Glare also sounds its landing, and that is not a voice. Arm 2 of PROT 0940's `0x3C` body counts out at
`0x801F6F30`, tests Stone, and on a landing calls `FUN_8004FE5C(0xF4, ctx[+0x13])` (`0x15B` for Zora,
`0x801F7018`, ring id `0x290`) ahead of the guard tests; then it steps to arm 3. The port folds the status-only
cast on that pass (`World::fold_glare_on_its_arm`) rather than at the band's closing seam, right after the
module tick that counted arm 2 out. The roll is that tick's draw (`jal 0x80056798` at `0x801F6F9C`), the
second of the pass after the frame driver's: `battle_korb2_medusa_glare_mid_cast`'s recording steps the seed
twice across it. Folded at the head of the next pass instead, the roll would take that pass's word and miss, and the
landing cue never play (cue `0.000`); on `--retail-steps --rand-track` it lands as retail's does, cue
`1.000`, film `.903`, arm 3 `.973`. Grade `disassembly` + `capture`.

The cast-audio dispatcher `FUN_801F3990` emits a different, character-split
band (`char_kind * 0x10 + 0xF8..0xFC`, plus `0x20C..0x20E` on the enemy leg).
A cast cannot reach it: its one caller is battle-SM state `0x3D`, entered only
from `0x3C`, and the Magic arm sets `0x3C` only when the spell's class byte is
`< 0x14` and its id is `< 0x65`, which the player Seru block `0x81..0x8B`
fails. The Item arm stores `0x3C` unconditionally. See
[`battle-action-helpers.md`](battle-action-helpers.md#the-one-caller-is-state-0x3d-and-it-is-an-item--spirit-state).

### Cue id to file, channel and span

From `FUN_8004FCC8` (`0x8004FCC8..0x8004FD7C` in `SCUS_942.54`):

| Step | Rule |
|---|---|
| SFX split | `sltiu v0, s0, 0x100`: ids below `0x100` leave on the SFX-queue path. No upper bound |
| decline gate 1 | `ctx[+0x276] != 0` (pointer `gp+0xA0C` = the battle context `0x8007BD24`) |
| decline gate 2 | `FUN_8003DE7C(1) != 0` |
| slot | `a1 = id - 0x100`; slot = `a1 >> 3`, remapped `1 -> 0x1A`, `3 -> 0x1B`, `5 -> 0x1C`; slot `n` is `XA<n + 1>.XA` |
| channel | `andi a1, a1, 7` |
| span | `(raw * 60 + 99) / 100` vsyncs, `raw` = the `u16` at `0x800788B8 + (id - 0x100) * 2` |

The span is coded as `(raw << 4) - raw << 2` plus `0x63`, then the reciprocal
`0x51EB851F` with `sra 5`. The table pointer is formed
`lui v1, 0x8008; addiu v1, v1, -0x7748; sll v0, a1, 1; addu v0, v0, v1` with
no range check. The table's real extent is `0x110` entries (ASCII text begins
at index `0x110`; cast ids run to `0x20F`, index `0x10F`). A reader that stops
at `0x40` entries covers the menu / jingle band only.

The decline gates mean a cue can resolve and still play nothing. The battle
sound funnel `FUN_8004FE5C` runs the same pair on its voice leg
(`0x8004FE84..0x8004FEA4`).

- `ctx[+0x276]` is the **side-band applier stage**: the per-turn
  `summon.dat` / `readef.DAT` streaming phase byte that `FUN_801DABA4` seeds
  to `1` every turn and `FUN_801F12D0` steps back to `0`
  ([`summon-readef.md`](../formats/summon-readef.md)). No CD-XA clip starts
  while an ME archive is streaming. A summon module polls the byte itself
  before installing its actor record and raises its head cue after (PROT
  0903: `lbu v0,0x276(s1)` at `0x801F6CC0`, `jal 0x801F19EC` at `0x801F6D3C`,
  the cue at `0x801F6E50`).
- `FUN_8003DE7C(1)` asks whether a **data** stream read is in flight. On the
  retail path (`0x8007BA70 == 0`, `0x8007B8C2 != 0`) it never reads its
  `gp+0x91C` countdown (`beq v0,zero,0x8003DEE4` at `0x8003DE90`, the second
  test at `0x8003DF04`): it answers busy only while the stream queue holds a
  read (`lw v0,0x988(gp)` / `beq` at `0x8003DF70..0x8003DF78`, then
  `CdSync(1)` and the command state `gp+0x928`). The starter `FUN_8003D53C`
  arms neither: it stops a data read before starting the clip
  (`0x8003D580..0x8003D59C`) and stores the span to `gp+0x918`. So a voice
  requested while the last clip sounds starts over it. Every PCSX-Redux cast
  film reads `0x8007BA70 = 0` and the countdown resting at the stream queue's
  `120` through clips that play, and `retail-exec`'s
  `the_voice_gate_poll_reads_the_stream_queue_not_the_clip` runs the routine
  over any countdown with the queue empty and reads idle. Grade `disassembly`
  + `capture`.

The engine passes the first gate as `0`, its side-band being resident rather
than streamed, and the second as the side-band read's stand-in
(`World::battle_stream_read_in_flight`, `battle_cast_cue::admit_voice_cue`). What a
sounding clip does hold is the drive word `0x8007BC20` (`2` for the clip's
`dur` vsyncs, `AudioState::battle_xa_busy_frames`), which the shout's CD-busy
fallback and the block grunt read.

Four dispatcher sites in the band pass an id below `0x100` and raise an SFX,
not a voice: `0x22` at `0x801F88FC` and `0x801F894C` and `0x21` at
`0x801F8B54` in PROT 0957, and `0x56` at `0x801F87BC` in PROT 0958. None is a
head cue; every head cue is `>= 0x130`.

`capture`: the resolved spans match the demuxed per-channel clip lengths of
`XA7.XA` channels 0..6 to within 0.05 s on all seven (`extracted/XA_WAV`).
Two live casts confirm the chain: Vera (`0905`) started
`FUN_8003D53C(6, 1, 568)` and Gimard (`0903`) `FUN_8003D53C(6, 4, 686)`.

**Two modules pick their take at random.** `0936` and `0937` call the BIOS RNG
(`jal 0x80056798`), reduce it to `v0 % 2`, and add it to a base:
`addiu a0, v0, 0x1b0` in `0936` and `addiu a0, v0, 0x1b2` in `0937`. Hyper
Crush speaks on `XA23.XA` channel 0 or 1 and Hyper Lightning on channel 2 or
3. A backward scan for `addiu a0, zero, imm` reports no literal on both.

### The side-band token

<a id="the-side-band-token"></a>

The summon invoke `0x32` seeds the applier stage `ctx[+0x276] = 1` with the
base slot `ctx[+0x277]`, and `FUN_801F12D0` walks it: odd stages request a
slot of `summon.dat` (`FUN_80055B4C`), even stages wait for the transfer SM
`FUN_801F17F8` to land it (`ctx[+0x26B]` back to `0`) and upload it. It
stops after two slots for a `readef` group, three for a summon base below
`0xCB` and four from `0xCB` up (`battle_action::sideband_slot_count`). A
PCSX-Redux capture of each read (the cast-sequence probe's `c276` column)
runs about `30` vsyncs a slot: Mule's four-slot seed drops `119` vsyncs
after `0x32` stores it, a two-slot turn seed `62`.

The applier runs behind the action SM, so the stage it drops is down from the **next** pass on.
That pass finds it down in a module's seek arm and blocks inside `CdlSetloc`, having made the frame
driver's `rand()` once. PCSX-Redux recordings of `0x9D` (step `1`, vsync `458`) and of `0x9A`,
`0x9C` and `0xA0` (step `2`, vsync `459`) read the same law. On the battle frame cadence the port
walks a summon's seed on passes and drops the stage at a pass's end
(`World::close_sideband_summon_pass`); dropped inside a pass, the arm ran one pass too many and
the stream stood a word ahead for the rest of the cast. Run on a recording's own passes, the law
(issue a pass after the request, `26` vsyncs to the poll that finds the slot, the drop a pass later)
names the recorded pass on all `29` Seru films.

The law's read is the drive's. On Mednafen's, and the console timing a player runs on, a slot behind
another takes `19.0` vsyncs and the first seeks in from the cast's module
([data reads](../tooling/emulator-timing.md#data-reads)), so a slot costs `26` vsyncs at step `2` and `30` at
step `3`: `nighto_summon_mid_cast` and `theeder_summon_mid_cast` read both, frame-stepped. Priced on PCSX-Redux's
`25.6`, the stage dropped `9` to `15` vsyncs past the module's arm 1 where retail drops it `-1` to `9` past it
(Orb, Theeder, Nighto, Swordie); on the seeking drive it drops `-1` to `5` past. What is left is the frame step under
the flash `0x34` ([open thread](../reference/open-rev-eng-threads.md#a-summons-opening-on-mednafen)): the port prices it off a
flat full-party row where Mednafen's flash frames fall from `371` to `149` (Theeder) and `202` to `86` (Nighto);
priced on the census instead on a console's timing (the default; `LEGAIA_BATTLE_SUMMON_OPENING_CENSUS=0` restores the row), Nighto's and Swordie's run Mednafen's steps.
A state saved past the stage keeps the drop in its pacer ring, as the `700` of the pass blocked in `CdlSetloc`, and
the ring with the band's word names every pass since the band opened: the opening pass drains nothing, each later one
its step, and the pass behind the hold runs at `4` ([the hold's frame](battle-stage-camera.md)).
`zenoir_summon_mid_cast` spent its `23` vsyncs as `1 + 2 + 2 + 2`, `4`, `4 x 3`, `nova` its `25` as `3 x 1`, `4`, `6 x 3` and
`mushura` its `22` as `1 + 2`, `4`, `5 x 3`.
A turn pick's two slots from a voice file take `70` vsyncs the same way (`party_battle_gobu_gobu`), and the
port takes them so with the load pauses kept; with them skipped it keeps PCSX-Redux's `64`.

A pass drains by the frame before's measure and lasts as long as its own work, so one whose work runs
over `263` hblanks on a step of `1` takes two vsyncs. A port pass spans its step, so the read's clock
counts the difference (`BattleState::late_vsyncs`, off the census's price). Over `5378` recorded
passes under a read every pass the rule names ran late; the `20` late ones it misses are frames whose
cost word is saturated, and one other. Under a Seru cast's read it fires once, on `0x9C`. A turn's
seed keeps the plain count.

Mule's arm 1 pushes its anchor ahead of the stage test, and arm 0's one-frame cut lands in the camera
walker behind the arm's first pass, over that pass's push (`ModuleCamState::land_mule_cut`): the `0x9B` recording's anchor reads `0` with the band timer
at `119` and `-4` at `118`. The pass that leaves pushes for its whole step.

Off that cadence the engine's side-band is resident, so it keeps the byte up for that CD
time alone (`SIDEBAND_SLOT_READ_VSYNCS` a slot, `World::tick_sideband_token`)
and then drops it. While it is up, a module arm that polls it holds (Horn's
arm 2, Mule's arm 1; `cast_module_camera::sideband_wait_arm`), the `0x35`
band word is clamped at `1`, and the Done band's `0x51` exit waits. A
capture replay standing on a poll arm holds it there as well
(`PhaseGate::sideband_wait`). The per-turn `readef` seed `FUN_801DABA4`
makes is not modelled: the engine's turn opens with the byte down.

### Per-module cue census

The **head** cue of each image: the first dispatcher call inside the image's
own `content_bytes`, never its inherited tail. Several modules raise further
cues later (`0955` has six sites, `0962` four, `0941` seven counting the
funnel); those are per-phase beds. `0925` and `0926` share a cue because
`0926` is the null-stager sibling of `0925`. Two single-body modules fork their
arm 0 on the caster's latch ahead of the call, and the scan reads the branch laid
out first: PROT 0946's is Big Wave's, while Call Wave calls `0x150` (`XA11.XA`
channel `0`, `0x801F6CF4`), and PROT 0953's is the punch, while the charge calls
`0x159` (`0x801F6E5C`). The port resolves both branches (`forked_head_cue`,
`latch_forked_head_cue`).

| PROT | image | site | cue | file | channel | span (vsyncs) |
|---|---|---|---|---|---|---|
| 903 | `summon_gimard` | `0x801F6E50` | `0x134` | `XA7.XA` | 4 | 686 (11.43s) |
| 904 | `summon_theeder` | `0x801F6CA8` | `0x136` | `XA7.XA` | 6 | 807 (13.45s) |
| 905 | `summon_stager_x83` | `0x801F6E70` | `0x131` | `XA7.XA` | 1 | 568 (9.47s) |
| 906 | `summon_gizam` | `0x801F6D08` | `0x133` | `XA7.XA` | 3 | 1141 (19.02s) |
| 907 | `summon_nighto` | `0x801F71F4` | `0x135` | `XA7.XA` | 5 | 960 (16.00s) |
| 908 | `summon_zenoir` | `0x801F6E30` | `0x132` | `XA7.XA` | 2 | 903 (15.05s) |
| 909 | `summon_viguro` | `0x801F6C20` | `0x130` | `XA7.XA` | 0 | 1278 (21.30s) |
| 910 | `summon_swordie` | `0x801F6CEC` | `0x160` | `XA13.XA` | 0 | 898 (14.97s) |
| 911 | `summon_orb` | `0x801F6BC8` | `0x161` | `XA13.XA` | 1 | 935 (15.58s) |
| 912 | `summon_freed` | `0x801F6C2C` | `0x162` | `XA13.XA` | 2 | 1392 (23.20s) |
| 913 | `summon_nova` | `0x801F6D1C` | `0x163` | `XA13.XA` | 3 | 1630 (27.17s) |
| 914 | `summon_gola_gola` | `0x801F6CA0` | `0x164` | `XA13.XA` | 4 | 1281 (21.35s) |
| 915 | `summon_mushura` | `0x801F6D10` | `0x165` | `XA13.XA` | 5 | 1137 (18.95s) |
| 916 | `summon_aluru` | `0x801F6F34` | `0x166` | `XA13.XA` | 6 | 1400 (23.33s) |
| 917 | `summon_barra` | `0x801F6DE8` | `0x168` | `XA14.XA` | 0 | 1578 (26.30s) |
| 918 | `summon_kemaro` | `0x801F6F80` | `0x169` | `XA14.XA` | 1 | 1953 (32.55s) |
| 919 | `summon_spoon` | `0x801F6DA0` | `0x16a` | `XA14.XA` | 2 | 941 (15.68s) |
| 920 | `summon_slippery` | `0x801F6CF4` | `0x16b` | `XA14.XA` | 3 | 1152 (19.20s) |
| 921 | `summon_iota` | `0x801F6D70` | `0x16c` | `XA14.XA` | 4 | 1233 (20.55s) |
| 922 | `summon_puera` | `0x801F6D5C` | `0x16d` | `XA14.XA` | 5 | 1438 (23.97s) |
| 923 | `summon_gilium` | `0x801F6CC4` | `0x16e` | `XA14.XA` | 6 | 2208 (36.80s) |
| 924 | `stager_ultimate_rave` | `0x801F6D10` | `0x189` | `XA18.XA` | 1 | 1713 (28.55s) |
| 925 | `summon_spikefish` | `0x801F6D5C` | `0x188` | `XA18.XA` | 0 | 1487 (24.78s) |
| 926 | `summon_stager_x98` | `0x801F6D5C` | `0x188` | `XA18.XA` | 0 | 1487 (24.78s) |
| 927 | `summon_juggernaut` | `0x801F6D94` | `0x177` | `XA15.XA` | 7 | 2590 (43.17s) |
| 928 | `summon_palma` | `0x801F6D9C` | `0x171` | `XA15.XA` | 1 | 2771 (46.18s) |
| 929 | `summon_mule` | `0x801F6E34` | `0x170` | `XA15.XA` | 0 | 2706 (45.10s) |
| 930 | `summon_horn` | `0x801F6DA0` | `0x173` | `XA15.XA` | 3 | 1857 (30.95s) |
| 931 | `summon_jedo` | `0x801F6D5C` | `0x175` | `XA15.XA` | 5 | 2890 (48.17s) |
| 932 | `summon_meta` | `0x801F6DF8` | `0x172` | `XA15.XA` | 2 | 2789 (46.48s) |
| 933 | `summon_terra` | `0x801F6D60` | `0x174` | `XA15.XA` | 4 | 2844 (47.40s) |
| 934 | `summon_ozma` | `0x801F6D60` | `0x176` | `XA15.XA` | 6 | 2532 (42.20s) |
| 935 | `cast_earthquake` | `0x801F6C10` | `0x19c` | `XA20.XA` | 4 | 583 (9.72s) |
| 936 | `cast_hyper_crush` | `0x801F6B30` | `0x1b0/0x1b1` | `XA23.XA` | 0/1 | 705/839 (11.75/13.98s) |
| 937 | `cast_hyper_lightning` | `0x801F6AFC` | `0x1b2/0x1b3` | `XA23.XA` | 2/3 | 735/696 (12.25/11.60s) |
| 938 | `cast_chaos_breath` | `0x801F6AA4` | `0x1ac` | `XA22.XA` | 4 | 792 (13.20s) |
| 939 | `cast_spore_gas` | `0x801F6BB8` | `0x152` | `XA11.XA` | 2 | 522 (8.70s) |
| 940 | `cast_glare_divide` | `0x801F6AEC` | `0x1b7` | `XA23.XA` | 7 | 539 (8.98s) |
| 941 | `cast_steal` | `0x801F6AB0` | `0x155` | `XA11.XA` | 5 | 783 (13.05s) |
| 942 | `cast_power_up` | `0x801F6A9C` | `0x1b6` | `XA23.XA` | 6 | 1355 (22.58s) |
| 943 | `cast_curse` | `0x801F6A9C` | `0x1c3` | `XA25.XA` | 3 | 1061 (17.68s) |
| 944 | `cast_guilty_cross` | `0x801F6B3C` | `0x1ad` | `XA22.XA` | 5 | 879 (14.65s) |
| 945 | `cast_water_column` | `0x801F6AA8` | `0x19d` | `XA20.XA` | 5 | 441 (7.35s) |
| 946 | `cast_call_wave` | `0x801F6C28` | `0x151` | `XA11.XA` | 1 | 604 (10.07s) |
| 947 | `cast_v_windhash` | `0x801F6AEC` | `0x19e` | `XA20.XA` | 6 | 375 (6.25s) |
| 948 | `cast_cross_beam` | `0x801F6CB0` | `0x148` | `XA10.XA` | 0 | 411 (6.85s) |
| 949 | `cast_water_crystals` | `0x801F6E20` | `0x145` | `XA9.XA` | 5 | 597 (9.95s) |
| 950 | `cast_rolling_flare` | `0x801F6AC8` | `0x1a8` | `XA22.XA` | 0 | 1388 (23.13s) |
| 951 | `cast_chaos_flare` | `0x801F6C60` | `0x1b5` | `XA23.XA` | 5 | 1288 (21.47s) |
| 952 | `cast_bloody_horns` | `0x801F6E88` | `0x15f` | `XA12.XA` | 7 | 392 (6.53s) |
| 953 | `cast_terio_punch` | `0x801F6CDC` | `0x15a` | `XA12.XA` | 2 | 602 (10.03s) |
| 954 | `cast_fatal_decision` | `0x801F6D74` | `0x149` | `XA10.XA` | 1 | 540 (9.00s) |
| 955 | `cast_white_shield` | `0x801F6B0C` | `0x157` | `XA11.XA` | 7 | 359 (5.98s) |
| 956 | `cast_water_hazard` | `0x801F6AB4` | `0x15b` | `XA12.XA` | 3 | 783 (13.05s) |
| 957 | `summon_effect_table` | `0x801F6AF8` | `0x15c` | `XA12.XA` | 4 | 1012 (16.87s) |
| 958 | `cast_blazing_slash` | `0x801F6E9C` | `0x198` | `XA20.XA` | 0 | 1192 (19.87s) |
| 959 | `cast_megaton_press` | `0x801F6B80` | `0x199` | `XA20.XA` | 1 | 1437 (23.95s) |
| 960 | `cast_plasma_strike` | `0x801F6AC4` | `0x15d` | `XA12.XA` | 5 | 849 (14.15s) |
| 961 | `cast_dead_end_crisis` | `0x801F6AD4` | `0x1c1` | `XA25.XA` | 1 | 1224 (20.40s) |
| 962 | `cast_blade_breath` | `0x801F6A90` | `0x1c0` | `XA25.XA` | 0 | 767 (12.78s) |
| 963 | `cast_genocidal_cannon` | `0x801F6AD4` | `0x1b4` | `XA23.XA` | 4 | 1828 (30.47s) |
| 964 | `cast_element_change` | `0x801F6C1C` | `0x1c4` | `XA25.XA` | 4 | 1202 (20.03s) |
| 965 | `cast_doomsday` | `0x801F6B0C` | `0x1c2` | `XA25.XA` | 2 | 1910 (31.83s) |
| 966 | `cast_evil_seru_magic` | `0x801F6B1C` | `0x1ae` | `XA22.XA` | 6 | 3269 (54.48s) |

## Choreography: data versus code

<a id="what-of-the-choreography-is-data-and-what-is-code"></a>

A signature cast is half data. Its particle layer is a record in the format a
player art already names by id. Its lift and camera are module instructions.

**The spawn layer is data.** Each module reaches the pool spawner
`FUN_80050ED4` from hardcoded `jal` sites, and at each one `a2` is a constant
module-resident pointer and `a3` a scale literal:

| Module | Spawn sites | Distinct records | Record band | Scales |
|---|---|---|---|---|
| 958 | 15 | 14 | `0x801F8EB8..0x801F9348` | `0x1000` at every site |
| 959 | 41 | 44 (a site `switch` arms jump to gets one pointer per arm) | `0x801F884C..0x801F95CC` | `0x1000`, plus `0x0C00` four times and `0x0800` once |
| 960 | 24 | 23 | `0x801F8768..0x801F8E0C` | `0x1000` at every site |

Counting them needs a resolver that follows pointers completed in a delay
slot or loaded in an arm
([`slot-b-module-layout.md`](../formats/slot-b-module-layout.md#resolving-the-pointer-a-spawn-call-is-handed)).
The records are the **summon part-record shape** the whole spawn stack
shares: `[i16 model_sel][u16 reserved][move-VM bytecode]`, `model_sel = -1` on
pure-transform records and a real index on modelled ones (960's `0x801F8CB8`
carries `27`). That is byte-for-byte the shape of the art path's effect
prototypes
([move-power.md](../formats/move-power.md#effect-prototype-records---the-spawn-path)).

**The art path is id-driven over the same shape.** A move's effect-list byte
`0x01..=0x63` spawns `0x801F6324[id]` through `FUN_80050ED4` at scale `0x1000`
and copies the CLUT row `0x801F6418[id]`. That table is 61 entries
(`(0x6418 - 0x6324) / 4`), every one populated, resolving to 54 distinct
records in the battle overlay's data band `0x801F5484..0x801F62C0`; seven ids
alias a shared record (`00/30/31`, `04/05/06`, `0E/22/23/24`).

**The module's band is not resident when an art plays.** The prototype table
and its 54 records sit below the slot-B base, inside the battle overlay; a
module's parameter blocks sit above it. A `0x801F6324` entry pointing at
`0x801F8EB8` would read whatever occupies slot B at that moment. A duplicated
block has to be copied into overlay-resident space, and the battle overlay
has 247 bytes of it: two zero runs of 64 bytes or more in the `0x28800`-byte
image, `131` B at `0x801F4FC3` and `116` B at `0x801F6960` (the tail just
below the slot-B base).

**The lift and camera are code.** The victim's knockdown and the caster's
clip chain are `sb`s into `+0x1DA` (16 / 6 / 8 across 958 / 959 / 960), each
paired with a `+0x1DC` bump (15 / 7 / 7), read back through the `+0x1D9`
confirm gates and the victim's `+0x1F1` reaction map. The camera is a
`ctx+0x279` phase arm. A spawn record is passed
`(world_pos, src_pos, record, scale)` and can express neither.

So reskinning a signature move's **fire** is a data edit the art path can
drive: duplicate the parameter block into overlay-resident space and repoint
one `0x801F6324` id at it. No id is free, so an alias group must be split or
an existing id retargeted, and only about 131 contiguous bytes of slack exist.
Its lift and camera live in the module's phase machine, reachable only through
the capture-class `0x63` action arm, so a full reskin is a module edit.

## What the port runs

<a id="what-the-port-runs"></a>

Both hosts (native `play-window` and the browser play page) run the band
through one `World` seam, so a live cast reaches every routine below.

| Piece | Where | What it does |
|---|---|---|
| Spawn pool | `legaia_overlay_images::cast_effect_pool` (`crates/overlay-images`) | indexes all 64 entries by PROT number; parses each image's spawn records with `summon_overlay::parse`, which scans `jal FUN_80021B04` and `jal FUN_80050ED4` sites and follows each `a2`. Filled once by the scene host (`ensure_cast_effect_pool`), each image parsing on its module's first read; a host with no disc holds none |
| Dispatch key | `battle_cast_dispatch` | the two dispatchers answer with the emitter VA and band entry: `FUN_801F1ED4` row `id - 0x81` = PROT `903 + row`, `FUN_801F2160` row `sub_id` = PROT `935 + sub_id`. `World::cast_module_for` picks on the record's `+0` class byte |
| Staging | `World::spawn_cast_module_fx` | seats the module's records as a move-VM scene (`SummonScene`) where each band's module first runs: the capture band's first `0x70` tick (noted by the pager `load_capture_archive`, the `0x6E` arm) and the summon stager's first tick (`0x801E4B1C`) |
| Code | `cast_module_ticks`, `cast_arm_ticks`, `seru_magic_ticks`, `cast_fatal_decision` | one function per VA: dispatch bound, simulation-state writes, damage step (baked power, wrapper, clamp shape, `+0x10` accumulate, HP write, reaction stage, anim-rate write) and phase advance. `World::run_cast_module_code` drives them from the stager tick the action SM calls at states `0x34` / `0x35` / `0x36`, and from the capture band's `0x70` |
| Camera and gates | `cast_module_camera` | [directors](#the-module-owns-the-camera) and countdown tables |
| Damage | `World::cast_spell_on_slots_prepaid`, `World::run_cast_module_aoe` | the [one-owner rule](#one-owner-per-hit) |
| Caster clips | `CAPTURE_CASTER_STAGES`, `World::capture_stager_tick` | below |
| Presentation calls | `cast_presentation`, `World::fire_cast_presentation` | fades, the colour and armed washes and CLUT copies, decoded per arm off the image and fired after the tick ([below](#presentation-calls)) |

Left out, per function: the GPU-packet arms (except Theeder's, Swordie's,
Slippery's rain and Cross Beam's, which are drawn), the camera arms of
modules with no director (`capture_camera_director` names the ported ones), and the per-arm frame gating of bodies with no
director or countdown table. PROT 0957's roulette sprites are the packet
arm still owed. PROT 0916's light bands are drawn
([its notes](#prot-0916-aluru)).

**The shatter writers.** The `+0x1BA` word is `BattleActor::shatter`, carried
to both hosts' draw by `BattleActorDrawPlan::shatter`
([`renderer.md`](renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)).
Ported writers, one engine tick standing for one vsync of the frame product:

| Writer | Port | Note |
|---|---|---|
| Zenoir arm 12 | `zenoir_shatter_pass`, run by `World::zenoir_shatter` on every pass of the arm; `zenoir_direct` seeds and drains the arm's countdown | the scalar a tick; an empty engine seat counts as a zero colour word |
| Gimard settle | `World::run_cast_module_code`, `GIMARD_SHATTER_STEP_PER_TICK` on seat 7 | on every pass, held or not |
| Swordie arms 2 / 3 | `swordie_tick` | the zero stores |
| Freed arms 7..9 | `freed_tick` (`FREED_SHATTER_START`, `FREED_SHATTER_DRAIN_PHASE`, `FREED_ASSEMBLE_PHASE`) | arm 8 drains the word beside its countdown, arm 9 until it is spent |
| Jette hook | `jette_shatter_hook`, `World::tick_jette_shatter_hook` | |
| Aluru arms 4..6 and `0x13` | `aluru_direct` (`ModuleCamState::creature_shatter`, `victim_shatter_step`), applied by `World::apply_summon_body_writes` | the creature assembled; a killed victim broken up |
| Gola Gola arm `0xE` | `gola_gola_direct`, the same store | `delta << 7` a tick, capped at `0x7530` |
| Jedo arm 30 | `World::apply_summon_body_writes` (`JEDO_SHATTER_STEP_PER_TICK`) | every living monster, on a fight that is not scripted; the arm's exit kills them |
| Spikefish arm 8 | `World::run_cast_module_code` (`SPIKEFISH_SHATTER_STEP_PER_TICK`) on the creature seat | on every pass, held or not, while the arm's countdown holds it |

**Caster clips.** Most capture-class body ports carry the phase walk, the
damage and the victim's reaction but not the body's
`sb <literal>,0x1DA(<caster>)` sites. `CAPTURE_CASTER_STAGES` lists, per such
body, the literals the caster is staged with and their sites;
`World::capture_stager_tick` replays them at the head of phase `0x70`, each to
its clip's end, before the module's arms run. A row that places its stores in
their arms (`CasterStageRow::arms`) is staged instead on the tick that arm
passes, and the arms run on while the clip plays - no module waits on the
caster there. PROT 0938's Mystic Circle (`0x801F6CCC`) and PROT 0961
(`0x801F6D58` / `0x801F6DE8`) store theirs in arm 1, behind its countdown
gate, so Cort holds his idle through arm 1: the
`cort_mystic_circle_mid_cast` and `cort_evolved_final_crisis_mid_cast`
captures both read `+0x1D9 = 0` in arm 1, and the engine's caster body pair
lands on retail's (`(11, 1040)` and `(23, 953)`). PROT 0960's Neo Star
Slash (`0x801F6B98`) is the same shape: its clip `0x0A` sits behind arm 1's
gate (`bgtz v1,0x801F74B0` at `0x801F6B8C`), and
`gaza2_card_neo_star_slash_mid_cast` reads Gaza on clip `0` with the word at
`96`; staged at the head of the band, Gaza would crouch a whole arm early
(`image` `.800` against `.996` staged on arm 1). PROT 0965's Doomsday
stages clip `7` in arm 0 (`0x801F6B30`, with the `+0x1DC` bump), which has no
gate, and runs on to arm 1 on the next pass while the clip plays: a retail
film holds arm 1 from the pass after the commit with the clip at cursor `0`,
and the clip ends as arm 3 begins. Staged at the head of the band, the module
waited the whole clip (about `100` ticks) on arm 0, so every later arm ran
that late and the clip was over by the time `cort_evolved_card_doomsday_mid_cast`
(arm 1, clip `7` in its RAM) is filmed; arm 1's bare `sb zero,0x1da`
(`0x801F6B94`) waits on the clip's end in both. Bodies whose ports stage the
caster are not in it, nor are bodies that stage nothing on the caster in
retail (`CAPTURE_BODIES_WITHOUT_CASTER_STAGE`). The table and the three clip
routes a monster cast can take are on
[`monster-animation.md`](../formats/monster-animation.md#which-byte-a-cast-actually-plays).

**When the fold lands.** A capture-class record is not in the spell catalog,
so the fold resolves the cast the way the arm did and seeds the roll with the
module's baked `a0`. A body with no damage site (Glare, Fatal Decision) folds
no damage. A phase-chain body folds on the tick its hit arm first runs, so the
victim reacts where retail's does. Every other body folds at the band's exit
into `0x50`, after the caster's stages and the module's arms.

**PROT 0957's two bodies.** Its trampoline `0x801F9BA8` picks on the queued
id: `0x76` to `0x801F798C`, `0x77` to `0x801F6A14`, anything else to the
epilogue. The port routes on the same two ids.

### Retail seats in the engine

<a id="retail-seats-in-the-engine"></a>

The kernels are ported against retail's pool (row sweeps `3..7`,
`target_code < 3` party tests, `3 + ctx[+1]` seat arithmetic), while the
engine compacts its monster row to `party_count + k`.
`World::run_cast_module_code` therefore hands the kernels a retail-shaped seat
row (`world::battle::cast_band::seat_map`): the party in `0..party_count`,
zeroed empty seats up to `3`, the engine's monster row from `3` on. The
caster, victim and summon seats, the `+0x1DD` target codes, `ctx[+0x13]`,
Theeder's cone seats and Orb's max-HP lookup are mapped in; writes, hit seats
and target codes are mapped back, and a write to an empty seat is dropped
(retail's lands in a struct nothing reads). `ctx[+1]` counts the live seats of
retail's `3..8` through the same map. For a party of three the map is the
identity. Seat expressions outside the kernels (Element Change's first-monster
record, the Mystic Shield seat, Steal's monster test) go through
`World::engine_slot_for_retail_pool`.

`CastModuleCtx::party_count` is seeded at `World::cast_module_ctx` from
`PartyState::party_count`, clamped to the party row, not from the actor
table's length. The Glare split's clone is seated right after the engine's
seated monsters (`World::apply_glare_divide_split`), bounded by the same five
monster seats; at the raw retail index a lone member's clone would land past
the enemy row the target picker walks.

### The seat walks

A module's hide and show loops are not one walk. Most run seats `0..7`
behind `sltiu 7` and an HP test (PROT 0955's `0x801F7114`, PROT 0956's
`0x801F74A0`), so they never reach seat `7`, the fifth monster's: it keeps
whatever it had through the cast. Others walk the party by `ctx[+0x00]` and the
monster row by count, `3 .. 3 + ctx[+0x01]`, and those reach a fifth monster
(Guilty Cross arm 0 at `0x801F6C44`, Curse All arms 0 and 4, Glare arm 1). Some
party walks test the roster byte `0x8007BD10 + seat` instead of HP, so a fallen
member is hidden and shown with the row (Guilty Cross arm 0, Curse All arms 0,
2 and 4), and Glare's arm 1 tests no HP on either row, so a fallen monster
takes its hide. The flags on `CaptureCamArm` name the shape: `others_live_only`,
`others_reach_seat_7` and `others_reach_fallen_monsters`, with the default
the seven-seat walk.

Guilty Cross's arm 5 show is a seven-seat walk while its arm 0 hide is a count
walk, so a fifth monster stays hidden from arm 0 to the band's finalize
(state `0x71`'s seat sweep). That is retail's, and the port keeps it.

The party sweeps that tint each struck seat store the word after the hit, past
an HP and Stone skip that runs ahead of it, so a seat the hit fells is still
tinted (Element Strike's three loops: `0x3FF` at `0x801F860C`, `0xFFC00` at
`0x801F7DF8`, `0x3FF00000` at `0x801F759C`; Genocidal Cannon's arm 14 at
`0x801F7D14`). The band reads both conditions as the tick opens.

The summon hit loops differ in the same two ways. Eight skip a Stoned monster
whole, ahead of the wrapper, so it takes no roll, no reaction and no turn (PROT
0914, 0920, 0921, 0922, 0923, 0928, 0929, 0934:
`cast_module_camera::STONE_SKIPPING_HITS`); the others roll it, the finisher
zeroes the roll, and its flinch is staged all the same. Several turn each seat they
strike away from a point with `FUN_80019B28(z, x, seat[+0x38], seat[+0x34]) +
0x800`, and the point is the module's: the caster (PROT 0914), the origin (PROT
0923, and 0929 off a stack pair still holding the prologue's zeros), `(0,
0x200)` (PROT 0932), `(0, 0x400)` (PROT 0921), `(0, 0x613)` (PROT 0933), the
negated camera focus (PROT 0920) and the creature (PROT 0928, and PROT 0908's
splash but not its victim). Aluru's damage path turns its victim onto the creature with no half
turn, and only out of Stone (`0x801F8644..0x801F867C`). The fold-hit shadow
checks every one ([retail-kernel
differential](../tooling/retail-kernel-differential.md#the-fold-on-the-hit-arm)).

The capture-camera differential checks all of it: each cast runs on an engine
`World` beside the module image, and every seat's word and flag must agree on
every pass while the two walk one phase
([retail-kernel differential](../tooling/retail-kernel-differential.md#the-band-shadow)).

### A fade takes its spawning frame's step

A recording holds a fade spawned on a pass one frame step along its ramp by the time that
frame is drawn, which is what `FUN_80024E80` handing a new actor to a list the frame is
still walking would do (`capture`; the walk order is an inference). On a step-`4` arm that is
four vsyncs: without it Slippery's arm-7 wash reads a step behind through arm 8. The
presentation hook's exit-pass sites step at once, and so do the fades PROT 0966's tick body
spawns on its passes (arms 2, 4, 10, 26 and 27, its arm-26 side fades included): unstepped,
arm 2's `0x10`-frame red flash opens arm 3 on the template's own `(0xFF, 0x40, 0x40)`, a
level retail never displays, and the cast's film reads arm 3 `.857` (`.960` stepped; arm 27
`.837` against `.831`). Fades a part's stager calls do not:
Juggernaut's read right unstepped, and a part tick can fall after the fade's in the walk.
Theeder's arm 11 flash read a step ahead under the rule while the film's pairing counted
counter runs; counted in wait ends it does not
([cast-sequence oracle](../tooling/cast-sequence-oracle.md#the-flip-on-a-wait-end)).

### The creature seat

<a id="the-creature-is-seated-in-an-arm"></a>

A summon module seats its creature itself: one arm of its tick calls
`FUN_801F19EC`, which installs the streamed creature as actor slot 7. In about
half the modules that arm also polls the stream (`FUN_8003F2B8(1)`) and seats
on its first pass with the stream resident; in the rest an earlier arm polls
and exits (PROT 0905 polls in arm 3 and seats in arm 5).
`zenoir_summon_mid_cast` holds phase 3 with slot 7 still empty (`+0x14C` zero,
the seat at the origin), one arm short of its seat in arm 4. The arms are
`cast_module_camera::module_seat_arm`. Viguro's seat sits in its stager
(`FUN_801F7AF4`), which no `jal` in its image reaches: its part calls it
through op `0x20` ([PROT 0909](#prot-0909-viguro)), so it has no seat arm. The engine's
stream is resident at once, so a module with a seat arm has its creature
requested as its phase reaches the arm, or as it leaves it where the arm drains its
countdown ahead of the `jal` (`module_seat_arm::SEATS_ON_PASS`): each cast's
`creature.csv` reads the seat's node first on the arm after. Seated on entry, those
creatures stood up to a whole arm early with their clip already running. PROT
0905's arm 5 is one (`bgez` at `0x801F7198`, the `jal` at `0x801F7284`): seated on
entry, Vera hung in the white rise through the arm's 180-frame countdown that retail
holds empty: the `0x83` film reads arm 5 at `.741` seated on entry and `.888` seated
on the pass.
The engine seats the creature in a high slot, and
`World::battle_actor_draw_plan` hands that slot seat 7 so the tint pass
reaches it on both hosts.

<a id="the-seat-pass-ticks-the-new-node"></a>

**The seat pass ticks the new node.** The installer builds the creature's node inside the
module's call on the frame driver's pass (`jal 0x80024C88` at `0x801F1D4C`), and the actor
list's tick walk `FUN_8002519C` reaches it later in that pass, so the seat arm's own stores
and the creature's first advance land on the seat pass. PROT 0934's arm 5 seats Ozma, sets
the node's `+0x42`, Z `-0x600`, rate `4` and bumps `+0x1DA` (`0x801F7034..0x801F706C`); the
first recorded creature row reads cursor `8`, staged `1`. PROT 0929's arm 5 bumps `+0x1DA`
and `+0x1DC` bit 0 (`0x801F7094..0x801F70B8`), and Mule's first row already plays clip `1`
at cursor `0`. Every lone-caster summon recording reads one advance on the seat's first
row, Horn's hidden one included (cursor `3`, held there until arm 6 shows it: a fresh
node's `+0x74` holds no tint word yet, so the zero-colour skip cannot stop that advance).
The engine's hosts seat after the world tick, past the pass's anim walk, so
`World::seat_summon_actor` lands the held seat writes and then runs the creature's own
slice of the walk for the pass (`World::run_seat_pass_node_tick`). PROT 0964's golem,
seated with no stager, takes the same slice, keyed on the capture band's spell. Not every
stagerless creature does: Cort's Mystic Circle recording (`chitei2_cort_pre_mystic_circle`)
holds its creature at cursor `0` for 256 vsyncs from the seat, where a seat-pass tick
advances it to `8` (strict film `.977` to `.976`); what holds it there is not traced.

The seat pass also eases the new node's colour word before its first draw.
The frame driver `FUN_80046A20` calls the presentation tint SM `FUN_80050120`
(`0x8004712C`) after the action SM (`0x80047048`) whose module call ran the
installer, and the actor list draws later still, so the installer's `+0x04 =
-1` takes one ease step before the draw tick reads it. Un-eased, its three
equal lanes pack to white, the outdoor-stage arm of the tint pass inverts that
to a zero word, and the draw tick skips a zero word (`0x800481BC..0x800481CC`):
on the grass stage Mule's creature drew a pass after retail's, which shows it on
its seat pass (the `0x9B` recording's frame shown at vsync `651`). The engine
runs the creature's SM step behind the seat (`World::tick_battle_tint_sm`).
Grade `disassembly` + `capture`.

The installer is one battle-overlay routine, shared by every module that
seats a creature, and what it writes holds band-wide
(`overlay_muscle_dome_801f19ec.txt`, whose dump is the PROT 0898 image):

| Store | Where | Value |
|---|---|---|
| ground pair `+0x34` / `+0x38` (and `+0x3C` / `+0x40`) | `0x801F1E04..0x801F1E40` | the caster's: the node is built by `FUN_80024C88(caster + 0x34, ..)` at `0x801F1D4C` and its `+0x14` / `+0x18` copied back |
| facing (node `+0x26`) | `0x801F1D94` | the caster's `+0x46` |
| target `+0x1DD` | `0x801F1DB8` | the caster's |
| anim rate `+0x21D` | `li s3,0x2` at `0x801F1CFC`, `0x801F1DFC` | `2`, a quarter of normal |
| playing clip `+0x1D9` | `0x801F1DD8` | `0` |
| loop counter `+0x21B` / budget `+0x176` | - | not written: the clip is hung on the node without the commit, so no window is seeded ([the loop counter](#the-creatures-loop-counter-0x21b)) |

So a creature first stands on its caster, wearing the caster's facing. The
library states agree: `vera_summon_mid_cast` still holds the previous cast's
Gizam on that cast's caster seat and facing (`(600, -775)`, `0xF13`), and
`gimard_summon_visible` reads `+0x21D = 2` before the first commit and
`gimard_burning_attack` `4` after it (the commit's decay, `0x8004B080`).

Most seat arms then overwrite the seat on the same pass, straight after the
`jal`. Where the stores are literals (a ground pair on the battle's own axes,
a facing, a height, a rate) the port carries them in
`engine-core`'s `cast_band/module_seat_arm.rs`; where the arm computes the
seat from a heading (PROT 0903, 0904, 0905, 0907, 0908, 0910, 0916) the
director carries it. Several arms also set their own rate: PROT 0922, 0927 and
0966 freeze the creature (`0`), 0931, 0933 and 0934 seat it at `4`, 0924 and
0925 at `8`, 0932 at `0x10`. PROT 0929 stores `-(0x80089120)`, the world
anchor's Z, which the port keeps no twin of. Where the arm drains a countdown
ahead of the call (PROT 0905, 0907, 0911, 0915, 0923, 0929, 0932, 0934), or holds until a
sweep word reaches its end (PROT 0928, `bne t0,v0` at `0x801F73B0`), the
creature is seated on the arm's pass rather than as it is entered, and the
port does so for all of them. So it does where a stream poll (`FUN_8003F2B8(1)`)
gates the call on the module's CD poll arm (PROT 0910, 0913, 0914, 0933): seated on entry,
Nova stood in the open through the drive's whole modelled wait, and Terra ran its clip
through it, opening arm 6 four keyframes ahead of retail's (the `0x9F` film `.917`;
seated on the pass with its hide, `sw zero,0x4` / `sb 0xFF,0x21C` at
`0x801F6DAC` / `0x801F6DB0`, `.952`). PROT 0913's
arm then seats its two vortex records and builds its shot on that seat, raises
the floor clip `+0x42` to the busy word `1` (`0x801F6D70`), and only then steps
the creature `sin / 24`, `cos / 24` along its facing (`0x801F6DC0..0x801F6E5C`,
a signed divide by `24` through `0x2AAAAAAB`), so the camera stays on the caster
until arm 4's pass reframes on the stepped seat. PROT 0928's arm seats its five parts on the
creature at height `0` and `-0x40`, then stands it at `+0x36 = 0x300`,
under the floor inside the planet those parts draw, and holds the red word
`+0x04 = 0x3FF` under tint state `0xFF` at blend `0x1000`
(`0x801F74F0..0x801F750C`); arm 5's pass lowers the state
(`0x801F75DC`), so the creature rises out of the planet red and eases to its
own colour. The arm also sets rate `8` and bumps the restage byte
`+0x1DC`, which recommits clip 0 and seeds its window; arm 5's pass sets
rate `4` and releases that window (`sb zero,0x21B` / `sh zero,0x176` at
`0x801F75E0..0x801F75E4`), so clip 0 runs on to its natural end and arm 7's
wait for clip 2 lands. Without the release the window rewound clip 0 on
frames 0..1 for some two thousand vsyncs.

A module that lets its creature go stores `+0x21C = 2` with `+0x225 = 2`
beside it on seat 7 (Gimard `0x801F75E4`, Vera `0x801F7BD8`, Nighto `0x801F7E5C`,
Zenoir `0x801F7D94`, Viguro `0x801F78F8`, Mushura `0x801F7D98`, Barra `0x801F7FE4`,
Palma `0x801F7CA8`, Ozma `0x801F9184`). The `+0x225` store opens arm 2's fade gate
in the tint pass whatever clip plays, so Gimard's walk fades as it goes, and the
drained word stops the node ticking: `FUN_80047430`'s zero-colour skip takes a
drained defeat fade as well as the hide. The creature halts where its colour ends
(`CREATURE_FADE_MODULES`, `World::battle_node_colour_is_zero`). Kemaro's lone `2` at
`0x801F89B0` keeps the clip gate. PROT 0930's arm 3 hides its creature on the same
pass as the seat (`0x801F6EB8..0x801F6EC0`), behind its CD poll, so Horn's creature
holds its first frames until arm 4's way out shows it.

The creature's clips are the cast record's own, not its archive twin's: the
installer hands the record's part table to the node (`0x801F1DCC`) and scans
its tags (`FUN_80054CB0(record, 4)`, `0x801F1D1C`). Only the TMD and texture
pool match the archive; the clip sets differ in count, length, rate byte and
root speed (Gimard's walk carries `56` in its record and `28` in the
archive). The port binds the record's clips
(`engine-effects::summon::summon_spawn_asset`). Every creature clip loops:
the natural-end path commits `+0x1DA` unconditionally (`0x80047B54`), and
nothing stages a creature back to idle.

A byte staged over a looping clip with no `+0x1DC` stage bit commits only at
the cycle's natural end; a `+0x1DC` bump sets bit 0, which cuts the clip at
once (`0x800478F4`) unless the playing entry carries the `+0x76` lock. PROT
0907, 0908 and 0909's clip gates read those commits
(`World::summon_seat_waits_for_cycle`); the port carries the creature's bump
back from the tick body as the bit.

Two creature moves are root motion on the record's clips: PROT 0908's arm 8
holds until the creature reaches the victim, and PROT 0909's arm 4 until it
crosses `z = 0x200` (Viguro's clip 0 carries root speed `120`: at the seat's
rate `2`, 30 units a vsync, the 87 vsyncs the `viguro` capture takes over
`0xA00`). The anim tick's root-motion term moves both. A creature with no
root speed to play (a headless seat, or a body with no record clips) is
glided at 30 units a tick instead (`World::apply_module_creature_writes`).

### The creature's loop counter (`+0x21B`)

`+0x21B` is the battle actor's **clip loop counter**, and `+0x176` the hold
budget behind it. Both belong to the anim system, which keeps them for every
actor:

| Writer | Where | What |
|---|---|---|
| the commit `FUN_8004AD80` | `0x8004BDEC..0x8004BE0C`, on every install and re-commit (the natural-end re-commit included) | `+0x21B = entry[+0x84]`, `+0x176 = entry[+0x84] << 4` |
| the anim tick `FUN_80047430`, park (`entry[+0x85] == entry[+0x86]`) | `0x800477A4..0x800477E8` | once the cursor reaches the park frame: `+0x176 -=` the overshoot (or `0` when it exceeds the budget), cursor back on the frame, `+0x21B = +0x176 >> 4` |
| the same tick, window (`+0x85 < +0x86`) | `0x800477EC..0x8004783C` | per rewind of the span: `+0x176 -= 0x10`, `+0x21B = +0x176 >> 4`, until the cursor is below the end or the budget is spent |
| a cast module | see below | `sb zero,0x21b` / `sh zero,0x176` releases a park; PROT 0911 arms one |

The window test runs only while `+0x176` is non-zero, so a spent or cleared
budget lets the cursor run on to the clip's natural end. Every creature
attack clip with a window carries the count `0xFF`, and nearly all of them
park (`start == end`): the commit reads `0xFF`, and the first tick that
carries the cursor past the park frame spends some of `0xFF0` and drops the
counter to `0xFE`. "`+0x21B` still reads `0xFF`" therefore means "the clip
has not yet reached its park frame". Theeder's attack clip parks on frame 17
and Nighto's clip 2 on frame 19, both at rate `1`; at the creature's
post-commit rate `4` (two sixteenths a vsync) that is 136 and 152 vsyncs,
the holds retail shows on PROT 0904's arm 7 (~141) and PROT 0907's arm 10
(~153).

The installer `FUN_801F19EC` hangs the record's first clip on the node
without the commit, so the creature starts with whatever `+0x21B` /
`+0x176` the seat last held - the zeros the previous cast's `0xFF` arm left.
Its window first applies at the clip's first commit.

The seat's presentation words it does reset: colour `+0x04 = -1`
(`0x801F1D5C`), mode word `+0x08 = 0` (`0x801F1D68`), tint state
`+0x21C = 0` (`0x801F1E7C`), impact selector `+0x21F = 0` (`0x801F1E88`),
the shatter word `+0x1BA = 0` (`0x801F1E94`), and the 32-byte
committed-anim-id ring `+0x1FB..+0x21A` (`0x801F1E98..0x801F1EB0`) that
`FUN_80047430` shifts each frame and the after-image walk `FUN_80049348`
gates on (`0x10 < id`). The position, cursor and entry rings beside it keep
their bytes.
A previous creature can leave the seat in the defeat fade (`+0x21C = 2`), and
the tint pass `FUN_80050120` keeps running on seat 7 like any other. Its
party fade-done reset (`+0x21C = 0`, `+0x1DA = 0`, `+0x1DC = 1`) is gated on
the seat index (`sltiu v0,s2,0x3` at `0x80050330`), so it never touches the
creature. Both matter to a clip-gated module: an engine seat that kept the
stale fade and took the party reset lost the clip PROT 0907's arm 7 staged,
arm 8 bumped `0` to `1` instead of `1` to `2`, and arm 10 held the band's
`0x36` for good. Port: `World::seat_summon_actor`, `World::tick_battle_impact_fx`.

Module stores in the Seru band (PROT 0903..0913):

| Module | Address | Arm | Store |
|---|---|---|---|
| 0904 Theeder | `0x801F71C4` | 7 | holds while `+0x21B == 0xFF` |
| 0907 Nighto | `0x801F7AC0` | 10 | holds while `+0x21B == 0xFF` |
| 0905 Vera | `0x801F78E4` | 8, every pass | clears, with `+0x1DA = 2`: releases clip 1's park on frame 0 |
| 0909 Viguro | `0x801F7BEC` | stager arm 1 | clears, with `+0x1DA = 1` |
| 0910 Swordie | `0x801F6F24`, `0x801F76F0` | 3 (exit), 7 (exit) | clears: releases clip 1's and clip 2's parks |
| 0911 Orb | `0x801F70CC` | the seat arm | `+0x21B = 8`, `+0x176 = 0x80`: an eight-keyframe park on frame 3 of the installer's clip |
| 0904, 0906, 0907, 0908, 0910, 0911, 0912, 0913 | `0x801F80F0`, `0x801F76E8`, `0x801F7F68`, `0x801F82A4`, `0x801F7BDC`, `0x801F7FAC`, `0x801F831C`, `0x801F8608` | `0xFF` | clears, leaving the seat clean for the next installer |

In the summon band, PROT 0914 (Gola Gola) re-arms `+0x21B = 0xFF` /
`+0x176 = 0xFF0` in three arms (`0x801F73E0`, `0x801F7528`, `0x801F78B0`)
and holds on the sentinel at `0x801F72D0`; PROT 0928 (Palma) reads and
rewrites the counter in one arm (`0x801F79D4..0x801F7AF8`); PROT 0923
(Gilium) writes it (`0x801F7858`, `0x801F7904`, `0x801F7B58`); the rest of
the band only clears it. The capture band reads the **caster's** counter
(PROT 0935's arms 1 and 3, the countdown modules' `+0x21B` leaving `0xFF`).

Port: the clip player `engine-battle::battle_anim::MonsterAnimPlayer` keeps
the budget and reports each window store; `World::tick_battle_animations`
and the commit mirror the counter into the creature seat's `+0x21B`
(`BattleActor::hit_count_bound`, `World::mirrors_loop_counter`). The
summon record's clips keep their whole entry head (`summon_readef`'s part
entries, `+0x00..+0x88`), which is where the window lives. The module views
carry the pair as `CastActorState::loop_count` / `loop_timer`; Theeder's
tick body and Nighto's director read the counter, and the Seru-band stores
above are ported (Vera's through `ModuleCamState::creature_loop_release`,
Orb's in the seat-arm row, the `0xFF` clears in `run_cast_module_code`). The
mirror stays on the creature seat: the same byte's readers on other seats
(the magic hit loop's bound, the battle camera's arm selector, the monster
impact arm) are fed separately, and the summon band's and capture band's
readers above are not ported.

### Module fades

<a id="a-modules-fades-run-beside-the-bands"></a>

The fade spawner `FUN_80024E80` takes a fresh pool actor per call, so a
module's ramps run beside the summon band's flash. PROT 0905 (Vera) spawns a
white rise in arm 2 (`0x20` vsyncs, additive, held) and in arm 4 kills it and
spawns a warm `(0xFF, 0xE0, 0x80)` and a blue `(0, 0x1F, 0x7F)` flash decaying
to black. `vera_summon_mid_cast` holds the rise eight vsyncs in beside the
band's flash-out, and the frame is their sum. The engine keeps such fades in
`presentation.module_fades` (`ArmDirection::fades`), and both hosts composite
every live fade through `World::screen_fade_draws`. Vera's are carried by its
director; every other module's come through the
[presentation calls](#presentation-calls).

### Presentation calls

<a id="presentation-calls"></a>

Besides its spawn records, what a module puts on screen goes mostly through
five shared helpers, and every arm hands them literals computed a few
instructions before the call:

| Helper | Arm's argument | Modules |
|---|---|---|
| `FUN_80024E80` screen fade | a 13-halfword template written into `0x801C9070`, id in `a1` | 52 |
| `FUN_8004695C` armed wash | a 24-bit colour, armed for one frame (`gp+0x9D0`) | 9 |
| `FUN_80058490` `MoveImage` | the effect-CLUT copy `(0xD0, 0x1DC)` -> `(0xE0, 0x1DC)`, 16x1, rect at `*(0x1F8003A0)` | 7 |
| PROT 0898 `FUN_801F2410` colour wash | stores into `ctx[+0x27A..+0x286]`, `ctx[+0x32A]`, `ctx[+0x32C]` | 14 |
| `FUN_801E1D98` streak ribbon | a stack trio anchor and a trail id | 6 |
| stage byte `ctx[+0x278]` (no call: a `sb` the battle frame's ambient pass `FUN_80050120` reads) | a literal | 45 |
| PROT 0898 `FUN_801D8DE8` HUD element spawn | the element and mode; for the message bar `0x5B`, the line pointer stored into `0x800774AC` | 16 |

`legaia_overlay_images::cast_presentation::decode` recovers them as data.
Each tick body opens on a switch over `ctx[+0x279]` - a jump table bounded by
`sltiu` or a `beq` / `slti` chain - and the decoder walks the switch with the
phase's value set to each arm's entry, walks each arm's control flow (not into
the other arms) to the helper sites it reaches, and folds each call's
arguments with a straight-line constant tracker seeded from the prologue's
stack stores (the fade kind is often the busy word `sp+0x38 = 1`). A site in a
routine an arm calls inherits the call's arm. Where a site sits in its arm is
read off the same control flow: on the path that writes the phase (`Pass`),
on the paths that return without writing it (`Hold`), or both (`Every`).

The decode reproduces the three hand ports exactly: Vera's arm 2 and arm 4
fades, Evil Seru Magic's arm 2 / 4 / 10 / 26 / 27 fades (all three of arm
26's), and Gimard's arm 8 CLUT copy
(`crates/overlay-images/tests/cast_presentation_real.rs`). Of the band's 258
`FUN_80024E80` sites, 241 sit on a phase arm and 239 of those resolve whole.

A HUD element site also carries the phase the straight-line code after the
call stores (`PhaseExit`), since an arm that forks raises its bar on one way
out only: Call Wave's arm 0 raises the message bar and bumps the phase to `1`,
Big Wave leaves the same arm for `4` without it. The engine raises the bar
(`World::raise_module_message_bar`) on the pass whose phase change matches,
for a line the image holds, and leaves PROT 0940, 0941 and 0954 to their hand
ports ([battle-hud.md](battle-hud.md#the-bottom-message-bar-record-0x5b)).

`World::fire_cast_presentation` fires them after `World::run_cast_module_code`
has run the tick, keyed by `(module, tick body, phase)`. A call that leaves
something behind (a fade actor, a VRAM copy, a parameter store) fires once:
on the passing tick for a `Pass` site, on the arm's first tick otherwise. A
per-frame call (the armed wash, an alpha ramp) fires on every tick its timing
covers. A ramp's bound is the literal the arm stores behind its bound test
(`if (alpha > 0x80) alpha = 0x80`). The alpha ramps add the frame step
`*(0x1F800393)` (Kemaro's `scalar * step >> 3`), which the decoder folds at one
vsync, an engine tick's share; a ramp on an arm's way out runs on the one tick
that passes and stands for retail's whole pass, so it adds the battle frame
step. Big Wave enters arm 6 on `alpha += step` (`0x801F70EC..0x801F7100`):
folded at one, its wash ran three short of retail's at step `4` for the rest of
the ramp (`battle_noaru_slippery_v2_big_wave_mid_cast` holds `28`, a multiple
of the step, where the engine's displayed frame read `17` for retail's `20`).
The dispatchers' tail draws the wash on that same pass and steps its scroll by
`step * rate` (`0x801F2444..0x801F24DC`), so a wash armed by such a pass takes
the whole step's scroll on its arming tick too
(`CastFxState::finish_cast_wash_tick`): folded at one, Big Wave's bands ran
`(4 - 1) * 2` lines under retail's for the rest of the cast (the state holds
scroll `8`, seven passes of `8` wrapped into the `0x18`-line band). PROT 0905, 0954 and 0966 keep their
hand-ported fades and PROT 0903 its director's CLUT copy, so nothing is
spawned twice.

**A word an arm does not store is the last writer's.** Every battle fade writes
its template into the one block at `0x801C9070`, and nothing clears it. PROT
0914 (Gola Gola)'s arm 13 kills arm 11's held fade and spawns a red and a white
flash (`0x801F7670..0x801F76D4`) that store end red and green `1` and no end
blue, so both end on the `64` arm 11 left there: the white flash fades through
red to a dark purple. The engine keeps the block
(`CastFxState::fade_block`, written by the action SM's flash templates and every
presentation fade) and fills a word the decoder found no store for from it.
Without it the two fades did not resolve and arm 14 opened on the fire, not the
flash (`.588` against `.884` with it, on the `party_basic_attack_vs_gobu_gobu`
film).

**Held fades and their kills.** A fade whose hold word is `-1` stays on its
end colour until something kills it, and a module kills its own: it parks the
actor pointer `FUN_80024E80` returned (`sw v0, 0x102C(ctx)`, or a word of its
image) and a later arm sets the done bit on it (`lw; lw +0x10; ori 0x8; sw`).
The decoder tracks both through the same constant pass (`FadeStore`,
`ActorKill`), so PROT 0906's arm 12 parks its held `(0xA0, 0xA0, 0xE0)` fade
and arm 13 kills it before spawning the fade back out. A held fade the module
never kills is dropped once no cast module is resident, so a band that ends on
one does not leave its tint over the rest of the battle.

The same slots hold parts. A `sw v0` after a `FUN_80021B04` /
`FUN_80050ED4` call parks the part it seated (`PartStore`, the spawn record
read off `a2`), and a kill of that slot halts the engine's parts of that
record. A kill inside a counted loop over a handle array (`sltiu` on a
counter, `bne` back to the loop head, the slot pointer stepped in the delay
slot) reaches every slot the loop walks: PROT 0923's arm 11 halts twelve
slots from `0x801FA478` and eight from `0x801FA4B4`, among them the blue and
yellow held fades its arm 10 parked at `0x801FA4C8` / `0x801FA4CC`. Read as
one slot, those two fades stayed up as a white screen from arm 12 to the
end of the turn.

**A switch that narrows onto a test is not at the arm yet.** The decoder
first marks an arm where its walk of the switch narrows to one value, which
on a `beq` chain can be the chain's last test rather than the arm's code
(PROT 0929 narrows to `0x11` on `beq v1,v0,0x801F8488` at `0x801F6B88`).
Each site's straight-line run starts from that mark, so it crosses the
other arms' code first; a site the run leaves unresolved is decoded again
from the arm's own first instruction (`PhaseDispatch::exact_arms`). Mule's
arm 17 kill of `ctx[+0x102C]` - the held white its arm 15 parks - reads
the context register arm 16's loop zeroes, so only the second run finds it,
and without it the white stood through arm 18's fade back to the stage.

**The pool flush is a kill too.** `FUN_80050E74` walks all `0x80` words of
the part pool at `0x801C90F0`, sets the done bit on every actor it finds and
zeroes the word (`0x80050E80..0x80050EC8`). The pool wrapper `FUN_80050ED4`
only fills the first `0x60`, but modules park actors of their own in the top
words, and a module that parks a held fade at `0x801C92EC` ends it with its
next flush, not with a kill of the slot. PROT 0930 (Horn) does it three
times: arm 3 parks a held white (delay `0x100`, ramp `0x80`) that lands as arm
4's countdown runs out, and arm 4's pass flushes (`0x801F6EE8`) before it
spawns its own `0x20`-frame fade back out; arm 9 parks another and arm 10's
pass flushes it; arm 10 parks two more (`0x801C92E8`, `0x801C92EC`) and the
last arm's pass flushes them (`0x801F7CBC`) under its `0x40`-frame fade-out.
The decoder places each flush (`PoolFlush`) and each pool-wrapper spawn
(`PoolSpawn`, the record off `a2`). On a flush the hook drops the fades
parked in the pool's words and halts the engine's parts of every record the
image seats through the wrapper; a part seated straight through
`FUN_80021B04` is in no pool word and lives on. Without it Horn's cast reads
as a white screen from arm 4 to the end of the Done band in the cast-sequence
oracle. A module the engine stages whole (`World::spawn_cast_module_fx`, and the
stager-only records of `World::spawn_cast_module_stager_records`) stands in for seats
its stager makes through `FUN_80050ED4`, so those parts carry their record's address
too (`SummonScene::spawn_parts_tagged`), and the flush reaches them. PROT 0956's
Paralyzing Wave flushes at the end of arm 1 (`jal 0x80050E74` at `0x801F6D0C`): a
retail recording holds every live part halted (`+0x10 |= 0x8`) on that pass, its
rings' radius word `+0xB6` stopped at `255`, `510` and `765`. Left untagged, the
engine's rings grew one unit a tick for the rest of the cast and whited out the screen
through the Done band. A whole-set placement still seats every record at once, ahead
of the arm that spawns it, so a flush can also halt a record its own arm has yet to
seat: Paralyzing Wave's arm-1 records were halted by the same pass that should have
seated them, until its director seated them per arm (`paralyzing_wave_camera`). The
last arm has no phase write, so its
sites read as `Every`; its countdown gate (`summon_holds::gate_va`,
`0x801F7CAC`) keeps the flush on the pass that ends the module.

**Only where the port paces the arm.** A call is placed in time by its arm,
so it is as right as the port's pacing of that arm, and many tick ports walk
their arms one per tick where retail holds each on a countdown or a poll:
PROT 0913's body runs its 21 arms in 21 ticks, while `nova_summon_mid_cast`
holds retail's arm 2 through the band's whole flash-out. Firing there stacked
seconds of ramps into a few frames and turned that state's frame solid white.
So the decoder also marks the arms that **can hold** (a phase write on one
path, a return without one on another, walked from the arm's own code: from a
chain's last `beq` the walk would also take the not-taken edge, the switch's
default exit, which no pass of that phase value reaches, and Glare's arm 0 read
as able to hold and dropped its two fades), and on such an arm the hook fires only
once the engine has held it a tick: its `Every` / `Hold` calls on the first
holding tick, its `Pass` calls on the pass after a hold. An arm the engine
passes on its first tick is counted (`ModulePresentation::unpaced_arms`) and
fires nothing. An arm that cannot hold fires as it runs. PROT 0910..0913 are
exempt: their bodies hold every arm retail holds, so an arm they pass at once
is a stream or CD poll the resident stream answers, and its calls fire. So is
every module's CD poll arm (`module_drive_arms`): the engine paces that wait on
its drive model, and a poll the model answers at once is one retail's drive
answered inside the arm's own pass. PROT 0904's arm 3 raises its blue rise
there, behind the stream poll; skipped, the screen stayed dark through arm 4.

An arm's walk opens with the register the switch loaded the phase byte into
holding that arm's phase, which is what Barra's arm 3 stores as the stage
byte (`sb s1,0x278(a1)` at `0x801F6E90`: `3`). Two decode details matter for these modules. PROT 0911 spills
`ctx + 0x279` to `0x3C(sp)` and its advance tail bumps the phase through the
reloaded pointer (`lw t6,0x3C(sp)` / `sb v0,0(t6)`), so a register reloaded
from a spilled alias's slot is an alias too. And a site in a `j`'s delay slot
(PROT 0912 parks its arm-13 fade as `j <advance>; sw v0,0x102C(v1)`) is timed
from the jump's target, not from the next arm's code below it.

**The band's flash-out lives in the same slot.** State `0x34` parks its
flash-out at `ctx[+0x102C]` (`0x801E4BC0`), so a module arm that kills the
slot before parking a fade of its own ends the band's flash; the hook clears
the world's fade seat then. Which sites an unpaced arm skips is a property
of one run, not of the image: it depends on which held arms the cast's port
passes on their first tick. `LEGAIA_DIAG_CAST_PRES=1` prints, per module tick
with sites, the arm, whether the decoder marks it holdable and how long the
engine has held it, which is how Glare's arm-0 fades were found skipped. A
one-pass arm (Glare's arm 0, Nova's `0x12`) is not holdable and fires as it
runs; the sites still lost are those on arms that retail holds and the port
walks in one tick, and they wait on their bodies' arm pacing. The six modules whose countdowns are
ported ([Summon countdown holds](#summon-countdown-holds)) are paced like
retail, so the hook fires every arm of theirs, including the ones that pass
on their first tick (PROT 0918's ungated arm 17, whose kill of arm 15's held
white fade is what clears the screen).

**A fade's park follows its fade.** A `FadeStore` is the `sw v0` after the
spawn, so the hook parks a fade whenever the call it names spawned on the
tick, whatever timing the decoder gave the store. A store in the delay slot
of an arm's exit jump reads as running on every pass (PROT 0922 arm 11's
`0x801F746C`, PROT 0918 arm 15's `0x801F8120`); on a held arm that put it on
the first hold, before the pass that spawns the fade, and left the held fade
unkillable - a solid yellow or white screen for the rest of the band.
Where the decoder could not split an arm's sites around a ported countdown
gate, the gate's `bgtz` VA (`summon_holds::gate_va`) does: a site past it
fires on the pass alone, as in retail (PROT 0919 arm 7's three fades, which
otherwise flashed white a countdown early). Cort's Mystic Circle (PROT 0938) has
the same shape in its terminal arm 4: the flush `0x801F7220` sits past the
countdown's `bgtz` at `0x801F7210`, and fired on the arm's first tick it halted
the floor circle and light columns arm 3's pass had just seated, two ticks after
they went in, where retail draws them through the arm's `192` vsyncs. Mystic
Shield's arm 7 (PROT 0940, flush `0x801F7870` past `0x801F7868`) is listed for
the same reason.
Arms that share their code fork on a reload of the phase byte: PROT 0918's
arms 18 and 19 both enter at `0x801F8698`, and only arm 19 gets past
`lbu v1,0x0(s6)` / `li v0,0x12` / `bne` (`0x801F878C..0x801F8794`) to the
fade kills and the wash clear `sb zero,0x27a` (`0x801F8994`). The walk takes
such a branch the way the arm's own phase decides it; walked both ways, arm
18's pass took arm 16's pink wash down a whole arm early and the engine
drew Kemaro's arm 19 on black.

**The colour wash.** Both cast dispatchers end by calling `FUN_801F2410` when
`ctx[+0x27A]` (the alpha) is non-zero, so the wash draws on every frame the
resident module ticks with it armed. Its band mode (`ctx[+0x27D] == 0`) is
ported whole as `legaia_render_kernels::cast_colour_wash`: from `y = -scroll`
down to line `0xE0`, bands of `ctx[+0x27C]` lines, each two opaque `POLY_G4`
across the screen shading colour A to colour B and back, every colour scaled
`c * alpha / 255`, linked at `ot + 0x3FFC` - the farthest bucket, so the wash
is a backdrop the whole scene covers - the blended parts included. Both
hosts composite screen primitives after their 3D pass, so they draw a
far-plane primitive (`ScreenPrim::is_backdrop`) ahead of the scene instead
([renderer-port.md](renderer-port.md#screen-space-overlay-pass)). Drawn after
it, the wash covers every additive part over the sky: PROT 0909's vortex
(the textured cones `0x801F7E18` / `0x801F7EA0`, the spiral at tpage `0x88`)
then shows only where it crosses the floor. Seven modules set the band mode (0909,
0918, 0922, 0930, 0931, 0946, 0950). Six set mode `1` (0917, 0923, 0928,
0929, 0963, 0965): a textured backdrop instead of the bands
(`0x801F2958..0x801F2D20`, `legaia_render_kernels::cast_colour_wash::scanline_prims`).
Each screen line `y` in `0..0xE0` is one-line `POLY_FT4` strips, opaque,
coloured `(alpha, alpha, alpha)`, that resample 8bpp page `0xA8` (VRAM
`(512, 0)`) through CLUT `0x7A00` (`(0, 488)`): row `v_base + y` from a start
`u` of `u_base` plus a sine wobble over the band height (`ctx[+0x27C]`,
amplitude `ctx[+0x27B]`, scrolled by `ctx[+0x32A]`), the 256-texel row
wrapped across the 320-pixel line in two or three strips. Mode `2` mirrors
the second strip. The two per-line offset arrays the emitter also adds
(`ctx[+0x32E]` / `ctx[+0x4EE]`, signed high bytes) have no writer on the
disc, so the port reads them as zero. It is Mule's underwater backdrop: with
the mode unported the creature's whole performance played over black. The
backdrop's colours cycle from Mule's arm 15 on because its CLUT is a part's:
arm 14 seats `0x801F95A8`, a `0x4000` (render mode `3`) node whose program
captures row 488 (`2C [0, 488, 256, 1]`), waits `287`, then swings its hue
rate `+0x96` between `+64` and `-64` every `31` waits; the part tick's
`FUN_80019D50` recolours the captured row each frame. Its sibling
`0x801F9468` cycles the 16-entry row 491 the same way. The battle part
lists run that render tail as the field's ambient parts do
(`World::queue_battle_part_scrolls` queues the recolour, `apply_battle_vram_moves`
lands it on the battle VRAM).

<a id="jedos-wash-pulses"></a>

**Jedo's wash pulses.** PROT 0931's tick epilogue (`0x801F89F4..0x801F8AA8`) walks the band
wash's alpha by the frame step on every pass whose phase stands in `6..=0x16`, down from
`0x80` to `0x60` and back, the direction in the module word `0x801F9604` that arm 5's pass
clears. It stands where the last of those passes left it: a retail RAM image of each of arms
23 to 25 holds `0x68`. Without the turn at each end the sky stood up to two 5-bit steps too
bright, which no block of the picture shows: the `0x9D` film reads `exact` `.992` against
`.772` with `within` at `.9999` on both. Port: `jedo_wash_pulse`, `World::pulse_jedo_wash`.
Grade `disassembly` + `capture`.

**A module can drop the backdrop outright.** Raising the stage byte `ctx[+0x278]` to `2` or
`3` only lifts the ceiling the ambient pass ramps the backdrop's cue weight to
([the ambient pass](battle-stage-camera.md)). PROT 0909, 0911,
0912, 0927, 0931, 0933, 0934, 0951, 0960, 0965 and 0966 store the full weight `0x1000` into
both records' `+0x78` beside it, so the sky is gone on that frame (0911's at
`0x801F7774..0x801F7778`). Port: `STAGE_DROPPING_MODULES` and the modules' own writes.
Grade `disassembly` + `capture`.

**Sites behind a module word.** A site can sit on the fall-through of a
branch on one of the module's own words: PROT 0918's arm 8 ramps the wash
down only once its countdown `0x801F92E4` (pre-drain) is at or under
`scalar << 7` (`lw` / `slt v0, v0, v1` / `bne v0, zero, 0x801F76AC` at
`0x801F75C4..0x801F75D0`), the last eighth of the arm's `scalar * 0x1C0`,
so Kemaro's dive plays over the full blue wash. The decoder folds such a
compare (`cast_presentation::WordGuard`, the nearest word-compare branch
before the site whose target lies past it) and the hook runs the site only
on the passes the word admits, for a module whose countdown the engine
carries (`summon_holds::countdown_word`, read as the pass opened on it).
Fired on every held pass, the ramp took the wash off a few frames into the
arm and the creature's sky drew dark and warm where retail's is lavender:
the `0x90` cast-sequence oracle's arm-8 segment scores `0.507` without the
guard and `0.922` with it.

The fold runs back over straight-line code and on past a forward branch that
lands inside the run (an `if` with no `else`), forgetting the registers and
memory the skipped code writes. PROT 0928's arm 3 needs it: it arms its
starfield wash (alpha ramp, mode `1`, band `0xE0`, rate `1`) only once its word
`0x801FA0D0`, after the pass's own add, reaches `scalar * 160` (`slt` / `bne` at
`0x801F6F34..0x801F6F38`), off bases it loaded ahead of two such branches. The
hook reads that word as the whole pass reaches it, and a guarded `Set` store
runs on every pass the word admits. Armed on the arm's first tick instead, the
wash showed about 80 vsyncs early and its scroll ran 65 lines off retail's for
the rest of the cast. These and the two Kemaro sites are the only guarded ones
the decoder finds in `0903..=0966`.

**The stage byte.** `ctx[+0x278]` is what darkens the stage under a cast:
the ambient pass drives the backdrop pair's depth cue to black once the byte
is `2` or more with the close-up latch `ctx[+0x243]` up, and with bit 0 set it
freezes the ambient on its floor and takes the ground grid off the screen
([battle-stage-camera.md](battle-stage-camera.md#near-colour-and-depth-cue)).
The decoder reads each arm's `sb <literal>,0x278(ctx)` (`StageByte`) and the
hook stores it on the arm's own timing, paced or not: it is state, not a
draw. Mystic Circle's arm 0 stores `3` (`0x801F6BA0`) and Horn's arm 0 `2`
(`0x801F6B54`), the values `cort_mystic_circle_mid_cast` and
`horn_summon_mid_cast` hold; without them both frames drew the arena where
retail's stage is black. Two exceptions:

- the modules whose tick ports store the byte themselves (`STAGE_BYTES_PORTED_BY_HAND`): the hook fires after the tick, behind a stager write the port orders after the arm's own (PROT 0923's stager stores `3` once its arm 0 has stored `0`);
- a store on a choreography branch the action does not take: PROT 0946's `2` at `0x801F6BF8` sits on arm 0's Big Wave branch (the per-seat word set), so Call Wave skips it (`cast_module_camera::stage_store_runs`).

Many bodies never clear the byte. The capture band's `0x71` exit does
(`sb zero,0x278(v0)` at `0x801E5238`, beside `ctx[+0x243]`), as the summon
band's `0x37` exit does (`0x801E4E98`); the engine clears its module copy at
both (`BattleActionHost::capture_band_exit` / `summon_band_exit`).

**The armed wash** only arms a flag the frame's drain clears, so an arm that
wants it held re-arms it every pass. The drain draws it subtractive (ABR `2`)
in the farthest bucket, under the whole scene: it darkens what the buffer
still holds from an earlier frame, and everything the frame draws lands on
top of it at full strength. It also stands in for the frame's clear: the same
bucket otherwise holds an opaque black rect, as Ozma's arm 25 does in a retail
ordering table where its arm 18 holds the `(64, 64, 64)` quad. So what the drain
leaves is the picture: the arms that arm it draw additive layers with no opaque
stage under them, and those layers build on each other from frame to frame. A
retail ordering table of Ozma's arm 16 rasterised on black matches a cleared
engine frame, dark teal with thin red rays, where the displayed frame is white:
the white is the same packets over the earlier frames. The first frame no arm arms
it clears, and arm 25's rays fade on black.

The engine reproduces this where its target outlives a frame, PSX rasterisation on
both hosts ([renderer-port](renderer-port.md#a-casts-frames-build-on-earlier-ones)):
`World::cast_armed_wash_prim` is the drain, drawn as a backdrop. A cleared
target gets no quad, since it could only darken the frame's own pixels:
composited that way, Horn's arm-9 wash (`0x202020` a pass) took that much off
every additive layer of the arm.

**An arm's first register can be the switch's.** A conditional branch's delay
slot runs on the way into the arm it selects, so a value the arm only finishes
can start there. Thunder Storm enters arm 4 through `bne v0,zero,0x801F7048`
with `lui a0,0x20` in its slot (`0x801F6AD4`), and the arm ORs `0x2020` into
`a0` (`0x801F7050`) before arming the wash at `0x801F70A0`: `0x202020`. The
decoder seeds an arm's walk with the slot of the one chain branch that targets
its entry. Read from the arm alone, the colour is unknown, the engine armed
nothing, and arm 4 drew each frame on a cleared target where retail's ribbons
and scatter build to white ([Thunder Storm](#prot-0957-thunder-storm)).

**Not fired.** The 17 fade sites the decoder does not place sit in spawn
stagers, routines the move VM's op `0x20` calls with an arm of its own rather
than off `ctx[+0x279]` (PROT 0906, 0909, 0912, 0916, 0923, 0927, 0929, 0948,
0959, 0963, 0966). PROT 0906's flash pair rides its record's own call,
and PROT 0912's blue fade and PROT 0929's arm-3 pair ride their stager ports ([spawn reports](#a-module-that-reports-its-spawns)). The streak ribbon's anchor is a trio the arm builds from a
seat or the camera plus a random spread, which the constant tracker does not
fold. The party CLUT reload on a status cure (`LoadImage` of a 240x1 row at
`y = 0x1E1 + seat` out of a RAM copy) has no source the data names. The
summon-creature directors pace every arm of PROT 0914..0934 the way retail
holds it, so the hook fires their sites as it fires the countdown modules'
(`ModuleProfile::director_body` counts as engine-paced).

### Spawn reports

<a id="a-module-that-reports-its-spawns"></a>

Seating every record on the stager's first tick puts late records on the
wrong clock. A director whose profile sets `stages_spawns` reports its
`FUN_80021B04` calls per arm (`ArmDirection::spawns`: the record, as a module
VA or a pointer word into PROT 0898's effect-prototype table, and the anchor),
and `World::summon_stager_tick` seats each on the pass its arm makes the call.
The parts drain their wait timers at retail's per-frame product
(`SummonScene::retail_wait_drain`).

PROT 0903 (Gimard):

| Arm | Calls | What |
|---:|---|---|
| 3 | `0x801F7820`, `0x801F7870`, `0x801F78C4` on the creature's plane pair at the floor | the arrival's fire rings |
| 6 | `0x801F7724`, `0x801F7794`, `0x801F7804` on the shot | the camera-relative fire tunnel |
| 8 | `*(0x801F63A8)` (PROT 0898 record `0x801F5B28`, library mesh `0x18`) on the creature, after a 16x1 `MoveImage` of the CLUT at `(0xD0, 0x1DC)` onto `(0xE0, 0x1DC)` | the breath |

Arm 3's `0x801F7820` is not recovered by the static spawn scan (its `lui` /
`addiu` pair is split across the arm), which is why the director names the
records. Further 0903 facts:

- Arm 3 makes its three calls after storing the creature's plane pair and
  facing and **before** `sh 0x200,0x36(s3)` (`0x801F6E48`), so the rings sit
  at the height the installer gave the seat, the caster's: the floor
  (`SpawnAnchor::CreatureBeforeHeight`). Seated under the floor with the
  creature they were hidden. They open flat (`0x801F7820`), rise into a wall
  (`0x801F7870`, height rate `-0x20`) and flare (`0x801F78C4`); the walls,
  seen from inside by the low arm-4 and arm-6 shots, are the orange tunnel
  of phases 5 and 6. The tunnel records of arm 6 are not yet alive then: a
  retail capture of the cast at 18 and 58 vsyncs into arm 6 holds only the
  rings.

- Nothing kills the tunnel; its three programs halt on their own (`0x09`
  waits, a `0x0D` depth-cue fade-out, then `0x08`). Arm 12 keeps the cast off
  the Done band: it drains the `scalar * 192` arm 11 added
  (`0x801F7628..0x801F7654`), then waits for a dead victim's render word
  `+0x04` to fade to zero or a living one to return to idle
  (`0x801F765C..0x801F768C`).
- Every pass of arm 12 frames the caster through the action SM's case 8
  (`jal 0x801D5854` with `a1 = 8` at `0x801F761C`), whose dead-target arm
  zeroes the yaw ladder `ctx[+0x6DA]`, and halves the victim's animation rate
  (`+0x21D = scalar >> 1` at `0x801F76D8`), slowing the knock-back clip and
  the fade the arm waits on. The dead-target yaw is
  `-target[+0x46] - ((ctx[+0x26D] << 9) - 0x100)`, the track coin's turn, so the
  arm's whole close-up stands `0x200` round from retail's when the coin falls
  the other way. The coin's only writer is `FUN_8004E13C` (`sb v0,0x26d(a0)`
  at `0x8004E2DC`, `rand() % 2`), which the clip commit `FUN_8004AD80` calls
  for an entry whose `+0x87` byte is set; the port draws it there, on the
  world stream (`BattleActionCtx::track_coin`).
- Arm 10 shows the victim again: `sw a0,0x4(s2)` at `0x801F7388` stores the
  neutral word `0x20080200` over the band's hide, and a non-zero word draws
  the body whatever its `+0x21C` (`0xFF` still). So the victim stands in the
  frame for the creature's walk-in while the caster stays hidden
  (`gimard_burning_attack`, arm 11: the victim's `+0x04 = 0x20080200`, the
  caster's `0`).
- The walk's puffs follow the emitter's law on both sides. Each new effect-pool
  child sits on an object of the pose the creature held one pass earlier, plus
  its jitter (`--pose-objects` beside `fxpool.csv`: mean residual within `5`
  units on every axis on both sides), and the decoded object table matches the
  port's `stream_pose` to the unit at every walk cursor. Which objects the
  `rand()` picks is what parts the two clouds.
- Late in arm 12 retail's creature holds its walk cursor (`180` in the
  recording) while the engine's loops on. The creature fades under
  `+0x21C = 2`, and the anim tick skips a body whose node colour word reads zero
  (`0x800474D4..0x800474E0`); the port's skip tests only the hide. The body is
  gone from the frame by then, so nothing on screen differs.
- Arm 11's last pass points the creature at seat `0` (`sb zero,0x1dd(s3)` at
  `0x801F75F0`), and from then on it stands. The anim tick steps a
  positive root speed only while `FUN_8004E2F0(slot, +0x1DD)` reads out of
  range (`0x80047D4C..0x80047D5C`), and the arm-11 poll stopped the creature
  inside the caster's reach as well as the victim's, so through arm 12 its
  walk clip loops in place (`z = -531` from arm 12's first pass to the band's
  end in the `party_basic_attack_vs_gobu_gobu` recording). The engine seats the
  creature past its eight-slot table, so that poll goes through the creature
  metric (`World::root_motion_range`); through the table's own metric it read
  out of range and the creature walked on out of the frame. Its walk starts on
  the pass the walk clip commits, on the clip's root motion alone: the arm-11
  creature stands at `z = -2196` after that pass on both sides.
- Arm 11 stamps the victim's burn presentation (`+0x04 = 0x3FF`,
  `+0x0C = 0x1000`, `+0x21C = 0`, `+0x21F = 1`) inside its targetable branch.
- `gimard_burning_attack` (arm 11) holds the two tunnel parts mid-program and
  `0x801F7804` (render mode `4`, wait `1360`) still allocated, and no breath
  node: the breath's program has halted and the list walk has killed it, so a
  port must stop drawing a halted part. `shiny_refactor_gimard_plus35` (arm 9,
  a patched-disc capture; the `shiny-seru` build rewrites the executable and
  PROT 0867 / 0898 / 0899, not PROT 0903) holds the breath at lane 25 weight `2048`, depth cue `0x340`, wait `584`,
  the values the engine's part reaches on the matching tick: a column of flame
  that fades in, grows through `vdf.dat` entries 25..27 and halts during arm
  10.
- The capture's puff cloud is the burning-body emitter's effect-`0x0B`
  sprites ([`battle-action.md`](battle-action.md)), each quad twice its pass-2
  size across ([`effect-vm.md`](effect-vm.md#pass-2---render)). Effect
  `0x0B`'s one `efect.dat` record is all zeros, so each puff sits where the
  emitter put it: the creature's live `+0x34..+0x38`, plus a decoded pose
  object turned by `+0x46`, plus `±(+0x58 >> 4)` of jitter. The decoded object
  table `ctx+0x6F4` matches the port's pose to a few units in both
  `gimard_burning_attack` and `gimard_summon_visible`.
- At frame step `3` retail's creature takes its first walk step one whole
  frame (3 vsyncs) before the yaw base starts to swing, so at a given yaw base
  it stands about 56 units further on than a port ticking once a vsync. Puffs
  live about 23 vsyncs, so the cloud trails the creature by that much.
- The same capture holds the creature (pool slot 7) red: `+0x21C = 3`,
  `+0x04 = 0x3FC`, `+0x0C = 0x1000`. The Gimard record's disc palette is grey;
  the red is the tint pass.

PROT 0907 reports its arms' calls too (`nighto_direct`, the table under
[PROT 0907](#prot-0907-nighto)): arms 4, 5, 10 and 11 build their points
from several seats and the band depth, so each pass hands the host the point
it built (`ArmDirection::arm_point`, `SpawnAnchor::ArmPoint`).

<a id="part-called-stager-arms"></a>

**Part-called stager arms.** A record's op `0x20` calls its module's stager
row, and the stager seats more records off the calling part
(`a0 = part + 0x14`, `a1 = part + 0x24`). The band queues each call with what
the stager reads off the part - position, rotation, `+0xB4` and op `0x20`'s
second operand (`cast_module_ticks::StagerCaller`) - and runs it as soon as the
frame's part tick ends (`World::tick_summon`), so the records it seats are born
on their caller's frame, as retail's are: the call runs inside the caller's
move-VM step and seats through `FUN_80050ED4` -> `FUN_80021B04`, whose own VM
run (`jal 0x80023070` at `0x80021DC0`) is the only step a new part takes that
frame. PROT 0964's opening shows it: the emitter `0x801F8FF0` opens on
`WAIT_SET 0`, so its seat run breaks and the same frame's part tick makes the
first call, and a capture logs the emitter, the two glows and the first four
rays on one vsync, the rays at level `0x1000` with their first fade step a
frame later. Queued for the module's next tick instead, every fan was born a
battle frame late. PROT 0909's calls step the phase and stay on the module's
tick. PROT 0907's and 0908's stagers only seat records
(`nighto_stager_spawns`, `zenoir_stager_spawns`, returning
`StagerSpawn`s); PROT 0909's also steps the phase
(`run_viguro_stager_calls`). An arm that writes into the part it seated
(`FUN_80021B04` returns it) writes after that part's seat run, so the record's
own first step cannot overwrite it (`SummonPartRuntime::seat_pokes`); one
that writes into a record's bytes before seating it writes into the seated
copy.

PROT 0909, 0911, 0912 and 0913 close like 0903: each hit arm re-arms its
countdown (`scalar << 7`, `scalar << 8` for Orb, plus a `scalar << 5` second
hold in Freed's arm `0x12`) and the settle arm drains it before its row or
victim poll, so the Done band opens 128 to 256 vsyncs after the hit. PROT 0910
paces its slashes and settle on its own two timers.

PROT 0905 (Vera) anchors on points the arm builds on its stack
(`cast_module_camera::spawn_anchor_point`):

| Arm | Calls | Anchor |
|---:|---|---|
| 0 | `0x801F81E4`, `0x801F823C`, `0x801F8294`, `0x801F82FC` | the framed point (the shot focus negated back) at `y = -0x280`, yaw zeroed (`0x801F6BF4..0x801F6C7C`); the fourth rolled `0x200` |
| 4 | `0x801F8364`, `0x801F83CC`, `0x801F8434` | the target plus `trunc(sin / 32)` / `trunc(cos / 32)` of its heading, `y = -0x1C2` (`0x801F707C..0x801F7144`) |
| 5 | `0x801F8494`, `0x801F8500` | the creature it has just seated plus `trunc(sin / 24)` / `trunc(cos / 24)` of the target's heading, `y = -0x1C2` (`0x801F7340..0x801F7420`) |
| 8 | `0x801F85D4`, `0x801F862C` | the creature (`0x801F7A48` / `7A60`) |
| 9 | `0x801F868C`, `0x801F86EC`, `0x801F8730`, `0x801F8774`, `0x801F87D4` | the target (`0x801F7B34..0x801F7B94`) |

`vera_summon_mid_cast` holds arm 0's four records and nothing else, at
`(-365, -418, -810)`: dropped `+0x3E = 3 << 3` a step by the part tick's
motion block from `y = -0x280` over the target's raised hand. The first two
are the glow discs (shape `0`, 28 columns), the last two one four-point star
(shape `2`, four columns, op `0x13` mode `0x10`) at two brightnesses. The
four calls share one angle trio on the stack, and the fourth call's delay
slot stores `0x200` over its `z` (`li v0,0x200` / `sh v0,0x24(sp)` at
`0x801F6C78..0x801F6C80`): the dim star is rolled an eighth of a turn, its
rays fall between the bright one's, and the flash reads as an eight-point
star (`SpawnAnchor::ShotPoint`'s `roll`). A part seated
this way holds a real `+0x14..+0x18`, so it moves by the motion block's
velocity integration. One record is outside the per-arm form: `0x801F8568`,
the spark the module's stager seats eight at a time
([below](#module-stagers-and-spawn-reports)).

Arm 5's two glows (`0x801F8494`, `0x801F8500`) arm op `0x11` with `0x10`,
so their `+0x7A` grows from the seat and they draw through the shatter
renderer: the yellow shards of arm 8, not a growing disc
([`renderer.md`](renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)).

### Module stagers and spawn reports

<a id="module-stagers-and-spawn-reports"></a>

PROT 0905, 0910, 0911 and 0913 report their spawn calls per arm
(`ModuleProfile::stages_spawns`; the body-paced directors make a pass's calls
on the pass, [above](#body-paced-directors)), and the op-`0x20` calls their parts make
reach each module's stager through `gp[+0x714]`: the kernels are
`cast_module_ticks::{vera,swordie,orb,nova}_stager_spawns`, run with the
other part-called stagers by `World::run_part_stager_calls`. Anchors are `SpawnAnchor` variants; a call's own scale
(`a3`) lands at `+0x72` through `SummonScene::push_parts_scaled`, and a
stager's stores into a part it has just seated wait for the seater's first
move-VM run (`SummonPartRuntime::seat_pokes`).

| Module | Arm | Calls | Anchor |
|---|---:|---|---|
| 0910 | 5 | `0x801F8A80`; `0x801F8B44` + `0x801F8B8C` per hand | the creature's frame: `/ 64` back; hands `/ 12` back, `/ 40` across, at `y = -0xE0`, the ray emitter `/ 32` further at `-0x118`, turned `0x400` (`0x801F71FC..0x801F7628`) |
| 0910 | 8 | `0x801F8CB8` | the creature (`0x801F7898`) |
| 0911 | 2 | `0x801F804C`, `0x801F8098`, `0x801F80E4`, `0x801F8130` | the caster at `y = -0x3E8` (`0x801F6C14..0x801F6CB8`) |
| 0911 | 5 | `0x801F81DC`, `0x801F823C`, `0x801F8288`, `0x801F82D4` | the creature lifted `0x140` (`0x801F76B4..0x801F774C`) |
| 0911 | 9 | `0x801F8380`, `0x801F83E4`, `0x801F8430`, `0x801F847C`; `0x801F84E4` per live member | the healed group's centre at the extent's scale, turned to the creature plus `0x800`; each party seat (`0x801F795C..0x801F7A40`) |
| 0913 | 2 | `0x801F889C`, `0x801F89AC` | the caster, unturned (`0x801F6D2C..0x801F6D54`) |
| 0913 | 8 | `0x801F89FC`; per side `0x801F8A44` and two of `0x801F8A8C` / `0x801F8B04`; `0x801F8B7C`, `0x801F8BDC`, `0x801F8C60`, `0x801F8CE4`, `0x801F8D68` | the creature's frame: `/ 26` back at `y = -0x258`; each side `/ 12` back and `/ 11` across at `y = -0x280`, the pair's roll stepped `-+0x80` then `-+0x100` further; the last five on the creature itself (`0x801F7310..0x801F773C`) |
| 0913 | 10 | `0x801F87F0`, `0x801F8790` | the creature, turned `0x400` / not (`0x801F7824..0x801F787C`) |
| 0913 | 13 | `0x801F8E28`; sixteen `0x801F8DC0` | the victim at the depth `ctx[+0x6D0]`; ring `i` at `y = -0x40 i`, a random yaw, scale `(\|cos(0x380 + 16 i)\| + 0x800) * d >> 12` (`0x801F7B74..0x801F7C5C`) |
| 0913 | 18 | `0x801F8EDC`, `0x801F8F34`, `0x801F8F80` | the victim at depth scale (`0x801F81FC..0x801F8264`) |
| 0913 | `0x13` | `0x801F9020`, `0x801F90DC` | the landed victim at depth scale (`0x801F8390..0x801F83D4`) |

The stagers:

| Stager | Arm: what it seats on the calling part |
|---|---|
| 0905 `FUN_801F8078` | 0: lifts the caller (arm 5's first glow) to `y = -0x1F4`, then eight sparks `0x801F8568`, each given a roll rate, radii and roll off four `rand()` draws; 1: `0x801F862C` |
| 0910 `FUN_801F89D4` | 0..4: `0x801F8A9C`, `0x801F8AF0` (the ground ring), `0x801F8BEC`, `0x801F8C34` (the hand rays), `0x801F8D0C` |
| 0911 `FUN_801F7FE8` | 0: `0x801F832C`; 1: `0x801F8498` at the caller's `+0x72` |
| 0913 `FUN_801F864C` | 0: six `0x801F8850` rays fanned `0x2AA` apart with radii, heights and wait stored after the seat; 1: `0x801F8914` + `0x801F8960` (the vortex); 3 / 4 / 5: `0x801F8E88` / `0x801F8FCC` / `0x801F9088` at the caller's scale |

Module writes into the parts it keeps handles on, and into the victim:

- PROT 0911 arm 2's pass seats the opening's star swarm: sixteen `0x801F8190` billboards through `FUN_80050ED4`, two a loop pass (`0x801F6CDC..0x801F7070`). Five `rand()` draws give a star's offset (`y = -(r % 511)`, `x = r % 511 + 0x100` negated on an odd draw, `z = r % 255 + 0x300`) and its mirror's (`-x`, `y = -0x200 - r % 511`), each turned round the caster by its facing. While arm 3 holds, each star sits `k / 128` of the way from its offset height to `y = -0x3E8` and its plane offset shrinks by `(0x80 - k) / 128`, with `k = 0x80 - countdown / scalar` (`0x801F7140..0x801F73D0`): the swarm closes on the flash point as the countdown runs out. Port: `orb_stager::{orb_star_pair, orb_star_place}`, seated with the arm's other calls on arm 3's first tick.
- PROT 0911 arms 3 and 9 flush the part pool on their pass (`jal 0x80050E74` at `0x801F70A8` and `0x801F77D0`): every part seated through `FUN_80050ED4` gets its halt bit. Arm 3's reaches only the stars; arm 9's takes arm 5's four and the stager's arm-`0` records before arm 9's own calls, and a retail capture of the cast holds them halted at the start of arm 10. Port: `World::orb_arm_writes`, by record tag.
- PROT 0911 arm 9's pass also raises the roster panels (`FUN_801D8DE8(6, 0)` and `(0x4E + i, 0)`, then `ctx[+0x18] = 6`, `0x801F7E64..0x801F7ED4`): the party's status window the heal counts up in, which takes the readout bar's seat ([battle-hud.md](battle-hud.md#the-party-status-readout)). It stores `+0x78 = 0x800` into both backdrop records (`0x801F7848..0x801F7860`), lights each occupied party seat with `+0x04 = 0x20080200` as it un-hides it, and hides the creature by flag and colour word together (`sb 0xff,0x21c` / `sw zero,0x4` at `0x801F78BC..0x801F78CC`).
- PROT 0911 arm 5's pass steps and lifts the creature in the pass that cuts to it (`0x801F75E4..0x801F7634`). The port holds the seat (`CastFxState::orb_defer_seat`) until the body-paced director's call behind the body lands it ahead of the cut, or the next tick's camera feed where that call makes none; otherwise one frame shows the old shot with the creature lifted out of it.
- PROT 0910's slash routine `FUN_801F81DC` seats the blade `0x801F8C7C` on every call that leaves its slash travelling (`0x801F883C`), so each slash draws a trail of blades. Arm 8's pass stores the origin `0x801F8D90`: the creature's plane pair `trunc(sin f / 12)` / `trunc(cos f / 12)` along its heading.
- A PROT 0910 blade sits at `origin + (sin h, cos h) * W / speed >> 7` with `h` the heading from the victim to the origin turned half round and `W` the slash's progress; it bows `sin u >> 15` (slashes 0 / 1, either side) or `>> 16` (2 / 3, which also rise `sin u / 16`) across the line, `u = (W << 5) / speed`, yawed `h - 0x400 -+ cos u / 8` (`/ 16` for the inner pair) (`0x801F829C..0x801F8840`).
- Retail calls PROT 0910's slash routine once a pass at frame step 4 (the oracle's capture), fifteen blades a slash; the engine seats one on each call that brings the progress to a multiple of `4 * speed`. Port: `seru_magic_ticks::{swordie_blade_origin, swordie_blade_pose}`, `World::swordie_blades`.
- PROT 0910's hit spark is not the module's: it is the effect script of the reaction clip the slash stages (`+0x1EF` / `+0x1F0`, `+0x1F1` on the fourth, [`battle.md`](battle.md#monster-init-fun_80054cb0)) with the `+0x1DC` commit bit. The engine's view of a combatant reads those slots off `World::battle_reaction_map`, and a staged entry among them commits on the reaction channel (`World::commit_battle_reaction_entry`, from `write_cast_actor_state`), where its tag ladder, effect script and death arm run as on a melee hit; any other staged byte (a caster's own clip) stays on the action channel.
- PROT 0913 arm `0x0D`'s pass carries the two cloud banks onto the victim's plane pair and turns them by the victim's heading less the creature's. Arm `0x10` lifts the victim to `-sin(W) * d >> 14`, turns it by `sin(W) / 2` a frame, jitters each whirlwind ring `rand() % 63 - 0x20` round it, and on its pass halts the rings. Arm `0x13` brings it down along `-sin(W) * d >> 12`, turning `0x600` a frame with arm 18's parts riding on it, and stands it on the floor facing the creature. Port: `World::nova_victim_motion`; the director reads the victim's live heading.
- PROT 0913's arm 3 stages the creature's clip `1` with no stage bit (`sb v0,0x1da(s8)` at `0x801F6EC8`), so the 113-frame emergence clip `0` the seat installer hung on the node plays out first: retail RAM through arms 3..7 holds `+0x1D9 = 0`, `+0x1DA = 1` and the installer's rate `2`. The creature climbs out of the vortex on clip `0` (its green column is part of the climb) and lands at frame `0x62`, where the clip's effect script fires code `0x81`: the dust and the floor ring ([`battle-action.md`](battle-action.md#the-per-action-effect-script-fun_801dea50)). Arm 9's stage-bit store of clip `2` is the next commit. Port: PROT 0913 in `module_creature::CLIP_GATED_MODULES`; the seat installs clip `0`'s effect script (`World::seat_summon_actor`).

Each module ends its line with `FUN_800319A8(0)` (`ModuleCaption::Cleared`):
0903 as arm 11's hit lands (`0x801F74C8`), 0905 on arm 10's pass
(`0x801F802C`), 0907 on arm 13's, where the fork opens the result line (`0x801F7DF0`), 0910 on its settle arm's (`0x801F7BC4`), 0911 on arm 9's
(`0x801F7ED0`), 0913 as arm `0x13`'s hit lands (`0x801F8460`). PROT 0905 also
puts up the spell name in arm 5 (`0x801F727C`) and the attack name in arm 8
(`0x801F79EC`).

PROT 0906 (Gizam) reports its calls from its director (`gizam_direct`), on
the pass of the arm that makes them:

| Arm | Calls | What |
|---:|---|---|
| 4 | `0x801F79E4`, `0x801F7AB8`, `0x801F7B80` on the creature's plane pair at `y = 0` | the ground disc, the water pillar, the phase-5 timing record |
| 7 | `0x801F7EBC` on the creature | the splash timer |
| 12 | `0x801F7C44` on the arm's shot trios, `0x801F7DB4` on the creature | the bubble timer, the light at its centre |

The arm-4 seat reads the creature where the installer leaves it, on the
caster, before the host has bound its mesh. Three of the records drive the
module's stager `0x801F7740` through op `0x20` (`World::run_part_stager_calls`, `gizam_stager_spawns`):
`0x801F7C44` calls stager arm 3 with each of the six eye-space points of
`0x801F7FA4` in turn, eight passes over, and the arm seats a camera-locked
bubble sprite `0x801F7C8C` on the point with `x += rand() % 129 - 0x40`,
`y += rand() % 65 - 0x20`; `0x801F7EBC` calls arm 5 twelve times
(`0x801F7E68` on the creature's `+0x3C`) and arm 6 once (`0x801F7F44` on
the calling part). Record `0x801F7B80`'s calls with arms 0..2 run on the
module's tick behind the part that made them ([PROT 0906](#prot-0906-gizam));
the director's phase-5 clock stands in where no record runs. Retail's pillar
program runs about a third slower than its wait words in the capture (the
flash 259 vsyncs into the hole against the program's 191 frames), the frame
step held while heavy frames run long.

PROT 0912 (Freed) seats its records on its tick body's own passes
(`World::freed_body_effects`, `cast_module_camera::freed_arm_spawns`):

| Arm | Calls | What |
|---:|---|---|
| 2 | three glows at `y = -0x200` and a ring at `y = 0x200` on the creature, then the crystal triple `0x801F852C` / `85A4` / `861C` at each corner `(±0x200, 0x200, ±0x200)` off it | the four ice crystals |
| 4 | `0x801F8960`, six `0x801F883C` and eight `0x801F889C` at `y = -0x200` on the creature, each on its own pitch / roll | the star the crystals burst into |
| 12 | eight records at `(x + 0x50, -0x200, z - 0x20)` off the creature | the strike's frost |
| 14 | ten records on the stage origin, yaw `0x800`, three at the origin and seven `0x800` above it | the ice field and its shatter |

Arm 2's twelve crystal handles go to `0x801F92B0`. On each held pass arm 4
steps the turn word `0x801F92AC` by `-(rate * speed << 3)` and moves corner
`k` to angle `turn + 0x200 + 0x400 k` at radius `((181 * countdown) >> 4) /
scalar` off the creature (`0x801F7184..0x801F730C`), the first handle's
`+0x14` / `+0x18` written and its trio copied over the other two; on its pass
it kills all twelve (`ori 0x8`, `0x801F7158..0x801F7174`). Arm 7 hands the
creature deformation row 1 (`+0x6D = 1`, row `(0, 0, 0, -0x400)`, flags
`0xC`, `0x801F7500..0x801F7528`) beside its `+0x1BA`, and lights it
`+0x04 = 0x3FFFFFFF`; arm `0x0F` restores the living row's `0x20080200`
and arm `0x10` freezes it at `0x3FF00000`. Both arms also raise `+0x21C` to
`0xFF` and store `+0x0C = 0x1000`, the tint blend that pushes the body fully
onto those lanes: the creature re-forms white and the monsters stand dark
blue inside the ice. The `0xFF` hides nothing on its own (the band's hide is
the zero `+0x04` beside it), so the hosts gate on the pair
(`World::battle_body_hidden`) and the band writes the module's `+0x0C` to the
actor's tint blend. Row 1's sweep front climbs from the floor as arms 8 and 9
drain `+0x1BA`, each centroid measured along view Y at the battle world scale
([renderer.md](renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)), so the body assembles from
its feet up over the two arms. The stager `0x801F835C`
(`World::run_part_stager_calls`, `freed_stager_spawns`) seats eight `0x801F88FC` shards on its arm
3, shard `k` then stored `+0x54 = k`, `+0x84 = trunc(((rand & 0xFF) -
0x80) / 4)`, `+0xBA = -0x80`, `+0xB4 = rand % 31 + 0x20`, `+0xB6 = rand %
255 + 0x300`, `+0x28 = 0x200 k + (rand & 0x7F)` after the seater's own VM
run (`SummonPartRuntime::seat_pokes`); arms 4 and 5 seat `0x801F8CF4` /
`0x801F8DC8` on the calling part and arm 6 spawns the `(0x80, 0x80, 0xFF)`
fade over `0x40` frames.

### Staged records end with their action

<a id="staged-records-end-with-their-action"></a>

In retail the tick body spawns records phase by phase and also halts the
long-lived ones. The engine's scene has no such owner, and roughly half of the
band's modules carry at least one record that never halts on its own (an
emitter loop or a held glow: PROT 0905, 0917, 0918, the run 0927..0934, and
most of 0938..0966). Two retail facts bound a record's life: the band leaves
`0x70` only on the tick's zero return (`0x801E50C8`), and a record's bytecode
lives in the slot-B image, which the next cast re-pages. `World::step_battle`
therefore retires the staged scene when the action SM opens the next action
(state `0x00`), which keeps every finite record's tail and cuts only the
loops. The bound is an `inference`; the module's own halt sites are not
captured. Everything else in the battle's effect state comes down with the
actor-pool reset at the mode switch
([`effect-vm.md`](effect-vm.md#battle-effects-die-with-the-battle)).

## Cast speed controls

A port enhancement with no retail counterpart: during a module cast, `Cross`
doubles its speed and `Triangle` skips it: to just ahead of its hit, and once
the result has been read, on to the next turn
(`OptionsState::cast_speed_controls`, default on, off under `pin_retail`).

**Same ticks, shown differently.** A doubled display step runs two sim ticks;
a skip runs ticks undrawn, under a dip to black, as many a frame as the host's
clock allows. No tick is left out and no state is jumped, so the `rand()`
order, damage, MP, spell experience, statuses and falls are the watched
cast's. The controller (`engine-battle-loop::cast_pace::CastPace`) is session
state that reads the world (`World::cast_pace_view`) and never writes to it.
A pad recording is keyed on sim ticks, so it replays to the same state at any
pace. Waits the drive model paces (`battle_cd_drive`) count ticks too, so a
skip cannot hang on a clip.

**Where a skip lands** is an arm of the module phase `ctx+0x279` and the
vsyncs run in it (`engine-cast::cast_skip_point`), about 72 vsyncs ahead of
the hit arm's damage store. The arms that lead into a hit count their own word
down, so the point holds whoever casts and however long the walk-in ahead of
it was.

| Case | Landing |
|---|---|
| One hit, a heal, a status | ahead of it |
| Several hits | ahead of the last, or of the first of a closing flurry |
| Jedo (PROT 0931) | ahead of the body's shatter, which leads the HP store |
| A seat falls during the skip | at once, on the blow; a capture-class module, which goes on striking, then lands as usual |
| The point never comes | after `SKIP_MAX_TICKS` undrawn ticks |

**Past the landing** the hit, its numerals and a fall play at their own speed,
until the last of them has stood for a fixed time. Then the rest of the cast
goes undrawn behind a second dip, and the picture comes back on the turn after
it, or earlier for anything new to see.

| Last thing to come up | Ticks shown after it |
|---|---|
| A hit, a heal, a verdict with no number | 80 |
| A fall | 95 |
| A line of text (a magic level, "No effect.", a status) | 95, then its timer runs at six ticks a step |
| A hit whose total the module keeps back (Blazing Slash) | 40, then 80 from where the total comes up |
| Aluru's victim (PROT 0916), which its beam covers | 40 after the blow, then 80 from where the body drops into view |

A summon stores its HP at the cast's fold, behind the numerals, so the wait
starts there; a capture-class module stores each hit as it lands. Jedo's
bodies burst 256 vsyncs ahead of the HP store with only shards and white
between, so the burst stands for the result. A second `Triangle` once the
result is up ends the reading at once; pressed ahead of the hit it does
nothing, so a double tap cannot pass the hit over. A party wipe takes the cast
off the controls as the fight's end sequence starts, so its defeat line is
shown in full.

**What is covered.** The player ids `0x81..=0xA0` and the capture-class
specials. A special whose hit follows its opening within about two seconds
takes the doubling only. Fatal Decision (`0x5F`) and Death Game (`0x76`) read
the pad and take neither. A monster's magic-band cast, which pages no module,
is short and is left alone. Retail reads no button in the covered states, but
the closing states `0x50` / `0x51` cut the message that is up on any press or
on a button held for 32 vsyncs. A press the controls take is therefore hidden
from the world until the button is let go (`CastPace::swallowed`), and any
other press there is the fight's own.

**Sound.** Undrawn ticks start no effect and no voice line
(`AudioDirector::begin_undrawn`); releases, bank residency and the duck ramp
run on, and the score's sequencer is clocked by the mix and keeps its tempo. A
doubled cast's line plays at its own speed and fades once the cast is over.

`crates/web-play/tests/cast_pace_page.rs` runs every covered cast watched,
doubled, skipped and skipped with every further press it would take, off one
seed, on victims that stand and victims that fall, and compares the fight, the camera, the
battle VRAM and the audio levels on one tick past its end;
`crates/engine-shell/tests/cast_pace_native.rs` is the native window's half.
`LEGAIA_DIAG_CAST_PACE=1` gives a `--screenshot` run the controls, for filming
them off a `--pad-script`.

## Measured arm timing

<a id="frame-gating-measured"></a>
<a id="measured-arm-timing"></a>

How long each arm holds is a live measurement. Its unit is **module ticks**
(one per entry into the body), not VSyncs: the battle SM does not advance once
per VSync, so a VSync dwell carries host timing. All figures here are
`capture`, N = 1 driven cast per row unless stated.

### Method

`scripts/pcsx-redux/autorun_w3a_cast_oracle.lua` resumes a pre-cast battle
state and rewrites the acting party seat's queued action:
`actor[+0x1DE] = 2` (Magic), `+0x1DF = <action id>`, `+0x1DD = <target seat>`.
Retail then pages the module through the loader-B tracker `0x8007BC4C` and
runs its own tick. Constraints on the rewrite:

- **At `ctx[7] == 0x0A`**, past the command-flow SM's (`ctx[+0x06]`) confirm
  arm `0x6E`, which parks forever on a Magic action the caster has not
  learned, and before state `0x0C` reads the category
  ([`battle-action.md`](battle-action.md)).
- **Only into the acting seat** `ctx[+0x13]`; a monster commonly acts first.
- **Live and displayed HP together.** `+0x172` is the displayed HP the HUD
  ramps towards, and the `0x51` exit gate `FUN_801E7250` holds the action band
  while a party target's `+0x14C` differs from it.

The body's entry is found by arming five consecutive prologue VAs
(`0x801F69D8`, `E8`, `EC`, `F0`, `F4`): a tick trips every armed VA at or
after the real entry, so the lowest VA that fires is the entry.

Capture-class bodies need an enemy caster.
`scripts/pcsx-redux/autorun_capture_arm_gating.lua` converts the monster
seat's already-rolled action on a pre-turn state the same way. An exec
breakpoint on `FUN_801F2160` is one hit per module tick, and the phase byte
read there is the arm about to run. In every run that ticked, exactly one of
the twelve armed body VAs was entered once per dispatcher hit, and it agrees
with the [trampoline map](#capture-class-trampolines) in all twelve cases. The
reducer `scripts/pcsx-redux/analyze_capture_arm_gating.py` sums per-tick
steps.

### Player-Seru walks

From `party_basic_attack_vs_gobu_gobu` (one party seat, one monster seat,
scripted-fight flag `ctx[+0x287] = 0`), frame step `4`. An arm absent from a
row was never entered.

| PROT | Arm dwell, phase `0` upward |
|---|---|
| 0903 Gimard | 1, 1, 64, 1, 9, 8, 99, 1, 15, 8, 24, 16, 87, then `0xFF` |
| 0904 Theeder | 1, 1, 119, 1, 6, 14, 54, 47, 1, 31, 1, 20, 16, 15, 24, then `0xFF` |
| 0905 Vera | 1, 1, 32, 2, 10, 15, **jump to 8**, 45, 28, 38, then `0xFF` |
| 0907 Nighto | 1, 1, 1, 118, 1, 34, 29, 15, 53, 1, 51, 33, 1, 41, **jump to 15**, 18, then `0xFF` |
| 0908 Zenoir | 1, 1, 1, 118, 1, 32, 41, 56, 3, 1, 14, 14, 60, then `0xFF` |
| 0910 Swordie | 1, 1, 4, 8, 17, 46, 1, 65, 1, 25, 53, then `0xFF` |
| 0911 Orb | 1, 1, 4, 32, 25, 54, **jump to 9**, 76, 66, then `0xFF` |

These are retail **passes**. The engine runs a body once a vsync, so a ported
countdown advances by the speed scalar alone a tick and lasts four times as
many ticks (PROT 0910's arm 7 is `256` engine ticks, `65` passes). PROT 0911's
jump is the `sb s7,0x279` at `0x801F7780`.

PROT 0907 run again against a scripted boss (three party seats,
`ctx[+0x287] = 4`) holds arms `0`, `1`, `4`, `7`, `9`, `11`, `12` and `13` for
the same `1, 1, 1, 15, 1, 33, 1, 41` ticks and moves every other arm: `2` from
1 to 5, `3` from 118 to 65, `5` from 34 to 30, `6` from 29 to 22, `8` from 53
to 41, `10` from 51 to 39, `15` from 18 to 28. Arms that reproduce are the
module's own countdowns; arms that move wait on the scene (a travel distance
or a clip length).

### Capture-class walks

<a id="the-fourteen-measured"></a>
<a id="capture-class-walks"></a>

| PROT | Action | Body entered | Arms walked | Dwell, ticks per arm |
|---|---|---|---|---|
| 940 | `0xAC` | `0x801F7240` | `0..7` | 1, 30, 64, 16, 16, 48, 18, 27 |
| 940 | `0x50` | `0x801F78B8` | `0..3`, `0xFF` | 1, 3, 64, 19, 1 |
| 940 | `0xAE` | `0x801F78B8` | `0..3`, `0xFF` | 1, 4, 64, 16, 1 |
| 941 | `0x51` | `0x801F730C` | `0..3`, `0xFF` | 1, 21, 16, 32, 1 |
| 941 | `0xB9` | `0x801F6A04` | `0..4` | 1, 65, 32, 64, 25 |
| 943 | `0x40` | `0x801F6EF4` | `0..4` | 1, 9, 40, 8, 32 (Che Delilas' turn) |
| 943 | `0xB5` | `0x801F6A04` | `0..4` | 1, 65, 32, 64, 32 |
| 944 | `0x37` | `0x801F6A04` | `0..5` | 1, 33, 32, 32, 64, 82 |
| 944 | `0x53` | `0x801F7470` | `0..4` | 1, 9, 40, 8, 32 (Che Delilas' turn) |
| 950 | `0x5A` | `0x801F79F8` | `0..4` | 1, 13, 1, 32, 13 |
| 950 | `0xAB` | `0x801F6A24` | `0..6` of 14 | 1, 65, 21, 64, 8, 40, 15+ |
| 956 | `0x71` | `0x801F7298` | `0..3`, `0xFF` | 1, 33, 32, 32, 1 |
| 962 | `0xA2` | `0x801F7AE4` | `0..3` | 1, 21, 1, 1862+ |
| 962 | `0xA3` | `0x801F74A0` | `0..4` | 1, 21, 1, 42, 684+ |
| 962 | `0xA4` | `0x801F6D54` | `0..4`, `0xFF` | 1, 21, 1, 18, 42, 1 |

A `+` marks a floor: the arm was still running when the capture window closed.
Twelve rows come from `party_basic_attack_vs_gobu_gobu`; the two Curse rows
from `nivora_duel_pre_megaton_press` (Gala against Che Delilas, one seat
each).

- PROT 0941's `0x51` shows the countdown rule plainly: arm `2` seeds `0x100`
  and arm `3` seeds `0x200`, both drain `16` per tick, and the arms run `16`
  and `32` ticks.
- PROT 0943's `0xB5` draws `4` per tick (the bare step byte read `4`); PROT
  0940's `0x50` draws `8` on arm `2` (the byte doubled).
- `0xAB`, driven twice with capture windows of 300 and 600 seconds, returned
  the same `1, 65, 21, 64, 8, 40` for arms `0..5` and parked in arm `6` both
  times.
- PROT 0962's `0x801F89AC` holds a constant `1024` across all three of its
  bodies' walks, and PROT 0950's `0x801F86B0` goes negative (`0xFFFFFF80`)
  inside `0x5A`'s last arm, so neither word is the gate for those arms. PROT
  0962's `0xA2` and `0xA3` sit in their last listed arm for hundreds of ticks:
  an exit gate the fight does not satisfy.

**PROT 0959 (Megaton Press, `0x7A`)**, a real retail cast from the Nivora duel
re-queued in place: arms from phase `0` run 1, 3, 16, 32, 16, 22, 30, 22, 2,
56, 32, 24, 24, 8, 16, 29, the last still running when the window closed, so
`15` is a floor. `ctx[+0x6D8]` holds `20` at every one of the 333 tick
entries.

**PROT 0950 `0xAB` at arm 6.** The arm's tail is the ordinary countdown
expiry: `lw` the countdown `0x801F86B0`, subtract the step product, `bgtz`
back to the return, and on fall-through reseed it (`stepA << 5`) and bump
`ctx[+0x279]` through the shared tail at `0x801F7928`. The capture's last tick
leaves the countdown at `48` against a step of `32`, two ticks from advancing;
the run ends on an emulator-reported unmapped 8-bit read. The matching shape
is arm **10**, which materialises the actor pointer table
(`addiu s2, v0, -0x6c90`) and walks it with `lw ($s2)` / `addiu s2, s2, 4`: a
sweep whose bound is the seat count, over a table a forced cast on a
one-monster fight does not fill (`inference`). Each arm's fall-through reseeds
a per-arm multiple of the step byte (`<< 8` at arm 0, `<< 6` at arms 1, 5 and
8..12, `<< 5` at arms 3 and 6, `* 24` at arm 7, `* 160` at arm 4), and
several arms subtract a multiple of the product, so one law predicts arm 6's
16 ticks and misses arm 1's 65 by a factor of two.

<a id="clip-index-overrun"></a>
<a id="the-two-curse-arms-fault-on-a-caster-with-too-few-spell-entries"></a>

**Clip-index overrun on a forced Curse.** Driving PROT 0943's `0x40` or 0944's
`0x53` from the Gobu Gobu fight pages the module (loader-B tracker `48` and
`49`) and enters the body once (`0x801F6EF4` ticks, arm `0` runs), then
produces 57 unmapped reads, all in SCUS: the anim commit `FUN_8004AD80`
(`pc 0x8004AF24`), the actor tick and the keyframe decoders (`FUN_80047430`,
`FUN_80048A08`, `FUN_800495C8`), dereferencing `0x626F4720` (first reported
read `0x626F4797`). Arm `0` stages clip `0x0B`, and the anim commit resolves a
staged clip by indexing the monster record's spell-entry offset array:
`lw v0, 0x4C(block + clip*4)` at `0x8004AF08..0x8004AF18`, then
`lbu 0x77(v0)`. Gobu Gobu's record has ten entries (`+0x4C..+0x74`), so index
`0x0B` reads word `+0x78`, the name text `" Gob"` = `0x626F4720`. The modules'
other ids (`0xB5`, `0x37`) stage clips inside the ten. The emulator's
`UnknownMemoryRead` hook (`LEGAIA_TRAP_UNMAPPED=1`) names the instruction;
under `-debugger` the read pauses with no PC.

Twenty-seven records carry twelve or more entries. Forced on Che Delilas'
turn (twelve entries), `0x40` enters `0x801F6EF4` and `0x53` enters
`0x801F7470`; each walks arms `0..4` in `1, 9, 40, 8, 32` ticks with zero
unmapped accesses, and the battle phase runs `0x51 -> 0x5A -> 0xFF`. Both
bodies seed the same countdown (`0x100`, `0x500`, `0x100`, `0x400` against a
step of 32).

## Provenance

- Disassembly of the PROT 958 / 959 / 960 images; the anim commit mirror
  `see ghidra/scripts/funcs/8004ad80.txt`.
- The entry tables and image partition: disassembly of the 0898 image
  (`FUN_801F1ED4` at file `+0x236BC`, the tables at `0x801CF4EC`, `0x801CF56C`
  and `0x801F6734`) plus per-image dumps of the slot-B modules taken with
  `ghidra/scripts/dump/dump_static_overlay.py` against one Ghidra program per PROT
  entry (`see ghidra/scripts/funcs/overlay_summon_ozma_0934_801f6a40.txt` and
  its siblings), and `see ghidra/scripts/funcs/80023070.txt` for the
  opcode-`0x20` call site.
- Natural-cast playouts captured per frame under PCSX-Redux
  (`autorun_delilas_enemy_cast_watch.lua`) pin the staging walks, the loop
  counter and the phase-5 confirm gate.
- Patcher mirror: `legaia_delilas_party::delilas_cast` (expect-verified word edits
  against these images); staged player rows
  `legaia_party_swap::cast_stage`.

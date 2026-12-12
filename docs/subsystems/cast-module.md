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

A module image is a run of `addiu sp`-framed functions at the slot-B base; the layout recovered from the bytes is on the anatomy page.

- [Cast modules: image anatomy, the phase machine and the tick ABI](cast-module/anatomy.md) - how a module image is laid out, the `ctx+0x279` phase machine and what a tick is handed.

## The module phase machine (`ctx + 0x279`)

A tick body dispatches on its own phase byte at battle-ctx `+0x279`.

- [Cast modules: image anatomy, the phase machine and the tick ABI](cast-module/anatomy.md) - how a module image is laid out, the `ctx+0x279` phase machine and what a tick is handed.

## Tick ABI: caster, victim, staging

What a tick reads: the battle context, the caster and victim seats, and the staging words.

- [Cast modules: image anatomy, the phase machine and the tick ABI](cast-module/anatomy.md) - how a module image is laid out, the `ctx+0x279` phase machine and what a tick is handed.

## Damage

Each hit is one roll-wrapper call with a baked per-hit power in `a0`, then an apply against the victim's HP.

- [Cast modules: damage](cast-module/damage.md) - baked per-hit powers, the clamp shapes, row sweeps and the hit tint.
- [Cast modules: hit draws, owners and stat writers](cast-module/damage-draws.md) - the draws a recording names, staged caster clips, one owner per hit, stat-block writers and cure tiers.

## Routine catalogue

Every routine in the band is one of the two PROT 0898 names per module (tick, stager) or a body they reach.

- [Cast modules: routine catalogue](cast-module/routine-catalogue.md) - every routine in the band by kind: stagers and the tick bodies with full ports.
- [Cast modules: trampoline-arm and phase-chain bodies](cast-module/routine-catalogue-bodies.md) - the fourteen trampoline-arm bodies and fourteen phase-chain bodies.

## Module notes

Per-module notes, grouped by family:

- [Module notes: Theeder, Vera and Gizam (PROT 0904..0906)](cast-module/notes-seru.md) - the strike-turns-the-seat rule the Seru casts share, and PROT 0904 to 0906.
- [Module notes: Nighto to Swordie and the arm holds (PROT 0907..0913)](cast-module/notes-seru-late.md) - PROT 0907 to 0910 and the arm holds of 0911 to 0913.
- [Module notes: body-paced directors, the shatter and instant kills](cast-module/notes-directors.md) - directors paced on a body's clip, the shatter effect on monsters and instant-kill records.
- [Module notes: Aluru, Slippery, the flute and summon holds](cast-module/notes-summon-holds.md) - PROT 0916, 0920 and 0925, summon countdown holds, the side-band poll arm and the 0918 / 0922 / 0927 directors.
- [Module notes: summon-creature directors](cast-module/notes-summon-creatures.md) - the evolved and high summons whose creature the module directs.
- [Module notes: summon spawns, stagers and close-ups](cast-module/notes-summon-spawns.md) - the summon directors' spawn calls, Horn's stager and ring, Ozma's close-up and the band's release.
- [Module notes: monster casts (PROT 0935..0964)](cast-module/notes-enemy-casts.md) - Power Up, Windhash, Kiss of Death, Bloody Horns, Earthquake, Element Change and Stone Circle.
- [Module notes: enemy cell stagers and late monster casts](cast-module/notes-enemy-casts-late.md) - the enemy cells' stagers, Cross Beam, Scythe Wind, Chaos Flare, Fatal Decision, Terror Scream, Death Game and Evil Seru Magic.

## The module owns the camera

Neither band's tick state calls a framing case of the action SM: the camera is the module's, moved with two kernels.

- [Cast modules: the module owns the camera](cast-module/camera.md) - the two camera kernels, the summon-band camera and the capture band's spawns.
- [Cast modules: the capture-band camera](cast-module/camera-capture-band.md) - capture-band framings, row sweeps and the split's names.
- [Cast modules: capture-band camera arms and bodies](cast-module/camera-capture-band-arms.md) - ribbons, the impact selector, drain-paced arms, walking bodies and what outlives the body.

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
| Damage | `World::cast_spell_on_slots_prepaid`, `World::run_cast_module_aoe` | the [one-owner rule](cast-module/damage-draws.md#one-owner-per-hit) |
| Caster clips | `CAPTURE_CASTER_STAGES`, `World::capture_stager_tick` | below |
| Presentation calls | `cast_presentation`, `World::fire_cast_presentation` | fades, the colour and armed washes and CLUT copies, decoded per arm off the image and fired after the tick ([below](#presentation-calls)) |

Left out, per function: the GPU-packet arms (except Theeder's, Swordie's,
Slippery's rain and Cross Beam's, which are drawn), the camera arms of
modules with no director (`capture_camera_director` names the ported ones), and the per-arm frame gating of bodies with no
director or countdown table. PROT 0957's roulette sprites are the packet
arm still owed. PROT 0916's light bands are drawn
([its notes](cast-module/notes-summon-holds.md#prot-0916-aluru)).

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
through op `0x20` ([PROT 0909](cast-module/notes-seru-late.md#prot-0909-viguro)), so it has no seat arm. The engine's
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
ported ([Summon countdown holds](cast-module/notes-summon-holds.md#summon-countdown-holds)) are paced like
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
and scatter build to white ([Thunder Storm](cast-module/camera-capture-band.md#prot-0957-thunder-storm)).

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
[PROT 0907](cast-module/notes-seru-late.md#prot-0907-nighto)): arms 4, 5, 10 and 11 build their points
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
on the pass, [body-paced directors](cast-module/notes-directors.md#body-paced-directors)), and the op-`0x20` calls their parts make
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
module's tick behind the part that made them ([PROT 0906](cast-module/notes-seru.md#prot-0906-gizam));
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

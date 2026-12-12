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
| 0903 Gimard | full | the whole choreography ([phase table](cast-module/anatomy.md#worked-example-prot-0903-gimard)), its spawn calls and its two caption arms; the caption shows through `battle_hud::battle_move_name` until the band's `0x37` exit |
| 0904 Theeder | camera-beside, gating | the countdown gates of arms 2..6 and 14 and the camera arms beside the ported tick body, which paces arms 7..13 ([module notes](cast-module/notes-seru.md#prot-0904-theeder)) |
| 0906 Gizam | camera-beside, gating | every countdown gate, the phase-5 stager record clock and the camera arms 0, 1 and 7..13 ([module notes](cast-module/notes-seru.md#prot-0906-gizam)) |
| 0905 Vera | full | the whole choreography, plus a third kernel: arms 8..10 write the camera globals directly every pass (pitch `0x8007B790`, TR y / z), a drift on top of arm 8's cut. Its gate is the `bgez` form (hold while the word is non-negative). Arm 5 advances the phase by 3, so arms 6 and 7 are unreachable |
| 0907 Nighto | full, beside the ported body | the summoning on the victim's grid cell (the same arithmetic as Zenoir's), the TR z drift of arms 5..7, the creature framings of arms 8..12, the spell and attack captions of arms 7 and 8, and every countdown gate; arm 10's clip gate. [Notes](cast-module/notes-seru-late.md#prot-0907-nighto) |
| 0908 Zenoir | full, beside the ported body | the framed point is the victim's `0x200` grid cell half a unit back toward the caster; arm 3 waits on the **band's** timer `ctx[+0x6D8]` (the sustain `0x35`'s own `0x78` frames) before arm 4 seats the creature and reuses that word as the module's countdown. Arms 6..12 gate on the creature's clip, its reach and its height, and arms 11 and 12 write the camera globals. [Notes](cast-module/notes-seru-late.md#prot-0908-zenoir) |
| 0909 Viguro | full, beside the ported body | the countdown gates, arm 4's arrival gate, the creature and enemy-row framings (arm 13's on the live yaw) and the yaw drift of arms 11..14; its two rendezvous are released by its own parts. [Notes](cast-module/notes-seru-late.md#prot-0909-viguro) |
| 0910 Swordie, 0911 Orb, 0912 Freed, 0913 Nova | body-paced | every camera arm, drift and caption, on the arm clock of [body-paced directors](cast-module/notes-directors.md#body-paced-directors); the ported holds pace the band ([arm holds](cast-module/notes-seru-late.md#prot-0911-0913-arm-holds)) |
| 0914..0917, 0920, 0921, 0923, 0928..0934 | whole chain | every gate, phase store, shot, drift, caption, the creature seat and its clips; owns the module phase to `0xFF`, paces the band and lands the outcome on its hit arm ([summon-creature directors](cast-module/notes-summon-creatures.md), [Aluru](cast-module/notes-summon-holds.md#prot-0916-aluru), [Slippery](cast-module/notes-summon-holds.md#prot-0920-slippery)) |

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
[Evil Seru Magic](cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic): arm 21 stands Cort at half scale and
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
| 0955 `0x6E` Kiss of Death, `0x801F86A4` | arm 0's `0xC`-frame shot on the caster (pitch `-0x20`, TR `(0, 0x400, ctx[+0x6D0] / 3)`), arm 1's `0xA0`-frame pull-in (pitch `0x80`, TR z `ctx[+0x6D0] / 2`), arm 3's cut on the victim after turning it to the caster (TR `(0, 0x500, 0x600)`); TR z drift `scalar * delta` on arms 4 and 5 | `0x801F9D28`, seeded `scalar * 12`, re-armed `<< 7` / `<< 5` / `<< 7` / `<< 7`; the body's chain is ported (`kiss_of_death_tick`), so the director carries the countdown, the records and the tints ([PROT 0955 (Kiss of Death)](cast-module/notes-enemy-casts.md#prot-0955-kiss-of-death)) |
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

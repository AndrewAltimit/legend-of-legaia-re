# Cast modules: the slot-B summon and capture-class band

Every summon and every capture-class cast (Seru capture, the item-capture Amulet, the boss specials) runs its choreography from its own small overlay program, a **cast module**. The 64 modules are PROT entries `0903..=0966`. The battle overlay (PROT 0898) loads one into the side overlay window, "slot B" at `0x801F69D8`, and calls it every frame until it reports that it is done.

A module contains the cast's phase machine, its camera moves, its particle spawns, its voice cue and its damage constants. Any edit or port of a special attack therefore has to change the module.

This page covers what a module is, the list of modules, and how an action reaches one. The details are on their own pages under `docs/subsystems/cast-module/`:

| Page | Covers |
|---|---|
| [Image anatomy, the phase machine and the tick ABI](cast-module/anatomy.md) | How a module image is laid out, the `ctx+0x279` phase machine and what a tick reads. |
| [Damage](cast-module/damage.md) | Baked per-hit powers, the clamp shapes, row sweeps and the hit tint. |
| [Hit draws, owners and stat writers](cast-module/damage-draws.md) | The draws a recording names, staged caster clips, one owner per hit, stat-block writers and cure tiers. |
| [Routine catalogue](cast-module/routine-catalogue.md) | Every routine in the band by kind: stagers and the tick bodies with full ports. |
| [Trampoline-arm and phase-chain bodies](cast-module/routine-catalogue-bodies.md) | The fourteen trampoline-arm bodies and fourteen phase-chain bodies. |
| [Notes: Theeder, Vera and Gizam (PROT 0904..0906)](cast-module/notes-seru.md) | How a strike turns the seat it hits, and PROT 0904 to 0906. |
| [Notes: Nighto to Swordie and the arm holds (PROT 0907..0913)](cast-module/notes-seru-late.md) | PROT 0907 to 0910 and the arm holds of 0911 to 0913. |
| [Notes: body-paced directors, the shatter and instant kills](cast-module/notes-directors.md) | Directors paced on a body's clip, the shatter effect on monsters and instant-kill records. |
| [Notes: Aluru, Slippery, the flute and summon holds](cast-module/notes-summon-holds.md) | The countdown holds and stream poll the summons share, then PROT 0916, 0918, 0920, 0922, 0924, 0925 and 0927. |
| [Notes: summon-creature directors](cast-module/notes-summon-creatures.md) | What the evolved and high summons share, then one section per creature. |
| [Notes: summon spawns, stagers and close-ups](cast-module/notes-summon-spawns.md) | How the summon directors create effects, then Horn, Gilium, Palma, Mule and Juggernaut. |
| [Notes: monster casts (PROT 0935..0964)](cast-module/notes-enemy-casts.md) | Rules the monster casts share, then Power Up, Windhash, Kiss of Death, Bloody Horns, Earthquake, Element Change and Stone Circle. |
| [Notes: Seru films on retail's steps](cast-module/notes-seru-films.md) | Which arms of the player's Seru films scored low against the recordings, and whether the port, the recording or the comparison was the cause. |
| [Notes: enemy cell stagers and late monster casts](cast-module/notes-enemy-casts-late.md) | The enemy cells' stagers, Cross Beam, Scythe Wind, Chaos Flare, Fatal Decision, Terror Scream, Death Game and Evil Seru Magic. |
| [Camera](cast-module/camera.md) | The two camera kernels, the summon-band camera and the capture band's spawns. |
| [The capture-band camera](cast-module/camera-capture-band.md) | Capture-band framings, row sweeps and the names of the split casts. |
| [Capture-band camera arms and bodies](cast-module/camera-capture-band-arms.md) | One section per cast: Thunder Storm, the Delilas casts, Koru's bodies and Doomsday. |
| [The cast voice (CD-XA)](cast-module/cast-voice.md) | The cue dispatcher every module calls and the per-module cue census. |
| [What the port runs](cast-module/port.md) | How both hosts run the band, and the creature seat. |
| [The port's presentation calls](cast-module/port-presentation.md) | The presentation calls the port makes for each module. |
| [The port's spawn reports and stagers](cast-module/port-spawns.md) | Spawn reports and the module stagers the port runs. |
| [Speed controls and measured arm timing](cast-module/timing.md) | The port's cast speed controls and the arm timing measured against retail. |

### Notes by spell

The notes are grouped by the module's PROT number. By name:

- **Summons and Seru:** [Aluru](cast-module/notes-summon-holds.md#prot-0916-aluru), [Barra](cast-module/notes-summon-creatures.md#barras-victim), [Gilium](cast-module/notes-summon-spawns.md#gilium), [Gizam](cast-module/notes-seru.md#prot-0906-gizam),
  [Gola Gola](cast-module/notes-summon-creatures.md#gola-gola), [Horn](cast-module/notes-summon-spawns.md#horn), [Iota](cast-module/notes-summon-creatures.md#slippery-and-iota), [Jedo](cast-module/notes-summon-creatures.md#jedo),
  [Juggernaut](cast-module/notes-summon-spawns.md#juggernaut), [Kemaro](cast-module/notes-summon-creatures.md#kemaro), [Meta, Terra, Ozma](cast-module/notes-summon-creatures.md#meta-terra-and-ozma), [Mule](cast-module/notes-summon-spawns.md#mule),
  [Mushura](cast-module/notes-summon-creatures.md#mushura), [Nighto](cast-module/notes-seru-late.md#prot-0907-nighto), [Palma](cast-module/notes-summon-spawns.md#palma), [Puera](cast-module/notes-summon-holds.md#puera),
  [Slippery](cast-module/notes-summon-holds.md#prot-0920-slippery), [Spoon](cast-module/notes-summon-creatures.md#spoon), [Swordie](cast-module/notes-seru-late.md#prot-0910-swordie), [Theeder](cast-module/notes-seru.md#prot-0904-theeder),
  [Vera](cast-module/notes-seru.md#prot-0905-vera), [Viguro](cast-module/notes-seru-late.md#prot-0909-viguro), [Zenoir](cast-module/notes-seru-late.md#prot-0908-zenoir).
- **Monster attacks and items:** [Bloody Horns](cast-module/notes-enemy-casts.md#prot-0952-bloody-horns), [Chaos Flare](cast-module/notes-enemy-casts-late.md#prot-0951-chaos-flare), [Cross Beam](cast-module/notes-enemy-casts-late.md#prot-0948-cross-beam), [Curse](cast-module/notes-enemy-casts.md#prot-0943-curse),
  [Death Game](cast-module/notes-enemy-casts-late.md#prot-0957-death-game), [Earthquake](cast-module/notes-enemy-casts.md#prot-0935-earthquake), [Element Change, Rogue Wind / Thunder / Flame](cast-module/notes-enemy-casts.md#prot-0964-element-change-rogue-wind--thunder--flame), [Evil Seru Magic](cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic),
  [Fatal Decision](cast-module/notes-enemy-casts-late.md#prot-0954-fatal-decision), [Genocidal Cannon](cast-module/notes-enemy-casts-late.md#prot-0963-genocidal-cannon), [Kiss of Death](cast-module/notes-enemy-casts.md#prot-0955-kiss-of-death), [Paralyzing Wave, Water Hazard](cast-module/notes-enemy-casts.md#prot-0956-paralyzing-wave-and-water-hazard),
  [Power Up](cast-module/notes-enemy-casts.md#prot-0942-power-up), [Scythe Wind](cast-module/notes-enemy-casts-late.md#prot-0951-scythe-wind), [Shadow Break, Rolling Flare](cast-module/notes-enemy-casts-late.md#prot-0950-shadow-break-and-rolling-flare), [Spikefish Flute](cast-module/notes-summon-holds.md#prot-0925-the-spikefish-flute),
  [Stone Circle](cast-module/notes-enemy-casts.md#prot-0941-stone-circle-0xb9), [Terror Scream](cast-module/notes-enemy-casts-late.md#prot-0955-terror-scream), [Ultimate Rave](cast-module/notes-summon-holds.md#prot-0924-ultimate-rave), [Water Crystals](cast-module/notes-enemy-casts.md#prot-0949-water-crystals),
  [White Shield, Power Charge, Melt Spray](cast-module/notes-enemy-casts-late.md#prot-0955-white-shield-power-charge-melt-spray), [Windhash](cast-module/notes-enemy-casts.md#prot-0947-v-windhash-and-neo-windhash).

Related pages:

- File layout and spawn records: [slot-b-module-layout.md](../formats/slot-b-module-layout.md).
- The streamed creature / texture side-band: [summon-readef.md](../formats/summon-readef.md).
- The battle action state machine that drives the band: [battle-action.md](battle-action.md),
  and its [Seru-magic summon-overlay dispatch](battle-action-helpers.md#seru-magic-summon-overlay-dispatch).
- Staged clip sequences per module: [monster-animation.md](../formats/monster-animation.md#a-special-attack-can-be-a-chain-of-entries).
- The damage wrappers and their per-module call census: [battle-formulas.md](battle-formulas.md).
- Per-arm behaviour rows and non-entry addresses: [functions/battle.md](../reference/functions/battle.md#slot-b-summon--cast-modules-prot-09030966),
  [functions/cast-modules.md](../reference/functions/cast-modules.md).
- What a player-caster port of a module has to change: [randomizer.md](../tooling/randomizer/added-mechanics.md#the-retail-cast-route).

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
The three Delilas signature modules are the fully decoded examples: PROT
**958** (Blazing Slash `0x79`, Gi), **959** (Megaton Press `0x7A`, Che) and
**960** (Plasma Strike `0x7B`, Lu).

Module addresses below are VAs at the slot-B base, or file offsets with `VA = 0x801F69D8 + off`. Every image uses the same base, so an address has to be quoted with its module.

## How an action reaches a module

<a id="the-entry-tables-and-where-the-addresses-live"></a>

The addresses of a module's entry points are not in the module. No entry VA appears in any extracted image as a word, a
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

### Loading and the per-frame loop

Battle phase `0x28` routes a capture-class action to `0x6E..0x71` and pages
the module via `FUN_8003EC70(record[+1] + 0x28)`; a summon pages with
`id - 0x79`. Both arguments index the TOC at `+0x381`, which is the same
entry the tables below reach.

Phase `0x70` calls the module's tick every frame and advances only when the tick returns zero. There is no timeout, so a module phase whose exit condition never becomes true is a softlock
([re-do-not-re-walk.md](../reference/re-do-not-re-walk.md)).

While a module is resident, the word at `0x801F69D8` is the module's own word 0. Two other overlays use the same address (PROT 0900's jump-table head, and the world-map band's `FUN_801F69D8`). A probe watching it sees `0x001000E2` when slot B is empty (the bytes 0898's own
image holds there), then the module's word 0 at paging. Word 0 is not an entry VA. It is arm 0 of the head jump table where the image has one, and the first instruction where it does not.

### Tables in PROT 0898

<a id="the-three-tables-in-prot-0898"></a>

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
straight at the epilogue, so nothing runs for that id. The three call sites in
the battle SM `FUN_801E295C` are:

| Site | Role |
|---|---|
| `0x801E4B1C` | cast start: zeroes `ctx+0x278` and the module phase `ctx+0x279`, seeds the countdown `s7[+2] = 0x78` |
| `0x801E4C7C` | per-frame re-entry; the countdown running out forces battle phase `0x36` |
| `0x801E4CA8` | proceeds only when the tick returns `0` |

**The capture-class tick.** `FUN_801F2160` derives the caster the same way,
reads `caster[+0x1DF]`, indexes the static spell table `0x800754C8` at
`id * 12`, takes the record's `+1` byte and jumps through `0x801CF56C`. Each
arm is a `jal` into the resident module plus `s0 = v0`; the epilogue at `0x801F23D8` does the same as `0x801F2128`. `jal 0x801F2160` occurs once in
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

A module's entry can sit a few instructions above its prologue, where the
routine materialises the battle ctx `0x8007BD24` and the frame-delta scalar
`0x1F800393` before setting up the frame. PROT 0946 and 0953 both enter at
`0x801F69FC` with the prologue at `0x801F6A0C`. Take the entry from the table and not from a prologue scan.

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

Two arm maps are easy to misread from their `beq` chains. PROT 0940's `0x50`
and `0xAE` both reach `0x801F78B8` (the `beq` at `0x801F825C` and the `bne` at
`0x801F8288` land on the same `jal`). PROT 0964's second body is reached by a
**range** test (`slti v1, 0xaf` then `slti v1, 0xb3` at `0x801F8E88` /
`0x801F8E90`), so ids `0xB0`, `0xB1` and `0xB2` share it.

The port carries the map as data (`cast_arm_ticks::CAPTURE_TRAMPOLINES`,
`capture_tick_body`), and `crates/overlay-images/tests/cast_module_data_rows_real.rs`
re-derives each row off the disc from the `0x801CF56C` arm and the
trampoline's own `jal` set.

<a id="a-body-va-is-not-a-key---only-entry-body-is"></a>

**Body addresses are not unique.** A body is identified only by the pair `(entry, body)`, its owning entry and its VA. Six trampolines send an
id to `0x801F69D8`, the load base itself: PROT 0956, 0960, 0961, 0962, 0964
and 0965. Those are six different routines, each its own image's word 0.
`0x801F6A20` is both PROT 0951's Chaos Flare and PROT 0963's only arm.
`0x801F6A04` is an arm in PROT 0941, 0943 and 0944, frame-matching at three
different sizes (2312 B, 1264 B, 2668 B). On the summon side, five VAs cover
the eleven player-Seru arms, and `0x801F69D8` alone is the arm for six of them
(PROT 0903, 0904, 0905, 0908, 0911, 0912). Anything that resolves a body (a
dispatcher, a damage-shape lookup, a port tag) carries the owning entry beside
the VA.

#### PROT 0955

<a id="prot-0955-is-a-six-spell-cell"></a>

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

For each hit, the module calls a damage-roll wrapper with a power constant in `a0` and then applies the result to the victim's HP.

- [Cast modules: damage](cast-module/damage.md) - baked per-hit powers, the clamp shapes, row sweeps and the hit tint.
- [Cast modules: hit draws, owners and stat writers](cast-module/damage-draws.md) - the draws a recording names, staged caster clips, one owner per hit, stat-block writers and cure tiers.

## Routine catalogue

Most routines in the modules are a tick, a stager, or a body called from one of those two.

- [Cast modules: routine catalogue](cast-module/routine-catalogue.md) - every routine in the band by kind: stagers and the tick bodies with full ports.
- [Cast modules: trampoline-arm and phase-chain bodies](cast-module/routine-catalogue-bodies.md) - the fourteen trampoline-arm bodies and fourteen phase-chain bodies.

## Module notes

Per-module notes, grouped by family:

- [Module notes: Theeder, Vera and Gizam (PROT 0904..0906)](cast-module/notes-seru.md)  - how a strike turns the seat it hits, and PROT 0904 to 0906.
- [Module notes: Nighto to Swordie and the arm holds (PROT 0907..0913)](cast-module/notes-seru-late.md) - PROT 0907 to 0910 and the arm holds of 0911 to 0913.
- [Module notes: body-paced directors, the shatter and instant kills](cast-module/notes-directors.md) - directors paced on a body's clip, the shatter effect on monsters and instant-kill records.
- [Module notes: Aluru, Slippery, the flute and summon holds](cast-module/notes-summon-holds.md)  - the countdown holds and stream poll the summons share, then PROT 0916, 0918, 0920, 0922, 0924, 0925 and 0927.
- [Module notes: summon-creature directors](cast-module/notes-summon-creatures.md)  - what the evolved and high summons share, then one section per creature.
- [Module notes: summon spawns, stagers and close-ups](cast-module/notes-summon-spawns.md)  - how the summon directors create effects, then Horn, Gilium, Palma, Mule and Juggernaut.
- [Module notes: monster casts (PROT 0935..0964)](cast-module/notes-enemy-casts.md)  - rules the monster casts share, then Power Up, Windhash, Kiss of Death, Bloody Horns, Earthquake, Element Change and Stone Circle.
- [Module notes: Seru films on retail's steps](cast-module/notes-seru-films.md) - which arms of the Seru films scored low, and whether the port, the recording or the comparison was the cause.
- [Module notes: enemy cell stagers and late monster casts](cast-module/notes-enemy-casts-late.md) - the enemy cells' stagers, Cross Beam, Scythe Wind, Chaos Flare, Fatal Decision, Terror Scream, Death Game and Evil Seru Magic.

## Camera

<a id="the-module-owns-the-camera"></a>

Each module moves the camera itself, with two kernels. Neither band's tick state calls a framing case of the action SM.

- [Cast modules: camera](cast-module/camera.md) - the two camera kernels, the summon-band camera and the capture band's spawns.
- [Cast modules: the capture-band camera](cast-module/camera-capture-band.md) - capture-band framings, row sweeps and the names of the split casts.
- [Cast modules: capture-band camera arms and bodies](cast-module/camera-capture-band-arms.md)  - one section per cast: Thunder Storm, the Delilas casts, Koru's bodies and Doomsday.

## The cast voice (CD-XA)

Near its head every module calls the cue dispatcher `FUN_8004FCC8`.

- [Cast modules: the cast voice (CD-XA)](cast-module/cast-voice.md) - the cue dispatcher every module calls and the per-module cue census.

## Choreography: data versus code

<a id="what-of-the-choreography-is-data-and-what-is-code"></a>

A signature cast's particle layer is data, in the record format that a player art already names by id. Its lift and camera are module instructions.

**Spawns are data.** Each module reaches the pool spawner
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

**Arts select records of the same format by id.** A move's effect-list byte
`0x01..=0x63` spawns `0x801F6324[id]` through `FUN_80050ED4` at scale `0x1000`
and copies the CLUT row `0x801F6418[id]`. That table is 61 entries
(`(0x6418 - 0x6324) / 4`), every one populated, resolving to 54 distinct
records in the battle overlay's data band `0x801F5484..0x801F62C0`; seven ids
alias a shared record (`00/30/31`, `04/05/06`, `0E/22/23/24`).

**The module's band is not resident when an art plays.** The prototype table
and its 54 records sit below the slot-B base, inside the battle overlay; a
module's parameter blocks sit above it. A `0x801F6324` entry pointing at
`0x801F8EB8` would read whatever occupies slot B at that moment. A duplicated block therefore has to go into the battle overlay, which has 247 unused bytes: two zero runs of 64 bytes or more in the `0x28800`-byte
image, `131` B at `0x801F4FC3` and `116` B at `0x801F6960` (the tail just
below the slot-B base).

**The lift and camera are code.** The victim's knockdown and the caster's
clip chain are `sb`s into `+0x1DA` (16 / 6 / 8 across 958 / 959 / 960), each
paired with a `+0x1DC` bump (15 / 7 / 7), read back through the `+0x1D9`
confirm gates and the victim's `+0x1F1` reaction map. The camera is a
`ctx+0x279` phase arm. A spawn record is passed
`(world_pos, src_pos, record, scale)` and cannot describe either of them.

Reskinning a signature move's fire is therefore a data edit the art path can drive: duplicate the parameter block into overlay-resident space and repoint
one `0x801F6324` id at it. No id is free. Either one of the ids that share a record must be repointed, or an existing effect must be given up. The longest unused run is 131 bytes.
Its lift and camera live in the module's phase machine, reachable only through
the capture-class `0x63` action arm, so a full reskin is a module edit.

## Port coverage

<a id="what-the-port-runs"></a>

Both hosts (native `play-window` and the browser play page) run the band from the same kernels.

- [Cast modules: what the port runs](cast-module/port.md) - how both hosts run the band, and the creature seat.
- [Cast modules: the port's presentation calls](cast-module/port-presentation.md) - the presentation calls the port makes for each module.
- [Cast modules: the port's spawn reports and stagers](cast-module/port-spawns.md) - spawn reports and the module stagers the port runs.

## Cast speed controls

A port enhancement with no retail counterpart: `Cross` doubles a module cast's speed and `Triangle` skips it.

- [Cast modules: speed controls and measured arm timing](cast-module/timing.md) - the port's cast speed controls and the arm timing measured against retail.

## Measured arm timing

Arm timings measured against retail recordings.

- [Cast modules: speed controls and measured arm timing](cast-module/timing.md) - the port's cast speed controls and the arm timing measured against retail.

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

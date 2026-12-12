# Settled threads: Battle - HUD, banners and minigame screens

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

The battle HUD and its chrome, banners, badges and captions, the Muscle Dome and slot-machine screens.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [The battle HUD's per-phase surfaces are the sub-draw script table](#the-battle-huds-per-phase-surfaces-are-the-sub-draw-script-table)
- [The combo counter's glide is placement record 80's](#the-combo-counters-glide-is-placement-record-80s)
- [The chrome `kind` byte is an index into the widget-class table](#the-chrome-kind-byte-is-an-index-into-the-widget-class-table)
- [The element-badge palette selector](#the-element-badge-palette-selector)
- [The status-element badge sheet (`0x18..=0x20`)](#the-status-element-badge-sheet-0x180x20)
- [Battle face-stamp issuing site](#battle-face-stamp-issuing-site)
- [Battle party meshes = **assembled from the player battle files** (PROT 1204 = Baka Fighter / default-equipment sibling)](#battle-party-meshes--assembled-from-the-player-battle-files-prot-1204--baka-fighter--default-equipment-sibling)
- [The battle-intro enemy-name banner](#the-battle-intro-enemy-name-banner)
- [The dome panel-still arming](#the-dome-panel-still-arming)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| Why did the engine still name Thunder Blast on the frame before a wipe's results? | resolved (the Done band's list wipe takes the label) | `disassembly` + `capture` | The `0x51` teardown resets the element list (`FUN_801D99BC` at `0x801E6170`) before it re-spawns its closes on gliding mode `1` (`0x801E6178..0x801E6204`), and the label (records 76 / 77, opened by the `0x28` arm's `FUN_801D8DE8(0x4C, 0)`) is not among them, so it is gone from that pass to the next action's open. The port hides it on the same latch (`BattleState::action_hud_wiped`, `engine-battle-hud::battle_move_name`); `battle_jou_party_wipe_results_retail` reads `image` `1.000`. |
| What draws the speed lines behind an art's banner? | resolved (a static ray fan; the capture's miss was its seat, not a `rand()` deal) | `capture` | The effect-script table arm's code `45` (record `0x801F5628`, library mesh `13`; codes `10`, `46`, `47` likewise), seated by `FUN_801DEA50` on the actor's facing plus `0x800`. Its program sets a colour, a lane, a level rate and a wait and halts: nothing moves it, and both ordering tables of `minigame_muscle_dome_retail_skeleton_hyper_arts` hold the same eleven `POLY_GT3` pairs under two camera depths. Seated on the RAM's pose the frame reads `.874` to `.980`. [retail-compare](../../../tooling/retail-compare.md#battle-states) |
| Where does the battle HUD read a zeroed maximum MP? | resolved (the seat's own `+0x152`, which the port carries) | `disassembly` + `capture` | Battle init copies the record's maximum into `+0x152` (`FUN_80053CB8`, `0x80053E50..0x80053E58`; a monster's from its record `+0x10`, `FUN_80054CB0` `0x8005518C`), and from then on every in-battle reader takes the seat's: the MP tint (`FUN_80046A20` `0x80046B74`, `FUN_801D8DE8`), the item applier's clamp and the validator through their actor pointer tables. The dumped corpus stores it only there, in Lapis Wave (`0x801F6D1C`) and in Fatal Decision; nothing restores it in the fight or copies it back to the record. `battle_deene_lapis_strike` reads `0/0` on every seat on both sides. [`battle.md`](../../../subsystems/battle.md) |
| What do the Baka Fighter impact pair's templates spawn? | resolved (a sprite-arm flip-book and two stage meshes) | `disassembly` | Templates A (`0x801DB8FC` / `0x801DB960`) are op-`0x23` sprite-arm quads (`FUN_8002A5A4`) stepping a 16-cell flip-book; B (`0x801DBBA4` / `0x801DBBD4`) are stage TMDs 1 / 2 (`gp[+0x754]` zeroed at `0x801CF1B0`), faded through `+0x78` from `0x1000` under an additive colour word. Port `engine-minigames::baka_impact_fx` ([minigame-baka-fighter.md](../../../subsystems/minigame-baka-fighter.md#the-round-start-cameo)). |
| Where does the target cursor's name plaque sit? | resolved (placement record `0x29`, centred on `x = 0xE8`) | `disassembly` + `capture` | `FUN_801D5854`'s target arm (`0x801D5B08..0x801D5BAC`) measures the target's name (`jal 0x80035F04`) and seats the box at `x = 0xE8 - w/2`, pulled back to `0x130 - w` past `0x130`, row `162`; the live seat starts at `max(x + 0x80, 0x148)` and slides in. On `party_basic_attack_vs_gobu_gobu` "Gobu Gobu" measures `55` and rests at `(205, 162)` ([`battle-action.md`](../../../subsystems/battle-action.md#the-target-select-plaque-record-0x29)). |
| What does the dome hub's first visit draw, and in what order? | resolved (course card over title art; last emitted paints first) | `disassembly` | Arms 4 / 5 call the course card `FUN_801D042C` (six corner draws from records `5 + course` and 8), arm `0x14` raises nothing on a first visit, and `FUN_801D1610` is a subtractive `POLY_G4` (tpage `0x46`, ABR 2). Every hub emitter links at OT slot 3 through the LIFO `FUN_8003D2C4`, so the last packet emitted is drawn first, and retail clears record 4's semi byte before each face (`sb zero,0x176b` at `0x801CFAF8`) ([`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md)). |
| What do the first-visit dome hub arms draw? | resolved (course card, title art, backdrop ramp) | `disassembly` + `capture` | Arms 4 / 5 draw the course card `FUN_801D042C` over the title art; arm 2 raises the backdrop level by `4 * dt` while the intro card fades; arm 6 drains it and kicks the battle load (`0x801CF9E4`, `0x801CFC48`). The ROUND banner `FUN_801D02F0` is drawn by arm `0x15` only. |
| What does the dome tally screen draw? | resolved (six rows, and the HP accumulator sits between lanes 2 and 3) | `disassembly` | The rows are `[lane0 pending, lane1 pending, lane2 pending, the HP accumulator 0x801D1AC8, lane3 pending, the running tally 0x80084440]`, at per-lane brightnesses `[0, 1, 2, 0, 3, 3]` - four steps, not six. The six rows draw through `FUN_801D1308` -> `FUN_801D050C` with the brightness argument **unclamped**; the `0x100 -> 0xFF` clamp at `0x801D08FC` belongs to `FUN_801D08EC`, the corner-anchored sibling, which no tally row calls. `FUN_801D1184` re-forms the `0x801D` base into a different register between the product and the store (`0x801D11E0` / `0x801D11F0`), so `0x801D1ACC` is the round lane. |
| What does the dome arena seed `0x8007BAC0` with before any story flag matches? | resolved (`1`) | `disassembly` | `sw $s2` at `0x801CEB8C`, with `$s2` loaded `1` forty-three instructions and three `jal`s earlier. That is course 0 with no bans - a seeded word, not an untouched one. The `0x101` / `0x111` / `0x321` values, and therefore the claim that every seed carries `0x100`, belong to the three flagged arms only. |
| Where does a retail value-readout quad put its far corner? | resolved (**inclusively**) | `capture` | Retail's own readout quads name the last texel, not one past it: 31 against 31, 47 against 47, 55 against 55 over the sampled frames. An exclusive corner draws every quad one texel wide; with the inclusive corner the digit gap is 0. |
| What does the dance count-in banner draw? | resolved (a sprite record, 160 x 32) | `disassembly` | Record 0 of the 20-byte HUD table at `0x801D46CC` - texel seat `(0x48, 0x90)`, texel cell `0xA0` x `0x20`, CBA `0x7D0A` - seated by `FUN_801D2F38`, which halves the cell at the caller's `0x1000` unit scale (`(w * scale) >> 13` at `0x801D3180..0x801D319C`) and centres the result on the seat. Reading `+0x0A` as half-extents doubles it to 320 x 64. It is not text, and its animator samples once per three vsyncs. |
| Is `FUN_801D0748` the Muscle Dome's match SM? | resolved (**no** - it is the round SM every battle runs) | `disassembly` + `capture` | It has exactly **one** `jal` across `SCUS_942.54`, every based overlay image and every raw PROT entry: `0x80047014`, inside the SCUS battle frame driver `FUN_80046A20`, with no test in front of it and the fall-through rejoining at `0x8004701C`. Three non-dome battle states enter it 350 / 313 / 255 times over 700 vsyncs each, every entry with `ra = 0x8004701C`. The dome is one of its callers' contexts; see [`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md). |
| What draws the dome panel still at VRAM `(384, 0)`? | resolved (`FUN_801D00F8` in the contest hub PROT 0977) | `disassembly` + `capture` | Two `POLY_FT4` quads, tpage `0x106` over screen `(0,-20)-(192,220)` and `0x109` over `(192,-20)-(320,220)`, sampling `(384, 0)..(704, 240)`; `*(0x801D1A7C)` is broadcast into all three colour lanes, so it is a fade level and the call is skipped at zero. The emitter never materialises `384` - a textured primitive addresses VRAM through the packed `tpage` page index, `384 / 64 = 6` - so no `0x180` literal exists to find. Geometry in [`ringside-still.md`](../../../formats/ringside-still.md#what-draws-it). |
| What raises the still's fork `_DAT_801D1AE0`? | resolved (the arena init, on **re-entry**) | `disassembly` + `capture` | Not the match teardown: `FUN_801CEA6C` forks on the arena word `_DAT_8007BAC0` and stores `0` to the latch at `0x801CEB54` on a first entry (op `0x3E` leaves the word clear) and `1` at `0x801CEC04` on every later one. A 3600-vsync walk into the arena enters the emitter 79 times and takes the six-tile arm every time. The natural arm: the checkpoint RAM of a three-visit dome run reads latch `1`, hub arm `0x0A` and level `8` at the second and third visits, with both still packets (`0x2C080808`) in the primitive pool. [`ringside-still.md`](../../../formats/ringside-still.md#on-a-natural-re-entry) |
| Who raises the Arts banner selector `ctx[+0x28B]`? | resolved (SCUS `FUN_8004AD80`, in sequence, not as alternatives) | `disassembly` | Every `sb ...,0x28b` on the disc is in `FUN_8004AD80`: the raises at `0x8004B774` (`3`), `0x8004B80C` and `0x8004B87C` (`2`), all in the `actor[+0x1DA] == 0x1A` SpecialStarter arm - and `0x8004ADDC` adds `4` to a live one for the matching seat. `0x8004B774` falls through to `0x8004B7D8`, whose read of the side array `0x801F6990` (`0x8004B804`) is stored over the `3`. The four positions are `1` NEW (build-starter mark), `2` HYPER (default), `3` MIRACLE (`ctx[+0x28D + slot]`), `4` SUPER (super-starter mark). [`battle-action.md`](../../../subsystems/battle-action.md#the-raiser-and-why-its-three-writes-are-not-alternatives) |
| At what level does a re-entered hub draw the ringside still? | resolved (`*(0x801D1A7C)` across six hub arms) | `disassembly` | The re-entry init seeds hub arm `0x0A` at `0x801CEE2C` and zeroes the level at `0x801CECD0`. Arm `0x0A` raises it `4 dt` to `0x80`; `0x0B` lowers it `2 dt` to `0x40` while tally lane 0 sits at its clamp; `0x0C` holds; `0x14` raises it `4 dt` to `0x80` on the latch-`1` arm only; `0x15` holds under the ROUND banner; `0x16` drains it `2 dt` to `0`. Dispatch is the hub's 51-entry table at `0x801CE990`. [`ringside-still.md`](../../../formats/ringside-still.md#on-a-natural-re-entry) |
| How does the battle-intro banner name a repeated monster? | resolved (drop the last character, then append `* N`) | `disassembly` | For a repeated species the label loses its final character (the instance letter) and `strcat` (`0x801D9E60`) appends the rodata string at `0x801CECA8`, giving `Killer Bee * 3`. The banner is skipped when the first monster id is `0xB5` (`0x801D0DF0`). Engine: `battle_hud::battle_intro_names`. |
| Which stage-dome objects does the battle backdrop draw? | resolved (drop index 1, not "keep index 0") | `disassembly` + `capture` | The registration edits the object list rather than truncating it: each backdrop actor owns a private `0x9c` part table at `+0x44` (allocated at `0x80021184`), and `0x80051ad4..0x80051bac` applies one `count -= 1` plus one `entry[i] = entry[i+1]` shift from index 1 to each. Object **1** is dropped and everything else kept, gated on `_DAT_8007b64b == 0`. Indistinguishable from "draw object 0" on the two-object shells; on the seven four-object domes it keeps sky, mountains and the ground ring. See [battle.md](../../../subsystems/battle.md#object-1-is-dropped). |
| Which element the screen-element `+0x0E` **kind pair** selects, per value | resolved (it is a table index, not a style enum) | `disassembly` + `capture` | [details ↓](#the-chrome-kind-byte-is-an-index-into-the-widget-class-table) |
| The element-**badge** palette selector | resolved (the badge record's own palette byte) | `disassembly` + `capture` | [details ↓](#the-element-badge-palette-selector) |
| The status-element badge sheet `0x18..=0x20` | resolved (nine 48x16 word tags; ladder assignment independently confirmed) | `disassembly` + `capture` | [details ↓](#the-status-element-badge-sheet-0x180x20) |
| Battle face-stamp issuing site | resolved | `capture` | [details ↓](#battle-face-stamp-issuing-site) |
| Battle party mesh pack `other5` = **PROT 1204** (battle form; Baka Fighter reuses it) | resolved (empirical) | `capture` | [details ↓](#battle-party-meshes--assembled-from-the-player-battle-files-prot-1204--baka-fighter--default-equipment-sibling) |
| The battle-**intro** enemy-name banner - which placement record raises it | resolved (**none does** - the composer places it itself) | `disassembly` + `capture` | [details ↓](#the-battle-intro-enemy-name-banner) |
| What are the halfwords of a `0x80076C10` screen-element record? | resolved (a two-seat pair over shared width / height / string) | `disassembly` | Seat A `(+0x00 id, +0x02 x, +0x04 y, +0x0E kind)` and seat B `(+0x01, +0x0A, +0x0C, +0x0F)`, shared `+0x06` width, `+0x08` height, `+0x14` **content string** (measured by `FUN_80035F04`, the rendered-width kernel - not an animation descriptor). `FUN_801D8DE8` has one spawn arm per seat (`0x801D92E8` / `0x801D935C`, by `mode & 1`) and glides toward the *other* seat. Movers: `FUN_801D5718` land, `FUN_801D5778` launch (seat B pushed `-0x140`), `FUN_801D57E8` clone. `+0x10` is `13` on the framed rows and unread; `+0x12` is zero in all 103 records. Which seat is parked is per record. |
| The slot machine's cabinet emitter | resolved (a mesh, not a packet: PROT 1200 descriptor 1) | `disassembly` | PROT 1200 carries three descriptors - `TIM_LIST`, a 2160-byte untextured Legaia **TMD** (65 verts, 76 prims, baked greys / dark reds / navy) and a `MOVE` table. The slot init `FUN_801CEC94` loads the entry (`FUN_8003EB98(0x4B2, ..)` at `0x801CEE2C`), `FUN_80020224(0)` at `0x801CEE44` dispatches all three, and `FUN_80020DE0(0x801D3618, ..)` at `0x801CEEA8` spawns the actor bound to model slot 0. Its extents enclose the paylines, dot matrix, reels and pedestals. See [`minigame-slot-machine.md`](../../../subsystems/minigame-slot-machine.md). |
| The slot machine's in-game BGM | resolved (host-scene authored, not the overlay's) | `capture` (disc read of the scene MANs; script data, not code) | `koin1` (PROT 543, Sol Tower's minigame floor, whose MAN carries the `0x3E` warps `op0 = 103 / 104 / 105`) picks the track in its entry script by spawn bbox: `2018` (M16, the casino floor), `2024` (the bar), `2045` otherwise (op-`0x35` words in `P1[0]`, decoded MAN `0x22C..0x30B`); `balden` (the Vidna cabinet) plays `2058` / `2010`. |
| Which payline does a forced slot stop land on? | resolved (one of the five, chosen per spin by `rand % 5`) | `disassembly` | `FUN_801d2440` reads `0x801D3630[DAT_801d4134 * 16 + reel * 4]` (`0x801D2444..0x801D2464`) and stops a hit at raw row `R` at `R + 3 + word` (`0x801D24F4..0x801D2520`); the display's `+0x10` bias puts the target on the top, middle or bottom row for word `0` / `21` / `22`, and the five rows are the three horizontals and both diagonals. `DAT_801d4134` is `rand % 5` (`0x801D25A0..0x801D25D0`). The search window is raw `cur + 1 ..= cur + depth`. Port `land_row`; [`minigame-slot-machine.md`](../../../subsystems/minigame-slot-machine.md#reel-landing---fun_801d2114--fun_801d2440). |
| The Muscle Dome's Auto arm - which routine picks the commands? | resolved (none on the screen; the Auto flag makes `FUN_801F0450` rebuild the queue every round) | `disassembly` | `FUN_801DA34C` (called at `0x801D15C8` on the phase-`0x28` Attack confirm) reloads the record's 16-byte command string (`+0x1A7` / `+0x1B7`), which `FUN_801DA59C` writes back and the review screen shows. The swings come from elsewhere: the Auto pick raises the per-fighter flag `ctx[+0x266 + seat]` (`0x801D17D0` / `0x801D164C`), and `FUN_801F0450` rebuilds that fighter's queue (`sb` at `0x801F0B04`) at action state `0x00`, which runs every round (Begin sets flow `0xFE`, whose arm writes `ctx[7] = 0` at `0x801D3224`). Engine: `World::run_auto_attack_pool_arms`. |
| The dome's three UI cue ids (`0x21` / `0x22` / `0x23`) | resolved (accept / highlight moved / refused-or-back) | `disassembly` | 37 `jal FUN_8004FCC8` sites in `FUN_801D0748` (15 / 7 / 15), not 34. Pinned by content: every cancel-mask (`*(0x800846D4)`) press is `0x23`, every confirm-mask (`*(0x800846D0)`) press `0x21`, and the pre-pass `0x22` sites fire only when the pressed bit differs from `ctx+0x880`. Arm boundaries come from the compare chain `0x801D0C84..0x801D0DCC`. |
| `FUN_801F2410` / `FUN_801F2E10` - dome routines or shared? | resolved (neither is the dome's) | `disassembly` | `801F2410` is the cast **colour wash** - screen-wide `POLY_G4` bands onto `*(0x1F8003A0)` tinted `ctx[+0x27E..+0x280] * ctx[+0x27A] / 255` in mode 0, a textured one-line `POLY_FT4` backdrop in modes 1 and 2, called only from the cast dispatchers' epilogues (`0x801F2144`, `0x801F23F4`). `801F2E10` has no reference in SCUS or any overlay; its 11 callers are all in slot-B module PROT 0909. |
| Is `_DAT_8007B64B` clear during a Muscle Dome contest? | resolved (yes - the dust decal is trimmed) | `capture` | `FUN_800513F0` entered once (`ra = 0x80046F7C`) with the byte `0x00`; at `0x80051ACC` the trim arm ran, and a write watch logged zero writes over 1800 vsyncs (`koin1`, modes `0x03 → 0x18 → 0x19 → 0x14 → 0x15`). The field handoff `FUN_801D9E1C` never runs on the arena path. Probe `autorun_w4d_dome_decal_flag.lua`. |
| What are placement-record `+0x0E`/`+0x0F` and `+0x10`? | resolved (`+0x10` is the widget **kind**, `+0x0E`/`+0x0F` the frame **style**) | `disassembly` | `+0x10` reaches `FUN_8003541C` as `a1` from `0x801D8E8C` and lands on node `+0x1C`, the kind the widget dispatcher switches on; `+0x0E`/`+0x0F` land on node `+0x1D` and thence `gp+0x14C`, which `FUN_8002C69C` reads to pick a frame style from `{0x31, 0x33, 0x34, 0x35}`. No image reads `+0x11..+0x13`. Detail in [`battle-action.md`](../../../subsystems/battle-action.md#0x0e0x0f-is-the-frame-style-and-0x10-is-the-kind). |
| What does the dome's contest restore (`FUN_801D0ED8`) do? | resolved (one-shot per contest, and it leaves the accessories alone) | `disassembly` | The caller `FUN_801CEA6C` tests `_DAT_8007BAC0` at `0x801CEB58` and jumps past the `jal 0x801D0ED8` at `0x801CEBF0` when it is already non-zero, so a contest refills once when it opens and a leg boundary never does. It refills party slot 0's HP / MP / SP to their maxima (`+0x104` / `+0x108` / `+0x10C`), and its stripped arm zeroes only `+0x196` / `+0x197` / `+0x198` / `+0x19A` - the Seru-lock byte `+0x199` and the accessories survive. Detail in [`functions/minigames-debug.md`](../../functions/minigames-debug.md#801d0ed8). |
| Do the dome's hub screens run on frame counts? | resolved (no - they are fade / hold / fade envelopes) | `disassembly` | `DAT_801D1A80` and its siblings are `0..0x80` **brightness** levels, not durations (`slti 0x81` / `li 0x80` at `0x801CF944..0x801CF958`), and the two card holds end on `pad & 0xF4` (`0x801CFBE0`, `0x801CFFE4`) rather than on a timer. The tally arm tests the same mask a third time (`0x801CFD60..0x801CFD7C`) to latch the fast roll `DAT_801D1AB4`. A frame-count port ends the screens at the wrong instants and cannot be ended early by a button. See [`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md#the-hub-screens-are-envelopes-not-frame-counts). |
| Which dome chip seats does the AP-cost re-centring apply to? | resolved (both `x` seats, `+0x2` and `+0xA`) | `disassembly` | The term is `(cost - 30) * K[slot] / 2` with `K = DAT_8007B650 = [2, 1, 1, 0]` and truncate-toward-zero halving, applied to each of the record's two seat-x halfwords; anchors are `176 / 216 / 216 / 256` from `0x80076BBC`. `K` makes the arm chip grow away from the D-pad glyph between the pair. |

### The battle HUD's per-phase surfaces are the sub-draw script table

*Status:* resolved. Evidence: `disassembly`, corroborated by the handle lists of sixteen states.

Which readouts a battle frame shows (roster card, full-width pill, plaque, AP plate, target plaque,
move name) is not computed: it is a table of per-step element lists.

- The menu SM `FUN_801D0748` runs `FUN_801D388C(step)` on every `ctx[+0x06]` edge (`0x801D0EE4`,
  `0x801D109C`, `0x801D13F0`, `0x801D14C8`, `0x801D1658`, ...).
- `step` indexes `PTR_DAT_801F4D34`: fifty `[count][anim][panel]` + `count` x
  `(placement record, mode)` records in the battle overlay's rodata, walked at
  `0x801D4BA4..0x801D4CBC`. `anim = 1` hard-resets the handle list first, so the pairs are the whole
  screen.
- `FUN_801D8DE8(record, mode)` takes the record straight into `0x80076C10 + id * 0x18`. Mode bit 0
  picks the spawn seat (`+0x02/+0x04` or `+0x0A/+0x0C`) and the glide runs to the other; bit 1
  suppresses the glide (`0x801D92E0..0x801D93DC`).
- The action SM's openers are the `0x0C` seed (`0x801E2F24`: bar for a party target byte `+0x1DD`,
  panels for `8`) and the Item / Spirit pre-arm `0x3C` (`0x801E3DA0`); every close is in the `0x51`
  band (`0x801E6170..0x801E6364`).
- The item window's `0x64` "target strip" is record 7 again (step `0x12`: `07/0`, `34/1`), and its
  packet-pinned pens are the ring bar's seat for seat - the port draws the bar there and the item
  window keeps only its breadcrumbs.
- Each `mednafen` state's `ctx[+0x1074]` walk agrees element for element; the disc-gated
  `crates/engine-scene/tests/battle_hud_subdraw_disc.rs` holds the port's constants to the table's
  bytes.

The resulting rule (card at the round prompt and while a window is browsed, pill in the ring and the
target steps, nothing during a party attack on a monster, the target's pill during a monster cast) is
on the owning page:
[`battle.md`](../../../subsystems/battle.md#the-per-phase-rule---what-the-sub-draw-script-builds).

### The combo counter's glide is placement record 80's

*Status:* resolved. Evidence: `capture` (the live glide record); the stepper by `disassembly`.

- The `HIT` / `TOTAL` / `DAMAGE` cluster hangs off screen-element record 80: seat A `(328, 170)`,
  seat B `(168, 170)`, opened at mode 0 and closed in the `0x51` band (`FUN_801D8DE8(0x50, 1)` at
  `0x801E6360`, gated on the damage finisher's `_DAT_8007BD14`).
- `battle_melee_hit_spark` carries the glide record live at `ctx[+0x11B4 + slot * 0xC]`: total `0x10`,
  elapsed `0x0C`, start `(328, 168)`, target `(168, 168)`, handle at `x = 208` - the `+40` every packet
  of the cluster shows against the settled seats of `player_steal_skeleton_banner`.
- `FUN_801D9BBC` steps it linearly (`start + (target - start) * elapsed / total`, snap on arrival), so
  the cluster slides 160 px in over sixteen frames.

Port: `engine-battle-vm::battle_value_readout::combo_slide`.

### The chrome `kind` byte is an index into the widget-class table

*Status:* resolved. Evidence: `disassembly` + `capture`.

A [screen-element](../../memory-map.md#0x80076c10---one-table-three-names) record's `+0x0E` byte is a
**record index into the widget-class table** at `0x800732A4`; the record is the sprite the element is
framed in.

- **Dispatcher.** `FUN_8002C69C` (`ghidra/scripts/funcs/8002c69c.txt`, the `POLY_FT4` / `SPRT`
  emitter) reads the kind out of `gp+0x14C`, multiplies by `0x0C` (`sll`/`addu`/`sll` at
  `0x8002C7A0..0x8002C7AC`) and adds `0x800732A4`.
- **Exact join.** Every kind byte, high and low, on all 103 initialised placement records names a real
  widget record.
- **It is a pair.** `+0x0E` and `+0x0F` are both indices; they are equal on all but five records,
  where the pair reads `(gold, blue)`.
- **Chain field.** Widget `+0x02` is a **signed** hop (`lb v1, 0x2(s7)` at `0x8002FF00`, added into
  the index and re-entered at `0x8002C780` unless zero), which is why one kind draws a whole readout.
  Walking the `0x2B` chain against the bar's own pen `(16, 192)` reproduces `(80, 194)`, `(136, 188)`,
  `(192, 194)`, `(240, 188)` - the four seats the packet walk measures.

| Kind | Widget record | What it is |
|---|---|---|
| `0x01` | `(192, 0)` 16x20, sub-palette 4, class 3 | blue plate body - the command chips |
| `0x02` | `(192, 64)` 16x20, sub-palette 12, class 3 | carved-gold plate body - the name plaque |
| `0x03` / `0x04` / `0x44` | class 0, tile-set 0 | the rectangular gold 9-slice window |
| `0x07` | chain `0x07 → 0x08 → 0x09` | a roster panel: `HP` row, `MP` row, 102x48 plate |
| `0x2B` | chain `0x2B → 0x2C → 0x2D → 0x2E → 0x2F` | the active-actor bar's two label / separator pairs, then its plate |
| `0x33` / `0x34` / `0x35` | the panel chain plus the status marker | the three roster panels, one kind per party slot |

The panel placement records (6, 78, 79) carry kind `0x07`; `0x33` / `0x34` / `0x35` are the sibling
kinds that add the level / status marker, special-cased at the head of `FUN_8002C69C` into
`FUN_8002C2E4(slot)`.

Parser `legaia_ui_formats::ui_widgets`, disc oracle `crates/ui-formats/tests/ui_widgets_real.rs`. Owning page
(layout, classes, chains, palette decode):
[`battle.md`](../../../subsystems/battle.md#the-widget-class-table---where-every-chrome-sprite-comes-from).

### The element-badge palette selector

*Status:* resolved. Evidence: `disassembly` + `capture`.

The selector is the badge record's own palette byte.

- Each badge is a widget record (`0x8B..=0x92`, `20 x 12` at a 32-texel pitch from `u = 6` on row
  `v = 192`) whose `+0x03` palette byte is `0x40 + index`.
- Bit 6 of that byte switches both draw routines onto a second CLUT decode,
  `fb_y = 498 + ((b & 0x3F) >> 2)`, `fb_x = 896 + (b & 3) * 16` - a 4-wide by 2-tall block of
  sub-palettes (low two bits pick the column, the next two the row). The decode is
  `((((b & 0x3F) >> 2) + 0x1F2) << 6) + 0x38 + (b & 3)` at `0x8002C5E0..0x8002C604` in `FUN_8002C488`, and
  the same sequence at each of `FUN_8002C69C`'s packet sites (`0x8002C8B8`, `0x8002C97C`, ...):

```text
badge i -> palette 0x40 + i -> CLUT ( 896 + (i % 4) * 16 , 498 + i / 4 )
```

- That reproduces all four captured pairs from the disc alone: `u = 6` with `(896, 498)`, `38` with
  `(912, 498)`, `166` with `(912, 499)`, `230` with `(944, 499)`.
- The `v = 208` "winged" strip is a **separate** set of eight records (`0x94..=0x9B`), `28 x 12` from
  `u = 2`, on the second CLUT block (`0x48 + index`, rows 500 / 501). Record `0x9B` reads `v = 192`,
  so the eighth wide badge samples the square-framed art on the plain row while its seven siblings
  sample the winged row; the winged eighth badge exists in VRAM and no record selects it.

### The status-element badge sheet (`0x18..=0x20`)

*Status:* resolved. Evidence: `disassembly` + `capture`.

The nine ids `FUN_8002C2E4`'s exclusive ladder emits are widget records `0x18..=0x20`: 48x16 cells in
a two-column block on the resident system-UI sheet (VRAM page `(896, 256)`), each on its own row-511
sub-palette, drawn by `FUN_8002C488` at the caller's seat with no bias. The ladder is the
`li a2` chain `0x8002C39C..0x8002C464` into one `jal 0x8002C488` at `0x8002C468`, tested in this order:
HP `+0x6CE == 0` (`0x20`), then status `+0x6F6` bits `0x4`, `0x400`, `0x800`, `0x380`, `0x78`,
`0x1000`, `0x2`, `0x1`; the first hit wins. The decoded art is a **word
tag**, not an icon, which confirms the ladder's per-bit assignment independently of the
accessory-guard derivation
([`accessory-passive-table.md`](../../../formats/accessory-passive-table.md#status-guard-clear-masks)).

| Sprite | Mask | Cell | Sub-palette | Reads |
|---|---|---|---|---|
| `0x18` | `0x0001` | `(0, 48)` | 9 | `Venom` |
| `0x19` | `0x0002` | `(48, 48)` | 10 | `Toxic` |
| `0x1A` | `0x0004` | `(48, 80)` | 16 | `Stone` |
| `0x1B` | `0x0078` | `(48, 112)` | 14 | `Rot` |
| `0x1C` | `0x0380` | `(0, 96)` | 17 | `Rage` |
| `0x1D` | `0x0400` | `(0, 64)` | 11 | `Numb` |
| `0x1E` | `0x0800` | `(0, 80)` | 15 | `Sleep` |
| `0x1F` | `0x1000` | `(48, 64)` | 13 | `Curse` |
| `0x20` | HP `== 0` | `(48, 96)` | 18 | `Faint` |

- The zero-HP arm reading `Faint` shows the KO test and the bit ladder are one selector over one
  sheet.
- The block's tenth cell (`(0, 112)`) is other art; there is no tenth badge.
- Row 511's sub-palette strip is wider than the sixteen the chrome plates use: these badges alone
  reach index 18, i.e. VRAM x 288.

### Battle face-stamp issuing site

*Status:* resolved. Evidence: `capture`.

The facial-texel overwrite is the per-frame **facial animator `FUN_8004C7B4`**, called from the
render-node update with the clip's frame cursor (Terra skipped).

- Action-entry facial tracks at `+0x8C` (eyes) / `+0x98` (mouth) select frames from static
  per-character SCUS tables, stamped by `MoveImage` every frame.
- Pinned live across a battle entry (`karisto_sol_pre_encounter` + the MoveImage trace probe).
- `FUN_8004CCD4` is **not a stamp**: it is the equipment mesh-variant swap (same caller + guards,
  re-run per ghost by the arts trail renderer), driven by the entry's third track at `+0xA4`; retail
  windows Noa-only.

Owning page: `battle-data-pack.md` § Facial animation tracks + § Equipment-variant track.

### Battle party meshes = **assembled from the player battle files** (PROT 1204 = Baka Fighter / default-equipment sibling)

*Status:* resolved (static chain + byte-verified)

A main-game battle renders each party member from a **merged TMD assembled at battle setup** out of
that character's player battle file (`data\battle\PLAYER<n>`, extraction 0863..0866), one section per
equipment slot selected by the equipped item ids (char record `+0x196..+0x19A`). Textures and the
palette come from the same file. PROT 1204 is the Baka Fighter / default-equipment sibling, not the
runtime source, and battle does not reuse the field pack 0874 section 0.

**Assembly chain**

- `FUN_80052770` case 4 (section select: an equipment-id-matched entry or the `id == 0` separator =
  unequipped default) → `FUN_80052FA0` (assembler, blob at `ctx+0x50`) → `FUN_800536BC` x5 (object
  splice; `nobj += section_nobj`, bone-id byte per object, surplus objects tagged = equipment visual
  meshes) → `FUN_80053898` (retag 200 / 201 / 100+, attach bones at `blob+nobj`, sort) →
  `FUN_800513F0` registers `blob+0x18` into `DAT_8007C018[slot]`.
- `nobj` 15 → 17 is the weapon + Ra-Seru sections' extra objects (not `FUN_8001EBEC`, which only
  toggles a pose transform).
- Byte-verified in the full-party Gobu Gobu save: `DAT_8007C018[0] = ctx+0x50+0x18` exactly,
  `nobj = 17`, bone bytes `[0..14,200,201]`, attach `[5,8]`, and all 17 vertex pools found in
  PLAYER1's sections with equipment-selective matches. Only 12 of Vahn's 17 pools match 1204 (the
  default-equipment geometry, byte-shared); the 5 equipped-variant objects (Hunter Clothes body x2,
  Survival Knife piece + extra, the Ra-Seru piece) appear only in the player-file sections.
- Baka Fighter loads PROT 1204 (`overlay_baka_fighter` loads `data\field\other5.lzs` + PROT
  1205 / 1206, debug `"OTHER5 %d %d"`): the same characters with default equipment. Field-pack
  distinctness: `battle_char_pack_real::battle_pack_is_distinct_from_field_pack`.

**Install into `DAT_8007C018[0..=2]`**

- Static SCUS, through the generic registrar `FUN_80026B4C` (store `0x80026BA8`), from two battle
  state handlers reached by indirect dispatch (so a static cross-reference on `0x8007C018` finds no
  writer): `FUN_800513F0` (lead / active actors - `tmd_register(*(actor+0x50)+0x18, 0)` in a
  `while<3` loop over the active-actor table `0x801C9360`, right after the `FUN_80052FA0` palette
  decode) and `FUN_800542C8` (additional members - loop bounded by `*(rec+0x4a)`,
  `tmd_register(*(*rec+4), 0)`).
- The battle loader `FUN_800520F0` registers PROT `0x36a` (`etmd.dat`) into the *effect* window
  `DAT_8007C018[3..]`, not the party slots.
- Capture: write-watchpoint on `DAT_8007C018[0..2]` across the auto-starting Queen Bee field →
  battle transition
  ([`autorun_battle_party_mesh_install.lua`](../../../../scripts/pcsx-redux/autorun_battle_party_mesh_install.lua)):
  all three installs fire at `game_mode 0x15`, and the pointers byte-match the battle form (Vahn →
  `0x80165F48`). Dumps `funcs/800513f0.txt` / `800542c8.txt`; trace in `funcs/8002541c.txt` /
  `800198e0.txt` / `800520f0.txt`.

**Player-file load**

- `"data\battle\PLAYER1"` is a dev-tree label, not an ISO9660 file: the retail open `FUN_800608f0`
  is a `trap` stub, so `FUN_800558fc` always takes its debug branch → `FUN_8003e8a8(char+0x360)`
  reads `toc[idx+2]` (in-RAM PROT TOC `0x801C70F0`) as a sector offset into PROT.DAT.
- Raw `0x361..0x364` (Vahn / Noa / Gala / Terra) = PROT.DAT `0x36E8000` / `0x3791000` / `0x3828800`
  / `0x3897800` → extraction 0863..0866 (raw index - 2). Extraction 0861 / 0862 are 1-sector stubs
  whose over-read tail begins Vahn's file `0x1000` in, so a match against the "0861 window" is the
  same bytes.

**Textures and relocation**

- Texels upload from the player files' per-section texture pools at the static rect table
  `0x800775B8` (`FUN_80052FA0` → `FUN_80053B9C` LoadImage front-end): >= 99.6% band reproduction
  against clean full-party battles. The 1204 atlases match only 73-98%; the shortfall is the
  equipped-variant texels. See
  [`battle-data-pack.md` § Texture-pool VRAM placement](../../../formats/battle-data-pack.md#texture-pool-vram-placement).
- At battle entry every prim's TSB + CBA is rewritten into a packed per-slot runtime band; the CBA
  column is preserved and a character's two disc rows collapse to one runtime row (one 256-colour
  palette per character):

  | Char | Disc pages, rows | Runtime pages, row |
  |---|---|---|
  | Vahn | (640,0) / (704,0), rows 490 / 491 | (512,256) / (576,256), row 481 |
  | Noa | (640,256) / (704,256), rows 492 / 493 | (640,256) / (704,256), row 482 |
  | Gala | (512,0) / (576,0), rows 494 / 495 | (768,256) / (832,256), row 483 |

- Disc sub-CLUT use: Vahn 0,1,4,5 / 0,1,7,8; Noa 0,1,2,5,6,7 / 0,3,4,8; the two auxiliary 1204
  meshes use row 496 page (448,256) and row 497 page (512,256). The disc TSB / CBA are the authoring
  layout Baka Fighter uses directly; walked as-is in a normal battle the mesh renders incoherently.
  Evidence: the runtime TMD dumped from a clean battle save (`flags=1`, absolute pointers; convert
  `p → p - base - 12`) renders the correct characters from the save's VRAM.
- The texpage → CLUT-row table `0x8007BEC0` (32 x u16, written by `FUN_800198E0` as
  `table[texpage & 0x1f] = clut_row`) is the **scene** renderer's; rows 490..497 hold scene
  environment palette shared by a scene's field and battle modes, not party palette.

**Palette**

- A battle-allocated resident block per character, DMA'd to rows 481 / 482 / 483: contiguous at
  `0x800ebee8` / `0x800ec0c8` / `0x800ec2a8` (Vahn / Noa / Gala) in a clean full-party save, stride
  `0x1E0` = 15 x 16-colour sub-CLUTs, one per disc mesh object. It sits at `arena_base + 0x4048`;
  the work arena is zeroed at load by the `sw $zero` loop at SCUS `0x80055F14`
  (`base = *(0x8007BD3C)`, `0x1e8d` words).
- Character-intrinsic and produced at battle load: absent in name-entry / front-of-Tetsu /
  load-initiating saves, present as a single copy once the battle is up, byte-identical between the
  Tetsu and Drake fights.
- Assembler `FUN_80053B9C` (per-colour store `sh a0, 0x894(v0)` at `0x80053C6C`; write-watchpoint
  `autorun_battle_palette_writer.lua`, clean Tetsu fight): copies a source CLUT struct
  `[u16 base][u16 count][BGR555]` to `dst = arena + slot*0x1E0 + (base+idx)*2`, OR-ing `0xFFFF8000`
  (STP / bit 15) onto every non-zero colour. Source pointer
  `s0 = *(*(0x801C92F0)+8) + per-char-off`, a transient `0x800Dxxxx` buffer filled by the LZS decoder
  `FUN_8001A55C` (write-watchpoint on the struct header `0x800D6C98`).
- So the disc form is LZS-compressed and bit-15-**clear** (`0x1D40...`) while the runtime form is
  bit-15-**set** (`0x9D40...`): the palette exists nowhere verbatim, compressed or not (`lzs-decode
  find` over every PROT entry, SCUS and `init_data`; 6372 strict TIMs; LZS output windows to 24 KB).
- Source records: the player file is self-describing relative to `record[0]` (header offsets,
  `[id, running_a, size]` descriptor entries, `id == 0` = section separator), with 5 sub-records
  scattered on disc at `sec_base = rec0 + align_up(recbase - rec0, 0x2000)` (a `0x1000` alignment
  fits Vahn and Noa but lands Gala's subs on a zero-padded `0x7000` block). The `0x2000` stride seen
  in RAM is only the loader's staging buffer. Layout on the owning page.
- Decode: `FUN_8001A55C`'s first argument is an **output-byte budget** (decremented per literal and
  per match-copied byte; loop `while budget > 0`). One `psx_lzs::decompress(stream, budget)` per
  record, with `record[0]` + the 5 staged sub-records decoded into one work buffer as `FUN_80052FA0`
  does, reproduces Vahn's palette byte-exact in all 3 bands: `base=0x00` = `record[0]`'s CLUT B,
  `base=0x40` = sub#0's trailing CLUT, `base=0x70` = sub#4's trailing CLUT. A budget-less decode runs
  into the next record (29/32 with 3 diffs).
- Noa = PROT 0864, Gala = PROT 0865, by matching each `record0` CLUT against full-party battle VRAM:
  Noa → row 482 98%, Gala → row 483 100% (the 1-2% misses are equipment patches in late-game
  captures). Gala's bands at `0x00` / `0x30` / `0x50` / `0x80` cover all mesh columns. Party order
  from the names at `0x80084708 + n*0x414 + 0x2A7`. Probe `autorun_clut_decode_capture.lua` captured
  the 5 sub-record streams.
- Distinctness: only 10 of Vahn's 130 battle-novel colours (0 of Noa's / Gala's) are in any
  field-pack CLUT; 146 of Vahn's 256 runtime colours are in no CLUT the 1204 pack ships (bundled
  row-492 CLUT vs retail row 492 = 0/256).
- Parser `legaia_actor_formats::battle_char_palette` (`find_record0` + `parse_record` + `collect_palette`:
  record0 CLUT A / B + each separator's `id=0` trailing CLUT + the final record, filtered to the
  columns the mesh samples; STP bit set on upload); disc-gated `battle_char_palette_real` (byte-exact
  against extraction 0863 with `record0` at file offset 0) and
  `noa_gala_collected_palettes_cover_mesh_columns`.

**Port**

- Assembly `legaia_actor_formats::battle_char_assembly`; palette `legaia_actor_formats::battle_char_palette`; PROT
  1204 `legaia_actor_formats::battle_char_pack`. The web viewer's `battle_char_mesh_cba_tsb` returns the
  nominal disc CBA, which is the right pairing for the 1204 authoring-layout (Baka form) render.

**GPU upload path and battle-init reads**

- Scene TIM upload: `FUN_800520F0` (battle loader) → `FUN_800198E0` (per-TIM uploader) →
  `FUN_800583C8` (PsyQ `LoadImage`) → `FUN_8005A1C0` (GPU-queue enqueue, op-type 8 = `FUN_80059BD4`
  via handler table `0x80078D0C`) → ring `0x801C9590` → `FUN_8005A4A0` (once-per-frame flush) →
  `FUN_80059BD4` (GP0 `0xA0` / DMA2; `a0 = RECT{x,y,w,h}`, `a1 = src_ptr`). See
  [`functions.md`](../../functions.md).
- Battle-init disc reads are party-independent (PCSX-Redux, Vahn-only vs full-party: byte-identical
  raw-TOC index set; raw → extraction is -2): monster `0x365` → 867; conditional stream + `etim` +
  `etmd` `0x367/8/9` → 869 / 870 / 871; `efect` `0x36B` → 873; `readef` `0x380` → 894; overlay
  `0x384` → 898; `0x37A` → 888; music raw 1016; field-scene re-read `0x5A` → 88. The player files
  stream earlier and no character-CLUT read fires at battle entry.
- Scene-side facts from the same captures: a map01 battle uploads CLUT rows 488 / 490 / 495..499 and
  character image pages 512 / 576 / 640 / 704 / 768 / 832 / 864 / 960 at y=0 through `FUN_80059BD4`;
  the row-490 source is the resident field-scene buffer (`0x800E9690`). `map01` / `map02` sec0 carry
  row 490 as a flag-`0x80000008` 256x1 TIM, whose reserved high bit makes `parse_strict` reject it.
  Per-scene row-49x 16x1 CLUTs (35 scenes incl. town01) are field-actor palettes.
- Not the party palette source: scene-bundle sec0 CLUTs (0400_doman rows 488-492, 0061_dolk, PROT
  1200 `other4` rows 490-494 are field-form / other-pack palettes), the 1204 bundled CLUTs
  (1204 / 1205 / 1206 are uncompressed copies of the same authoring defaults), or a `town0c`
  scene-bundle LZS stream at `0x23430` (that write is the scene bundle decompressing into the shared
  work arena: `0x800ebee8` held `0x7965481F`, not the Vahn palette `0x409d...`).
- Capture tooling:
  [`autorun_clut_upload_hook.lua`](../../../../scripts/pcsx-redux/autorun_clut_upload_hook.lua) and
  [`autorun_clut_upload_watch_live.lua`](../../../../scripts/pcsx-redux/autorun_clut_upload_watch_live.lua)
  (per-upload `(rect, src)` capture),
  [`autorun_clut_uploader_pc.lua`](../../../../scripts/pcsx-redux/autorun_clut_uploader_pc.lua)
  (read-watchpoint that pinned `FUN_80059BD4`),
  [`autorun_find_clut_decode.lua`](../../../../scripts/pcsx-redux/autorun_find_clut_decode.lua)
  (LZS-output scanner),
  [`autorun_battle_char_clut_source.lua`](../../../../scripts/pcsx-redux/autorun_battle_char_clut_source.lua)
  (disc-read logger) + [`map_clut_disc_reads.py`](../../../../scripts/pcsx-redux/map_clut_disc_reads.py).

Owning pages: [`battle-data-pack.md`](../../../formats/battle-data-pack.md),
[`character-mesh.md` § Battle form](../../../formats/character-mesh.md#battle-form---assembled-from-the-player-files).

### The battle-intro enemy-name banner

*Status:* resolved - the question had a false premise.

No placement record raises it: the flow-`0x0A` composer `FUN_801D9D3C` (sole reference in the corpus:
the `jal` at `0x801D0DFC`) lays the labels out itself and hands each to the text-actor spawner
`FUN_8003541C` with immediate geometry.

- One label per distinct monster group: id = group index `0..=3`, class `0`, kind `3`, pen
  `(laid-out x, 48)`, box `measured width x 12`.
- The only placement-table field the intro touches is record 67's `+0x14` string-pointer cell (the
  back-attack / pre-emptive line), drawn under id `4` at pen `(16, 12)`, 288 wide, as literals.
  Record 67 proper is opened only afterwards, by the post-intro sub-draw, under its `+0x01` id
  `0x2B`. The disc `w = 0` width overwrite belongs to record 68 (spawned at the measured name
  width), not to the intro.
- Capture (`scripts/pcsx-redux/autorun_battle_intro_banner.lua`, breakpointing the spawner and the
  teardown sweep `FUN_800355F0`, walking the text-actor list at `gp[+0x148]`): an ambush raises
  `Queen Bee` at `(176, 48)` 55 wide, `Killer Bee * 3` at `(78, 48)` 79 wide and `Ambushed!` at
  `(16, 12)` 288 wide, all from `$ra` inside the composer, held for 120 frames; an ordinary
  encounter raises two labels for 90 frames and no line. Nothing glides - the composer calls neither
  `FUN_801D8DE8` nor the glide `FUN_801DB7B0`.
- One monster suppresses the banner: monster-slot-0 id `0xB5` (evolved Cort) skips the composer and
  parks `ctx[+0x06] = 0x0C`, which the flow ladder at `0x801D0C84` has no arm for; the boss stage
  module moves it on (see [The evolved-Cort flow park](casts-films-arts.md#the-evolved-cort-flow-park)).

Owning page: [`battle.md`](../../../subsystems/battle.md#the-battle-intro-enemy-name-banner) (full law,
naming rule and seat arithmetic).

### The dome panel-still arming

*Status:* resolved - a generic battle-end teardown, not a dome condition. Evidence: `disassembly`

- `ctx[+0xC] = 1` is written at `0x800474CC` in the per-frame anim-node tick `FUN_80047430`, for an
  enemy node (`node[+0x5A] >= 3`) under `gp[+0xA48] & 0x80` and `gp[+0x9F4] != 0xB5`, together with
  `node[+0x10] |= 8`.
- `ctx[+0xC]` is a three-value teardown machine: `1` frees the actor table and writes `2`; `2` ticks
  `FUN_80025358`, which stages PROT 0978 into the freed space - from three sites (`0x8004E65C`
  escape, `0x8004F82C` victory tail, `0x80056428` in `FUN_80056208`).
- `ctx[+0x7] == 0x67` is only the successful-escape hold written by case `0x66` of `FUN_801E295C`.
- Open: what *draws* the still.

Owning page: [`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md#what-arms-the-load).

# Settled threads: Battle - HUD, banners and minigame screens

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page covers what the battle screen draws besides the 3D scene (names, gauges, banners, badges
and captions), and the screens of the Muscle Dome and the slot machine. A *seat* is a fighter's
place in the battle (0..2 party, 3 and up enemies), and `ctx` is the battle's main memory block.
The Muscle Dome's *hub* is the set of screens between its fights. A *still* is a saved state used
as one frame of the picture comparison, and its *score* is the share of matching pixels (`1.000` =
all). A *packet* is one drawing command for the GPU, and the *ordering table* (OT) decides their
order. `dt` is the number of vsyncs per frame.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Battle HUD surfaces by phase](#battle-hud-surfaces-by-phase)
- [Movement of the combo counter](#movement-of-the-combo-counter)
- [The `kind` byte of a HUD widget](#the-kind-byte-of-a-hud-widget)
- [The element-badge palette selector](#the-element-badge-palette-selector)
- [The status-element badge sheet (`0x18..=0x20`)](#the-status-element-badge-sheet-0x180x20)
- [Battle face-stamp issuing site](#battle-face-stamp-issuing-site)
- [Source of the battle party meshes](#source-of-the-battle-party-meshes)
- [The battle-intro enemy-name banner](#the-battle-intro-enemy-name-banner)
- [The dome panel-still arming](#the-dome-panel-still-arming)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| Why did the engine still show the name "Thunder Blast" on the last frame before the results of a lost battle? | resolved (retail removes the label when it clears the list of HUD elements) | `disassembly` + `capture` | When action state `0x51` ends an action, it clears the element list (`FUN_801D99BC` at `0x801E6170`) and then lets some elements slide out with mode `1` (`0x801E6178..0x801E6204`). The label (records 76 / 77, opened in state `0x28` with `FUN_801D8DE8(0x4C, 0)`) is not one of them, so it is gone until the next action opens it. The port hides it under the same condition (`BattleState::action_hud_wiped`, `engine-battle-hud::battle_move_name`), and `battle_jou_party_wipe_results_retail` scores `image` `1.000`. |
| What draws the speed lines behind an art's banner? | resolved (a fixed fan of rays; the capture was wrong about its position, not about a `rand()`) | `capture` | It is code `45` of the effect-script table (record `0x801F5628`, library mesh `13`; codes `10`, `46`, `47` are similar), which `FUN_801DEA50` places at the actor's facing plus `0x800`. Its program sets a colour, a lane, a brightness rate and a wait, and stops. Nothing moves it: both ordering tables of `minigame_muscle_dome_retail_skeleton_hyper_arts` have the same eleven `POLY_GT3` pairs at two camera depths. Placed with the pose from RAM, the frame scores `.980`. [retail-compare](../../../tooling/retail-compare.md#battle-states) |
| Where does the battle HUD read a maximum MP of zero? | resolved (from the seat's own `+0x152`; the port does the same) | `disassembly` + `capture` | Battle init copies the maximum from the record to `+0x152` (`FUN_80053CB8`, `0x80053E50..0x80053E58`; for a monster from its record `+0x10`, `FUN_80054CB0` `0x8005518C`). Every reader in battle uses the seat's value: the MP colour (`FUN_80046A20` `0x80046B74`, `FUN_801D8DE8`), and the item code's limit and validity test through their actor tables. In the dumped code only two attacks set it to zero, Lapis Wave (`0x801F6D1C`) and Fatal Decision. Nothing restores it or copies it back to the record. `battle_deene_lapis_strike` shows `0/0` on every seat in both games. [`battle.md`](../../../subsystems/battle.md) |
| What do the two templates for Baka Fighter's hit effect create? | resolved (an animated sprite and two meshes) | `disassembly` | Templates A (`0x801DB8FC` / `0x801DB960`) are sprite quads from op `0x23` (`FUN_8002A5A4`) that go through 16 pictures. Templates B (`0x801DBBA4` / `0x801DBBD4`) are stage TMDs 1 / 2 (`gp[+0x754]` set to zero at `0x801CF1B0`), which fade through `+0x78` from `0x1000` with an additive colour word. Port `engine-minigames::baka_impact_fx` ([minigame-baka-fighter.md](../../../subsystems/minigame-baka-fighter.md#the-round-start-cameo)). |
| Where is the plate with the target's name drawn? | resolved (placement record `0x29`, centred at `x = 0xE8`) | `disassembly` + `capture` | `FUN_801D5854` (`0x801D5B08..0x801D5BAC`) measures the name (`jal 0x80035F04`) and puts the box at `x = 0xE8 - w/2`, or at `0x130 - w` if it would go past `0x130`, on row `162`. The box starts at `max(x + 0x80, 0x148)` and slides in. In `party_basic_attack_vs_gobu_gobu` "Gobu Gobu" is `55` wide and stops at `(205, 162)` ([`battle-action.md`](../../../subsystems/battle-action.md#the-target-select-plaque-record-0x29)). |
| What does the dome hub draw on the first visit, and in what order? | resolved (the course card over the title picture; the packet added last is drawn first) | `disassembly` | Hub states 4 / 5 call the course card `FUN_801D042C` (six corner draws from records `5 + course` and 8), and state `0x14` brightens nothing on a first visit. `FUN_801D1610` is a subtractive `POLY_G4` (tpage `0x46`, ABR 2). Everything in the hub is linked at OT slot 3 through `FUN_8003D2C4`, which puts the newest entry first, so the last packet is drawn first. Retail clears the semi-transparency byte of record 4 before each face (`sb zero,0x176b` at `0x801CFAF8`) ([`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md)). |
| What does each hub state draw on the first visit to the dome? | resolved (the course card, the title picture and a background that brightens) | `disassembly` + `capture` | States 4 / 5 draw the course card `FUN_801D042C` over the title picture. State 2 raises the background's brightness by `4 * dt` while the first card fades. State 6 lowers it and starts loading the battle (`0x801CF9E4`, `0x801CFC48`). Only state `0x15` draws the ROUND banner `FUN_801D02F0`. |
| What is on the dome's results screen? | resolved (six rows; the HP total is between lanes 2 and 3) | `disassembly` | The rows are `[lane0 pending, lane1 pending, lane2 pending, the HP accumulator 0x801D1AC8, lane3 pending, the running tally 0x80084440]`, with brightness per lane `[0, 1, 2, 0, 3, 3]`, which is four steps and not six. They are drawn by `FUN_801D1308` -> `FUN_801D050C`, whose brightness is **not limited**. The limit `0x100 -> 0xFF` at `0x801D08FC` belongs to `FUN_801D08EC`, a similar routine that no row uses. `FUN_801D1184` forms the base `0x801D` again in another register between the product and the store (`0x801D11E0` / `0x801D11F0`), so `0x801D1ACC` is the lane for the round. |
| Which value does the dome give `0x8007BAC0` before it tests any story flag? | resolved (`1`) | `disassembly` | `sw $s2` at `0x801CEB8C` stores it; `$s2` was set to `1` forty-three instructions and three `jal`s earlier. This is course 0 without forbidden commands. The values `0x101` / `0x111` / `0x321` are stored only when one of the three flags is set, so `0x100` is not part of every start value. |
| Where is the far corner of the quads that show numbers in retail? | resolved (on the last texel, **inclusive**) | `capture` | Retail's quads name the last texel and not the one after it: 31 against 31, 47 against 47, 55 against 55 over the sampled frames. An exclusive corner makes every quad one texel too wide. With the inclusive corner there is no gap between digits. |
| What does the banner that counts in the dance draw? | resolved (a sprite, 160 x 32) | `disassembly` | It is record 0 of the 20-byte HUD table at `0x801D46CC`: position `(0x48, 0x90)`, texture cell `0xA0` x `0x20`, CBA `0x7D0A`. `FUN_801D2F38` halves the cell at the scale `0x1000` that its caller passes (`(w * scale) >> 13` at `0x801D3180..0x801D319C`) and centres the result. Reading `+0x0A` as half the size would give 320 x 64. It is not text. Its animation changes once every three vsyncs. |
| Does `FUN_801D0748` run only the Muscle Dome's fights? | resolved (**no**, it runs the rounds of every battle) | `disassembly` + `capture` | It has exactly **one** `jal` in `SCUS_942.54`, all overlay images with a known base and all raw PROT entries: `0x80047014`, in the SCUS battle frame driver `FUN_80046A20`, without a test before it, continuing at `0x8004701C`. Three battle states outside the dome call it 350 / 313 / 255 times in 700 vsyncs each, always with `ra = 0x8004701C`. See [`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md). |
| What draws the picture of the dome's ringside that is stored in VRAM at `(384, 0)`? | resolved (`FUN_801D00F8` in the hub overlay, PROT 0977) | `disassembly` + `capture` | It draws two `POLY_FT4` quads: tpage `0x106` over screen `(0,-20)-(192,220)` and `0x109` over `(192,-20)-(320,220)`, from VRAM `(384, 0)..(704, 240)`. The word `*(0x801D1A7C)` is the brightness of all three colours, and at zero nothing is drawn. The code never contains `384`: a textured primitive names VRAM through its page index, `384 / 64 = 6`, so a search for `0x180` finds nothing. See [`ringside-still.md`](../../../formats/ringside-still.md#what-draws-it). |
| What sets `_DAT_801D1AE0`, which decides whether the ringside picture is drawn? | resolved (the arena's start code, when the hub is **entered again**) | `disassembly` + `capture` | The end of a match does not set it. `FUN_801CEA6C` tests the arena word `_DAT_8007BAC0`. On a first entry (op `0x3E` leaves the word clear) it stores `0` at `0x801CEB54`, and on every later one `1` at `0x801CEC04`. In a walk into the arena over 3600 vsyncs the drawing routine is called 79 times and takes the six-tile branch every time. In a natural run with three visits, RAM has `1`, hub state `0x0A` and brightness `8` at the second and third visit, and both packets of the picture (`0x2C080808`) are in the primitive pool. [`ringside-still.md`](../../../formats/ringside-still.md#on-a-natural-re-entry) |
| What selects the banner of an art (NEW, HYPER, MIRACLE, SUPER) in `ctx[+0x28B]`? | resolved (SCUS `FUN_8004AD80`; its writes are not alternatives) | `disassembly` | Every store that sets it is there; `0x801E263C` in the reader `FUN_801E2524` clears it. `0x8004B774` (`3`), `0x8004B80C` and `0x8004B87C` (`2`) are in the code for `actor[+0x1DA] == 0x1A`, the start of a special art; `0x8004ADDC` adds `4` for the matching seat. After `0x8004B774` the code continues at `0x8004B7D8`, where a read of the array `0x801F6990` (`0x8004B804`) overwrites the `3`. The values are `1` NEW (mark of a first use), `2` HYPER (default), `3` MIRACLE (`ctx[+0x28D + slot]`), `4` SUPER (mark of a super art). [Details](../../../subsystems/battle-action.md#the-raiser-and-why-its-three-writes-are-not-alternatives) |
| How bright is the ringside picture when the hub is entered again? | resolved (`*(0x801D1A7C)`, which changes over six hub states) | `disassembly` | Entering again starts hub state `0x0A` at `0x801CEE2C` and sets the brightness to zero at `0x801CECD0`. State `0x0A` raises it by `4 dt` to `0x80`. `0x0B` lowers it by `2 dt` to `0x40` while results lane 0 is at its limit, and `0x0C` holds it. `0x14` raises it by `4 dt` to `0x80`, only when the word above is `1`; `0x15` holds it under the ROUND banner; `0x16` lowers it by `2 dt` to `0`. The states are in the hub's 51-entry table at `0x801CE990`. [`ringside-still.md`](../../../formats/ringside-still.md#on-a-natural-re-entry) |
| How does the banner at the start of a battle name several monsters of one kind? | resolved (it drops the last character and appends `* N`) | `disassembly` | For a repeated species the label loses its last character, the letter of the individual, and `strcat` (`0x801D9E60`) appends the string at `0x801CECA8`, which gives `Killer Bee * 3`. The banner is left out when the first monster id is `0xB5` (`0x801D0DF0`). Engine: `battle_hud::battle_intro_names`. |
| Which objects of the stage model does the battle background draw? | resolved (all except object 1; it is not "only object 0") | `disassembly` + `capture` | Setting up the background changes its list of objects. Each background actor has its own `0x9c` part table at `+0x44` (allocated at `0x80021184`), and `0x80051ad4..0x80051bac` does `count -= 1` and one shift `entry[i] = entry[i+1]` from index 1. Object **1** is dropped and the rest stays, if `_DAT_8007b64b == 0`. For stages with two objects this equals "draw object 0", but the seven stages with four keep sky, mountains and the ring of ground. See [battle.md](../../../subsystems/battle.md#object-1-is-dropped). |
| What does each value of the byte pair at `+0x0E` of a screen element select? | resolved (it is an index into a table, not a list of styles) | `disassembly` + `capture` | [details ↓](#the-chrome-kind-byte-is-an-index-into-the-widget-class-table) |
| What selects the palette of an element **badge**? | resolved (the palette byte in the badge's own record) | `disassembly` + `capture` | [details ↓](#the-element-badge-palette-selector) |
| What are the status badges `0x18..=0x20`? | resolved (nine words of 48x16; which status each stands for was confirmed in a second way) | `disassembly` + `capture` | [details ↓](#the-status-element-badge-sheet-0x180x20) |
| What draws the changing faces of the characters in battle? | resolved | `capture` | [details ↓](#battle-face-stamp-issuing-site) |
| Where do the party's battle meshes come from, and what is `other5` = **PROT 1204**? | resolved (from the player files; PROT 1204 is the version that Baka Fighter uses) | `capture` | [details ↓](#battle-party-meshes--assembled-from-the-player-battle-files-prot-1204--baka-fighter--default-equipment-sibling) |
| Which placement record shows the enemies' names at the **start** of a battle? | resolved (**none**; the code places them itself) | `disassembly` + `capture` | [details ↓](#the-battle-intro-enemy-name-banner) |
| What are the halfwords of a screen-element record at `0x80076C10`? | resolved (two positions, with a shared width, height and string) | `disassembly` | Position A is `(+0x00 id, +0x02 x, +0x04 y, +0x0E kind)` and B is `(+0x01, +0x0A, +0x0C, +0x0F)`. Shared are `+0x06` width, `+0x08` height and `+0x14`, the **text** (measured by `FUN_80035F04`; it is not an animation descriptor). `FUN_801D8DE8` creates the element at one position (`0x801D92E8` / `0x801D935C`, by `mode & 1`) and moves it to the *other*. Other movers: `FUN_801D5718` arrive, `FUN_801D5778` leave (B moved by `-0x140`), `FUN_801D57E8` copy. `+0x10` is `13` on the framed rows and unread; `+0x12` is zero in all 103 records. Each record decides which position is the resting one. |
| What draws the cabinet of the slot machine? | resolved (a mesh, PROT 1200 descriptor 1) | `disassembly` | PROT 1200 has three descriptors: `TIM_LIST`, a 2160-byte untextured Legaia **TMD** (65 vertices, 76 primitives, in greys, dark reds and navy) and a `MOVE` table. The slot machine's start code `FUN_801CEC94` loads the entry (`FUN_8003EB98(0x4B2, ..)` at `0x801CEE2C`), `FUN_80020224(0)` at `0x801CEE44` handles all three, and `FUN_80020DE0(0x801D3618, ..)` at `0x801CEEA8` creates the actor with model slot 0. The mesh surrounds the paylines, the dot matrix, the reels and the pedestals. See [`minigame-slot-machine.md`](../../../subsystems/minigame-slot-machine.md). |
| Does the slot machine draw its bonus-round lamps (`FUN_801d079c`)? | resolved (no; nothing refers to it) | `disassembly` + disc census | A search of every PROT image and SCUS finds no `jal`, `j`, branch, `lui` pair or table word for `0x801D079C`, while it does find the call of the routine next to it, `FUN_801d2914` (`0x801D0058`). [`minigame-slot-machine.md`](../../../subsystems/minigame-slot-machine.md#the-unused-bonus-lamps) |
| Which music plays during the slot machine? | resolved (the one of the surrounding scene; the overlay has none) | `capture` (disc read of the scene MANs; script data, not code) | In `koin1` (PROT 543, the minigame floor of Sol Tower, whose MAN has the `0x3E` warps `op0 = 103 / 104 / 105`) the entry script chooses the track by the player's position: `2018` (M16, the casino floor), `2024` (the bar), otherwise `2045` (op-`0x35` words in `P1[0]`, decoded MAN `0x22C..0x30B`). `balden` (the cabinet in Vidna) plays `2058` / `2010`. |
| On which payline does a forced stop of the slot machine put the symbols? | resolved (on one of the five, chosen per spin by `rand % 5`) | `disassembly` | `FUN_801d2440` reads `0x801D3630[DAT_801d4134 * 16 + reel * 4]` (`0x801D2444..0x801D2464`) and stops a hit in raw row `R` at `R + 3 + word` (`0x801D24F4..0x801D2520`). The display adds `+0x10`, so word `0` / `21` / `22` puts the symbol in the top, middle or bottom row. The five lines are the three rows and both diagonals. `DAT_801d4134` is `rand % 5` (`0x801D25A0..0x801D25D0`). The code searches raw rows `cur + 1 ..= cur + depth`. Port `land_row`; [`minigame-slot-machine.md`](../../../subsystems/minigame-slot-machine.md#reel-landing---fun_801d2114--fun_801d2440). |
| Which routine chooses the commands in the Muscle Dome's Auto mode? | resolved (none that is shown; with Auto on, `FUN_801F0450` builds a new queue every round) | `disassembly` | `FUN_801DA34C` (called at `0x801D15C8` when Attack is confirmed in phase `0x28`) reloads the record's 16-byte command string (`+0x1A7` / `+0x1B7`), which `FUN_801DA59C` writes back and the review screen shows. The strikes come from elsewhere. Choosing Auto sets the fighter's flag `ctx[+0x266 + seat]` (`0x801D17D0` / `0x801D164C`), and `FUN_801F0450` then builds that fighter's queue (`sb` at `0x801F0B04`) in action state `0x00`. That state runs every round, because Begin sets flow `0xFE`, whose code writes `ctx[7] = 0` at `0x801D3224`. Engine: `World::run_auto_attack_pool_arms`. |
| What do the dome's three menu sounds (`0x21` / `0x22` / `0x23`) stand for? | resolved (accept / cursor moved / refused or back) | `disassembly` | `FUN_801D0748` has 37 `jal FUN_8004FCC8` sites (15 / 7 / 15), not 34. Every press in the cancel mask (`*(0x800846D4)`) plays `0x23` and every press in the confirm mask (`*(0x800846D0)`) `0x21`. The `0x22` sites, in the code before the phases, play only when the pressed bit differs from `ctx+0x880`. The comparisons at `0x801D0C84..0x801D0DCC` show where each phase begins. |
| Do `FUN_801F2410` and `FUN_801F2E10` belong to the dome? | resolved (no, neither does) | `disassembly` | `801F2410` draws the **colour over the screen** during a cast: in mode 0 full-width `POLY_G4` bands in `*(0x1F8003A0)` with the colour `ctx[+0x27E..+0x280] * ctx[+0x27A] / 255`, in modes 1 and 2 a textured `POLY_FT4` background of one line. Only the ends of the cast dispatchers call it (`0x801F2144`, `0x801F23F4`). `801F2E10` has no reference in SCUS or any overlay; its 11 callers are all in the slot-B module PROT 0909. |
| Is `_DAT_8007B64B` clear during a contest in the Muscle Dome? | resolved (yes, so the stage's dust layer is dropped) | `capture` | `FUN_800513F0` was called once (`ra = 0x80046F7C`) with the byte at `0x00`. The code at `0x80051ACC` that drops the object ran, and a write watch saw no writes in 1800 vsyncs (`koin1`, modes `0x03 → 0x18 → 0x19 → 0x14 → 0x15`). `FUN_801D9E1C`, which prepares a battle from the field, never runs on the way into the arena. Probe `autorun_w4d_dome_decal_flag.lua`. |
| What are `+0x0E`/`+0x0F` and `+0x10` of a placement record? | resolved (`+0x10` is the widget **kind**, `+0x0E`/`+0x0F` the frame **style**) | `disassembly` | `+0x10` is passed to `FUN_8003541C` as `a1` at `0x801D8E8C` and stored in node `+0x1C`, the kind by which the widget code branches. `+0x0E`/`+0x0F` are stored in node `+0x1D` and from there in `gp+0x14C`, which `FUN_8002C69C` reads to choose a frame style from `{0x31, 0x33, 0x34, 0x35}`. No image reads `+0x11..+0x13`. Detail in [`battle-action.md`](../../../subsystems/battle-action.md#0x0e0x0f-is-the-frame-style-and-0x10-is-the-kind). |
| What does `FUN_801D0ED8` restore at the start of a dome contest? | resolved (HP, MP and SP, once per contest; accessories stay) | `disassembly` | Its caller `FUN_801CEA6C` tests `_DAT_8007BAC0` at `0x801CEB58` and jumps past the `jal 0x801D0ED8` at `0x801CEBF0` if it is not zero. A contest therefore refills once when it begins and never between fights. The routine sets HP / MP / SP of party slot 0 to their maxima (`+0x104` / `+0x108` / `+0x10C`). In a contest without equipment it clears only `+0x196` / `+0x197` / `+0x198` / `+0x19A`; the Seru-lock byte `+0x199` and the accessories stay. Detail in [`functions/minigames-debug.md`](../../functions/minigames-debug.md#801d0ed8). |
| Do the dome's hub screens last a fixed number of frames? | resolved (no; they fade in, wait and fade out) | `disassembly` | `DAT_801D1A80` and the words next to it are **brightness** levels `0..0x80` and not times (`slti 0x81` / `li 0x80` at `0x801CF944..0x801CF958`). The two cards wait for `pad & 0xF4` (`0x801CFBE0`, `0x801CFFE4`) and not for a timer. The results screen tests the same buttons a third time (`0x801CFD60..0x801CFD7C`) to set the fast count `DAT_801D1AB4`. A port that counts frames ends the screens at the wrong moment and cannot skip them. See [`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md#the-hub-screens-are-envelopes-not-frame-counts). |
| Which positions of the dome's command chips are shifted according to the AP cost? | resolved (both `x` values, `+0x2` and `+0xA`) | `disassembly` | The shift is `(cost - 30) * K[slot] / 2` with `K = DAT_8007B650 = [2, 1, 1, 0]`, rounded toward zero, and is added to both x halfwords of the record. The base positions are `176 / 216 / 216 / 256` from `0x80076BBC`. `K` moves the arm chip away from the D-pad symbol between the pair. |

<a id="the-battle-huds-per-phase-surfaces-are-the-sub-draw-script-table"></a>

### Battle HUD surfaces by phase

*Status:* resolved. Evidence: `disassembly`, confirmed by the element lists of sixteen states.

Which parts of the HUD a battle frame shows (roster card, full-width bar, plates for name, AP and
target, name of the move) is not computed. It is read from a table with a list of elements for
each step.

- **When a list is run.** `FUN_801D0748`, which runs the menus, calls `FUN_801D388C(step)`
  whenever `ctx[+0x06]` changes (`0x801D0EE4`, `0x801D109C`, `0x801D13F0`, `0x801D14C8`,
  `0x801D1658`, ...).
- **The table.** `step` indexes `PTR_DAT_801F4D34`: fifty records of `[count][anim][panel]` and
  `count` x `(placement record, mode)` in the battle overlay, read at `0x801D4BA4..0x801D4CBC`.
  With `anim = 1` the current elements are removed first, so the list describes the whole screen.
- **One element.** `FUN_801D8DE8(record, mode)` uses `0x80076C10 + id * 0x18`. Mode bit 0 chooses
  the starting position (`+0x02/+0x04` or `+0x0A/+0x0C`), from which the element slides to the
  other; bit 1 prevents the sliding (`0x801D92E0..0x801D93DC`).
- **During an action.** The code that runs an action opens elements in state `0x0C` (`0x801E2F24`:
  the bar if the target byte `+0x1DD` is a party member, the panels for `8`) and in state `0x3C`
  for Item and Spirit (`0x801E3DA0`). It closes all of them in state `0x51`
  (`0x801E6170..0x801E6364`).
- **Item window.** The target strip of state `0x64` is record 7 again (step `0x12`: `07/0`,
  `34/1`). Its text positions, read from packets, equal those of the command ring's bar for every
  seat, so the port draws the bar there and the item window keeps only its headings.
- **Checks.** The element list at `ctx[+0x1074]` agrees in every `mednafen` state.
  `crates/engine-scene/tests/battle_hud_subdraw_disc.rs`, which needs a disc, compares the port's
  constants with the table's bytes.

The resulting rule for each phase is in
[`battle.md`](../../../subsystems/battle.md#the-per-phase-rule---what-the-sub-draw-script-builds).

<a id="the-combo-counters-glide-is-placement-record-80s"></a>

### Movement of the combo counter

*Status:* resolved. Evidence: `capture` (the movement record in a live state); the routine that
moves it by `disassembly`.

- The `HIT` / `TOTAL` / `DAMAGE` group belongs to screen-element record 80, with position A
  `(328, 170)` and B `(168, 170)`. It is opened with mode 0 and closed in state `0x51`
  (`FUN_801D8DE8(0x50, 1)` at `0x801E6360`, if `_DAT_8007BD14` from the damage code is set).
- `battle_melee_hit_spark` has the movement in progress at `ctx[+0x11B4 + slot * 0xC]`: total
  `0x10`, elapsed `0x0C`, start `(328, 168)`, target `(168, 168)`, current `x = 208`. This is the
  `+40` by which every packet of the group differs from its final place in
  `player_steal_skeleton_banner`.
- `FUN_801D9BBC` moves it evenly (`start + (target - start) * elapsed / total`, and exactly to the
  target at the end): 160 px over sixteen frames.

Port: `engine-battle-vm::battle_value_readout::combo_slide`.

<a id="the-chrome-kind-byte-is-an-index-into-the-widget-class-table"></a>

### The `kind` byte of a HUD widget

*Status:* resolved. Evidence: `disassembly` + `capture`.

The byte at `+0x0E` of a
[screen-element](../../memory-map/cells.md#0x80076c10---one-table-three-names) record is an
**index into the table of widget classes** at `0x800732A4`. The class is the sprite that frames
the element.

- **What reads it.** `FUN_8002C69C` (`ghidra/scripts/funcs/8002c69c.txt`, which writes the
  `POLY_FT4` / `SPRT` packets) takes the kind from `gp+0x14C`, multiplies it by `0x0C`
  (`sll`/`addu`/`sll` at `0x8002C7A0..0x8002C7AC`) and adds `0x800732A4`.
- **It always fits.** Every kind byte, high and low, on all 103 initialised placement records
  names a real widget record. `+0x0E` and `+0x0F` are both indices. They are equal in all but five
  records, where the pair is `(gold, blue)`.
- **Chains.** `+0x02` of a widget is a **signed** step to another widget (`lb v1, 0x2(s7)` at
  `0x8002FF00`, added to the index and entered again at `0x8002C780` unless it is zero), so one
  kind can draw a whole readout. The `0x2B` chain from the bar's position `(16, 192)` gives the
  four positions found in the packets: `(80, 194)`, `(136, 188)`, `(192, 194)`, `(240, 188)`.
  `(136, 188)`, `(192, 194)`, `(240, 188)`.

| Kind | Widget record | What it is |
|---|---|---|
| `0x01` | `(192, 0)` 16x20, sub-palette 4, class 3 | the blue plate of the command chips |
| `0x02` | `(192, 64)` 16x20, sub-palette 12, class 3 | the plate of the name, in carved gold |
| `0x03` / `0x04` / `0x44` | class 0, tile-set 0 | the rectangular gold window, drawn from nine pieces |
| `0x07` | chain `0x07 → 0x08 → 0x09` | a roster panel: `HP` row, `MP` row, 102x48 plate |
| `0x2B` | chain `0x2B → 0x2C → 0x2D → 0x2E → 0x2F` | the bar of the acting character: its two pairs of label and separator, then its plate |
| `0x33` / `0x34` / `0x35` | the panel chain plus the status marker | the three roster panels, one kind per party slot |

The placement records of the panels (6, 78, 79) have kind `0x07`. `0x33` / `0x34` / `0x35` add the
marker for level and status; the start of `FUN_8002C69C` sends them to `FUN_8002C2E4(slot)`.

The parser is `legaia_ui_formats::ui_widgets`, and the test with a disc is
`crates/ui-formats/tests/ui_widgets_real.rs`. This is described in full in
[`battle.md`](../../../subsystems/battle.md#the-widget-class-table---where-every-chrome-sprite-comes-from).

### The element-badge palette selector

*Status:* resolved. Evidence: `disassembly` + `capture`.

The palette byte in the badge's own record selects it.

- Each badge is a widget record (`0x8B..=0x92`, `20 x 12`, 32 texels apart from `u = 6` on row
  `v = 192`) whose palette byte at `+0x03` is `0x40 + index`.
- If bit 6 of that byte is set, both drawing routines compute the CLUT in a second way:
  `fb_y = 498 + ((b & 0x3F) >> 2)`, `fb_x = 896 + (b & 3) * 16`, a block of palettes 4 wide and 2
  high. The code is `((((b & 0x3F) >> 2) + 0x1F2) << 6) + 0x38 + (b & 3)` at
  `0x8002C5E0..0x8002C604` in `FUN_8002C488` and at each place in `FUN_8002C69C` that writes a
  packet (`0x8002C8B8`, `0x8002C97C`, ...):

```text
badge i -> palette 0x40 + i -> CLUT ( 896 + (i % 4) * 16 , 498 + i / 4 )
```

- This gives all four captured pairs from the disc alone: `u = 6` with `(896, 498)`, `38` with
  `(912, 498)`, `166` with `(912, 499)`, `230` with `(944, 499)`.
- The badges with wings on row `v = 208` are **separate** records (`0x94..=0x9B`), eight of
  `28 x 12` from `u = 2`, with the second block of palettes (`0x48 + index`, rows 500 / 501).
  Record `0x9B` has `v = 192`, so the eighth wide badge shows the picture with the square frame
  while the other seven show wings. The eighth picture with wings is in VRAM, but no record uses
  it.

### The status-element badge sheet (`0x18..=0x20`)

*Status:* resolved. Evidence: `disassembly` + `capture`.

`FUN_8002C2E4` chooses one of nine ids, the widget records `0x18..=0x20`. They are cells of 48x16
in two columns on the system-UI sheet that is always loaded (VRAM page `(896, 256)`), each with
its own palette on row 511. `FUN_8002C488` draws them at the caller's position without an offset.
The tests are the `li a2` chain `0x8002C39C..0x8002C464` before one `jal 0x8002C488` at
`0x8002C468`, in the order HP `+0x6CE == 0` (`0x20`), then status `+0x6F6` bits `0x4`, `0x400`,
`0x800`, `0x380`, `0x78`, `0x1000`, `0x2`, `0x1`. The first match is used. The picture is a
**word** and not a symbol, so it confirms which bit is which status, independently of the
derivation from the accessories that guard against them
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

- For zero HP the word is `Faint`, so one routine and one sheet cover both knocked-out fighters
  and the status bits.
- The tenth cell of the block (`(0, 112)`) is another picture; there is no tenth badge.
- The palettes on row 511 go beyond the sixteen that the frames use: only these badges reach index
  18, VRAM x 288.

### Battle face-stamp issuing site

*Status:* resolved. Evidence: `capture`.

The routine **`FUN_8004C7B4`** animates the faces every frame. The update of the render node calls
it with the position in the clip (not for Terra).

- An action has tracks for the eyes at `+0x8C` and the mouth at `+0x98`. They select pictures from
  fixed SCUS tables per character, which `MoveImage` copies every frame.
- This was confirmed live at the start of a battle (`karisto_sol_pre_encounter` with the MoveImage
  trace probe).
- `FUN_8004CCD4` does **not** copy faces. It exchanges parts of the equipment's mesh (same caller
  and tests, and run again for each ghost by the code that draws an art's trail), controlled by
  the entry's third track at `+0xA4`. In retail only Noa has such tracks.

This is described in full in `battle-data-pack.md` § Facial animation tracks + § Equipment-variant
track.

<a id="battle-party-meshes--assembled-from-the-player-battle-files-prot-1204--baka-fighter--default-equipment-sibling"></a>

### Source of the battle party meshes

*Status:* resolved (the code was followed from start to end, and the bytes were compared)

In a normal battle each party member's model is **one TMD put together at the start of the
battle** from the character's player file (`data\battle\PLAYER<n>`, extraction 0863..0866). It has
one section per equipment slot, chosen by the ids of the equipped items (character record
`+0x196..+0x19A`). Textures and palette come from the same file. PROT 1204 is the version with
default equipment for Baka Fighter and is not used here, and a battle does not reuse section 0 of
the field pack 0874.

**Putting the model together**

- `FUN_80052770` case 4 chooses the sections: an entry with the equipment id, or the `id == 0`
  separator as the default without equipment. `FUN_80052FA0` puts them together (block at
  `ctx+0x50`) and calls `FUN_800536BC` x5, which adds objects (`nobj += section_nobj`, one bone id
  per object; extra objects are the visible equipment). `FUN_80053898` renumbers (200 / 201 /
  100+), stores the attachment bones at `blob+nobj` and sorts. `FUN_800513F0` registers
  `blob+0x18` in `DAT_8007C018[slot]`.
- `nobj` rises from 15 to 17 because of the extra objects in the sections for the weapon and the
  Ra-Seru, and not because of `FUN_8001EBEC`, which only switches the transform of a pose.
- Checked byte by byte in the save with the full party against Gobu Gobu:
  `DAT_8007C018[0] = ctx+0x50+0x18`, `nobj = 17`, bone bytes `[0..14,200,201]`, attachments
  `[5,8]`, and all 17 vertex lists are in PLAYER1's sections. Only 12 of Vahn's 17 equal those in
  1204 (the shared default geometry). The 5 objects of the equipped items (Hunter Clothes body x2,
  Survival Knife piece + extra, the Ra-Seru piece) are only in the player file.
- Baka Fighter loads PROT 1204 (`overlay_baka_fighter` loads `data\field\other5.lzs` + PROT 1205 /
  1206, debug `"OTHER5 %d %d"`): the same characters with default equipment. The test
  `battle_char_pack_real::battle_pack_is_distinct_from_field_pack` shows that it differs from the
  field pack.

**Storing the model in `DAT_8007C018[0..=2]`**

- SCUS does this through the general routine `FUN_80026B4C` (store `0x80026BA8`), from two
  handlers that are called through a table, so a search for references to `0x8007C018` finds no
  writer. `FUN_800513F0` handles the active actors (`tmd_register(*(actor+0x50)+0x18, 0)` in a
  `while<3` loop over the table `0x801C9360`, after `FUN_80052FA0` has decoded the palette).
  `FUN_800542C8` handles further members (loop limited by `*(rec+0x4a)`,
  `tmd_register(*(*rec+4), 0)`).
- The battle loader `FUN_800520F0` registers PROT `0x36a` (`etmd.dat`) in the *effects'* part,
  `DAT_8007C018[3..]`.
- Capture: a write watch on `DAT_8007C018[0..2]` during the change from field to the Queen Bee
  battle, which starts by itself
  ([`autorun_battle_party_mesh_install.lua`](../../../../scripts/pcsx-redux/autorun_battle_party_mesh_install.lua)).
  All three writes happen in `game_mode 0x15`, and the pointers lead to the battle models (Vahn →
  `0x80165F48`). Dumps `funcs/800513f0.txt` / `800542c8.txt`; trace in `funcs/8002541c.txt` /
  `800198e0.txt` / `800520f0.txt`.

**Loading the player file**

- `"data\battle\PLAYER1"` is a path from development and not a file on the ISO9660 disc. In retail
  the open routine `FUN_800608f0` is a `trap` stub, so `FUN_800558fc` always takes its debug
  branch → `FUN_8003e8a8(char+0x360)`, which reads `toc[idx+2]` (PROT TOC in RAM, `0x801C70F0`) as
  a sector offset in PROT.DAT.
- Raw `0x361..0x364` (Vahn / Noa / Gala / Terra) are PROT.DAT `0x36E8000` / `0x3791000` /
  `0x3828800` / `0x3897800` → extraction 0863..0866 (raw index - 2). Extraction 0861 / 0862 are
  stubs of 1 sector. Reading past their end reaches Vahn's file at `0x1000`, so a match found in
  "0861" is the same bytes.

**Textures and their place in VRAM**

- The texels come from the texture pool of each section and are uploaded to the rectangles in the
  fixed table `0x800775B8` (`FUN_80052FA0` → `FUN_80053B9C`, which calls LoadImage). They
  reproduce >= 99.6% of the area in clean battles with the full party. The textures of 1204 match
  only 73-98%, because the equipped items are missing. See [`battle-data-pack.md` § Texture-pool
  VRAM placement](../../../formats/battle-data-pack.md#texture-pool-vram-placement).
- At the start of a battle the TSB and CBA of every primitive are rewritten for a compact area per
  slot. The column of the CBA stays, and the two rows that a character has on the disc become one
  (one palette of 256 colours per character):

  | Char | Disc pages, rows | Runtime pages, row |
  |---|---|---|
  | Vahn | (640,0) / (704,0), rows 490 / 491 | (512,256) / (576,256), row 481 |
  | Noa | (640,256) / (704,256), rows 492 / 493 | (640,256) / (704,256), row 482 |
  | Gala | (512,0) / (576,0), rows 494 / 495 | (768,256) / (832,256), row 483 |

- Palettes used on the disc: Vahn 0,1,4,5 / 0,1,7,8; Noa 0,1,2,5,6,7 / 0,3,4,8. The two extra
  meshes of 1204 use row 496 page (448,256) and row 497 page (512,256). Baka Fighter uses the
  disc's TSB / CBA directly; in a normal battle a mesh drawn with them looks broken. The TMD
  dumped from a clean battle save (`flags=1`, absolute pointers; convert `p → p - base - 12`)
  gives the correct characters with the save's VRAM.
- The table from texture page to CLUT row at `0x8007BEC0` (32 x u16, written by `FUN_800198E0` as
  `table[texpage & 0x1f] = clut_row`) belongs to the **scene** renderer. Rows 490..497 are
  palettes of the environment, which the field and battle of a scene share, and not of the party.

**Palette**

- **Where it is in RAM:** each character has a block that is uploaded to rows 481 / 482 / 483. In
  a clean save with the full party they follow one another at `0x800ebee8` / `0x800ec0c8` /
  `0x800ec2a8` (Vahn / Noa / Gala), `0x1E0` apart, which is 15 palettes of 16 colours, one per
  mesh object on the disc, at `arena_base + 0x4048`. The `sw $zero` loop at SCUS `0x80055F14`
  clears the work memory at load (`base = *(0x8007BD3C)`, `0x1e8d` words).
- **When it is made:** when the battle loads. It is missing in saves from the name entry, in front
  of Tetsu, and at the start of the load; there is one copy once the battle runs, and it is
  byte-identical in the Tetsu and Drake fights.
- **What writes it:** `FUN_80053B9C` (one store per colour, `sh a0, 0x894(v0)` at `0x80053C6C`;
  write watch `autorun_battle_palette_writer.lua`, clean Tetsu fight) copies a CLUT struct
  `[u16 base][u16 count][BGR555]` to `dst = arena + slot*0x1E0 + (base+idx)*2` and ORs
  `0xFFFF8000` (STP / bit 15) into every non-zero colour. The source is
  `s0 = *(*(0x801C92F0)+8) + per-char-off`, a temporary buffer at `0x800Dxxxx` that the LZS
  decoder `FUN_8001A55C` fills (write watch on the struct header `0x800D6C98`).
- **Why it cannot be found on the disc:** there it is LZS-compressed and has bit 15 **clear**
  (`0x1D40...`), while in RAM the bit is **set** (`0x9D40...`). The palette is nowhere on the disc
  in this form (`lzs-decode find` over every PROT entry, SCUS and `init_data`; 6372 strict TIMs;
  LZS output windows to 24 KB).
- **Source records:** the player file describes itself relative to `record[0]` (header offsets,
  descriptors `[id, running_a, size]`, `id == 0` = separator of sections). The 5 sub-records are
  at `sec_base = rec0 + align_up(recbase - rec0, 0x2000)`. An alignment of `0x1000` fits Vahn and
  Noa but puts Gala's on an empty `0x7000` block; the `0x2000` spacing in RAM is only the loader's
  temporary buffer. The layout is on the page named below.
- **Decoding:** the first argument of `FUN_8001A55C` is a **number of output bytes** (reduced for
  each literal and each copied byte; loop `while budget > 0`). One
  `psx_lzs::decompress(stream, budget)` per record, `record[0]` and the 5 sub-records into one
  buffer as in `FUN_80052FA0`, gives Vahn's palette byte for byte in all 3 parts: `base=0x00` =
  `record[0]`'s CLUT B, `base=0x40` = the CLUT at the end of sub#0, `base=0x70` = the one at the
  end of sub#4. Without the limit the decoder runs into the next record (29/32 with 3 diffs).
- **The other characters:** Noa = PROT 0864, Gala = PROT 0865, found by comparing each `record0`
  CLUT with VRAM from battles with the full party: Noa → row 482 98%, Gala → row 483 100% (the
  misses are equipment in late saves). Gala's parts at `0x00` / `0x30` / `0x50` / `0x80` cover all
  columns of the mesh. The party order comes from the names at `0x80084708 + n*0x414 + 0x2A7`.
  Probe `autorun_clut_decode_capture.lua` recorded the 5 sub-record streams.
- **It is a separate palette:** only 10 of Vahn's 130 colours that are new in battle (0 of Noa's /
  Gala's) are in any CLUT of the field pack. 146 of Vahn's 256 colours are in no CLUT of 1204 (its
  row-492 CLUT against retail's row 492 = 0/256).
- **Parser:** `legaia_actor_formats::battle_char_palette` (`find_record0` + `parse_record` +
  `collect_palette`: record0 CLUT A / B, the CLUT at the end of each `id=0` separator and the last
  record, limited to the columns the mesh uses; STP set on upload). Tests with a disc:
  `battle_char_palette_real` (byte-exact against extraction 0863 with `record0` at file offset 0)
  and `noa_gala_collected_palettes_cover_mesh_columns`.

**Port**

- Assembly is in `legaia_actor_formats::battle_char_assembly`, PROT 1204 in
  `legaia_actor_formats::battle_char_pack`, and the palette as above. The web viewer's
  `battle_char_mesh_cba_tsb` returns the CBA from the disc, which is right for 1204 as Baka
  Fighter draws it.

**Uploading to the GPU, and disc reads at the start of a battle**

- **Upload of a scene's TIMs:** `FUN_800520F0` (battle loader) → `FUN_800198E0` (one TIM) →
  `FUN_800583C8` (PsyQ `LoadImage`) → `FUN_8005A1C0` (adds to the GPU queue, op-type 8 =
  `FUN_80059BD4` through the handler table `0x80078D0C`) → ring `0x801C9590` → `FUN_8005A4A0`
  (empties the queue once per frame) → `FUN_80059BD4` (GP0 `0xA0` / DMA2; `a0 = RECT{x,y,w,h}`,
  `a1 = src_ptr`). See [`functions.md`](../../functions.md).
- **Disc reads at the start of a battle** do not depend on the party (PCSX-Redux, Vahn alone and
  full party: the same raw TOC indices; extraction is raw - 2): monster `0x365` → 867; conditional
  stream + `etim` + `etmd` `0x367/8/9` → 869 / 870 / 871; `efect` `0x36B` → 873; `readef` `0x380`
  → 894; overlay `0x384` → 898; `0x37A` → 888; music raw 1016; the field scene again `0x5A` → 88.
  The player files are read earlier, and no CLUT of a character is read at this point.
- **The scene in the same captures:** a map01 battle uploads CLUT rows 488 / 490 / 495..499 and
  image pages 512 / 576 / 640 / 704 / 768 / 832 / 864 / 960 at y=0 through `FUN_80059BD4`. Row 490
  comes from the field scene's buffer (`0x800E9690`). In sec0 of `map01` / `map02` it is a 256x1
  TIM with flag `0x80000008`, which `parse_strict` rejects because the high bit is reserved. The
  16x1 CLUTs on rows 49x in 35 scenes, including town01, are palettes of field actors.
- **These are not the source of the party's palette:** the CLUTs in sec0 of scene bundles
  (0400_doman rows 488-492, 0061_dolk, PROT 1200 `other4` rows 490-494 belong to field models or
  other packs), the CLUTs in 1204 (1204 / 1205 / 1206 are uncompressed copies of the same
  defaults), and an LZS stream at `0x23430` of `town0c`'s bundle (the scene bundle is decompressed
  into the same work memory: `0x800ebee8` was `0x7965481F` and not the Vahn palette `0x409d...`).
- **Capture tools:**
  [`autorun_clut_upload_hook.lua`](../../../../scripts/pcsx-redux/autorun_clut_upload_hook.lua)
  and
  [`autorun_clut_upload_watch_live.lua`](../../../../scripts/pcsx-redux/autorun_clut_upload_watch_live.lua)
  (`(rect, src)` per upload),
  [`autorun_clut_uploader_pc.lua`](../../../../scripts/pcsx-redux/autorun_clut_uploader_pc.lua)
  (the read watch that found `FUN_80059BD4`),
  [`autorun_find_clut_decode.lua`](../../../../scripts/pcsx-redux/autorun_find_clut_decode.lua)
  (searches LZS output),
  [`autorun_battle_char_clut_source.lua`](../../../../scripts/pcsx-redux/autorun_battle_char_clut_source.lua)
  (logs disc reads) and
  [`map_clut_disc_reads.py`](../../../../scripts/pcsx-redux/map_clut_disc_reads.py).

This is described in full in [`battle-data-pack.md`](../../../formats/battle-data-pack.md) and
[`character-mesh.md` § Battle
form](../../../formats/character-mesh.md#battle-form---assembled-from-the-player-files).

### The battle-intro enemy-name banner

*Status:* resolved; the question assumed something that is not true.

No placement record shows the banner. `FUN_801D9D3C`, which runs in flow state `0x0A` (its only
reference in the dumped code is the `jal` at `0x801D0DFC`), arranges the labels itself and passes
each to `FUN_8003541C`, which creates a text actor, with the geometry as constants.

- There is one label per group of equal monsters: id = group index `0..=3`, class `0`, kind `3`,
  position `(laid-out x, 48)`, box `measured width x 12`.
- The only field of the placement table that is used is the string pointer at `+0x14` of record
  67, the line for a back attack or a pre-emptive strike. It is drawn under id `4` at `(16, 12)`,
  288 wide, with constants. Record 67 itself opens later, in the HUD step after the intro, under
  its `+0x01` id `0x2B`. Record 68, not 67, has `w = 0` on the disc; it is created with the
  measured width of the name.
- Capture (`scripts/pcsx-redux/autorun_battle_intro_banner.lua`, with breakpoints on
  `FUN_8003541C` and on `FUN_800355F0`, which removes the labels, and a walk over the text actors
  at `gp[+0x148]`): an ambush shows `Queen Bee` at `(176, 48)` 55 wide, `Killer Bee * 3` at
  `(78, 48)` 79 wide and `Ambushed!` at `(16, 12)` 288 wide, all with `$ra` inside `FUN_801D9D3C`,
  for 120 frames. An ordinary encounter shows two labels for 90 frames and no line. Nothing
  slides: the routine calls neither `FUN_801D8DE8` nor `FUN_801DB7B0`, which moves elements.
- One monster prevents the banner. Id `0xB5` (the evolved Cort) in monster slot 0 skips the
  routine and sets `ctx[+0x06] = 0x0C`, for which the tests at `0x801D0C84` have no case. The
  boss's stage module changes it later (see [Evolved Cort's battle
  intro](casts-films-arts.md#the-evolved-cort-flow-park)).

This is described in full in
[`battle.md`](../../../subsystems/battle.md#the-battle-intro-enemy-name-banner).

### The dome panel-still arming

*Status:* resolved. The general end of a battle causes the load, not a condition of the dome.
Evidence: `disassembly`

- `0x800474CC` in `FUN_80047430`, which ticks the animation nodes every frame, writes
  `ctx[+0xC] = 1` for an enemy (`node[+0x5A] >= 3`) if `gp[+0xA48] & 0x80` and
  `gp[+0x9F4] != 0xB5`, together with `node[+0x10] |= 8`.
- `ctx[+0xC]` has three values during the end of a battle. At `1` the actor table is freed and `2`
  is written. At `2` `FUN_80025358` runs and loads PROT 0978 into the freed memory. It is called
  from three places: `0x8004E65C` (escape), `0x8004F82C` (end of a victory) and `0x80056428` in
  `FUN_80056208`.
- `ctx[+0x7] == 0x67` is only the wait after a successful escape, written by case `0x66` of
  `FUN_801E295C`.
- `FUN_801D00F8` draws the picture (see the row on VRAM `(384, 0)` above).

This is described in full in
[`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md#what-arms-the-load).

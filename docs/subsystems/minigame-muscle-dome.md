# Muscle Dome minigame

The **Muscle Dome** is an arena contest made up of ordinary Legaia battles. The player picks one of three courses and fights its fixed sequence of rounds (8 / 8 / 13), one real monster per round, with Vahn alone. Between rounds ("legs") the arena shows a score tally that heals the fighter and banks casino coins; a finished contest pays the coins out.

Two pieces of code run it. The **contest hub** (`FUN_801CF870`, PROT 0977) controls the series of rounds, called the ladder: which course, which round, the intro / INTERVAL / ROUND screens, the tally and the settlement. Each **leg** is a normal battle on the shared battle round driver (`FUN_801D0748`, PROT 0898) with the usual command ring and directional arts input; nothing in a leg's damage, input or ending is dome-specific.

Three things it is **not**:

- The dome is not a card battle. The four "cards" are the four direction commands `0xC..=0xF`, always the same four, each at that fighter's own AP cost. Nothing is drawn, discarded or reshuffled.
- There is no turn limit. A leg ends with a knockout or Run. The `Turns Left / HP Left` strip in the same overlay is the Koru boss fight's ([below](#the-koru-timed-fight-strip)).
- It is separate from the minigame-hub family. It shares no controller library with fishing, the slot machine, dance or Baka Fighter.

Sections of this page:
[At a glance](#at-a-glance),
[Entry from the field](#entry-from-the-field),
[Contest hub](#contest-hub),
[Course ladder](#course-ladder),
[Score tally and restores](#score-tally-and-restores),
[Contest settlement and prize](#contest-settlement-and-prize),
[Hub screens](#hub-screens),
[Arena data file (`other6`, extraction 1220..=1225)](#arena-data-file-other6-extraction-12201225),
[Legs](#legs),
[Retail presentation](#retail-presentation),
[HUD chrome texture sources](#hud-chrome-texture-sources),
[Command input](#command-input),
[Sound](#sound),
[Koru timed-fight strip](#koru-timed-fight-strip),
[Shared battle code in the `overlay_muscle_dome_*` dumps](#shared-battle-code-in-the-overlay_muscle_dome_-dumps),
[RAM state](#ram-state),
[Key functions](#key-functions),
[Engine port](#engine-port),
[Open questions](#open-questions).

## At a glance

| What | Where |
|---|---|
| Contest init / re-entry | `FUN_801CEA6C`, PROT 0977 (slot-A base `0x801CE818`) |
| Contest hub (per frame) | `FUN_801CF870`, PROT 0977; state byte `DAT_801D1A78`, 51-entry jump table `0x801CE990` |
| Opponent installer | `FUN_801D1510`, PROT 0977 (file `+0x2CF8`) |
| Score tally screen / row maths | `FUN_801CF074` / `FUN_801D1184`, PROT 0977 |
| Contest settlement | `FUN_801D0F60`, PROT 0977 (file `+0x2748`), tail-calls the shared exit `FUN_80026018` |
| Leg round driver | `FUN_801D0748`, PROT 0898 (battle-action overlay, base `0x801CE818`); phase byte `ctx+6` |
| Leg action SM / end scans | `FUN_801E295C`, PROT 0898 |
| Battle exit selector | `FUN_80046A20`, `SCUS_942.54` (stores mode `0x18` when `_DAT_8007BAC0 & 0x100`) |
| Contest cursor | `_DAT_8007BAC0`: low byte = `(course, round)`, bits `0x100` / `0x200` = Item / Ra-Seru restriction |
| Opponent cell | `0x8007BD0C` (formation slot 0), written by `FUN_801D1510` |
| Score / coins | running tally `_DAT_80084440`, coin bank `0x800845A4` |
| Battle context | `_DAT_8007BD24` (**ctx**), actors through `&DAT_801C9370` |
| Data file | `data\field\other6.lzs` = extraction 1220..=1225 (hub art, ringside stills, arena backdrop) |
| Ladder + score tables | PROT 0977: roster `0x801D1920`, course descriptors `0x801D1A08`, score table `0x801D1860` |
| Ringside still loader | `FUN_801F6B24`, PROT 0978 (`field_back_read`, slot-B base `0x801F69D8`) |
| Port | [Engine port](#engine-port): `engine-minigames::muscle_dome`, `engine-battle-menus::muscle_dome_session`, `engine-minigames::muscle_ringside`, `engine-minigame-scenes::muscle_dome_scene`, `web-minigames::muscle_web` |
| Disc parsers | `legaia_minigame_formats::muscle_dome` (deck tables), `muscle_dome::parse_course_ladder` / `parse_score_table` |

Throughout, "ctx" is the shared battle context at `_DAT_8007BD24` and "actor" is a battle actor record reached through `&DAT_801C9370`. Port paths written `muscle_dome::X` resolve as `legaia_engine_minigames::muscle_dome::X`; the leg session is `legaia_engine_battle_menus::muscle_dome_session`.

```mermaid
flowchart TD
    door["koin1 course menu: fee, course flag, op 0x3E sub-id 5"] --> init["FUN_801CEA6C arena init"]
    init -->|"word == 0: fresh contest"| start["seed word from course flags, FUN_801D0ED8 restore"]
    init -->|"word != 0: a leg just ended"| verdict{"survived and course not exhausted?"}
    start --> first["hub first visit: Welcome, title, course card"]
    first --> card["ROUND card"]
    verdict -->|yes| tally["INTERVAL tally: HP restore + coin tally"]
    verdict -->|no| settle["FUN_801D0F60 settlement"]
    tally --> card
    card --> install["FUN_801D1510: monster id to formation slot 0, mode 0x14"]
    install --> leg["leg = ordinary battle, FUN_801D0748 + FUN_801E295C"]
    leg -->|"KO or Run"| exit["FUN_80046A20 stores mode 0x18"]
    exit --> init
    settle --> pay["FUN_80026018: coins += tally, War God Icon on first Master clear"]
    pay --> field["back to the field"]
```

## Entry from the field

The arena is reached by the **mode-24 minigame door-warp**: field-VM op `0x3E` with `op0 = 105` (`sub_id 5`), which sets game mode `0x18` and loads the door/init slot PROT 0977. The mechanism, its `sub_id` -> overlay table and the return warp are in [`script-vm.md` § 0x3E WARP](script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp); the port's id decoder is `engine-mode::minigame_entry::MinigameSubId`.

Every dome door on the disc is in `koin1` P1[9] - three sites in one record, which is the **course menu**: each arm debits its entry fee through `0x4C 0xE5` and latches one of the course flags before its own `0x3E 0x69`. `taiku` has none (its only `0x3E` sites are `0xFF` interacts), so it is not the arena's door despite the label. Census test: `crates/engine-scene/tests/minigame_entry_census_disc.rs`.

**How the two routines are reached.**

- The hub `FUN_801CF870` has no caller: it is the `+0x08` tick word of the static 24-byte actor template at `0x801D1A20`. The sub-id-5 init `FUN_801CEA6C` materialises that template and spawns an actor from it (`jal FUN_80020DE0` at `0x801CEAFC`); the per-frame pool walk reaches it through `jalr actor[+0x0C]` in `FUN_8002519C`.
- The round driver `FUN_801D0748` is reached through the **battle** overlay's own template (`0x800767DC`, tick `FUN_80046A20`), not through the 0977 slot. It has one `jal` disc-wide - `0x80047014`, inside `FUN_80046A20`, with no test in front of it and the fall-through rejoining at `0x8004701C` - across `SCUS_942.54`, every based overlay image and every raw PROT entry. Every battle frame steps it; it is the shared round driver, not a dome-specific controller.
- `FUN_80046A20` is also the second of only two writers of game mode 24 on the disc: with `_DAT_8007BAC0 & 0x100` set it stores `0x18` rather than the field's `0x2`, so a finished round returns to the arena and not to the field.

<a id="two-state-machines-not-one"></a>

## Contest hub

<a id="the-contest-hub"></a>

The dome runs **two** state machines, one inside the other. The inner one is the battle: `FUN_801D0748` plays a leg out and ends it on a knockout ([What ends a leg](#what-ends-a-leg)). It has exactly **one** contest-gated arm, at `0x801D322C`, where a `lw` of the mode-24 sub-id word `_DAT_8007BAC0` and a `beq …, zero` skip the block unless a contest is running. That block is the flee arm ([Leg opening and Run](#leg-opening-and-run)).

The outer one is the **contest**, the ladder of legs, and all of it is in PROT 0977:

- `FUN_801CEA6C` is its entry, re-entered after **every** leg. A zero sub-id word means a fresh contest; a non-zero one means a leg just finished, and the only thing that arm does before the common tail is `word += 1` (`0x801CEC00`).
- `FUN_801CF870` is its per-frame hub, dispatching `DAT_801D1A78` through the **51-entry jump table at `0x801CE990`**. Fourteen states are used; the other 37 go to the table's default arm. Every state but `0x32` falls through the same tail at `0x801D00B8`, which re-packs `(course, round)` into the word.

```mermaid
stateDiagram-v2
    state "0 Welcome fade-in" as S0
    state "1 Welcome hold" as S1
    state "2 Welcome fade-out" as S2
    state "3 Title zoom" as S3
    state "4 Course card fade-in" as S4
    state "5 Course card hold" as S5
    state "6 Wall drain" as S6
    state "0x0A INTERVAL fade-in" as SA
    state "0x0B Tally roll" as SB
    state "0x0C HP restore" as SC
    state "0x14 Backdrop return" as S14
    state "0x15 ROUND card" as S15
    state "0x16 ROUND card fade-out" as S16
    state "0x32 Settle" as S32
    [*] --> S0: fresh contest
    [*] --> SA: leg survived, course continues
    [*] --> S32: lost, ran or course exhausted
    S0 --> S1
    S1 --> S2
    S2 --> S3
    S3 --> S4
    S4 --> S5
    S5 --> S6: hold ends or pad
    S6 --> S14: battle-load kick
    SA --> SB
    SB --> SC
    SC --> S14
    S14 --> S15
    S15 --> S16: hold ends or pad
    S16 --> [*]: FUN_801D1510 starts the fight
    S32 --> [*]: FUN_801D0F60, exit to field
```

| State | Name | What it does | Exits |
|---|---|---|---|
| `0` | Welcome fade-in | "Welcome to the Muscle Dome!" strip climbs `+dt*4` | `1` at full |
| `1` | Welcome hold | holds `0x7B` ticks | `2` |
| `2` | Welcome fade-out | strip drains `-dt*4` while the brick wall rises; seeds title scale `0x1640` (`0x801CFA58`) | `3` |
| `3` | Title zoom | course-title art scale ramps `0x1640` -> `0x1000`; starts the card level climbing (`0x801CFA74`) | `4` |
| `4` | Course card fade-in | `FUN_801D042C` over the title art, `+dt*2` | `5` at full |
| `5` | Course card hold | holds `0xB4` ticks, pad-skippable | `6` |
| `6` | Wall drain | drains the backdrop level `-dt*4`; kicks the battle load (`0x801CFC88..0x801CFC94`) | `0x14` |
| `0x0A` | INTERVAL fade-in | heading + backdrop climb `+dt*4`; arms the four tally cues | `0x0B` at full |
| `0x0B` | Tally roll | `FUN_801CF074` drains the four lanes under the held heading; backdrop eases to `0x40` once lane 0 has lit | `0x0C` when the roll stops and the backdrop is at `0x40` |
| `0x0C` | HP restore | `hp_cur = min(hp_max, hp_cur + DAT_801D1AC8)` (`0x801CFE7C..0x801CFEA8`); heading drains | `0x14` |
| `0x14` | Backdrop return | backdrop climbs back to `0x80` (`0x801CFEF4..0x801CFF34`); a single pass-through tick on a first visit | `0x15` |
| `0x15` | ROUND card | `FUN_801D02F0` banner fades in `+dt*2`, holds `0x3D` ticks, pad-skippable | `0x16` |
| `0x16` | ROUND card fade-out | card and backdrop drain `-dt*2` (`0x801D002C..0x801D0040`) | starts the fight (`FUN_801D1510`) |
| `0x32` | Settle | contest settlement `FUN_801D0F60`; the one state that skips the re-pack tail | leaves the arena |

Arm `0x15` can advance twice in one frame. Once the card is at full level the arm adds its hold tick, stores `state + 1` when the hold passes `0x3C` (`0x801CFFB8..0x801CFFD4`), and then tests the pad and stores `state + 1` again (`0x801CFFDC..0x801D0000`). The second test reloads the state word, so a skip press on the one frame the hold runs out leaves it at `0x17`, an arm the jump table does not have: the hub then draws its backdrop and re-packs the cursor every frame and never starts the fight. The frame is a single game frame of each ROUND card. `FirstVisitHub::tick` takes it as one step to `0x16`; the differential `muscle_hub` runs the routine through that frame and reads `0x17` back.

The first visit has a black background. The hub runs in the mode-`0x19` overlay with the field swapped out and no 3D scene, and the arena loads only when arm `6` kicks the battle, so only the hub's own wall and screens are drawn until the fight starts (`minigame_muscle_dome_retail_welcome`). Port: `HubTimers::first_visit_up`, which hides the arena surface and the walked-in field on both hosts.

The fade rates, holds and draws per screen are in [Hub screens](#hub-screens). The committed dump `overlay_0977_slotA_801cf870.txt` stops at `0x801D0094` while the function runs to the `jr ra` at `0x801D00F0` (extent `0x801CF870..0x801D00F8`), so arm `0x0B`'s body, the HP restore and the shared draw tail are read from the image, not the dump.

### Round counter: `(course, round)` packed in one word

<a id="the-cursor-course-round-packed-in-one-word"></a>

Both the course and the round live in the low byte of the mode-24 sub-id word `_DAT_8007BAC0`:

| Quantity | Expression | Site |
|---|---|---|
| course | `((word - 1) & 0xFF) >> 4` | `0x801CEBD4..0x801CEBE8`, `0x801CEC30` |
| round | `(word - 1) & 0xF` | `0x801CEC18` |
| next leg | `word + 1` | `0x801CEC00` / `0x801CEC08` |
| re-pack | `(word & ~0xFF) + 1 + (course << 4) + round` | `FUN_801CF870` exit tail, `0x801D00B8..0x801D00E4` |

The re-pack leaves every byte above the low one alone, so the restriction bits seeded at entry (`0x100` / `0x300` above the low byte) stay set for the whole contest. Decoded course / round land in `DAT_801D1A90` / `DAT_801D1A94`, the pair `FUN_801D1510` indexes the ladder with.

### Course selection

<a id="which-course-opens"></a>

On the fresh-entry side of the `bnez` at `0x801CEB58`, `FUN_801CEA6C` seeds the word `1` (`0x801CEB8C` stores `$s2`, loaded with `1` at `0x801CEAF8`) and then lets three story-flag tests (`jal 0x8003CE64`) overwrite it in order, so the last flag that is set decides:

| Flag | Seed | Store | Course | Restriction bits |
|---|---|---|---|---|
| *(none set)* | `0x001` | `0x801CEB8C` | 0 - Beginner | none |
| `0x536` | `0x101` | `0x801CEBA0` | 0 - Beginner | `0x100` (no Item) |
| `0x537` | `0x111` | `0x801CEBB4` | 1 - Expert | `0x100` |
| `0x538` | `0x321` | `0x801CEBC8` | 2 - Master | `0x100` + `0x200` (no Item, no Ra-Seru) |

The three flags hold the course chosen in the menu. The `koin1` course menu's three arms each set their own flag and clear the other two before the warp (`P1[9]` `+0xB22..+0xB7A`, [Run gives the contest up](#a-leg-is-the-ordinary-battle)), so one flag is set on entry and the order of the tests has no effect. That `0x538` is the Master flag is inference from the three arms' course indices; the literals are disassembly. The default `1` is `muscle_dome::CONTEST_ENTRY_WORD_DEFAULT`; the port's seed is `contest_entry_word`. The pad-driven three-column picker in `FUN_801D0CD4` is a dev screen, not the course choice.

### Course length

<a id="how-long-a-course-runs"></a>

The course descriptor's round count is the length - 8 / 8 / 13 - except on the **Master course**: the clamp block at `0x801CED28..0x801CEDA4` sits behind `bne course, 2`. Three story flags each shorten it, each consulted only once the run has reached its threshold:

| Reached round | Missing flag | Course stops at |
|---|---|---|
| 8 | `0x378` | 8 |
| 11 | `0x382` | 11 |
| 12 | `0x471` | 12 |

"Course exhausted" is `round >= cap` (`0x801CEDB8`), tested on every arena entry. Because a flag is consulted only from its own round on (`slti` at `0x801CED38`, `0x801CED60`, `0x801CED88`), the first missing flag ends the course: a run missing all three stops at 8. The tests do overwrite one another in order, but a course that has already ended never reaches the later ones.

<a id="which-arm-decides-a-leg-was-survived"></a>

### Leg outcome routing

"Survived" is a single byte test at `0x801CEDD8` (and again at `0x801CEE1C`): `DAT_8007BD60 & 0x80`. The battle's own state-`0x5A` party-wipe scan clears the bit, and the shared minigame-exit routine `FUN_80026018` re-raises it (`ori 0x80`, `0x800260A4`) on the way back out - so on arena re-entry the bit is set if the party was not defeated.

`continuing` (`DAT_801D1ADC`) is **derived**, not prompted; there is no continue prompt. The latch has three writers: zeroed on every arena entry (`0x801CECE0`), zeroed at settlement (`0x801D1058`), and raised at `0x801CEE08` on the one path that reaches it - *course exhausted **and** survived*.

| Leg | Next hub state |
|---|---|
| survived, course not exhausted | `0x0A` - the between-leg tally screen (seeded at `0x801CEE2C`) |
| survived, course exhausted | `0x32` - settle, latch **up** |
| not survived | `0x32` - settle, latch down |
| ran (`_DAT_80084448 == 4`) | `0x32` - settle, latch down, `DAT_801D1A74 = 1` |

<a id="the-intermission-is-per-fight-not-per-turn"></a>

### INTERVAL screen and turns

A turn boundary does not lead to any row of the table above. The two boundaries are written by different arms of `FUN_801E295C`, and only one leaves the battle:

| Boundary | Written at | What happens |
|---|---|---|
| turn | `0x801E67E8..0x801E6810` | `ctx[6] = 0x14` (the round driver's turn-top arm) and `ctx[+0x28a] += 1`; the driver re-enters its own command cluster `0x28` |
| leg | `0x801E65D8` / `0x801E6674` | `DAT_8007BD71 = 0xFE` - party wipe (cause `5`) / monster wipe (cause `0`); the exit selector routes to arena mode `0x18` |

While a leg runs the game is in battle mode, so the hub, which draws INTERVAL and the tally, is not running. Retail shows nothing between turns; the command cluster returns at once.

Both boundaries reach a port host as "the turn's playback ended", so the decision is made in one shared function: `muscle_dome::leg_boundary_raises_interval` (`engine-minigames`), called at the leg boundary by the hub timer kernel both play hosts drive (`engine-minigames::muscle_ringside::HubTimers`) and by the browser dome page (the `muscle_leg_shows_interval` binding). `MusclePhase::ends_turn` / `ends_leg` name the same split on the session side. Locked by `engine-battle-menus/tests/muscle_intermission_cadence.rs` and `web-minigames/tests/muscle_page_cadence.rs`.

<a id="course-ladder-the-opponent-per-course-round"></a>

## Course ladder

The opponent is a real monster id, given by two adjacent tables in PROT 0977
immediately after the score table:

| Table | VA | File offset | Shape |
|---|---|---|---|
| Score table | `0x801D1860` | `+0x3048` | 3 courses x 16 `i32` cells: `DAT_801D1860 + course*0x40 + (round-1)*4` |
| Round roster | `0x801D1920` | `+0x3108` | 29 x 8 bytes: `{ u32 name_ptr; u32 monster_id }` |
| Course descriptors | `0x801D1A08` | `+0x31F0` | 3 x 8 bytes: `{ i32 round_count; ptr first_round }` |

The descriptors are `(8, 0x801D1920)`, `(8, 0x801D1960)`, `(13, 0x801D19A0)` - contiguous, 8 + 8 + 13 = 29.

| Course | Rounds | Monster ids (round order) | Score-row sum (coins for a cleared run) |
|---|---|---|---|
| 0 Beginner | 8 | `13 0D 10 49 62 4B 86 8B` | 818 |
| 1 Expert | 8 | `14 06 6D 3C 81 49 50 8B` | 1532 |
| 2 Master | 13 | `81 86 3C 49 4B 4D 8B 8A A4 A3 A2 A9 AA` | 13830 |

Resolved against the monster archive (PROT 867, slot `(id-1) * 0x14000`) the names reproduce the curated `[[muscle_dome_course]]` line-ups in `data/gamedata/casino.toml` 29 of 29, in order. The score rows have 8 / 8 / 13 populated cells; 818 and 1532 equal the curated `reward_coins` exactly, and the disc's Master sum of **13830** corrects the walkthrough table's 13856.

The installer `FUN_801D1510` does everything needed to pass from arena to battle:

```mips
801d1564  lui   a1,0x8008
801d1574  addiu a0,a0,0x1a08     ; a0 = course descriptor table
801d158c  lw    v1,0x4(v1)       ; course_desc[course].first_round
801d1598  lbu   a0,0x4(v0)       ; roster[round].monster_id
801d159c  addiu v0,a1,-0x42f4    ; v0 = 0x8007BD0C, formation slot 0
801d15a4  sb    zero,0x1(v0)     ; clear slots 1..3
801d15b8  sh    v0,-0x47c4(v1)   ; game_mode = 0x14 (BATTLE INIT)
801d15bc  sb    a0,-0x42f4(a1)   ; slot 0 = monster_id
```

It indexes the descriptor by `DAT_801D1A90 << 3`, the round pointer by `DAT_801D1A94 << 3`, and writes one enemy with no formation variety. That `sh` is the arena overlay's **only** write of the stage word `0x8007B83C`, and mode `0x14` is `BattleInit`, whose initializer `FUN_80055B6C` builds the battle from the cell just filled.

`FUN_801D0CD4` reads the other two fields: it walks all three descriptors to draw the dev course menu (`+0x00` count as the loop bound, each round's `+0x00` name pointer through the text drawer at `0x80036888`) and clamps the round counter against the count.

Parsers: `muscle_dome::parse_course_ladder`, `parse_score_table`, `course_score_cell` (`crates/engine-minigames/src/muscle_dome/course.rs`), all reading the raw PROT 0977 entry.

<a id="what-a-cleared-leg-is-worth"></a>

## Score tally and restores

`FUN_801D1184` computes four count-up rows. Three are scaled `× max_hp / 100` (the `0x51EB851F` reciprocal multiply); the fourth is not scaled:

| Row | Value | Global | Drains into |
|---|---|---|---|
| round | `round * 2 * max_hp / 100` | `DAT_801D1ACC` | HP accumulator `DAT_801D1AC8` (`0x801CF0DC`) |
| turns | `min(turns_taken, 8) * max_hp / 100` | `DAT_801D1AD0` | `DAT_801D1AC8` (`0x801CF150`) |
| outcome | `DAT_801D1A5C[min(outcome, 3)] * max_hp / 100` | `DAT_801D1AD4` | `DAT_801D1AC8` (`0x801CF1C8`) |
| score | `score_table[course][round - 1]` | `DAT_801D1AAC` | coin tally `_DAT_80084440` (`0x801CF244`) |

`DAT_801D1A5C` is `[8, 12, 4, 2]`. `turns_taken` is `_DAT_80084444` and `outcome` is `_DAT_80084448` - the word the flee arm sets to 4.

The tally screen `FUN_801CF074` drains all four, one `step_scale` step per lane per frame with a voice blip per step. Three lanes are **healing**, not score; only the fourth is coins. So a contest costs no permanent HP.

The screen shows six rows, not one per lane: the three lane pendings, the shared HP accumulator `DAT_801D1AC8`, lane 3's pending and the running tally `_DAT_80084440`, with brightness from four fade counters in the order `[0, 1, 2, 0, 3, 3]`. Row by row: [`functions/minigames-debug.md`](../reference/functions/minigames-debug.md#the-contest-score-tally-screen-fun_801cf074).

### HP restore between legs

<a id="the-between-leg-restore"></a>

Hub state `0x0C` adds the accumulator to the `+0x6CC` / `+0x6CE` pair of the game-state window `0x80084140` - the lead party record's own `+0x104` / `+0x106` HP fields (`0x80084708 - 0x80084140 = 0x5C8`).

The restore raises **current** HP only, so the fighter can start a later leg below full HP. The next leg's battle init seeds the actor's two HP words from two record fields - current `+0x14C` and maximum `+0x14E`, the maximum off record `+0x104` (`FUN_80053CB8`, `0x80053DD4..0x80053DDC`) - so the status plate reads `hp / max`. The port carries the maximum separately from the entry HP (`MuscleDomeSession::set_hp_max`, set by the door warp from `SceneHost::dome_lead_fighter`).

### Restore at contest start (`FUN_801D0ED8`)

<a id="the-contest-start-restore-fun_801d0ed8"></a>

- Refills HP / MP / SP to their maxima at contest start.
- Only when `course != 0` (behind a `bnez` at `0x801D0EE8`), first zeroes the four gear bytes `+0x75E` / `+0x75F` / `+0x760` / `+0x762` - record `+0x196` armour, `+0x197` head, `+0x198` weapon, `+0x19A` leg gear. "No equipment" is an **Expert / Master** rule; Beginner keeps its gear.
- The Seru-lock byte `+0x199` and the accessory bytes `+0x19B..+0x19D` are untouched, so a stripped fighter keeps accessories and summon access.
- It is a **one-shot**: its `jal` at `0x801CEBF0` is on the `_DAT_8007BAC0 == 0` side of the `bnez` at `0x801CEB58`; a re-entered arena jumps to `0x801CEC00` instead, so a leg boundary never refills.
- The arena copies the `0x2000`-byte SC block out on a contest's first entry (`0x801CEB80`), ahead of this strip, and settlement copies it back (`0x801D0FDC`). Gear, HP, MP, items and gold all return to their values from before the contest; only the lead record's two words `+0xE8` / `+0xEC` keep the contest's changes (`0x801D0FD4` / `0x801D0FE8`).

Port: `muscle_dome::apply_contest_start_restore`, handed to the host by `DomeContest::take_start_restore` and applied in `World::enter_muscle_dome`, which saves the party window; `World::settle_muscle_contest` restores it.

### Ailments in a contest

An ailment lasts for the contest and ends with it. The battle exit skips its clear while the special-battle word has the arena bit `0x100` (`0x80046E90..0x80046EA0`), so the record keeps the whole word `+0x12E` and the next leg's setup reads it back (`0x80051718`). The settlement's copy covers the records, and the word returns to its value from before the contest.

A PCSX-Redux run of a Beginner contest shows both, with Venom, Curse and the Rage passive poked into the fighter during leg 1: the word reads `0x1381` through the hub and into leg 2, and `0x0000` on the frame the contest settles. The give-up that ended the run was poked too (`_DAT_80084448 = 4`). Rage, the group `0x380`, is raised again in each leg from the worn accessory, so it also needs no clearing.

Port: `World::battle_exit_party_reset` keeps the word between legs, and `World::settle_muscle_contest` restores the records and stands the ailment list and the party actors on them.

<a id="contest-settlement--the-one-shot-prize"></a>

## Contest settlement and prize

`FUN_801D0F60` (PROT 0977 file `+0x2748`; cited as `FUN_801C2748` in older `0x801C0000`-band imports) restores the SC block (`FUN_8001A8B0`) and settles the running tally `_DAT_80084440`:

| Case | Effect |
|---|---|
| Continuing (`DAT_801D1ADC` up) | keeps the tally and adds the final `(course, round)` score cell; sets flag `0x50A` |
| Not continuing | halves the tally (signed `/2`) |
| Gave up (`DAT_801D1A74`, raised only by the flee path) | zeroes the tally, drops the continue latch, sets flag `0x35` |
| Gave up on **round 1** | also sets flag `0x130 + course` - the Muscle Paradise / Chicken King trigger ("run from the first battle in all three difficulties") |
| Master final fight (`DAT_801D1A94 >= 0xD`) with flag-bank bit `FUN_8003CE64(0x6CB)` clear | awards item `0xCD`, the **War God Icon**, via `FUN_800421D4(0xCD, 1)` - once per save |

Flags `0x50A` and `0x35` are both cleared at the top of every settlement.

The tally is then paid by the tail call to the **shared** minigame-exit routine `FUN_80026018`: `casino_coins += tally`, saturating at `0x0098967F` (9,999,999), on the coin bank `0x800845A4` (`0x80026058..0x80026078`).

The tally word itself survives the exit, and the lobby reads it. On any return with the field-entry word at `2`, the MAN loader copies its low half into script counter 3 (`lhu v1,0x300(a0)` / `sh v1,0x6466(v0)`, `0x8003B524..0x8003B52C`), and `koin1`'s winner record prints that counter with the escape `0xCE 0x0E`: "Contestant Vahn is awarded 818 tokens!" *(disassembly, capture)*. The entry script picks the record: flag `0x509` says a contest has ended, `0x35` selects the run-away line, and otherwise the winner's and the loser's records are both spawned and each checks for itself whether to run. In the port `World::settle_muscle_contest` leaves the tally in `minigames.winnings` and `World::seat_warp_field_return` fills the counter.

So coins are paid for the **contest** and not for a single **leg**. Each score cell is counted exactly once: those of the non-final legs on the tally screen, and the last one at settlement. The victory caption's spell id (`ctx+0x269 + 0x80`) is a *string* index into `0x801F4DFC`, the shared battle-family cast-caption label table read by any cast in any battle overlay. It is not a Seru award; nothing in the arena overlay grants anything but the War God Icon.

The settlement's last call is that exit (`jal 0x80026018` at `0x801D1160`), so however a contest ends - the course run out, a leg lost, a give-up - it restores the field in the same way as every minigame entered through a door: the departure scene name restored and MAIN INIT's warp arm. `World::settle_muscle_contest` closes the round trip there (`World::close_minigame_round_trip`); its coin credit is the exit's, so nothing is banked twice.

On the return the casino floor is black, and stays black until the return record's fade. The sign-up's own wash (`P1[9]` `+0xB30`) is gone by then, because the MAN loader zeroes the live effect slot `_DAT_8007B62C` (`0x8003B45C`). The map install's fade pair (`FUN_8003ADAC`) covers the floor, and the winner's record (`P2[9]`) washes out again on the script's second pass, the loser's (`P2[10]`) one pass later *(exec breakpoints on retail, both outcomes)*.

The script that was running on the floor does not run between the exit and that load, because `FUN_80026018` latches mode `2`. The port does not run it either (`World::minigames.entry_rerun_pending`): a single step of the old copy would use up `0x509` early, and the loser's scene would never play.

Port: `muscle_dome::{DomeContest, settle_contest}`, driven by `World::report_muscle_leg` / `World::settle_muscle_contest` on the play hosts and by the `muscle_contest_*` bindings on the minigames page. All hosts use this one model, and none has a ladder rule of its own. `World::exit_muscle_dome` credits no capture. See `ghidra/scripts/funcs/overlay_0977_slotA_801d0f60.txt`.

## Hub screens

<a id="the-hub-screens-are-envelopes-not-frame-counts"></a>

### Screen envelopes

Each hub screen has a fade-in at its own rate, a hold and a fade-out, and two of the holds end early on a pad press. The counter family `DAT_801D1A70 / 1A7C / 1A80 / 1A84 / 1A88 / 1A8C` is entirely inside the PROT 0977 image, and every step is scaled by the adaptive frame-skip factor `_DAT_1F800393`, so the figures are ticks (frames at the normal cadence).

The hub's screen routine `FUN_801CF870` stores `2` to the frame-step floor `_DAT_8007B9D8` on every call, ahead of its arm switch (`li v0,2` / `sw v0,-0x4628(v1)` at `0x801CF8DC..0x801CF8E0`), so the hub runs a game tick every two vsyncs or slower on that step; both parked hub captures read a step of `2` *(disassembly + captures)*.

The port uses the same rate. `HubTimers::tick` is called every vsync and checks for the start and end of a leg or contest each time, but it runs the arms only once every `HUB_FRAME_STEP` (`2`) vsyncs, with that step. A press made between two ticks is kept for the next one. The screens therefore last as many vsyncs as before, and each fade changes 30 times a second. The tally's rows, which move a scaled share of each lane's remainder per tick, change half as often as they would with a step of `1`. An idle hub waits one vsync before its next tick, so a screen armed by a leg edge takes its first step on that edge's vsync. Pinned by `muscle_ringside::tests::the_hub_ticks_every_second_vsync_on_a_step_of_two`.

The cadence is one kernel, `HubCadence`, and every host steps it once a vsync: the play hosts inside `HubTimers::tick`, the minigames page around its live first visit (`muscle_first_visit_step`). The screens that the page replays from a vsync count instead of stepping them (…) use the same rule through `HubCadence::ticks_through` and `HubCadence::tick_reading_press`, so the dome panel's hub runs at retail's pace too; its first visit holds arms `2..6` and `0x14` for `34 / 14 / 52 / 182 / 34 / 2` vsyncs (`muscle_first_visit_live::the_live_first_visit_holds_each_arm_for_retails_vsyncs`). The cue ring under the tally ages once a vsync, not once a game tick.

A retail run from `minigame_muscle_dome_retail_welcome` ([`autorun_hub_cadence.lua`](../tooling/pcsx-redux-automation/catalogue-other.md#minigames), five hundred vsyncs) reads a step of `2` on every vsync, the floor at `2`, and every counter moving once every two vsyncs. Its arms last `34` (`2`), `14` (`3`), `52` (`4`), `182` (`5`), `34` (`6`) and `2` (`0x14`) vsyncs, and the port's first visit lasts the same six to the vsync; a step of `1` every vsync ran five of them one vsync short *(capture)*.

`DAT_801D1A80` is a **brightness level**, not a tick count: the emitter `FUN_801D050C` scales each stored channel by `c * a3 / 256` (`mult` then `sra 8`), and the counter clamps at `0x80` - a PSX textured primitive's neutral modulation. Drawing a hub screen at `0x100` is twice retail's brightness.

| Screen | States | Fade in | Hold | Skippable | Fade out |
|---|---|---|---|---|---|
| "Welcome to the Muscle Dome!" strip | `0` / `1` / `2` | `+dt*4`, 32 ticks | `0x7B` = 123 ticks (`slti 0x7b`, `0x801CF9A0`) | no | `-dt*4` |
| Course-title art | `3` | scale ramp `0x1640` -> `0x1000` at `dt<<7`, 13 ticks | - | - | - |
| Course card (`FUN_801D042C`) over the title art | `4` / `5` / `6` | `+dt*2`, 64 ticks | `0xB4` = 180 ticks (seed `li v1,0xb4`, `0x801CFB68`) | yes | cleared on `5`'s exit; `6` drains the backdrop `-dt*4` |
| ROUND-n card (`FUN_801D02F0`) | `0x15` / `0x16` | `+dt*2`, 64 ticks | `0x3D` = 61 ticks (`slti 0x3d`, `0x801CFFB8`) | yes | `-dt*2` |
| INTERVAL + score tally | `0x0A` / `0x0B` / `0x0C` | `+dt*4`, 32 ticks | the tally roll (data-dependent) | fast-forward, not skip | `-dt*2` to the `0x40` floor (`slti 0x40`, `0x801CFDAC`), then `-dt*4` |

- **INTERVAL.** The screen lasts until its roll is finished. Arm `0x0A` draws the heading alone and arms the four lanes (`FUN_801D1184`) on the frame it reaches full; arm `0x0B` holds the heading at `0x80` and calls the tally every frame, and leaves only when the tally returns `0` **and** the backdrop sits at `0x40` (`0x801CFDC4..0x801CFDF0`); arm `0x0C` drains the heading `-dt*4` with the tally drawn at the heading's level. The roll takes about 33 game ticks after a small leg and well over 100 after a large one.
  Port: `muscle_ringside::ReentryHub`, run by `HubTimers` on both play hosts and held against the routine frame by frame (`retail-exec/tests/muscle_hub.rs`, `a_hub_re_entered_after_a_leg_runs_as_retail_runs_it`). The standalone minigames page replays the same kernel to its screen's vsync.
- **Skip.** A skippable hold reads the pad-edge snapshot `DAT_801D1A9C` (`_DAT_8007B874 | _DAT_8007B938`, stored at `0x801CF8C4`) and leaves on any bit of `& 0xF4` (`0x801CFBE0`, `0x801CFFE4`).
- **Tally fast-forward.** Arm `0x0B` opens by testing `_DAT_8007B874 & 0xF4` and storing `1` to `DAT_801D1AB4` (`0x801CFD60..0x801CFD7C`), ahead of the roll's `jal 0x801CF074` at `0x801CFDBC`. That word is the step scaler's bypass ([`FUN_801D14B0`](../reference/functions/minigames-debug.md)): while it is up a lane moves its whole remainder in one step. It is a latch - the only clear is the arena init's `sw zero` at `0x801CEB1C` - so one press completes everything left on the screen. The function dump of `FUN_801CF870` has a hole over `0x801CFD70..0x801CFE08`; the store is read from the image's bytes. Port `muscle_ringside::ReentryHub::boost`.
- **Course card.** `FUN_801D042C` (drawn at `*(0x801D1A84)` beside the title art at a fixed `0x80`) is six corner-anchored draws: the course-name strip (record `5 + course`, `*(0x801D1A90)`) as variant 1 at `(8, 0x78)`, variant 2 at the same seat and variant 2 again at `(0x10, 0x80)`, then record `8` the same way at `(0xB8, 0x7B)` / `(0xC0, 0x83)` - a shadow, an under-layer and a face in OT order. Variant-2 packets subtract a white knockout palette and the variant-1 face adds over it; the arena uploads the hub CLUTs STP-set ([`ringside-still.md`](../formats/ringside-still.md#which-hub-packets-blend)). The ROUND banner `FUN_801D02F0` is drawn only by state `0x15`.
- **Other seats.** The Welcome strip (record 3) is centred on `(160, 120)`, the course-title art (record 4) at `(160, 64)` with a variant-2 shadow at `(168, 72)`, the INTERVAL heading (record 16) at `(160, 32)`.
- **Subtractive packets.** They fade as well. A variant-2 packet is `B - F` with `F` the white knockout palette times the quad's Gouraud colour `c / 128`, so a tally row still at level `0` takes nothing away. The standalone minigames page draws hub quads through `site/js/canvas-abr.js`, which scales the `B - F` silhouette by that colour (`B * (1 - c/128)`, equal to retail's `B - 255 * c/128` at both ends of the fade); drawn at full strength, every row not yet faded in left a black box on the ringside still. The play page draws them as screen primitives, whose shader modulates the texel by the colour before the equation applies.
- **Tally roll.** The four lanes' tick counters `DAT_801D1AB8 / 1ABC / 1AC0 / 1AC4` each test `slti 0x11` (a 17-tick lead-in) and reseed to `0x10`.

Port: `muscle_dome::HubScreen` (`engine-minigames`, envelope literals), `muscle_dome_hud::course_card_draws`, `muscle_ringside::FirstVisitHub` for the first visit ([`ringside-still.md`](../formats/ringside-still.md#in-the-port)), and `muscle_ringside::HubTimers`, armed and ticked once per world tick by `World::tick_muscle_hub` from the shared scene host. Each play host's own `tick_muscle_hub` only plays the sounds that were triggered (`World::take_muscle_hub_sounds`); the minigames page samples the same kernel through `muscle_hub_screen_json`. No host picks a count or a brightness of its own.

<a id="the-tally-cues-key-the-arenas-own-bank"></a>

### Tally cues

State `0x0A` writes the cue ring `DAT_8007B6D8 = [0x202, 0x202, 0x202, 0x203]` alongside the vsync countdown `DAT_8007C338 = [0, 0x1E, 0x3C, 0x5A]` - four "ka-ching" cues staggered 0 / 30 / 60 / 90 frames (`0x801CFCAC..0x801CFCEC`). A retail film from the decided first leg through the return to the hub reads the whole ring filled on the first vsync the hub runs arm `0x0A` in mode `0x19`, slot 0 drained at once and slots 1 and 2 thirty and sixty vsyncs on *(capture)*. The port arms them the same way.

Both ids are `>= 0x200`, so the drainer resolves them against the current-bundle slot `_DAT_8007B8D0` ([`sfx-table.md`](../formats/sfx-table.md)), which the arena points at its own bundle: `FUN_801CEA6C` allocates a `0x14000` buffer, stores `buffer + 0x12800` to `_DAT_8007B8D0` (`0x801CEEDC..0x801CEEFC`) and fills it with `FUN_8003EB98(0x220, …)` at `0x801CEF14` - raw TOC `0x220`, extraction **542**, the third slot of the `koin1` block. A `minigame_muscle_dome` state parked in the hub reads those bytes at `*(0x8007B8D0)`.

| Cue | Program | Tone | Voices | Category |
|---|---|---|---|---|
| `0x200` | 0 | 0 | 2 | 3 |
| `0x201` | 0 | 2 | 1 | 3 |
| `0x202` | 0 | 3 | 1 | 3 |
| `0x203` | 0 | 4 | 2 | 3 |

Category `3` is VAB slot 3, which the same init fills with extraction **1157** (`vab_01 + 0x57`, one program of six tones). Only `0x202` and `0x203` have a writer in the arena image.

Port: the scene host stages the bundle on the warp (`legaia_minigame_formats::minigame_sfx::ARENA_SFX_BUNDLE_PROT_INDEX`), `World::runtime_sfx_bundle` returns it in `SceneMode::MuscleDome`, and `World::tail_side_band_bank` names the slot-3 bank for both hosts' BGM-tail stagers. `HubTimers` emits the four slot writes on the INTERVAL arm's first frame as `SfxRingOp::ArmSlot`, replayed by both hosts onto their cue ring. The minigames page arms the same four from `muscle_tally_voice_reset` and ages them on the screen tick `muscle_tally_voice` replays.

<a id="the-arenas-per-frame-voice-cue-fun_801d1288"></a>

### Per-frame voice cue (`FUN_801D1288`)

The overlay keys one SPU voice per frame, rotating over `0x10 ..= 0x13` on the free-running counter `DAT_801D1AE4 & 3`: `FUN_80065034(voice, 0, 0, 1, 0x3C, 0x40, vol, vol)`. The eight-argument shape is pinned by the SCUS cue drainer `FUN_80016B6C`, which fills the same slots from a cue descriptor `(voice, level, program, tone, note, 0x40, vol_l, vol_r)` - so the cue is program `0`, tone `1`, note `0x3C`, level `0`.

Both volume slots are `(_DAT_80084580 << 0xf) >> 0x10` - the **voice/SFX volume config**, seeded to `200` by the cold reset `FUN_8001FFA4`, so a freshly booted game keys it at `100` per channel. It is not a position: `FUN_80016B6C` passes the same expression for every ordinary SFX cue, as does the dance overlay's direct key-on `FUN_801D3D78`. Port: `engine-minigames::other_game_overlay::cue_volume`.

### Arena between legs

<a id="between-legs-the-arena-keeps-the-frame"></a>

After a survived leg with the course not exhausted, the game does not return to the field: the battle exits to mode `0x18`, the re-entered hub runs `0x0A..0x0C` and `0x14..0x16`, and the end of state `0x16` starts the next fight itself.

The first visit (states `0..=6`) plays once per contest. `FUN_801CEA6C` seeds the hub state `0` at `0x801CECA4` and keeps it only while the decoded round `DAT_801D1A94` is zero (`beqz a1, 0x801CEE90` at `0x801CECE8`); a reported leg has already stepped the word, so no later entry gets there. Port: `DomeContest::opens_on_first_visit`, read by `HubTimers` and by the minigames page (`muscle_first_visit_owed`).

In the port the in-world dome's leg closes when its battle ends (`World::finish_muscle_battle_leg`, the exit selector's mode-`0x18` arm), or on Cross through `World::tick_muscle_dome` where the session runs the leg; both report it through `World::close_muscle_leg`, which asks `leg_boundary_raises_interval`. A continuing contest sets `MinigameState::muscle_hub_between_legs` and keeps `SceneMode::MuscleDome` with no leg open; every other leg settles and hands the field back. `HubTimers` raises `HubTimersFrame::next_leg` once its INTERVAL and backdrop arms have drained, answered by `World::begin_next_muscle_leg`, which stages the next fight through the same mode-24 drain the arena door uses without re-arming the round trip.

While the hub is on screen neither host draws the field or battle chrome, and a decided leg puts no text up. Start between legs is the give-up arm (the contest ends and the tally is void). Locked by `engine-core/tests/muscle_contest_world.rs` and `web-play/tests/play_ringside_still_disc.rs`.

Both hosts draw the hub screens through the shared `engine-ui::muscle_dome_hud` emitters, and both take the frame's quad selection (first visit, ROUND banner, INTERVAL tally, the re-entered hub's ROUND card) from one function, `engine-screens::minigame_hud::muscle_hub_quads`. The hosts differ only in the form of the output: the browser dome page emits blit rows, the native play-window bakes the two hub page TIMs per referenced sub-palette into a sprite atlas and draws sprites (`muscle_hub_sprite_draws`).

<a id="arena-backdrop-extraction-1225"></a>

## Arena data file (`other6`, extraction 1220..=1225)

The 0977 overlay loads the dome's data file by its dev path `data\field\other6.lzs` - a string literal in the entry's pool, alongside its `mini_battle_flag %d` / `round %d level %d` traces and the monster-name roster. CDNAME maps `other6` to raw TOC index **1222**, i.e. extraction block **1220..=1225** (`legaia_prot::cdname::block_for_extraction_index`; [`cdname.md`](../formats/cdname.md#numbering-space)).

| Extraction | Content |
|---|---|
| 1220 | LZS container; section 0 = the **hub UI art**: two TIMs uploading `(320, 0)` / `(320, 256)` with CLUT rows 502 / 503 ([HUD chrome](#hud-chrome-texture-sources)) |
| 1221 / 1222 | the two ringside panel stills `int.tim` / `int2.tim` ([below](#ringside-panel-stills)) |
| 1223 / 1224 | pochi fillers ([`pochi.md`](../formats/pochi.md)) |
| 1225 | the arena **battle backdrop**, the block's only `scene_tmd_stream` |

### Arena backdrop (extraction 1225)

An ordinary battle backdrop in the standard carrier shape ([battle background](battle-stage-camera.md#battle-background)), the stream the battle init walker `FUN_8001FE70` records into `_DAT_8007B864`:

- A leading arena-shell TMD (2 objects, 367 verts). Object 0 is the ring shell, authored at `X >= 0` with the open side facing `-X` - the half-stage rule `town01`'s dome also follows.
- Two type-`0x01` TIM chunks (`0x8220` bytes each): 4bpp 256x256 pages at framebuffer `(768, 0)` / `(832, 0)` with CLUT rows **473** / **479**.
- `(832, 0)` through CLUT `(0, 479)` is the constant address the battle **ground grid** `func_0x801d02c0` samples; that page's `(192..255)^2` window is the dome's plain dirt tile. The rest of the two pages is arena furniture (chain-link fence, flooring, the tiered ring wall).
- Two **semi-transparent prim sets** (ABE set, ABR mode 1 = additive). The shell owns the lamp-glow quads (mode `0x3F`, page `(768, 0)` window `(48..109, 161..251)`, CLUT x 112 of row 473). **Object 1** is a separate 12-quad dust decal (mode `0x2F`, page `(832, 0)` window `(128..190, 192..253)`, CLUT x 16 of row 479) ringing the wall base.

The dust decal is **not drawn** in a live match: the loader trims it (next section). Its texels are bright (the CLUT ramp at `(16, 479)` climbs to `(208, 208, 248)`), so any draw of it reads as a mist band; the retail match interior is mist-free (capture: the `minigame_muscle_dome_pcsx` scenario run forward into a match).

Confidence: load chain, carrier shape and texture addresses are **Confirmed** (disassembly + structural decode). That a live contest's `_DAT_8007B864` holds this stream is **Confirmed** by capture: in the three retail leg states (`minigame_muscle_dome_retail_red_piura_vahn_strike` and its two siblings) the pointer is `0x800ABE84`, and the bytes past the relocated TMD header match extraction 1225 at file `+4` (past its chunk header). Those states were taken in `koin1`, with `_DAT_80084540 = 0x4C6` and `DAT_8007BD60 = 0`: battle init's `map + variant` sum (`0x80051A20..0x80051A3C`) reads the word the fight start `FUN_801D1510` stored at `0x801D1554`, not the field scene's define.

Port: `SceneHost::battle_stage_scene` names the block a fight's stage comes from - the arena on a leg the port opened itself (`World::muscle_leg_in_battle`), or the block a replayed capture's map id names (`World::seed_battle_map_define`, which retail-compare reads off `0x80084540`) - and the stage resolver both hosts run (`engine-session::battle_stage::resolve_battle_stage`) loads that block. Test `a_seeded_map_define_names_the_stage_block` in `crates/engine-scene-host/tests/battle_stage_entries_real.rs`.

<a id="object-1-is-trimmed-by-the-loader-_dat_8007b64b"></a>

### Removal of backdrop object 1

<a id="object-1-is-trimmed-by-the-battle-scene-loader"></a>

Nothing in the arena's own code touches the backdrop. `_DAT_8007B864` (written by `FUN_8001FE70` at `0x8001FEC0`) has exactly two references on the disc; the second is the SCUS battle scene loader `FUN_800513F0` reading it at `0x80051A5C`. Overlays 0977 and 0898 do not reference it at all. The loader:

1. `FUN_80026B4C(_DAT_8007B864, 0)` at `0x80051A60` magic-checks `0x80000002`, relocates every object via `FUN_800268DC`, and registers the TMD into the shared model bank `0x8007C018[n++]` (`n` at `0x8007B774`).
2. Writes the slot index into the backdrop template `0x8007680C+4` (`0x80051A80`) and spawns **two** backdrop actors (`FUN_80020DE0` at `0x80051A7C` / `0x80051AA8`), parked at ctx `+0x106C` / `+0x1070`. The spawn copies `template+4` into `actor+0x64` (`0x80020E70`), and `FUN_80021B04` binds every object into the part array `actor+0x44`.
3. Tests the byte `_DAT_8007B64B` at `0x80051ABC` / `0x80051ACC`. **When it is zero** it decrements both actors' part counts (`0x80051AD4..0x80051B10`) and shifts each list down one slot from index `1` (`0x80051B14..0x80051BAC`): **object index 1 is removed from the draw list.** Non-zero keeps every object.

`_DAT_8007B64B` has **one writer**: the field overlay's battle handoff `FUN_801D9E1C` at `0x801DA0AC`, `= (s2[+8] >> 5) & 1` - bit 5 of the per-encounter setup byte, written only on the `(*_DAT_801C6EA4)[+0x5F] >= 0xC` arm. Bit 7 of the same byte clears the render flag `0x00100000` on the actor's `+0x80` (`0x801DA0B8`) and bit 6 takes a third arm (`0x801DA0D8`). The field-battle-intro overlay 0979 reads the byte at `0x801CF700`, and SCUS reads it again at `0x80046D34` as `gp+0x333`.

So object 1 is a per-encounter background option, not a dome feature and not an effect draw. The arena leaves the byte clear - measured: `scripts/pcsx-redux/autorun_w4d_dome_decal_flag.lua` drives the contest through modes `0x03 -> 0x18 -> 0x19 -> 0x14 -> 0x15`; `FUN_800513F0` is entered once from `ra = 0x80046F7C` with the byte `0x00`, and a write watch logs zero writes (`FUN_801D9E1C` never runs on the arena's path).

The shell is drawn twice. Like every battle stage, the arena is two backdrop actors over one registered TMD ([two actors, one registered mesh](battle-stage-camera/background-backdrop.md#two-actors-one-registered-mesh)): copy A at raw coordinates, copy B half-turned about Y, closing the half-stage into the full ring. The half turn is the default arm of the `DAT_80078B50` mirror list: a leg's stage id is `0x4C6` (`_DAT_80084540`, stored by the fight start), which is not on the list. Only about a third of the shell's vertices are symmetric in `z`. Kernel: `engine-minigame-scenes::muscle_dome_scene::arena_ring`.

<a id="inttim--int2tim---the-ringside-panel-stills"></a>

### Ringside panel stills

Extraction **1221** / **1222** (`int.tim` / `int2.tim`) are headerless 16-bit BGR555 stills, each exactly `0x28000` bytes = `320 * 256 * 2`, uploaded as one VRAM rectangle at `(384, 0)`. They are the backdrop of a **re-entered** hub - the INTERVAL + tally screen and the ROUND card after a finished leg. The format, the draw and the port are described in [`ringside-still.md`](../formats/ringside-still.md); this section covers the loader.

**File layout.** The first five sectors of both are the halfword `0x5862` repeated - 5,120 halfwords = 16 scanlines of 320 - then one zero sector, then pixels. The 240-line picture occupies rows 16..255. Both are pre-rendered scenes of characters at the ring fence; `int2` differs by their reaction.

**Loader.** PROT **0978** (`field_back_read`, slot-B base `0x801F69D8`) names both files by dev path - `h:\prot\field\other6\tim\int.tim` at file `+0x20`, `…\int2.tim` at `+0x44`. Its streamer `FUN_801F6B24` (file `+0x14C`) computes the raw TOC index instead of using a literal:

```text
801f6b90  lhu   v0,0x4824(v0)      ; party slot 0 hp_max_record  (+0x11C)
801f6b98  lhu   v1,0x480e(v1)      ; party slot 0 hp_curr_live   (+0x106)
801f6ba4  srl   v0,v0,1
801f6bac  sltu  s0,v1,v0           ; s0 = current HP < max/2
...
801f6c3c  addiu a0,s0,0x4c7        ; raw TOC 0x4C7 + s0
801f6c40  jal   0x8003e8a8         ; LBA resolver
```

Raw `0x4C7` / `0x4C8` are extraction 1221 / 1222, so `int.tim` is the default and `int2.tim` the **below-half-HP** variant, chosen from the lead character's live record ([`save-record.md`](../formats/save-record.md)). The same `s0` selects between the two dev path strings on the dev branch (`lh` on `_DAT_8007B8C2` at `0x801F6C38`). Four `addiu a0,s0,0x4c7` sites exist, at file `+0x264`, `+0x2F4`, `+0x398`, `+0x440` - one per strip. Port: `muscle_ringside::still_prot_index`.

<a id="one-counter-two-tables-and-the-word-that-picks-one"></a>

`FUN_801F6B24` contains two phase machines sharing the counter `_DAT_8007B6C8`. Three instructions in, `lw a0,-0x4540(a0)` (`0x801F6BA0`) loads `_DAT_8007BAC0` and `beqz a0,0x801f6ed0` (`0x801F6BA8`) picks the table: the special-battle word is non-zero for the length of a contest and zeroed by the door-warp arm of op `0x3E` ([`re-settled-threads.md`](../reference/re-settled-threads.md)). An ordinary battle teardown therefore reads a different table and cannot reach the stills at all.

| | Panel-still family (`word != 0`) | Field-restore family (`word == 0`) |
|---|---|---|
| jump table | `0x801F6AA8`, 12 arms (`sltiu v0,v1,0xc`, `0x801F6BBC`) | `0x801F6AD8`, 19 arms (`sltiu v0,v1,0x13`, `0x801F6EDC`) |
| module phases | `2..=11` | `2..=18` |
| terminal arm | `0x801F6EC8` | `0x801F7304` |
| rect init | `0x801F6BE4..0x801F6C20` | `0x801F6FC8..0x801F6FF0` |
| rect (at `0x801F735C`) | `x = 0x180`, `w = 0x140`, `h = 0x40` | `x = 0x180`, `w = 0x40`, `h = 0x100` |
| stepped field | `y += 0x40` (`0x801F6D2C`) | `x += 0x40` (`0x801F70F8`) |
| bytes per strip | `0xA000` (20 sectors) | `0x8000` |
| seeks | sectors `0 / 0x14 / 0x28 / 0x3C` | sectors `0 / 0x10 / 0x20 / 0x30` |
| raw TOC index | `0x4C7` / `0x4C8` | `0x36C` = extraction **874** (`player_data` head) |

Both tables send indices `0` and `1` to their terminal arm because those counts belong to the caller: SCUS `FUN_80025358` advances `_DAT_8007B6C8` through its own states `0` and `1` while the overlay pages in, and only calls this tick at state `2`.

The panel-still family is four passes over one rect: `FUN_8003E964` seeks, `FUN_8003E800` reads 20 sectors (`320 * 64 * 2`) into the staging buffer, and `FUN_800583C8` (`LoadImage`) uploads with the rect's `y` set to `0 / 0x40 / 0x80 / 0xC0` in the `jal` delay slot. The rect's fixed fields are written once at `0x801F6BE4` / `0x801F6BF0` / `0x801F6BFC`.

The field-restore family is the entry's literal `FIELD BACK READ NOW` path (beside its `f_read %d size %d KB` string): four `LoadImage` calls from `0x801F7078` / `0x801F7108` / `0x801F7190` / `0x801F7224` upload `(384, 0)`, `(448, 0)`, `(512, 0)`, `(576, 0)`, each `64 x 256` - **PSX texture pages 6..9**, restoring the field party's textures over the VRAM the battle borrowed (`0x20000` bytes in all).

Disassemble with `disasm-overlay-fn.py extracted/overlays/overlay_field_back_read_0978.bin --base 0x801F69D8 --addr 0x801F6B24`.

<a id="what-arms-the-load"></a>

**Start of the load.** `ctx[+0xC]` is a battle-teardown state byte:

| `ctx[+0xC]` | What runs |
|---|---|
| `1` | Free the four enemy record buffers `0x801C9348[0..3]` (each gated on `ctx[+0x02 + i] != 0`) through `FUN_80017B94`, free the side-band stream buffer `*0x8007BD74`, then write `2`. |
| `2` | Tick `FUN_80025358` once a frame, storing its "still loading" return in `ctx[+0xB]` - the staged load of PROT 0978, whose `FUN_801F6B24` streams into the space the `1` arm freed. |

- The SCUS post-battle routine `FUN_8004E568` drives values `1` / `2` from two identical blocks. `0x8004E670..0x8004E6E4` is gated on `ctx[+0x7] == 0x67`, the **escape** path: `0x67` is written only by case `0x66` of `FUN_801E295C` (`0x801E5A84`), which spawns the fade template at `DAT_801C9070` and raises `DAT_8007BD71 = 0xFE`; `0x67` has no case body ([`battle-action.md`](battle-action.md)). `0x8004F7A4..0x8004F8B0` (state arms at `0x8004F840..0x8004F8B0`) is the victory tail, under `gp[+0xA54] >= 0x100`, `ctx[+0xB] == 0` and `ctx[+0x6CE] == 1`.
- A third tick site sits in the battle side-band pass `FUN_80056208` at `0x80056428` (stage `_DAT_8007B64A == 1`, phase `ctx[+0x289] == 3`).
- `ctx[+0xC] = 1` has one writer on the disc: `0x800474CC` (store pair from `0x800474C4`) in the per-frame battle anim-node tick `FUN_80047430`, for an enemy node only (`node[+0x5A] >= 3`), under `gp[+0xA48] & 0x80` set and the enemy id byte `gp[+0x9F4]` not `0xB5`. The same instructions set `node[+0x10] |= 8`, so the enemy stops ticking that frame.
- `gp[+0xA48] |= 0x80` comes from the battle-end spoils path at `0x8004EDE0` (`FUN_8004E568`) and from a pad-gated branch at `0x80046D98` (`FUN_80046A20`, under `_DAT_8007B98C != 0` and pad mask `0x100`).

Capture (`scripts/pcsx-redux/autorun_battle_teardown_hook.lua`, on `rim_elm_gimard_victory` and on an escaped dome match) reproduces the chain on both paths: one arm hit at `0x800474CC` with `ra = 0x800252BC` (the actor-list tick iterator); `gp[+0xA48]` goes `0x00 -> 0x80` on the arm frame in the ordinary fight and is already `0x80` from the hub in the dome; `ctx[+0xC]` reads `1` next frame and `2` two frames later; and the loader-B tracker `0x8007BC4C` (which holds `extraction - 895`) goes `-1 -> 83` four frames after the arm - **PROT 0978**.

<a id="a-call-site-census-closes-the-sampling-question"></a>

**Other users of VRAM `(384, 0)`.** An exec-breakpoint census of the libgpu entry points (`scripts/pcsx-redux/autorun_gpu_call_census.lua`: `LoadImage` `0x800583C8`, `StoreImage` `0x8005842C`, `MoveImage` `0x80058490`, `PutDispEnv` `0x800589D0`, GP1 issue `0x8005A094`, direct GP0 FIFO write `0x8005A0D0`) over 1800 vsyncs of an ordinary battle, its teardown and the return to field:

| Call | Count | At `x = 384` |
|---|---|---|
| `PutDispEnv` / GP1 `0x05` display start | 641 / 641 | 0 |
| `MoveImage` | 632 | 0 |
| `LoadImage` | 214 | 4 - the field-restore texture-page strips |
| `StoreImage` | 5 | 4 - the dev round-trip `FUN_8001E890` reading `(384, 0)` 256x256 back in four `0x8000`-byte strips |
| direct GP0 list carrying `0x80` / `0xA0` / `0xC0` | 0 | 0 |

So on an ordinary teardown `(384, 0)` is four texture pages sampled by ordinary tpage-addressed primitives (a `tpage 0x0006` / `clut 0x7702` 4bpp family: before the first dome match it is 27 packets covering screen `x[25,151] y[91,101]`, a label strip). Statically, of 33 `addiu rX, zero, 0x180` / `ori rX, rX, 0x180` sites in SCUS and the based overlays, only `FUN_801F6B24`'s two rect writes (`0x801F6BE4`, `0x801F6FC8`), `FUN_8001E890` and the battle scene loader `FUN_800542C8` at `0x80054928` (rect `(384, 256)`, a different page) pair it with a rect.

<a id="the-interval-screen-is-a-live-render-not-the-still"></a>
<a id="the-interval-screen-draws-the-still-on-a-re-entered-hub"></a>

**Drawing the still.** `FUN_801D00F8` in PROT 0977 (file `+0x18E0`), called by the hub at the backdrop level `*(0x801D1A7C)`. It emits two `POLY_FT4` quads forming one 320x240 image out of VRAM `(384, 0)..(704, 240)` - tpage `0x106` at screen `(0,-20)-(192,220)` and `0x109` at `(192,-20)-(320,220)`, `tp = 2` (16-bit direct), code word `0x2C080808` at level `8`. Geometry, OT path and fade byte: [`ringside-still.md`](../formats/ringside-still.md#what-draws-it).

The emitter draws the still only when the re-entry latch `_DAT_801D1AE0` is set. `FUN_801CEA6C` stores it zero on the first entry (the word is zero) and `1` on every re-entry; a first visit takes the emitter's six-tile brick-wall arm instead (79 of 79 entries over 3600 vsyncs of a walk-in from `koin1`, [measured](../formats/ringside-still.md#measured-live)).

On a natural re-entry (`autorun_muscle_hud_capture.lua`, the first `0x19` checkpoint of the second and third hub visits, vsyncs 4824 and 7867) the latch reads `1`, the hub state `0x0A`, the backdrop and heading levels (`*(0x801D1A7C)`, `*(0x801D1A84)`) both `8`, and the prim pool holds both still packets ([envelope per arm](../formats/ringside-still.md#on-a-natural-re-entry)). The still is loaded at battle teardown and drawn a mode later by an image that is not resident when the load runs.

Not established: whether the live `koin1` scene geometry also present in those frames (1822 packets across 22 texture families in a `mednafen-state display-list` walk, 971 `POLY_GT4` and 406 `POLY_GT3`, none on a page at x `384`) is ordered in front of or behind the still's far-end OT slot (`OT + 0xFA0`).

### Arena drawing in the port

<a id="drawing-the-arena-in-the-port"></a>

- **One surface for every host.** `engine-minigame-scenes::muscle_dome_scene::MuscleDomeSurface` sets up the ladder's current rung, loads the bodies and the merged VRAM once per pair of fighters, poses both bodies from the session's play-out choreography ([below](#the-play-out-is-the-battles)), and gives the hosts one view-projection (`DomeCamera::vp_raw`). The native window, the browser play page and the minigames page (`muscle_surface_*`) all draw it.
- **Posed buffers.** The surface builds its index / UV / CBA buffers and body offsets once per `(monster, character)` pair, so loading a new pair drops the old scene and restarts the idle clips, and bumps the generation a host keys its GPU copy on. The minigames page sets up the next rung inside one `muscle_start_vs` call, with no frame between legs that has no session, so a surface that keeps the old scene would pose round 2's opponent with round 1's buffers and draw broken geometry. Regression `engine-scene-host/tests/muscle_dome_scene_real.rs` (`a_new_opponent_rebuilds_the_posed_buffers`).
- **Minigames page panel.** The ring + ground grid come through `legaia_web_play` (`muscle_arena_*` / `muscle_vram`), the lamp glows through the renderer's two-pass PSX blend (`site/js/minigame-muscle.js`, `semiTwoPass`), and the object-1 decal is omitted (`muscle_arena_hybrid` filters it).
- **Browser play page.** It draws the surface through the WebGL renderer's single-mesh path (`TmdRenderer.render`) on the program the field pass just used, so every scene-pass uniform that path does not own (NCLIP rejection word, prologue grade, palette collapse, depth cue) is staged to its identity there - uniforms persist on a shared program.
- **Packet colour.** Shell, fighter and monster upload their prims' baked packet colour on `a_flat_rgba`, because the page shades the retail way (`texel * colour / 128`, no light source). The dome's packet colours run well under the neutral `0x80` (much of the shell near `0x60`); a missing colour stream reads as over-lit, not unlit. `legaia_web_viewer::packet_color` splits textured (modulation off the mesh) from untextured (fill off the shading).

## Legs

<a id="the-leg-an-ordinary-battle"></a>

`FUN_801D1510` picks the opponent and hands the round to the ordinary battle. The fighters are battle actors in `&DAT_801C9370`: the active fighter index is `ctx+0x13`, the player party member id `ctx+0x20`, the opponent id `ctx+0x21` (clamped to <= 2 in `FUN_801D8DE8`), and `&DAT_8007BD10` maps a per-actor character id onto the `0x414`-byte party records.

### Round driver phases (`ctx+6`)

`FUN_801D0748` each frame:

1. **Reads input.** It folds the pad-edge masks `_DAT_8007B874` and `_DAT_8007B938` into one press mask `s2`. The four directions are bits `0x8000`, `0x2000`, `0x1000`, `0x4000`; the pressed direction maps to one of the four input slots `ctx+0x1114 / +0x1118 / +0x111C / +0x1120` and is recorded in `ctx+0x880`.
2. **Dispatches on `ctx+6`** through a compare chain at `0x801D0C84..0x801D0DCC` (not a jump table, so arms sit in source order). Phases advance by writing the next value back (`s3`). Phases `0x1E / 0x32 / 0x6E / 0xFE` also tick the azimuth global at `_DAT_8007B938+2` each frame (the idle orbit).
3. **Runs presentation + camera.** Most arms call the presentation driver `FUN_801D388C` and the camera director `FUN_801D5854`, then a UI cue through `FUN_8004FCC8`.

| Phase | Arm | Phase | Arm | Phase | Arm |
|---|---|---|---|---|---|
| `0x00` | `0x801D0DD0` | `0x50` | `0x801D1D84` | `0x64` | `0x801D2A00` |
| `0x0A` | `0x801D0DE0` | `0x5A` | `0x801D21CC` | `0x65` | `0x801D2B3C` |
| `0x0B` | `0x801D0E3C` | `0x5B` | `0x801D23F0` | `0x66` | `0x801D2DB4` |
| `0x14` | `0x801D0EC4` | `0x5C` | `0x801D2590` | `0x67` | `0x801D2EF4` |
| `0x1E` | `0x801D102C` | `0x5D` | `0x801D278C` | `0x6E` | `0x801D3024` |
| `0x32` | `0x801D10F8` | `0x5E` | `0x801D28C0` | `0xFE` | `0x801D31E8` |
| `0x28` | `0x801D1188` | `0x3C` | `0x801D17DC` | default | `0x801D3290` |
| `0x78` | `0x801D16E8` | `0x46` | `0x801D19F8` | | |

The **input chain** is capture-pinned (recomp phase-byte watch across a driven round): `0x1E` Begin | Run -> `0x28` command ring -> `0x78` Auto | Command -> `0x50` direction entry -> `0x5A` queue review -> `0x6E` Begin | Reselect -> `0xFE` / `0xFF` playback -> `0x14` turn top -> `0x1E`. Arms confirmed by content:

- `0x14` (`0x801D0EF0..0x801D1010`): the **turn-top** arm. Resets the direction handles and, for the Koru fight only, computes and stamps the timed-fight strip. `FUN_801E295C` parks the phase byte here at the end of every turn.
- `0x3C` / `0x46` / `0x50`: write the chosen action id into the actor's `+0x1DD` (action) and `+0x1DE` (action-state) and kick the battle action.
- `0x6E` (`0x801D3010..0x801D3178`): the confirm / reselect menu (`FUN_801DB8F4(0x98,0x58)`, cursor result via `FUN_801DBA04`).
- `0x64` / `0x65` / `0x66` / `0x67`: the win / lose phases, branching on the HP fields.

The deal / interval arms outside the input chain are not walked individually; full state semantics are on [`battle-command-flow.md`](battle-command-flow.md) and [`battle-round-loop.md`](battle-round-loop.md).

The pre-pass ahead of the dispatch has one arm per direction bit: the `0x4000` arm is skipped when `ctx+0x275 < 4` and the `0x1000` arm when `ctx+0x275 < 3`, so a panel with fewer than four slots takes fewer directions.

### Leg opening and Run

A leg opens through flow `0x0A` / `0x0B`: `0x0A` composes the enemy-name banner (`FUN_801D9D3C`) and seeds `ctx[+0x6D6] = 0x5A`, `0x0B` drains it, and the turn top `0x14` raises the round prompt `0x1E` (`0x801D0DE0..0x801D0EB8`). `0x14` is the only writer of `0x1E` and stores it unconditionally (`0x801D0ED4`), so **every** turn opens on `Begin | Run` with the far framing; Begin opens the ring with the highlight on its Left (Attack) arm, seeded into `ctx[+0x880]` at `0x801D0ECC`.

Run is offered like anywhere else - the `0x1E` arm has no contest test. Its effect on the contest is in the `0xFE` arm, behind the sub-id test at `0x801D322C`: on action state 5 (`actor+0x1DE == 5`) it stores `_DAT_80084448 = 4` (`0x801D3228..0x801D328C`) unless the formation monster is `0xAF` / `0x3D` / `0x3E` / `0x3F`, and the re-entered hub settles that as a give-up.

Port: `MuscleDomeSession::arm_intro` / `tick_intro` / `intro_up` implement the banner hold (armed by `World::enter_muscle_dome`, drained once no hub screen covers the leg); `battle_hud::battle_intro_names` lays the opponent's name over the lone monster seat. `DomeMenu` opens each turn on the round prompt, and Run reports the leg as ran through `World::leave_muscle_dome`. The leg ends on the press. Retail's escape routine always lets a Run in a contest succeed, through its forced arm ([Run](#a-leg-is-the-ordinary-battle)), so no roll is missing.

<a id="what-ends-a-leg-a-knockout-and-nothing-else"></a>

### End of a leg

<a id="what-ends-a-leg"></a>

A leg ends with a knockout. The arena has no battle loop of its own.

| Step | Where |
|---|---|
| End detection | The `0x5A` end-of-action gate of `FUN_801E295C` walks the actor table; with no combatant standing on a side it sets `DAT_8007BD71 = 0xFE` (party wipe: cause `5`, `-0x42D4`; monster wipe: cause `0`). See [`battle-round-loop.md`](battle-round-loop.md#party-wipe--the-game-over-overlay). |
| Exit routing | `FUN_80046A20` picks the next mode. With `_DAT_8007BAC0 & 0x100` set it stores `0x18` at `0x80046E50` rather than the field's `0x2` at `0x80046E0C`. |

The turn counter does not limit a leg. `ctx+0x28a` has one writer in the battle overlay - the increment at `0x801E6800` / `0x801E6810` (case `0xFF` of `FUN_801E295C`: `ctx[6] = 0x14; ctx[+0x28a] += 1`). Every read selects scripted per-turn enemy behaviour (turn-`0` openers at `0x801DAAD4` / `0x801EB994`, parity alternation at `0x801EA0B8` / `0x801EB4C8`, a five-entry per-turn action table at `0x801EB538`, turn-`1`/`3` dispatch at `0x801EBE08` / `0x801EEDB0`) or draws Koru's countdown. None of the reads affects the battle-end signal, whose only two writers are the KO scans.

<a id="hand-deck-decoded"></a>

### Direction commands (the "deck")

The fighter's four selectable actions are its four direction commands, laid out by `FUN_801D388C` case `9` / `0x2C`. Tables in the battle-overlay rodata (parser `legaia_minigame_formats::muscle_dome`: `hand_command_ids` / `hand_sprite_ids` / `victory_message_count`; disc-gated `muscle_dome_real`):

| Table | Content |
|---|---|
| `DAT_801F4B8C[0..4]` | the four command ids `0xC..=0xF` (the weapon-swing runtime slots); the commit path appends the id verbatim into `actor+0x1DF` |
| `DAT_801F4B94[0..4]` | per-slot chip sprite ids `[0D 10 11 0C]`, with a `+2` "unlearned" face variant gated on the character record's per-move flag at `record+0x18C+move_id` |
| `DAT_801F4B84[move_id]` | per-move display lookup used by the sub-draw path |
| `DAT_801C9360[char][cmd]+0x74` | the command's **AP cost** - the byte the Arts gauge reads as the arm width, copied at battle load from the equipment sections' swing records (`FUN_800557B8`; `legaia_actor_formats::battle_char_assembly::SwingAnimation::cost`). Retail values: favored `0x1E` / off-class `0x2A` / far `0x36` |

- The deal is a four-iteration loop (`uVar17 < 4`); each slot's cost byte is cached in `ctx[slot + 0x14]` and normalised against a `0x1E` baseline to size the chip. The per-slot screen layout is read from a parallel table walked at stride 6.
- For party character index `2` slots `0` and `3` exchange (the layout is mirrored for that fighter).
- The turn budget is `ctx+0x6DC`, seeded from actor `+0x154`; the running spent total is `ctx+0x6D8`; the count of directions entered is `ctx+0x19`; the slot being committed is `ctx+0x1A`.
- **Commit** (`FUN_801D388C` case `0xB`): rejects when the remaining budget is smaller than the direction's cost (`ctx[ctx+0x1A + 0x14]`); otherwise spawns the pennant sprite, writes the id to `actor+0x1DF + ctx+0x19`, debits `ctx+0x6DC`, adds to `ctx+0x6D8` and increments `ctx+0x19`.
- Case `3` clears `+0x1E7` / `+0x1DE` at the start of each round.

The opponent does not use these paths. Its action is the ordinary battle's **monster AI**: the action SM's turn-order pass `FUN_801DABA4` (called from `FUN_801E295C` at `0x801E5AE8` / `0x801E5D58`) calls the picker `FUN_801E9FD4(ctx[+0x274] - 3)` for every actor slot at or past `3` (`sltiu v0,v0,0x3` at `0x801DAF2C`, `jal 0x801e9fd4` at `0x801DAF48`), then the dead-target redirect `FUN_801DB124`. The picker's physical branch fills the monster's `+0x1DF` stream out of its AGL budget from its own PROT 867 action entries ([`battle-action-helpers.md`](battle-action-helpers.md#enemy-agl-action-budget-fun_801e9fd4)), and its per-monster `switch` on `DAT_8007BD0C[slot]` applies to a dome opponent as to any.
There is no dome-specific AI table *(disassembly: the call chain and slot gate in `overlay_muscle_dome_801daba4.txt`, the PROT 0898 image the arena runs)*.

On the play hosts a leg's opponent is the battle's own monster AI. Where the session runs the leg, the port is `crates/engine-battle-menus/src/muscle_dome_session/opponent.rs`: `DomeOpponentAi` over the monster's catalog definition (`monster_def_from_record`) and its magic ids' cast records, installed by all three hosts from the ladder rung's PROT 867 record.

At `Begin` the session runs the picker's generic core (`rand() % (1 + magic count)`, MP-gated cast or strike, party target roll), `monster_ai::decide` and the recent-target ring, then on a strike `enemy_action_budget` over the monster's own candidate swings; the stream holds archive entry indices, which the play-out stages as the monster's own clips (`ChoreoClips::by_entry`). A cast goes through the session's cast path with the monster's spells as slot 1's loadout. The draws come off the damage model's `rand()` stream.

Every host closes the opponent's selection through `MuscleDomeSession::opponent_commit`, the minigames page's `muscle_end_selection` included; filled with the player's direction bytes instead, the opponent's swing would look up archive entry `0x0C` - past the end of a small monster's table - and act out a stand-in clip (`web-minigames/tests/muscle_opponent_swing_real.rs`).

<a id="round-resolution"></a>

### Presentation script (`FUN_801D388C`)

`FUN_801D388C` (7820 bytes, `overlay_muscle_dome_801d388c.txt`) is a `switch` over presentation step ids `0..0x31`. It computes no damage; it lays out sprites, runs the deal / commit loops, and at its tail walks the per-step script table `PTR_DAT_801F4D34[step]` (battle-overlay rodata at file offset `0x2651C`):

| Byte | Meaning |
|---|---|
| `[0]` | sub-draw count |
| `[1]` | animation selector: `1/2/3` -> the panel-sprite reset / teardown pair `FUN_801D99BC` / `FUN_801D9AE8` |
| `[2]` | dual role: active-panel id (compared against `ctx+0x275`; `record[2] + ctx+0x275 == 6` triggers a panel-swap reset of `ctx+0x880..0x883`) **and** the count of leading sub-draw handles bound to the four input slots `ctx+0x1114[]` (flagged `+0x1D = 2`) |
| `[3+2k]`, `[4+2k]` | `(element id, mode)` pairs fed to `FUN_801D8DE8` |

When `_DAT_800846C8` is set, the returned sprite handles are stashed into `ctx+0x1114[]`. The `FUN_80035F04` call in the composer is the text-width measure ([dialog-font](../formats/dialog-font.md)), not a projection: element `0x1A` measures a name label.

**Resolution.** In the commit phases the driver walks the actor's `+0x1DF` queue, sets `+0x1DD` / `+0x1DE`, and the shared battle-action path plays each queued action against the opponent record (HP `+0x14C`, max `+0x14E`). Per-command damage uses the shared battle formulas unmodified; there is no dome-local scaling.

<a id="hud-elements-fun_801d8de8"></a>

### HUD elements (`FUN_801D8DE8`)

`FUN_801D8DE8(elem_id, mode)` is the shared battle **HUD element / status-plate composer** (dumped under ten overlays). It switches on `elem_id` through an 80-entry `jr` table at `0x801CEB68` (`sltiu v0,elem_id,0x50`, dispatch near `0x801D8EC0`); `mode` selects the sprite / anchor variant in the shared layout tail. The active fighter's record id is `charid = (&DAT_8007BD10)[ctx+0x13]`. Labelled cases:

| `elem_id` | HUD element |
|---|---|
| `0x0A` | Ra-Seru / Spirit name -> `_DAT_80076D14`; blank-gated on `ctx[fighter+0x25F]` (blank = `&DAT_801F4BC6`, else `s_Spirit_801F4B98 + charid*0xA + 6`) |
| `0x0B` | "Spirit" heading (`_DAT_80076D2C = s_Spirit_801F4B98`) |
| `0x0E` | name second panel -> `_DAT_80076D74` (same blank gate) |
| `0x16`-`0x19` | the four direction-command portraits; sets `_DAT_8007BB8C = charid-1`, frame = `elem_id-0x13` |
| `0x1A` | the acting fighter's name label: the name pointer actor `+0x1BC` -> `_DAT_80076E94` (placement record `+0x284`) and its `FUN_80035F04` width -> `_DAT_80076E86` (`+0x276`), `0x801D8FFC..0x801D9024` |
| `0x52` | player gauge value: copies actor `+0x170` into the char record, sets `DAT_8007BD00 = charid-1` and `_DAT_800773C8` |
| `0x53` | opponent gauge value (opponent actor `+0x170` -> `_DAT_800773E0`) |
| `0x58` | opponent name -> `_DAT_80077464` (blank-gated, keyed on the opponent id) |
| `0x59` (`mode == 0`) | victory caption: `func_0x8003ca78(ctx+0x1F9, "…acquired the power of…")` + spell name `DAT_800754D0[(ctx+0x269)+0x80]` (12-byte stride) + suffix `DAT_801F4C28`. A caption, not a reward ([settlement](#contest-settlement-and-prize)) |

Its numeric work is four `func_0x8003563c` registrations at `0x801D959C..0x801D9648`, one per plate field: `+0x172` / `+0x14E` (HP `cur` / `max`, 4 digits) and `+0x174` / `+0x152` (MP `cur` / `max`, 3 digits). A dome match shows these per-fighter numerals and no percentage.

Per-frame helpers the driver also calls:

- `FUN_801D3444` - the arts-list driver (`jal` at `0x801D0B24`, its one reference disc-wide): the entry screen's Triangle list window and caption, not a round timer. Its `0..0xC` counter `0x801F4E0A` climbs by the frame delta while the list is open (`0x801F4E09` bit `0`) in the entry state `ctx+6 == 0x50` and drains otherwise; `counter * 160 / 12 - 0x92` is the list window's `x`, stored at the text actor's `+0x0A`, so it slides from `-146` to `14`. Nothing outside PROT 0898 reads the counter - PROT 0977 has no reference to it. Detail and port: [the Triangle arts list](#the-triangle-arts-list).
- `FUN_801D9BBC` - advances every active sprite handle (`ctx+0x1074[]`, up to `0x28`) one linear-ease step toward its target over a per-handle frame count (`ctx+0x11B4 + i*0xC` records: total / elapsed frames + target / start positions; arrival snaps and deactivates). The total is `ctx[+0x1C]` at registration (`FUN_801D8DE8` passes it to `FUN_801DB7B0`): `0x10` from the round reset, `0x18` for a pennant ([pennant geometry](#pennant-and-chip-geometry)).
  Port: the committed pennants' glide is `ArtsCommandInputSession::pennant_glides` (one step per frame's input call) drawn through `ArtsInputFrame::pennant_seat`, on every host; `muscle_dome::SpriteGlide::step` is the same step as a standalone record, its contract pinned by `crates/engine-scene-host/tests/dome_leg_ladder.rs`. The direction chips slide in the same way: step `9`'s script (`PTR_DAT_801F4D34[9]`) opens records `0x1B..=0x1E` in mode `0` - spawn on seat A (`x` 352 / 392 / 392 / 424 off the seat array, `y` equal to seat B's), glide to seat B over `ctx[+0x1C] = 0x10` frames - and step `0xF` (the review handing back) does it again; step `0xC` (the review) opens them in mode `1`, sliding them back out.
Port: `ArtsCommandInputSession::chip_slide` (`CHIP_SLIDE_FRAMES`) through `ArtsInputFrame::chip_anchor` (`CHIP_SEAT_A_X`); the slide-out under the review is `ArtsCommandInputSession::chip_exit` through the same anchor run the other way, and step `0xC` sends the AP plate (`0x52`, mode `1`) from `x = 208` to `328` beside it (`ArtsCommandInputSession::plate_dx`), which step `0xF` brings back. A PCSX-Redux run from `arts_bar_astral_sword_vahn` (Right, then Cross) shows both leaving while the target plaque slides in.
The entry's empty cancel back to the ring or the attack-mode prompt (steps `0xA` / `0x2F`) re-raises the chips and the AP bar (`0x0F`) in mode `1` the same way, so they slide off the right and bottom edges while the next surface comes in: the battle keeps the closed entry for that glide (`World::arts_input_closing_view`), and the AP bar rises with the entry's own steps `9` / `0x2C` ([glides per step](battle-hud/step-glides.md#every-steps-glide)).

## Retail presentation

Retail presents the contest as a **standard battle** with the course restrictions applied:

- **Intro card.** A black frame with one centred line of white cursive script: "Welcome to the Muscle Dome!".
- **Fighter.** Vahn alone, in the normal assembled battle form ([`character-mesh.md`](../formats/character-mesh.md)) and not the PROT 1204 Baka form. The hub stores the party list `[1, 0, 0]` every frame, so retail has no fighter pick ([A leg is the ordinary battle](#a-leg-is-the-ordinary-battle)).
- **Command menu.** The standard cluster: gold "Begin" and name chips top-left; the **Item** chip crossed out with a red X; "Attack", a grey D-pad glyph, the character's Ra-Seru name ("Meta" for Vahn) and "Spirit" on blue-marble plates. Bottom: the pointed blue status plate (name, HP `cur/max`, MP `cur/max`) with the AP plate above-right.
- **Arts banner.** A committed string that performs an art raises the art-class banner during playback ("HYPER ARTS!!" over white speed-line rays, attacker's gold name chip top-left, defender's blue chip bottom-right). Recognition happens on the battle-action side, as in a normal battle.
- **No enemy HP, no mist.** As in any battle, the enemy's HP is not drawn, and the interior is mist-free.

The available chips follow from the special-battle word's restriction bits and the fighter's own status / Ra-Seru gate ([chip gates](#command-ring-gates)). The curated course rules in `data/gamedata/casino.toml` (no equipment, no items, magic forbidden on Master) are walkthrough labels.

<a id="hud-chrome-texture-sources-capture-pinned"></a>

## HUD chrome texture sources

The match's chrome comes from five disc sources and one layout table in SCUS. Provenance: a live PCSX-Redux dome battle (`minigame_muscle_dome_pcsx` driven with a scripted pad, `scripts/pcsx-redux/autorun_muscle_hud_capture.lua`) snapshotted at the command cluster, an enemy art and a HYPER ARTS!! playback; GP0 packets read from the live prim arena, every texture page byte-matched between snapshot VRAM and disc.

**Layout.** The screen-element placement table at SCUS `0x80076C10` (24-byte stride, 80 records, file `0x67410`):

| Offset | Field |
|---|---|
| `+0` / `+1` | sprite / style selector bytes |
| `+2` / `+4` | seat A `(x, y)` |
| `+6` / `+8` | width / height |
| `+0xA` / `+0xC` | seat B `(x, y)` - the glide endpoints the `FUN_801DB7B0` slide moves between |
| `+0xE` / `+0xF` | per-variant style bytes |
| `+0x10` | kind byte |
| `+0x14` | text pointer (rewired at runtime by `FUN_801D8DE8`'s labelled cases) |

Confirmed elements: 0..5 = the Begin / Run centre-menu chips; 7 / `0x34` = the 288-wide status plate at `(16, 236 -> 194)`; 8 = Item at `(204, 34)`; 9 = Attack at `(160, 66)`; `0xA` = Ra-Seru at `(248, 66)`; `0xB` = Spirit at `(204, 98)`; `0x29` / `0x2A` = the opponent name chip at `(200, 162)`. Sprites emit through the SCUS text-actor pipeline (`FUN_8003541C`).

<a id="the-command-cluster-is-the-battle-cluster"></a>

Applying the plate formula (`plate = (rec.x - 8, rec.y - 6)`) to the four command anchors gives `(196, 28)` / `(152, 60)` / `(240, 60)` / `(196, 92)` about a centre of `(228, 70)` - exactly `CLUSTER_COMMAND` (`legaia_engine_ui::battle_chrome`, used by `battle_command_ui`). The dome cluster is the battle cluster, drawn from that one module on every host.

**Textures.** `(page, uv)` from the captured packets, byte-matched to the disc source:

| Chrome | Page / CLUT | Piece rects (texels) | Disc source |
|---|---|---|---|
| Chip / plate 3-slice art | `(896,256)`; row 511 sub-pal 4 (blue) / 12 (gold) | caps `(208,v)` / `(216,v)` 8×20, body `(192,v)` 16×20; blue `v=0`, gold `v=64` | boot-gap TIM `PROT.DAT 0x18E0` ([`boot.md`](boot.md#raw-toc-entries-0-and-1-init_data-gameover_data)) |
| D-pad glyph | `(896,256)`; sub-pal 7 | `(0,112)` 16×16, drawn 15×15 | same TIM |
| AP plate | `(896,256)`; sub-pals 4 + 1 | label `(128,64)` 24×16, trough `(128,80)` 56×16, end box `(176,64)` 16×16, cap `(184,80)` 8×16; drawn at `(208..312, 172)`; "100" numeral tile `(64,136)` 16×6 (sub-pal 1) | same TIM |
| Status plate row | `(896,256)`; sub-pals 4 / 1 / 5 | plate slices at `y=188`, HP badge `(208,86)` 16×10 at `(80,194)`, MP badge `(224,86)` at `(192,194)`, `/` separator `(96,64)` 8×16 | same TIM |
| Chip / caption text | `(896,0)`; menu-atlas sub-pal 13 = CLUT `(208,510)` | 16×16 cells drawn 14×15; cell = ASCII − 0x20, column-major 16/row; pen advance = glyph texel width (`i`/`m`/`M` +1, space 5) | boot-gap ASCII font TIM `PROT.DAT 0x7F40` |
| Small digits | `(960,256)`; sub-pal 13 | `u = digit*8`, `v=208`, 8×12 | menu-glyph atlas `PROT.DAT 0x11218` |
| Red cross-out X | `(448,0)`; row 476 sub-pal 4 | `(0,96)` 64×16, drawn over the forbidden chip (`(196,30)` for Item) | `etim` (extraction 0870) third TIM at file `+0x10450` |
| Arts banner words | `(448,0)`; sub-pal 3 | SUPER `(3,152)` 105×24, HYPER ARTS!! `(0,176)` 216×24, MIRACLE `(0,200)` 127×24, NEW `(132,200)` 64×24; pinned draw: two FT4s covering `(52,144)-(268,178)` | same `etim` TIM |
| Damage numerals + words | `(448,0)`; sub-pal 3 | digits 24×24 at `v=64`, `u=(d−1)*24`, `0` at `u=216`; DAMAGE `(0,224)` 52×14, HIT `(0,240)` 32×16, TOTAL `(32,240)` 48×16; hit numbers drawn 24×23, tally row 16×15 | same `etim` TIM |
| Hub strips + digits | `(320,0)` + `(320,256)`; rows 502 / 503 | PROT 0977 sprite descriptor table at VA `0x801D170C` (file `+0x2EF4`, 17 × `0x14`-byte records): record 3 = Welcome `(0,224)` 240×18, 16 = INTERVAL `(0,192)` 192×32, 0 = ROUND `(0,0)` 144×32, 1 = the 24×32 digit strip | extraction **1220**: LZS section 0 = `[12-byte header][TIM -> (320,0), row 502][TIM -> (320,256), row 503]`, byte-identical to live VRAM |

A gap TIM's 16-row CLUT block uploads **packed into one VRAM row** as 16 side-by-side sub-palettes (widget bank -> row 511, menu-atlas bank -> row 510), and the packets' CLUT words address them there (`0x7FC4` = `(64,511)`, `0x7FCC` = `(192,511)`, `0x7F8D` = `(208,510)`). Sprite-table parser: `legaia_engine_ui::muscle_dome_hud::parse_sprite_table`.

The AP meter's fill is not a texture. Retail draws it as two untextured 3-px gouraud strips - the `FUN_8002C0B0` fill the status screen's AP gauge uses, dark `(0x80,0x20,0x10)` to gold `(0xC0,0xA0,0x40)` and back. Only the number is a texture. The 6-px digit strip has no room for three digits, so the sheet has one ready-made "100" tile for the end box. That tile is not a fill tile. Both callers of the plate (command menu, direction entry) take their fill from `legaia_engine_ui::arts_input`'s span + gouraud endpoints.

**Minigames page.** `web-minigames::muscle_web` (`muscle_hud_json` + `muscle_hud_sheet_rgba`) decodes these sources per sheet / sub-palette; the disc-gated oracle is `crates/web-minigames/tests/muscle_web_real.rs` (`muscle_hud_chrome_decodes_from_the_disc`). Three things on that page are fitted by eye and not measured: the banner's speed-line rays (retail's are not the banner's: they are effect part `0x801F5628`, mesh `13`), the SUPER / MIRACLE word composition, and the chip body width (drawn at the favored 24 for every cost). The pennant glide and the chips' slide-in are the engine's (`muscle_pennant_seat_json` / `muscle_chip_seats_json` over `ArtsInputFrame`, on the page's own frame clock), and so are the `Begin | Reselect` plates (placement records `0x10` / `0x13`).

<a id="arts-command-input-packet-pinned"></a>

## Command input

The dome's Attack command runs the standard battle arts input without changes: the `FUN_801D0748` state `0x50` gauge-input arm and `FUN_801D388C` case-`9` / `0xB` accounting of [`arts-command-gauge.md`](arts-command-gauge.md). This section describes the presentation. Provenance: a live dome match in the static recomp ([`recomp-differential.md`](../tooling/recomp-differential.md)), read with the runtime's per-frame GP0 packet ring and cross-checked against a full-VRAM dump.

### Flow

- Command cluster (`0x28`) -> Attack opens an **Auto | Command** pick (`0x78`, chips at the Attack / Ra-Seru anchors) -> Command opens the input screen (`0x50`).
- Each direction press debits `ctx+0x6DC` by the command's `+0x74` cost and appends to `actor+0x1DF` (RAM-verified per press). Entry ends by itself when no command is affordable (`0x50 -> 0x5A` on the next pass with no direction after the exhausting press, no confirm).
- `0x5A` reviews the committed bar; any press reaches **Begin | Reselect** (`0x6E`), the party-wide commit confirm ([`battle-command-flow.md`](battle-command-flow.md#the-commit-confirm-screen-0x6e)). Begin plays the round; Reselect reopens the ring. There is no target cursor between `0x5A` and `0x6E`.
- The previous round's pennants persist when the input reopens and clear on the first fresh press (the [Auto reload](#the-auto-arm) seen from the Command side).
- **Triangle** cycles the learned-arts list: closed -> page 1 -> ... -> last page -> closed; inert when the character's learned-art constant ([`art-data.md`](../formats/art-data.md#learned-art-constant)) names no art.
- The right-hand AP plate reads the **Spirit gauge** (`actor+0x170`) and never moves during entry; the budget is shown by the bar as it fills with pennants.

### Input screen pieces

All from the boot-gap widget TIM's page (`(896,256)`; sub-palette = row-511 CLUT x/16) unless noted:

| Piece | Sub-pal | Rects (texels) | Screen seats |
|---|---|---|---|
| Direction chip | 6 | body `(215,96)` 24x26, caps `(200,96)` / `(239,96)` 15x26 | body anchors: High `(216,26)`, Left `(176,58)`, Right `(256,58)`, Low `(216,90)`; caps at body -15 / +24 |
| Chip label strip | 5 | `u=104` 24x18; `v`: Left 20, Low 40, Right 84, High 104 (Arms 0, RaSeru 64 sheet-read) | FT4 at body `+ (0,4)` |
| Diamond ends | 5 | `(192,24)` / `(204,24)` 9x18 | body -9 / +24, `y+4` |
| D-pad glyph | 7 | `(0,112)` 16x16 | FT4 `(220,62)`-`(235,77)` |
| Input bar | 6 | left end `(240,0)` 16x18, body tile `(224,0)` 16x18, arrow end `(192,44)` 18x18 | y=188, x `0..128` at a 100-AP pool |
| Command pennant | 5 | caps `(192,24)` / `(216,24)` 9x18 + the label strip between | slot `n` at x = 16 + spent-AP-before, width `cost - 6`, drawn on y 188 off record y 192 ([cost law](#pennant-and-chip-geometry)) |
| AP plate | 4 | the pinned label / trough / end / cap pieces | `(208,172)`; fill = two 3-px gouraud strips x `235..285`, y `177..183`, RGB `(128,32,16)` <-> `(192,160,64)` |
| Triangle caption | own TIM | the 64x32 button-glyph gap TIM at `PROT.DAT 0x7B00` (uploads `(928,352)`, own CLUT `(304,511)`), local rect `(48,0)` 16x16 | glyph `(162,154)` open / `(12,170)` closed; caption "Button: View Next page" / "Button: View Hyper Arts list" at glyph `+ (16, 2)` |

The status plate is parked off-screen during input (its draws move to `y=230`, below the 228-line display window).

Two of these pieces are quads, not sprites, and their UVs are one texel short of the drawn size. Every label strip, on a chip or a pennant, is an FT4 whose `u` runs `104..127` across the record whatever its width (24 at a 30-AP cost, 36 off-class), with `v` stepping one texel per row. Pixel `k` of a `w`-wide record therefore samples texel `floor(k * 23 / w)`: a 24-wide chip repeats texel 0 at pixel 1 and never draws texel 23. The D-pad FT4 runs `u` / `v` `0..16` over 15 pixels, which samples texels `0..14` one to one and drops the glyph's last row and column. Port `arts_input::label_strip_columns` / `DPAD_SIZE`. In the ordering table the pennants walk right to left, so an earlier pennant draws over the next one: its right cap covers the next label's first three pixels.

The Triangle caption is drawn every frame by the arts-list driver `FUN_801D3444` (PROT 0898): the Triangle sprite through `FUN_8002C488` (record `0x3A`, the `0xCE` escape operand 3's sprite) and the line through the text kernel `FUN_80036888` (battle font, CLUT word `0x7F8D`).

The closed line (`0x801CE840`) needs a non-zero learned-arts count (`record[+0x185]`), latched into `0x801F4E08` in the entry state `0x50` at `0x801D35E8`; opening the list clears the latch, and while the latch is set the line is drawn for every value of the flow byte, so the closed line stays up while a list closed just before the entry ended slides out. The next-page line (`0x801CE860`) draws on list row offset `0` with six or more arts, or offset `5` with eleven or more (`0x801D3688` / `0x801D36E0`), so the last page has none; it needs the entry state. Port `engine-battle-vm::arts_list_driver`, with `arts_input::arts_list_caption` for the entry.

<a id="the-triangle-arts-list"></a>

**The Triangle arts list.** The window is one SCUS text actor, registered once when the ring hands over to the entry (`FUN_801DBB8C`, from `FUN_801D0748` at `0x801D1660`): `FUN_8003541C(0, 0xC, 0, -146, 36, 138, 144, 3)` - key `0`, kind `0xC`, no string, rect `(-146, 36, 138, 144)`, style `3`. The `arts_bar_*` states hold that node at exactly that rect. Its handle sits at `0x801F4E0C`, and the arts-list driver `FUN_801D3444` rewrites only its `x` each frame from the slide counter, `slide * 160 / 12 - 146`.

The pager `FUN_801D3748` steps the row offset `_DAT_8007B458` (`0` / `5` / `10`) and toggles the open bit `0x801F4E09 & 1`; opening also frees the key-`1` text actor (`FUN_800319A8(1)`). Drained outside the entry, the driver clears `0x801F4E09` (`0x801D3528..0x801D3554`), which also stops it until the next entry registers the window again.

**Closing.** The window stays on screen after the open bit is cleared and after the entry ends. Closing the list leaves the row offset where it was, so the window slides out on the page it closed on: a retail capture closing Vahn's third page (`arts_list_vahn_page3`, Triangle) draws Slash Kick to Hyper Elbow sliding left over the next dozen vsyncs. Leaving the entry with the list open (the confirm into the `0x5A` cursor, or backing out to the ring) does the same, because the driver runs at the top of every command-flow frame (`jal 0x801D3444` at `0x801D0B24`) and its node stays registered; only the next entry's registration `FUN_801DBB8C` resets the counter.

Port: `ArtsCommandInputSession::list_row_page` keeps the offset, and `ArtsListWindow` keeps a window that its session left on screen (`World::arts_list_window`, stepped by `BattleState::step_arts_list_window` every battle frame).

The per-frame walker `FUN_80031D00` dispatches kind `0xC` to the list renderer `FUN_80034358` (`jal` at `0x8003238C`, table `0x80010DC0`) and then draws the node's frame in style `3`: widget record `3`, class 0 on tile-set 0, so the frame is the message banner's, around `(6, 28)..(160, 188)` seated. Its interior is the system-UI panel tile `(128,0)` 32x32 (sub-pal 2) under a vertical gouraud `0x40` top -> `0x88` bottom; the borders are edge strips `(164,0)` / `(164,28)` 24x4 and `(160,4)` / `(188,4)` 4x24 with 4x4 corners at `(160,0)` / `(188,0)` / `(160,28)` / `(188,28)`.

`FUN_80034358` draws `h / 28` rows (five) from the row offset, row `n` on the pen `(x, 36 + 30n)`, out of the arts-name table record `[character, id]` for each learned id (record `+0x186..`, count `+0x185`; [`art-data.md`](../formats/art-data.md#arts-name-table-dat_80075ec4)). Each sprite draws under CLUT word `ink + 0x7F86`, a sub-palette of CLUT row 510.

- **Name** (`+0xC`) through `FUN_80036888` in ink `7`. A `0xCF 09` escape restages ink `9` for the rest of the string, so a Miracle Art's name is orange.
- **AP** (`+2`, halved under the character record's `+0xF8` bit `0x800`) in ink `9`: three 8x12 numeral cells from `x + 0x72`, leading zeros blank (`FUN_8003C11C`, `uv = (d * 8, 0xD0)`).
- **Arrows** (the `+8` glyph string) on `y + 14`, one 12x12 cell each (`FUN_8003C310`, `uv = (0xD0 + 12 * dir, 0xD0)`, `dir` up / down / right / left), right-aligned to end at `x + 0x8A`. They start in ink `1`; a `0xFF XX` entry restages ink `XX` and takes no cell. Regular arts carry `0xFF 06`, so the arrows after it read gold; Miracle Arts carry `0xFF 09`.

An id the table lacks leaves its row empty and the pitch still advances. Port: `ArtsCommandInputSession::step_list_slide` (the counter), `World::arts_list_rows` (the row model), and `engine-ui::arts_input::arts_list_frame_draws` / `arts_list_text_draws` (the window), drawn on both play hosts through `engine-screens::battle_screens`. The menu-glyph arrows are font sprite cells (`legaia_font::sprite_cell_ids::ink_arrow`).

A dome leg steps the slide (`MuscleDomeSession::tick_arts_list_slide`) and pages over the lead's learned list, which the door warp names to the session (`MuscleDomeSession::set_arts_list_owner`, the same record the arena's copy of the pager reads), so both play hosts draw the window in the arena too. The minigames page, which has no party record, still pages over every table art. The `arts_list_vahn_page1..3` / `arts_list_noa_page1` corpus states score it in [`retail-compare.md`](../tooling/retail-compare.md).

The review screen's piece decomposition is screenshot-read only.

<a id="the-pennant-geometry-is-linear-in-the-commands-ap-cost"></a>

### Pennant and chip geometry

The pennant's geometry has no special case for any cost. `FUN_801D388C` case `0xB` (called from `FUN_801D0748` at `0x801D1F90`) copies the pressed chip's record into the pennant's:

| Site | Effect |
|---|---|
| `0x801D3D00` / `0x801D3D08` | pennant width = chip width (= `cost - 6`, set in case `9` at `0x801D3B44`) |
| `0x801D3D0C` / `0x801D3D18` | landing x = `ctx[+0x6D8]` |
| `0x801D3D10` / `0x801D3D14` | landing y = `0xC0` (immediate) |
| `0x801D3D1C..0x801D3D38` | style = chip style + 6 |
| `0x801D3CE8` / `0x801D3CF0`, `0x801D3CF4` / `0x801D3CFC` | spawn seat A = the chip record's seat-B `(x, y)` |
| `0x801D3D40`, `0x801D3D48` | clear the seat-mode byte; 24-frame glide, then `FUN_801D8DE8(0x20 + n, 0)` spawns it |
| `0x801D3D68..0x801D3D74` | advance the cursor by the command's own `+0x74` cost |

The cursor `ctx[+0x6D8]` is seeded to `16` on the gauge build (`0x801D3A3C` / `0x801D3A44`). So pennant `n` sits at `x = 16 + sum(cost of 0..n-1)`, is `cost(n) - 6` wide, and lands on record `y = 192`; the captured `x = 7` is the left diamond cap at `16 - 9`. The bar record `0x0F` is anchored at `16` and `pool - 6` wide, so a 100-AP pool spans `0..128`. Its style `5` is widget record `0x05`, class 3 with tile-set `0`, whose caps are the bar's own end pieces (`0x80073A60`): `FUN_8002C69C` seats the arrow at `pen + w` but tiles the body over `w + 8` (`addiu a0,t2,0x8` at `0x8002E934`), so the trough runs eight pixels under the arrow, to the diamond's centre, and draws beneath it (port `arts_input::BAR_BODY_UNDER_ARROW`).

The spawn anchor is the pressed chip, not the fighter: nothing on the path reads an actor screen position. `FUN_801D9BBC` is the per-frame stepper; registration is `FUN_801D8DE8` -> `FUN_801DB7B0`, which takes the glide start from the just-created node (`0x801DB7FC` / `0x801DB810`) and its target from the record's other seat.

**The direction chip.** The cost moves a chip differently in each slot. Case `9`'s loop pulls each chip's seats from the 12-byte-stride array at `0x80076BBC` (SCUS file `0x673BC`, immediately before the placement table) and subtracts `(cost - 30) * K[slot] / 2`, with `DAT_8007B650 = [2, 1, 1, 0]` (SCUS file `0x6BE50`, immediately followed by the `Auto` / `Command` strings). `30` appears exactly twice (`0x801D3B6C`, `0x801D3B98`) as the zero point of that subtraction.

| Slot | Command | Seats `(A x, B x)` | `K` | How it widens |
|---|---|---|---|---|
| 0 | `0x0C` arm (Vahn / Gala) | `(352, 176)` | 2 | right edge pinned at 200, grows left |
| 1 | `0x0F` High | `(392, 216)` | 1 | centred on 228 |
| 2 | `0x0E` Low | `(392, 216)` | 1 | centred on 228 |
| 3 | `0x0D` arm (Noa) / Right | `(424, 256)` | 0 | left edge pinned at 256, grows right |

The array's `+0` halfword goes to the record's seat A `x` (`sh v0,0x2(a1)` at `0x801D3B54`, the off-screen glide start) and its `+2` halfword to seat B `x` (`sh v0,0xa(a1)` at `0x801D3B60`, the resting anchor); the same product is subtracted from each (`0x801D3B64..0x801D3B8C`, `0x801D3B90..0x801D3BC4`). The halving is the compiler's signed divide (`srl 31` / `addu` / `sra 1`), truncating toward zero.

**Nine pennant seats.** Placement records `0x20..0x28` (ids `05 05` .. `0d 0d`, `h = 0x0C`, seat-B `y = 0xC2`, kind `0`, no string); the bar-clear loop frees exactly the handles with id `5..13` (`0x801D3C50..0x801D3C88`). Nine is the floor of the `0x120` AP clamp over the 30-AP minimum. A mod that lowers a cost below 30 lets `ctx[+0x19]` run past 8, and `0x801D3CF0` writes into record `0x29` - the opponent-name chip. The pennant carries no text: indices `0x20..0x28` land on `FUN_801D8DE8`'s default arm, so `+0x14` stays `0`; the label between the caps is a sprite strip selected by the style byte.

Both draw on `y = 188`, the captured bar row, though their records differ. The registration subtracts 2 from the record's `y` (`addiu v0,v0,-0x2` at `0x801D92F4` / `0x801D9368` in `FUN_801D8DE8`), and the frame emitter adds the widget record's `dy` (`0x800732A4 + style * 12`, `+0x0A`): `-2` for the pennants' class-4 records `0x0C..0x17`, `-4` for the bar's class-3 record `5`. So `192 - 2 - 2 = 188` for a pennant and `194 - 2 - 4 = 188` for the bar.

Port: `engine-ui::arts_input` (`ArtsInputFrame::chip_anchor` / `chip_w` / `pennant_w`, `CHIP_WIDEN_K`, `COST_WIDTH_BIAS`), fed the per-(character, weapon) cost row both hosts resolve through `legaia_actor_formats::battle_char_assembly::swing_command_costs` ([`arts-command-gauge.md`](arts-command-gauge.md#reading-it)). The spawn is `0x801D3D3C..0x801D3D5C`: `ctx[+0x1B] = 0` (spawn at seat A) and `ctx[+0x1C] = 0x18` for `FUN_801D8DE8`, then `1` / `0x10` restored.
`ArtsInputFrame::pennant_seat` runs the glide (`legaia_engine_battle::arts_command_input::PENNANT_GLIDE_FRAMES`) from the pressed chip's anchor to `(ctx[+0x6D8], 0xC0)`; both ends draw with the landing's record-to-bar offset, which puts the start `4` px above the chip's anchor *(inference: the chip record's `y` is read as its drawn anchor)*.

<a id="the-auto-arm-reloads-a-saved-string-and-the-round-rebuilds-it"></a>

### Auto

<a id="the-auto-arm"></a>

The Auto pick does not choose a string itself. The string on the review screen was already in the actor's queue, copied out of the character's save record; the pick skips the editing screen and sets a per-fighter mode flag that makes the round rebuild the queue.

- **Load.** `FUN_801DA34C`, called at `0x801D15C8` on the phase-`0x28` Attack confirm (beside the `actor+0x1DE = 3` stamp at `0x801D15CC`). Gated on `_DAT_8007BD04`, it copies **16 bytes** from the acting character's record (`0x80084140 + 0x414*(char-1)`) into `actor+0x1DF..+0x1EE`: field **`+0x1A7`** when `actor+0x156 < actor+0x154`, **`+0x1B7`** otherwise, falling back from `+0x1A7` to `+0x1B7` when the first byte is zero and zero-filling when neither is set (`0x801DA3CC` / `0x801DA41C` / `0x801DA4C4` / `0x801DA51C`).
- **Two AP bands.** `FUN_801D88CC` writes `actor+0x154 = (7 * actor+0x156) / 10 + 8` (clamped at `0x120`) on the restricted arm and `= actor+0x156` on the other (`0x801D8954..0x801D89BC`), so two slots exist.
- **Save.** `FUN_801DA59C(fighter)` at `0x801D22BC`, on the review confirm (phase `0x5A`), copies the queue back into the same field by the same test, for a live actor whose `+0x1DE == 3` (`0x801DA638` / `0x801DA69C`).
- **Empty confirm.** Confirming the entry screen with nothing entered accepts the reloaded string: `0x801D1FA0` checks `_DAT_8007BD04`, `ctx+0x19 == 0` and a non-zero `actor[+0x1DF]`, measures the string into `ctx+0x19` and jumps to phase `0x5A`.
- **The `0x78` arm.** Command (`s2 & 0x2000`) calls `FUN_801DA34C` again, sets phase `0x50`, writes `ctx[+0x266 + ctx[+0x13]] = 0` and opens the entry screen (`FUN_801DBB8C`). Auto (`s2 & 0x8000`, or the confirm mask `*(0x800846D0)`) sets phase `0x5A` and writes the flag `1`.
- **The flag's readers.** The cancel arm of phase `0x5A` at `0x801D23A0` (back to `0x78` when set, `0x50` when clear), two HUD gates (`0x801D5198`, `0x801D54BC`), and `FUN_801F0450` at `0x801F0704`: run by the action SM's state `0x00` every round, its pool arm rebuilds a flagged Attack seat's queue from a weighted, AP-budgeted draw of the four direction commands and splices learned arts over it ([`battle-action-helpers.md`](battle-action-helpers.md#the-routine-runs-every-round-and-auto-rebuilds-the-queue)). The dome-side effect is read off the disassembly, not captured.
- **Whether the pick is shown.** The option global `*(0x800846C4)` at `0x801D15DC`: `0` opens the `0x78` menu, `1` goes straight to review, `2` takes a third arm.

The load and the save are the battle system's command-block restore / persist pair ([`functions/battle.md`](../reference/functions/battle.md)).

Port (`crates/engine-battle-menus/src/muscle_dome_session/auto.rs`): the session holds the two bands (`set_auto_command_strings`, read back by `auto_command_strings`), loads the band through the shared `preseed_action_queue` and saves through `save_action_queue`. The entry opens preseeded (a bare confirm replays), the review confirm writes the string back, `Auto` shows the loaded string and raises the flag, and `Begin` runs `run_auto_rebuild`: the pool arm and the art tail of `legaia_engine_battle_vm::battle_arts_auto_combo`, over `DomeAutoInputs` (command heads, guard masks, the art bank, the learned list) on the damage model's `rand()` stream.
The play hosts seed the bands from the lead's record and bank them back at the leg's end (`World::end_muscle_leg`), with the inputs the field scene staged for the battle's Auto; the minigames page keeps the bands across legs and reads the inputs off the player battle file and PROT 0898 (`DomeAutoInputs::read_player_file` / `read_guards`), counting every bank art as learned. The dome's gauge pair is one value, so the band is the secondary one *(inference)*; the Miracle marker the tail reads, `ctx[+0x25F + slot]`, is the ring's Ra-Seru member gate byte (`DomeRing::has_raseru`).

<a id="three-marks-for-you-cannot-pick-this-and-the-gates-that-raise-them"></a>
<a id="what-makes-a-ra-seru-chip-render"></a>

### Command ring gates

Each command on the ring is selected with a direction, and each has its own check. Pad bits are the Legaia mask's (`Up 0x1000`, `Right 0x2000`, `Down 0x4000`), and **Attack is the configured confirm button** (`0x800846D0`), not Left. `special` is the word at `0x8007BAC0`.

| Chip | Arm | Refuses when |
|---|---|---|
| Item (Up) | `0x801D1364..0x801D137C` | `special & 0x100` |
| Ra-Seru (Right) | `0x801D1400..0x801D1454` | `ctx[+0x25F + member] == 0`, then `actor+0x16E & 0x1000`, then `special & 0x200` |
| Attack (confirm) | `0x801D1534..0x801D156C` | `actor+0x16E & 0x38 == 0x38` |
| Spirit (Down) | `0x801D1670..0x801D1690` | never |

Three mark emitters, all called from the phase-`0x28` arm, draw "you cannot pick this":

| Emitter | Source rect on the `etim` page | CLUT | Raised by |
|---|---|---|---|
| `FUN_801DBC30` | `(0,96)` 64x16 - the red cross-out X | `0x7704` | the special-battle word's restriction bit |
| `FUN_801DBD04` | `(80,96)` 32x24 - the blue Rot stamp | `0x770B` | `actor+0x16E & 0x38 == 0x38`, all three Rot limbs (over Attack) |
| `FUN_801DBEC4` | `(120,96)` 64x16 - the blue Curse plate | `0x7700` | `actor+0x16E & 0x1000`, Curse (over Ra-Seru) |

Each takes `(x, y)` and emits one `POLY_FT4` (tag `0x09000000`, code `0x2C808080`, tpage `7`) covering `(x-8, y-4)` to `(x+0x37, y+0xB)` - a 64x16 quad at the chip's plate box - and returns early when `ctx+0x6CE` is non-zero. A command that is merely **unavailable** draws none of them: its label becomes a single `-` (`FUN_801D8DE8` record `0xA`'s blank arm; `legaia_engine_ui::battle_command_ui`). This is the case for a fighter with no Ra-Seru.

**Source of the restriction bits.** They are part of the arena's entry seed ([course selection](#which-course-opens)). Every course's seed has `0x100`, so Item is forbidden on all three, and the Master seed `0x321` has `0x200`, so every round of the Master course crosses out the Ra-Seru chip.

Bit `0x200` has two more raisers, in `SCUS_942.54`'s battle init keyed on the first enemy id at `0x8007BD0C`: `0x800519DC..0x80051A04` for monster `0xAF`, and `0x8005200C..0x8005205C` for a first enemy in `0x3D..=0x3F` while the mode word `0x80084540` is `0xC` or `0x15`. Neither fires for a dome round (the ladder tops out at `0xAA`). *(Evidence: disassembly, plus an unwindowed store sweep of `0x8007BAC0` over SCUS and 83 mapped overlays: 13 stores, 5 of which clear the word. `find-gp-relative-refs.py` caps `lui`-to-use pairing at 24 instructions and misses the four seed stores, 34..49 instructions past their `lui`.)*

The member gate `ctx[+0x25F + member]` is written once by the party battle-actor init `FUN_80053CB8` from the record's Ra-Seru equipment slot; port mirror `engine-battle-hud::battle_member_has_raseru`.

A cast costs MP and no AP. Taking the chip writes `ctx+6 = 0x46` and, at the confirm, the spell id into `actor+0x1DF[0]` with `actor+0x1DE = 2` and `actor+0x1E7 = 9` (`0x801D1A14..0x801D1A34`, `0x801D14A4`, `0x801D14C0`). Nothing on that path reads `ctx+0x6D8` / `ctx+0x6DC`; the cast replaces the direction string. The cost is the static spell table's `+3` byte (`DAT_800754C8 + id*12`) discounted by the record's ability bitfield `+0xF4` - bit `0x20` halves it, bit `0x10` takes a quarter off (`0x801D1A38..0x801D1B70`) - and the confirm arm refuses when `actor+0x150` is short (`0x801D1C0C..0x801D1C28`). The debit is the shared band's (`FUN_801E295C` state `0x28`).

Port (`crates/engine-battle-menus/src/muscle_dome_session/ring.rs`, `session.rs`): `DomeRing` / `ChipMark` / `DomeMagic` model the gates, the marks and the learned list with its ability-bit price; `MuscleDomeSession::commit_cast` is the pick; the cast resolves through `engine-battle::spells::cast_spell`, the rule the regular battle's cast band uses. The special word is the session's (`set_special_word`, overlaid by `MuscleDomeSession::ring`), seeded on both hosts through `contest_entry_word` - the play hosts from the world's flag bank (`World::dome_special_word`), the minigames page from the `unlock` mask its `muscle_contest_start` is handed (`muscle_special_word` reads it back). A standalone leg opened without a contest keeps the word at `0`, which forbids nothing.

<a id="the-dd0ac-chain-is-not-a-direction-swings"></a>
<a id="the-queue-the-dome-resolves-is-the-tokenizers"></a>

### Queue resolution and swing power

Selection appends raw direction ids to `actor+0x1DF`, but the turn plays the retail action queue. The tokenizer pass that the battle's Arts command runs builds that queue, and a matched art's constant replaces the swings it consumed.

The damage route for arts and magic is `actor+0x1DF` -> `FUN_801E09F8` -> `FUN_801DD0AC`. `FUN_801E09F8` has exactly one `jal 0x801dd0ac` (`0x801E188C`), whose `a0` is `map[queued byte]` from the byte table at `0x801F4E63` (`lui` + `addiu 0x4e64`, then `lbu a0,-0x1(v1)` at `0x801E1874..0x801E1888`). `FUN_801DD0AC` uses `a0` as a 26-byte-stride index into the move-power table at `0x801F4F5C` (`0x801DD1A4..0x801DD1BC`) and takes the row's whole `+0` halfword as its power, deriving its own `>> 2` modulus and `>> 1` / `>> 3` terms from it ([`move-power.md`](../formats/move-power.md#the-four-power-shifts)).

A bare swing does **not** use that route: `map[0x0C..=0x0F] = 0`, and move-power row 0 is 26 zero bytes (its per-move sound-cue byte `+0x0D` included). The map's 44 non-zero entries include every art constant (`0x1B` -> 12, `0x1F` -> 15, `0x25..0x28` -> 16..19). A swing's tier is the melee kernel's per-command scalar `0x801F64EC[(id - 0x0C) % 5]` = `12 / 18 / 20 / 22 / 28`. *(The map, table bytes and `a0` derivations are disassembly; that swing damage is therefore `FUN_801EC3E4`'s is inference.)*

Port: `MuscleDomeSession::install_art_catalog` + `tokenized_queue` over `legaia_art::tokenize`; without a catalog the string stays a list of swings, as it does in retail for a character with no arts. `DomeDamageModel::damage` falls back to `battle_formulas::command_power_scalar` for a byte with no move-power row. The catalog is built by `muscle_dome::art_catalog_for` (this character's rows, real arts only, two arrows or more, grid order) and installed on the arena-door warp path, which the native `M` launcher also takes.

The minigames page, which has no `World`, builds the same catalog with `muscle_dome_session::art_catalog_from_bank` over the art-animation bank in the fighter's player battle file (`record[0] +0x58`, PROT 863..865) - the records the play hosts' battle entry installs (`World::install_art_bank_records`) - through the same normal-art filter.

The turn's queue itself is the builder's walk over the **whole** bank, both arms
(`MuscleDomeSession::install_art_bank`, `legaia_art::tokenize_bank`): the dome's rounds run the
battle overlay's `FUN_801EED1C`, whose Hyper arm the fighter's Ra-Seru gate `ctx[+0x25F + member]`
opens, so a Hyper Art entered by a fighter carrying one collapses to `0x1A` and its constant
([battle-action-queue](battle-action-queue.md#the-hyper-art-arm)). The bank comes from
`muscle_dome_session::art_bank_for` (play hosts) or `art_bank_from_bank` (the minigames page); the
gate is the installed magic loadout's `DomeRing::has_raseru`. The normal-art catalog stays the
fallback when no bank is installed, and the arts list's page count.

## Sound

**UI cues.** The round driver fires its blips through the one-arg cue funnel `FUN_8004FCC8`, whose `< 0x40` leg enqueues `id - 1` as the static descriptor row (`sltiu $s0, 0x40` at `0x8004FD94`, `addiu $a1, $s0, -1` at `0x8004FD9C`, ring append at `0x8004FE28`; [`sfx-table.md`](../formats/sfx-table.md)). `FUN_801D0748` carries **37** immediate call sites: ids `0x21` (15), `0x22` (7), `0x23` (15), i.e. static rows `0x20` / `0x21` / `0x22`, whose category routes them to the slot-0 system bank (extraction PROT **0868**).

<a id="which-blip-is-which-0x21--0x22--0x23"></a>

| id | Row | Meaning | Representative site |
|---|---|---|---|
| `0x21` | `0x20` | **accept / confirm** - a direction taken into the string, and every confirm that advances the phase | `0x801D20D4` (phase `0x50`) |
| `0x22` | `0x21` | **highlight moved** - the pre-pass when the pressed direction differs from the latched `ctx+0x880`, and target-select cursor moves | `0x801D082C` (pre-pass, `s2 & 0x8000`) |
| `0x23` | `0x22` | **refused / back** - a direction the status mask `+0x16E` blocks, and every press of the cancel mask `*(0x800846D4)` | `0x801D1EA0` (phase `0x50`: `+0x16E & 8`) |

Per arm (site addresses are `0x801D....`):

| Phase | `0x21` (accept) | `0x22` (move) | `0x23` (refuse / back) |
|---|---|---|---|
| pre-pass | - | `082C` `08D0` `0988` `0A40` (bits `0x8000` / `0x2000` / `0x4000` / `0x1000`) | - |
| `0x32` | `1158` | - | `1130` |
| `0x28` | `15D0` | - | - |
| `0x78` | `175C` (Command) `17CC` (Auto) | - | via the shared tail `2968` |
| `0x50` | `20D4` | - | `1EA0` `1EE8` `1F30` `1F78` (one per blocked direction) + `2104` (cancel) |
| `0x5A` | `22B0` | - | `2320` |
| `0x5B` / `0x5C` / `0x5D` | `24AC` / `2690` / `2828` | - / `263C` / - | `2560` / `26F4` / - |
| `0x5E` / `0x64` / `0x65` | `29B8` / `2AA4` / `2D6C` | - / - / `2BE8` `2C78` | `2968` / `2A1C` / `2B58` |
| `0x66` / `0x67` / `0x6E` | `2E5C` / `2FDC` / `31A4` | - | `2DD0` / `2F10` / `3054` |

Only two cue sites are `j` targets: `0x801D20D4` (from inside its own arm) and `0x801D2968`, targeted from phase `0x78`'s cancel branch at `0x801D1720` - a shared back tail belonging to both arms.

Every press gives the same cue as in a battle. The battle's table ([audio](audio/sfx-battle-blips.md#every-press-surface-by-surface)) applies here too, including the Ra-Seru list (`0x46`), where the list kernel uses its own cues (`0x21` a step on every Up / Down, `0x23` a greyed row, `0x37` the cancel). An arrow the entry takes commits whether or not the gauge pays it, and a rotted limb's arrow is refused before the gauge. Port: `MuscleDomeSession::select_input` reports each frame as a `DomeMenuEvent` that names its cue site, and `World::tick_muscle_dome` pushes the battle's ring id for it, so both play hosts drain the dome's blips as they drain a battle's.

**Melee impact.** The cue is the shared battle path's, static row `0x09` (category 2 -> extraction PROT **0869**; pinned at the top of the Baka duel damage kernel `FUN_801D3B18`). A swing's move-power row has cue `0`, so no per-move cue overrides it.

**Bank residency.** A retail state parked at the hub (`minigame_muscle_dome`, mode `0x19`) has class-2 slot `2` closed and slot `6` open over PROT 0876's header - the field bank the warp left behind ([capture](audio/sfx.md#retail-capture-of-the-slot-2--slot-6-residency)) - so a category-`2` cue is silent at the hub. A round is entered through mode word `0x14`, the value `FUN_8001DCF8`'s close-6 / clear-latch arm keys on, so a round takes the ordinary battle residency (PROT 0869 staged into slot 2), which a [capture](audio/case-notes.md#slot-2-and-slot-6-captures) confirms. The port's `SceneMode::MuscleDome` is a leg, so `World::sync_sfx_residency` gives it the battle arm.

**BGM.** The arena loads its music itself, bypassing the BGM-id word `_DAT_8007BAC8`, and plays it only once a fight starts:

| Step | Site | What it does |
|---|---|---|
| Release | `0x801CEFB4..0x801CEFDC`, `FUN_801CEA6C` | `FUN_800266E0` / `FUN_80026520` on both BGM sound sources `0x8007052C` and `0x8007056C`: whatever was playing stops |
| Load | `0x801CEF50..0x801CEF70`, `0x801CF000..0x801CF020` | two `FUN_8001FC00` / `FUN_8001E54C` pairs: raw `*(0x8007BBE4) + 0x57` into slot `3` (extraction **1157**), raw `0x3F8` into slot `5` (extraction **1014**, `music_01` sound-test #26 `M26B1`, the standard battle theme, global `2026`). The installer's op `0x02` opens the sequence (`SsSeqOpen` through `FUN_80026410`) and does not play it |
| Play | `0x801D1544..0x801D154C`, `FUN_801D1510` | `jal 0x80026478` on `0x8007056C`: the slot resumes. This is the fight start, past the ROUND card's arm `0x16` |

The arena init runs on the door and again after every leg, so the Welcome card, the course card, every ROUND card and the INTERVAL tally play with no music under them, and each leg's fight starts the theme afresh. A state parked in the hub still reads the host scene's id in `_DAT_8007BAC8` (`0x7E0`, `town01`'s track). *(disassembly: the three sites above; `0x80026478` is `FUN_801D1510`'s only audio call, and the address scan finds no other `jal 0x80026478` in PROT 0977)*

Port: `MinigameSubId::bgm_id` names `2026`. The door-warp drain silences the venue's track (`World::silence_for_minigame_bgm`) and holds the theme (`MinigameState::muscle_leg_bgm`); `World::tick_muscle_dome` starts it (`World::start_minigame_track`) on the tick the hub hands the leg over, and the leg's close silences it again when the contest continues. `World::restore_minigame_bgm` restores the venue's track on exit. The venue is `koin1` (PROT 543), whose casino-floor entry arm plays global BGM `2018` ([`minigame-slot-machine.md` § Sound](minigame-slot-machine.md#sound)). Pinned by `engine-session/tests/minigame_audio_disc.rs` (`the_muscle_dome_theme_waits_for_the_fight_start`).

**Announcer lines.** The arena overlay's two `FUN_8003D53C` sites are the hub's: arm `0`'s first tick starts the Welcome line (`XA31` channel `0x0B`, span `0xA9`, `0x801CF918..0x801CF928`) and arm `0x15`'s first tick the ROUND card's (`XA32`, channel `DAT_801D1A94` = the round index, span `0x54`, `0x801CFF4C..0x801CFF70`). Arm `0x15` is the same arm on a first visit and on a hub re-entered after a leg, so every leg's card speaks its round. Port: `FirstVisitHub` starts both on a first visit; `HubTimers` starts `round_card_xa(round - 1)` when a later leg's card goes up (the re-entered hub's backdrop card or the leg-open banner). That the channel is the upcoming leg's index on a re-entered hub is inference from the first-visit value and the card's numbering.

The minigames page starts the ROUND card's line where its own ROUND banner goes up (`muscle_round_card_xa`); its first-visit walk hands over to that banner one tick before the engine's arm `0x15` would start it. It starts the arena theme when that banner clears and stops it on the INTERVAL screen (the renderer's `legMusic`), and does not start it when the tab opens; locked by `web-minigames/tests/muscle_page_bgm_and_blend.rs`.

<a id="the-four-turn-strip-belongs-to-koru-not-the-dome"></a>

## Koru timed-fight strip

<a id="the-koru-timed-fight-strip"></a>

The `Turns Left / HP Left` strip is in the battle overlay and its phase-`0x14` arm runs in every battle, but it draws only in the game's one turn-limited boss fight, which is not part of the dome.

| Piece | Where |
|---|---|
| Format string | `"      Turns Left:          HP Left: "` at PROT 0898 file offset `0x0` = VA `0x801CE818` |
| Gate | `*(u8*)0x8007BD0C == 0xB6`, tested at every draw site (`0x801D0F18`: `lui v0,0x8008` / `lbu v1,-0x42f4(v0)` / `addiu v0,zero,0xb6` / `bne`) |
| Turns-Left digit | `DAT_801F6958 = 4 - ctx[+0x28a]`, drawn at x=`0x68`, 1 digit |
| HP-Left number | `DAT_801F6959 = DAT_801C937C[+0x14c] * 100 / DAT_801C937C[+0x14e]`, drawn at x=`0xD2`, 3 digits |
| Draw calls | `func_0x8003541c` registers the label (key `1`, `addiu a0,zero,1` at `0x801D0F98`); one `func_0x8003563c` per number - the per-actor draw-record queue append ([`script-vms.md`](../reference/functions/script-vms.md)), not a gauge routine |

- `0x8007BD0C` is the four-slot **formation cell** the encounter reader fills ([`encounter.md`](../formats/encounter.md), `scene-formats::encounter_record`, `capture_observations::battle_init_overlay::FORMATION_CELL_ADDR`). Monster `0xB6` is **Koru** (PROT 867 slot `(0xB6-1) * 0x14000`); the neighbouring `0xB5` tested at `0x801D0DEC` is the final-form Cort, which `engine-scene::overlay_loader` special-cases.
- The dome cannot satisfy the gate: its highest roster id is `0xAA`, the cell has one writer in the arena overlay (`FUN_801D1510`) and none in the battle overlay.
- The `× 100` is a shift-add chain at `0x801D0F38..0x801D0F4C` (`sll 1`, `addu`, `sll 3`, `addu`, `sll 2`); an independently based dump (`overlay_0896_801f04b0.txt`) reproduces it. `DAT_801C937C` is actor-table index 3, the first **enemy** slot, so the percentage is the opponent's and there is one number on screen.
- Phase `0x14` computes and stamps; phase `0x6E` (and the input arm around `0x801D2900`) only re-stamps the two globals. The function contains two ratio computations, both in the `0x14` arm.
- **End of the four turns.** No code compares `ctx[+0x28A]` to a bound. The per-monster AI switch indexes its jump table at `0x801CF1CC` by `formation_cell[slot] - 4` (`0x801EA9C0..0x801EA9FC`); entry `178` is Koru's (`0x801EB52C`), which switches on the round counter (`sltiu v0,v1,5` at `0x801EB540`, table `0x801CF49C`): rounds `0..=3` cast spell ids `0xA2`..`0xA5` and round `4` casts `0xA1`, the all-party finisher. Port: `engine-battle::monster_ai::decide`, case `0xB6`. The curated `bosses.toml` records the same four-turn timed kill.
- **Lifetime.** The strip is text actor `1` on the `gp+0x148` list, which `FUN_800355F0` drains whole in the intro countdown arm before it stores `0x14` (`0x801D0EB4`) and in `FUN_801D99BC` (`0x801D9A24`), called by the `0xFE` arm as the round plays out (`0x801D31E8`). So it is up from each round's start until `Begin`. The ring's cancel back to `0x1E` (`0x801D11EC`) and `Reselect` (`0x801D30E4`) re-register it.
- **Draw order.** `FUN_8003541C` keeps the list sorted by key (walk at `0x800354FC..0x80035518`). The name plaque registers its placement record's element id (`lbu a0,0(s0)` at `0x801D92E8`), `0x23` for record 68. The per-frame walker `FUN_80031D00` visits head to tail and every packet goes on one OT entry, `[0x1F8003F4] + 4`, through the head-linking `FUN_8003D2C4` - so the plaque is drawn first and the strip lands over it.

<a id="what-the-strip-looks-like-in-retail"></a>

**In retail** (PCSX-Redux capture [`autorun_w1a_koru_strip.lua`](../../scripts/pcsx-redux/autorun_w1a_koru_strip.lua), scenario `koru_strip_forced`: cells `0x8007BD0C..0F = [0xB6, 0, 0, 0]` and master mode 8 installed from a field state, Gala alone):

- `ctx[+0x28A]` rises by one per round; each round `ctx[+6]` steps `0x14 -> 0x1E -> 0x28 -> 0x3C -> 0x64 -> 0x6E -> 0xFE -> 0xFF`, and `DAT_801F6958` takes its new value (`4, 3, 2, 1, 0`) on the `0x14 -> 0x1E` step. `DAT_801F6959` read `100` throughout.
- The strip is one framed window across the top: gold border from framebuffer column `9` to `309`, top edge on row `11`. The per-actor name plate sits in the same top-left seat, from column `9`, rows `13..28`.
- The strip and the plate are never on screen in the same frame. Of 27 checkpoints, the three at a `Begin / Run` prompt show the strip, and the plate shows only in action frames (phase `0xFF`).

Port: `engine-battle-menus::timed_fight` (gate, numbers, lifetime) and `legaia_engine_ui::battle_timed_fight_strip` (the format string off the user's PROT 0898, the two numbers at `+0x68` / `+0xD2`), drawn by both hosts. The port draws all chrome sprites, then all text, so while the strip is up both hosts park the plaque (`plaque_seat_taken`). `TIMED_FIGHT_TURN_LIMIT` is the numerator of `timed_fight_turns_left`; no dome session can reach it.

<a id="the-dump-set-is-the-whole-battle-overlay---a-filename-prefix-is-not-dome-evidence"></a>

## Shared battle code in the `overlay_muscle_dome_*` dumps

`ghidra/scripts/funcs/overlay_muscle_dome_*.txt` is the whole battle-action overlay dumped while the arena was resident (the "`overlay_muscle_dome.bin`" capture is the PROT 0898 slot, not a separate overlay). The filename prefix does not show that a function belongs to the dome: an entry also dumped under `overlay_battle_action_` / `overlay_magic_capture_` / `overlay_baka_fighter_` / `overlay_dance_` / `overlay_fishing_` is shared battle code, documented in [`battle-action.md`](battle-action.md) / [`battle-formulas.md`](battle-formulas.md).

| Address | What it is |
|---|---|
| `FUN_801D0748` | the shared battle round driver (also under `overlay_battle_action_` / `overlay_magic_capture_` / `overlay_magic_level_up_` / `overlay_0898_`) |
| `FUN_801D32BC` | next / prev **living-actor cursor**: skips actors with 0 HP at `+0x14C` or a set status mask `+0x16E & 0xF84`; steps `ctx+0x13 / 0x20 / 0x21 / 0x1F` |
| `FUN_801D84C0` | battle-outcome message builder ("won the battle / Gained Experience", "is out of strength", "escaped") into `ctx+0xA9 / 0x129 / 0x159 / 0x189` |
| `FUN_801F44A0` | pushes one entry into the 8-slot damage / number-popup ring (`ctx+0x83C` value / `+0x318` param / `+0x85C` timer, counter `+0x262 & 7`) |
| `FUN_801F3C34` | the Seru-magic **"No effect." banner pass** |
| `FUN_801F3D3C` | the Seru-magic **side-effect stager** |
| `FUN_801F2410` | the **cast colour-wash emitter**, dumped only under this prefix. Its only callers are the two cast dispatchers' epilogues, `FUN_801F1ED4` at `0x801F2144` and `FUN_801F2160` at `0x801F23F4`, gated on `ctx[+0x27A] != 0` ([`cast-module.md`](cast-module.md)). It builds screen-wide `POLY_G4` packets (GP0 code `0x38`, tag length `8`, right vertices at `x = 0x13F`) on the scratchpad packet cursor `*(0x1F8003A0)`, coloured `ctx[+0x27E..+0x280] * ctx[+0x27A] / 255` and scrolled by `ctx[+0x32A]` in a mode `ctx[+0x27C]` selects |
| `FUN_801F2E10` | the oriented-quad **beam emitter**, dumped only under this prefix. One textured `POLY_FT4` between two endpoints: angle + length from an atan2 helper (`func_0x80019b28`) and the SCUS sin / cos LUTs (`_DAT_8007B7F8` / `_DAT_8007B81C`), per-edge width jitter via BIOS `rand` (`func_0x80056798`), a random 32px texture column, greyscale tint and OT depth from args. Its only callers are 11 `jal` sites in the slot-B summon module PROT 0909, whose `FUN_801F7948` (`0x801F7980` onward at base `0x801F69D8`) paces widening beam pairs against `_DAT_8007BD1C` |

<a id="the-side-effect-pair"></a>

**The side-effect pair.** `FUN_801F3C34` and `FUN_801F3D3C` are two halves of one mechanism and run in the dome exactly as in any battle. They share a preamble - resolve the acting actor by `ctx[+0x13]`, take its queued action byte `+0x1DF`, scan the caster's spell-id array (record `+0x13D`, `0x20` entries), read the parallel magic-level byte at `+0x161`, bail below level `3` - and both raise banner `0x66` through `FUN_801D8DE8(0x66, 0)`.

- `FUN_801F3D3C` runs at cast time from the spell's summon module and **stages**: it selects the `[summon element][level band]` record of the table at `0x801F6870`, writes its percent to `0x801F6960` (shaved off the target per hit by the damage finisher's element switch) and its banner-string pointer to `0x800775B4`, and seeds the hold `0x801F6964 = 0xB4`.
- `FUN_801F3C34` runs at the summon's return-from-fade, **reads** `0x801F6960`, and when it is still zero installs the "No effect." string (`0x801CFA20`) instead.

The stager's gates (the scripted-fight suppression roll on `ctx[+0x287]`, the per-element base-vs-record compare) and the table are on [`battle-formulas.md`](battle-formulas.md#seru-magic-side-effects---the-element-debuffs-fun_801f3d3c--the-finisher-switch). Port: `engine-battle-vm::move_no_effect_guard` (the banner pass, live from state `0x36`) and `engine-battle-vm::seru_side_effect` (stager + finisher switch). See `ghidra/scripts/funcs/overlay_muscle_dome_801f3d3c.txt`.

## RAM state

Hub globals (PROT 0977 image):

| Address | Role |
|---|---|
| `DAT_801D1A78` | hub state |
| `DAT_801D1A7C` | backdrop level (still / brick wall) |
| `DAT_801D1A80` | screen brightness level, clamp `0x80` |
| `DAT_801D1A84` | heading / card level (intro hold counter in state `1`) |
| `DAT_801D1A70`, `DAT_801D1A88`, `DAT_801D1A8C` | further fade / hold counters of the same family |
| `DAT_801D1A90` / `DAT_801D1A94` | decoded course / round |
| `DAT_801D1A9C` | pad-edge snapshot |
| `DAT_801D1A74` | gave-up flag |
| `DAT_801D1ADC` | continuing latch |
| `_DAT_801D1AE0` | re-entry latch (still vs brick wall) |
| `DAT_801D1AE4` | free-running voice-cue counter |
| `DAT_801D1ACC` / `1AD0` / `1AD4` / `1AAC` | tally row pendings; `DAT_801D1AC8` HP accumulator; `DAT_801D1AB8..1AC4` lane tick counters |
| `DAT_801D1A5C` | outcome weights `[8, 12, 4, 2]` |

Contest-wide globals:

| Address | Role |
|---|---|
| `_DAT_8007BAC0` | mode-24 sub-id / special-battle word (cursor + restriction bits) |
| `_DAT_80084440` / `_DAT_80084444` / `_DAT_80084448` | running coin tally / turns taken / leg outcome (4 = ran) |
| `0x800845A4` | casino coin bank |
| `0x8007BD0C..0F` | formation cell |
| `DAT_8007BD60` | bit `0x80` = party still standing |
| `DAT_8007BD71` | battle-end signal (`0xFE`) |
| `0x8007B83C` | game-mode stage word |

Battle context (offsets relative to `_DAT_8007BD24` unless noted):

| Address / offset | Type | Role | Confidence |
|---|---|---|---|
| `ctx+0x00` | u8 | fighter count (loop bound for per-fighter HUD draws) | Inferred |
| `ctx+0x06` | u8 | round-driver phase id | Confirmed |
| `ctx+0x0d` | u8 | camera / view sub-mode (selects `FUN_801D5854` view offsets) | Inferred |
| `ctx+0x13` | u8 | active fighter index into `&DAT_801C9370` | Confirmed |
| `ctx+0x14 … +0x17` | u8[4] | per-slot AP cost cache | Confirmed |
| `ctx+0x19` | u8 | directions entered this turn | Confirmed |
| `ctx+0x1a` | u8 | slot currently being committed | Confirmed |
| `ctx+0x1b`, `ctx+0x1c` | u8 | sprite step / advance used during the deal layout | Inferred |
| `ctx+0x1e` | u8 | pending HUD element id to redraw | Inferred |
| `ctx+0x1f` | u8 | panel-layout variant (1/2/3) | Confirmed |
| `ctx+0x20` / `ctx+0x21` | u8 | player party member id / opponent id (clamped <= 2) | Confirmed |
| `ctx+0x25F + member` | u8 | member carries a Ra-Seru | Confirmed |
| `ctx+0x266 + seat` | u8 | per-fighter Auto mode flag | Confirmed |
| `ctx+0x269` | u8 | victory-caption spell index (`+0x80` into the spell-name table) | Confirmed |
| `ctx+0x275` | u8 | active panel id / direction-slot count | Confirmed |
| `ctx+0x28a` | u8 | battle turn counter | Confirmed |
| `ctx+0x6b2` | u16 | per-frame tick counter (bumped each `FUN_801D388C` call) | Confirmed |
| `ctx+0x6d6` | - | scratch sub-block for HUD layout; intro banner hold | Inferred |
| `ctx+0x6d8` | u16 | AP spent this round (pennant cursor) | Confirmed |
| `ctx+0x6dc` | u16 | remaining AP budget (seeded from actor `+0x154`) | Confirmed |
| `ctx+0x880` | u32 | chosen direction bitmask | Confirmed |
| `ctx+0x884` | u32 | the press parked while a widget glide was landing, read by the first dispatched pass ([the stepper's return](battle-hud/round-glides.md#the-steppers-return-holds-the-pad)) | Confirmed |
| `ctx+0x1074[0..0x27]` | ptr[40] | active sprite-handle array (flags at `ctx+0x11B7` / `ctx+0x11B4`) | Confirmed |
| `ctx+0x1114 … +0x1120` | ptr[4] | the four direction-slot sprite handles | Confirmed |
| `ctx+0x11b4[0..0x27]` | u8[40] / `+ i*0xC` records | per-handle active flags and glide records (walked by `FUN_801D9BBC`) | Confirmed |
| actor `+0x14c` / `+0x14e` | u16 | current / max HP | Confirmed |
| actor `+0x154` / `+0x156` | u16 | round AP budget / AP pool | Confirmed |
| actor `+0x16e` | u16 | status mask (Rot `0x38`, Curse `0x1000`) | Confirmed |
| actor `+0x170` | u16 | Spirit gauge | Confirmed |
| actor `+0x1dd` / `+0x1de` | u8 | current action id / action state | Confirmed |
| actor `+0x1df + n` | u8[16] | queued action ids for the round | Confirmed |
| `&DAT_8007bd10` | u8[] | per-actor character id -> party-record selector | Confirmed |
| `&DAT_800754d0` | ptr[] | shared spell-name pointer table | Confirmed |
| `_DAT_800846c0` | u32 | global sub-mode flag (gates camera / HUD arms) | Inferred |
| `_DAT_800846c8` | u32 | "store handles back into the direction slots" enable | Confirmed |
| `DAT_801f4e0a` | u8 | slide counter of the Triangle arts list (0..`0xC`) | Confirmed |

## Key functions

Arena overlay (PROT 0977):

| Address | Role |
|---|---|
| `FUN_801CEA6C` | contest init / re-entry: seeds or bumps the cursor, routes the hub state, loads SFX bundle + BGM |
| `FUN_801CF870` | contest hub (dump `overlay_0977_slotA_801cf870.txt`, truncated) |
| `FUN_801CF074` | score tally screen |
| `FUN_801D00F8` | hub backdrop emitter (ringside still / brick wall) |
| `0x801D0088..0x801D00F0` | `(course, round)` re-pack tail: the exit of `FUN_801CF870`, not a routine of its own |
| `FUN_801D02F0` / `FUN_801D042C` / `FUN_801D050C` | ROUND banner / course card / scaled sprite emitter |
| `FUN_801D0CD4` | dev course / round picker |
| `FUN_801D0ED8` | contest-start restore |
| `FUN_801D0F60` | settlement (dump `overlay_0977_slotA_801d0f60.txt`) |
| `FUN_801D1184` | tally row maths |
| `FUN_801D1288` | per-frame voice cue |
| `FUN_801D1510` | opponent installer |

Battle overlay (PROT 0898), in the dome's role:

| Address | Role | Dump |
|---|---|---|
| `FUN_801D0748` | per-frame round driver: pad, `ctx+6` dispatch, direction pick / commit / resolve | `overlay_muscle_dome_801d0748.txt` |
| `FUN_801D388C` | presentation driver: deal, commit, sprite layout, `PTR_DAT_801F4D34` script | `overlay_muscle_dome_801d388c.txt` |
| `FUN_801D5854` | battle camera director: 10-way (`param_2` 0..9) view switch | `overlay_muscle_dome_801d5854.txt` |
| `FUN_801D8DE8` | HUD element / status-plate composer; returns a sprite handle | `overlay_muscle_dome_801d8de8.txt` |
| `FUN_801D3444` | arts-list driver: the Triangle list window's slide and caption | `overlay_muscle_dome_801d3444.txt` |
| `FUN_801D9BBC` | sprite-handle glide stepper | `overlay_muscle_dome_801d9bbc.txt` |
| `FUN_801D99BC` | panel-sprite table reset + rebuild: zeroes all `0x28` handle slots and the 16-word scratch `DAT_801C8FA0`, drains the text-actor list, re-creates the panel sprites | `overlay_muscle_dome_801d99bc.txt` |
| `FUN_801D9AE8` | panel-sprite teardown: for each slot with flag `ctx+0x11B7` set and a live handle, destroys the sprite via `FUN_800319A8(handle+8)`, clears the slot, zeroes `DAT_801C8FA0` | `overlay_muscle_dome_801d9ae8.txt` |
| `FUN_801DA34C` / `FUN_801DA59C` | command-string load / save (the Auto arm) | - |
| `FUN_801DBC30` / `FUN_801DBD04` / `FUN_801DBEC4` | cross-out X / Rot stamp / Curse plate emitters | - |
| `FUN_801F19EC` | fighter model installer: relocates a TMD bundle, uploads it, binds it to an actor | `overlay_muscle_dome_801f19ec.txt` |

## Engine port

The port models the same two layers and shares every rule between the native `play-window`, the browser play page and the site's minigames page.

| Layer | Module | Notes |
|---|---|---|
| Ladder + score tables | `engine-minigames::muscle_dome` (`course.rs`) | `parse_course_ladder`, `parse_score_table`, `course_score_cell` off raw PROT 0977 |
| Contest | `engine-minigames::muscle_dome` (`contest.rs`) | `DomeContest` (cursor, unlock seed, Master clamp, tally rows, start restore), `settle_contest`, `leg_boundary_raises_interval` |
| Damage | `engine-minigames::muscle_dome` (`damage.rs`) | `DomeDamageModel`: move-power row via the id map, predamage roll (`FUN_801DD0AC`), element affinity (`FUN_801DD864`), finisher (`FUN_801DDB30`), on a PsyQ `rand()` stream in retail call order; defender's `+0x170` gauge accrues per hit |
| Hub envelopes | `engine-minigames::muscle_dome` (`hub.rs`), `engine-minigames::muscle_ringside` | `HubScreen`, `HubTimers`, `ReentryHub`, `FirstVisitHub` |
| Battle leg | `engine-core` (`world/frame_tick/minigame_sessions/muscle_battle_leg.rs`) | `World::start_muscle_battle_leg` / `finish_muscle_battle_leg`: the leg as the ordinary battle ([below](#a-leg-is-the-ordinary-battle)) |
| Leg session | `engine-battle-menus::muscle_dome_session` (`session.rs`) | `MuscleDomeSession`: deal, budget-gated commit, queue, tokenizer, cast, KO-only ending |
| Command flow | `engine-battle-menus::muscle_dome_session` (`menu.rs`, `ring.rs`, `loadout.rs`) | `DomeMenu`, `DomeRing`, `ChipMark`, `DomeMagic`, `art_catalog_for`; world loadout via `engine-world-views::muscle_dome::magic_loadout_for` |
| Auto | `engine-battle-menus::muscle_dome_session` (`auto.rs`) | saved command strings, the Auto flag, the round's pool-arm rebuild (`DomeAutoInputs`) |
| World | `engine-core` (`world/frame_tick/minigame_sessions/muscle_dome.rs`), `engine-scene-host` (`scene_host/minigame_warp.rs`) | `SceneMode::MuscleDome`, `World::enter_muscle_dome` / `tick_muscle_dome` / `leave_muscle_dome` / `report_muscle_leg` / `settle_muscle_contest` |
| Play-out | `engine-battle-menus::muscle_dome_session::choreo` | `DomeChoreo`, `ChoreoBody`: clips at the battle rate, range-law approach, root motion, reaction pick |
| 3D surface | `engine-minigame-scenes::muscle_dome_scene` | `MuscleDomeSurface`, `arena_ring`, `DomeCamera` |
| Minigames page | `web-minigames::muscle_web` | `muscle_*` wasm bindings; `site/js/minigame-muscle.js` |

<a id="a-leg-is-the-ordinary-battle"></a>

On the play hosts a leg is an ordinary battle. Retail's fight start `FUN_801D1510` stages the leg for the shared battle and returns; nothing about the fight is drawn or run by the arena:

| Store | Site | Port (`World::start_muscle_battle_leg`) |
|---|---|---|
| formation cell `DAT_8007BD0C` = the rung's monster, slots 1..3 cleared | `0x801D15A4..0x801D15BC` | a one-slot `FormationDef` through `World::enter_battle_from_formation` |
| `DAT_8007BD60 = 0x80` | `0x801D156C` | `header_flags != 0`: the scripted-fight byte battle init derives from it (`(x >> 5) & 4`) |
| `_DAT_80084540 = 0x4C6` (`other6`) | `0x801D1558` | `battle.map_id`; `SceneHost::battle_stage_entry` names `other6`'s stage stream (variant `0x80 & 0x1F = 0`), extraction **1225** |
| game mode `0x14` | `0x801D15B8` | `SceneMode::Battle`, `battle.return_mode = SceneMode::MuscleDome`; the load behind it is [its own section](#the-legs-load) |

<a id="the-legs-load"></a>

**The load.** The round card fades to black, and the screen stays black until the fight's
entry fade. On PCSX-Redux from `minigame_muscle_dome_retail_round_card`
the fight start stores mode `0x14` on vsync `162`, mode `0x15` follows on `210`, the stage
loader returns on `304` and the first lit frame is `312`. The init `FUN_80055B6C` asks for the battle
overlay (`FUN_8003EBE4(3)` at `0x80055DAC`). In a field fight the intro has read it and the
call returns at once (`beq` at `0x8003EC18`); here the arena's overlay is the resident one,
so the init reads PROT 0898's `81` sectors. The leg's one species then loads inside the
stage loader's pass, ahead of the stage stream's `39` sectors. Grade `disassembly` +
`capture`.

The port models both reads (`battle_load::BattleLoad`, its `overlay` field). When it is
set to keep retail's load times it waits for them on a black screen; with the default
instant loads the fight
opens at once.

The leg's fighter is Vahn alone: the hub's prologue stores the present-party list `DAT_8007BD10 = [1, 0, 0]` every frame (`0x801CF884..0x801CF8A0`), so retail offers no fighter pick *(disassembly)*. The port swaps the party list for one record and puts it back at the exit; the record is `World::muscle_fighter_record`, retail's Vahn unless a host picks Noa or Gala (`World::set_muscle_fighter`, the minigames page's "Fight as" through `play_mg_set_muscle_fighter`) - a port option, refused for a record the roster does not fill.

The same word picks the body the dome surface assembles (`MuscleDomeSurface::frame_at`'s battle-file slot) on both play hosts, so the hub and the leg session draw the fighter who is in the battle, and not always Vahn's file.

The special-battle word is the arena's (`dome_special_word`, so the battle's own ring crosses out Item / Ra-Seru and its spoils gates read non-zero), and the door adds the rung's PROT 867 record to the monster catalog.

Everything else - the command ring, the arts input, the monster AI, the hit sparks and numerals, the victory pose, the battle camera, the arena backdrop through the shared stage resolver (`engine-session::battle_stage::resolve_battle_stage`) - comes from the battle, on both play hosts. `World::finish_battle` routes a `MuscleDome` return the way the exit selector `FUN_80046A20` does (`0x80046E50`): no back-from-battle story-flag stores, no game-over gate and no escape-clock penalty (those are the field's `FUN_8003AEB0`), then `World::finish_muscle_battle_leg` closes the session on the outcome - a knockout either way reports the leg, an escape is the give-up arm.

**Run.** Run gives up the contest. The fight start's `DAT_8007BD60 = 0x80` makes the leg a scripted fight (`ctx[+0x287] = 4`), and the escape roll `FUN_801E791C` flees a scripted fight only through its forced arm, the word's `0x100` bit (`0x801E7978..0x801E7A14`, then `0x801E7B14`). Every course the `koin1` menu opens carries it: each of `P1[9]`'s three arms sets `0x509`, sets its own course flag and clears the other two (`55 36 / 65 37 / 65 38` for Beginner at `+0xB22..+0xB28`) before its `3E 69`, so the arena init always seeds `0x101` / `0x111` / `0x321` *(field bytecode, through `field_disasm`)*.

A Run round then meets the `0xFE` arm (`0x801D3228..0x801D328C`): with the word non-zero, the leader's category `5` and a monster outside `0xAF` / `0x3D..=0x3F`, it hands the leader the first turn (`ctx[+0x274] = 0`) and stores `_DAT_80084448 = 4`, which the re-entered arena settles as a give-up.

Port: `battle_formulas::special_battle_run_forfeit` raises `MinigameState::muscle_leg_ran`, which `World::finish_muscle_battle_leg` reports as `LEG_OUTCOME_RAN`; a host's own launch (the native `Ctrl+M` chord, the play page's picker) goes through `World::request_host_minigame_warp`, which makes the menu's Beginner pick (`World::choose_muscle_course`) when no course is set.

Pinned by `engine-scene-host/tests/muscle_dome_battle_leg_disc.rs` (door to battle against the rung on stage 1225, KO back to the hub one rung on; Run settles the contest as given up) and the dome rung of `engine-shell/tests/minigame_replay.rs` (a battle round closes under Cross taps).

The leg session below still keeps the contest's bookkeeping during the battle (the hub reads it as "a leg is open"), and it remains the whole leg where no battle can be staged: a monster with no catalog entry, a harness that ticks only the world, and the minigames page's free-play panel. Its selection, play-out and HUD rows are the session's (next paragraphs).

**Minigames page.** It runs the contest on the play page's runtime. The page has no `World`, so its default host ("in the game's battle") embeds `play.html?minigame=5&course=N&level=L&embed=1`: the play page opens `koin1` off its own disc cache, makes the course menu's pick (`LegaiaRuntime::play_mg_choose_muscle_course`), sets the party level, and arms the same door warp its picker does - so the contest, its hub screens and every leg's ordinary battle are the play host's, frame for frame.

The dome panel is still available as the other host, and it is the only one for a hand-picked foe (free play against any archive monster). The page's level defaults to `1`: the one retail dome capture in the library (`minigame_muscle_dome`) enters with Vahn alone (`DAT_8007BD10 = [1, 0, 0, 0]`) at level 1, and at the old default of 30 a fighter took round 1's 75-HP Red Piura out in one string, before it ever acted. Locked by `web-minigames/tests/muscle_page_battle_host.rs`.

**Entry.** Both play hosts enter through the mode-24 door warp (the `koin1` arena door, or the native window's `Ctrl+M` chord, which requests the same warp). The warp opens the contest from the party's course flags (`DomeContest::from_overlay`), resolves `(course, round)` through `parse_course_ladder` to a monster id, reads that monster's PROT 867 record for the stat block, and installs the lead's art catalog, magic loadout and the battle-theme swap. The minigames page fills a foe picker from the ladder (`muscle_course_ladder_json`, `muscle_start_vs`) or runs a contest (`muscle_contest_*`). Stand-in fighter / opponent constants are used only as the fallback for a disc whose ladder or archive does not decode.

<a id="the-selection-is-the-battles-command-flow"></a>

**Selection.** The battle's command flow is used. `DomeMenu` holds a `battle_input::BattleCommandSession` for the ring (`0x28`), the `Auto | Command` prompt (`0x78`) and the `Begin | Reselect` confirm (`0x6E`), an `arts_command_input` entry session for direction entry (`0x50`) and review (`0x5A`), or the Ra-Seru list (`0x46`). `MuscleDomeSession::select_input` steps the one that has the pad; only `Begin` closes the turn. The entry session's buffer is mirrored into the session's budget / spent / queue triple after every press (retail's `ctx+0x6DC`, `ctx+0x6D8`, `actor+0x1DF`). The minigames page drives the same flow through `muscle_select` and draws whichever screen `muscle_menu_json` names.

**HUD.** The battle's HUD is used. During a leg `battle_hud::battle_command_chips`, `battle_ring_marks`, `World::arts_input_view` and `sync_battle_hud_rows` read the dome session, so both play hosts draw the chips, the cross-out / Rot / Curse marks, the entry chrome, the readout bar and the AP plate through the builders a battle uses. They do not draw the chrome while a hub screen covers the leg (`muscle_ringside::HubTimers::covers_leg`). The minigames page builds its `arts_input` JSON and `muscle_arts_list_json` from the same `legaia_engine_ui::arts_input` composition, and resolves its arts banner against the SCUS arts-name table's combo strings (`muscle_round_arts_json`).

**Turn resolution.** A turn resolves each fighter's whole queued string in order - the player's, then the opponent's - as a retail turn plays one actor's `+0x1DF` string to completion before the next. Damage goes through the one `DomeDamageModel` installed by whichever host started the contest; a session with no model installed resolves to no damage. A leg ends only on a knockout, and pays nothing.

<a id="the-leg-is-filmed-by-the-battle-camera"></a>

**Camera.** A leg's camera is the battle camera director `FUN_801D5854`. `MuscleDomeSurface` places the fighter and the monster on the lone formation seats `(0, -800)` / `(0, 800)` (`engine-battle::battle_seats`, facings `0` / `0x800`) at the battle world scale and steps the shared `engine-battle-vm::battle_cam_script` once a frame:

| Dome moment | Battle state | Framing |
|---|---|---|
| Begin / Reselect confirm | flow `0x6E` | case 9 far framing + idle orbit |
| command ring, direction entry, Ra-Seru list | flow `0x28` / `0x50` / `0x46` | case 0 over-the-shoulder close-up |
| Auto / Command prompt | flow `0x78` | case 1, the member turned toward the opponent |
| the closing walk | action `0x14` | case 6 in-fight arm |
| each strike | action `0x1E` | case 7 two-shot |
| an attacker's done tail | action `0x50`, category Attack | case 8 on the target |
| a won leg | battle-end signal up | case 6 battle-over arm |

`DomeCamera::vp_raw` projects the script's pose through `battle_vp`; all three hosts upload that one matrix. The minigames page names its selection screen with `MuscleDomeSurface::set_select_framing` and times its hit numerals off `muscle_surface_beat_json`. The case-6 depth is `FUN_801F0348` over the seated monster's size class, the close-up height the character's `0x801F4D2C` row.

<a id="the-play-out-is-the-battles"></a>

**Playback.** The port resolves a turn's damage in one tick, then acts the turn out on the battle's own kernels (`muscle_dome_session::choreo::DomeChoreo`, owned by the session and stepped once a tick by whichever host owns it: `World::tick_muscle_dome`, or the minigames page's frame). The leg holds at `TurnOver` until the play-out ends (`World::muscle_playback_running`).

| Piece | Retail | Port |
|---|---|---|
| Clip rate | `FUN_80047430` advances the 12.4 cursor `dt * actor[+0x21D] * entry[+0x78] >> 1` a frame: `rate / 4` keyframes a vsync at the normal `+0x21D = 8` | `MonsterAnimPlayer::tick_rated` at the normal rate, as `World::tick_battle_animations` |
| Approach | state `0x14` stages the walk (party slot `1`; a monster's first tag-`0x20` entry, else tag `1`) and `0x19` polls `FUN_8004E2F0` until it reads `0`; the clip's root speed moves the body | the walk's `+0x0C` speed (fallback `20` at scale `8`) along the facing until `motion::range_metric` reads `0` over the attacker's live pair and the target's body pair |
| Swing travel | positive `+0x0C` speed only while out of range; the `+0x0E` end step at the natural end | the same two terms |
| Hit | the hit event fires on the swing entry's `+0x10` event-frame list ([`monster-animation.md`](../formats/monster-animation.md#event-frame-list-entry-0x100x13); that it is the contact frame is Inferred) | the defender reacts on the first event frame (the clip's midpoint if it lists none) |
| Reaction | `FUN_801EC3E4`: `+0x1EF` / `+0x1F0` by `(byte - 0x0C) % 10 < 5`; `+0x1F1` on the killing hit, or on a string's closing hit when the survivor carries a get-up and the string totals more than a quarter of its maximum or leaves it under a quarter; get-up `+0x1F2` after | the same pick; a negative `+0x0C` reaction slides the defender back |
| Done band | `0x50` seeds `ctx[+0x6D8] = 0x3C`, `0x51` counts it down | `DONE_TAIL_TICKS = 0x3C` after each attacker's string |
| Walk home | none | none: the next string starts where the last left the pair |

The reaction map is the installers': the party's fixed slots `[2, 3, 4, 5]` (`FUN_80053CB8`), a monster's last-match scan of tags `2..=5` with the knockdown falling back to the first flinch (`FUN_80054CB0`). Both play hosts install the bodies on the arena-door path (`SceneHost::dome_choreo_bodies`), the minigames page when it starts a leg. A session with no bodies installed acts the turn out on a fixed clip-less schedule (`choreo::turn_timeline`: a 48-tick approach on the leg's first turn, 34 ticks a swing, the `0x3C` tail) with nothing moving. Pinned by `crates/engine-battle-menus/src/muscle_dome_session/choreo.rs` (unit) and `engine-scene-host/tests/muscle_dome_choreo_real.rs` (every ladder rung closes to the range law and lands its hit).

The HUD kernels read the hold as an action frame (`battle_hud::battle_hud_phase`): the acting side's plaque is at the top left, and that side's running tally (`World::muscle_playback_tally`) is shown as text in the status caption, because the dome VRAM has no `(448, 0)` page for the `etim` TOTAL cells.

**Host models** (where the leg session runs something other than retail's mechanism):

- The opponent's monster AI skips the picker's flee checkpoint (the escape roll's draws included): a dome leg's special-battle word drops a granted flee anyway. A self / one-ally cast resolves through the session's cast rule against the fighter, so a monster's heal on itself does nothing.
- The ring's **Item** arm always refuses (the session carries no bag). **Spirit** commits an empty string.
- The **Ra-Seru list** is a row of the status caption (`engine-minigame-scenes::minigame_status::muscle_status_rows`), shown outside the game picture - the native title bar, the play page's strip under the canvas; its window's pieces are not pinned.
- **Run** ends the leg on the press, without playing the round in which the fighter runs.
- A monster swing's power is the melee kernel's per-command scalar over the queued entry index, through the dome's one damage kernel (`FUN_801DD0AC`'s predamage) rather than the battle's melee kernel `FUN_801EC3E4`.

**Tests.** `engine-scene-host/tests/muscle_dome_minigame_real.rs` (real deck + real swing costs drive a leg to a decision), `dome_leg_ends_on_ko_real.rs` (the arena's sole game-mode write is `BattleInit`; the formation cell's only writer is the arena; the ladder tops out below the timed fight's id), `muscle_contest_real.rs` / `muscle_contest_world.rs`, `muscle_hub_tally_cues_disc.rs`, `muscle_dome_lead_max_hp_disc.rs`, and `web-minigames/tests/dome_ladder_and_hub_real.rs` (29 real monster records, round counts agree with the score table, every hub draw row's cited call site still has a `jal` to its emitter).

## Open questions

<a id="open"></a>

- The deal / interval arms of `FUN_801D0748` outside the capture-pinned input chain are not walked arm by arm.
- A retail capture of the SFX bank residency inside a round.
- The review screen's and the Ra-Seru list window's piece decomposition.
- Whether live `koin1` geometry is ordered over the ringside still in a re-entered hub.
- The victory hold's first passes on the win pose: a retail film of a leg's kill ([the Muscle Dome fight](../tooling/minigame-film.md#the-muscle-dome-fight)) and the port's agree on the pose, the bare scene and the camera's walk to the close-up, and read `.86`..`.93` for about eighty vsyncs from the results frame, where the pose's first keyframes differ by one pass.

## See also

[Battle hub](battle.md) · [Battle command flow](battle-command-flow.md) · [Battle HUD](battle-hud.md) · [Battle action SM](battle-action.md) · [Ringside stills](../formats/ringside-still.md) · [Arts command gauge](arts-command-gauge.md) · [Spell table](../formats/spell-table.md) · [Tile-board grid](tile-board.md) · [Overlay capture](../tooling/overlay-capture.md)
